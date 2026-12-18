//! Highlighting, folding, brackets and sticky scroll, from tree-sitter.

mod highlight;
mod language;
mod syntax;

pub use highlight::{Highlight, MAX_LINE_CHARS, Span};
pub use language::Language;
pub use syntax::{ParseJob, Parsed, Syntax};
