//! The agent on another system: what it can be asked.

use serde::{Deserialize, Serialize};

use crate::protocol::Request;

/// Asks the agent what it is and where it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AboutReply {
    /// The system and the processor: `linux x86_64`.
    pub system: String,
    /// The path of the program of the agent.
    pub program: String,
}

impl Request for About {
    const METHOD: &'static str = "agent/about";
    type Reply = AboutReply;
    type Error = String;
}
