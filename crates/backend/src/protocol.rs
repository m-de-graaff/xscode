//! What the app and the agent say to each other, over any pair of byte streams: the stdio of
//! `wsl.exe` first, an SSH channel or a socket later.
//!
//! Everything goes in frames (`frame.rs`) whose content is MessagePack (`value.rs`).

#[cfg_attr(not(test), expect(dead_code, reason = "the connection uses it"))]
mod frame;
#[cfg_attr(not(test), expect(dead_code, reason = "the connection uses it"))]
mod value;
