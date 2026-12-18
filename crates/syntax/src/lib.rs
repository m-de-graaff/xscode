//! Highlighting, folding, brackets and sticky scroll, from tree-sitter.

mod brackets;
mod folds;
mod highlight;
mod language;
mod outline;
mod scopes;
mod syntax;

pub use brackets::{Bracket, BracketIds, BracketToken, Brackets};
pub use folds::{Fold, FoldKind, Snapshot};
pub use highlight::{MAX_LINE_CHARS, Span};
pub use language::Language;
pub use outline::Symbol;
pub use scopes::Scope;
pub use syntax::{ParseJob, Parsed, Syntax};
