//! An app and an agent that talk over a pipe in memory. The service and the tests that say so
//! follow VS Code 1.150.0's `src/vs/base/parts/ipc/test/common/ipc.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation).

use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use backend::protocol::{
    CallError, Cancelled, Connection, ProtocolError, Request, Service, StreamRequest, serve,
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex, split};
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Makes a type a request.
macro_rules! request {
    ($name:ident { $($field:ident: $type:ty),* } => $reply:ty, $error:ty) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        struct $name { $($field: $type),* }

        impl Request for $name {
            const METHOD: &'static str = concat!("test/", stringify!($name));
            type Reply = $reply;
            type Error = $error;
        }
    };
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Oops {
    Nice(String),
}

request!(Marco {} => String, Oops);
request!(Fail { message: String } => (), Oops);
request!(NeverComplete {} => (), Oops);
request!(BuffersLength { buffers: Vec<Vec<u8>> } => usize, Oops);
request!(Fill { size: usize } => Vec<u8>, Oops);
request!(Panic {} => (), Oops);
request!(NotThere {} => (), Oops);
request!(Count { to: u32 } => String, Oops);
request!(CountForEver { blocking: bool } => (), Oops);

impl StreamRequest for Count {
    type Item = u32;
}

impl StreamRequest for CountForEver {
    type Item = u32;
}

/// Says so when it is dropped.
struct OnDrop(flume::Sender<&'static str>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        let _ = self.0.send("dropped");
    }
}

/// What the agent does. `events` tells when a request that never completes starts and stops.
fn service(events: flume::Sender<&'static str>) -> Service {
    let never = events.clone();
    Service::new()
        .on_call(|_: Marco| async { Ok("polo".to_owned()) })
        .on_call(|fail: Fail| async { Err(Oops::Nice(fail.message)) })
        .on_call(move |_: NeverComplete| {
            let events = never.clone();
            async move {
                let _guard = OnDrop(events.clone());
                let _ = events.send("started");
                pending().await
            }
        })
        .on_call(|sent: BuffersLength| async move { Ok(sent.buffers.iter().map(Vec::len).sum()) })
        .on_call(|fill: Fill| async move { Ok(vec![7; fill.size]) })
        .on_call(|_: Panic| async { panic!("a mistake") })
        .on_stream(|count: Count, items| async move {
            for number in 1..=count.to {
                if items.send(&number).await.is_err() {
                    break;
                }
            }
            Ok(format!("counted to {}", count.to))
        })
        .on_stream(move |count: CountForEver, items| {
            let events = events.clone();
            async move {
                if !count.blocking {
                    let _guard = OnDrop(events);
                    for number in 0..=u32::MAX {
                        let _ = items.send(&number).await;
                    }
                    return Ok(());
                }
                let work = move || {
                    let mut number = 0;
                    while items.send_blocking(&number) == Ok(()) {
                        number += 1;
                    }
                    assert_eq!(items.send_blocking(&number), Err(Cancelled));
                    assert!(items.cancelled().load(Ordering::Relaxed));
                    let _ = events.send("stopped");
                };
                tokio::task::spawn_blocking(work).await.unwrap();
                Ok(())
            }
        })
}

struct Talk {
    app: Connection,
    agent: JoinHandle<Result<(), ProtocolError>>,
    events: flume::Receiver<&'static str>,
}

/// An app that is connected to an agent, over a pipe that holds `size` bytes.
async fn talk_over(size: usize) -> Talk {
    let (near, far) = duplex(size);
    let (sender, events) = flume::unbounded();
    let agent = tokio::spawn(async move {
        let (read, write) = split(far);
        serve(read, write, "agent 1", &service(sender)).await
    });
    let (read, write) = split(near);
    let app = Connection::connect(read, write, "app 1").await.unwrap();
    Talk { app, agent, events }
}

async fn talk() -> Talk {
    talk_over(1024).await
}

/// A test that waits for something that does not come fails.
async fn soon<T>(future: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(20), future)
        .await
        .expect("it takes too long")
}

/// VS Code's "call success".
#[tokio::test]
async fn a_call_gives_its_reply() {
    let talk = talk().await;
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
    assert_eq!(talk.app.agent().version, "agent 1");
}

/// VS Code's "call error".
#[tokio::test]
async fn a_call_gives_its_error() {
    let talk = talk().await;
    let fail = Fail {
        message: "nice error".into(),
    };
    assert_eq!(
        soon(talk.app.call(&fail)).await,
        Err(CallError::Failed(Oops::Nice("nice error".into())))
    );
}

/// VS Code's "buffers in arrays".
#[tokio::test]
async fn bytes_go_in_a_request() {
    let talk = talk().await;
    let buffers = vec![vec![1; 2], vec![0xff; 3]];
    assert_eq!(soon(talk.app.call(&BuffersLength { buffers })).await, Ok(5));
}

#[tokio::test]
async fn a_large_reply_comes_through_a_small_pipe() {
    let talk = talk_over(4096).await;
    let size = 5_000_000;
    let reply = soon(talk.app.call(&Fill { size })).await.unwrap();
    assert!(reply == vec![7; size]);
}

#[tokio::test]
async fn a_call_does_not_wait_for_the_one_before_it() {
    let talk = talk().await;
    let mut slow = Box::pin(talk.app.call(&NeverComplete {}));
    let calls: Vec<_> = (0..100).map(|_| talk.app.call(&Marco {})).collect();
    // The last one first: each answer finds its own request.
    for call in calls.into_iter().rev() {
        assert_eq!(soon(call).await.unwrap(), "polo");
    }
    let waited = timeout(Duration::from_millis(10), &mut slow).await;
    assert!(waited.is_err(), "it never completes");
}

#[tokio::test]
async fn a_request_that_the_agent_does_not_know_is_a_fault() {
    let talk = talk().await;
    assert_eq!(
        soon(talk.app.call(&NotThere {})).await,
        Err(CallError::Fault(
            "The agent does not know test/NotThere.".into()
        ))
    );
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
}

/// The same method, with a field that the agent takes for something else.
#[derive(Serialize, Deserialize)]
struct WrongFill {
    size: String,
}

impl Request for WrongFill {
    const METHOD: &'static str = Fill::METHOD;
    type Reply = String;
    type Error = Oops;
}

#[tokio::test]
async fn a_request_that_the_agent_cannot_read_is_a_fault() {
    let talk = talk().await;
    let wrong = WrongFill { size: "big".into() };
    let error = soon(talk.app.call(&wrong)).await.unwrap_err();
    assert!(matches!(error, CallError::Fault(_)), "{error:?}");
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
}

#[tokio::test]
async fn a_panic_of_the_agent_ends_only_its_own_request() {
    let talk = talk().await;
    assert_eq!(
        soon(talk.app.call(&Panic {})).await,
        Err(CallError::Fault("The agent panicked: a mistake".into()))
    );
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
}

#[tokio::test]
async fn a_call_ends_when_the_agent_stops() {
    let talk = talk().await;
    let call = talk.app.call(&NeverComplete {});
    assert_eq!(talk.events.recv_async().await, Ok("started"));
    talk.agent.abort();
    let stopped = "The agent has stopped.".to_owned();
    assert_eq!(soon(call).await, Err(CallError::Closed(stopped.clone())));
    assert_eq!(soon(talk.app.closed()).await, stopped);
    // And one that is made after that.
    let late = soon(talk.app.call(&Marco {})).await;
    assert!(matches!(late, Err(CallError::Closed(_))), "{late:?}");
}

#[tokio::test]
async fn the_agent_stops_when_the_app_lets_go() {
    let talk = talk().await;
    let other = talk.app.clone();
    drop(talk.app);
    assert_eq!(soon(other.call(&Marco {})).await.unwrap(), "polo");
    drop(other);
    assert_eq!(soon(talk.agent).await.unwrap(), Ok(()));
}

#[tokio::test]
async fn bytes_that_make_no_sense_close_the_connection() {
    let (near, far) = duplex(1024);
    let agent = tokio::spawn(babble(far));
    let (read, write) = split(near);
    let app = Connection::connect(read, write, "app 1").await.unwrap();
    let call = soon(app.call(&Marco {})).await;
    let reason = "Unknown kind of message: 255.".to_owned();
    assert_eq!(call, Err(CallError::Closed(reason)));
    drop(agent);
}

#[tokio::test]
async fn a_closed_connection_sends_nothing_more() {
    let (near, far) = duplex(1024);
    let agent = tokio::spawn(babble(far));
    let (read, write) = split(near);
    let app = Connection::connect(read, write, "app 1").await.unwrap();
    let mut agent = agent.await.unwrap();
    soon(app.closed()).await;
    let call = soon(app.call(&Marco {})).await;
    assert!(matches!(call, Err(CallError::Closed(_))), "{call:?}");
    // The agent hears that it ends, also while the app still has the connection.
    let mut said = Vec::new();
    soon(agent.read_to_end(&mut said)).await.unwrap();
    assert_eq!(said.len(), HELLO.len(), "only the hello");
}

#[tokio::test]
async fn waiting_for_the_end_does_not_keep_the_connection_open() {
    let talk = talk().await;
    let closed = talk.app.closed();
    drop(talk.app);
    assert_eq!(soon(talk.agent).await.unwrap(), Ok(()));
    assert_eq!(soon(closed).await, "The agent has stopped.");
}

/// The hello of version 1 of the protocol, for a side that is written by hand.
const HELLO: &[u8] =
    b"\0xscode\n\x19\0\0\0\0\0\0\0\0\0\0\0\0\x82\xa8protocol\x01\xa7version\xa50.1.0";

/// The frame of a request with the id 1.
fn request_1(content: &[u8]) -> Vec<u8> {
    let mut frame = vec![content.len() as u8, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    frame.extend_from_slice(content);
    frame
}

/// An agent that says hello, then nonsense.
async fn babble(mut stream: DuplexStream) -> DuplexStream {
    stream.write_all(HELLO).await.unwrap();
    stream.write_all(&[0, 0, 0, 0, 255]).await.unwrap();
    stream.write_all(&[0; 8]).await.unwrap();
    stream
}

/// VS Code's "cancel call with cancellation token (async)".
#[tokio::test]
async fn dropping_a_call_cancels_it() {
    let talk = talk().await;
    let call = talk.app.call(&NeverComplete {});
    assert_eq!(soon(talk.events.recv_async()).await, Ok("started"));
    drop(call);
    assert_eq!(soon(talk.events.recv_async()).await, Ok("dropped"));
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
}

/// VS Code's "cancel call with cancellation token (sync)": at once, before the agent has it.
#[tokio::test]
async fn a_call_can_be_cancelled_before_it_arrives() {
    let talk = talk().await;
    drop(talk.app.call(&NeverComplete {}));
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
    // It may have started or not, but it does not run any more.
    let events: Vec<_> = talk.events.drain().collect();
    assert!(
        events.is_empty() || events == ["started", "dropped"],
        "{events:?}"
    );
}

#[tokio::test]
async fn an_app_that_is_gone_cancels_what_runs() {
    let (mut near, far) = duplex(1024);
    let (sender, events) = flume::unbounded();
    let agent = tokio::spawn(async move {
        let (read, write) = split(far);
        serve(read, write, "agent 1", &service(sender)).await
    });
    near.write_all(HELLO).await.unwrap();
    near.write_all(&request_1(b"\x12test/NeverComplete\x80"))
        .await
        .unwrap();
    assert_eq!(soon(events.recv_async()).await, Ok("started"));
    drop(near);
    assert_eq!(soon(events.recv_async()).await, Ok("dropped"));
    assert_eq!(soon(agent).await.unwrap(), Ok(()));
}

/// VS Code's "listen to events".
#[tokio::test]
async fn a_stream_gives_its_items_and_then_its_reply() {
    let talk = talk().await;
    let mut count = talk.app.stream(&Count { to: 1000 });
    let mut numbers = Vec::new();
    while let Some(number) = soon(count.next()).await {
        numbers.push(number);
    }
    assert_eq!(numbers, (1..=1000).collect::<Vec<_>>());
    assert_eq!(soon(count.next()).await, None);
    assert_eq!(soon(count.finish()).await.unwrap(), "counted to 1000");
}

#[tokio::test]
async fn the_items_of_a_stream_can_be_skipped() {
    let talk = talk().await;
    let mut count = talk.app.stream(&Count { to: 10 });
    assert_eq!(soon(count.next()).await, Some(1));
    assert_eq!(soon(count.finish()).await.unwrap(), "counted to 10");
}

#[tokio::test]
async fn dropping_a_stream_stops_it() {
    let talk = talk().await;
    let mut count = talk.app.stream(&CountForEver { blocking: false });
    assert_eq!(soon(count.next()).await, Some(0));
    assert_eq!(soon(talk.app.call(&Marco {})).await.unwrap(), "polo");
    drop(count);
    assert_eq!(soon(talk.events.recv_async()).await, Ok("dropped"));
}

#[tokio::test]
async fn dropping_a_stream_stops_the_thread_that_fills_it() {
    let talk = talk().await;
    let mut count = talk.app.stream(&CountForEver { blocking: true });
    assert_eq!(soon(count.next()).await, Some(0));
    drop(count);
    assert_eq!(soon(talk.events.recv_async()).await, Ok("stopped"));
}

#[tokio::test]
async fn a_stream_ends_when_the_agent_stops() {
    let talk = talk().await;
    let mut count = talk.app.stream(&CountForEver { blocking: false });
    assert_eq!(soon(count.next()).await, Some(0));
    talk.agent.abort();
    soon(async { while count.next().await.is_some() {} }).await;
    let end = soon(count.finish()).await;
    assert_eq!(end, Err(CallError::Closed("The agent has stopped.".into())));
}

#[tokio::test]
async fn an_app_that_does_not_read_holds_up_the_agent() {
    let (mut near, far) = duplex(1024);
    let sent = Arc::new(AtomicBool::new(false));
    let done = sent.clone();
    let service = Service::new().on_stream(move |count: Count, items| {
        let done = done.clone();
        async move {
            for number in 1..=count.to {
                let _ = items.send(&number).await;
            }
            done.store(true, Ordering::Relaxed);
            Ok(String::new())
        }
    });
    let agent = tokio::spawn(async move {
        let (read, write) = split(far);
        serve(read, write, "agent 1", &service).await
    });
    near.write_all(HELLO).await.unwrap();
    // Count { to: 100_000 }
    near.write_all(&request_1(b"\x0atest/Count\x81\xa2to\xce\0\x01\x86\xa0"))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!sent.load(Ordering::Relaxed), "it waits for the app");
    assert!(!agent.is_finished());
}
