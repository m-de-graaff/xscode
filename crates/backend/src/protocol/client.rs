//! The side that asks: the app.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;

use super::frame::{Frame, FrameReader, Kind, MAX_PAYLOAD, write_queue};
use super::handshake::shake_hands;
use super::{CallError, Hello, PROTOCOL, ProtocolError, Request, StreamRequest, value};

/// A connection to the agent. A clone is the same connection. It closes when all clones are
/// dropped and nothing waits for an answer.
#[derive(Clone)]
pub struct Connection {
    link: Link,
    next_id: Arc<AtomicU64>,
    agent: Arc<Hello>,
}

#[derive(Clone)]
struct Link {
    outgoing: flume::Sender<Frame>,
    waiting: Arc<Waiting>,
}

/// The requests that wait for an answer.
struct Waiting {
    /// `None` when the connection is closed.
    requests: Mutex<Option<HashMap<u64, flume::Sender<Frame>>>>,
    /// Why the connection closed, once it has.
    closed: watch::Sender<Option<String>>,
}

impl Connection {
    /// Shakes hands with the agent at the other end. `version` is that of the app. Call this in a
    /// tokio runtime, which then does the reading and writing. What the connection gives can be
    /// awaited anywhere.
    pub async fn connect<R, W>(
        read: R,
        mut write: W,
        version: &str,
    ) -> Result<Connection, ProtocolError>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let ours = Hello {
            protocol: PROTOCOL,
            version: version.to_owned(),
        };
        let (frames, agent) = shake_hands(read, &mut write, &ours).await?;
        // Without a limit: dropping an answer has to send its Cancel at once.
        let (outgoing, queue) = flume::unbounded();
        let waiting = Arc::new(Waiting {
            requests: Mutex::new(Some(HashMap::new())),
            closed: watch::Sender::new(None),
        });
        let writing = waiting.clone();
        tokio::spawn(async move {
            let mut closed = writing.closed.subscribe();
            let written = tokio::select! {
                written = write_queue(write, queue) => written,
                // Nobody hears the answers any more. The agent stops when its input ends.
                _ = closed.wait_for(Option::is_some) => return,
            };
            if let Err(error) = written {
                writing.close(error.to_string());
            }
        });
        tokio::spawn(receive(frames, waiting.clone()));
        Ok(Connection {
            link: Link { outgoing, waiting },
            next_id: Arc::new(AtomicU64::new(1)),
            agent: Arc::new(agent),
        })
    }

    /// What the agent said about itself.
    pub fn agent(&self) -> &Hello {
        &self.agent
    }

    /// Whether it is closed: every request then fails.
    pub fn is_closed(&self) -> bool {
        self.link.waiting.closed.borrow().is_some()
    }

    /// Sends a request now, and gives its reply. Dropping the future cancels the request.
    pub fn call<T: Request>(
        &self,
        request: &T,
    ) -> impl Future<Output = Result<T::Reply, CallError<T::Error>>> + Send + use<T> {
        self.send(request).finish()
    }

    /// Sends a request now, and gives its answer in parts. Dropping the answer cancels the
    /// request.
    pub fn stream<T: StreamRequest>(&self, request: &T) -> Answers<T> {
        self.send(request)
    }

    /// Waits until the connection is closed, and says why. The future does not keep the connection
    /// open.
    pub fn closed(&self) -> impl Future<Output = String> + Send + use<> {
        let mut closed = self.link.waiting.closed.subscribe();
        async move {
            // The task that reads has the sender until it has given the reason.
            let reason = closed.wait_for(Option::is_some).await;
            reason.ok().and_then(|r| r.clone()).unwrap_or_default()
        }
    }

    fn send<T: Request>(&self, request: &T) -> Answers<T> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, frames) = flume::unbounded();
        let mut answers = Answers {
            id,
            frames,
            link: self.link.clone(),
            end: None,
        };
        match payload(request) {
            Ok(payload) => {
                // First the place for the answer, then the request. When the connection is closed
                // the sender is dropped here, and `frames` says so.
                if self.link.waiting.add(id, sender) {
                    let _ = self.link.outgoing.send(Frame {
                        kind: Kind::Request,
                        id,
                        payload,
                    });
                }
            }
            Err(reason) => answers.end = Some(Err(CallError::Fault(reason))),
        }
        answers
    }
}

/// The method, with its size before it, and the request.
fn payload<T: Request>(request: &T) -> Result<Vec<u8>, String> {
    let method = T::METHOD.as_bytes();
    let size = u8::try_from(method.len()).map_err(|err| err.to_string())?;
    let mut payload = vec![size];
    payload.extend_from_slice(method);
    value::write(&mut payload, request).map_err(|err| err.to_string())?;
    if payload.len() > MAX_PAYLOAD {
        return Err(format!(
            "The request is too large: {} bytes.",
            payload.len()
        ));
    }
    Ok(payload)
}

/// Gives each answer to the request it belongs to, until the connection closes.
async fn receive<R: AsyncRead + Unpin>(mut frames: FrameReader<R>, waiting: Arc<Waiting>) {
    let reason = loop {
        match frames.next().await {
            Ok(Some(frame)) if frame.kind >= Kind::Item => waiting.answer(frame),
            Ok(Some(frame)) => break format!("The agent sent a {:?}.", frame.kind),
            Ok(None) => break "The agent has stopped.".to_owned(),
            Err(error) => break error.to_string(),
        }
    };
    waiting.close(reason);
}

impl Waiting {
    /// Whether the connection is still open.
    fn add(&self, id: u64, sender: flume::Sender<Frame>) -> bool {
        let mut requests = self.lock();
        let Some(requests) = &mut *requests else {
            return false;
        };
        requests.insert(id, sender);
        true
    }

    /// Whether the request was still waiting.
    fn remove(&self, id: u64) -> bool {
        self.lock()
            .as_mut()
            .is_some_and(|requests| requests.remove(&id).is_some())
    }

    /// An answer that nobody waits for was on its way when its request was cancelled.
    fn answer(&self, frame: Frame) {
        let mut requests = self.lock();
        let Some(requests) = &mut *requests else {
            return;
        };
        let sender = match frame.kind {
            Kind::Item => requests.get(&frame.id).cloned(),
            _ => requests.remove(&frame.id),
        };
        if let Some(sender) = sender {
            let _ = sender.send(frame);
        }
    }

    /// The first reason stays. Who knows the reason can add nothing more, so both happen under the
    /// lock.
    fn close(&self, reason: String) {
        let mut requests = self.lock();
        self.closed.send_if_modified(|closed| {
            let first = closed.is_none();
            if first {
                *closed = Some(reason);
            }
            first
        });
        requests.take();
    }

    fn reason(&self) -> String {
        self.closed.borrow().clone().unwrap_or_default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<HashMap<u64, flume::Sender<Frame>>>> {
        self.requests.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The answer to a request, as it comes in. Dropping it cancels the request.
pub struct Answers<T: Request> {
    id: u64,
    frames: flume::Receiver<Frame>,
    link: Link,
    /// The last of the answer, once it is there.
    end: Option<Result<T::Reply, CallError<T::Error>>>,
}

impl<T: Request> Answers<T> {
    /// Waits for the reply, and skips the items that were not taken.
    pub async fn finish(mut self) -> Result<T::Reply, CallError<T::Error>> {
        loop {
            if let Some(end) = self.end.take() {
                return end;
            }
            self.receive().await;
        }
    }

    /// Waits for the next frame. The content of an item, or `None` when this was the end.
    async fn receive(&mut self) -> Option<Vec<u8>> {
        let Ok(frame) = self.frames.recv_async().await else {
            self.end = Some(Err(CallError::Closed(self.link.waiting.reason())));
            return None;
        };
        self.end = Some(match frame.kind {
            Kind::Item => return Some(frame.payload),
            Kind::Reply => value::read(&frame.payload).map_err(fault),
            Kind::Error => Err(value::read(&frame.payload).map_or_else(fault, CallError::Failed)),
            _ => Err(value::read(&frame.payload).map_or_else(fault, CallError::Fault)),
        });
        None
    }
}

impl<T: StreamRequest> Answers<T> {
    /// Waits for the next item. `None` when there are no more; [`Answers::finish`] then has the
    /// reply, or says what went wrong. Dropping the future loses no item.
    pub async fn next(&mut self) -> Option<T::Item> {
        if self.end.is_some() {
            return None;
        }
        let item = self.receive().await?;
        match value::read(&item) {
            Ok(item) => Some(item),
            Err(error) => {
                self.end = Some(Err(fault(error)));
                None
            }
        }
    }
}

impl<T: Request> Drop for Answers<T> {
    fn drop(&mut self) {
        if self.link.waiting.remove(self.id) {
            let _ = self.link.outgoing.send(Frame {
                kind: Kind::Cancel,
                id: self.id,
                payload: Vec::new(),
            });
        }
    }
}

fn fault<E>(error: rmp_serde::decode::Error) -> CallError<E> {
    CallError::Fault(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_added_once_the_reason_is_known() {
        for _ in 0..2000 {
            let waiting = Waiting {
                requests: Mutex::new(Some(HashMap::new())),
                closed: watch::Sender::new(None),
            };
            std::thread::scope(|scope| {
                scope.spawn(|| waiting.close("The agent has stopped.".into()));
                while waiting.closed.borrow().is_none() {
                    std::hint::spin_loop();
                }
                assert!(!waiting.add(1, flume::unbounded().0));
            });
        }
    }
}
