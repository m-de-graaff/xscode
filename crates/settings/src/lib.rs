//! The user's `settings.json`, keys and when-clauses, with VS Code 1.150.0's names and defaults.
//! Reads text, not files: the caller finds and reads those.

mod chord;
mod json;
mod values;
mod when;

pub use chord::{Chord, parse_chords};
pub use values::Settings;
pub use when::{Context, When};
