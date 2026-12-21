//! Text search and file-name search, on the ripgrep library crates. Quick open's files come from
//! [`files::FileIndex`]; what both leave out is [`exclude::Excludes`].

pub mod exclude;
pub mod files;
pub mod query;

pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS};
pub use query::{QueryError, TextMatcher, TextQuery};
