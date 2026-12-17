//! Draws a text buffer: only the lines in view, with line numbers. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/{viewLines,lineNumbers}` and
//! `src/vs/editor/common/viewLayout/viewLayout.ts`.

use buffer::{TextBuffer, TextModel};
use editor::{
    EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll, ScrollSize,
    Scrollbar, display_text, visible_lines, wheel_pixels, wheel_scroll,
};
use gpui::{
    App, Axis, Bounds, ContentMask, Context, CursorStyle, DispatchPhase, Entity, Hitbox,
    HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString, TextAlign, Window, canvas,
    div, fill, point, prelude::*, px, rgba, size,
};

use crate::colors;
use crate::editor_font::EditorFont;

const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
/// `editor.scrollBeyondLastColumn`.
const SCROLL_BEYOND_LAST_COLUMN: f64 = 4.0;
/// Dragging this far from the scrollbar puts the content back, as Windows scrollbars do.
const DRAG_RESET_DISTANCE: f64 = 140.0;

/// A slider being dragged.
struct Drag {
    axis: Axis,
    scrollbar: Scrollbar,
    /// Where the mouse went down, and the scroll position then.
    pointer: Point<Pixels>,
    start: f64,
}

/// A scrollbar as drawn in one frame.
#[derive(Clone)]
struct Bar {
    axis: Axis,
    scrollbar: Scrollbar,
    track: Hitbox,
    slider: Hitbox,
}

/// `point` along an axis, and across it.
fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
    let (x, y) = (f64::from(point.x.as_f32()), f64::from(point.y.as_f32()));
    match axis {
        Axis::Horizontal => (x, y),
        Axis::Vertical => (y, x),
    }
}

pub struct EditorView {
    model: TextModel,
    options: EditorOptions,
    /// Measured when first drawn.
    font: Option<EditorFont>,
    scroll: Scroll,
    /// The widest line drawn so far. Measuring every line of a large file would take too long.
    max_line_width: f64,
    drag: Option<Drag>,
}

/// Everything one frame paints.
struct Frame {
    line_height: Pixels,
    content: Bounds<Pixels>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
    numbers_width: Pixels,
    editor: Hitbox,
    text: Hitbox,
    bars: Vec<Bar>,
}

impl EditorView {
    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
        Self {
            model: TextModel::new(buffer),
            options,
            font: None,
            scroll: Scroll::default(),
            max_line_width: 0.0,
            drag: None,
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
            line_numbers: self.options.line_numbers != LineNumbers::Off,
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
            if self.options.line_numbers != LineNumbers::Off {
                let number = shape(line.to_string(), &font, colors::EDITOR_LINE_NUMBER, window);
                numbers.push((window.pixel_snap_point(point(numbers_left, y)), number));
            }
            // One more than is drawn, so the cut shows.
            let start = buffer.line_prefix(line, MAX_LINE_CHARS + 1);
            let text = display_text(&start, self.options.tab_size);
            if !text.is_empty() {
                let text = shape(text, &font, colors::EDITOR_FG, window);
                self.max_line_width = self.max_line_width.max(f64::from(text.width().as_f32()));
                lines.push((window.pixel_snap_point(point(text_left, y)), text));
            }
        }
        // Again, now that the width of these lines is known.
        self.resize(&layout, view_height, &font, buffer.line_count());

        let content = Bounds::new(
            point(bounds.left() + px(layout.content_left), bounds.top()),
            size(px(layout.content_width), bounds.size.height),
        );
        Frame {
            line_height: px(font.line_height),
            content,
            lines,
            numbers,
            numbers_width: px(layout.line_numbers_width),
            // Order matters: later hitboxes lie on top.
            editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            text: window.insert_hitbox(content, HitboxBehavior::Normal),
            bars: self.bars(content, window),
        }
    }

    /// Scrolls by pixels. Returns whether anything moved.
    pub fn scroll_by(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) -> bool {
        let moved = self.scroll.scroll_by(dx, dy);
        if moved {
            cx.notify();
        }
        moved
    }

    fn position(&self, axis: Axis) -> f64 {
        match axis {
            Axis::Horizontal => self.scroll.left(),
            Axis::Vertical => self.scroll.top(),
        }
    }

    fn set_position(&mut self, axis: Axis, position: f64, cx: &mut Context<Self>) {
        let moved = match axis {
            Axis::Horizontal => self.scroll.scroll_to(position, self.scroll.top()),
            Axis::Vertical => self.scroll.scroll_to(self.scroll.left(), position),
        };
        if moved {
            cx.notify();
        }
    }

    /// The mouse went down on a scrollbar. Outside the slider, the content jumps there first.
    fn start_drag(&mut self, bar: &Bar, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if !bar.slider.bounds.contains(&pointer) {
            let offset = along(pointer, bar.axis).0 - along(bar.track.bounds.origin, bar.axis).0;
            self.set_position(bar.axis, bar.scrollbar.position_for_click(offset), cx);
        }
        self.drag = Some(Drag {
            axis: bar.axis,
            scrollbar: bar.scrollbar,
            pointer,
            start: self.position(bar.axis),
        });
        cx.notify();
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        if !event.dragging() {
            return self.end_drag(cx);
        }
        let (from, from_across) = along(drag.pointer, drag.axis);
        let (to, to_across) = along(event.position, drag.axis);
        let distance = if (to_across - from_across).abs() > DRAG_RESET_DISTANCE {
            0.0
        } else {
            drag.scrollbar.distance_for_drag(to - from)
        };
        let (axis, position) = (drag.axis, drag.start + distance);
        self.set_position(axis, position, cx);
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// The scrollbars that are needed, over the right and bottom edges of the text.
    fn bars(&self, content: Bounds<Pixels>, window: &mut Window) -> Vec<Bar> {
        let size_px = self.scroll.size();
        let vertical = Scrollbar::new(
            size_px.view_height,
            size_px.content_height,
            self.scroll.top(),
            0.0,
        );
        let horizontal = Scrollbar::new(
            size_px.view_width,
            size_px.content_width,
            self.scroll.left(),
            VERTICAL_SCROLLBAR_WIDTH,
        );
        let mut bars = Vec::new();
        if let Some(scrollbar) = vertical {
            let width = px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let left = content.right() - width;
            let track = Bounds::new(point(left, content.top()), size(width, content.size.height));
            let slider = Bounds::new(
                point(left, content.top() + px(scrollbar.slider_position() as f32)),
                size(width, px(scrollbar.slider_size() as f32)),
            );
            bars.push(Bar {
                axis: Axis::Vertical,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        if let Some(scrollbar) = horizontal {
            let height = px(HORIZONTAL_SCROLLBAR_HEIGHT as f32);
            let top = content.bottom() - height;
            let width = content.size.width - px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let track = Bounds::new(point(content.left(), top), size(width, height));
            let slider = Bounds::new(
                point(content.left() + px(scrollbar.slider_position() as f32), top),
                size(px(scrollbar.slider_size() as f32), height),
            );
            bars.push(Bar {
                axis: Axis::Horizontal,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        bars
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

fn paint(
    view: &Entity<EditorView>,
    bounds: Bounds<Pixels>,
    frame: Frame,
    window: &mut Window,
    cx: &mut App,
) {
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
    paint_scrollbars(view, &frame, window, cx);
    handle_mouse(view, frame, window);
}

fn paint_scrollbars(view: &Entity<EditorView>, frame: &Frame, window: &mut Window, cx: &App) {
    window.set_cursor_style(CursorStyle::IBeam, &frame.text);
    let dragged = view.read(cx).drag.as_ref().map(|drag| drag.axis);
    let mouse_over = window.is_window_hovered() && frame.editor.is_hovered(window);
    for bar in &frame.bars {
        window.set_cursor_style(CursorStyle::Arrow, &bar.track);
        let color = if dragged == Some(bar.axis) {
            colors::SCROLLBAR_ACTIVE
        } else if !mouse_over {
            continue;
        } else if bar.slider.is_hovered(window) {
            colors::SCROLLBAR_HOVER
        } else {
            colors::SCROLLBAR_THUMB
        };
        window.paint_quad(fill(bar.slider.bounds, rgba(color)));
    }
}

fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
    let Frame { editor, bars, .. } = frame;

    let (target, area) = (view.clone(), editor.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !area.should_handle_scroll(window) {
            return;
        }
        target.update(cx, |view, cx| {
            let size = view.scroll.size();
            let (dx, dy) = match event.delta {
                ScrollDelta::Pixels(delta) => {
                    (f64::from(delta.x.as_f32()), f64::from(delta.y.as_f32()))
                }
                ScrollDelta::Lines(delta) => (
                    wheel_pixels(f64::from(delta.x), size.view_width),
                    wheel_pixels(f64::from(delta.y), size.view_height),
                ),
            };
            let (dx, dy) = wheel_scroll(dx, dy, event.modifiers.alt);
            view.scroll_by(dx, dy, cx);
        });
        cx.stop_propagation();
    });

    let (target, pressable) = (view.clone(), bars.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        if let Some(bar) = pressable.iter().find(|bar| bar.track.is_hovered(window)) {
            target.update(cx, |view, cx| view.start_drag(bar, event.position, cx));
            cx.stop_propagation();
        }
    });

    let target = view.clone();
    // Redraw only when the mouse enters or leaves something that looks different for it.
    let watched: Vec<Hitbox> = std::iter::once(editor)
        .chain(bars.into_iter().map(|bar| bar.slider))
        .collect();
    let before: Vec<bool> = watched
        .iter()
        .map(|hitbox| hitbox.is_hovered(window))
        .collect();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        target.update(cx, |view, cx| view.drag_to(event, cx));
        let changed = watched
            .iter()
            .zip(&before)
            .any(|(hitbox, before)| hitbox.is_hovered(window) != *before);
        if changed {
            cx.notify(target.entity_id());
        }
    });

    let target = view.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            target.update(cx, |view, cx| view.end_drag(cx));
        }
    });
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
        div().debug_selector(|| "editor".into()).size_full().child(
            canvas(
                move |bounds, window, cx| view.update(cx, |view, _| view.prepaint(bounds, window)),
                move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use buffer::Eol;
    use gpui::{
        Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, size,
    };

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

    fn wheel(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
        cx.simulate_event(ScrollEvent {
            position: point(px(400.0), px(200.0)),
            delta: ScrollDelta::Lines(point(x, y)),
            modifiers,
            ..Default::default()
        });
    }

    fn close_to(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1.0,
            "{actual}, expected {expected}"
        );
    }

    #[gpui::test]
    fn one_wheel_notch_scrolls_50_pixels(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -3.0, Modifiers::default());
        close_to(scroll(&view, cx).top(), 50.0);
        wheel(
            cx,
            0.0,
            -3.0,
            Modifiers {
                alt: true,
                ..Default::default()
            },
        );
        close_to(scroll(&view, cx).top(), 300.0);
        wheel(cx, 0.0, 1000.0, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 0.0);
    }

    #[gpui::test]
    fn one_notch_can_be_one_screen(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        // What GPUI sends with "One screen at a time" in Windows' mouse settings.
        wheel(cx, 0.0, -(u32::MAX as f32), Modifiers::default());
        close_to(scroll(&view, cx).top(), 477.0);
    }

    #[gpui::test]
    fn scrolling_stops_with_the_last_line_at_the_top(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -1e5, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 9_999.0 * 19.0);
    }

    #[gpui::test]
    fn long_lines_scroll_sideways(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        wheel(cx, -3.0, 0.0, Modifiers::default());
        close_to(scroll(&view, cx).left(), 50.0);
    }

    #[gpui::test]
    fn dragging_the_slider_scrolls(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let none = Modifiers::default();
        let left = MouseButton::Left;
        cx.simulate_mouse_move(point(px(845.0), px(5.0)), None, none);
        cx.simulate_mouse_down(point(px(845.0), px(5.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "no jump when the drag starts");
        // The slider is 20 px, so 457 px of track cover 189981 px of text.
        cx.simulate_mouse_move(point(px(845.0), px(105.0)), left, none);
        close_to(scroll(&view, cx).top(), 100.0 * 189_981.0 / 457.0);
        // Far to the side, as with Windows scrollbars, it goes back.
        cx.simulate_mouse_move(point(px(600.0), px(105.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0);
        cx.simulate_mouse_up(point(px(600.0), px(105.0)), left, none);
        cx.simulate_mouse_move(point(px(845.0), px(205.0)), None, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "the drag has ended");
    }

    #[gpui::test]
    fn clicking_the_track_jumps_there(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let at = point(px(845.0), px(238.5));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        close_to(scroll(&view, cx).top(), 189_981.0 / 2.0);
    }
}
