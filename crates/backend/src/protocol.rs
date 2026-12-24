//! What the app and the agent say to each other, over any pair of byte streams: the stdio of
//! `wsl.exe` first, an SSH channel or a socket later. Follows VS Code 1.150.0's
//! `src/vs/base/parts/ipc/common/ipc.ts` (MIT, Copyright (c) Microsoft Corporation): requests with
//! ids, whose answers come in any order, and which can be cancelled.
//!
//! Both sides start with a [`Hello`], and go on only when they speak the same
//! [`PROTOCOL`]. The app then sends requests over a [`Connection`]; the agent answers them with a
//! [`Service`]. What there is to ask is not known here: each request is a type that implements
//! [`Request`], or [`StreamRequest`] when its answer comes in parts.
//!
//! Everything goes in frames (`frame.rs`) whose content is MessagePack (`value.rs`). Closed streams
//! close the connection, and end every request with [`CallError::Closed`].

mod client;
mod frame;
mod handshake;
mod server;
mod value;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub use client::{Answers, Connection};
pub(crate) use handshake::plain_text;
pub use handshake::{Hello, PROTOCOL};
pub use server::{Cancelled, Items, Service, serve};

/// A question to the agent, with what it needs to know in its fields.
pub trait Request: Serialize + DeserializeOwned + Send + 'static {
    /// The name of the request, which no other request has: `files/read`.
    const METHOD: &'static str;
    type Reply: Serialize + DeserializeOwned + Send + 'static;
    type Error: Serialize + DeserializeOwned + Send + 'static;
}

/// A request whose answer comes in parts, before its [`Request::Reply`].
pub trait StreamRequest: Request {
    type Item: Serialize + DeserializeOwned + Send + 'static;
}

/// Why a request has no reply.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallError<E> {
    /// The request was handled, and this is its error.
    #[error("{0}")]
    Failed(E),
    /// The request, or the answer to it, could not be sent, read or handled: a mistake in the app
    /// or the agent.
    #[error("{0}")]
    Fault(String),
    /// The connection was closed before the reply came, for this reason. Whether the request was
    /// carried out is not known.
    #[error("The connection was closed. {0}")]
    Closed(String),
}

/// Why there is no connection, or not any more.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    /// The other side does not speak this protocol. This is the start of what it said instead,
    /// such as an error of the shell.
    #[error("The other side is not an agent. It says: {0}")]
    NotAnAgent(String),
    #[error("This side speaks version {ours} of the protocol, and the other side {theirs}.")]
    Version { ours: u32, theirs: u32 },
    #[error("The connection failed. {0}")]
    Broken(String),
}

impl From<std::io::Error> for ProtocolError {
    fn from(error: std::io::Error) -> Self {
        ProtocolError::Broken(error.to_string())
    }
}
