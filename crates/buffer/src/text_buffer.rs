//! The text of one file: a rope, its line ending and its byte order mark. Follows VS Code's
//! `src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.ts`, on a rope instead of
//! a piece tree, and the range checks in `src/vs/editor/common/model/textModel.ts`. Unlike there,
//! a text can keep mixed line endings, so that saving a file changes only the edited lines.

use std::borrow::Cow;

use ropey::Rope;

use crate::eol::{self, Eol, EolCounts};
use crate::flags;
use crate::position::{Position, Range};

pub(crate) mod edits;

pub use edits::{AppliedEdit, Edit, EditError};

const BOM: char = '\u{FEFF}';

/// Text in memory. New lines end in its [`Eol`]. Cloning is cheap and shares the text, so a clone
/// is a snapshot that another thread can read while this one is edited.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    rope: Rope,
    eol: Eol,
    has_bom: bool,
    might_contain_rtl: bool,
    might_contain_non_basic_ascii: bool,
}

/// Equal text, line ending and byte order mark.
impl PartialEq for TextBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.eol == other.eol && self.has_bom == other.has_bom && self.rope == other.rope
    }
}

impl Eq for TextBuffer {}

impl TextBuffer {
    /// A buffer with `text`, in the line ending most of its lines use: mixed line endings are
    /// made the same. `default_eol` is for text without line breaks. A byte order mark at the
    /// start is remembered but is not part of the text.
    pub fn new(text: &str, default_eol: Eol) -> Self {
        let body = text.strip_prefix(BOM).unwrap_or(text);
        let eol = EolCounts::of(body).dominant(default_eol);
        Self {
            has_bom: body.len() < text.len(),
            ..Self::from_raw(&eol::normalize(body, eol), eol)
        }
    }

    /// A buffer with exactly `text`: mixed line endings and a byte order mark stay in it. New
    /// lines get the ending that most lines have, or `default_eol` when there are no line breaks.
    pub fn exact(text: &str, default_eol: Eol) -> Self {
        Self::from_raw(text, EolCounts::of(text).dominant(default_eol))
    }

    fn from_raw(text: &str, eol: Eol) -> Self {
        let non_basic_ascii = flags::has_non_basic_ascii(text);
        Self {
            rope: Rope::from_str(text),
            eol,
            has_bom: false,
            might_contain_rtl: non_basic_ascii && flags::has_rtl(text),
            might_contain_non_basic_ascii: non_basic_ascii,
        }
    }

    /// The line ending of new lines, and of all lines unless the text has mixed ones.
    pub fn eol(&self) -> Eol {
        self.eol
    }

    /// Changes the line ending of every line. Lines and columns stay the same, char offsets do
    /// not. Returns false when every line already used `eol`.
    pub fn set_eol(&mut self, eol: Eol) -> bool {
        let text = self.text();
        let Cow::Owned(changed) = eol::normalize(&text, eol) else {
            // Without line breaks only the ending of new lines changes.
            return std::mem::replace(&mut self.eol, eol) != eol;
        };
        self.rope = Rope::from_str(&changed);
        self.eol = eol;
        true
    }

    /// Not every line ends in `eol()`.
    pub(crate) fn has_mixed_eol(&self) -> bool {
        !EolCounts::of(&self.text()).are_all(self.eol)
    }

    /// The file started with a byte order mark.
    pub fn has_bom(&self) -> bool {
        self.has_bom
    }

    /// False only when there is certainly no right-to-left text. Stays true after deleting it.
    pub fn might_contain_rtl(&self) -> bool {
        self.might_contain_rtl
    }

    /// False only when the text is certainly tabs, line breaks and printable ASCII. Stays true
    /// after deleting the rest.
    pub fn might_contain_non_basic_ascii(&self) -> bool {
        self.might_contain_non_basic_ascii
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    /// The whole text, without the byte order mark.
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// The whole text in pieces, in order, without the byte order mark.
    pub fn chunks(&self) -> impl Iterator<Item = &str> {
        self.rope.chunks()
    }

    /// At least 1: an empty buffer has one empty line.
    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    /// The text of a line without its line break.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line(&self, line: usize) -> Cow<'_, str> {
        let start = self.line_start(line);
        self.rope.slice(start..start + self.line_len(line)).into()
    }

    /// The lines from `line` on, in order and without their line breaks. Much faster than
    /// [`TextBuffer::line`] for each of many lines in a row.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn lines_from(&self, line: usize) -> impl Iterator<Item = Cow<'_, str>> {
        assert!(line >= 1 && line <= self.line_count(), "no line {line}");
        let (chunks, byte, _, _) = self.rope.chunks_at_line_break(line - 1);
        // `chunks_at_line_break` starts at the chunk that holds the line start.
        let first = self.rope.line_to_byte(line - 1) - byte;
        Lines {
            chunks,
            current: "",
            skip: first,
            pending: None,
            after_cr: false,
            done: false,
        }
    }

    /// The first `max_chars` chars of a line without its line break, or the whole line when it is
    /// shorter. For a very long line this copies only what is asked for.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line_prefix(&self, line: usize, max_chars: usize) -> Cow<'_, str> {
        let start = self.line_start(line);
        let len = self.line_len(line).min(max_chars);
        self.rope.slice(start..start + len).into()
    }

    /// The number of chars in a line without its line break.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line_len(&self, line: usize) -> usize {
        let start = self.line_start(line);
        if line == self.line_count() {
            return self.len_chars() - start;
        }
        let next = self.line_start(line + 1);
        let ends_in_crlf = next - start >= 2
            && self.rope.char(next - 2) == '\r'
            && self.rope.char(next - 1) == '\n';
        next - start - if ends_in_crlf { 2 } else { 1 }
    }

    /// The column after the last char of a line.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line_max_column(&self, line: usize) -> usize {
        self.line_len(line) + 1
    }

    /// The column of the first char that is not a space or a tab, or `None` if there is none.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn first_non_whitespace_column(&self, line: usize) -> Option<usize> {
        let at = self
            .line(line)
            .chars()
            .position(|c| c != ' ' && c != '\t')?;
        Some(at + 1)
    }

    /// The column after the last char that is not a space or a tab, or `None` if there is none.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn last_non_whitespace_column(&self, line: usize) -> Option<usize> {
        let text = self.line(line);
        let trimmed = text.trim_end_matches([' ', '\t']);
        (!trimmed.is_empty()).then(|| trimmed.chars().count() + 1)
    }

    /// The nearest position that exists: in the text, and not inside a line break.
    pub fn clamp_position(&self, position: Position) -> Position {
        if position.line < 1 {
            return Position::new(1, 1);
        }
        let last = self.line_count();
        if position.line > last {
            return Position::new(last, self.line_max_column(last));
        }
        let max = self.line_max_column(position.line);
        Position::new(position.line, position.column.clamp(1, max))
    }

    /// The range with both ends moved to the nearest position that exists.
    pub fn clamp_range(&self, range: Range) -> Range {
        Range::between(
            self.clamp_position(range.start),
            self.clamp_position(range.end),
        )
    }

    /// The number of chars before a position. The position is clamped first.
    pub fn offset_at(&self, position: Position) -> usize {
        let position = self.clamp_position(position);
        self.line_start(position.line) + position.column - 1
    }

    /// The position after `offset` chars, or the end of the text if it is shorter. An offset
    /// between \r and \n gives the position before the \r.
    pub fn position_at(&self, offset: usize) -> Position {
        let offset = offset.min(self.len_chars());
        let line = self.rope.char_to_line(offset) + 1;
        let column = offset - self.line_start(line) + 1;
        Position::new(line, column.min(self.line_max_column(line)))
    }

    /// The text in a range, with its line endings. The range is clamped first.
    pub fn text_in_range(&self, range: Range) -> String {
        let range = self.clamp_range(range);
        let (start, end) = (self.offset_at(range.start), self.offset_at(range.end));
        self.rope.slice(start..end).to_string()
    }

    /// The length of the text in bytes of UTF-8, without the byte order mark.
    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    /// The byte where the char at a char offset starts. Past the end: the length.
    pub fn char_to_byte(&self, offset: usize) -> usize {
        self.rope.char_to_byte(offset.min(self.len_chars()))
    }

    /// The byte where a line starts. Past the last line: the length.
    ///
    /// # Panics
    /// When `line` is 0. Lines start at 1.
    pub fn line_to_byte(&self, line: usize) -> usize {
        assert!(line >= 1, "no line 0");
        if line > self.line_count() {
            return self.len_bytes();
        }
        self.rope.line_to_byte(line - 1)
    }

    /// The line that holds a byte. Lines start at 1.
    pub fn byte_to_line(&self, byte: usize) -> usize {
        self.rope.byte_to_line(byte.min(self.len_bytes())) + 1
    }

    /// The piece of the text that holds a byte, from that byte on. Empty at the end.
    pub fn text_from_byte(&self, byte: usize) -> &str {
        if byte >= self.len_bytes() {
            return "";
        }
        let (chunk, start, _, _) = self.rope.chunk_at_byte(byte);
        &chunk[byte - start..]
    }

    /// The byte at this index, which need not start a char.
    pub fn byte(&self, index: usize) -> Option<u8> {
        self.rope.get_byte(index)
    }

    /// The text between two bytes, in pieces. Both are clamped to the text.
    pub fn byte_chunks(&self, bytes: std::ops::Range<usize>) -> impl Iterator<Item = &str> {
        let end = bytes.end.min(self.len_bytes());
        let start = bytes.start.min(end);
        self.rope.byte_slice(start..end).chunks()
    }

    fn line_start(&self, line: usize) -> usize {
        self.rope.line_to_char(line - 1)
    }
}

/// The lines of a rope from one on, found by scanning its chunks once.
struct Lines<'a> {
    chunks: ropey::iter::Chunks<'a>,
    /// What is left of the chunk being scanned.
    current: &'a str,
    /// Bytes of the first chunk before the first line.
    skip: usize,
    /// The start of a line that began in an earlier chunk.
    pending: Option<String>,
    /// The last chunk ended in `\r`: a `\n` at the start of the next one belongs to it.
    after_cr: bool,
    done: bool,
}

impl<'a> Iterator for Lines<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Cow<'a, str>> {
        if self.done {
            return None;
        }
        loop {
            if self.current.is_empty() {
                match self.chunks.next() {
                    Some(chunk) => {
                        let skip = std::mem::take(&mut self.skip);
                        self.current = &chunk[skip..];
                        if self.after_cr {
                            self.after_cr = false;
                            if let Some(rest) = self.current.strip_prefix('\n') {
                                self.current = rest;
                            }
                        }
                        continue;
                    }
                    None => {
                        self.done = true;
                        return Some(self.pending.take().map_or(Cow::Borrowed(""), Cow::Owned));
                    }
                }
            }
            let text = self.current;
            match text.find(['\n', '\r']) {
                Some(at) => {
                    let line = &text[..at];
                    let is_cr = text.as_bytes()[at] == b'\r';
                    let mut rest = &text[at + 1..];
                    if is_cr {
                        if let Some(after) = rest.strip_prefix('\n') {
                            rest = after;
                        } else if rest.is_empty() {
                            self.after_cr = true;
                        }
                    }
                    self.current = rest;
                    return Some(match self.pending.take() {
                        Some(mut start) => {
                            start.push_str(line);
                            Cow::Owned(start)
                        }
                        None => Cow::Borrowed(line),
                    });
                }
                None => {
                    self.pending.get_or_insert_with(String::new).push_str(text);
                    self.current = "";
                }
            }
        }
    }
}

#[cfg(test)]
mod piece_tree_tests;
