//! Draws a text buffer: only the lines in view, with line numbers. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/{viewLines,lineNumbers}` and
//! `src/vs/editor/common/viewLayout/viewLayout.ts`.

use buffer::{TextBuffer, TextModel};
use editor::{
    EditorLayout, EditorOptions, LayoutInput, Scroll, ScrollSize, display_text, visible_lines,
};
use gpui::{
    App, Bounds, ContentMask, Context, Entity, IntoElement, Pixels, Point, Render, ShapedLine,
    SharedString, TextAlign, Window, canvas, div, point, prelude::*, px, size,
};

use crate::colors;
use crate::editor_font::EditorFont;

const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
/// `editor.scrollBeyondLastColumn`.
const SCROLL_BEYOND_LAST_COLUMN: f64 = 4.0;

pub struct EditorView {
    model: TextModel,
    options: EditorOptions,
    /// Measured when first drawn.
    font: Option<EditorFont>,
    scroll: Scroll,
    /// The widest line drawn so far. Measuring every line of a large file would take too long.
    max_line_width: f64,
}

/// Everything one frame paints.
struct Frame {
    line_height: Pixels,
    content: Bounds<Pixels>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
    numbers_width: Pixels,
}

impl EditorView {
    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
        Self {
            model: TextModel::new(buffer),
            options,
            font: None,
            scroll: Scroll::default(),
            max_line_width: 0.0,
        }
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
        let font = self
            .font
            .get_or_insert_with(|| EditorFont::resolve(&self.options.font, window))
            .clone();
        // Cheap: a clone shares the text.
        let buffer = self.model.buffer().clone();
        let layout = EditorLayout::compute(LayoutInput {
            width: bounds.size.width.as_f32(),
            glyph_margin_width: font.line_height,
            line_numbers: self.options.line_numbers,
            line_count: buffer.line_count(),
            min_digits: EditorLayout::MIN_DIGITS,
            digit_width: font.digit_width,
            decorations_width: EditorLayout::DECORATIONS_WIDTH,
        });
        let view_height = f64::from(bounds.size.height.as_f32());
        self.resize(&layout, view_height, &font, buffer.line_count());

        let line_height = f64::from(font.line_height);
        let text_left = bounds.left() + px(layout.content_left - self.scroll.left() as f32);
        let numbers_left = bounds.left() + px(layout.line_numbers_left);
        let mut lines = Vec::new();
        let mut numbers = Vec::new();
        for line in visible_lines(&self.scroll, line_height, buffer.line_count()) {
            // Subtract as f64: both numbers can be too large for f32, the result is not.
            let y = bounds.top() + px(((line - 1) as f64 * line_height - self.scroll.top()) as f32);
            if self.options.line_numbers {
                let number = shape(line.to_string(), &font, colors::LINE_NUMBER_FG, window);
                numbers.push((window.pixel_snap_point(point(numbers_left, y)), number));
            }
            let text = display_text(&buffer.line(line), self.options.tab_size);
            if !text.is_empty() {
                let text = shape(text, &font, colors::EDITOR_FG, window);
                self.max_line_width = self.max_line_width.max(f64::from(text.width().as_f32()));
                lines.push((window.pixel_snap_point(point(text_left, y)), text));
            }
        }
        // Again, now that the width of these lines is known.
        self.resize(&layout, view_height, &font, buffer.line_count());

        Frame {
            line_height: px(font.line_height),
            content: Bounds::new(
                point(bounds.left() + px(layout.content_left), bounds.top()),
                size(px(layout.content_width), bounds.size.height),
            ),
            lines,
            numbers,
            numbers_width: px(layout.line_numbers_width),
        }
    }

    fn resize(
        &mut self,
        layout: &EditorLayout,
        view_height: f64,
        font: &EditorFont,
        line_count: usize,
    ) {
        let line_height = f64::from(font.line_height);
        let view_width = f64::from(layout.content_width);
        let content_width = self.max_line_width
            + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
            + VERTICAL_SCROLLBAR_WIDTH;
        let below_last_line = if self.options.scroll_beyond_last_line {
            (view_height - line_height).max(0.0)
        } else if content_width > view_width {
            HORIZONTAL_SCROLLBAR_HEIGHT
        } else {
            0.0
        };
        self.scroll.set_size(ScrollSize {
            view_width,
            view_height,
            content_width,
            content_height: line_count as f64 * line_height + below_last_line,
        });
    }
}

/// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
    let text = SharedString::from(text);
    let run = font.run(text.len(), color);
    window
        .text_system()
        .shape_line(text, font.size, &[run], None)
}

fn paint(bounds: Bounds<Pixels>, frame: Frame, window: &mut Window, cx: &mut App) {
    // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for (origin, number) in &frame.numbers {
            let width = Some(frame.numbers_width);
            let _ = number.paint(
                *origin,
                frame.line_height,
                TextAlign::Right,
                width,
                window,
                cx,
            );
        }
    });
    window.with_content_mask(
        Some(ContentMask {
            bounds: frame.content,
        }),
        |window| {
            for (origin, line) in &frame.lines {
                let _ = line.paint(
                    *origin,
                    frame.line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        },
    );
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view: Entity<Self> = cx.entity();
        div().debug_selector(|| "editor".into()).size_full().child(
            canvas(
                move |bounds, window, cx| view.update(cx, |view, _| view.prepaint(bounds, window)),
                paint,
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use buffer::Eol;
    use gpui::{TestAppContext, VisualTestContext, size};

    use super::*;

    /// An editor of 852 x 477 px. GPUI's test font is 0.6 em wide, so 8.4 px at 14 px.
    fn open<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
        let buffer = TextBuffer::new(text, Eol::Lf);
        let (view, cx) =
            cx.add_window_view(|_, _| EditorView::new(buffer, EditorOptions::default()));
        cx.simulate_resize(size(px(852.0), px(477.0)));
        cx.run_until_parked();
        (view, cx)
    }

    fn ten_thousand_lines() -> String {
        let lines: Vec<String> = (1..=10_000).map(|n| format!("line {n}")).collect();
        lines.join("\n")
    }

    fn scroll(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Scroll {
        cx.update(|_, cx| view.read(cx).scroll)
    }

    #[gpui::test]
    fn content_is_as_high_as_its_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let size = scroll(&view, cx).size();
        assert_eq!(size.view_height, 477.0);
        // 852 - glyph margin 19 - numbers 5 x 8.4 = 42 - decorations 26.
        assert_eq!(size.view_width, 765.0);
        // The last line can scroll up to the top.
        assert_eq!(size.content_height, 10_000.0 * 19.0 + 477.0 - 19.0);
    }

    #[gpui::test]
    fn content_is_as_wide_as_the_widest_line_seen(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        let width = scroll(&view, cx).size().content_width;
        // 200 characters, 4 more, and the vertical scrollbar.
        assert!((width - (204.0 * 8.4 + 14.0)).abs() < 0.1, "{width}");
    }

    #[gpui::test]
    fn an_empty_file_opens(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        assert_eq!(scroll(&view, cx).size().content_height, 477.0);
    }
}
