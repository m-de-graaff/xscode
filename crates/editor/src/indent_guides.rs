//! Indent guides: how many guides each line shows, and which guide is active around the cursor.
//! Follows `getLinesIndentGuides` and `getActiveIndentGuide` in VS Code 1.150.0's
//! `src/vs/editor/common/model/guidesTextModelPart.ts` (MIT, Copyright (c) Microsoft
//! Corporation).

use std::ops::Range;

use buffer::TextBuffer;

use crate::Editor;
use crate::indent_folds::indent_level;

/// The guide at the cursor: `indent` guides deep, from line `start` to `end`. An `indent` of 0
/// shows no guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveIndentGuide {
    pub start: usize,
    pub end: usize,
    pub indent: usize,
}

/// Reads the indentation of lines, for the guides.
struct Indents<'a> {
    buffer: &'a TextBuffer,
    tab_size: usize,
    indent_size: usize,
    /// Python-like languages, where a block ends at the line that is indented less. None of ours.
    off_side: bool,
}

/// Where the nearest line with content is, and how far it is indented. `None` before it is
/// looked for (VS Code's -2), `Some(None)` when there is none (-1).
type Content = Option<Option<(usize, usize)>>;

impl Indents<'_> {
    /// `_computeIndentLevel`: of the line at `index`, from 0.
    fn indent(&self, index: usize) -> Option<usize> {
        indent_level(&self.buffer.line(index + 1), self.tab_size)
    }

    fn levels(&self, indent: usize) -> usize {
        indent.div_ceil(self.indent_size)
    }

    fn above(&self, line: usize) -> Option<(usize, usize)> {
        (0..line.saturating_sub(1))
            .rev()
            .find_map(|index| self.indent(index).map(|indent| (index, indent)))
    }

    fn below(&self, line: usize) -> Option<(usize, usize)> {
        (line..self.buffer.line_count())
            .find_map(|index| self.indent(index).map(|indent| (index, indent)))
    }

    /// `_getIndentLevelForWhitespaceLine`
    fn whitespace_level(&self, above: Option<usize>, below: Option<usize>) -> usize {
        let (Some(above), Some(below)) = (above, below) else {
            // At the top or bottom of the file.
            return 0;
        };
        if above < below {
            // Inside the region above.
            1 + above / self.indent_size
        } else if above == below || self.off_side {
            // Between two regions, or at the level of the region below.
            self.levels(below)
        } else {
            // Inside the region that ends below.
            1 + below / self.indent_size
        }
    }
}

fn indent_of(content: Content) -> Option<usize> {
    content.flatten().map(|(_, indent)| indent)
}

/// `getLinesIndentGuides`: how many guides each of `lines` (from 1, the end not included) shows.
/// A line of only whitespace shows those of the lines around it.
pub fn line_indent_guides(
    buffer: &TextBuffer,
    lines: Range<usize>,
    tab_size: usize,
    indent_size: usize,
) -> Vec<usize> {
    let indents = Indents {
        buffer,
        tab_size: tab_size.max(1),
        indent_size: indent_size.max(1),
        off_side: false,
    };
    let mut above: Content = None;
    let mut below: Content = None;
    let mut result = Vec::with_capacity(lines.len());
    for (line, text) in lines.clone().zip(buffer.lines_from(lines.start)) {
        if let Some(indent) = indent_level(&text, indents.tab_size) {
            above = Some(Some((line - 1, indent)));
            result.push(indents.levels(indent));
            continue;
        }
        if above.is_none() {
            above = Some(indents.above(line));
        }
        let stale = match below {
            None => true,
            Some(Some((index, _))) => index < line - 1,
            Some(None) => false,
        };
        if stale {
            below = Some(indents.below(line));
        }
        result.push(indents.whitespace_level(indent_of(above), indent_of(below)));
    }
    result
}

/// `getActiveIndentGuide`: the guide that the cursor on `line` is in, looked for within `min` to
/// `max`: the deepest level of the line, from where it starts to where it ends. On the first line
/// of a block, the guide of the block; on its last, the same.
pub fn active_indent_guide(
    buffer: &TextBuffer,
    line: usize,
    min: usize,
    max: usize,
    tab_size: usize,
    indent_size: usize,
) -> ActiveIndentGuide {
    let indents = Indents {
        buffer,
        tab_size: tab_size.max(1),
        indent_size: indent_size.max(1),
        off_side: false,
    };
    let line_count = buffer.line_count();
    let (mut up_above, mut up_below): (Content, Content) = (None, None);
    let (mut down_above, mut down_below): (Content, Content) = (None, None);
    let (mut go_up, mut go_down) = (true, true);
    let (mut start, mut end, mut indent) = (0, 0, 0);
    let mut initial = 0;
    for distance in 0usize.. {
        if !(go_up || go_down) {
            break;
        }
        let up = line.checked_sub(distance).filter(|&up| up >= 1);
        let down = line + distance;
        if distance > 1 && up.is_none_or(|up| up < min) {
            go_up = false;
        }
        if distance > 1 && (down > line_count || down > max) {
            go_down = false;
        }
        if distance > 50_000 {
            // Stop looking.
            go_up = false;
            go_down = false;
        }

        let mut up_level = None;
        if let Some(up) = up.filter(|_| go_up) {
            if let Some(current) = indents.indent(up - 1) {
                up_below = Some(Some((up - 1, current)));
                up_level = Some(indents.levels(current));
            } else {
                // `up_resolveIndents`
                let stale = match up_above {
                    None => true,
                    Some(Some((index, _))) => index > up - 1,
                    Some(None) => false,
                };
                if stale {
                    up_above = Some(indents.above(up));
                }
                if up_below.is_none() {
                    up_below = Some(indents.below(up));
                }
                up_level = Some(indents.whitespace_level(indent_of(up_above), indent_of(up_below)));
            }
        }

        let mut down_level = None;
        if go_down && down <= line_count {
            if let Some(current) = indents.indent(down - 1) {
                down_above = Some(Some((down - 1, current)));
                down_level = Some(indents.levels(current));
            } else {
                // `down_resolveIndents`
                if down_above.is_none() {
                    down_above = Some(indents.above(down));
                }
                let stale = match down_below {
                    None => true,
                    Some(Some((index, _))) => index < down - 1,
                    Some(None) => false,
                };
                if stale {
                    down_below = Some(indents.below(down));
                }
                down_level =
                    Some(indents.whitespace_level(indent_of(down_above), indent_of(down_below)));
            }
        }

        if distance == 0 {
            initial = up_level.unwrap_or(0);
            continue;
        }

        if distance == 1 {
            if down <= line_count && down_level == Some(initial + 1) {
                // The start of a block: the guide of the block, not of the one around it.
                go_up = false;
                (start, end) = (down, down);
                indent = initial + 1;
                continue;
            }
            if let Some(up) = up
                && up_level.is_some_and(|level| level == initial + 1)
            {
                // The end of a block, as above.
                go_down = false;
                (start, end) = (up, up);
                indent = initial + 1;
                continue;
            }
            (start, end) = (line, line);
            indent = initial;
            if indent == 0 {
                return ActiveIndentGuide { start, end, indent };
            }
        }

        if go_up {
            match (up, up_level) {
                (Some(up), Some(level)) if level >= indent => start = up,
                _ => go_up = false,
            }
        }
        if go_down {
            match down_level {
                Some(level) if level >= indent => end = down,
                _ => go_down = false,
            }
        }
    }
    ActiveIndentGuide { start, end, indent }
}

impl Editor {
    /// How many indent guides each of `lines` (from 1, the end not included) shows, or none with
    /// `editor.guides.indentation` off.
    pub fn indent_guides(&self, lines: Range<usize>) -> Vec<usize> {
        if !self.options().indent_guides {
            return vec![0; lines.len()];
        }
        line_indent_guides(self.buffer(), lines, self.tab_size(), self.indent_size())
    }

    /// How many guides each of `rows` (from 1, the end not included) shows: those of its line,
    /// and none on the rows a long line wraps to when they start at the left edge, as VS Code's
    /// `getViewLinesIndentGuides` blocks them. Hidden lines are not read.
    pub fn row_indent_guides(&self, rows: Range<usize>) -> Vec<usize> {
        let rows: Vec<crate::ViewRow> = rows.map(|row| self.view_row(row)).collect();
        // The lines of the rows, in runs of lines one after the other.
        let mut guides: Vec<(usize, usize)> = Vec::new();
        let mut run: Option<Range<usize>> = None;
        let mut flush = |run: &mut Option<Range<usize>>| {
            if let Some(lines) = run.take() {
                let levels = self.indent_guides(lines.clone());
                guides.extend(lines.zip(levels));
            }
        };
        for row in &rows {
            match &mut run {
                Some(lines) if lines.end == row.line => lines.end += 1,
                Some(lines) if lines.end > row.line => {}
                _ => {
                    flush(&mut run);
                    run = Some(row.line..row.line + 1);
                }
            }
        }
        flush(&mut run);
        rows.iter()
            .map(|row| {
                if row.index > 0 && row.indent == 0 {
                    return 0;
                }
                let at = guides.partition_point(|&(line, _)| line < row.line);
                guides.get(at).map_or(0, |&(_, levels)| levels)
            })
            .collect()
    }

    /// The guide at the primary cursor, looked for within `lines` (from 1, the end not
    /// included), such as those in view. `None` when it is not highlighted.
    pub fn active_indent_guide(&self, lines: Range<usize>) -> Option<ActiveIndentGuide> {
        let options = self.options();
        if !options.indent_guides
            || options.highlight_active_indentation == crate::HighlightActiveIndentation::Off
        {
            return None;
        }
        let line = self.primary().head.line;
        let guide = active_indent_guide(
            self.buffer(),
            line,
            lines.start.max(1),
            lines.end.saturating_sub(1).max(1),
            self.tab_size(),
            self.indent_size(),
        );
        (guide.indent > 0).then_some(guide)
    }
}
