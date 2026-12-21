//! Adding cursors: above and below, at line ends and at other occurrences of the selected text.
//! Follows VS Code 1.150.0's `src/vs/editor/contrib/multicursor/browser/multicursor.ts`.

use buffer::{Eol, Position, Range, Selection, TextBuffer, normalize};

use crate::Editor;
use crate::SeedSearchString;
use crate::columns::byte_at;
use crate::cursor::Cursor;
use crate::motion::vertical;
use crate::words::Words;

/// What Ctrl+D looks for. It holds until the text or the cursors change in another way.
#[derive(Debug)]
pub(crate) struct Occurrences {
    needle: Needle,
    /// The word under the cursor, which the first Ctrl+D only selects.
    word: Option<Selection>,
    version: u64,
    selections: Vec<Selection>,
}

#[derive(Debug)]
struct Needle {
    /// The lines of the text.
    lines: Vec<String>,
    /// Match whole words only, and tell capitals from small letters.
    exact: bool,
}

impl Editor {
    /// `editor.action.insertCursorAbove`, or `insertCursorBelow` with `below`.
    pub fn add_cursors(&mut self, below: bool) {
        let mut cursors = Vec::new();
        for cursor in self.cursors.all() {
            let shift = |from, leftover| {
                vertical(
                    self.buffer(),
                    self.tab_size(),
                    from,
                    leftover,
                    below,
                    1,
                    false,
                )
            };
            let (start, start_leftover) = shift(cursor.start.start, cursor.start_leftover);
            let (head, leftover) = shift(cursor.head, cursor.leftover);
            cursors.push(*cursor);
            cursors.push(Cursor {
                start_leftover,
                leftover,
                ..Cursor::from_selection(Selection::new(start, head))
            });
        }
        self.move_cursors_to(cursors);
    }

    /// `editor.action.insertCursorAtEndOfEachLineSelected`
    pub fn cursors_at_line_ends(&mut self) {
        let mut cursors = Vec::new();
        for range in self.selections().iter().map(Selection::range) {
            for line in range.start.line..range.end.line {
                let end = self.buffer().line_max_column(line);
                cursors.push(Cursor::at(Position::new(line, end)));
            }
            if !range.is_empty() && range.end.column > 1 {
                cursors.push(Cursor::at(range.end));
            }
        }
        if !cursors.is_empty() {
            self.move_cursors_to(cursors);
        }
    }

    /// `editor.action.addSelectionToNextFindMatch`, or `moveSelectionToNextFindMatch` with `skip`,
    /// which lets go of the last one.
    pub fn select_next_occurrence(&mut self, skip: bool) {
        let mut session = match self.take_occurrences() {
            Some(session) => session,
            None if !skip && !self.selects_one_text() => {
                let words = self.selections().into_iter().map(|selection| {
                    Cursor::from_selection(self.word_at(selection).unwrap_or(selection))
                });
                return self.move_cursors_to(words.collect());
            }
            None => match self.find_occurrences() {
                Some(session) => session,
                None => return,
            },
        };
        let mut selections = self.selections();
        let next = session.word.take().or_else(|| {
            let last = selections.last()?.range();
            let range = session
                .needle
                .next(self.buffer(), self.separators(), last.end)?;
            Some(Selection::new(range.start, range.end))
        });
        if let Some(next) = next {
            if skip {
                selections.pop();
            }
            selections.push(next);
            let cursors = selections.into_iter().map(Cursor::from_selection);
            self.move_cursors_to(cursors.collect());
        }
        session.version = self.version();
        session.selections = self.selections();
        self.occurrences = Some(session);
    }

    /// `editor.action.selectHighlights` and `editor.action.changeAll`. The primary cursor stays
    /// where it is.
    pub fn select_all_occurrences(&mut self) {
        let session = self.take_occurrences().or_else(|| self.find_occurrences());
        let Some(Occurrences { needle, .. }) = session else {
            return;
        };
        let mut found = needle.all(self.buffer(), self.separators());
        let primary = self.primary().range();
        let touches = |range: &Range| range.start <= primary.end && primary.start <= range.end;
        if let Some(index) = found.iter().position(touches) {
            found.swap(0, index);
        }
        let select = |range: Range| Cursor::from_selection(Selection::new(range.start, range.end));
        if !found.is_empty() {
            self.move_cursors_to(found.into_iter().map(select).collect());
        }
    }

    /// `editor.action.selectHighlights` and `editor.action.changeAll`. With the keyboard in the
    /// find widget and a regular expression in it, its matches are selected (VS Code #5400).
    pub fn select_highlights(&mut self, text_focused: bool) {
        let find = self.find_state();
        if text_focused || !find.is_revealed || find.search_string.is_empty() || !find.is_regex {
            return self.select_all_occurrences();
        }
        let scopes = find.search_scope.clone().unwrap_or_default();
        let params = self.find_search_params();
        let mut found: Vec<Range> =
            crate::search::find_matches(self.buffer(), &params, &scopes, false, usize::MAX)
                .into_iter()
                .map(|found| found.range)
                .collect();
        let primary = self.primary().range();
        let touches = |range: &Range| range.start <= primary.end && primary.start <= range.end;
        if let Some(index) = found.iter().position(touches) {
            found.swap(0, index);
        }
        let select = |range: Range| Cursor::from_selection(Selection::new(range.start, range.end));
        if !found.is_empty() {
            self.move_cursors_to(found.into_iter().map(select).collect());
        }
    }

    fn separators(&self) -> &str {
        &self.options().word_separators
    }

    /// The search of the last Ctrl+D, if nothing has changed since.
    fn take_occurrences(&mut self) -> Option<Occurrences> {
        let session = self.occurrences.take()?;
        let same = session.version == self.version() && session.selections == self.selections();
        same.then_some(session)
    }

    /// Starts a search for the selected text, or for the word at a single cursor.
    fn find_occurrences(&self) -> Option<Occurrences> {
        let primary = self.primary();
        let is_word = primary.range().is_empty();
        let word = if is_word {
            Some(self.word_at(primary)?)
        } else {
            None
        };
        let range = word.unwrap_or(primary).range();
        let text = self.text_with_lf(range);
        Some(Occurrences {
            needle: Needle {
                lines: text.split('\n').map(str::to_owned).collect(),
                exact: is_word && self.cursors.all().len() == 1,
            },
            word,
            version: self.version(),
            selections: Vec::new(),
        })
    }

    /// What the Search view takes from the editor, as `getSelectionTextFromEditor` of VS Code's
    /// `searchView.ts` takes it: the selected text, over its lines, or with `allow_word` the
    /// word at a cursor without a selection. Nothing when
    /// `editor.find.seedSearchStringFromSelection` is `never`.
    pub fn search_seed(&self, allow_word: bool) -> Option<String> {
        if self.options().find.seed_search_string_from_selection == SeedSearchString::Never {
            return None;
        }
        let primary = self.primary();
        let range = if primary.range().is_empty() {
            if !allow_word {
                return None;
            }
            self.word_at(primary)?.range()
        } else {
            primary.range()
        };
        Some(self.text_with_lf(range))
    }

    /// The same text is the same here, whatever its line endings are.
    fn text_with_lf(&self, range: Range) -> String {
        normalize(&self.buffer().text_in_range(range), Eol::Lf).into_owned()
    }

    /// The word at a cursor without a selection.
    fn word_at(&self, selection: Selection) -> Option<Selection> {
        let Position { line, column } = selection.head;
        if selection.anchor != selection.head {
            return None;
        }
        let text = self.buffer().line(line);
        let (start, end) = Words::new(&text, self.separators()).touching(column)?;
        Some(Selection::new(
            Position::new(line, start),
            Position::new(line, end),
        ))
    }

    /// Whether there is one cursor, or all have selected the same text.
    fn selects_one_text(&self) -> bool {
        let ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        let text = |range: &Range| self.text_with_lf(*range).to_lowercase();
        let first = text(&ranges[0]);
        let same = |range: &Range| !range.is_empty() && text(range) == first;
        ranges[1..].iter().all(same)
    }
}

impl Needle {
    /// The first match at or behind a place, from the start again after the end of the text.
    fn next(&self, buffer: &TextBuffer, separators: &str, from: Position) -> Option<Range> {
        let count = buffer.line_count();
        (0..=count).find_map(|passed| {
            let line = (from.line - 1 + passed) % count + 1;
            let column = if passed == 0 { from.column } else { 1 };
            self.in_line(buffer, separators, Position::new(line, column))
        })
    }

    fn all(&self, buffer: &TextBuffer, separators: &str) -> Vec<Range> {
        let mut found = Vec::new();
        let mut at = Position::new(1, 1);
        while at.line <= buffer.line_count() {
            match self.in_line(buffer, separators, at) {
                Some(range) => {
                    at = range.end;
                    found.push(range);
                }
                None => at = Position::new(at.line + 1, 1),
            }
        }
        found
    }

    /// The first match that starts on the line of `from`, at or behind it.
    fn in_line(&self, buffer: &TextBuffer, separators: &str, from: Position) -> Option<Range> {
        let [first, others @ ..] = &*self.lines else {
            return None;
        };
        let last_line = from.line + others.len();
        if last_line > buffer.line_count() {
            return None;
        }
        let line = buffer.line(from.line);
        let mut rest = &line[byte_at(&line, from.column)..];
        let mut column = from.column;
        loop {
            let behind = self.strip(rest, first);
            let end = match behind {
                Some(_) if others.is_empty() => Some(column + first.chars().count()),
                Some("") => self.end_column(buffer, from.line + 1, others),
                _ => None,
            };
            if let Some(end) = end
                && (!self.exact || Words::new(&line, separators).is_whole(column - 1, end - 1))
            {
                return Some(Range::new(from.line, column, last_line, end));
            }
            let mut chars = rest.chars();
            chars.next()?;
            rest = chars.as_str();
            column += 1;
        }
    }

    /// The column behind the match, if the lines from `line` on are `others`.
    fn end_column(&self, buffer: &TextBuffer, line: usize, others: &[String]) -> Option<usize> {
        let (last, middle) = others.split_last()?;
        for (index, expected) in middle.iter().enumerate() {
            if self.strip(&buffer.line(line + index), expected) != Some("") {
                return None;
            }
        }
        self.strip(&buffer.line(line + middle.len()), last)?;
        Some(last.chars().count() + 1)
    }

    /// `text` without `start`, if it begins with it.
    fn strip<'a>(&self, text: &'a str, start: &str) -> Option<&'a str> {
        if self.exact {
            return text.strip_prefix(start);
        }
        let mut rest = text.chars();
        for expected in start.chars() {
            let actual = rest.next()?;
            if actual != expected && !actual.to_lowercase().eq(expected.to_lowercase()) {
                return None;
            }
        }
        Some(rest.as_str())
    }
}
