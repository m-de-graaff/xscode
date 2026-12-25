//! The app connects to a system where the agent was never installed, or another one. Here that
//! system is this one, with another home folder.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use backend::protocol::Connection;
use backend::remote::{About, Agent, ConnectError, Host, connect};
use backend::{Backend, ChangeKind, RemoteBackend, WriteOptions};
use tempfile::TempDir;
use tokio::runtime::Handle;

struct System {
    home: TempDir,
    agent: Vec<u8>,
}

impl System {
    fn new() -> Self {
        // `scripts/test-linux.ps1` runs this program on another system than the one that built it.
        let program = std::env::var("CARGO_BIN_EXE_agent")
            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_agent").to_owned());
        System {
            home: TempDir::new().unwrap(),
            agent: fs::read(program).unwrap(),
        }
    }

    fn host(&self) -> Host {
        let home = format!("HOME={}", self.home.path().display());
        Host::new("env", &[&home])
    }

    async fn connect(&self, id: &str) -> Result<Connection, ConnectError> {
        let agent = Agent {
            id,
            bytes: &self.agent,
        };
        connect(&self.host(), &agent, "app 1").await
    }

    /// Where the agent `id` is installed.
    fn program(&self, id: &str) -> PathBuf {
        self.home
            .path()
            .join(".xscode-server")
            .join(id)
            .join("agent")
    }

    /// The names in the folder of the agents.
    fn installed(&self) -> Vec<String> {
        let entries = fs::read_dir(self.home.path().join(".xscode-server")).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

async fn program_of(app: &Connection) -> PathBuf {
    app.call(&About {}).await.unwrap().program.into()
}

#[tokio::test]
async fn a_new_system_gets_the_agent() {
    let system = System::new();
    let app = system.connect("1").await.unwrap();
    let program = system.program("1");
    assert_eq!(program_of(&app).await, program);
    // Only the user can read, change or run it, and nothing else is left there.
    let folder = program.parent().unwrap();
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    for path in [program.as_path(), folder] {
        let mode = fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "{}", path.display());
    }
}

#[tokio::test]
async fn an_agent_that_is_there_is_not_installed_again() {
    let system = System::new();
    drop(system.connect("1").await.unwrap());
    let before = fs::metadata(system.program("1")).unwrap().ino();
    let app = system.connect("1").await.unwrap();
    assert_eq!(program_of(&app).await, system.program("1"));
    assert_eq!(fs::metadata(system.program("1")).unwrap().ino(), before);
}

#[tokio::test]
async fn another_version_replaces_the_agent_and_leaves_a_running_one_alone() {
    let system = System::new();
    let old = system.connect("1").await.unwrap();
    let new = system.connect("2").await.unwrap();
    assert_eq!(program_of(&new).await, system.program("2"));
    assert_eq!(system.installed(), ["2"]);
    // The other window still works.
    assert!(old.call(&About {}).await.is_ok());
}

#[tokio::test]
async fn a_damaged_agent_is_installed_again() {
    let system = System::new();
    drop(system.connect("1").await.unwrap());
    // As after a crash of the system: the name is there, and the content is not.
    let empty = system.program("1").with_file_name("empty");
    fs::write(&empty, "").unwrap();
    fs::set_permissions(&empty, fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(empty, system.program("1")).unwrap();
    let app = system.connect("1").await.unwrap();
    assert_eq!(program_of(&app).await, system.program("1"));
}

#[tokio::test]
async fn two_windows_can_install_it_at_the_same_time() {
    let system = System::new();
    let (one, two) = tokio::join!(system.connect("1"), system.connect("1"));
    // The second may have replaced the file of the first, whose agent still runs.
    for app in [one.unwrap(), two.unwrap()] {
        assert!(app.call(&About {}).await.is_ok());
    }
    let folder = system.program("1").with_file_name("");
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

/// Each removes the agents of other builds, also one that is just being installed.
#[tokio::test]
async fn two_builds_can_install_theirs_at_the_same_time() {
    for _ in 0..5 {
        let system = System::new();
        let (one, two) = tokio::join!(system.connect("1"), system.connect("2"));
        for app in [one.unwrap(), two.unwrap()] {
            assert!(app.call(&About {}).await.is_ok());
        }
    }
}

#[tokio::test]
async fn a_failed_installation_says_why() {
    let system = System::new();
    // A file where the folder has to be.
    fs::write(system.home.path().join(".xscode-server"), "").unwrap();
    let error = system.connect("1").await.err().unwrap();
    assert!(matches!(error, ConnectError::Install(_)), "{error:?}");
    assert!(error.to_string().contains(".xscode-server"), "{error}");
}

#[tokio::test]
async fn an_agent_that_does_not_start_says_why() {
    let mut system = System::new();
    // Not a program of this system, and not a script either.
    system.agent = b"\x7fELF".to_vec();
    let error = system.connect("1").await.err().unwrap();
    assert!(matches!(error, ConnectError::Start(_)), "{error:?}");
    assert!(error.to_string().contains(".xscode-server/1"), "{error}");
}

#[tokio::test]
async fn a_host_that_is_not_there_is_an_error() {
    let system = System::new();
    let agent = Agent {
        id: "1",
        bytes: &system.agent,
    };
    let error = connect(&Host::new("no-such-program", &[]), &agent, "app 1").await;
    let error = error.err().unwrap();
    assert!(matches!(error, ConnectError::Launch(..)), "{error:?}");
    assert!(error.to_string().contains("no-such-program"), "{error}");
}

/// As `ssh` does, which can leave a program behind that keeps the connection for the next time.
#[tokio::test]
async fn a_program_that_the_host_leaves_behind_does_not_hold_up_the_error() {
    let system = System::new();
    let agent = Agent {
        id: "1",
        bytes: &system.agent,
    };
    let started = Instant::now();
    let script = "sleep 30 </dev/null >/dev/null & echo No such host. >&2; exit 1";
    let host = Host::new("sh", &["-c", script]);
    let error = connect(&host, &agent, "app 1").await.err().unwrap();
    assert_eq!(error, ConnectError::Start("No such host.".into()));
    assert!(started.elapsed() < Duration::from_secs(20));
}

/// The clock of this test jumps ahead when there is nothing to do but wait.
#[tokio::test(start_paused = true)]
async fn a_host_that_says_nothing_is_given_up() {
    let system = System::new();
    let agent = Agent {
        id: "1",
        bytes: &system.agent,
    };
    let started = Instant::now();
    // A shell that ignores the script that comes after this.
    let host = Host::new("sh", &["-c", "exec sleep 1000"]);
    let error = connect(&host, &agent, "app 1").await.err().unwrap();
    assert_eq!(error, ConnectError::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[tokio::test]
async fn it_has_the_files_of_its_system() {
    let system = Arc::new(System::new());
    let on = system.clone();
    let path = |path: &Path| path.to_str().map(str::to_owned);
    let files = RemoteBackend::new(Handle::current(), path, move || {
        let on = on.clone();
        async move { on.connect("1").await }
    });
    let root = fs::canonicalize(system.home.path()).unwrap();
    let watch = files.watch(&root, &["**/.xscode-server/**".to_owned()]);
    let watch = watch.unwrap();
    let limit = Duration::from_secs(20);
    let next = async || tokio::time::timeout(limit, watch.next()).await.unwrap();
    // It is watched from here on.
    next().await.unwrap().unwrap();

    let file = root.join("a.txt");
    let any = WriteOptions::default();
    let stat = files.write(&file, b"text".to_vec(), any).await.unwrap();
    assert_eq!(files.read(&file).await.unwrap().stat, stat);
    assert_eq!(fs::read(&file).unwrap(), b"text");
    loop {
        let changes = next().await.unwrap().unwrap();
        if changes
            .iter()
            .any(|c| c.path == file && c.kind == ChangeKind::Added)
        {
            break;
        }
    }
}
