//! What the app and the agent say to each other, over any pair of byte streams: the stdio of
//! `wsl.exe` first, an SSH channel or a socket later.
//!
//! Everything goes in frames (`frame.rs`) whose content is MessagePack (`value.rs`).

#[cfg_attr(not(test), expect(dead_code, reason = "the connection uses it"))]
mod frame;
#[cfg_attr(not(test), expect(dead_code, reason = "the connection uses it"))]
mod handshake;
#[cfg_attr(not(test), expect(dead_code, reason = "the connection uses it"))]
mod value;

pub use handshake::{Hello, PROTOCOL};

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
