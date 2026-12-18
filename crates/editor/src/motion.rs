//! Moving cursors. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/{cursorMoveOperations,cursorMoveCommands}.ts`.

use buffer::{Position, TextBuffer};

use crate::Editor;
use crate::columns::{column_at_visible, next_grapheme, previous_grapheme, visible_column};
use crate::cursor::Cursor;
use crate::editor::head_affinity;
use crate::view_lines::{Affinity, ViewRow};
use crate::words::{word_end_left, word_end_right, word_start_left, word_start_right};

/// Where the cursors go. The VS Code command is in the comment; with `select` it is that name plus
/// `Select`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// `cursorLeft`
    Left,
    /// `cursorRight`
    Right,
    /// `cursorUp`
    Up,
    /// `cursorDown`
    Down,
    /// `cursorPageUp`
    PageUp,
    /// `cursorPageDown`
    PageDown,
    /// `cursorHome`: the first character that is not whitespace, or column 1 from there.
    LineStart,
    /// `cursorEnd`
    LineEnd,
    /// `cursorTop`
    Top,
    /// `cursorBottom`
    Bottom,
    /// `cursorWordLeft`: the start of a word, past a single separator in front of it.
    WordLeft,
    /// `cursorWordStartLeft`
    WordStartLeft,
    /// `cursorWordEndLeft`
    WordEndLeft,
    /// `cursorWordRight` and `cursorWordEndRight`
    WordRight,
    /// `cursorWordStartRight`
    WordStartRight,
}

impl Editor {
    /// Moves every cursor. With `select` the selections reach to the new place.
    pub fn move_cursors(&mut self, motion: Motion, select: bool) {
        let all = self.cursors.all();
        let cursors = all
            .iter()
            .map(|cursor| self.moved(*cursor, motion, select))
            .collect();
        self.move_cursors_to(cursors);
    }

    fn moved(&self, cursor: Cursor, motion: Motion, select: bool) -> Cursor {
        let buffer = self.buffer();
        // Without `select`, a selection first collapses to the side the cursor moves to.
        let collapse = cursor.has_selection() && !select;
        let range = cursor.selection().range();
        let head = cursor.head;
        let vertical_move = |down: bool, count: usize| {
            let from = match (collapse, down) {
                (false, _) => head,
                (true, false) => range.start,
                (true, true) => range.end,
            };
            let row_end = cursor.row_end && from == head;
            let (to, leftover, row_end) =
                self.vertical_rows(from, row_end, cursor.leftover, down, count, true);
            Cursor {
                row_end,
                ..cursor.moved(select, to, leftover)
            }
        };
        let separators = &self.options().word_separators;
        let to = match motion {
            Motion::Left if collapse => range.start,
            Motion::Left => self.past_hidden(left(buffer, head), false),
            Motion::Right if collapse => range.end,
            Motion::Right => self.past_hidden(right(buffer, head), true),
            Motion::Up => return vertical_move(false, 1),
            Motion::Down => return vertical_move(true, 1),
            Motion::PageUp => return vertical_move(false, self.page_lines),
            Motion::PageDown => return vertical_move(true, self.page_lines),
            Motion::LineStart if let Some(to) = self.row_start(&cursor) => to,
            Motion::LineStart => {
                let text_start = buffer.first_non_whitespace_column(head.line).unwrap_or(1);
                let column = if head.column == text_start {
                    1
                } else {
                    text_start
                };
                Position::new(head.line, column)
            }
            Motion::LineEnd if let Some(to) = self.row_end(&cursor) => {
                return Cursor {
                    row_end: true,
                    ..cursor.moved(select, to, 0)
                };
            }
            Motion::LineEnd => Position::new(head.line, buffer.line_max_column(head.line)),
            Motion::Top => Position::new(1, 1),
            Motion::Bottom => {
                let last = buffer.line_count();
                Position::new(last, buffer.line_max_column(last))
            }
            Motion::WordLeft => {
                // Several cursors would stop at different places.
                let skip_single = self.cursors.all().len() == 1;
                word_start_left(buffer, separators, head, skip_single)
            }
            Motion::WordStartLeft => word_start_left(buffer, separators, head, false),
            Motion::WordEndLeft => word_end_left(buffer, separators, head),
            Motion::WordRight => word_end_right(buffer, separators, head),
            Motion::WordStartRight => word_start_right(buffer, separators, head),
        };
        cursor.moved(select, to, 0)
    }
}

impl Editor {
    /// A place in hidden lines moves past them, as Left and Right move in rows in VS Code: to the
    /// line below them going forward, to the end of the line above them going back.
    fn past_hidden(&self, at: Position, forward: bool) -> Position {
        let buffer = self.buffer();
        match self.view.hidden_range(at.line) {
            Some((_, end)) if forward && end < buffer.line_count() => Position::new(end + 1, 1),
            Some((start, _)) => Position::new(start - 1, buffer.line_max_column(start - 1)),
            None => at,
        }
    }

    /// `count` rows up or down, as [`vertical`] does for lines, and whether the cursor shows at
    /// the end of its row. Follows `MoveOperations.up` and `down`, which move in rows.
    pub(crate) fn vertical_rows(
        &self,
        from: Position,
        row_end: bool,
        leftover: isize,
        down: bool,
        count: usize,
        to_edge: bool,
    ) -> (Position, isize, bool) {
        let (buffer, tab_size) = (self.buffer(), self.tab_size());
        if !self.wrapping() && !self.view.has_hidden() {
            let (to, leftover) = vertical(buffer, tab_size, from, leftover, down, count, to_edge);
            return (to, leftover, false);
        }
        let text = |row: &ViewRow| self.view_row_text(row, usize::MAX);
        let visible =
            |row: &ViewRow, column| visible_column(&text(row), row.view_column(column), tab_size);
        let affinity = if row_end {
            Affinity::Left
        } else {
            Affinity::Right
        };
        let here = self.to_view(from, affinity);
        let wanted = visible(&self.view_row(here.row), from.column).saturating_add_signed(leftover);
        let rows = self.view_row_count();
        let target = if down {
            Some(here.row + count).filter(|row| *row <= rows)
        } else {
            here.row.checked_sub(count).filter(|row| *row >= 1)
        };
        // The end of the last row: the last line may be hidden.
        let edge = if down {
            let last = self.view_row(rows);
            Position::new(last.line, last.column(last.max_column()))
        } else {
            Position::new(1, 1)
        };
        let (to, row) = match target {
            Some(target) => {
                let row = self.view_row(target);
                let column = column_at_visible(&text(&row), wanted, tab_size);
                let column = column.clamp(row.min_column(), row.max_column());
                (Position::new(row.line, row.column(column)), row)
            }
            None if to_edge => (edge, self.view.row_at(buffer, edge, Affinity::Right)),
            None => {
                let row = self.view_row(if down { rows } else { 1 });
                let column = here.column.clamp(row.min_column(), row.max_column());
                (Position::new(row.line, row.column(column)), row)
            }
        };
        let at_row_end = to.column == row.end_column && row.index + 1 < self.view.rows_of(row.line);
        if from == edge {
            return (to, 0, at_row_end);
        }
        (
            to,
            wanted as isize - visible(&row, to.column) as isize,
            at_row_end,
        )
    }

    /// Home in a wrapped row after the first: the start of its text, or of the row from there.
    /// Follows `_moveToLineStart`; `None` is Home in the whole line.
    fn row_start(&self, cursor: &Cursor) -> Option<Position> {
        let row = self
            .view
            .row_at(self.buffer(), cursor.head, head_affinity(cursor));
        if !self.wrapping() || row.index == 0 {
            return None;
        }
        let text = self.view_row_text(&row, usize::MAX);
        let text_start = text.chars().position(|c| c != ' ' && c != '\t');
        let column = row.view_column(cursor.head.column);
        if text_start.map(|index| index + 1) == Some(column) {
            return None;
        }
        let text_start = text_start.map_or(row.min_column(), |index| index + 1);
        Some(Position::new(row.line, row.column(text_start)))
    }

    /// End in a wrapped row before the last: the end of the row. Follows `_moveToLineEnd`;
    /// `None` is End in the whole line.
    fn row_end(&self, cursor: &Cursor) -> Option<Position> {
        let row = self
            .view
            .row_at(self.buffer(), cursor.head, head_affinity(cursor));
        let last_row = row.index + 1 == self.view.rows_of(row.line);
        let at_end = row.view_column(cursor.head.column) == row.max_column();
        (self.wrapping() && !last_row && !at_end).then(|| Position::new(row.line, row.end_column))
    }
}

/// One grapheme back, or the end of the line above.
pub(crate) fn left(buffer: &TextBuffer, at: Position) -> Position {
    if at.column > 1 {
        Position::new(at.line, previous_grapheme(&buffer.line(at.line), at.column))
    } else if at.line > 1 {
        Position::new(at.line - 1, buffer.line_max_column(at.line - 1))
    } else {
        at
    }
}

/// One grapheme on, or the start of the line below.
pub(crate) fn right(buffer: &TextBuffer, at: Position) -> Position {
    if at.column < buffer.line_max_column(at.line) {
        Position::new(at.line, next_grapheme(&buffer.line(at.line), at.column))
    } else if at.line < buffer.line_count() {
        Position::new(at.line + 1, 1)
    } else {
        at
    }
}

/// `count` lines up or down in the same visible column, and how far that column was missed. Past
/// the first or last line it is the start or end of the text with `to_edge`, else the same column.
pub(crate) fn vertical(
    buffer: &TextBuffer,
    tab_size: usize,
    from: Position,
    leftover: isize,
    down: bool,
    count: usize,
    to_edge: bool,
) -> (Position, isize) {
    let visible = |at: Position| visible_column(&buffer.line(at.line), at.column, tab_size);
    let wanted = visible(from).saturating_add_signed(leftover);
    let last = buffer.line_count();
    let edge = if down {
        Position::new(last, buffer.line_max_column(last))
    } else {
        Position::new(1, 1)
    };

    let fits = if down {
        from.line + count <= last
    } else {
        from.line > count
    };
    let to = if fits {
        let line = if down {
            from.line + count
        } else {
            from.line - count
        };
        let column = column_at_visible(&buffer.line(line), wanted, tab_size);
        Position::new(line, column)
    } else if to_edge {
        edge
    } else {
        Position::new(
            edge.line,
            from.column.min(buffer.line_max_column(edge.line)),
        )
    };
    if from == edge {
        return (to, 0);
    }
    (to, wanted as isize - visible(to) as isize)
}
