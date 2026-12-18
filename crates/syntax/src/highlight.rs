//! What the parts of a line are, for their colors.

use std::ops::Range;

use buffer::TextBuffer;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, QueryCursor, TextProvider, Tree};

use crate::Language;
use crate::scopes::{Captured, MAX_WORD, Scope, captured, needs_text};

/// `editor.maxTokenizationLineLength` (default 20000): VS Code does not color the rest of a longer
/// line.
pub const MAX_LINE_CHARS: usize = 20_000;

/// A part of a line and its TextMate scope, which a color theme gives a color. Offsets count
/// chars from the start of the line, from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub chars: Range<usize>,
    pub scope: Scope,
}

/// A capture of a node: its bytes, its pattern and what it is.
type Capture = (usize, usize, usize, Option<&'static str>);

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
    // The captures of names, and of contexts. Lines in a row go in one query, up to the end of a
    // line that is cut off: a minified file is one very long line.
    let mut named: Vec<Capture> = Vec::new();
    let mut contexts: Vec<Capture> = Vec::new();
    let mut cursor = QueryCursor::new();
    let mut word = String::new();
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
            let name = names[capture.index as usize];
            word.clear();
            if needs_text(name) {
                // The start is enough for a long node, such as a string or a comment. It can be
                // in more than one chunk of the text.
                for chunk in buffer.byte_chunks(range.clone()) {
                    word.push_str(chunk);
                    if word.len() >= MAX_WORD {
                        word.truncate(word.floor_char_boundary(MAX_WORD));
                        break;
                    }
                }
            }
            let pattern = found.pattern_index;
            match captured(language, name, &word) {
                Some(Captured::Context(scope)) => {
                    contexts.push((range.start, range.end, pattern, Some(scope)))
                }
                Some(Captured::Name(scope)) => {
                    named.push((range.start, range.end, pattern, Some(scope)))
                }
                None => named.push((range.start, range.end, pattern, None)),
            }
        }
        from = index + 1;
    }
    let paint_layer = |captures: &mut Vec<Capture>| {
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
        let mut paint: Vec<Vec<Option<&'static str>>> =
            parts.iter().map(|part| vec![None; part.len()]).collect();
        for &(start, end, _, scope) in captures.iter() {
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
                paint[index][from..to].fill(scope);
            }
        }
        paint
    };
    let names = paint_layer(&mut named);
    let contexts = paint_layer(&mut contexts);
    lines
        .zip(names.into_iter().zip(contexts))
        .map(|(line, (names, contexts))| {
            spans(&buffer.line_prefix(line, MAX_LINE_CHARS), &names, &contexts)
        })
        .collect()
}

/// The painted bytes of a line as spans of chars.
fn spans(
    text: &str,
    names: &[Option<&'static str>],
    contexts: &[Option<&'static str>],
) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (index, (byte, _)) in text.char_indices().enumerate() {
        let scope = Scope {
            context: contexts[byte],
            name: names[byte],
        };
        if scope == Scope::default() {
            continue;
        }
        match spans.last_mut() {
            Some(last) if last.chars.end == index && last.scope == scope => {
                last.chars.end += 1;
            }
            _ => spans.push(Span {
                chars: index..index + 1,
                scope,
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
