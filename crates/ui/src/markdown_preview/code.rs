//! The code blocks of the preview: the colors of the languages that the editor colors, and the
//! copy button. VS Code colors them with highlight.js and colors of its own; here they have
//! those of the editor.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use buffer::{Eol, TextBuffer};
use gpui::{
    ClipboardItem, Context, SharedString, StyledText, Task, TextRun, div, prelude::*, px, rgba, svg,
};
use markdown::{Block, BlockKind};
use syntax::{Language, Scope, Span, Syntax};

use super::blocks::Painter;
use super::text::element_id;
use super::{MarkdownPreview, TextId};
use crate::active_theme;
use crate::editor_font::styled_run;
use crate::icons;

/// `line-height: 1.357em`
const LINE_HEIGHT: f32 = 1.357;
/// `pre { padding: 16px }`
pub(super) const PADDING: f32 = 16.0;
/// The side of the copy button, and its distance from the corner.
const COPY_BUTTON: f32 = 28.0;
const COPY_BUTTON_EDGE: f32 = 8.0;
const COPY_ICON: f32 = 16.0;
/// How long the button shows that the text is copied.
const COPIED_TIME: Duration = Duration::from_secs(2);

/// The colored parts of each line of a code block.
type Spans = Rc<Vec<Vec<Span>>>;

/// The colors of the code blocks, and which one was just copied.
#[derive(Default)]
pub(super) struct CodeBlocks {
    pub(super) spans: HashMap<(Language, String), Spans>,
    coloring: Option<Task<()>>,
    pub(super) copied: Option<(TextId, Task<()>)>,
}

/// The language after the backquotes, by the names that highlight.js knows it by and VS Code's
/// `normalizeHighlightLang`.
fn language(name: &str) -> Option<Language> {
    match name.to_ascii_lowercase().as_str() {
        "rs" => Some(Language::Rust),
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        "js" | "jsx" | "mjs" | "cjs" => Some(Language::JavaScript),
        "json5" => Some(Language::Json),
        name => Language::for_id(name),
    }
}

/// The code blocks in these blocks that have a language.
fn each_code<'a>(blocks: &'a [Block], act: &mut dyn FnMut(Language, &'a str)) {
    for block in blocks {
        match &block.kind {
            BlockKind::Code {
                language: Some(name),
                text,
            } => {
                if let Some(language) = language(name) {
                    act(language, text);
                }
            }
            BlockKind::Quote(blocks) => each_code(blocks, act),
            BlockKind::List(list) => {
                for item in &list.items {
                    each_code(&item.blocks, act);
                }
            }
            BlockKind::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    each_code(&cell.blocks, act);
                }
            }
            BlockKind::Details(details) => each_code(&details.blocks, act),
            _ => {}
        }
    }
}

fn spans(language: Language, text: &str) -> Vec<Vec<Span>> {
    let buffer = TextBuffer::new(text, Eol::Lf);
    let mut syntax = Syntax::new(language);
    if let Some(job) = syntax.parse_job(&buffer) {
        syntax.parsed(job.run());
    }
    syntax.highlights(&buffer, 1..buffer.line_count() + 1)
}

/// The text with spaces for its tabs, up to the next fourth column (`tab-size: 4`), and what each
/// part of it is.
pub(super) fn pieces(text: &str, spans: &[Vec<Span>]) -> (String, Vec<(usize, Option<Scope>)>) {
    let mut out = String::with_capacity(text.len());
    let mut parts: Vec<(usize, Option<Scope>)> = Vec::new();
    for (number, line) in text.split('\n').enumerate() {
        if number > 0 {
            out.push('\n');
            add(&mut parts, 1, None);
        }
        let mut spans = spans.get(number).into_iter().flatten().peekable();
        let mut column = 0;
        for (index, c) in line.chars().enumerate() {
            while spans.next_if(|span| span.chars.end <= index).is_some() {}
            let scope = spans
                .peek()
                .filter(|span| span.chars.start <= index)
                .map(|span| span.scope);
            let start = out.len();
            if c == '\t' {
                let spaces = 4 - column % 4;
                out.extend(std::iter::repeat_n(' ', spaces));
                column += spaces;
            } else {
                out.push(c);
                column += 1;
            }
            add(&mut parts, out.len() - start, scope);
        }
    }
    (out, parts)
}

/// Adds a part, or makes the last one longer when they are the same.
fn add(parts: &mut Vec<(usize, Option<Scope>)>, len: usize, scope: Option<Scope>) {
    match parts.last_mut() {
        Some((last, same)) if *same == scope => *last += len,
        _ => parts.push((len, scope)),
    }
}

impl MarkdownPreview {
    /// Colors the code blocks that are new, in the background.
    pub(super) fn color_code(&mut self, cx: &mut Context<Self>) {
        let mut known = std::mem::take(&mut self.code.spans);
        let mut missing = Vec::new();
        each_code(&self.blocks, &mut |language, text| {
            let key = (language, text.to_owned());
            match known.remove_entry(&key) {
                Some((key, spans)) => {
                    self.code.spans.insert(key, spans);
                }
                None if !self.code.spans.contains_key(&key) => missing.push(key),
                None => {}
            }
        });
        if missing.is_empty() {
            self.code.coloring = None;
            return;
        }
        self.code.coloring = Some(cx.spawn(async move |preview, cx| {
            let colored = cx.background_spawn(async move {
                missing
                    .into_iter()
                    .map(|(language, text)| {
                        let spans = spans(language, &text);
                        ((language, text), spans)
                    })
                    .collect::<Vec<_>>()
            });
            let colored = colored.await;
            // Fails only when the preview is gone.
            let _ = preview.update(cx, |preview, cx| {
                let colored = colored
                    .into_iter()
                    .map(|(key, spans)| (key, Rc::new(spans)));
                preview.code.spans.extend(colored);
                cx.notify();
            });
        }));
    }

    fn copy_code(&mut self, id: TextId, text: &str, cx: &mut Context<Self>) {
        // `code.textContent` ends with the last line's end.
        cx.write_to_clipboard(ClipboardItem::new_string(format!("{text}\n")));
        let done = cx.spawn(async move |preview, cx| {
            cx.background_executor().timer(COPIED_TIME).await;
            let _ = preview.update(cx, |preview, cx| {
                preview.code.copied = None;
                cx.notify();
            });
        });
        self.code.copied = Some((id, done));
        cx.notify();
    }
}

impl Painter<'_, '_> {
    /// A code block.
    pub(super) fn code(&mut self, name: Option<&str>, text: &str) -> gpui::Div {
        let id = self.next_text();
        let size = self.view.options.font_size;
        let language = name.and_then(language);
        let spans = language
            .and_then(|language| self.view.code.spans.get(&(language, text.to_owned())))
            .cloned();
        let (shown, parts) = pieces(text, spans.as_ref().map_or(&[], |spans| spans.as_slice()));
        let theme = active_theme::active(self.cx);
        let mut plain = theme.plain(language);
        plain.color = self.colors.editor_fg;
        let runs: Vec<TextRun> = parts
            .into_iter()
            .map(|(len, scope)| {
                let style = match (language, scope) {
                    (Some(language), Some(scope)) => theme.style(language, scope),
                    _ => plain,
                };
                styled_run(&self.fonts.code, len, style)
            })
            .collect();
        let group: SharedString = format!("code-{}-{}", id.0, id.1).into();
        let copied = matches!(self.view.code.copied, Some((copied, _)) if copied == id);
        let colors = self.colors;
        let copy = text.to_owned();
        let (icon, color) = if copied {
            (icons::CHECK, colors.icon_passed)
        } else {
            (icons::COPY, colors.editor_fg)
        };
        let button = div()
            .id(element_id("copy", id))
            .debug_selector(|| "markdown-copy".into())
            .absolute()
            .top(px(COPY_BUTTON_EDGE))
            .right(px(COPY_BUTTON_EDGE))
            .size(px(COPY_BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.0))
            .border_1()
            .border_color(rgba(colors.widget_border_outer))
            .bg(rgba(colors.editor_bg))
            .cursor_pointer()
            .hover(move |button| button.bg(rgba(colors.toolbar_hover)))
            .when(!copied, |button| {
                button
                    .invisible()
                    .group_hover(group.clone(), |button| button.visible())
            })
            .on_click(self.cx.listener(move |preview, _, _, cx| {
                preview.copy_code(id, &copy, cx);
            }))
            .child(
                svg()
                    .data(icon.as_bytes())
                    .size(px(COPY_ICON))
                    .text_color(rgba(color)),
            );
        div()
            .group(group)
            .w_full()
            .relative()
            .debug_selector(|| "markdown-code".into())
            .rounded(px(3.0))
            .border_1()
            .border_color(rgba(colors.widget_border_outer))
            .bg(rgba(colors.text_code_bg))
            .child(
                div()
                    .id(element_id("code", id))
                    .w_full()
                    .p(px(PADDING))
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .font(self.fonts.code.clone())
                    .text_size(px(size))
                    .line_height(px(size * LINE_HEIGHT))
                    .when(!self.view.wrap_code, |code| code.whitespace_nowrap())
                    .child(StyledText::new(shown).with_runs(runs)),
            )
            .child(button)
    }
}
