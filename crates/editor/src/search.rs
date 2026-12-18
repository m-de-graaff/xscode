//! Finding text in a buffer. Follows VS Code 1.150.0's
//! `src/vs/editor/common/model/textModelSearch.ts`, the `find*` methods of `textModel.ts` and
//! `createRegExp` in `src/vs/base/common/strings.ts`. A regular expression is JavaScript's, with
//! the flags VS Code gives it, through `regress`. Columns count chars, so the offsets of a
//! JavaScript match, in UTF-16 units, become columns here.

use buffer::{Position, Range, TextBuffer};
use regress::Regex;

use crate::columns::{byte_at, column_at};

/// How many matches `find_previous_match` looks at in a search over several lines, times ten.
const LIMIT_FIND_COUNT: usize = 999;

/// What to search for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchParams {
    pub search_string: String,
    pub is_regex: bool,
    pub match_case: bool,
    /// `editor.wordSeparators` to find whole words only, `None` to find any text.
    pub word_separators: Option<String>,
}

/// A search ready to run, made by [`SearchParams::parse`].
#[derive(Debug)]
pub struct SearchData {
    regex: Regex,
    /// The pattern as JavaScript gets it: the search string, escaped unless it is a regular
    /// expression.
    pub source: String,
    /// JavaScript's flags for it, such as `giu`.
    pub flags: String,
    /// The pattern can match a line break, so it runs over the lines joined with `\n`.
    pub multiline: bool,
    pub word_separators: Option<String>,
    /// The text itself, when a plain search finds the same as the pattern.
    pub simple_search: Option<String>,
}

/// One match, and with `capture` the text of the match and of each group. A group that did not
/// take part is empty, as VS Code's replace treats it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    pub range: Range,
    pub matches: Option<Vec<String>>,
}

impl FindMatch {
    fn new(range: Range) -> Self {
        Self {
            range,
            matches: None,
        }
    }
}

impl SearchParams {
    pub fn new(
        search_string: impl Into<String>,
        is_regex: bool,
        match_case: bool,
        word_separators: Option<&str>,
    ) -> Self {
        Self {
            search_string: search_string.into(),
            is_regex,
            match_case,
            word_separators: word_separators.map(str::to_owned),
        }
    }

    /// The search, or `None` when there is nothing to search for or the regular expression is
    /// not valid.
    pub fn parse(&self) -> Option<SearchData> {
        if self.search_string.is_empty() {
            return None;
        }
        let multiline = if self.is_regex {
            is_multiline_regex_source(&self.search_string)
        } else {
            self.search_string.contains('\n')
        };
        let source = if self.is_regex {
            self.search_string.clone()
        } else {
            escape_regex(&self.search_string)
        };
        let mut flags = String::from("g");
        if !self.match_case {
            flags.push('i');
        }
        if multiline {
            flags.push('m');
        }
        flags.push('u');
        // `regress` has no `g`: a search always goes on from a place, as JavaScript's `lastIndex`.
        let regex = Regex::with_flags(&source, flags.replace('g', "").as_str()).ok()?;

        let simple = !self.is_regex
            && !multiline
            && (self.match_case
                || self.search_string.to_lowercase() == self.search_string.to_uppercase());
        Some(SearchData {
            regex,
            source,
            flags,
            multiline,
            word_separators: self.word_separators.clone(),
            simple_search: simple.then(|| self.search_string.clone()),
        })
    }
}

/// Whether a regular expression can match a line break: it has one, or `\n`, `\r` or `\W`.
pub fn is_multiline_regex_source(search: &str) -> bool {
    let mut chars = search.chars();
    while let Some(c) = chars.next() {
        match c {
            '\n' => return true,
            '\\' => match chars.next() {
                Some('n' | 'r' | 'W') => return true,
                Some(_) => {}
                None => break,
            },
            _ => {}
        }
    }
    false
}

/// `escapeRegExpCharacters`
pub fn escape_regex(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\{}*+?|^$.[]()".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// `TextModel.findMatches`: the matches in each range, at most `limit` per range. Ranges that
/// overlap are searched as one.
pub fn find_matches(
    buffer: &TextBuffer,
    params: &SearchParams,
    ranges: &[Range],
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let Some(data) = params.parse() else {
        return Vec::new();
    };
    let mut ranges: Vec<Range> = if ranges.is_empty() {
        vec![full_range(buffer)]
    } else {
        ranges
            .iter()
            .map(|range| buffer.clamp_range(*range))
            .collect()
    };
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    let mut found = Vec::new();
    for range in merged {
        if data.multiline {
            found.extend(matches_multiline(buffer, &data, range, capture, limit));
        } else {
            found.extend(matches_line_by_line(buffer, &data, range, capture, limit));
        }
    }
    found
}

/// `TextModel.findNextMatch`: the first match at or after `start`, from the top again after the
/// end of the text.
pub fn find_next_match(
    buffer: &TextBuffer,
    params: &SearchParams,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let data = params.parse()?;
    let start = buffer.clamp_position(start);
    if !params.is_regex && !params.search_string.contains('\n') {
        let last = buffer.line_count();
        let end = Position::new(last, buffer.line_max_column(last));
        let found = matches_line_by_line(buffer, &data, Range::between(start, end), capture, 1);
        if let Some(found) = found.into_iter().next() {
            return Some(found);
        }
        let end = Position::new(start.line, buffer.line_max_column(start.line));
        let range = Range::between(Position::new(1, 1), end);
        return matches_line_by_line(buffer, &data, range, capture, 1)
            .into_iter()
            .next();
    }
    let mut searcher = Searcher::new(&data);
    if data.multiline {
        next_multiline(buffer, &mut searcher, start, capture)
    } else {
        next_line_by_line(buffer, &mut searcher, start, capture)
    }
}

/// `TextModel.findPreviousMatch`: the last match that ends at or before `start`, from the bottom
/// again before the start of the text.
pub fn find_previous_match(
    buffer: &TextBuffer,
    params: &SearchParams,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let data = params.parse()?;
    let start = buffer.clamp_position(start);
    let mut searcher = Searcher::new(&data);
    if data.multiline {
        previous_multiline(buffer, &data, start, capture)
    } else {
        previous_line_by_line(buffer, &mut searcher, start, capture)
    }
}

fn full_range(buffer: &TextBuffer) -> Range {
    let last = buffer.line_count();
    Range::new(1, 1, last, buffer.line_max_column(last))
}

/// The text of a range with `\n` between its lines, and where each line starts in it.
struct Joined {
    text: String,
    /// Byte offsets.
    starts: Vec<usize>,
    first: Position,
}

impl Joined {
    fn new(buffer: &TextBuffer, range: Range) -> Self {
        let mut text = String::new();
        let mut starts = Vec::new();
        for line in range.start.line..=range.end.line {
            if line > range.start.line {
                text.push('\n');
            }
            starts.push(text.len());
            let content = buffer.line(line);
            let to = if line == range.end.line {
                byte_at(&content, range.end.column)
            } else {
                content.len()
            };
            let from = if line == range.start.line {
                byte_at(&content, range.start.column).min(to)
            } else {
                0
            };
            text.push_str(&content[from..to]);
        }
        Self {
            text,
            starts,
            first: range.start,
        }
    }

    fn position(&self, byte: usize) -> Position {
        let index = self.starts.partition_point(|start| *start <= byte) - 1;
        let start = self.starts[index];
        let columns = self.text[start..byte].chars().count();
        if index == 0 {
            Position::new(self.first.line, self.first.column + columns)
        } else {
            Position::new(self.first.line + index, 1 + columns)
        }
    }

    fn range(&self, found: &regress::Match) -> Range {
        Range::between(
            self.position(found.range.start),
            self.position(found.range.end),
        )
    }
}

fn matches_multiline(
    buffer: &TextBuffer,
    data: &SearchData,
    range: Range,
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let joined = Joined::new(buffer, range);
    let mut searcher = Searcher::new(data);
    let mut found = Vec::new();
    while let Some(m) = searcher.next(&joined.text) {
        found.push(make_match(joined.range(&m), &joined.text, &m, capture));
        if found.len() >= limit {
            break;
        }
    }
    found
}

fn matches_line_by_line(
    buffer: &TextBuffer,
    data: &SearchData,
    range: Range,
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let mut found = Vec::new();
    let lines = buffer.lines_from(range.start.line);
    for (line, content) in (range.start.line..=range.end.line).zip(lines) {
        if found.len() >= limit {
            break;
        }
        let to = if line == range.end.line {
            byte_at(&content, range.end.column)
        } else {
            content.len()
        };
        let from = if line == range.start.line {
            byte_at(&content, range.start.column).min(to)
        } else {
            0
        };
        let delta = column_at(&content, from) - 1;
        in_line(
            data,
            &content[from..to],
            line,
            delta,
            capture,
            limit,
            &mut found,
        );
    }
    found
}

/// `_findMatchesInLine`: the matches in `text`, which starts `delta` columns into the line.
fn in_line(
    data: &SearchData,
    text: &str,
    line: usize,
    delta: usize,
    capture: bool,
    limit: usize,
    found: &mut Vec<FindMatch>,
) {
    let separators = data.word_separators.as_deref();
    if let Some(needle) = data.simple_search.as_deref().filter(|_| !capture) {
        let length = needle.chars().count();
        let mut from = 0;
        while let Some(at) = text[from..].find(needle).map(|at| at + from) {
            let end = at + needle.len();
            if separators.is_none_or(|separators| is_valid_match(separators, text, at, end)) {
                let column = column_at(text, at) + delta;
                found.push(FindMatch::new(Range::new(
                    line,
                    column,
                    line,
                    column + length,
                )));
                if found.len() >= limit {
                    return;
                }
            }
            from = end;
        }
        return;
    }
    let mut searcher = Searcher::new(data);
    while let Some(m) = searcher.next(text) {
        let start = column_at(text, m.range.start) + delta;
        let end = column_at(text, m.range.end) + delta;
        found.push(make_match(
            Range::new(line, start, line, end),
            text,
            &m,
            capture,
        ));
        if found.len() >= limit {
            return;
        }
    }
}

fn make_match(range: Range, text: &str, m: &regress::Match, capture: bool) -> FindMatch {
    let matches = capture.then(|| {
        std::iter::once(Some(m.range.clone()))
            .chain(m.captures.iter().cloned())
            .map(|group| group.map_or(String::new(), |range| text[range].to_owned()))
            .collect()
    });
    FindMatch { range, matches }
}

fn next_multiline(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let last = buffer.line_count();
    let range = Range::new(start.line, 1, last, buffer.line_max_column(last));
    let joined = Joined::new(buffer, range);
    let first_line = buffer.line(start.line);
    searcher.reset(byte_at(&first_line, start.column));
    if let Some(m) = searcher.next(&joined.text) {
        return Some(make_match(joined.range(&m), &joined.text, &m, capture));
    }
    if start != Position::new(1, 1) {
        return next_multiline(buffer, searcher, Position::new(1, 1), capture);
    }
    None
}

fn next_line_by_line(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let count = buffer.line_count();
    let first = buffer.line(start.line);
    if let Some(found) = first_in_line(searcher, &first, start.line, start.column, capture) {
        return Some(found);
    }
    (1..=count).find_map(|passed| {
        let line = (start.line + passed - 1) % count + 1;
        first_in_line(searcher, &buffer.line(line), line, 1, capture)
    })
}

fn first_in_line(
    searcher: &mut Searcher,
    text: &str,
    line: usize,
    from: usize,
    capture: bool,
) -> Option<FindMatch> {
    searcher.reset(byte_at(text, from));
    let m = searcher.next(text)?;
    let range = Range::new(
        line,
        column_at(text, m.range.start),
        line,
        column_at(text, m.range.end),
    );
    Some(make_match(range, text, &m, capture))
}

fn previous_multiline(
    buffer: &TextBuffer,
    data: &SearchData,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let range = Range::between(Position::new(1, 1), start);
    let found = matches_multiline(buffer, data, range, capture, 10 * LIMIT_FIND_COUNT);
    if let Some(last) = found.into_iter().last() {
        return Some(last);
    }
    let end = full_range(buffer).end;
    if start != end {
        return previous_multiline(buffer, data, end, capture);
    }
    None
}

fn previous_line_by_line(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let count = buffer.line_count();
    let first = buffer.line(start.line);
    let before = &first[..byte_at(&first, start.column)];
    if let Some(found) = last_in_line(searcher, before, start.line, capture) {
        return Some(found);
    }
    (1..=count).find_map(|passed| {
        let line = (count + start.line - passed - 1) % count + 1;
        last_in_line(searcher, &buffer.line(line), line, capture)
    })
}

fn last_in_line(
    searcher: &mut Searcher,
    text: &str,
    line: usize,
    capture: bool,
) -> Option<FindMatch> {
    searcher.reset(0);
    let mut last = None;
    while let Some(m) = searcher.next(text) {
        last = Some(m);
    }
    let m = last?;
    let range = Range::new(
        line,
        column_at(text, m.range.start),
        line,
        column_at(text, m.range.end),
    );
    Some(make_match(range, text, &m, capture))
}

/// The class of a char for whole words, as `WordCharacterClassifier` gives it.
fn is_regular(separators: &str, c: char) -> bool {
    c != ' ' && c != '\t' && !separators.contains(c)
}

/// `isValidMatch`: the match, from byte `start` to byte `end` of `text`, is a whole word. A line
/// break, whitespace or a separator around it, or at its own edges, makes it one.
pub fn is_valid_match(separators: &str, text: &str, start: usize, end: usize) -> bool {
    let boundary = |c: Option<char>| match c {
        None => true,
        Some('\r' | '\n') => true,
        Some(c) => !is_regular(separators, c),
    };
    let inner = &text[start..end];
    let left = start == 0
        || boundary(text[..start].chars().next_back())
        || (!inner.is_empty() && boundary(inner.chars().next()));
    let right = end == text.len()
        || boundary(text[end..].chars().next())
        || (!inner.is_empty() && boundary(inner.chars().next_back()));
    left && right
}

/// Runs a regular expression again and again over one text, as VS Code's `Searcher` does: an
/// empty match moves on by one character, and a match that is not a whole word is skipped.
struct Searcher<'a> {
    data: &'a SearchData,
    /// Where the next search starts, in bytes: JavaScript's `lastIndex`.
    last_index: usize,
    previous: Option<(usize, usize)>,
}

impl<'a> Searcher<'a> {
    fn new(data: &'a SearchData) -> Self {
        Self {
            data,
            last_index: 0,
            previous: None,
        }
    }

    fn reset(&mut self, last_index: usize) {
        self.last_index = last_index;
        self.previous = None;
    }

    fn next(&mut self, text: &str) -> Option<regress::Match> {
        loop {
            if self.previous.is_some_and(|(_, end)| end == text.len()) {
                return None;
            }
            if self.last_index > text.len() {
                return None;
            }
            let m = self.data.regex.find_from(text, self.last_index).next()?;
            let (start, end) = (m.range.start, m.range.end);
            self.last_index = end;
            if self.previous == Some((start, end)) {
                if start != end {
                    return None;
                }
                // An empty match does not move on by itself.
                self.last_index += text[end..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            self.previous = Some((start, end));
            let separators = self.data.word_separators.as_deref();
            if separators.is_none_or(|separators| is_valid_match(separators, text, start, end)) {
                return Some(m);
            }
        }
    }
}
