//! Highlighting, folding, brackets and sticky scroll, from tree-sitter.

mod highlight;
mod language;
mod scopes;
mod syntax;

pub use highlight::{MAX_LINE_CHARS, Span};
pub use language::Language;
pub use scopes::Scope;
pub use syntax::{ParseJob, Parsed, Syntax};
