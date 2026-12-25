//! The program that works next to the code, inside WSL and later on other systems. The app starts
//! it with `--stdio` and talks to it over its standard input and output, so nothing else may be
//! printed there.

use std::sync::Arc;

use backend::LocalBackend;
use backend::protocol::{ProtocolError, Service, serve};
use backend::remote::{About, AboutReply, serve_files};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The system and the processor that this agent is built for.
fn system() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// One line that says which agent build is running, and where.
fn banner() -> String {
    format!("agent {VERSION} on {}", system())
}

fn service() -> Service {
    let service = serve_files(Service::new(), Arc::new(LocalBackend));
    service.on_call(|_: About| async {
        let program = std::env::current_exe().map_err(|err| err.to_string())?;
        Ok(AboutReply {
            system: system(),
            program: program.to_string_lossy().into_owned(),
        })
    })
}

/// Answers the app until it lets go.
fn stdio() -> Result<(), ProtocolError> {
    // One thread is enough: work that takes long goes to the threads of `spawn_blocking`.
    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    let served = runtime.block_on(serve(
        tokio::io::stdin(),
        tokio::io::stdout(),
        VERSION,
        &service(),
    ));
    // A thread of tokio may still wait for input. Dropping the runtime would wait for it.
    runtime.shutdown_background();
    served
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_none_or(|arg| arg != "--stdio")
    {
        println!("{}", banner());
        return;
    }
    let code = match stdio() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::banner;

    #[test]
    fn banner_names_version_os_and_arch() {
        let expected = format!(
            "agent {} on {} {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert_eq!(banner(), expected);
    }
}
