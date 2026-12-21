//! The Search view's results: the files that matched, each with its matches, as VS Code 1.150.0's
//! search tree model keeps them (`src/vs/workbench/contrib/search/browser/searchTreeModel/`:
//! `match.ts` for a match's preview and replacement, `fileMatch.ts`, `folderMatch.ts`), ordered as
//! `searchCompare.ts` orders them, and laid out as the rows of the view's list or tree. MIT,
//! Copyright (c) Microsoft Corporation. No GPUI here: the view draws the rows.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use search::{FileResult, ReplacePattern, TextRange};
use settings::{CollapseResults, Lexicographic, SearchSortOrder, SearchViewMode};

use crate::explorer::sort::{compare_extensions, compare_names};

/// `MatchImpl.MAX_PREVIEW_CHARS`.
const MAX_PREVIEW_CHARS: usize = 250;
/// How much of the text before a match a row keeps: `lcut(fullBefore, 26, '…')`.
const BEFORE_CHARS: usize = 26;
/// `search.collapseResults` `auto`: files with fewer matches than this are expanded.
const AUTO_EXPAND_LIMIT: usize = 10;

/// A match's line as a row shows it: the text before (cut), the match, and the text after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub before: String,
    pub full_before: String,
    pub inside: String,
    pub after: String,
}

/// One match: where it is in the file, and the lines of its preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultMatch {
    pub id: u64,
    /// Where it is in the file.
    pub range: TextRange,
    /// The preview's lines, and where the match is in them.
    preview_lines: Vec<String>,
    preview_range: TextRange,
}

impl ResultMatch {
    /// `new MatchImpl(parent, fullPreviewLines, fullPreviewRange, documentRange)`.
    pub fn new(
        id: u64,
        preview_lines: Vec<String>,
        preview_range: TextRange,
        range: TextRange,
    ) -> Self {
        Self {
            id,
            range,
            preview_lines,
            preview_range,
        }
    }

    /// `fullPreviewLines()`: the lines of the preview, without their line breaks.
    pub fn full_preview_lines(&self) -> &[String] {
        &self.preview_lines
    }

    /// `rangeInPreview()`: where the match is in those lines.
    pub fn range_in_preview(&self) -> TextRange {
        self.preview_range
    }

    /// `text()`: the line of the preview the match starts on.
    pub fn text(&self) -> &str {
        self.preview_lines
            .get(self.preview_range.start_line)
            .map_or("", String::as_str)
    }

    /// Where the match is in [`ResultMatch::text`], in characters: to its end when it goes on
    /// past the line.
    fn range_in_text(&self) -> (usize, usize) {
        let end = if self.preview_range.start_line == self.preview_range.end_line {
            self.preview_range.end_column
        } else {
            self.text().chars().count()
        };
        (self.preview_range.start_column, end)
    }

    /// `getMatchString`.
    pub fn match_string(&self) -> String {
        let (start, end) = self.range_in_text();
        chars(self.text(), start, end)
    }

    /// `preview()`: up to 26 characters before the match, cut at a word, and at most 250
    /// characters in all.
    pub fn preview(&self) -> Preview {
        let text = self.text();
        let (start, end) = self.range_in_text();
        let full_before = chars(text, 0, start);
        let before = lcut(&full_before, BEFORE_CHARS, "…");
        let mut left = MAX_PREVIEW_CHARS.saturating_sub(before.chars().count());
        let inside = chars(&self.match_string(), 0, left);
        left = left.saturating_sub(inside.chars().count());
        let after = chars(text, end, end + left);
        Preview {
            before,
            full_before,
            inside,
            after,
        }
    }

    /// `fullMatchText`: the matched text, over its lines; with `surrounding`, the preview's
    /// lines whole.
    pub fn full_match_text(&self, surrounding: bool) -> String {
        if surrounding {
            return self.preview_lines.join("\n");
        }
        let range = self.preview_range;
        let last = range
            .end_line
            .min(self.preview_lines.len().saturating_sub(1));
        let mut lines: Vec<String> = self
            .preview_lines
            .get(range.start_line..=last)
            .map(<[String]>::to_vec)
            .unwrap_or_default();
        if let Some(line) = lines.last_mut() {
            *line = chars(line, 0, range.end_column);
        }
        if let Some(line) = lines.first_mut() {
            *line = chars(line, range.start_column, usize::MAX);
        }
        lines.join("\n")
    }

    /// `replaceString`: what the match becomes, worked out on the matched text, without its
    /// `\r`, then with the lines around it (for a lookahead), and else the pattern as it is.
    pub fn replace_string(&self, pattern: &ReplacePattern, preserve_case: bool) -> String {
        let full = self.full_match_text(false);
        if let Some(replaced) = pattern.replace_string(&full, preserve_case) {
            return replaced;
        }
        let without_cr = full.replace("\r\n", "\n");
        if without_cr != full
            && let Some(replaced) = pattern.replace_string(&without_cr, preserve_case)
        {
            return replaced;
        }
        let surrounding = self.full_match_text(true);
        if let Some(replaced) = pattern.replace_string(&surrounding, preserve_case) {
            return replaced;
        }
        let without_cr = surrounding.replace("\r\n", "\n");
        if without_cr != surrounding
            && let Some(replaced) = pattern.replace_string(&without_cr, preserve_case)
        {
            return replaced;
        }
        pattern.pattern().to_owned()
    }
}

/// The characters `from..to` of `text`, as `substring` takes them.
fn chars(text: &str, from: usize, to: usize) -> String {
    text.chars()
        .skip(from)
        .take(to.saturating_sub(from))
        .collect()
}

/// `strings.lcut`: the end of `text`, at most about `n` characters, starting at a word.
pub fn lcut(text: &str, n: usize, prefix: &str) -> String {
    let trimmed = text.trim_start();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() < n {
        return trimmed.to_owned();
    }
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    // The word boundaries, as `/\b/g` finds them, one after another from the start.
    let mut cut = 0;
    let mut at = 0;
    while at <= chars.len() {
        let before = at > 0 && is_word(chars[at - 1]);
        let after = at < chars.len() && is_word(chars[at]);
        if before != after {
            if chars.len() - at < n {
                break;
            }
            cut = at;
            at += 1;
        }
        at += 1;
    }
    if cut == 0 {
        return trimmed.to_owned();
    }
    let rest: String = chars[cut..].iter().collect();
    format!("{prefix}{}", rest.trim_start())
}

/// A file and its matches, in the order they are in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMatches {
    pub path: PathBuf,
    pub matches: Vec<ResultMatch>,
    /// When the file changed last, for `search.sortOrder` `modified`.
    pub modified: Option<SystemTime>,
    /// `context`: the lines around the matches (from 0) that are no match's, for a Search
    /// editor.
    pub context: Vec<(usize, String)>,
}

impl FileMatches {
    /// `name()`.
    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn count(&self) -> usize {
        self.matches.len()
    }
}

/// What a row of the view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// A folder of the tree; `label` is its name, or several names when folders with one folder
    /// each are shown as one.
    Folder {
        path: PathBuf,
        label: String,
        count: usize,
    },
    /// A file: an index into [`SearchResults::files`].
    File { file: usize },
    /// A match: the file's index and the match's.
    Match { file: usize, index: usize },
}

/// A row and where it is in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub depth: usize,
    /// It has rows below it, and they are hidden.
    pub collapsed: bool,
}

/// A match's id, never given before in this run of the app: a replace that ends after the next
/// search began removes its matches by id, and must not remove the next search's.
fn next_match_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The results of a search.
#[derive(Debug, Clone, Default)]
pub struct SearchResults {
    /// The folder searched: paths are shown below it.
    pub folder: Option<PathBuf>,
    files: Vec<FileMatches>,
    by_path: HashMap<PathBuf, usize>,
    /// Each file's names below the folder, or from the root for a file outside it, and whether
    /// it is inside.
    parts: Vec<(bool, Vec<String>)>,
    /// The files in `search.sortOrder` `default`, kept as they come: the list draws in this
    /// order, and sorting thousands of files on every draw would hold the window.
    order: Vec<usize>,
}

impl SearchResults {
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            ..Self::default()
        }
    }

    pub fn files(&self) -> &[FileMatches] {
        &self.files
    }

    pub fn file(&self, path: &Path) -> Option<&FileMatches> {
        self.by_path.get(path).map(|&at| &self.files[at])
    }

    #[cfg(test)]
    pub fn file_mut(&mut self, path: &Path) -> Option<&mut FileMatches> {
        self.by_path.get(path).map(|&at| &mut self.files[at])
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// How many files have matches.
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// `count()`: how many matches in all.
    pub fn match_count(&self) -> usize {
        self.files.iter().map(FileMatches::count).sum()
    }

    /// `add`: a file's matches, as the search found them. Each range of a found line is a match.
    pub fn add(&mut self, result: FileResult) {
        let mut matches = Vec::with_capacity(result.count());
        for found in &result.matches {
            let lines: Vec<String> = found
                .preview_text
                .split('\n')
                .map(|line| line.trim_end_matches('\r').to_owned())
                .collect();
            for location in &found.ranges {
                matches.push(ResultMatch::new(
                    next_match_id(),
                    lines.clone(),
                    location.preview,
                    location.source,
                ));
            }
        }
        if matches.is_empty() {
            return;
        }
        let context: Vec<(usize, String)> = result
            .context
            .iter()
            .map(|line| (line.line, line.text.clone()))
            .collect();
        matches.sort_by(|a, b| compare_ranges(&a.range, &b.range));
        match self.by_path.get(&result.path) {
            Some(&at) => {
                let file = &mut self.files[at];
                file.matches.extend(matches);
                file.context.extend(context);
                file.matches
                    .sort_by(|a, b| compare_ranges(&a.range, &b.range));
            }
            None => {
                let index = self.files.len();
                self.by_path.insert(result.path.clone(), index);
                self.parts.push(self.parts_of(&result.path));
                self.files.push(FileMatches {
                    path: result.path,
                    matches,
                    modified: None,
                    context,
                });
                let at = self
                    .order
                    .partition_point(|&other| self.compare_default(other, index).is_lt());
                self.order.insert(at, index);
            }
        }
    }

    /// Takes a match out; a file left with none goes too. Returns whether it was there.
    pub fn remove_match(&mut self, path: &Path, id: u64) -> bool {
        let Some(&at) = self.by_path.get(path) else {
            return false;
        };
        let file = &mut self.files[at];
        let before = file.matches.len();
        file.matches.retain(|found| found.id != id);
        let removed = file.matches.len() != before;
        if file.matches.is_empty() {
            self.remove_file(path);
        }
        removed
    }

    /// Takes a file out with its matches.
    pub fn remove_file(&mut self, path: &Path) -> bool {
        let Some(at) = self.by_path.remove(path) else {
            return false;
        };
        self.files.remove(at);
        self.parts.remove(at);
        for index in self.by_path.values_mut() {
            if *index > at {
                *index -= 1;
            }
        }
        self.order.retain(|&index| index != at);
        for index in &mut self.order {
            if *index > at {
                *index -= 1;
            }
        }
        true
    }

    /// A path's names below the folder searched, and from the root for a file outside it, the
    /// separator kept apart so that the files outside sort after those inside.
    fn parts_of(&self, path: &Path) -> (bool, Vec<String>) {
        match self
            .folder
            .as_deref()
            .map(|folder| path.strip_prefix(folder))
        {
            Some(Ok(relative)) => (true, parts(relative)),
            _ => (false, parts(path)),
        }
    }

    /// `searchMatchComparer` with `search.sortOrder` `default`: by path, folder by folder.
    fn compare_default(&self, a: usize, b: usize) -> Ordering {
        let ((inside_a, parts_a), (inside_b, parts_b)) = (&self.parts[a], &self.parts[b]);
        let by_parts = if inside_a == inside_b {
            compare_parts(parts_a, parts_b)
        } else {
            compare_paths(&self.files[a].path, &self.files[b].path)
        };
        by_parts.then_with(|| {
            compare_names(
                &self.files[a].name(),
                &self.files[b].name(),
                Lexicographic::Default,
            )
        })
    }

    /// Takes out every file in or below `folder`.
    #[cfg(test)]
    pub fn remove_folder(&mut self, folder: &Path) {
        let paths: Vec<PathBuf> = self
            .files
            .iter()
            .filter(|file| file.path.starts_with(folder))
            .map(|file| file.path.clone())
            .collect();
        for path in paths {
            self.remove_file(&path);
        }
    }

    /// The files' indexes in the order of `search.sortOrder`.
    pub fn sorted(&self, order: SearchSortOrder) -> Vec<usize> {
        if order == SearchSortOrder::Default {
            return self.order.clone();
        }
        let mut indexes: Vec<usize> = (0..self.files.len()).collect();
        indexes.sort_by(|&a, &b| compare_files(&self.files[a], &self.files[b], order));
        indexes
    }

    /// The folder below the searched folder that a file is in, `None` for one directly in it or
    /// outside it (the other files).
    fn relative_folder(&self, path: &Path) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?;
        let relative = path.strip_prefix(folder).ok()?;
        relative
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_owned)
    }

    /// The folder a file's row is shown under in the list: below the searched folder, `/`
    /// between the names.
    pub fn description(&self, file: &FileMatches) -> Option<String> {
        match &self.folder {
            Some(folder) if file.path.starts_with(folder) => self
                .relative_folder(&file.path)
                .map(|relative| relative.to_string_lossy().replace('\\', "/")),
            // A file outside the folder shows where it is.
            _ => file
                .path
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned()),
        }
    }

    /// The rows of the view. `expanded` holds what the user expanded (`true`) or collapsed
    /// (`false`); the rest follows `search.collapseResults`, folders expanded.
    pub fn rows(
        &self,
        mode: SearchViewMode,
        order: SearchSortOrder,
        collapse: CollapseResults,
        expanded: &HashMap<PathBuf, bool>,
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        let sorted = self.sorted(order);
        let is_expanded = |file: &FileMatches| {
            expanded.get(&file.path).copied().unwrap_or(match collapse {
                CollapseResults::AlwaysExpand => true,
                CollapseResults::AlwaysCollapse => false,
                CollapseResults::Auto => file.count() < AUTO_EXPAND_LIMIT,
            })
        };
        let push_file = |rows: &mut Vec<Row>, index: usize, depth: usize| {
            let file = &self.files[index];
            let open = is_expanded(file);
            rows.push(Row {
                kind: RowKind::File { file: index },
                depth,
                collapsed: !open,
            });
            if open {
                for at in 0..file.matches.len() {
                    rows.push(Row {
                        kind: RowKind::Match {
                            file: index,
                            index: at,
                        },
                        depth: depth + 1,
                        collapsed: false,
                    });
                }
            }
        };
        match mode {
            SearchViewMode::List => {
                for index in sorted {
                    push_file(&mut rows, index, 0);
                }
            }
            SearchViewMode::Tree => {
                let mut tree = Folder::default();
                for &index in &sorted {
                    let file = &self.files[index];
                    // The folders below the searched folder: none for a file outside it.
                    let folders = match &self.parts[index] {
                        (true, parts) => &parts[..parts.len().saturating_sub(1)],
                        (false, _) => &[],
                    };
                    tree.insert(folders, index, file.count());
                }
                let base = self.folder.clone().unwrap_or_default();
                self.push_folder(&tree, &base, 0, order, expanded, &mut rows, &push_file);
            }
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn push_folder(
        &self,
        folder: &Folder,
        path: &Path,
        depth: usize,
        order: SearchSortOrder,
        expanded: &HashMap<PathBuf, bool>,
        rows: &mut Vec<Row>,
        push_file: &dyn Fn(&mut Vec<Row>, usize, usize),
    ) {
        // Folders before files, as `searchMatchComparer` has them.
        let mut names: Vec<&String> = folder.folders.keys().collect();
        names.sort_by(|a, b| match order {
            SearchSortOrder::CountDescending => {
                folder.folders[*b].count.cmp(&folder.folders[*a].count)
            }
            SearchSortOrder::CountAscending => {
                folder.folders[*a].count.cmp(&folder.folders[*b].count)
            }
            SearchSortOrder::Type => compare_extensions(a, b, Lexicographic::Default),
            _ => compare_names(a, b, Lexicographic::Default),
        });
        for name in names {
            // Folders with one folder in them and no files are shown as one: the compressed tree.
            let mut child = &folder.folders[name];
            let mut label = name.clone();
            let mut child_path = path.join(name);
            while child.files.is_empty() && child.folders.len() == 1 {
                let (next_name, next) = child
                    .folders
                    .iter()
                    .next()
                    .unwrap_or_else(|| unreachable!());
                label = format!("{label}/{next_name}");
                child_path = child_path.join(next_name);
                child = next;
            }
            let open = expanded.get(&child_path).copied().unwrap_or(true);
            rows.push(Row {
                kind: RowKind::Folder {
                    path: child_path.clone(),
                    label,
                    count: child.count,
                },
                depth,
                collapsed: !open,
            });
            if open {
                self.push_folder(
                    child,
                    &child_path,
                    depth + 1,
                    order,
                    expanded,
                    rows,
                    push_file,
                );
            }
        }
        for &index in &folder.files {
            push_file(rows, index, depth);
        }
    }
}

/// A folder of the tree being laid out: its folders by name and its files in order.
#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    files: Vec<usize>,
    count: usize,
}

impl Folder {
    fn insert(&mut self, parts: &[String], file: usize, count: usize) {
        self.count += count;
        match parts.split_first() {
            None => self.files.push(file),
            Some((first, rest)) => self
                .folders
                .entry(first.clone())
                .or_default()
                .insert(rest, file, count),
        }
    }
}

/// `Range.compareRangesUsingStarts`.
fn compare_ranges(a: &TextRange, b: &TextRange) -> Ordering {
    (a.start_line, a.start_column, a.end_line, a.end_column).cmp(&(
        b.start_line,
        b.start_column,
        b.end_line,
        b.end_column,
    ))
}

/// `searchMatchComparer` for two files.
pub fn compare_files(a: &FileMatches, b: &FileMatches, order: SearchSortOrder) -> Ordering {
    let by_path = || {
        compare_paths(&a.path, &b.path)
            .then_with(|| compare_names(&a.name(), &b.name(), Lexicographic::Default))
    };
    match order {
        SearchSortOrder::CountDescending => b.count().cmp(&a.count()),
        SearchSortOrder::CountAscending => a.count().cmp(&b.count()),
        SearchSortOrder::Type => compare_extensions(&a.name(), &b.name(), Lexicographic::Default),
        SearchSortOrder::FileNames => compare_names(&a.name(), &b.name(), Lexicographic::Default),
        SearchSortOrder::Modified => match (a.modified, b.modified) {
            (Some(x), Some(y)) => y.cmp(&x),
            _ => by_path(),
        },
        SearchSortOrder::Default => by_path(),
    }
}

/// `comparePaths`: folder by folder, a file before the files of a folder below.
pub fn compare_paths(a: &Path, b: &Path) -> Ordering {
    compare_parts(&parts(a), &parts(b))
}

/// A path's names, folder by folder.
fn parts(path: &Path) -> Vec<String> {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect()
}

/// [`compare_paths`] of two paths' names.
fn compare_parts(a: &[String], b: &[String]) -> Ordering {
    let mut i = 0;
    loop {
        let (end_a, end_b) = (i + 1 >= a.len(), i + 1 >= b.len());
        match (end_a, end_b) {
            (true, true) => {
                return compare_names(
                    a.get(i).map_or("", String::as_str),
                    b.get(i).map_or("", String::as_str),
                    Lexicographic::Default,
                );
            }
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            (false, false) => {}
        }
        let by_name = compare_names(&a[i], &b[i], Lexicographic::Default);
        if by_name != Ordering::Equal {
            return by_name;
        }
        i += 1;
    }
}

/// The text with the matches replaced: `ranges` with what each becomes, in any order. Lines
/// end at `\n`; a column counts characters before any `\r`.
pub fn replaced_text(text: &str, replacements: &[(TextRange, String)]) -> String {
    // Where each line starts.
    let mut starts = vec![0];
    for (at, _) in text.match_indices('\n') {
        starts.push(at + 1);
    }
    let offset = |line: usize, column: usize| -> usize {
        let Some(&start) = starts.get(line) else {
            return text.len();
        };
        let end = starts.get(line + 1).map_or(text.len(), |next| next - 1);
        start + column_bytes(text[start..end].trim_end_matches('\r'), column)
    };
    let mut edits: Vec<(usize, usize, &str)> = replacements
        .iter()
        .map(|(range, with)| {
            (
                offset(range.start_line, range.start_column),
                offset(range.end_line, range.end_column),
                with.as_str(),
            )
        })
        .collect();
    edits.sort_by_key(|edit| edit.0);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end, with) in edits {
        if start < at {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(with);
        at = end.max(start);
    }
    out.push_str(&text[at..]);
    out
}

/// The text of a range of `text`, with its line breaks.
pub fn text_at(text: &str, range: &TextRange) -> String {
    let mut starts = vec![0];
    for (at, _) in text.match_indices('\n') {
        starts.push(at + 1);
    }
    let offset = |line: usize, column: usize| -> usize {
        let Some(&start) = starts.get(line) else {
            return text.len();
        };
        let end = starts.get(line + 1).map_or(text.len(), |next| next - 1);
        start + column_bytes(text[start..end].trim_end_matches('\r'), column)
    };
    let start = offset(range.start_line, range.start_column);
    let end = offset(range.end_line, range.end_column).max(start);
    text[start..end].to_owned()
}

/// The byte length of the first `column` characters of a line, or all of it.
fn column_bytes(line: &str, column: usize) -> usize {
    line.char_indices()
        .nth(column)
        .map_or(line.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use search::{RangeLocation, TextSearchMatch};

    use super::*;

    fn one_line(line: usize, start: usize, end: usize) -> TextRange {
        TextRange::one_line(line, start, end)
    }

    fn raw(path: &str, matches: Vec<TextSearchMatch>) -> FileResult {
        FileResult {
            path: PathBuf::from(path),
            matches,
            context: Vec::new(),
        }
    }

    /// A line with its matches, as the search sends it without a preview cut.
    fn found(text: &str, ranges: &[TextRange]) -> TextSearchMatch {
        TextSearchMatch::new(text, ranges, None)
    }

    // From `searchResult.test.ts`, with lines and columns from 0.

    #[test]
    fn line_match() {
        let found = ResultMatch::new(
            1,
            vec!["0 foo bar".into()],
            one_line(0, 2, 5),
            one_line(1, 0, 5),
        );
        assert_eq!(found.text(), "0 foo bar");
        assert_eq!(found.range, one_line(1, 0, 5));
        assert_eq!(found.full_match_text(false), "foo");
        assert_eq!(found.full_match_text(true), "0 foo bar");
    }

    #[test]
    fn line_match_remove() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/folder/file.txt",
            vec![found("foo bar", &[one_line(1, 0, 3)])],
        ));
        let id = results.files()[0].matches[0].id;
        assert!(results.remove_match(Path::new("/folder/file.txt"), id));
        assert!(results.is_empty());
    }

    #[test]
    fn file_match_name() {
        let file = FileMatches {
            path: PathBuf::from("/folder/file.txt"),
            matches: Vec::new(),
            modified: None,
            context: Vec::new(),
        };
        assert_eq!(file.name(), "file.txt");
    }

    #[test]
    fn adding_raw_matches_adds_files_with_line_matches() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/1",
            vec![
                found("preview 1", &[one_line(1, 1, 4)]),
                found("preview 1", &[one_line(1, 4, 11)]),
                found("preview 2", &[one_line(1, 0, 1)]),
            ],
        ));
        results.add(raw("/2", vec![found("preview 2", &[one_line(1, 0, 1)])]));
        assert_eq!(results.match_count(), 4);
        assert_eq!(results.file_count(), 2);
        let matches = &results.files()[0].matches;
        // In the order they are in the file.
        assert_eq!(matches[0].text(), "preview 2");
        assert_eq!(matches[0].range, one_line(1, 0, 1));
        assert_eq!(matches[1].range, one_line(1, 1, 4));
        assert_eq!(matches[2].range, one_line(1, 4, 11));
    }

    #[test]
    fn a_line_with_two_matches_is_two_matches() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/a",
            vec![found(
                "foo bar foo",
                &[one_line(0, 0, 3), one_line(0, 8, 11)],
            )],
        ));
        let matches = &results.files()[0].matches;
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[1].match_string(), "foo");
        assert_ne!(matches[0].id, matches[1].id);
    }

    // `searchViewlet.test.ts`, "Comparer" and "Advanced Comparer".

    fn file(path: &str) -> FileMatches {
        FileMatches {
            path: PathBuf::from(path),
            matches: Vec::new(),
            modified: None,
            context: Vec::new(),
        }
    }

    #[test]
    fn files_compare_by_path_then_by_the_sort_order() {
        let default = SearchSortOrder::Default;
        assert_eq!(
            compare_files(&file("/foo"), &file("/with/path"), default),
            Ordering::Less
        );
        assert_eq!(
            compare_files(&file("/with/path"), &file("/foo"), default),
            Ordering::Greater
        );
        assert_eq!(
            compare_files(&file("/foo"), &file("/foo"), default),
            Ordering::Equal
        );
        assert_eq!(
            compare_files(&file("/with/path"), &file("/with/path/foo"), default),
            Ordering::Less
        );
        let foo10 = file("/with/path/foo10");
        let foo1 = file("/with/path2/foo1");
        assert_eq!(compare_files(&foo10, &foo1, default), Ordering::Less);
        assert_eq!(
            compare_files(&foo10, &foo1, SearchSortOrder::FileNames),
            Ordering::Greater
        );
        assert_eq!(
            compare_files(
                &file("/with/path/bar.a"),
                &file("/with/path/bar.b"),
                SearchSortOrder::Type
            ),
            Ordering::Less
        );
    }

    #[test]
    fn a_new_search_gives_its_matches_ids_no_earlier_search_gave() {
        // A replace that ends after the next search began removes its matches by id: it must not
        // remove the next search's.
        let ids = || {
            let mut results = SearchResults::default();
            results.add(raw(
                "/a",
                vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])],
            ));
            let file = results.file(Path::new("/a")).unwrap();
            file.matches
                .iter()
                .map(|found| found.id)
                .collect::<Vec<_>>()
        };
        let (first, second) = (ids(), ids());
        assert!(
            first.iter().all(|id| !second.contains(id)),
            "{first:?} {second:?}"
        );
    }

    #[test]
    fn files_compare_by_count_and_by_time() {
        let mut results = SearchResults::default();
        results.add(raw("/a", vec![found("x", &[one_line(0, 0, 1)])]));
        results.add(raw(
            "/b",
            vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])],
        ));
        assert_eq!(results.sorted(SearchSortOrder::CountDescending), [1, 0]);
        assert_eq!(results.sorted(SearchSortOrder::CountAscending), [0, 1]);
        let now = SystemTime::now();
        results.file_mut(Path::new("/a")).unwrap().modified = Some(now);
        results.file_mut(Path::new("/b")).unwrap().modified =
            Some(now - std::time::Duration::from_secs(5));
        assert_eq!(results.sorted(SearchSortOrder::Modified), [0, 1]);
    }

    // `searchModel.test.ts`, "getReplaceString returns proper replace string for regExpressions".

    #[test]
    fn the_replace_string_comes_from_the_matched_text() {
        let found = ResultMatch::new(
            1,
            vec!["preview 1".into()],
            one_line(0, 1, 4),
            one_line(1, 1, 4),
        );
        let query = |pattern: &str, is_regex: bool| search::TextQuery {
            pattern: pattern.into(),
            is_regex,
            ..Default::default()
        };
        for (pattern, is_regex) in [
            ("re", false),
            ("re", true),
            ("re(?:vi)", true),
            ("r(e)(?:vi)", true),
        ] {
            let replace = ReplacePattern::new("hello", &query(pattern, is_regex)).unwrap();
            assert_eq!(found.replace_string(&replace, false), "hello", "{pattern}");
        }
        let replace = ReplacePattern::new("hello$1", &query("r(e)(?:vi)", true)).unwrap();
        assert_eq!(found.replace_string(&replace, false), "helloe");
    }

    // The rest is this module's.

    #[test]
    fn lcut_keeps_the_end_from_a_word() {
        assert_eq!(lcut("foo bar", 26, "…"), "foo bar");
        assert_eq!(lcut("   foo", 26, "…"), "foo");
        let long = "a very long line of text before the match ";
        let cut = lcut(long, 26, "…");
        assert!(cut.starts_with('…'), "{cut}");
        assert!(cut.chars().count() <= 27, "{cut}");
        assert!(long.ends_with(cut.trim_start_matches('…')), "{cut}");
    }

    #[test]
    fn a_preview_shows_a_little_before_and_at_most_250_characters() {
        let text = format!("{}needle{}", "word ".repeat(20), "x".repeat(400));
        let start = 100;
        let found = ResultMatch::new(
            1,
            vec![text.clone()],
            one_line(0, start, start + 6),
            one_line(0, start, start + 6),
        );
        let preview = found.preview();
        assert_eq!(preview.inside, "needle");
        assert_eq!(preview.full_before, "word ".repeat(20));
        assert!(preview.before.starts_with('…'));
        let total = preview.before.chars().count() + preview.inside.len() + preview.after.len();
        assert_eq!(total, MAX_PREVIEW_CHARS);
    }

    fn results_in(folder: &str, files: &[(&str, usize)]) -> SearchResults {
        let mut results = SearchResults::new(Some(PathBuf::from(folder)));
        for (path, count) in files {
            let ranges: Vec<TextRange> = (0..*count).map(|at| one_line(at, 0, 1)).collect();
            let matches = ranges.iter().map(|range| found("x", &[*range])).collect();
            results.add(raw(&format!("{folder}/{path}"), matches));
        }
        results
    }

    fn describe(results: &SearchResults, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let indent = "  ".repeat(row.depth);
                match &row.kind {
                    RowKind::Folder { label, count, .. } => format!("{indent}{label}/ ({count})"),
                    RowKind::File { file } => format!("{indent}{}", results.files()[*file].name()),
                    RowKind::Match { index, .. } => format!("{indent}#{index}"),
                }
            })
            .collect()
    }

    #[test]
    fn the_list_has_files_with_their_matches() {
        let results = results_in("/w", &[("src/b.rs", 1), ("a.rs", 2)]);
        let rows = results.rows(
            SearchViewMode::List,
            SearchSortOrder::Default,
            CollapseResults::AlwaysExpand,
            &HashMap::new(),
        );
        assert_eq!(
            describe(&results, &rows),
            ["a.rs", "  #0", "  #1", "b.rs", "  #0"]
        );
        let b = &results.files()[0];
        assert_eq!(results.description(b).as_deref(), Some("src"));
        assert_eq!(results.description(&results.files()[1]), None);
    }

    #[test]
    fn the_tree_has_folders_first_with_lone_folders_shown_as_one() {
        let results = results_in(
            "/w",
            &[
                ("a.rs", 1),
                ("crates/ui/src/x.rs", 1),
                ("crates/ui/src/y.rs", 2),
                ("docs/z.md", 1),
            ],
        );
        let rows = results.rows(
            SearchViewMode::Tree,
            SearchSortOrder::Default,
            CollapseResults::AlwaysCollapse,
            &HashMap::new(),
        );
        assert_eq!(
            describe(&results, &rows),
            [
                "crates/ui/src/ (3)",
                "  x.rs",
                "  y.rs",
                "docs/ (1)",
                "  z.md",
                "a.rs"
            ]
        );
        assert!(rows[1].collapsed);
        // A folder collapsed by the user hides what is in it.
        let mut expanded = HashMap::new();
        expanded.insert(PathBuf::from("/w/crates/ui/src"), false);
        let rows = results.rows(
            SearchViewMode::Tree,
            SearchSortOrder::Default,
            CollapseResults::AlwaysCollapse,
            &expanded,
        );
        assert_eq!(
            describe(&results, &rows),
            ["crates/ui/src/ (3)", "docs/ (1)", "  z.md", "a.rs"]
        );
    }

    #[test]
    fn auto_collapse_expands_files_with_fewer_than_ten_matches() {
        let results = results_in("/w", &[("few.rs", 9), ("many.rs", 10)]);
        let rows = results.rows(
            SearchViewMode::List,
            SearchSortOrder::Default,
            CollapseResults::Auto,
            &HashMap::new(),
        );
        let files: Vec<(String, bool)> = rows
            .iter()
            .filter_map(|row| match row.kind {
                RowKind::File { file } => Some((results.files()[file].name(), row.collapsed)),
                _ => None,
            })
            .collect();
        assert_eq!(files, [("few.rs".into(), false), ("many.rs".into(), true)]);
        assert_eq!(rows.len(), 2 + 9);
    }

    #[test]
    fn removing_a_folder_takes_its_files() {
        let mut results = results_in("/w", &[("a/x.rs", 1), ("a/b/y.rs", 1), ("c/z.rs", 1)]);
        results.remove_folder(Path::new("/w/a"));
        assert_eq!(results.file_count(), 1);
        assert!(results.file(Path::new("/w/c/z.rs")).is_some());
        assert!(results.remove_file(Path::new("/w/c/z.rs")));
        assert!(results.is_empty());
    }

    #[test]
    fn replaced_text_puts_each_replacement_in_its_place() {
        let text = "foo bar\r\nbar foo\néé foo";
        let replaced = replaced_text(
            text,
            &[
                (one_line(1, 4, 7), "X".into()),
                (one_line(0, 0, 3), "Y".into()),
                (one_line(2, 3, 6), "Z".into()),
            ],
        );
        assert_eq!(replaced, "Y bar\r\nbar X\néé Z");
        // Over a line break.
        let replaced = replaced_text("ab\r\ncd", &[(TextRange::new(0, 1, 1, 1), "-".into())]);
        assert_eq!(replaced, "a-d");
    }

    #[test]
    fn a_preview_over_several_lines_shows_its_first() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/a",
            vec![TextSearchMatch {
                preview_text: "end\r\nstart y".into(),
                ranges: vec![RangeLocation {
                    source: TextRange::new(1, 0, 2, 5),
                    preview: TextRange::new(0, 0, 1, 5),
                }],
            }],
        ));
        let found = &results.files()[0].matches[0];
        assert_eq!(found.text(), "end");
        assert_eq!(found.match_string(), "end");
        assert_eq!(found.full_match_text(false), "end\nstart");
    }
}
