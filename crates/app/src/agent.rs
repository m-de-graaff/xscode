//! The agent that this app carries for the systems it connects to. `build.rs` builds it.

use backend::remote::{About, Agent, Host, connect};

pub const AGENT: Agent = Agent {
    id: env!("AGENT_ID"),
    bytes: include_bytes!(concat!(env!("OUT_DIR"), "/agent")),
};

/// Connects to the agent in a distro and prints what it says about itself, or why there is none.
/// Gives the exit code.
pub fn check_wsl(distro: &str) -> i32 {
    match about(&Host::wsl(distro)) {
        Ok(about) => {
            println!("{about}");
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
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
