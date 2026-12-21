//! Text search: the files of the folder (or the search paths) walked on every core and each
//! searched with ripgrep's searcher, the files that match streamed back as they are found. Follows
//! VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation): `searchService.ts`
//! (`textSearchSplitSyncAsync`: the open editors' text is searched first and stands in for what
//! is on disk), `ripgrepTextSearchEngine.ts` (what is searched and how a match becomes a result,
//! `--max-count`, binary files skipped) and `search.ts` (`TextSearchMatch`: the preview of a match
//! on one long line, `DEFAULT_MAX_SEARCH_RESULTS`). Lines are counted from 0 and columns in
//! characters, as the editor counts them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use grep_matcher::{LineTerminator, Matcher};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use settings::GlobMap;

use crate::files::{FileSearchOptions, walk_files};
use crate::paths::{Globs, SearchPaths};
use crate::query::{QueryError, TextMatcher, TextQuery};

/// `DEFAULT_MAX_SEARCH_RESULTS`, `search.maxResults`'s default.
pub const DEFAULT_MAX_RESULTS: usize = 20_000;

const ELIDED_PREFIX: &str = "⟪ ";
const ELIDED_SUFFIX: &str = " characters skipped ⟫";
/// `SEARCH_ELIDED_MIN_LEN`.
const ELIDED_MIN_LEN: usize = (2 + 21 + 5) * 2;

/// Where a match is: lines from 0, columns in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextRange {
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

impl TextRange {
    pub fn new(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Self {
        Self {
            start_line,
            start_column,
            end_line,
            end_column,
        }
    }

    /// `OneLineRange`.
    pub fn one_line(line: usize, start_column: usize, end_column: usize) -> Self {
        Self::new(line, start_column, line, end_column)
    }
}

/// A match in the file, and where it is in the preview text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeLocation {
    pub source: TextRange,
    pub preview: TextRange,
}

/// `ITextSearchPreviewOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewOptions {
    pub match_lines: usize,
    pub chars_per_line: usize,
}

impl PreviewOptions {
    /// What the search view asks for: one line, 10,000 characters for a regular expression (so
    /// that `$1` in a replacement can be worked out), 1,000 for text.
    pub fn for_view(is_regex: bool) -> Self {
        Self {
            match_lines: 1,
            chars_per_line: if is_regex { 10_000 } else { 1_000 },
        }
    }
}

/// `TextSearchMatch`: one line (or the lines of a match over several), with its matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSearchMatch {
    pub preview_text: String,
    pub ranges: Vec<RangeLocation>,
}

impl TextSearchMatch {
    /// `new TextSearchMatch(text, ranges, previewOptions)`. With one line of preview asked for and
    /// all ranges on one line, the line is cut to the matches, with what is skipped between them
    /// said in the text.
    pub fn new(text: &str, ranges: &[TextRange], preview: Option<PreviewOptions>) -> Self {
        let single_line = ranges.iter().all(|range| {
            range.start_line == ranges[0].start_line && range.end_line == range.start_line
        });
        match preview {
            Some(options) if options.match_lines == 1 && single_line && !ranges.is_empty() => {
                let text: Vec<char> = n_lines(text, 1).chars().collect();
                let slice = |from: usize, to: usize| -> String {
                    text[from.min(text.len())..to.min(text.len())]
                        .iter()
                        .collect()
                };
                let mut result = String::new();
                let (mut shift, mut last_end) = (0isize, 0usize);
                let leading = options.chars_per_line / 5;
                let mut locations = Vec::with_capacity(ranges.len());
                for range in ranges {
                    let preview_start = range.start_column.saturating_sub(leading);
                    let preview_end = range.start_column + options.chars_per_line;
                    if preview_start > last_end + leading + ELIDED_MIN_LEN {
                        let elision =
                            format!("{ELIDED_PREFIX}{}{ELIDED_SUFFIX}", preview_start - last_end);
                        result.push_str(&elision);
                        result.push_str(&slice(preview_start, preview_end));
                        shift +=
                            preview_start as isize - (last_end + elision.chars().count()) as isize;
                    } else {
                        result.push_str(&slice(last_end, preview_end));
                    }
                    last_end = preview_end;
                    let column = |column: usize| (column as isize - shift).max(0) as usize;
                    locations.push(RangeLocation {
                        source: *range,
                        preview: TextRange::one_line(
                            0,
                            column(range.start_column),
                            column(range.end_column),
                        ),
                    });
                }
                Self {
                    preview_text: result,
                    ranges: locations,
                }
            }
            _ => {
                let first = ranges.first().map_or(0, |range| range.start_line);
                Self {
                    preview_text: text.to_owned(),
                    ranges: ranges
                        .iter()
                        .map(|range| RangeLocation {
                            source: *range,
                            preview: TextRange::new(
                                range.start_line - first,
                                range.start_column,
                                range.end_line - first,
                                range.end_column,
                            ),
                        })
                        .collect(),
                }
            }
        }
    }
}

/// `getNLines`: the first `n` lines, without their line break.
fn n_lines(text: &str, n: usize) -> &str {
    if n == 0 {
        return "";
    }
    let mut end = None;
    let mut left = n;
    for (at, _) in text.match_indices('\n') {
        left -= 1;
        if left == 0 {
            end = Some(at);
            break;
        }
    }
    match end {
        None => text,
        Some(at) => text[..at].strip_suffix('\r').unwrap_or(&text[..at]),
    }
}

/// A line shown around the matches: `ITextSearchContext`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextLine {
    pub line: usize,
    pub text: String,
}

/// The matches in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    pub path: PathBuf,
    pub matches: Vec<TextSearchMatch>,
    pub context: Vec<ContextLine>,
}

impl FileResult {
    /// How many matches: each range counts.
    pub fn count(&self) -> usize {
        self.matches.iter().map(|m| m.ranges.len()).sum()
    }
}

/// An editor's text, searched in place of its file on disk. Untitled text has a path of its own
/// that is no file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenText {
    pub path: PathBuf,
    pub text: String,
}

/// What to search for and where.
#[derive(Debug, Clone)]
pub struct TextSearch {
    pub query: TextQuery,
    /// The folder open in the window, `None` for none: then only the open editors are searched.
    pub folder: Option<PathBuf>,
    /// "files to include".
    pub includes: SearchPaths,
    /// "files to exclude".
    pub excludes: SearchPaths,
    /// The search view's "Use Exclude Settings and Ignore Files".
    pub use_excludes_and_ignore_files: bool,
    /// "Search Only in Open Editors".
    pub only_open_editors: bool,
    /// `files.exclude`, `search.exclude` and the ignore-file settings.
    pub files: FileSearchOptions,
    /// `search.maxResults`; `None` for no limit.
    pub max_results: Option<usize>,
    pub preview: PreviewOptions,
    /// Lines shown before and after each match: the search editor's context lines.
    pub context_lines: usize,
}

impl TextSearch {
    /// A search of `folder` with the view's defaults.
    pub fn new(query: TextQuery, folder: Option<PathBuf>, files: FileSearchOptions) -> Self {
        let preview = PreviewOptions::for_view(query.is_regex);
        Self {
            query,
            folder,
            includes: SearchPaths::default(),
            excludes: SearchPaths::default(),
            use_excludes_and_ignore_files: true,
            only_open_editors: false,
            files,
            max_results: Some(DEFAULT_MAX_RESULTS),
            preview,
            context_lines: 0,
        }
    }
}

/// How a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchSummary {
    /// `search.maxResults` was reached: there may be more.
    pub limit_hit: bool,
    /// It was cancelled.
    pub cancelled: bool,
    pub files: usize,
    pub matches: usize,
}

/// `text` without `prefix`, their characters compared by their lowercase forms. Compared a
/// character at a time, since a lowercase form can take more bytes than the character ('İ').
fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let mut rest = text.chars();
    for expected in prefix.chars() {
        let found = rest.next()?;
        if !found.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
    }
    Some(rest.as_str())
}

/// Which files the includes and excludes let through, relative to the folder searched.
struct Filter {
    folder: Option<PathBuf>,
    /// The folders to search, with the globs below each that a file must match.
    roots: Vec<(PathBuf, Globs)>,
    include_anywhere: Globs,
    exclude_anywhere: Globs,
    /// Folders excluded whole, and folders with globs excluded below them.
    exclude_roots: Vec<(PathBuf, Globs)>,
    ignore_case: bool,
}

impl Filter {
    fn new(search: &TextSearch) -> Self {
        let ignore_case = search.files.ignore_case;
        let roots = if search.includes.search_paths.is_empty() {
            search
                .folder
                .iter()
                .map(|folder| (folder.clone(), Globs::new(&[], ignore_case)))
                .collect()
        } else {
            search
                .includes
                .search_paths
                .iter()
                .map(|path| (path.path.clone(), Globs::new(&path.patterns, ignore_case)))
                .collect()
        };
        Self {
            folder: search.folder.clone(),
            roots,
            include_anywhere: Globs::new(&search.includes.patterns, ignore_case),
            exclude_anywhere: Globs::new(&search.excludes.patterns, ignore_case),
            exclude_roots: search
                .excludes
                .search_paths
                .iter()
                .map(|path| (path.path.clone(), Globs::new(&path.patterns, ignore_case)))
                .collect(),
            ignore_case,
        }
    }

    /// The path below `base`, `/` between its parts.
    fn relative(&self, base: &Path, path: &Path) -> Option<String> {
        if self.ignore_case {
            let base = base.to_string_lossy().replace('\\', "/");
            let full = path.to_string_lossy().replace('\\', "/");
            let rest = strip_prefix_ignoring_case(&full, base.trim_end_matches('/'))?;
            if !(rest.is_empty() || rest.starts_with('/')) {
                return None;
            }
            Some(rest.trim_start_matches('/').to_owned())
        } else {
            let rest = path.strip_prefix(base).ok()?;
            Some(rest.to_string_lossy().replace('\\', "/"))
        }
    }

    fn allows(&self, path: &Path) -> bool {
        let included = self.roots.iter().any(|(root, globs)| {
            let Some(relative) = self.relative(root, path) else {
                return false;
            };
            if globs.is_empty() && self.include_anywhere.is_empty() {
                return true;
            }
            globs.is_match(&relative) || self.include_anywhere.is_match(&relative)
        });
        // Untitled text and files outside the folder are taken when no search path is named.
        let included = included
            || (self
                .roots
                .iter()
                .all(|(root, _)| Some(root) == self.folder.as_ref())
                && self
                    .folder
                    .as_ref()
                    .is_none_or(|folder| self.relative(folder, path).is_none())
                && (self.include_anywhere.is_empty()
                    || self
                        .include_anywhere
                        .is_match(&path.to_string_lossy().replace('\\', "/"))));
        if !included {
            return false;
        }
        let base = self.folder.as_deref();
        let relative = base
            .and_then(|folder| self.relative(folder, path))
            .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"));
        if self.exclude_anywhere.is_match(&relative) {
            return false;
        }
        !self.exclude_roots.iter().any(|(root, globs)| {
            self.relative(root, path)
                .is_some_and(|below| globs.is_empty() || globs.is_match(&below))
        })
    }
}

/// Searches, calling `on_file` for each file that matches as soon as it is searched, from the
/// threads that search. The open editors' text is searched first, and their files on disk are
/// not. Returns once all files are searched, `search.maxResults` matches were found or `cancel`
/// is set.
pub fn search_text(
    search: &TextSearch,
    open: &[OpenText],
    cancel: &AtomicBool,
    on_file: &(dyn Fn(FileResult) + Sync),
) -> Result<SearchSummary, QueryError> {
    let matcher = TextMatcher::new(&search.query)?;
    let filter = Filter::new(search);
    let state = State {
        search,
        matcher: &matcher,
        cancel,
        on_file,
        stop: AtomicBool::new(false),
        limit_hit: AtomicBool::new(false),
        matches: AtomicUsize::new(0),
        files: AtomicUsize::new(0),
        searchers: Mutex::new(Vec::new()),
    };
    let key = |path: &Path| {
        let text = path.to_string_lossy().replace('\\', "/");
        if search.files.ignore_case {
            text.to_lowercase()
        } else {
            text
        }
    };
    let mut skip = HashSet::new();
    for text in open {
        skip.insert(key(&text.path));
        if !state.running() || !filter.allows(&text.path) {
            continue;
        }
        state.search_bytes(&text.path, text.text.as_bytes());
    }
    if !search.only_open_editors && search.folder.is_some() {
        let mut options = search.files.clone();
        if !search.use_excludes_and_ignore_files {
            options.excludes = GlobMap::default();
            options.use_ignore_files = false;
            options.use_global_ignore_files = false;
            options.use_parent_ignore_files = false;
        }
        // A file below two of the folders to include is walked by both: search it once.
        let walked = (filter.roots.len() > 1).then(|| Mutex::new(HashSet::new()));
        for (root, _) in &filter.roots {
            if !state.running() {
                break;
            }
            // The walk starts at the folder when the root is in it, so that its ignore files count.
            let start = search
                .folder
                .as_ref()
                .filter(|folder| root.starts_with(folder))
                .unwrap_or(root);
            walk_files(
                start,
                std::slice::from_ref(root),
                &options,
                &state.stop,
                &|path| {
                    if !state.running() {
                        state.stop.store(true, Ordering::Relaxed);
                        return;
                    }
                    let path_key = key(path);
                    if skip.contains(&path_key) || !filter.allows(path) {
                        return;
                    }
                    if let Some(walked) = &walked
                        && !walked.lock().unwrap().insert(path_key)
                    {
                        return;
                    }
                    state.search_file(path);
                },
            );
        }
    }
    Ok(SearchSummary {
        limit_hit: state.limit_hit.load(Ordering::Relaxed),
        cancelled: cancel.load(Ordering::Relaxed),
        files: state.files.load(Ordering::Relaxed),
        matches: state.matches.load(Ordering::Relaxed),
    })
}

/// What the threads share while searching.
struct State<'a> {
    search: &'a TextSearch,
    matcher: &'a TextMatcher,
    cancel: &'a AtomicBool,
    on_file: &'a (dyn Fn(FileResult) + Sync),
    /// Set once the limit is reached or the search is cancelled: the walk stops.
    stop: AtomicBool,
    limit_hit: AtomicBool,
    matches: AtomicUsize,
    files: AtomicUsize,
    /// Searchers to reuse: each keeps its buffers.
    searchers: Mutex<Vec<Searcher>>,
}

impl State<'_> {
    fn running(&self) -> bool {
        !self.cancel.load(Ordering::Relaxed) && !self.stop.load(Ordering::Relaxed)
    }

    fn searcher(&self) -> Searcher {
        if let Some(searcher) = self.searchers.lock().ok().and_then(|mut found| found.pop()) {
            return searcher;
        }
        let context = self.search.context_lines;
        SearcherBuilder::new()
            .line_number(true)
            .multi_line(self.search.query.is_multiline)
            .line_terminator(LineTerminator::crlf())
            .binary_detection(BinaryDetection::quit(0))
            .before_context(context)
            .after_context(context)
            .build()
    }

    fn give_back(&self, searcher: Searcher) {
        if let Ok(mut found) = self.searchers.lock() {
            found.push(searcher);
        }
    }

    fn search_file(&self, path: &Path) {
        let mut searcher = self.searcher();
        let mut sink = Collect::new(self);
        // A file that cannot be read is left out, as ripgrep leaves it out.
        let _ = searcher.search_path(self.matcher, path, &mut sink);
        self.give_back(searcher);
        self.report(path, sink);
    }

    fn search_bytes(&self, path: &Path, bytes: &[u8]) {
        let mut searcher = self.searcher();
        let mut sink = Collect::new(self);
        let _ = searcher.search_slice(self.matcher, bytes, &mut sink);
        self.give_back(searcher);
        self.report(path, sink);
    }

    /// Sends what a file had, cut to what is left of the limit.
    fn report(&self, path: &Path, sink: Collect) {
        if sink.binary || sink.matches.is_empty() || !self.running() {
            return;
        }
        let mut result = FileResult {
            path: path.to_owned(),
            matches: sink.matches,
            context: sink.context,
        };
        let count = result.count();
        if let Some(max) = self.search.max_results {
            let before = self.matches.fetch_add(count, Ordering::SeqCst);
            if before >= max {
                self.limit_hit.store(true, Ordering::Relaxed);
                self.stop.store(true, Ordering::Relaxed);
                return;
            }
            // Reaching the limit is not hitting it: only a match past it is.
            if before + count > max {
                let mut left = max - before;
                result.matches.retain_mut(|found| {
                    if left == 0 {
                        return false;
                    }
                    found.ranges.truncate(left);
                    left -= found.ranges.len();
                    true
                });
                self.limit_hit.store(true, Ordering::Relaxed);
                self.matches.store(max, Ordering::SeqCst);
                self.stop.store(true, Ordering::Relaxed);
            }
        } else {
            self.matches.fetch_add(count, Ordering::SeqCst);
        }
        self.files.fetch_add(1, Ordering::Relaxed);
        (self.on_file)(result);
    }
}

/// Collects one file's matches and context lines.
struct Collect<'a> {
    state: &'a State<'a>,
    matches: Vec<TextSearchMatch>,
    context: Vec<ContextLine>,
    binary: bool,
}

impl<'a> Collect<'a> {
    fn new(state: &'a State<'a>) -> Self {
        Self {
            state,
            matches: Vec::new(),
            context: Vec::new(),
            binary: false,
        }
    }
}

/// The text of matched or context lines, without the last line break.
fn lines_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.strip_suffix('\r').unwrap_or(text).to_owned()
}

impl Sink for Collect<'_> {
    type Error = std::io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, Self::Error> {
        if !self.state.running() {
            return Ok(false);
        }
        let bytes = found.bytes();
        let first_line = found.line_number().unwrap_or(1).saturating_sub(1) as usize;
        let mut ranges = Vec::new();
        // Where each match is, as ripgrep's `--json` gives its submatches.
        // An empty match after the last line's break is not one: ripgrep's printer drops it.
        let text_end = bytes.len()
            - usize::from(bytes.ends_with(b"\n"))
            - usize::from(bytes.ends_with(b"\r\n"));
        let _ = self.state.matcher.find_iter(bytes, |m| {
            if m.is_empty() && m.start() > text_end {
                return true;
            }
            let (line, column) = position(bytes, m.start());
            let (end_line, end_column) = position(bytes, m.end());
            ranges.push(TextRange::new(
                first_line + line,
                column,
                first_line + end_line,
                end_column,
            ));
            true
        });
        if ranges.is_empty() {
            return Ok(true);
        }
        let text = lines_text(bytes);
        self.matches.push(TextSearchMatch::new(
            &text,
            &ranges,
            Some(self.state.search.preview),
        ));
        Ok(true)
    }

    fn context(&mut self, _: &Searcher, context: &SinkContext<'_>) -> Result<bool, Self::Error> {
        let line = context.line_number().unwrap_or(1).saturating_sub(1) as usize;
        self.context.push(ContextLine {
            line,
            text: lines_text(context.bytes()),
        });
        Ok(true)
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, Self::Error> {
        self.binary = true;
        Ok(false)
    }
}

/// The line (from the first of `bytes`) and character column of a byte offset.
fn position(bytes: &[u8], offset: usize) -> (usize, usize) {
    let offset = offset.min(bytes.len());
    let before = &bytes[..offset];
    let line = before.iter().filter(|&&b| b == b'\n').count();
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |at| at + 1);
    let column = String::from_utf8_lossy(&before[line_start..])
        .chars()
        .count();
    (line, column)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use settings::Settings;

    use super::*;
    use crate::paths::parse_search_paths;

    // From `search.test.ts`, "TextSearchResult".

    fn one_line(text: &str, result: &TextSearchMatch) {
        assert_eq!(result.ranges.len(), 1);
        let preview = result.ranges[0].preview;
        // `substring`, which stops at the end.
        let chars: Vec<char> = result.preview_text.chars().collect();
        let end = preview.end_column.min(chars.len());
        let found: String = chars[preview.start_column.min(end)..end].iter().collect();
        assert_eq!(found, text);
    }

    const OPTIONS_1: PreviewOptions = PreviewOptions {
        match_lines: 1,
        chars_per_line: 100,
    };

    #[test]
    fn empty_without_and_with_preview_options() {
        let range = TextRange::one_line(5, 0, 0);
        for options in [None, Some(OPTIONS_1)] {
            let result = TextSearchMatch::new("", &[range], options);
            assert_eq!(result.ranges[0].source, range);
            one_line("", &result);
        }
    }

    #[test]
    fn short_without_and_with_preview_options() {
        let range = TextRange::one_line(5, 4, 7);
        for options in [None, Some(OPTIONS_1)] {
            let result = TextSearchMatch::new("foo bar", &[range], options);
            assert_eq!(result.ranges[0].source, range);
            one_line("bar", &result);
        }
    }

    #[test]
    fn leading_trailing_and_middle() {
        let range = TextRange::one_line(5, 25, 28);
        let result =
            TextSearchMatch::new("long text very long text foo", &[range], Some(OPTIONS_1));
        one_line("foo", &result);
        let long = "long text very long text long text very long text long text very long text long text very long text long text very long text";
        let result = TextSearchMatch::new(
            &format!("foo {long}"),
            &[TextRange::one_line(5, 0, 3)],
            Some(OPTIONS_1),
        );
        one_line("foo", &result);
        let result = TextSearchMatch::new(
            "long text very long text long foo text very long text long text very long text long text very long text long text very long text",
            &[TextRange::one_line(5, 30, 33)],
            Some(OPTIONS_1),
        );
        one_line("foo", &result);
    }

    #[test]
    fn truncating_match() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 1,
        };
        let result =
            TextSearchMatch::new("foo bar", &[TextRange::one_line(0, 4, 7)], Some(options));
        one_line("b", &result);
    }

    #[test]
    fn one_line_of_multiline_match() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 10_000,
        };
        let range = TextRange::new(5, 4, 6, 3);
        let result = TextSearchMatch::new("foo bar\nfoo bar", &[range], Some(options));
        assert_eq!(result.ranges[0].source, range);
        assert_eq!(result.preview_text, "foo bar\nfoo bar");
        assert_eq!(result.ranges[0].preview, TextRange::new(0, 4, 1, 3));
    }

    #[test]
    fn compacts_multiple_ranges_on_long_lines() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 10,
        };
        let ranges = [
            TextRange::one_line(5, 4, 7),
            TextRange::one_line(5, 133, 136),
            TextRange::one_line(5, 141, 144),
        ];
        let digits = "1234567890".repeat(12);
        let result = TextSearchMatch::new(
            &format!("foo bar {digits} foo bar baz bar"),
            &ranges,
            Some(options),
        );
        let previews: Vec<TextRange> = result.ranges.iter().map(|r| r.preview).collect();
        assert_eq!(
            previews,
            [
                TextRange::one_line(0, 4, 7),
                TextRange::one_line(0, 42, 45),
                TextRange::one_line(0, 50, 53)
            ]
        );
        assert_eq!(
            result.preview_text,
            "foo bar 123456⟪ 117 characters skipped ⟫o bar baz bar"
        );
    }

    #[test]
    fn trims_line_endings() {
        let range = TextRange::one_line(5, 3, 5);
        let options = Some(PreviewOptions {
            match_lines: 1,
            chars_per_line: 10_000,
        });
        assert_eq!(
            TextSearchMatch::new("foo bar\n", &[range], options).preview_text,
            "foo bar"
        );
        assert_eq!(
            TextSearchMatch::new("foo bar\r\n", &[range], options).preview_text,
            "foo bar"
        );
    }

    // The search itself.

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn search_in(dir: &Path, pattern: &str) -> TextSearch {
        let query = TextQuery::new(pattern, false, false, false, false);
        TextSearch::new(
            query,
            Some(dir.to_owned()),
            FileSearchOptions::new(&Settings::default()),
        )
    }

    /// Runs a search: the results by path relative to the folder, and the summary.
    fn run(search: &TextSearch, open: &[OpenText]) -> (Vec<(String, FileResult)>, SearchSummary) {
        let found = Mutex::new(Vec::new());
        let cancel = AtomicBool::new(false);
        let summary = search_text(search, open, &cancel, &|result| {
            found.lock().unwrap().push(result);
        })
        .unwrap();
        let folder = search.folder.clone().unwrap_or_default();
        let mut found: Vec<(String, FileResult)> = found
            .into_inner()
            .unwrap()
            .into_iter()
            .map(|result| {
                let name = result
                    .path
                    .strip_prefix(&folder)
                    .unwrap_or(&result.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                (name, result)
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        (found, summary)
    }

    fn names(found: &[(String, FileResult)]) -> Vec<&str> {
        found.iter().map(|(name, _)| name.as_str()).collect()
    }

    #[test]
    fn each_line_that_matches_is_a_match_with_its_ranges() {
        let dir = folder(&[
            ("a.txt", "one foo two foo\nnone\r\nFOO end\r\n"),
            ("b.txt", "nothing"),
        ]);
        let (found, summary) = run(&search_in(dir.path(), "foo"), &[]);
        assert_eq!(names(&found), ["a.txt"]);
        let matches = &found[0].1.matches;
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].preview_text, "one foo two foo");
        let sources: Vec<TextRange> = matches[0].ranges.iter().map(|r| r.source).collect();
        assert_eq!(
            sources,
            [TextRange::one_line(0, 4, 7), TextRange::one_line(0, 12, 15)]
        );
        assert_eq!(matches[1].preview_text, "FOO end");
        assert_eq!(matches[1].ranges[0].source, TextRange::one_line(2, 0, 3));
        assert_eq!(summary.matches, 3);
        assert_eq!(summary.files, 1);
        assert!(!summary.limit_hit);
    }

    #[test]
    fn columns_count_characters() {
        let dir = folder(&[("a.txt", "héllo wörld foo")]);
        let (found, _) = run(&search_in(dir.path(), "foo"), &[]);
        assert_eq!(
            found[0].1.matches[0].ranges[0].source,
            TextRange::one_line(0, 12, 15)
        );
    }

    #[test]
    fn a_match_can_span_lines() {
        let dir = folder(&[("a.txt", "x\r\nend\r\nstart y\r\n")]);
        let mut search = search_in(dir.path(), "end\\nstart");
        search.query = TextQuery::new("end\\nstart", true, false, false, false);
        let (found, _) = run(&search, &[]);
        let matched = &found[0].1.matches[0];
        assert_eq!(matched.ranges[0].source, TextRange::new(1, 0, 2, 5));
        assert_eq!(matched.preview_text, "end\r\nstart y");
    }

    #[test]
    fn ignored_and_excluded_files_are_left_out_unless_asked() {
        let dir = folder(&[
            (".gitignore", "built/\n"),
            ("built/a.txt", "foo"),
            ("node_modules/m/a.txt", "foo"),
            ("src/a.txt", "foo"),
            (".hidden/a.txt", "foo"),
        ]);
        let search = search_in(dir.path(), "foo");
        assert_eq!(names(&run(&search, &[]).0), [".hidden/a.txt", "src/a.txt"]);
        let mut all = search.clone();
        all.use_excludes_and_ignore_files = false;
        assert_eq!(
            names(&run(&all, &[]).0),
            [
                ".hidden/a.txt",
                "built/a.txt",
                "node_modules/m/a.txt",
                "src/a.txt"
            ]
        );
    }

    #[test]
    fn files_to_include_and_exclude_narrow_the_search() {
        let dir = folder(&[
            ("src/a.rs", "foo"),
            ("src/b.ts", "foo"),
            ("src/deep/c.rs", "foo"),
            ("docs/d.rs", "foo"),
        ]);
        let mut search = search_in(dir.path(), "foo");
        search.includes = parse_search_paths("*.rs", Some(dir.path()), None);
        assert_eq!(
            names(&run(&search, &[]).0),
            ["docs/d.rs", "src/a.rs", "src/deep/c.rs"]
        );
        search.excludes = parse_search_paths("deep", Some(dir.path()), None);
        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs"]);
        search.includes = parse_search_paths("./src", Some(dir.path()), None);
        search.excludes = parse_search_paths("./src/deep", Some(dir.path()), None);
        assert_eq!(names(&run(&search, &[]).0), ["src/a.rs", "src/b.ts"]);
    }

    #[test]
    fn a_file_below_two_folders_to_include_is_searched_once() {
        let dir = folder(&[("src/a.rs", "foo"), ("src/deep/c.rs", "foo")]);
        let mut search = search_in(dir.path(), "foo");
        // "./src" is a glob below the folder, the other a folder of its own: both walk c.rs.
        let deep = dir.path().join("src/deep");
        let text = format!("./src, {}", deep.display());
        search.includes = parse_search_paths(&text, Some(dir.path()), None);
        assert_eq!(search.includes.search_paths.len(), 2);
        let (found, summary) = run(&search, &[]);
        assert_eq!(names(&found), ["src/a.rs", "src/deep/c.rs"]);
        assert_eq!(summary.matches, 2);
    }

    #[test]
    fn a_path_whose_lowercase_is_longer_is_below_its_folder_when_case_is_ignored() {
        let mut search = search_in(Path::new("C:/proj"), "foo");
        search.files.ignore_case = true;
        let filter = Filter::new(&search);
        // 'İ' is two bytes, its lowercase three.
        assert_eq!(
            filter.relative(Path::new("C:/PROJ"), Path::new("C:/proj/İnfo/a.txt")),
            Some("İnfo/a.txt".to_owned())
        );
        assert_eq!(
            filter.relative(Path::new("C:/İnfo"), Path::new("C:/info/a.txt")),
            None
        );
        assert_eq!(
            filter.relative(Path::new("C:/İnfo"), Path::new("C:/İNFO/Ⱥ/b.txt")),
            Some("Ⱥ/b.txt".to_owned())
        );
        assert_eq!(
            filter.relative(Path::new("C:/proj"), Path::new("C:/project/a.txt")),
            None
        );
    }

    #[test]
    fn binary_files_are_skipped() {
        let dir = folder(&[("a.bin", "foo\0bar"), ("b.txt", "foo")]);
        assert_eq!(names(&run(&search_in(dir.path(), "foo"), &[]).0), ["b.txt"]);
    }

    #[test]
    fn an_open_editors_text_stands_in_for_its_file() {
        let dir = folder(&[("a.txt", "foo"), ("b.txt", "bar")]);
        let open = [
            OpenText {
                path: dir.path().join("a.txt"),
                text: "changed".into(),
            },
            OpenText {
                path: dir.path().join("b.txt"),
                text: "now foo".into(),
            },
            OpenText {
                path: PathBuf::from("Untitled-1"),
                text: "foo untitled".into(),
            },
        ];
        let (found, _) = run(&search_in(dir.path(), "foo"), &open);
        assert_eq!(names(&found), ["Untitled-1", "b.txt"]);
        assert_eq!(found[1].1.matches[0].preview_text, "now foo");

        let mut only_open = search_in(dir.path(), "foo");
        only_open.only_open_editors = true;
        let open = [OpenText {
            path: dir.path().join("b.txt"),
            text: "foo".into(),
        }];
        assert_eq!(names(&run(&only_open, &open).0), ["b.txt"]);
    }

    #[test]
    fn the_search_stops_at_max_results() {
        let dir = folder(&[("a.txt", "foo foo\nfoo\n"), ("b.txt", "foo foo foo")]);
        let mut search = search_in(dir.path(), "foo");
        search.max_results = Some(4);
        let (found, summary) = run(&search, &[]);
        let total: usize = found.iter().map(|(_, result)| result.count()).sum();
        assert_eq!(total, 4);
        assert!(summary.limit_hit);
        assert_eq!(summary.matches, 4);
        // A file that fills the limit exactly does not hit it; the next file with a match does.
        search.max_results = Some(3);
        let (found, summary) = run(&search, &[]);
        assert_eq!(
            found
                .iter()
                .map(|(_, result)| result.count())
                .sum::<usize>(),
            3
        );
        assert!(summary.limit_hit);
        search.max_results = Some(6);
        let (_, summary) = run(&search, &[]);
        assert!(!summary.limit_hit);
    }

    #[test]
    fn a_cancelled_search_reports_nothing_more() {
        let dir = folder(&[("a.txt", "foo")]);
        let search = search_in(dir.path(), "foo");
        let cancel = AtomicBool::new(true);
        let found = AtomicUsize::new(0);
        let summary = search_text(&search, &[], &cancel, &|_| {
            found.fetch_add(1, Ordering::Relaxed);
        })
        .unwrap();
        assert!(summary.cancelled);
        assert_eq!(found.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn context_lines_come_with_the_matches() {
        let dir = folder(&[("a.txt", "one\ntwo\nfoo\nfour\nfive\n")]);
        let mut search = search_in(dir.path(), "foo");
        search.context_lines = 1;
        let (found, _) = run(&search, &[]);
        let context: Vec<(usize, &str)> = found[0]
            .1
            .context
            .iter()
            .map(|line| (line.line, line.text.as_str()))
            .collect();
        assert_eq!(context, [(1, "two"), (3, "four")]);
    }

    #[test]
    fn a_broken_regex_is_an_error() {
        let dir = folder(&[]);
        let mut search = search_in(dir.path(), "a(");
        search.query = TextQuery::new("a(", true, false, false, false);
        let cancel = AtomicBool::new(false);
        assert!(search_text(&search, &[], &cancel, &|_| {}).is_err());
    }
}
