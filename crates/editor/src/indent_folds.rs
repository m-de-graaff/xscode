//! Folding by indentation, for text without a grammar or with `editor.foldingStrategy`
//! `indentation`. Follows `computeRanges` in VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/indentRangeProvider.ts` (MIT, Copyright (c) Microsoft
//! Corporation).

use buffer::TextBuffer;
use regress::Regex;

use crate::fold_ranges::{FoldRange, RawFold, limit_by_level};

/// The lines that start and end a region, as a language configuration's `folding.markers`.
#[derive(Debug, Clone)]
pub struct FoldMarkers {
    pub start: Regex,
    pub end: Regex,
}

impl FoldMarkers {
    /// `// #region` and `// #endregion`, which Rust, TypeScript, JavaScript and JSON all use in
    /// VS Code's language configurations.
    pub fn slash_region() -> Self {
        // Constant patterns, which a test compiles.
        Self {
            start: Regex::new(r"^\s*//\s*#?region\b").expect("the region start pattern"),
            end: Regex::new(r"^\s*//\s*#?endregion\b").expect("the region end pattern"),
        }
    }
}

/// `computeIndentLevel`: the visible width of the indentation, or `None` for a line of only
/// whitespace.
pub(crate) fn indent_level(line: &str, tab_size: usize) -> Option<usize> {
    let mut indent = 0;
    for c in line.chars() {
        match c {
            ' ' => indent += 1,
            '\t' => indent = indent - indent % tab_size + tab_size,
            _ => return Some(indent),
        }
    }
    None
}

/// A region still open, going up from the end of the text.
struct Open {
    /// The indentation; -1 for the sentinel, -2 for an end marker.
    indent: isize,
    /// The line after the last one of the region above it.
    end_above: usize,
    /// The first line: for markers, where the end marker is.
    line: usize,
}

/// What `indent_ranges` needs of a line.
#[derive(Clone, Copy)]
enum Line {
    Blank,
    Start(usize),
    End,
    Text(usize),
}

/// `computeRanges`: a range from each line to the last one after it that is indented more, and
/// from each start marker to its end marker. With `off_side`, empty lines at the end of a block
/// belong to it, as in Python. At most `limit` ranges, the least indented first.
pub fn indent_ranges(
    buffer: &TextBuffer,
    tab_size: usize,
    off_side: bool,
    markers: Option<&FoldMarkers>,
    limit: usize,
) -> Vec<FoldRange> {
    let tab_size = tab_size.max(1);
    // Read in order, which is fast, and kept small; the ranges are found from the bottom up.
    let lines: Vec<Line> = buffer
        .lines_from(1)
        .map(|text| {
            let text: &str = &text;
            let Some(indent) = indent_level(text, tab_size) else {
                return Line::Blank;
            };
            match markers {
                Some(markers) if markers.start.find(text).is_some() => Line::Start(indent),
                Some(markers) if markers.end.find(text).is_some() => Line::End,
                _ => Line::Text(indent),
            }
        })
        .collect();
    let line_count = lines.len();
    let mut found: Vec<(RawFold, usize)> = Vec::new();
    let mut open = vec![Open {
        indent: -1,
        end_above: line_count + 1,
        line: line_count + 1,
    }];
    for line in (1..=line_count).rev() {
        let indent = match lines[line - 1] {
            Line::Blank => {
                if off_side {
                    // Empty lines belong to the block above; the one below is already done.
                    if let Some(previous) = open.last_mut() {
                        previous.end_above = line;
                    }
                }
                continue;
            }
            Line::Start(indent) => {
                // Back to the end marker: the regions inside it end here.
                if let Some(at) = open.iter().rposition(|open| open.indent == -2)
                    && at > 0
                {
                    open.truncate(at + 1);
                    let previous = &mut open[at];
                    let range = RawFold {
                        start: line,
                        end: previous.line,
                        kind: None,
                    };
                    found.push((range, indent));
                    previous.line = line;
                    previous.indent = indent as isize;
                    previous.end_above = line;
                    continue;
                }
                // Without an end marker, a line like any other.
                indent
            }
            Line::End => {
                open.push(Open {
                    indent: -2,
                    end_above: line,
                    line,
                });
                continue;
            }
            Line::Text(indent) => indent,
        };
        let level = indent as isize;
        let mut previous = open.len() - 1;
        if open[previous].indent > level {
            while open[previous].indent > level {
                open.pop();
                previous -= 1;
            }
            let end = open[previous].end_above - 1;
            if end > line {
                let range = RawFold {
                    start: line,
                    end,
                    kind: None,
                };
                found.push((range, indent));
            }
        }
        if open[previous].indent == level {
            open[previous].end_above = line;
        } else {
            open.push(Open {
                indent: level,
                end_above: line,
                line,
            });
        }
    }
    found.reverse();
    let found = found
        .into_iter()
        .map(|(range, indent)| (range, indent.min(1000)))
        .collect();
    limit_by_level(found, limit)
        .into_iter()
        .map(|range| FoldRange::new(range.start, range.end))
        .collect()
}
