//! The colors of the text: the syntax tree is parsed again on a background thread after each
//! change, and the rows in view get the colors of their parts.

use editor::{ViewRow, display_offsets_from};
use gpui::{Context, TextRun, prelude::*};
use syntax::{Highlight, Language, Span};

use crate::colors;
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

/// The color of a part of the text.
pub fn color(highlight: Highlight) -> u32 {
    match highlight {
        Highlight::Keyword => colors::SYNTAX_KEYWORD,
        Highlight::String => colors::SYNTAX_STRING,
        Highlight::Escape => colors::SYNTAX_ESCAPE,
        Highlight::Comment => colors::SYNTAX_COMMENT,
        Highlight::Number => colors::SYNTAX_NUMBER,
        Highlight::Constant | Highlight::Label => colors::SYNTAX_CONSTANT,
        Highlight::Type => colors::SYNTAX_TYPE,
        Highlight::Function => colors::SYNTAX_FUNCTION,
        Highlight::Macro => colors::SYNTAX_MACRO,
        Highlight::Variable => colors::SYNTAX_VARIABLE,
        Highlight::Parameter => colors::SYNTAX_PARAMETER,
        Highlight::Property => colors::SYNTAX_PROPERTY,
        Highlight::Attribute => colors::SYNTAX_ATTRIBUTE,
        Highlight::Namespace => colors::SYNTAX_NAMESPACE,
        Highlight::Tag => colors::SYNTAX_TAG,
        Highlight::Operator => colors::SYNTAX_OPERATOR,
        Highlight::Punctuation => colors::SYNTAX_PUNCTUATION,
    }
}

/// The text runs of a row: `text` is the row's text, `display_len` the length of what is drawn
/// for it, and `spans` the colors of its line.
pub fn runs(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
    font: &EditorFont,
) -> Vec<TextRun> {
    colored(row, text, display_len, spans, tab_size)
        .into_iter()
        .map(|(len, color)| font.run(len, color))
        .collect()
}

/// The colors of a row as (bytes of the drawn text, color), in order.
pub fn colored(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
) -> Vec<(usize, u32)> {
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
            runs.push((start - at, colors::EDITOR_FG));
        }
        runs.push((end - start, color(span.highlight)));
        at = end;
    }
    if at < display_len {
        runs.push((display_len - at, colors::EDITOR_FG));
    }
    runs
}
