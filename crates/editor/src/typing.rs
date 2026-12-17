//! Typing and deleting. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/{cursorTypeOperations,cursorTypeEditOperations}.ts` and
//! `cursorDeleteOperations.ts`. Brackets and quotes that close themselves need a language (P17).

use buffer::{Position, Range, Selection, TextBuffer};
use unicode_segmentation::UnicodeSegmentation;

use crate::Editor;
use crate::columns::{after_delete_left, column_at_visible, previous_stop, visible_column};
use crate::edit::{After, Change, EditKind};
use crate::motion::{left, right};

impl Editor {
    /// Types text from the keyboard, one character at a time. A line break is Enter.
    pub fn type_text(&mut self, text: &str) {
        for grapheme in text.graphemes(true) {
            match grapheme {
                "\n" | "\r" | "\r\n" => self.new_line(),
                _ => self.type_grapheme(grapheme),
            }
        }
    }

    fn type_grapheme(&mut self, text: &str) {
        let kind = match (text, self.last_edit) {
            (" ", EditKind::FirstSpace | EditKind::MoreSpace) => EditKind::MoreSpace,
            (" ", _) => EditKind::FirstSpace,
            _ => EditKind::Typing,
        };
        let replace = |selection: Selection| Change::replace(selection.range(), text);
        let changes = self.selections().into_iter().map(replace).collect();
        let stop = self.last_edit.stops_before(kind);
        self.execute(kind, (stop, false), changes);
    }

    /// Text that an input method is still composing. Replaces the selection, or this many columns
    /// before and after every plain cursor, and puts the cursor `back` columns before the end.
    pub fn compose(&mut self, text: &str, replace: (usize, usize), back: usize) {
        let change = |selection: Selection| {
            let mut range = selection.range();
            if range.is_empty() {
                range.start.column = range.start.column.saturating_sub(replace.0).max(1);
                range.end.column += replace.1;
                range = self.buffer().clamp_range(range);
            }
            Change {
                after: After::Back(back),
                ..Change::replace(range, text)
            }
        };
        let changes = self.selections().into_iter().map(change).collect();
        let stop = self.last_edit.stops_before(EditKind::Typing);
        self.execute(EditKind::Typing, (stop, false), changes);
    }

    /// `deleteLeft`
    pub fn delete_left(&mut self) {
        let tab_size = self.tab_size();
        let stops = self.options().use_tab_stops.then(|| self.indent_size());
        self.delete(EditKind::DeletingLeft, |buffer, at| {
            before_backspace(buffer, at, tab_size, stops)
        });
    }

    /// `deleteRight`
    pub fn delete_right(&mut self) {
        self.delete(EditKind::DeletingRight, right);
    }

    /// Deletes the selections, and from every plain cursor to where `target` says.
    fn delete(&mut self, kind: EditKind, target: impl Fn(&TextBuffer, Position) -> Position) {
        let ranges: Vec<Range> = self
            .selections()
            .iter()
            .map(|selection| {
                let range = selection.range();
                if range.is_empty() {
                    Range::between(range.start, target(self.buffer(), range.start))
                } else {
                    range
                }
            })
            .collect();
        let lines = ranges
            .iter()
            .any(|range| range.start.line != range.end.line);
        let stop = lines || self.last_edit != kind;
        let delete = |range| Change::replace(range, "");
        self.execute(
            kind,
            (stop, false),
            ranges.into_iter().map(delete).collect(),
        );
    }
}

/// What Backspace deletes up to. In the indentation that is the stop before it, if it uses `stops`
/// of this width.
fn before_backspace(
    buffer: &TextBuffer,
    at: Position,
    tab_size: usize,
    stops: Option<usize>,
) -> Position {
    if at.column == 1 {
        return left(buffer, at);
    }
    let line = buffer.line(at.line);
    let text_start = buffer.first_non_whitespace_column(at.line);
    let in_indentation = text_start.is_none_or(|start| at.column <= start);
    let column = if let Some(size) = stops.filter(|_| in_indentation) {
        let stop = previous_stop(visible_column(&line, at.column, tab_size), size);
        column_at_visible(&line, stop, tab_size)
    } else {
        after_delete_left(&line, at.column)
    };
    Position::new(at.line, column)
}
