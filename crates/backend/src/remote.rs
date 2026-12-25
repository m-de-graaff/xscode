//! The agent on another system: how the app starts it there, puts it there first when it is
//! missing, and what it can be asked. A [`Host`] is a way to run a command on that system:
//! `wsl.exe` now, `ssh` and `docker exec` later.
//!
//! The app carries the agent as an [`Agent`], whose id is another one for every build. It is
//! installed at `~/.xscode-server/<id>/agent`, so an app never meets the agent of another build.
//! An upgrade is an agent with an id that is not there yet, and it removes the ones before it.

mod backend;
mod files;

use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStderr, Command};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::protocol::{Connection, ProtocolError, Request, plain_text};

pub use backend::RemoteBackend;
pub use files::serve_files;

/// How long a step may take. A distro that is not running starts first, which takes seconds.
const LIMIT: Duration = Duration::from_secs(60);

/// How often the agent is installed before it is given up. Another build that installs its own at
/// the same moment removes this one.
const TRIES: usize = 3;

/// Starts the agent `$1` of `$2` bytes. The size tells a file that a crash of the system has left
/// without its content.
const START: &str = r#"
agent=$HOME/.xscode-server/$1/agent
[ -x "$agent" ] && [ "$(wc -c < "$agent")" -eq "$2" ] || exit 97
exec "$agent" --stdio
"#;

/// The exit code of [`START`] when the agent is not there.
const MISSING: i32 = 97;

/// The exit code of a shell that does not find a program. Another build may have removed the agent
/// after [`START`] has seen it, but some shells say this of a damaged program too.
const NOT_FOUND: i32 = 127;

/// Makes its input the agent `$1` of `$2` bytes. The name appears only once the file is whole.
const INSTALL: &str = r#"
set -e
if [ "$(uname -m)" != x86_64 ]; then
    echo "It is for x86_64, and this system is $(uname -m)." >&2
    exit 1
fi
umask 077
root=$HOME/.xscode-server
# Not every mkdir names the folder in its error.
if ! mkdir -p "$root"; then
    echo "$root could not be made." >&2
    exit 1
fi
# One at a time: each removes what the others install. A system without flock goes on without it.
exec 9< "$root"
flock 9 2>/dev/null || true
mkdir -p "$root/$1"
new=$root/$1/new.$$
trap 'rm -f "$new"' EXIT
cat > "$new"
if [ "$(wc -c < "$new")" -ne "$2" ]; then
    echo "Only a part of it arrived." >&2
    exit 1
fi
chmod 700 "$new"
mv -f "$new" "$root/$1/agent"
for other in "$root"/*/; do
    [ "$other" = "$root/$1/" ] || rm -rf "$other" || true
done
"#;

/// The agent that this app carries.
#[derive(Clone, Copy)]
pub struct Agent<'a> {
    /// The name of its folder: another one for every build.
    pub id: &'a str,
    /// The program, for Linux on x86_64.
    pub bytes: &'a [u8],
}

/// A system to run the agent on, as the command that runs another command there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    program: String,
    args: Vec<String>,
}

impl Host {
    /// `program` with `args` runs what comes after them on that system, without a shell, and passes
    /// on its input, output and exit code.
    pub fn new(program: &str, args: &[&str]) -> Self {
        Host {
            program: program.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    /// A WSL distro, as its default user. `--cd ~`, because the folder of the app may be on a drive
    /// that the distro does not have.
    pub fn wsl(distro: &str) -> Self {
        Host::new("wsl.exe", &["-d", distro, "--cd", "~", "--exec"])
    }

    /// Runs a script of `sh`, with `args` as `$1` and on.
    fn command(&self, script: &str, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .args(["/bin/sh", "-c", script, "agent"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    fn spawn(&self, script: &str, args: &[&str]) -> Result<Child, ConnectError> {
        self.command(script, args)
            .spawn()
            .map_err(|error| ConnectError::Launch(self.program.clone(), error.to_string()))
    }
}

/// A program of the console, such as `wsl.exe`, opens no console window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Why there is no agent to talk to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConnectError {
    /// The program of the host, and why it does not run. Without WSL there is no `wsl.exe`.
    #[error("{0} could not be started. {1}")]
    Launch(String, String),
    /// In the words of the host.
    #[error("The agent could not be installed. {0}")]
    Install(String),
    /// In the words of the host: there is no such distro, or the agent does not run on it.
    #[error("The agent did not start. {0}")]
    Start(String),
    #[error(transparent)]
    Protocol(ProtocolError),
    #[error("There was no answer within a minute.")]
    TimedOut,
}

/// Starts the agent on `host` and shakes hands with it. An agent that is not there is installed
/// first. `version` is that of the app. Call this in a tokio runtime, with its I/O and time on,
/// which has to run as long as the connection is used.
pub async fn connect(
    host: &Host,
    agent: &Agent<'_>,
    version: &str,
) -> Result<Connection, ConnectError> {
    let mut failed = None;
    for _ in 0..TRIES {
        failed = match start(host, agent, version).await? {
            Started::Agent(connection) => return Ok(connection),
            Started::NotFound(error) => Some(error),
            Started::Missing => timeout(LIMIT, install(host, agent))
                .await
                .map_err(|_| ConnectError::TimedOut)?
                .err(),
        };
    }
    Err(match start(host, agent, version).await? {
        Started::Agent(connection) => return Ok(connection),
        Started::NotFound(error) => error,
        Started::Missing => {
            failed.unwrap_or_else(|| ConnectError::Install("It is not there afterwards.".into()))
        }
    })
}

enum Started {
    Agent(Connection),
    /// It is not installed.
    Missing,
    /// It was there, and the shell did not find it.
    NotFound(ConnectError),
}

async fn start(host: &Host, agent: &Agent<'_>, version: &str) -> Result<Started, ConnectError> {
    let mut child = host.spawn(START, &[agent.id, &agent.bytes.len().to_string()])?;
    let (read, write) = (child.stdout.take(), child.stdin.take());
    let (read, write) = (read.expect("it is piped"), write.expect("it is piped"));
    let (errors, all_read) = read_errors(child.stderr.take().expect("it is piped"));
    let shake = Connection::connect(read, write, version);
    let error = match timeout(LIMIT, shake).await {
        Ok(Ok(connection)) => {
            // It ends when the connection does, as that closes its input.
            tokio::spawn(async move { child.wait().await });
            return Ok(Started::Agent(connection));
        }
        Ok(Err(error)) => error,
        Err(_) => return Err(ConnectError::TimedOut),
    };
    if matches!(error, ProtocolError::Version { .. }) {
        return Err(ConnectError::Protocol(error));
    }
    // It has stopped, or it said something else than an agent does.
    let ended = timeout(Duration::from_secs(5), child.wait()).await;
    let code = ended.ok().and_then(Result::ok).and_then(|it| it.code());
    if code == Some(MISSING) {
        return Ok(Started::Missing);
    }
    drop(child);
    // A program that the host leaves behind can keep this open.
    let _ = timeout(Duration::from_secs(1), all_read).await;
    let said = plain_text(&errors.lock().expect("reading does not panic"));
    let error = match error {
        ProtocolError::NotAnAgent(text) => {
            ConnectError::Start(format!("{text}\n{said}").trim().to_owned())
        }
        _ if !said.is_empty() => ConnectError::Start(said),
        error => ConnectError::Protocol(error),
    };
    if code == Some(NOT_FOUND) {
        Ok(Started::NotFound(error))
    } else {
        Err(error)
    }
}

/// Reads what the host says on the side, all of it, so that it never waits to say more. Gives the
/// start of it so far, and the task that reads.
fn read_errors(mut errors: ChildStderr) -> (Arc<Mutex<Vec<u8>>>, JoinHandle<()>) {
    let start = Arc::new(Mutex::new(Vec::new()));
    let said = start.clone();
    let all_read = tokio::spawn(async move {
        let mut buffer = [0; 1024];
        while let Ok(size @ 1..) = errors.read(&mut buffer).await {
            let mut said = said.lock().expect("reading does not panic");
            if said.len() < 4096 {
                said.extend_from_slice(&buffer[..size]);
            }
        }
    });
    (start, all_read)
}

async fn install(host: &Host, agent: &Agent<'_>) -> Result<(), ConnectError> {
    let mut child = host.spawn(INSTALL, &[agent.id, &agent.bytes.len().to_string()])?;
    let mut write = child.stdin.take().expect("it is piped");
    // When this fails the script has stopped, and its own words say more.
    let _ = write.write_all(agent.bytes).await;
    let _ = write.shutdown().await;
    drop(write);
    let output = child.wait_with_output().await;
    let output = output.map_err(|error| ConnectError::Install(error.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let said = plain_text(&[output.stdout, output.stderr].concat());
    Err(ConnectError::Install(if said.is_empty() {
        output.status.to_string()
    } else {
        said
    }))
}

/// Asks the agent what it is and where it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AboutReply {
    /// The system and the processor: `linux x86_64`.
    pub system: String,
    /// The path of the program of the agent.
    pub program: String,
}

impl Request for About {
    const METHOD: &'static str = "agent/about";
    type Reply = AboutReply;
    type Error = String;
}

#[cfg(test)]
mod tests {
    use super::Host;

    #[test]
    fn a_distro_runs_the_script_as_it_is() {
        let command = Host::wsl("Ubuntu-24.04").command("exec \"$1\"", &["a b", "7"]);
        let command = command.as_std();
        assert_eq!(command.get_program(), "wsl.exe");
        let args: Vec<_> = command.get_args().collect();
        let expected = [
            "-d",
            "Ubuntu-24.04",
            "--cd",
            "~",
            "--exec",
            "/bin/sh",
            "-c",
            "exec \"$1\"",
            "agent",
            "a b",
            "7",
        ];
        assert_eq!(args, expected);
    }
}
