//! The agent that this app carries for the systems it connects to. `build.rs` builds it.

use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use backend::remote::{About, Agent, Host, connect};
use backend::{Backend, ChangeKind, FileError, Places, RemoteBackend, WriteOptions, wsl};
use tokio::runtime::{Handle, Runtime};

pub const AGENT: Agent = Agent {
    id: env!("AGENT_ID"),
    bytes: include_bytes!(concat!(env!("OUT_DIR"), "/agent")),
};

/// Where the connections are kept going. There is none until a path in a distro is used.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("remote")
        .enable_all()
        .build()
        .expect("the system starts a thread")
});

/// The files of this machine and of its distros.
pub fn places() -> Places {
    Places::new(|distro| Arc::new(in_distro(distro, RUNTIME.handle().clone())))
}

fn in_distro(distro: &str, runtime: Handle) -> RemoteBackend {
    let host = Arc::new(Host::wsl(distro));
    RemoteBackend::new(runtime, wsl::linux_path, move || {
        let host = host.clone();
        async move { connect(&host, &AGENT, env!("CARGO_PKG_VERSION")).await }
    })
}

/// Connects to the agent in a distro and prints what it says about itself, or why there is none. Then
/// checks its files. Gives the exit code.
pub fn check_wsl(distro: &str) -> i32 {
    let checked = about(&Host::wsl(distro)).and_then(|about| {
        println!("{about}");
        Ok(RUNTIME.block_on(check_files(distro))?)
    });
    match checked {
        Ok(files) => {
            println!("{files}");
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

/// Uses files in a new folder in `/tmp` as the app does, and removes it.
async fn check_files(distro: &str) -> Result<String, FileError> {
    let places = places();
    let name = format!("xscode-check-{}", std::process::id());
    let folder = Path::new(r"\\wsl.localhost")
        .join(distro)
        .join("tmp")
        .join(name);
    places.create_folder(&folder.join("src")).await?;
    let checked = check_files_in(&places, &folder).await;
    places.delete(&folder, false).await?;
    checked
}

async fn check_files_in(places: &Places, folder: &Path) -> Result<String, FileError> {
    let wrong = |what: &str| FileError::Other(format!("{what} is not as it was written"));
    let watch = places.watch(folder, &[])?;
    // The first changes say that it is watched.
    let stopped = || FileError::Other("The watching stopped.".into());
    watch.next().await.ok_or_else(stopped)??;

    // Windows allows neither the `:` nor two names that differ only in case.
    let file = folder.join("src").join("a\u{f03a}b.txt");
    let started = Instant::now();
    let any = WriteOptions::default();
    let stat = places.write(&file, b"text".to_vec(), any).await?;
    let written = started.elapsed();
    let seen = async {
        while let Some(changes) = watch.next().await {
            let added = |change: &backend::FileChange| {
                change.path == file && change.kind == ChangeKind::Added
            };
            if changes?.iter().any(added) {
                return Ok(());
            }
        }
        Err(stopped())
    };
    let seen = tokio::time::timeout(Duration::from_secs(10), seen).await;
    seen.map_err(|_| FileError::Other("The change did not come.".into()))??;
    let noticed = started.elapsed();

    let content = places.read(&file).await?;
    if content.bytes != b"text" || content.stat != stat {
        return Err(wrong("The file"));
    }
    let upper = folder.join("src").join("A\u{f03a}B.txt");
    places.copy(&file, &upper, false).await?;
    if places.list(&folder.join("src")).await?.len() != 2 {
        return Err(wrong("The folder"));
    }
    Ok(format!(
        "files work: written in {} ms, noticed after {} ms",
        written.as_millis(),
        noticed.as_millis()
    ))
}

fn about(host: &Host) -> Result<String, Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let about = runtime.block_on(async {
        let agent = connect(host, &AGENT, env!("CARGO_PKG_VERSION")).await?;
        let about = agent.call(&About {}).await?;
        let version = &agent.agent().version;
        Ok(format!(
            "agent {version} on {}, {}",
            about.system, about.program
        ))
    });
    // A thread of tokio may still read from the host. Dropping the runtime would wait for it.
    runtime.shutdown_background();
    about
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{AGENT, Host, about};

    /// `ping` goes on for 25 seconds after the host has ended, and keeps its output open.
    #[test]
    #[cfg(windows)]
    fn a_program_that_the_host_leaves_behind_does_not_hold_up_the_error() {
        let started = Instant::now();
        let host = Host::new("cmd", &["/d", "/c", "start /b ping -n 25 127.0.0.1 & rem"]);
        assert!(about(&host).is_err());
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn the_app_carries_a_program_for_linux() {
        assert_eq!(&AGENT.bytes[..4], b"\x7fELF");
        // 64 bits, and x86_64 as its machine.
        assert_eq!((AGENT.bytes[4], AGENT.bytes[18]), (2, 62));
        let version = format!("{}-", env!("CARGO_PKG_VERSION"));
        let hash = AGENT.id.strip_prefix(&version).unwrap();
        assert_eq!(hash.len(), 12, "{hash}");
    }
}
