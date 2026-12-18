//! What the parts of a line are, for their colors.

use std::ops::Range;

use buffer::TextBuffer;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, QueryCursor, TextProvider, Tree};

use crate::Language;

/// `editor.maxTokenizationLineLength` (default 20000): VS Code does not color the rest of a longer
/// line.
pub const MAX_LINE_CHARS: usize = 20_000;

/// What a part of the text is. The names follow tree-sitter's capture names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Highlight {
    Keyword,
    String,
    Escape,
    Comment,
    Number,
    Constant,
    Type,
    Function,
    Macro,
    Variable,
    Parameter,
    Property,
    Attribute,
    Label,
    Namespace,
    Tag,
    Operator,
    Punctuation,
}

impl Highlight {
    /// The highlight of a capture name, by its longest known prefix: `function.method.call` is a
    /// function. `None` for names without one, such as `embedded`.
    pub fn from_capture(name: &str) -> Option<Highlight> {
        const NAMES: &[(&str, Highlight)] = &[
            ("keyword", Highlight::Keyword),
            ("string.special.key", Highlight::Property),
            ("string.escape", Highlight::Escape),
            ("string", Highlight::String),
            ("escape", Highlight::Escape),
            ("comment", Highlight::Comment),
            ("number", Highlight::Number),
            ("constant.numeric", Highlight::Number),
            ("constant", Highlight::Constant),
            ("boolean", Highlight::Constant),
            ("type", Highlight::Type),
            ("constructor", Highlight::Type),
            ("function.macro", Highlight::Macro),
            ("function", Highlight::Function),
            ("method", Highlight::Function),
            ("variable.parameter", Highlight::Parameter),
            // `self` and `this` look like keywords, as in VS Code.
            ("variable.builtin", Highlight::Keyword),
            ("variable", Highlight::Variable),
            ("property", Highlight::Property),
            ("attribute", Highlight::Attribute),
            ("label", Highlight::Label),
            ("module", Highlight::Namespace),
            ("namespace", Highlight::Namespace),
            ("tag", Highlight::Tag),
            ("operator", Highlight::Operator),
            ("punctuation", Highlight::Punctuation),
        ];
        NAMES
            .iter()
            .filter(|(prefix, _)| {
                name == *prefix
                    || name
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with('.'))
            })
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(_, highlight)| *highlight)
    }
}

/// A part of a line with a highlight. Offsets count chars from the start of the line, from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub chars: Range<usize>,
    pub highlight: Highlight,
}

/// The highlights of `lines` (from 1, the end not included), one list per line, in order.
pub(crate) fn highlights(
    tree: &Tree,
    language: Language,
    buffer: &TextBuffer,
    lines: Range<usize>,
) -> Vec<Vec<Span>> {
    let lines = lines.start.max(1)..lines.end.min(buffer.line_count() + 1);
    if lines.is_empty() {
        return Vec::new();
    }
    let query = language.highlights();
    let names = query.capture_names();
    // The colored part of each line: up to MAX_LINE_CHARS, the rest is not looked at.
    let parts: Vec<Range<usize>> = lines
        .clone()
        .map(|line| {
            let start = buffer.line_to_byte(line);
            let len = buffer.line_prefix(line, MAX_LINE_CHARS).len();
            start..start + len
        })
        .collect();
    // (start, end, pattern, highlight) of each capture of a node. Lines in a row go in one query,
    // up to the end of a line that is cut off: a minified file is one very long line.
    let mut captures = Vec::new();
    let mut cursor = QueryCursor::new();
    let mut from = 0;
    for (index, part) in parts.iter().enumerate() {
        let cut = buffer.line_len(lines.start + index) > MAX_LINE_CHARS;
        if !cut && index + 1 < parts.len() {
            continue;
        }
        cursor.set_byte_range(parts[from].start..part.end.max(parts[from].start + 1));
        let mut found = cursor.captures(query, tree.root_node(), Text(buffer));
        while let Some((found, index)) = found.next() {
            let capture = found.captures()[*index];
            let range = capture.node.byte_range();
            let highlight = Highlight::from_capture(names[capture.index as usize]);
            captures.push((range.start, range.end, found.pattern_index, highlight));
        }
        from = index + 1;
    }
    // Outer nodes first, so inner ones are painted over them. For one node the last pattern
    // wins, as in tree-sitter's own highlighter.
    captures.sort_by_key(|&(start, end, pattern, _)| (start, std::cmp::Reverse(end), pattern));
    captures.dedup_by(|later, earlier| {
        let same = later.0 == earlier.0 && later.1 == earlier.1;
        if same {
            *earlier = *later;
        }
        same
    });

    let mut paint: Vec<Vec<Option<Highlight>>> =
        parts.iter().map(|part| vec![None; part.len()]).collect();
    for &(start, end, _, highlight) in &captures {
        // Only the lines the capture is on.
        let first = buffer.byte_to_line(start).max(lines.start);
        let last = buffer
            .byte_to_line(end.saturating_sub(1).max(start))
            .min(lines.end - 1);
        for line in first..=last {
            let index = line - lines.start;
            let part = &parts[index];
            if end <= part.start || start >= part.end {
                continue;
            }
            let from = start.max(part.start) - part.start;
            let to = end.min(part.end) - part.start;
            paint[index][from..to].fill(highlight);
        }
    }
    lines
        .zip(paint)
        .map(|(line, paint)| spans(&buffer.line_prefix(line, MAX_LINE_CHARS), &paint))
        .collect()
}

/// The painted bytes of a line as spans of chars.
fn spans(text: &str, paint: &[Option<Highlight>]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (index, (byte, _)) in text.char_indices().enumerate() {
        let Some(highlight) = paint[byte] else {
            continue;
        };
        match spans.last_mut() {
            Some(last) if last.chars.end == index && last.highlight == highlight => {
                last.chars.end += 1;
            }
            _ => spans.push(Span {
                chars: index..index + 1,
                highlight,
            }),
        }
    }
    spans
}

/// The text of a node, for the `#match?` and `#eq?` of the queries.
struct Text<'a>(&'a TextBuffer);

impl<'a> TextProvider<&'a [u8]> for Text<'a> {
    type I = std::iter::Map<Box<dyn Iterator<Item = &'a str> + 'a>, fn(&'a str) -> &'a [u8]>;

    fn text(&mut self, node: Node) -> Self::I {
        let chunks: Box<dyn Iterator<Item = &'a str> + 'a> =
            Box::new(self.0.byte_chunks(node.byte_range()));
        chunks.map(str::as_bytes)
    }
}
