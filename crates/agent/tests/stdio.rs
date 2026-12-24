//! The agent as a program of its own, which talks over its standard input and output.

use std::process::Stdio;
use std::time::Duration;

use backend::protocol::Connection;
use backend::remote::About;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::time::timeout;

fn agent() -> Child {
    // `scripts/test-linux.ps1` runs this program on another system than the one that built it.
    let program = std::env::var("CARGO_BIN_EXE_agent");
    Command::new(program.unwrap_or_else(|_| env!("CARGO_BIN_EXE_agent").to_owned()))
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap()
}

/// A test that waits for something that does not come fails.
async fn soon<T>(future: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(20), future)
        .await
        .expect("it takes too long")
}

#[tokio::test]
async fn it_says_what_it_is_and_stops_with_the_app() {
    let mut agent = agent();
    let (read, write) = (agent.stdout.take().unwrap(), agent.stdin.take().unwrap());
    let app = soon(Connection::connect(read, write, "app 1"))
        .await
        .unwrap();
    assert_eq!(app.agent().version, env!("CARGO_PKG_VERSION"));

    let about = soon(app.call(&About {})).await.unwrap();
    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    assert_eq!(about.system, system);
    assert!(about.program.contains("agent"), "{}", about.program);

    drop(app);
    assert!(soon(agent.wait()).await.unwrap().success());
}

#[tokio::test]
async fn an_app_that_makes_no_sense_ends_it_with_an_error() {
    let mut agent = agent();
    // The input stays open: the agent does not wait for its end.
    let mut write = agent.stdin.take().unwrap();
    write.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    assert_eq!(soon(agent.wait()).await.unwrap().code(), Some(1));
    let mut said = String::new();
    let mut errors = agent.stderr.take().unwrap();
    soon(errors.read_to_string(&mut said)).await.unwrap();
    assert!(said.contains("GET / HTTP/1.1"), "{said}");
}
