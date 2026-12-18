//! The colors of the text: the syntax tree is parsed again on a background thread after each
//! change, and the rows in view get the colors of their parts.

use editor::{ViewRow, display_offsets_from};
use gpui::{Context, TextRun, prelude::*, rgba};
use syntax::{Language, Scope, Span};

use crate::active_theme::TokenStyle;
use crate::editor_font::EditorFont;
use crate::editor_view::EditorView;

#[cfg(test)]
mod tests;

impl EditorView {
    /// Colors the text as `language`, or not at all.
    pub fn set_language(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        self.editor.set_language(language);
        self.parsing = None;
        self.parse(cx);
    }

    /// Parses the text in the background if its tree is not up to date, and draws again when the
    /// tree is. Until then the old tree, moved by the edits, colors the text.
    pub(crate) fn parse(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.editor.parse_job() else {
            return;
        };
        self.parsing = Some(cx.spawn(async move |view, cx| {
            let parsed = cx.background_spawn(async move { job.run() }).await;
            // Fails only when the editor is gone.
            let _ = view.update(cx, |view, cx| {
                view.editor.parsed(parsed);
                view.parsing = None;
                // Drawing parses again if the text changed meanwhile.
                cx.notify();
            });
        }));
    }
}

/// The text runs of a row: `text` is the row's text, `display_len` the length of what is drawn
/// for it, and `spans` the scopes of its line. `style` is how a scope looks; text without one is
/// `None`.
pub fn runs(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
    font: &EditorFont,
    style: &dyn Fn(Option<Scope>) -> TokenStyle,
) -> Vec<TextRun> {
    scoped(row, text, display_len, spans, tab_size)
        .into_iter()
        .map(|(len, scope)| font.styled_run(len, style(scope)))
        .collect()
}

/// `runs` with the colors of `brackets`, chars of the line from 0, in order: their color in place
/// of their part's, as an inline class of a decoration.
pub fn recolor(
    runs: Vec<TextRun>,
    row: &ViewRow,
    text: &str,
    display_len: usize,
    tab_size: usize,
    brackets: &[(std::ops::Range<usize>, u32)],
) -> Vec<TextRun> {
    if brackets.is_empty() {
        return runs;
    }
    let offsets = display_offsets_from(text, tab_size, row.start_visible);
    let byte = |char: usize| {
        let index = char.max(row.start_column - 1) - (row.start_column - 1) + row.indent;
        offsets[index.min(offsets.len() - 1)].min(display_len)
    };
    let mut colored = brackets
        .iter()
        .map(|(chars, color)| (byte(chars.start), byte(chars.end), *color))
        .filter(|(start, end, _)| start < end)
        .peekable();
    let mut result = Vec::with_capacity(runs.len() + brackets.len() * 2);
    let mut at = 0;
    for run in runs {
        let end = at + run.len;
        while at < end {
            while colored.next_if(|&(_, until, _)| until <= at).is_some() {}
            match colored.peek() {
                Some(&(start, until, color)) if start < end => {
                    if start > at {
                        result.push(TextRun {
                            len: start - at,
                            ..run.clone()
                        });
                        at = start;
                    }
                    let until = until.min(end);
                    result.push(TextRun {
                        len: until - at,
                        color: rgba(color).into(),
                        ..run.clone()
                    });
                    at = until;
                }
                _ => {
                    result.push(TextRun {
                        len: end - at,
                        ..run.clone()
                    });
                    at = end;
                }
            }
        }
    }
    result
}

/// The scopes of a row as (bytes of the drawn text, scope), in order.
pub fn scoped(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
) -> Vec<(usize, Option<Scope>)> {
    // A column of the line as a byte of the drawn row. Its first column is the row's start, after
    // the indentation of a wrapped row.
    // Where each char of the row starts, worked out once: a long row has many spans.
    let offsets = display_offsets_from(text, tab_size, row.start_visible);
    let byte = |char: usize| {
        let index = char.max(row.start_column - 1) - (row.start_column - 1) + row.indent;
        offsets[index.min(offsets.len() - 1)].min(display_len)
    };
    let mut runs = Vec::new();
    let mut at = 0;
    for span in spans {
        let (start, end) = (byte(span.chars.start), byte(span.chars.end));
        if end <= start || end <= at {
            continue;
        }
        let start = start.max(at);
        if start > at {
            runs.push((start - at, None));
        }
        runs.push((end - start, Some(span.scope)));
        at = end;
    }
    if at < display_len {
        runs.push((display_len - at, None));
    }
    runs
}
