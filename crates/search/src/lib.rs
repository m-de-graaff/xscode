//! Text search and file-name search, on the ripgrep library crates. Quick open's files come from
//! [`files::FileIndex`]; what both leave out is [`exclude::Excludes`].

pub mod exclude;
pub mod files;
pub mod paths;
pub mod query;
pub mod replace;
pub mod text;

pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS, walk_files};
pub use paths::{Globs, SearchPath, SearchPaths, parse_search_paths};
pub use query::{QueryError, TextMatcher, TextQuery};
pub use replace::ReplacePattern;
pub use text::{
    ContextLine, DEFAULT_MAX_RESULTS, FileResult, OpenText, PreviewOptions, RangeLocation,
    SearchSummary, TextRange, TextSearch, TextSearchMatch, search_text,
};
