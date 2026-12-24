//! The agent that this app carries for the systems it connects to. `build.rs` builds it.

use backend::remote::{About, Agent, Host, connect};

pub const AGENT: Agent = Agent {
    id: env!("AGENT_ID"),
    bytes: include_bytes!(concat!(env!("OUT_DIR"), "/agent")),
};

/// Connects to the agent in a distro and prints what it says about itself, or why there is none.
/// Gives the exit code.
pub fn check_wsl(distro: &str) -> i32 {
    match about(distro) {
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

fn about(distro: &str) -> Result<String, Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let agent = connect(&Host::wsl(distro), &AGENT, env!("CARGO_PKG_VERSION")).await?;
        let about = agent.call(&About {}).await?;
        let version = &agent.agent().version;
        Ok(format!(
            "agent {version} on {}, {}",
            about.system, about.program
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::AGENT;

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
