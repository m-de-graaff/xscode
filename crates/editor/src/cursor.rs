//! One cursor. Follows `SingleCursorState` in VS Code 1.150.0's
//! `src/vs/editor/common/cursorCommon.ts`. VS Code keeps two states per cursor, in the text and in
//! wrapped lines; without word wrap (P12) they are the same.

use buffer::{Position, Range, Selection};

/// How selecting began. Extending the selection later goes by the same unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Char,
    Word,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cursor {
    /// What was selected first: empty, or the word or line that was clicked. It stays selected
    /// while the selection grows to either side.
    pub(crate) start: Range,
    pub(crate) unit: Unit,
    /// Where the cursor is.
    pub(crate) head: Position,
    /// How far, in visible columns, the cursor would be to the right (or, when negative, the left)
    /// if its line allowed it. Up and down go back there.
    pub(crate) leftover: isize,
    /// The same for `start`, when a cursor is added above or below.
    pub(crate) start_leftover: isize,
    /// Where a wrapped line breaks at `head`, the cursor shows at the end of the row before
    /// instead of the start of the next.
    pub(crate) row_end: bool,
}

impl Cursor {
    pub(crate) fn at(position: Position) -> Self {
        Self::from_selection(Selection::cursor(position))
    }

    pub(crate) fn from_selection(selection: Selection) -> Self {
        Self {
            start: Range::between(selection.anchor, selection.anchor),
            unit: Unit::Char,
            head: selection.head,
            leftover: 0,
            start_leftover: 0,
            row_end: false,
        }
    }

    pub(crate) fn selection(&self) -> Selection {
        let forward = self.start.is_empty() || self.head > self.start.start;
        let anchor = if forward {
            self.start.start
        } else {
            self.start.end
        };
        Selection::new(anchor, self.head)
    }

    /// False only for a plain cursor. A clicked empty line counts as a selection, as in VS Code.
    pub(crate) fn has_selection(&self) -> bool {
        !self.selection().range().is_empty() || !self.start.is_empty()
    }

    /// The cursor at `head`: with `select` the selection reaches there, without it is gone.
    pub(crate) fn moved(self, select: bool, head: Position, leftover: isize) -> Self {
        if select {
            return Self {
                head,
                leftover,
                row_end: false,
                ..self
            };
        }
        Self {
            leftover,
            start_leftover: leftover,
            ..Self::at(head)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clicked_word_stays_selected_on_both_sides() {
        let word = Cursor {
            start: Range::new(1, 5, 1, 9),
            ..Cursor::at(Position::new(1, 9))
        };
        let to = |column| word.moved(true, Position::new(1, column), 0).selection();
        let selection =
            |anchor, head| Selection::new(Position::new(1, anchor), Position::new(1, head));
        assert_eq!(to(12), selection(5, 12));
        assert_eq!(to(2), selection(9, 2));
        assert_eq!(to(5), selection(9, 5));
        assert!(!word.moved(false, Position::new(1, 2), 0).has_selection());
    }
}
