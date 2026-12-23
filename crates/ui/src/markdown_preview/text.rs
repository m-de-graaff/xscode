//! The text of a block: runs in one or more fonts with links and code in them, or, when images,
//! keys or raised text are in it, words and images that wrap one by one.

use std::ops::Range;

use gpui::{
    AnyElement, Bounds, ElementId, FontStyle, FontWeight, InteractiveText, SharedString,
    StrikethroughStyle, StyledText, TextRun, UnderlineStyle, canvas, div, fill, point, prelude::*,
    px, rgba, size,
};
use markdown::{Align, Inline, Style};

use super::blocks::Painter;

/// The space around inline code, which `padding: 1px 3px` makes: a hair space.
const CODE_SPACE: &str = "\u{200a}";
/// The height of a line of text in its own font, over the size of the font: what the background
/// of inline code covers.
const CONTENT_HEIGHT: f32 = 1.17;
/// `font-size: smaller`, for `sub` and `sup`.
const SMALLER: f32 = 1.0 / 1.2;

/// How the text of a block looks.
#[derive(Debug, Clone, Copy)]
pub(super) struct Face {
    pub size: f32,
    /// In pixels.
    pub line_height: f32,
    pub weight: FontWeight,
    pub color: u32,
}

/// The text of a block as one string: its runs, and what is a link and what is code in it.
struct Shaped {
    text: String,
    runs: Vec<TextRun>,
    links: Vec<Range<usize>>,
    code: Vec<Range<usize>>,
}

/// Whether this text needs words and images that wrap one by one.
fn has_boxes(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| match inline {
        Inline::Text(_, style) => style.keyboard || style.sub || style.sup,
        Inline::Image(_) => true,
        Inline::Break => false,
    })
}

impl Painter<'_, '_> {
    /// The run of a text in its style. `hovered` is whether the mouse is on its link.
    fn run(&self, len: usize, style: &Style, face: Face, hovered: bool) -> TextRun {
        let fonts = &self.fonts;
        let colors = &self.colors;
        let mut font = if style.code {
            fonts.code.clone()
        } else {
            fonts.body.clone()
        };
        font.weight = if style.bold && face.weight < FontWeight::BOLD {
            FontWeight::BOLD
        } else {
            face.weight
        };
        if style.italic {
            font.style = FontStyle::Italic;
        }
        let color = if style.code {
            colors.text_preformat_fg
        } else if hovered {
            colors.text_link_active_fg
        } else if style.link.is_some() {
            colors.text_link_fg
        } else {
            face.color
        };
        let line = px(1.0);
        TextRun {
            len,
            font,
            color: rgba(color).into(),
            background_color: None,
            // `a code` always has it.
            underline: (style.underline || hovered || (style.code && style.link.is_some()))
                .then_some(UnderlineStyle {
                    thickness: line,
                    color: None,
                    wavy: false,
                }),
            strikethrough: style.strike.then_some(StrikethroughStyle {
                thickness: line,
                color: None,
            }),
        }
    }

    fn shape(&self, inlines: &[Inline], face: Face, hovered: Option<usize>) -> Shaped {
        let mut shaped = Shaped {
            text: String::new(),
            runs: Vec::new(),
            links: Vec::new(),
            code: Vec::new(),
        };
        let mut link = None;
        for inline in inlines {
            let (text, style) = match inline {
                Inline::Text(text, style) => (text.as_str(), style),
                Inline::Break => {
                    shaped.text.push('\n');
                    shaped
                        .runs
                        .push(self.run(1, &Style::default(), face, false));
                    link = None;
                    continue;
                }
                Inline::Image(_) => continue,
            };
            let start = shaped.text.len();
            let is_hovered = |index: usize| style.link.is_some() && hovered == Some(index);
            let index = match (&style.link, link) {
                (Some(target), Some(before)) if std::sync::Arc::ptr_eq(target, before) => {
                    shaped.links.len() - 1
                }
                _ => shaped.links.len(),
            };
            let hovered = is_hovered(index);
            if style.code {
                let space = Style {
                    link: style.link.clone(),
                    ..Style::default()
                };
                let edge = self.run(CODE_SPACE.len(), &space, face, hovered);
                shaped.text.push_str(CODE_SPACE);
                shaped.text.push_str(text);
                shaped.text.push_str(CODE_SPACE);
                shaped.runs.push(edge.clone());
                shaped.runs.push(self.run(text.len(), style, face, hovered));
                shaped.runs.push(edge);
                shaped.code.push(start..shaped.text.len());
            } else {
                shaped.text.push_str(text);
                shaped.runs.push(self.run(text.len(), style, face, hovered));
            }
            let end = shaped.text.len();
            match &style.link {
                Some(_) if index < shaped.links.len() => shaped.links[index].end = end,
                Some(_) => shaped.links.push(start..end),
                None => {}
            }
            link = style.link.as_ref();
        }
        shaped
    }

    /// The text of a block, over the whole width.
    pub(super) fn text(
        &mut self,
        inlines: &[Inline],
        face: Face,
        align: Align,
        width: f32,
    ) -> AnyElement {
        let element = if align != Align::Left || has_boxes(inlines) {
            self.words(inlines, face, align, width)
        } else {
            self.lines(inlines, face)
        };
        div()
            .w_full()
            .text_size(px(face.size))
            .line_height(px(face.line_height))
            .child(element)
            .into_any_element()
    }

    /// Text that wraps by itself.
    fn lines(&mut self, inlines: &[Inline], face: Face) -> AnyElement {
        let id = self.next_text();
        let hovered = self
            .view
            .hovered_link
            .filter(|(text, _)| *text == id)
            .map(|(_, link)| link);
        let Shaped {
            text,
            runs,
            links,
            code,
        } = self.shape(inlines, face, hovered);
        let name: SharedString = text.clone().into();
        let text = StyledText::new(text).with_runs(runs);
        let background = (!code.is_empty()).then(|| {
            let layout = text.layout().clone();
            let color = self.colors.text_preformat_bg;
            let height = px(face.size * CONTENT_HEIGHT + 2.0);
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    for range in &code {
                        for line in line_parts(&layout, range.clone()) {
                            let top = line.origin.y + (layout.line_height() - height) / 2.0;
                            let part = Bounds::new(
                                point(line.origin.x, top),
                                size(line.size.width, height),
                            );
                            window.paint_quad(fill(part, rgba(color)).corner_radii(px(4.0)));
                        }
                    }
                },
            )
            .absolute()
            .size_full()
        });
        let element = if links.is_empty() {
            text.into_any_element()
        } else {
            let hrefs: Vec<_> = links_of(inlines);
            let ranges = links.clone();
            let clicked = self.cx.listener(move |preview, link: &usize, window, cx| {
                if let Some(link) = hrefs.get(*link) {
                    preview.open_link(link, window, cx);
                }
            });
            let moved = self
                .cx
                .listener(move |preview, index: &Option<usize>, _, cx| {
                    let link = index
                        .and_then(|index| ranges.iter().position(|range| range.contains(&index)));
                    preview.hover_link(link.map(|link| (id, link)), cx);
                });
            InteractiveText::new(element_id("text", id), text)
                .on_click(links, move |link, window, cx| clicked(&link, window, cx))
                .on_hover(move |index, _, window, cx| moved(&index, window, cx))
                .into_any_element()
        };
        let left = self.cx.listener(move |preview, inside: &bool, _, cx| {
            if !inside && preview.hovered_link.is_some_and(|(text, _)| text == id) {
                preview.hover_link(None, cx);
            }
        });
        div()
            .id(element_id("line", id))
            .debug_selector(move || format!("markdown-text-{name}"))
            .relative()
            .w_full()
            .on_hover(left)
            .children(background)
            .child(element)
            .into_any_element()
    }

    /// Words, keys and images that wrap one by one.
    fn words(&mut self, inlines: &[Inline], face: Face, align: Align, width: f32) -> AnyElement {
        let id = self.next_text();
        let mut row = div().w_full().flex().flex_row().flex_wrap().items_end();
        row = match align {
            Align::Left => row,
            Align::Center => row.justify_center(),
            Align::Right => row.justify_end(),
        };
        let mut link_index = 0;
        let mut before: Option<&std::sync::Arc<markdown::Link>> = None;
        for inline in inlines {
            let link = match inline {
                Inline::Text(_, style) => style.link.as_ref(),
                Inline::Image(image) => image.link.as_ref(),
                Inline::Break => None,
            };
            match (link, before) {
                (Some(link), Some(before)) if std::sync::Arc::ptr_eq(link, before) => {}
                (Some(_), _) => link_index += 1,
                (None, _) => {}
            }
            before = link;
            let hovered = link.is_some() && self.view.hovered_link == Some((id, link_index));
            match inline {
                // Takes what is left of the line, and the next word starts a new one.
                Inline::Break => {
                    row = row.child(div().w_full().h(px(0.0)));
                }
                Inline::Image(image) => {
                    let element = self.image(image, face, width);
                    row = row.child(self.linked(element, link.cloned(), (id, link_index)));
                }
                Inline::Text(text, style) => {
                    // A key and a piece of code are one box, unless it is a long one.
                    let whole = style.keyboard || (style.code && text.len() <= 40);
                    let words: Vec<&str> = if whole {
                        vec![text]
                    } else {
                        break_parts(text)
                            .flat_map(|part| self.fitting(part, style, face, width))
                            .collect()
                    };
                    for word in words {
                        let element = self.word(word, style, face, hovered);
                        row = row.child(self.linked(element, link.cloned(), (id, link_index)));
                    }
                }
            }
        }
        row.into_any_element()
    }

    /// `word-wrap: break-word`: a part of a text that is wider than a line, in parts that fit.
    fn fitting<'a>(&self, part: &'a str, style: &Style, face: Face, width: f32) -> Vec<&'a str> {
        let width = (width - if style.code { 8.0 } else { 0.0 }).max(face.size);
        // No letter is wider than this.
        if part.len() as f32 * face.size * 2.0 <= width {
            return vec![part];
        }
        let line = self.shape_line(part, style, face);
        let (mut parts, mut start) = (Vec::new(), 0);
        while start < part.len() {
            let left = line.x_for_index(start);
            let first = part[start..].chars().next().map_or(1, char::len_utf8);
            let end = line
                .index_for_x(left + px(width))
                .map_or(part.len(), |end| end.max(start + first));
            parts.push(&part[start..end]);
            start = end;
        }
        parts
    }

    fn shape_line(&self, text: &str, style: &Style, face: Face) -> gpui::ShapedLine {
        let run = self.run(text.len(), style, face, false);
        let font_size = px(if style.sub || style.sup {
            face.size * SMALLER
        } else {
            face.size
        });
        self.window
            .text_system()
            .shape_line(text.to_owned().into(), font_size, &[run], None)
    }

    /// A word in its style: a key has a box around it, and `sub` and `sup` are small and lower or
    /// higher.
    fn word(&self, word: &str, style: &Style, face: Face, hovered: bool) -> AnyElement {
        let colors = &self.colors;
        let mut run = self.run(word.len(), style, face, hovered);
        if style.keyboard {
            run.color = rgba(colors.keybinding_label_fg).into();
        }
        let text = StyledText::new(word.to_owned()).with_runs(vec![run]);
        let small = style.sub || style.sup;
        let content = px(face.size * CONTENT_HEIGHT);
        let element = div().flex_none().max_w_full().whitespace_nowrap();
        if style.keyboard {
            return element
                .px(px(3.0))
                .py(px(1.0))
                .my((px(face.line_height) - content) / 2.0 - px(2.0))
                .line_height(content)
                .rounded(px(3.0))
                .border_1()
                .border_color(rgba(colors.keybinding_label_border))
                .bg(rgba(colors.keybinding_label_bg))
                .child(text)
                .into_any_element();
        }
        if style.code {
            return element
                .px(px(3.0))
                .py(px(1.0))
                .my((px(face.line_height) - content) / 2.0 - px(1.0))
                .line_height(content)
                .rounded(px(4.0))
                .bg(rgba(colors.text_preformat_bg))
                .child(text)
                .into_any_element();
        }
        element
            .when(small, |element| {
                // `vertical-align: sub` and `super`, by the size of the text around it.
                let shift = if style.sup { -1.0 / 3.0 } else { 0.2 };
                element
                    .text_size(px(face.size * SMALLER))
                    .relative()
                    .top(px(face.size * shift))
            })
            .child(text)
            .into_any_element()
    }

    /// A word or an image in a link.
    fn linked(
        &mut self,
        element: AnyElement,
        link: Option<std::sync::Arc<markdown::Link>>,
        at: (super::TextId, usize),
    ) -> AnyElement {
        let Some(link) = link else {
            return element;
        };
        let id = self.next_text();
        div()
            .id(element_id("link", id))
            .debug_selector({
                let href = link.href.clone();
                move || format!("markdown-link-{href}")
            })
            .flex_none()
            .max_w_full()
            .cursor_pointer()
            .on_hover(self.cx.listener(move |preview, inside: &bool, _, cx| {
                if *inside {
                    preview.hover_link(Some(at), cx);
                } else if preview.hovered_link == Some(at) {
                    preview.hover_link(None, cx);
                }
            }))
            .on_click(self.cx.listener(move |preview, _, window, cx| {
                preview.open_link(&link, window, cx);
            }))
            .child(element)
            .into_any_element()
    }

    /// The narrowest and the widest this text can be: its longest word, and its longest line.
    pub(super) fn text_widths(&self, inlines: &[Inline], face: Face) -> (f32, f32) {
        let measure = |text: &str, style: &Style| {
            let line = self.shape_line(text, style, face);
            let extra = if style.keyboard || style.code {
                8.0
            } else {
                0.0
            };
            line.width().as_f32() + extra
        };
        let (mut min, mut max, mut line) = (0.0_f32, 0.0_f32, 0.0_f32);
        // A word goes on over the end of a run without a space.
        let mut word = 0.0_f32;
        for inline in inlines {
            match inline {
                Inline::Break => {
                    line = 0.0;
                    word = 0.0;
                }
                Inline::Image(image) => {
                    line += self.image_width(image);
                    word = 0.0;
                }
                Inline::Text(text, style) => {
                    line += measure(text, style);
                    for (index, part) in break_parts(text).enumerate() {
                        if index > 0 {
                            word = 0.0;
                        }
                        word += measure(part.trim_end(), style);
                        min = min.max(word);
                        if part.ends_with(' ') {
                            word = 0.0;
                        }
                    }
                }
            }
            max = max.max(line);
        }
        // Up to the next pixel, or the last word wraps.
        (min.ceil() + 1.0, max.ceil() + 1.0)
    }
}

pub(super) fn element_id(name: &'static str, id: super::TextId) -> ElementId {
    ElementId::NamedInteger(name.into(), ((id.0 as u64) << 24) | id.1 as u64)
}

/// The parts of a text that are not broken over two lines: up to and with a space, and each
/// ideograph, kana and Hangul syllable, with the signs that stay at it.
pub(super) fn break_parts(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let mut chars = rest.char_indices();
        let (_, mut before) = chars.next()?;
        let end = chars
            .find(|(_, c)| {
                let breaks = before == ' '
                    || (*c != ' '
                        && (is_wide(before) || is_wide(*c))
                        && !OPENING.contains(before)
                        && !CLOSING.contains(*c));
                before = *c;
                breaks
            })
            .map_or(rest.len(), |(at, _)| at);
        let (part, after) = rest.split_at(end);
        rest = after;
        Some(part)
    })
}

/// Signs that do not end a line, and those that do not start one.
const OPENING: &str = "([{“‘（［｛「『【〈《〔";
const CLOSING: &str = ")]}”’.,:;!?、。，．：；！？）］｝」』】〉》〕ー…・";

/// A character of a script that is written without spaces, or that a line may break at each
/// syllable of.
fn is_wide(c: char) -> bool {
    matches!(
        c,
        '\u{2e80}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7a3}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff00}'..='\u{ff60}'
            | '\u{20000}'..='\u{3ffff}'
    )
}

/// The links of a text, each once, in the order `Painter::shape` finds them.
fn links_of(inlines: &[Inline]) -> Vec<std::sync::Arc<markdown::Link>> {
    let mut links = Vec::new();
    let mut before: Option<&std::sync::Arc<markdown::Link>> = None;
    for inline in inlines {
        let link = match inline {
            Inline::Text(_, style) => style.link.as_ref(),
            _ => None,
        };
        let same = link
            .zip(before)
            .is_some_and(|(link, before)| std::sync::Arc::ptr_eq(link, before));
        if let Some(link) = link.filter(|_| !same) {
            links.push(link.clone());
        }
        before = link;
    }
    links
}

/// Where a part of a text is drawn: a box for each line it is on.
fn line_parts(layout: &gpui::TextLayout, range: Range<usize>) -> Vec<Bounds<gpui::Pixels>> {
    let text = layout.text();
    let Some(part) = text.get(range.clone()) else {
        return Vec::new();
    };
    let mut boxes: Vec<Bounds<gpui::Pixels>> = Vec::new();
    for (at, c) in part.char_indices() {
        let start = range.start + at;
        let (Some(from), Some(to)) = (
            layout.position_for_index(start),
            layout.position_for_index(start + c.len_utf8()),
        ) else {
            continue;
        };
        let width = if to.y == from.y {
            to.x - from.x
        } else {
            px(0.0)
        };
        match boxes.last_mut() {
            Some(last) if last.origin.y == from.y => {
                last.size.width = from.x + width - last.origin.x
            }
            _ => boxes.push(Bounds::new(from, size(width, layout.line_height()))),
        }
    }
    boxes
}
