//! Moving, deleting and selecting by word. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorWordOperations.ts`. Words of languages without spaces
//! (`editor.wordSegmenterLocales`) are not found.

use buffer::{Position, Range, TextBuffer};

use crate::Editor;
use crate::edit::{Change, EditKind};

/// How moving or deleting by word finds its place. The VS Code command is in the comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordStop {
    /// `deleteWordLeft` and `deleteWordRight`: like an editor, with whitespace on its own.
    Whitespace,
    /// `deleteWordStartLeft` and `deleteWordStartRight`
    Start,
    /// `deleteWordEndLeft` and `deleteWordEndRight`
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Regular,
    Separator,
    Whitespace,
}

/// A run of regular characters or of separators, as offsets in the line.
#[derive(Debug, Clone, Copy)]
struct Word {
    start: usize,
    end: usize,
    class: Class,
    /// What comes behind the word in the direction of the search.
    beyond: Class,
}

impl Word {
    /// One separator with a word right behind it, such as the dot in `.log`.
    fn is_single_separator(&self) -> bool {
        self.class == Class::Separator
            && self.end - self.start == 1
            && self.beyond == Class::Regular
    }
}

/// A line, cut into words.
pub(crate) struct Words<'a> {
    chars: Vec<char>,
    separators: &'a str,
}

impl<'a> Words<'a> {
    pub(crate) fn new(line: &str, separators: &'a str) -> Self {
        Self {
            chars: line.chars().collect(),
            separators,
        }
    }

    fn class(&self, index: usize) -> Class {
        match self.chars[index] {
            ' ' | '\t' => Class::Whitespace,
            c if self.separators.contains(c) => Class::Separator,
            _ => Class::Regular,
        }
    }

    /// The whole run around `index`, which is not whitespace.
    fn run(&self, index: usize) -> (usize, usize) {
        let class = self.class(index);
        let same = |other: &usize| self.class(*other) == class;
        let start = (0..index).rev().take_while(same).last().unwrap_or(index);
        let end = (index..self.chars.len())
            .take_while(same)
            .last()
            .unwrap_or(index)
            + 1;
        (start, end)
    }

    /// The last word that starts before an offset.
    fn before(&self, offset: usize) -> Option<Word> {
        let last = (0..offset.min(self.chars.len()))
            .rev()
            .find(|index| self.class(*index) != Class::Whitespace)?;
        let (start, end) = self.run(last);
        let beyond = start
            .checked_sub(1)
            .map_or(Class::Whitespace, |i| self.class(i));
        let class = self.class(last);
        Some(Word {
            start,
            end,
            class,
            beyond,
        })
    }

    /// The first word that ends behind an offset.
    fn after(&self, offset: usize) -> Option<Word> {
        let first =
            (offset..self.chars.len()).find(|index| self.class(*index) != Class::Whitespace)?;
        let (start, end) = self.run(first);
        let beyond = if end < self.chars.len() {
            self.class(end)
        } else {
            Class::Whitespace
        };
        let class = self.class(first);
        Some(Word {
            start,
            end,
            class,
            beyond,
        })
    }

    /// The columns of the word that touches a column, for finding its occurrences.
    pub(crate) fn touching(&self, column: usize) -> Option<(usize, usize)> {
        let offset = column - 1;
        [self.before(offset), self.after(offset)]
            .into_iter()
            .flatten()
            .find(|word| word.class == Class::Regular && (word.start..=word.end).contains(&offset))
            .map(|word| (word.start + 1, word.end + 1))
    }

    /// The columns a double click selects: a word, separators, or the gap between them.
    pub(crate) fn clicked(&self, column: usize) -> (usize, usize) {
        let offset = column - 1;
        let (before, after) = (self.before(offset), self.after(offset));
        let hit = [before, after].into_iter().flatten().find(|word| {
            let end = match word.class {
                Class::Regular => word.end + 1,
                _ => word.end,
            };
            (word.start..end).contains(&offset)
        });
        if let Some(word) = hit {
            return (word.start + 1, word.end + 1);
        }
        (
            before.map_or(0, |word| word.end) + 1,
            after.map_or(self.chars.len(), |word| word.start) + 1,
        )
    }

    /// The columns of the word that has `column` strictly inside it, for extending a selection.
    pub(crate) fn around(&self, column: usize) -> Option<(usize, usize)> {
        let offset = column - 1;
        let word = self.after(offset)?;
        let inside = word.class == Class::Regular && word.start < offset && offset < word.end;
        inside.then_some((word.start + 1, word.end + 1))
    }

    /// Whether a match at these offsets is a whole word.
    pub(crate) fn is_whole(&self, start: usize, end: usize) -> bool {
        let regular = |index: usize| self.class(index) == Class::Regular;
        let left = start == 0 || !regular(start - 1) || !regular(start);
        let right = end == self.chars.len() || !regular(end) || !regular(end - 1);
        left && right
    }
}

/// `cursorWordStartLeft`, or `cursorWordLeft` with `skip_single`, which passes a single separator
/// in front of a word.
pub(crate) fn word_start_left(
    buffer: &TextBuffer,
    separators: &str,
    at: Position,
    skip_single: bool,
) -> Position {
    let at = end_of_line_above(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let mut word = words.before(at.column - 1);
    if let Some(found) = word
        && skip_single
        && found.is_single_separator()
    {
        word = words.before(found.start);
    }
    Position::new(at.line, word.map_or(0, |word| word.start) + 1)
}

/// `cursorWordEndLeft`
pub(crate) fn word_end_left(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let at = end_of_line_above(buffer, at);
    let line = buffer.line(at.line);
    let word = end_before(&Words::new(&line, separators), at.column - 1);
    Position::new(at.line, word.unwrap_or(0) + 1)
}

/// The end of the last word that ends before an offset.
fn end_before(words: &Words, offset: usize) -> Option<usize> {
    let word = words.before(offset)?;
    if offset <= word.end {
        return Some(words.before(word.start)?.end);
    }
    Some(word.end)
}

/// `cursorWordRight`, which is also `cursorWordEndRight`: passes a single separator in front of a
/// word.
pub(crate) fn word_end_right(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let (at, _) = start_of_line_below(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let mut word = words.after(at.column - 1);
    if let Some(found) = word
        && found.is_single_separator()
    {
        word = words.after(found.end);
    }
    Position::new(at.line, word.map_or(words.chars.len(), |word| word.end) + 1)
}

/// `cursorWordStartRight`
pub(crate) fn word_start_right(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let (at, moved_down) = start_of_line_below(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let start = if moved_down {
        words.after(0).map(|word| word.start)
    } else {
        start_after(&words, at.column - 1)
    };
    Position::new(at.line, start.unwrap_or(words.chars.len()) + 1)
}

/// The start of the first word that starts behind an offset.
fn start_after(words: &Words, offset: usize) -> Option<usize> {
    let word = words.after(offset)?;
    if offset >= word.start {
        return Some(words.after(word.end)?.start);
    }
    Some(word.start)
}

fn end_of_line_above(buffer: &TextBuffer, at: Position) -> Position {
    if at.column == 1 && at.line > 1 {
        return Position::new(at.line - 1, buffer.line_max_column(at.line - 1));
    }
    at
}

fn start_of_line_below(buffer: &TextBuffer, at: Position) -> (Position, bool) {
    if at.column == buffer.line_max_column(at.line) && at.line < buffer.line_count() {
        return (Position::new(at.line + 1, 1), true);
    }
    (at, false)
}

impl Editor {
    /// `deleteWordLeft` and its variants.
    pub fn delete_word_left(&mut self, stop: WordStop) {
        self.delete_words(|editor, at| editor.word_to_the_left(at, stop));
    }

    /// `deleteWordRight` and its variants.
    pub fn delete_word_right(&mut self, stop: WordStop) {
        self.delete_words(|editor, at| editor.word_to_the_right(at, stop));
    }

    /// Deletes the selections, and from every plain cursor to where `target` says.
    fn delete_words(&mut self, target: impl Fn(&Editor, Position) -> Position) {
        let changes = self
            .selections()
            .iter()
            .map(|selection| {
                let mut range = selection.range();
                if range.is_empty() {
                    range = Range::between(range.start, target(self, range.start));
                }
                Change::replace(range, "")
            })
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    fn word_to_the_left(&self, at: Position, stop: WordStop) -> Position {
        let buffer = self.buffer();
        let line = buffer.line(at.line);
        let words = Words::new(&line, &self.options().word_separators);
        let offset = at.column - 1;
        if stop == WordStop::Whitespace {
            // More than one space or tab goes without the word before it.
            let blanks = words.chars[..offset].iter().rev();
            let blanks = blanks.take_while(|c| matches!(c, ' ' | '\t')).count();
            if blanks > 1 {
                return Position::new(at.line, at.column - blanks);
            }
        }
        let target = match stop {
            WordStop::End => end_before(&words, offset),
            _ => words.before(offset).map(|word| word.start),
        };
        match target {
            Some(target) => Position::new(at.line, target + 1),
            None if offset > 0 => Position::new(at.line, 1),
            None => end_of_line_above(buffer, at),
        }
    }

    fn word_to_the_right(&self, at: Position, stop: WordStop) -> Position {
        let buffer = self.buffer();
        let separators = &self.options().word_separators;
        let line = buffer.line(at.line);
        let words = Words::new(&line, separators);
        let offset = at.column - 1;
        if stop == WordStop::Whitespace {
            let blanks = words.chars[offset..].iter();
            let blanks = blanks.take_while(|c| matches!(c, ' ' | '\t')).count();
            if blanks > 0 {
                return Position::new(at.line, at.column + blanks);
            }
        }
        let target = match stop {
            WordStop::Start => start_after(&words, offset),
            _ => words.after(offset).map(|word| word.end),
        };
        if let Some(target) = target {
            return Position::new(at.line, target + 1);
        }
        if offset < words.chars.len() || at.line == buffer.line_count() {
            return Position::new(at.line, words.chars.len() + 1);
        }
        // The line break goes with the indentation of the next line.
        let below = buffer.line(at.line + 1);
        let words = Words::new(&below, separators);
        let start = words.after(0).map_or(words.chars.len(), |word| word.start);
        Position::new(at.line + 1, start + 1)
    }
}
