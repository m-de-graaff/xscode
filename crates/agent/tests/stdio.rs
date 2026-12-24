//! The agent as a program of its own, which talks over its standard input and output.

use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use backend::protocol::Connection;
use backend::remote::About;
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy, duplex};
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

/// The app stops listening, and does not close the input of the agent.
#[tokio::test]
async fn it_stops_when_nobody_hears_its_answers() {
    let mut agent = agent();
    let (mut output, mut input) = (agent.stdout.take().unwrap(), agent.stdin.take().unwrap());
    // The app talks to these pipes, so that it does not notice.
    let (app_read, mut to_app) = duplex(4096);
    let (app_write, mut from_app) = duplex(4096);
    let last = Arc::new(AtomicBool::new(false));
    let is_last = last.clone();
    let hear = tokio::spawn(async move {
        let mut buffer = [0; 4096];
        loop {
            let size = output.read(&mut buffer).await.unwrap();
            if is_last.load(Ordering::Relaxed) {
                // No read is waiting now. One would keep the pipe open on Windows.
                drop(output);
                to_app.write_all(&buffer[..size]).await.unwrap();
                return to_app;
            }
            to_app.write_all(&buffer[..size]).await.unwrap();
        }
    });
    tokio::spawn(async move {
        let _ = copy(&mut from_app, &mut input).await;
        std::future::pending::<()>().await;
    });
    let app = soon(Connection::connect(app_read, app_write, "app 1"))
        .await
        .unwrap();
    last.store(true, Ordering::Relaxed);
    soon(app.call(&About {})).await.unwrap();
    let _to_app = hear.await.unwrap();

    // The call goes on until the end: a cancelled one is input for the agent, which wakes it.
    tokio::select! {
        status = soon(agent.wait()) => assert_eq!(status.unwrap().code(), Some(1)),
        answer = app.call(&About {}) => panic!("{answer:?}"),
    }
}
