//! Moving cursors. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/{cursorMoveOperations,cursorMoveCommands}.ts`.

use buffer::{Position, TextBuffer};

use crate::Editor;
use crate::columns::{column_at_visible, next_grapheme, previous_grapheme, visible_column};
use crate::cursor::Cursor;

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
            let (to, leftover) = vertical(
                buffer,
                self.tab_size(),
                from,
                cursor.leftover,
                down,
                count,
                true,
            );
            cursor.moved(select, to, leftover)
        };
        let to = match motion {
            Motion::Left if collapse => range.start,
            Motion::Left => left(buffer, head),
            Motion::Right if collapse => range.end,
            Motion::Right => right(buffer, head),
            Motion::Up => return vertical_move(false, 1),
            Motion::Down => return vertical_move(true, 1),
            Motion::PageUp => return vertical_move(false, self.page_lines),
            Motion::PageDown => return vertical_move(true, self.page_lines),
            Motion::LineStart => {
                let text_start = buffer.first_non_whitespace_column(head.line).unwrap_or(1);
                let column = if head.column == text_start {
                    1
                } else {
                    text_start
                };
                Position::new(head.line, column)
            }
            Motion::LineEnd => Position::new(head.line, buffer.line_max_column(head.line)),
            Motion::Top => Position::new(1, 1),
            Motion::Bottom => {
                let last = buffer.line_count();
                Position::new(last, buffer.line_max_column(last))
            }
        };
        cursor.moved(select, to, 0)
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
