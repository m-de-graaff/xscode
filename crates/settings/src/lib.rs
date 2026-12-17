//! The user's `settings.json`, with VS Code 1.150.0's keys and defaults. Reads text, not files: the
//! caller finds and reads those.

mod json;
mod values;

pub use values::Settings;
