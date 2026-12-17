//! Selecting a rectangle, with a cursor on every line. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorColumnSelection.ts`.

use buffer::{Position, Selection};

use crate::columns::{column_at_visible, visible_column};
use crate::cursor::Cursor;
use crate::{Editor, Motion};

/// The corners of the rectangle, as a line and a visible column. They can lie outside the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnSelect {
    from: (usize, usize),
    to: (usize, usize),
}

impl Editor {
    /// `cursorColumnSelectLeft` and the like: moves the second corner of the rectangle. Only the
    /// motions by character, line and page exist.
    pub fn column_select(&mut self, motion: Motion) {
        let ColumnSelect { from, to } = self.column_select_corners();
        let last = self.buffer().line_count();
        let (line, visible) = to;
        let to = match motion {
            Motion::Left => (line, visible.saturating_sub(1)),
            Motion::Right => {
                let widest = (from.0.min(line)..=from.0.max(line))
                    .map(|line| self.visible_column(line, usize::MAX))
                    .max();
                (
                    line,
                    if Some(visible) < widest {
                        visible + 1
                    } else {
                        visible
                    },
                )
            }
            Motion::Up => (line.saturating_sub(1).max(1), visible),
            Motion::PageUp => (line.saturating_sub(self.page_lines).max(1), visible),
            Motion::Down => ((line + 1).min(last), visible),
            Motion::PageDown => ((line + self.page_lines).min(last), visible),
            _ => return,
        };
        self.select_rectangle(from, to);
    }

    /// `columnSelect`: selects from the first corner to a place under the mouse. Without `extend`
    /// the place becomes the first corner too.
    pub fn column_select_to(&mut self, line: usize, visible: usize, extend: bool) {
        let to = (line.clamp(1, self.buffer().line_count()), visible);
        let from = if extend {
            self.column_select_corners().from
        } else {
            to
        };
        self.select_rectangle(from, to);
    }

    /// The rectangle so far. Before there is one, both corners follow from the primary cursor.
    fn column_select_corners(&self) -> ColumnSelect {
        self.column_select.unwrap_or_else(|| {
            let Selection { anchor, head } = self.primary();
            ColumnSelect {
                from: (anchor.line, self.visible_column(anchor.line, anchor.column)),
                to: (head.line, self.visible_column(head.line, head.column)),
            }
        })
    }

    /// How many cells lie before a column, as [`Editor::column_select_to`] counts them.
    pub fn visible_column(&self, line: usize, column: usize) -> usize {
        visible_column(&self.buffer().line(line), column, self.tab_size())
    }

    fn select_rectangle(&mut self, from: (usize, usize), to: (usize, usize)) {
        let (buffer, tab_size) = (self.buffer(), self.tab_size());
        let lines: Vec<usize> = if from.0 <= to.0 {
            (from.0..=to.0).collect()
        } else {
            (to.0..=from.0).rev().collect()
        };
        let (left, right) = (from.1.min(to.1), from.1.max(to.1));
        let select = |line: usize| {
            let text = buffer.line(line);
            let ends = [from.1, to.1].map(|visible| column_at_visible(&text, visible, tab_size));
            // A line that ends before the rectangle starts gets no cursor.
            let reached = ends.map(|column| visible_column(&text, column, tab_size));
            let outside = left != right
                && (reached[0].min(reached[1]) > right || reached[0].max(reached[1]) < left);
            let [anchor, head] = ends.map(|column| Position::new(line, column));
            (!outside).then(|| Cursor::from_selection(Selection::new(anchor, head)))
        };
        let mut cursors: Vec<Cursor> = lines.iter().filter_map(|line| select(*line)).collect();
        if cursors.is_empty() {
            // All lines end before the rectangle.
            let end =
                |line: &usize| Cursor::at(Position::new(*line, buffer.line_max_column(*line)));
            cursors = lines.iter().map(end).collect();
        }
        self.move_cursors_to(cursors);
        self.column_select = Some(ColumnSelect { from, to });
    }
}
