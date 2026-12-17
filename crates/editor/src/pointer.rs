//! Selecting with the mouse. Follows `moveTo`, `line` and `word` in VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorMoveCommands.ts`, and `CreateCursor` and
//! `LastCursorMoveToSelect` in `src/vs/editor/browser/coreCommands.ts`.

use buffer::{Position, Range};

use crate::Editor;
use crate::columns::grapheme_start;
use crate::cursor::{Cursor, Unit};
use crate::editor::line_end_or_next;
use crate::words::Words;

impl Editor {
    /// Puts the primary cursor at a place and drops the others: a click, or two or three on a
    /// word or line. With `extend` the selection reaches there, by the unit it began with.
    pub fn select_at(&mut self, at: Position, unit: Unit, extend: bool) {
        let cursor = self.selected(self.cursors.primary(), at, unit, extend);
        self.move_cursors_to(vec![cursor]);
    }

    /// The same for the cursor that was added last. The others stay.
    pub fn select_at_last(&mut self, at: Position, unit: Unit, extend: bool) {
        let mut cursors = self.cursors.all().to_vec();
        let last = self.cursors.last_added();
        cursors[last] = self.selected(cursors[last], at, unit, extend);
        self.move_cursors_to(cursors);
    }

    /// `createCursor`: adds a cursor, or removes the one that is there already.
    pub fn toggle_cursor(&mut self, at: Position, unit: Unit) {
        let added = self.selected(self.cursors.primary(), at, unit, false);
        let mut cursors = self.cursors.all().to_vec();
        let there = cursors.iter().position(|cursor| {
            let range = cursor.selection().range();
            (range.start..=range.end).contains(&added.head)
        });
        match there {
            Some(index) if cursors.len() > 1 => {
                cursors.remove(index);
            }
            _ => cursors.push(added),
        }
        self.move_cursors_to(cursors);
    }

    fn selected(&self, cursor: Cursor, at: Position, unit: Unit, extend: bool) -> Cursor {
        let at = self.buffer().clamp_position(at);
        let at = Position::new(
            at.line,
            grapheme_start(&self.buffer().line(at.line), at.column),
        );
        let unit = if extend && unit == Unit::Char {
            cursor.unit
        } else {
            unit
        };
        let selected = |start, end| Cursor {
            start: Range::between(start, end),
            unit,
            ..Cursor::at(end)
        };
        match (unit, extend) {
            (Unit::Char, _) => cursor.moved(extend, at, 0),
            (Unit::Word, false) => {
                let line = self.buffer().line(at.line);
                let words = Words::new(&line, &self.options().word_separators);
                let (start, end) = words.clicked(at.column);
                selected(Position::new(at.line, start), Position::new(at.line, end))
            }
            (Unit::Word, true) => cursor.moved(true, self.extended_by_word(cursor, at), 0),
            (Unit::Line, false) => selected(
                Position::new(at.line, 1),
                line_end_or_next(self.buffer(), at.line),
            ),
            (Unit::Line, true) => {
                let head = match at.line.cmp(&cursor.start.start.line) {
                    std::cmp::Ordering::Less => Position::new(at.line, 1),
                    std::cmp::Ordering::Equal => cursor.start.end,
                    std::cmp::Ordering::Greater => line_end_or_next(self.buffer(), at.line),
                };
                cursor.moved(true, head, 0)
            }
        }
    }

    /// Where a selection that began with a word ends when it is extended to a place.
    fn extended_by_word(&self, cursor: Cursor, at: Position) -> Position {
        let first = cursor.start;
        let in_first = |position| (first.start..=first.end).contains(&position);
        if in_first(at) {
            return Position::new(at.line, first.end.column);
        }
        let line = self.buffer().line(at.line);
        let words = Words::new(&line, &self.options().word_separators);
        let (start, end) = words.around(at.column).unwrap_or((at.column, at.column));
        let before = at <= first.start;
        let to = Position::new(at.line, if before { start } else { end });
        match (in_first(to), before) {
            (false, _) => to,
            (true, true) => Position::new(at.line, first.end.column),
            (true, false) => Position::new(at.line, first.start.column),
        }
    }
}
