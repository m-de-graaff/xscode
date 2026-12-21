//! Highlighting, folding, brackets and sticky scroll, from tree-sitter.

mod brackets;
mod folds;
mod highlight;
mod language;
mod language_ids;
mod outline;
mod scopes;
mod syntax;

pub use brackets::{Bracket, BracketIds, BracketToken, Brackets};
pub use folds::{Fold, FoldKind, Snapshot};
pub use highlight::{MAX_LINE_CHARS, Span};
pub use language::Language;
pub use language_ids::{
    Association, LanguageIds, PLAINTEXT_LANGUAGE_ID, UNKNOWN_LANGUAGE_ID, first_line, language_id,
    language_name, languages,
};
pub use outline::{Symbol, SymbolKind};
pub use scopes::Scope;
pub use syntax::{ParseJob, Parsed, Syntax};
