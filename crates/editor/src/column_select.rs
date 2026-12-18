//! Selecting a rectangle, with a cursor on every line. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorColumnSelection.ts`, over rows as VS Code's view model has
//! them: where lines wrap or fold, the rectangle goes by what is drawn.

use buffer::{Position, Selection};

use crate::columns::{column_at_visible, visible_column};
use crate::cursor::Cursor;
use crate::{Affinity, Editor, Motion, ViewPosition};

/// The corners of the rectangle, as a row and a visible column of the row's text. They can lie
/// outside the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnSelect {
    from: (usize, usize),
    to: (usize, usize),
}

impl Editor {
    /// `cursorColumnSelectLeft` and the like: moves the second corner of the rectangle by a
    /// character, a row or a page. Only those motions exist.
    pub fn column_select(&mut self, motion: Motion) {
        let ColumnSelect { from, to } = self.column_select_corners();
        let last = self.view_row_count();
        let (row, visible) = to;
        let to = match motion {
            Motion::Left => (row, visible.saturating_sub(1)),
            Motion::Right => {
                let widest = (from.0.min(row)..=from.0.max(row))
                    .map(|row| visible_column(&self.row_text(row), usize::MAX, self.tab_size()))
                    .max();
                (
                    row,
                    if Some(visible) < widest {
                        visible + 1
                    } else {
                        visible
                    },
                )
            }
            Motion::Up => (row.saturating_sub(1).max(1), visible),
            Motion::PageUp => (row.saturating_sub(self.page_lines).max(1), visible),
            Motion::Down => ((row + 1).min(last), visible),
            Motion::PageDown => ((row + self.page_lines).min(last), visible),
            _ => return,
        };
        self.select_rectangle(from, to);
    }

    /// `columnSelect`: selects from the first corner to a place under the mouse, a row and a
    /// visible column of it. Without `extend` the place becomes the first corner too.
    pub fn column_select_to(&mut self, row: usize, visible: usize, extend: bool) {
        let to = (row.clamp(1, self.view_row_count()), visible);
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
            let corner = |at: Position| {
                let at = self.to_view(at, Affinity::Right);
                let text = self.row_text(at.row);
                (at.row, visible_column(&text, at.column, self.tab_size()))
            };
            ColumnSelect {
                from: corner(anchor),
                to: corner(head),
            }
        })
    }

    /// How many cells lie before a column of a line.
    pub fn visible_column(&self, line: usize, column: usize) -> usize {
        visible_column(&self.buffer().line(line), column, self.tab_size())
    }

    /// The column nearest to where this many cells lie before it, on a line.
    pub fn column_at_visible(&self, line: usize, visible: usize) -> usize {
        column_at_visible(&self.buffer().line(line), visible, self.tab_size())
    }

    /// How many cells lie before a view column of a row, as [`Editor::column_select_to`] counts
    /// them: in the row's text, its indentation as spaces, as VS Code's view model has it.
    pub fn row_visible_column(&self, row: usize, view_column: usize) -> usize {
        visible_column(&self.row_text(row), view_column, self.tab_size())
    }

    fn row_text(&self, row: usize) -> String {
        self.view_row_text(&self.view_row(row), usize::MAX)
    }

    fn select_rectangle(&mut self, from: (usize, usize), to: (usize, usize)) {
        let tab_size = self.tab_size();
        let rows: Vec<usize> = if from.0 <= to.0 {
            (from.0..=to.0).collect()
        } else {
            (to.0..=from.0).rev().collect()
        };
        let (left, right) = (from.1.min(to.1), from.1.max(to.1));
        let select = |row: usize| {
            let text = self.row_text(row);
            let ends = [from.1, to.1].map(|visible| column_at_visible(&text, visible, tab_size));
            // A row that ends before the rectangle starts gets no cursor.
            let reached = ends.map(|column| visible_column(&text, column, tab_size));
            let outside = left != right
                && (reached[0].min(reached[1]) > right || reached[0].max(reached[1]) < left);
            let [anchor, head] = ends.map(|column| self.to_model(ViewPosition { row, column }));
            (!outside).then(|| Cursor::from_selection(Selection::new(anchor, head)))
        };
        let mut cursors: Vec<Cursor> = rows.iter().filter_map(|row| select(*row)).collect();
        if cursors.is_empty() {
            // All rows end before the rectangle.
            let end = |row: &usize| {
                let max = self.view_row(*row).max_column();
                Cursor::at(self.to_model(ViewPosition {
                    row: *row,
                    column: max,
                }))
            };
            cursors = rows.iter().map(end).collect();
        }
        self.move_cursors_to(cursors);
        self.column_select = Some(ColumnSelect { from, to });
    }
}
