//! Bracket pair guides: a line from each pair's opening bracket down to its closing bracket, and
//! horizontal lines to the brackets. Follows `getLinesBracketGuides` in VS Code 1.150.0's
//! `src/vs/editor/common/model/guidesTextModelPart.ts` and `getViewLinesBracketGuides` in
//! `src/vs/editor/common/viewModel/viewModelLines.ts` (MIT, Copyright (c) Microsoft Corporation).

use std::ops::Range;

use buffer::Position;

use crate::Editor;
use crate::columns::visible_column;
use crate::view_lines::Affinity;

/// `editor.guides.bracketPairs` and `editor.guides.bracketPairsHorizontal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketGuides {
    Off,
    /// Only for the pair around the cursor.
    Active,
    On,
}

/// Where a guide starts: at a visible column, from 1, as the vertical guides; or at a column of
/// the line, as the horizontal guide of a pair on one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideLine {
    Visible(usize),
    Column(usize),
}

/// A horizontal guide, at the top or the bottom of the line, up to a column of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Horizontal {
    pub top: bool,
    pub end_column: usize,
}

/// One guide on a line, as VS Code's `IndentGuide`. `level` picks its color; `active` is the
/// pair around the cursor, highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketGuide {
    pub start: GuideLine,
    pub horizontal: Option<Horizontal>,
    pub level: usize,
    pub active: bool,
    /// On a wrapped line, only on the rows after the one with this column.
    pub wrapped_after: Option<usize>,
    /// On a wrapped line, only on the rows up to the one with this column.
    pub wrapped_before_or_at: Option<usize>,
}

impl BracketGuide {
    fn visible(&self) -> usize {
        match self.start {
            GuideLine::Visible(column) => column,
            // VS Code's -1.
            GuideLine::Column(_) => 0,
        }
    }
}

impl Editor {
    /// The visible column of a place, from 1.
    fn visible_column_at(&self, at: Position) -> usize {
        visible_column(&self.buffer().line(at.line), at.column, self.tab_size()) + 1
    }

    /// The bracket pair guides of `lines` (from 1, the end not included), with the pair around
    /// the primary cursor as the active one.
    pub fn line_bracket_guides(&self, lines: Range<usize>) -> Vec<Vec<BracketGuide>> {
        let mut result = vec![Vec::new(); lines.len()];
        let options = self.options();
        let Some(pairs) = self.bracket_pairs() else {
            return result;
        };
        if options.bracket_pair_guides == BracketGuides::Off || lines.is_empty() {
            return result;
        }
        let (first, last) = (lines.start, lines.end - 1);
        let in_lines = buffer::Range::new(first, 1, last, self.buffer().line_max_column(last));
        let found = pairs.pairs_in(in_lines);
        let active_at = self.primary().head;
        let active = {
            let around = if first <= active_at.line && active_at.line <= last {
                found.clone()
            } else {
                pairs.pairs_in(buffer::Range::between(active_at, active_at))
            };
            around
                .into_iter()
                .rfind(|pair| pair.range.start < active_at && active_at < pair.range.end)
                .map(|pair| pair.range)
        };
        let independent = options.independent_color_pool;
        let horizontal_option = options.bracket_pair_guides_horizontal;
        for pair in found {
            let Some(close) = pair.close else { continue };
            let is_active = active == Some(pair.range);
            if !is_active && options.bracket_pair_guides != BracketGuides::On {
                continue;
            }
            let level = if independent {
                pair.level_of_type
            } else {
                pair.level
            };
            let highlighted = options.highlight_active_bracket_pair && is_active;
            let guide = |start, horizontal| BracketGuide {
                start,
                horizontal,
                level,
                active: highlighted,
                wrapped_after: None,
                wrapped_before_or_at: None,
            };
            let (start, end) = (pair.open.start, close.start);
            let horizontals = horizontal_option == BracketGuides::On
                || (horizontal_option == BracketGuides::Active && is_active);
            if pair.range.start.line == pair.range.end.line {
                if horizontals {
                    result[start.line - first].push(guide(
                        GuideLine::Column(pair.open.end.column),
                        Some(Horizontal {
                            top: false,
                            end_column: end.column,
                        }),
                    ));
                }
                continue;
            }
            let end_visible = self.visible_column_at(end);
            let start_visible = self.visible_column_at(start);
            let indent = pair.min_indent.map_or(usize::MAX, |indent| indent + 1);
            let column = start_visible.min(end_visible).min(indent);
            // Text before the closing bracket: the guide goes on to its line.
            let text_before_close = self
                .buffer()
                .first_non_whitespace_column(end.line)
                .is_some_and(|text| text < end.column);
            // As VS Code: callers ask for a line more than they show.
            let to = end.line.min(last) + usize::from(text_before_close);
            for line in start.line.max(first)..to {
                result[line - first].push(BracketGuide {
                    wrapped_after: (line == start.line).then_some(start.column),
                    wrapped_before_or_at: (line == end.line).then_some(end.column),
                    ..guide(GuideLine::Visible(column), None)
                });
            }
            if horizontals {
                if start.line >= first && start_visible > column {
                    result[start.line - first].push(guide(
                        GuideLine::Visible(column),
                        Some(Horizontal {
                            top: false,
                            end_column: start.column,
                        }),
                    ));
                }
                if end.line <= last && end_visible > column {
                    result[end.line - first].push(guide(
                        GuideLine::Visible(column),
                        Some(Horizontal {
                            top: !text_before_close,
                            end_column: end.column,
                        }),
                    ));
                }
            }
        }
        for guides in &mut result {
            guides.sort_by_key(BracketGuide::visible);
        }
        result
    }

    /// The bracket pair guides of `rows` (from 1, the end not included). On the rows a line wraps
    /// to, a guide shows as `getViewLinesBracketGuides` has it; a horizontal guide's columns are
    /// those of the line, cut to the row.
    pub fn row_bracket_guides(&self, rows: Range<usize>) -> Vec<Vec<BracketGuide>> {
        let rows: Vec<crate::ViewRow> = rows.map(|row| self.view_row(row)).collect();
        // The guides of the lines, in runs of lines one after the other.
        let mut lines: Vec<(usize, Vec<BracketGuide>)> = Vec::new();
        let mut run: Option<Range<usize>> = None;
        let mut flush = |run: &mut Option<Range<usize>>| {
            if let Some(range) = run.take() {
                // A line more, as VS Code's view asks for: a guide that goes on past the lines
                // shows on the last of them.
                let more = (range.end + 1).min(self.buffer().line_count() + 1);
                let guides = self.line_bracket_guides(range.start..more);
                lines.extend(range.zip(guides));
            }
        };
        for row in &rows {
            match &mut run {
                Some(range) if range.end == row.line => range.end += 1,
                Some(range) if range.end > row.line => {}
                _ => {
                    flush(&mut run);
                    run = Some(row.line..row.line + 1);
                }
            }
        }
        flush(&mut run);
        let buffer = self.buffer();
        rows.iter()
            .map(|row| {
                let at = lines.partition_point(|(line, _)| *line < row.line);
                let Some((_, guides)) = lines.get(at) else {
                    return Vec::new();
                };
                let row_of = |column: usize| {
                    self.view
                        .row_at(buffer, Position::new(row.line, column), Affinity::Left)
                        .index
                };
                guides
                    .iter()
                    .filter_map(|guide| {
                        if guide.wrapped_after.is_some_and(|c| row_of(c) >= row.index) {
                            return None;
                        }
                        if guide
                            .wrapped_before_or_at
                            .is_some_and(|c| row_of(c) < row.index)
                        {
                            return None;
                        }
                        let Some(horizontal) = guide.horizontal else {
                            return Some(*guide);
                        };
                        let start = match guide.start {
                            GuideLine::Column(column) => match row_of(column).cmp(&row.index) {
                                std::cmp::Ordering::Equal => GuideLine::Column(column),
                                std::cmp::Ordering::Less => GuideLine::Column(row.start_column),
                                std::cmp::Ordering::Greater => return None,
                            },
                            visible => visible,
                        };
                        let end_row = row_of(horizontal.end_column);
                        let end_column = match end_row.cmp(&row.index) {
                            std::cmp::Ordering::Equal => horizontal.end_column,
                            std::cmp::Ordering::Less => return None,
                            std::cmp::Ordering::Greater => {
                                // Horizontal guides at a visible column are not repeated.
                                if matches!(guide.start, GuideLine::Visible(_)) {
                                    return None;
                                }
                                row.end_column
                            }
                        };
                        Some(BracketGuide {
                            start,
                            horizontal: Some(Horizontal {
                                end_column,
                                ..horizontal
                            }),
                            ..*guide
                        })
                    })
                    .collect()
            })
            .collect()
    }
}
