//! The side that answers: the agent.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::task::{AbortHandle, Id, JoinError, JoinSet};

use super::frame::{Frame, Kind, MAX_PAYLOAD, write_queue};
use super::handshake::shake_hands;
use super::{Hello, PROTOCOL, ProtocolError, Request, value};

/// How many frames wait to be written before those who make more have to wait.
const QUEUE: usize = 64;

/// The last frame of the answer to a request.
type Answer = Pin<Box<dyn Future<Output = Frame> + Send>>;

/// Takes the id, the content of the frame with the place where the request starts.
type Handler = Box<dyn Fn(u64, Vec<u8>, usize) -> Answer + Send + Sync>;

/// The requests that the agent answers.
#[derive(Default)]
pub struct Service {
    handlers: HashMap<&'static str, Handler>,
}

impl Service {
    pub fn new() -> Self {
        Service::default()
    }

    /// Answers a request with `handler`. When the request is cancelled, its future is dropped where
    /// it waits. Work that takes long and does not wait belongs in `tokio::task::spawn_blocking`.
    pub fn on_call<T, F, Fut>(mut self, handler: F) -> Self
    where
        T: Request,
        F: Fn(T) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T::Reply, T::Error>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.handlers.insert(
            T::METHOD,
            Box::new(move |id, payload, start| {
                let handler = handler.clone();
                Box::pin(async move {
                    match value::read::<T>(&payload[start..]) {
                        Ok(request) => answer::<T>(id, handler(request).await),
                        Err(error) => fault(id, &error.to_string()),
                    }
                })
            }),
        );
        self
    }

    fn start(&self, frame: Frame) -> Answer {
        let id = frame.id;
        let Some((method, start)) = method(&frame.payload) else {
            return Box::pin(async move { fault(id, "The request has no method.") });
        };
        match self.handlers.get(method) {
            Some(handler) => handler(id, frame.payload, start),
            None => {
                let text = format!("The agent does not know {method}.");
                Box::pin(async move { fault(id, &text) })
            }
        }
    }
}

/// The method of a request, and where the request itself starts.
fn method(payload: &[u8]) -> Option<(&str, usize)> {
    let end = 1 + usize::from(*payload.first()?);
    let method = std::str::from_utf8(payload.get(1..end)?).ok()?;
    Some((method, end))
}

fn answer<T: Request>(id: u64, result: Result<T::Reply, T::Error>) -> Frame {
    match result {
        Ok(reply) => frame(Kind::Reply, id, &reply),
        Err(error) => frame(Kind::Error, id, &error),
    }
    .unwrap_or_else(|error| fault(id, &error))
}

fn fault(id: u64, text: &str) -> Frame {
    frame(Kind::Fault, id, &text).expect("a text can always be written")
}

fn frame<T: Serialize>(kind: Kind, id: u64, content: &T) -> Result<Frame, String> {
    let mut payload = Vec::new();
    value::write(&mut payload, content).map_err(|err| err.to_string())?;
    if payload.len() > MAX_PAYLOAD {
        return Err(format!("The answer is too large: {} bytes.", payload.len()));
    }
    Ok(Frame { kind, id, payload })
}

/// Shakes hands with the app at the other end and answers its requests, many at the same time,
/// until it closes the connection. `version` is that of the agent. What still runs then is
/// cancelled. Call this in a tokio runtime.
pub async fn serve<R, W>(
    read: R,
    mut write: W,
    version: &str,
    service: &Service,
) -> Result<(), ProtocolError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let ours = Hello {
        protocol: PROTOCOL,
        version: version.to_owned(),
    };
    let (mut frames, _) = shake_hands(read, &mut write, &ours).await?;
    let (outgoing, queue) = flume::bounded(QUEUE);
    // Both are cancelled when this function returns.
    let mut writer = JoinSet::new();
    writer.spawn(write_queue(write, queue));
    let mut running = Running::default();
    loop {
        tokio::select! {
            frame = frames.next() => match frame? {
                Some(frame) if frame.kind == Kind::Request => {
                    let id = frame.id;
                    let answer = service.start(frame);
                    let outgoing = outgoing.clone();
                    running.start(id, async move {
                        let _ = outgoing.send_async(answer.await).await;
                    });
                }
                Some(frame) if frame.kind == Kind::Cancel => running.cancel(frame.id),
                Some(frame) => {
                    return Err(ProtocolError::Broken(format!("The app sent a {:?}.", frame.kind)));
                }
                None => return Ok(()),
            },
            Some(done) = running.tasks.join_next_with_id() => {
                if let Some(fault) = running.done(done) {
                    let _ = outgoing.send_async(fault).await;
                }
            }
            // It only ends early when it fails, as `outgoing` is still here.
            Some(Ok(written)) = writer.join_next() => return Ok(written?),
        }
    }
}

/// The requests that are being answered.
#[derive(Default)]
struct Running {
    tasks: JoinSet<()>,
    ids: HashMap<Id, u64>,
    handles: HashMap<u64, AbortHandle>,
}

impl Running {
    fn start(&mut self, id: u64, task: impl Future<Output = ()> + Send + 'static) {
        let handle = self.tasks.spawn(task);
        self.ids.insert(handle.id(), id);
        self.handles.insert(id, handle);
    }

    /// A request that is already answered is not there any more.
    fn cancel(&mut self, id: u64) {
        if let Some(handle) = self.handles.get(&id) {
            handle.abort();
        }
    }

    /// Forgets a request that is answered or cancelled. Gives the answer of one that panicked.
    fn done(&mut self, done: Result<(Id, ()), JoinError>) -> Option<Frame> {
        let task = match &done {
            Ok((task, ())) => *task,
            Err(error) => error.id(),
        };
        let id = self.ids.remove(&task)?;
        self.handles.remove(&id);
        let error = done.err().filter(JoinError::is_panic)?;
        let panic = error.into_panic();
        let text = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("for no known reason");
        Some(fault(id, &format!("The agent panicked: {text}")))
    }
}
