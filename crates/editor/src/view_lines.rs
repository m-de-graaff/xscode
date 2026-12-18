//! The rows that lines are drawn in. Follows `ViewModelLinesFromProjectedModel` in VS Code
//! 1.150.0's `src/vs/editor/common/viewModel/viewModelLines.ts` and `ModelLineProjectionData` in
//! `src/vs/editor/common/modelLineProjectionData.ts`. Without word wrap a line is one row.

use buffer::{AppliedEdit, Position, Range, TextBuffer};

use crate::wrap::{LineBreaks, WrapOptions, line_breaks};

/// `LARGE_FILE_SIZE_THRESHOLD` and `LARGE_FILE_LINE_COUNT_THRESHOLD` in VS Code's `textModel.ts`:
/// over these, VS Code does not wrap (`isTooLargeForTokenization` picks the identity lines).
const LARGE_FILE_SIZE: usize = 20 * 1024 * 1024;
const LARGE_FILE_LINES: usize = 300 * 1000;

/// A place in the rows. Columns count from 1 and include the indentation of a wrapped row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewPosition {
    pub row: usize,
    pub column: usize,
}

/// Which row a place at a break goes to: the end of the row before, or the start of the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affinity {
    Left,
    Right,
}

/// One row: a part of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRow {
    pub line: usize,
    /// Which part of its line, from 0.
    pub index: usize,
    /// The columns of the line where the row starts and ends. The end is where the next starts.
    pub start_column: usize,
    pub end_column: usize,
    /// How many columns of space come before the text.
    pub indent: usize,
    /// The visible column of the line where the row's drawing starts, for the tab stops:
    /// `startVisibleColumn` in VS Code's `modelLineProjection.ts`.
    pub start_visible: usize,
}

impl ViewRow {
    /// The view column of a column of the line.
    pub fn view_column(&self, column: usize) -> usize {
        column.clamp(self.start_column, self.end_column) - self.start_column + 1 + self.indent
    }

    /// The column of the line at a view column. The indentation is the start of the row.
    pub fn column(&self, view_column: usize) -> usize {
        let past_indent = view_column.saturating_sub(self.indent + 1);
        (self.start_column + past_indent).min(self.end_column)
    }

    /// The first and last view column.
    pub fn min_column(&self) -> usize {
        self.indent + 1
    }

    pub fn max_column(&self) -> usize {
        self.view_column(self.end_column)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ViewLines {
    options: Option<WrapOptions>,
    /// Per line, where it breaks. Empty without wrapping.
    breaks: Vec<Option<LineBreaks>>,
    /// The rows before each line, and the number of rows at the end. Empty without wrapping.
    starts: Vec<usize>,
}

/// Whether VS Code would wrap this text at all.
pub(crate) fn can_wrap(buffer: &TextBuffer) -> bool {
    buffer.len_chars() <= LARGE_FILE_SIZE && buffer.line_count() <= LARGE_FILE_LINES
}

fn breaks_of(line: &str, options: &WrapOptions) -> Option<LineBreaks> {
    // Most lines are short ASCII without tabs: no row can be too long.
    let plain = line.len() <= options.column && line.bytes().all(|b| (b' '..=b'~').contains(&b));
    if plain {
        None
    } else {
        line_breaks(line, options)
    }
}

impl ViewLines {
    pub(crate) fn options(&self) -> Option<&WrapOptions> {
        self.options.as_ref()
    }

    /// Wraps every line again, or stops wrapping. Returns whether anything changed.
    pub(crate) fn set_options(
        &mut self,
        buffer: &TextBuffer,
        options: Option<WrapOptions>,
    ) -> bool {
        let options = options.filter(|_| can_wrap(buffer));
        if options == self.options {
            return false;
        }
        self.options = options;
        self.rebuild(buffer);
        true
    }

    pub(crate) fn rebuild(&mut self, buffer: &TextBuffer) {
        self.breaks.clear();
        if let Some(options) = &self.options {
            self.breaks = buffer
                .lines_from(1)
                .map(|line| breaks_of(&line, options))
                .collect();
        }
        self.count();
    }

    fn count(&mut self) {
        self.starts.clear();
        if self.options.is_none() {
            return;
        }
        self.starts.reserve(self.breaks.len() + 1);
        let mut rows = 0;
        for breaks in &self.breaks {
            self.starts.push(rows);
            rows += breaks.as_ref().map_or(1, |breaks| breaks.offsets.len());
        }
        self.starts.push(rows);
    }

    /// Follows edits: wraps the lines they changed again.
    pub(crate) fn text_changed(&mut self, buffer: &TextBuffer, edits: &[AppliedEdit]) {
        let Some(options) = self.options.clone() else {
            return;
        };
        if !can_wrap(buffer) {
            self.options = None;
            self.rebuild(buffer);
            return;
        }
        // Groups of edits that touch the same lines, as old and new line spans.
        let mut edits: Vec<&AppliedEdit> = edits.iter().collect();
        edits.sort_by_key(|edit| edit.old_range.start);
        let mut groups: Vec<(Range, Range)> = Vec::new();
        for edit in edits {
            match groups.last_mut() {
                Some((old, new)) if edit.old_range.start.line <= old.end.line => {
                    old.end = old.end.max(edit.old_range.end);
                    new.end = new.end.max(edit.new_range.end);
                }
                _ => groups.push((edit.old_range, edit.new_range)),
            }
        }
        for (old, new) in groups.into_iter().rev() {
            let lines =
                (new.start.line..=new.end.line).map(|line| breaks_of(&buffer.line(line), &options));
            self.breaks
                .splice(old.start.line - 1..old.end.line, lines.collect::<Vec<_>>());
        }
        self.count();
    }

    pub(crate) fn row_count(&self, buffer: &TextBuffer) -> usize {
        self.starts.last().copied().unwrap_or(buffer.line_count())
    }

    fn breaks(&self, line: usize) -> Option<&LineBreaks> {
        self.breaks.get(line - 1).and_then(Option::as_ref)
    }

    /// The first row of a line.
    pub(crate) fn first_row(&self, line: usize) -> usize {
        self.starts.get(line - 1).map_or(line, |rows| rows + 1)
    }

    /// The rows of a line.
    pub(crate) fn rows_of(&self, line: usize) -> usize {
        self.breaks(line).map_or(1, |breaks| breaks.offsets.len())
    }

    pub(crate) fn row(&self, buffer: &TextBuffer, row: usize) -> ViewRow {
        let row = row.clamp(1, self.row_count(buffer));
        let line = if self.starts.is_empty() {
            row
        } else {
            self.starts.partition_point(|&before| before < row)
        };
        self.row_of_line(buffer, line, row - self.first_row(line))
    }

    pub(crate) fn row_of_line(&self, buffer: &TextBuffer, line: usize, index: usize) -> ViewRow {
        let Some(breaks) = self.breaks(line) else {
            return ViewRow {
                line,
                index: 0,
                start_column: 1,
                end_column: buffer.line_max_column(line),
                indent: 0,
                start_visible: 0,
            };
        };
        let index = index.min(breaks.offsets.len() - 1);
        let start = if index == 0 {
            0
        } else {
            breaks.offsets[index - 1]
        };
        ViewRow {
            line,
            index,
            start_column: start + 1,
            end_column: breaks.offsets[index] + 1,
            indent: if index == 0 { 0 } else { breaks.indent },
            start_visible: if index == 0 {
                0
            } else {
                breaks.visible_columns[index - 1] as usize
            },
        }
    }

    /// The row a place of the text is in. At a break, `affinity` picks the row.
    pub(crate) fn to_view(
        &self,
        buffer: &TextBuffer,
        at: Position,
        affinity: Affinity,
    ) -> ViewPosition {
        let row = self.row_at(buffer, at, affinity);
        ViewPosition {
            row: self.first_row(at.line) + row.index,
            column: row.view_column(at.column),
        }
    }

    pub(crate) fn row_at(&self, buffer: &TextBuffer, at: Position, affinity: Affinity) -> ViewRow {
        let index = self.breaks(at.line).map_or(0, |breaks| {
            let offset = at.column - 1;
            let last = breaks.offsets.len() - 1;
            let index = breaks
                .offsets
                .partition_point(|&stop| stop <= offset)
                .min(last);
            let at_break = index > 0 && breaks.offsets[index - 1] == offset;
            if at_break && affinity == Affinity::Left {
                index - 1
            } else {
                index
            }
        });
        self.row_of_line(buffer, at.line, index)
    }

    /// The place of the text at a place in the rows.
    pub(crate) fn to_model(&self, buffer: &TextBuffer, at: ViewPosition) -> Position {
        let row = self.row(buffer, at.row);
        Position::new(row.line, row.column(at.column))
    }

    /// The text drawn in a row, with the spaces of its indentation, at most `max_chars` of the
    /// line.
    pub(crate) fn row_text(&self, buffer: &TextBuffer, row: &ViewRow, max_chars: usize) -> String {
        if row.start_column == 1
            && row.indent == 0
            && row.end_column == buffer.line_max_column(row.line)
        {
            return buffer.line_prefix(row.line, max_chars).into();
        }
        let end = row
            .end_column
            .min(row.start_column.saturating_add(max_chars));
        let text = buffer.text_in_range(Range::new(row.line, row.start_column, row.line, end));
        " ".repeat(row.indent) + &text
    }
}
