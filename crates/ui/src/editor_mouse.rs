//! Selecting with the mouse. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/view/viewController.ts` and
//! `src/vs/editor/browser/controller/{mouseHandler,dragScrolling}.ts`.

use std::time::Duration;

use buffer::Position;
use editor::{Unit, ViewRow, display_columns_from, display_offset_from, drag_scroll_speed};
use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Task, Window,
    px,
};

use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH};

/// How often the text scrolls while the mouse selects outside the editor.
const DRAG_SCROLL_INTERVAL: Duration = Duration::from_millis(16);

/// A place in the text under the mouse.
pub struct Place {
    pub at: Position,
    /// At a break of a wrapped line, the place is the end of the row above.
    row_end: bool,
    /// The row, and how many cells of it lie to the left. Can lie outside the text.
    cell: (usize, usize),
}

/// A selection being made with the mouse.
pub struct Selecting {
    button: MouseButton,
    unit: Unit,
    /// Moves the cursor that was added last, instead of the primary one.
    last: bool,
    /// Selects a rectangle.
    columns: bool,
    pointer: Point<Pixels>,
    /// Scrolls for as long as the mouse is outside the editor.
    scroll: Option<Task<()>>,
}

impl EditorView {
    /// The place in the text at a point in the window. Above and below the editor it is the start
    /// or end of a line out of view.
    pub fn place_at(&self, pointer: Point<Pixels>, window: &Window) -> Option<Place> {
        let (area, font) = (self.text_area?, self.font.as_ref()?);
        let x = f64::from((pointer.x - area.left()).as_f32()) + self.scroll.left();
        let y = f64::from((pointer.y - area.top()).as_f32()) + self.scroll.top();
        let wanted = (y.max(0.0) / f64::from(font.line_height)) as usize + 1;
        let row_number = wanted.min(self.editor.view_row_count());
        let row = self.editor.view_row(row_number);
        let line = row.line;
        let on_row = pointer.y >= area.top() && pointer.y < area.bottom() && wanted == row_number;
        let view_column = if on_row {
            self.column_at(&row, px(x as f32), window)
        } else if pointer.y < area.top() {
            row.min_column()
        } else {
            row.max_column()
        };
        let column = row.column(view_column);
        let row_end =
            view_column == row.max_column() && column < self.editor.buffer().line_max_column(line);
        // Characters are not always drawn as wide as they count, so in the text rectangles go by
        // the columns of the row; after it, by the distance.
        let cells = if on_row && column < row.end_column {
            self.editor.row_visible_column(row_number, view_column)
        } else if on_row {
            let end = self.editor.row_visible_column(row_number, row.max_column());
            let past = (x.max(0.0) / f64::from(font.char_width)).round() as usize;
            end.max(past)
        } else {
            self.editor.row_visible_column(row_number, view_column)
        };
        Some(Place {
            at: Position::new(line, column),
            row_end,
            cell: (row_number, cells),
        })
    }

    /// The view column nearest to a distance from the start of a row.
    fn column_at(&self, row: &ViewRow, x: Pixels, window: &Window) -> usize {
        let tab_size = self.editor.options().tab_size;
        let Some((text, shaped)) = self.shape_drawn_row(row, window) else {
            return row.min_column();
        };
        if x <= px(0.0) {
            return row.min_column();
        }
        let offset = shaped.index_for_x(x).unwrap_or(shaped.len());
        let start = row.start_visible;
        let (before, after) = display_columns_from(&text, tab_size, start, offset);
        let [left, right] = [before, after]
            .map(|column| shaped.x_for_index(display_offset_from(&text, tab_size, start, column)));
        if x - left < right - x { before } else { after }
    }

    /// The mouse went down on the text, or on the line numbers.
    pub fn press(
        &mut self,
        event: &MouseDownEvent,
        on_numbers: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composing.is_some() {
            return;
        }
        let Some(Place { at, row_end, cell }) = self.place_at(event.position, window) else {
            return;
        };
        let Modifiers { alt, shift, .. } = event.modifiers;
        let middle = event.button == MouseButton::Middle;
        let columns = middle || (alt && shift && event.click_count == 1 && !on_numbers);
        let unit = match event.click_count {
            _ if on_numbers => Unit::Line,
            1 => Unit::Char,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        self.selecting = None;
        if event.click_count >= 4 && !on_numbers && !middle {
            self.editor.select_all();
            return self.changed(Reveal::Nothing, cx);
        }
        if columns {
            self.editor.column_select_to(cell.0, cell.1, shift);
        } else if !alt {
            self.editor.select_at(at, unit, shift);
        } else if !shift && (on_numbers || unit == Unit::Char) {
            self.editor.toggle_cursor(at, unit);
        } else {
            self.editor.select_at_last(at, unit, shift);
        }
        if row_end && !columns {
            self.editor.keep_at_row_end(at);
        }
        self.selecting = Some(Selecting {
            button: event.button,
            unit,
            last: alt,
            columns,
            pointer: event.position,
            scroll: None,
        });
        let reveal = if columns {
            Reveal::Last
        } else if alt {
            Reveal::Nothing
        } else if unit == Unit::Line {
            Reveal::MinimalVertical
        } else {
            Reveal::Minimal
        };
        self.changed(reveal, cx);
    }

    /// The mouse moved. Extends the selection while the button is down.
    pub fn select_to(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selecting) = &mut self.selecting else {
            return;
        };
        if event.pressed_button != Some(selecting.button) {
            self.selecting = None;
            return;
        }
        selecting.pointer = event.position;
        let scrolls = selecting.scroll.is_some();
        self.extend_to_pointer(window, cx);
        if !scrolls && self.outside(event.position) != (0.0, 0.0) {
            let task = cx.spawn_in(window, async move |view, cx| {
                loop {
                    cx.background_executor().timer(DRAG_SCROLL_INTERVAL).await;
                    let more = view.update_in(cx, Self::scroll_to_pointer);
                    if !more.unwrap_or(false) {
                        break;
                    }
                }
            });
            if let Some(selecting) = &mut self.selecting {
                selecting.scroll = Some(task);
            }
        }
    }

    pub fn release(&mut self, button: MouseButton) {
        if self
            .selecting
            .as_ref()
            .is_some_and(|selecting| selecting.button == button)
        {
            self.selecting = None;
        }
    }

    fn extend_to_pointer(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(Selecting {
            unit,
            last,
            columns,
            pointer,
            ..
        }) = self.selecting
        else {
            return;
        };
        let Some(Place { at, row_end, cell }) = self.place_at(pointer, window) else {
            return;
        };
        let before = self.editor.selections();
        if columns {
            self.editor.column_select_to(cell.0, cell.1, true);
        } else if last {
            self.editor.select_at_last(at, unit, true);
        } else {
            self.editor.select_at(at, unit, true);
        }
        if row_end && !columns {
            self.editor.keep_at_row_end(at);
        }
        if self.editor.selections() != before {
            // The mouse is there already, or the text is scrolling towards it.
            self.changed(Reveal::Nothing, cx);
        }
    }

    /// How far a point lies to the right of and below the text, in pixels. Negative to the left
    /// and above. The scrollbar is outside: in a maximized window the mouse gets no further.
    fn outside(&self, at: Point<Pixels>) -> (f32, f32) {
        let Some(area) = self.text_area else {
            return (0.0, 0.0);
        };
        let right = area.right() - px(VERTICAL_SCROLLBAR_WIDTH as f32);
        let beyond = |at: Pixels, start: Pixels, end: Pixels| {
            (at - end).max(px(0.0)).as_f32() - (start - at).max(px(0.0)).as_f32()
        };
        (
            beyond(at.x, area.left(), right),
            beyond(at.y, area.top(), area.bottom()),
        )
    }

    /// One step of scrolling towards the mouse. Returns false when the mouse is back.
    fn scroll_to_pointer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((pointer, font)) = self
            .selecting
            .as_ref()
            .map(|s| s.pointer)
            .zip(self.font.as_ref())
        else {
            return false;
        };
        let (dx, dy) = self.outside(pointer);
        if (dx, dy) == (0.0, 0.0) {
            if let Some(selecting) = &mut self.selecting {
                selecting.scroll = None;
            }
            return false;
        }
        let size = self.scroll.size();
        // Sideways VS Code counts in wide characters, and goes half as fast.
        let wide = f64::from(font.char_width) * 2.0;
        let line_height = f64::from(font.line_height);
        let step = |distance: f32, unit: f64, view: f64| {
            let distance = f64::from(distance);
            let speed = drag_scroll_speed(distance.abs() / unit, view / unit) * unit;
            if distance == 0.0 {
                0.0
            } else {
                speed * DRAG_SCROLL_INTERVAL.as_secs_f64() * distance.signum()
            }
        };
        let left = step(dx, wide, size.view_width) / 2.0;
        let top = step(dy, line_height, size.view_height);
        self.scroll_by(left, top, cx);
        self.extend_to_pointer(window, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use buffer::Selection;
    use gpui::{Entity, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::editor_view::tests::open;

    /// The middle of a line and the left edge of a column, for a file of fewer than 1,000 lines.
    fn at(line: usize, column: usize) -> Point<Pixels> {
        let x = 70.0 + (column - 1) as f32 * 8.4 + 1.0;
        point(px(x), px((line - 1) as f32 * 19.0 + 9.0))
    }

    fn sel(line: usize, column: usize, head_line: usize, head_column: usize) -> Selection {
        Selection::new(
            Position::new(line, column),
            Position::new(head_line, head_column),
        )
    }

    const ALT: Modifiers = Modifiers {
        alt: true,
        control: false,
        shift: false,
        platform: false,
        function: false,
    };
    const ALT_SHIFT: Modifiers = Modifiers { shift: true, ..ALT };
    const SHIFT: Modifiers = Modifiers {
        alt: false,
        ..ALT_SHIFT
    };
    const NONE: Modifiers = Modifiers { alt: false, ..ALT };

    fn down(cx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize, modifiers: Modifiers) {
        cx.simulate_mouse_move(at, None, modifiers);
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        });
    }

    fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, NONE);
    }

    #[track_caller]
    fn assert_selected(
        view: &Entity<EditorView>,
        cx: &mut VisualTestContext,
        expected: &[Selection],
    ) {
        let selections = cx.update(|_, cx| view.read(cx).editor.selections());
        assert_eq!(selections, expected);
    }

    #[gpui::test]
    fn a_click_goes_to_the_nearest_column(cx: &mut TestAppContext) {
        let (view, cx) = open("\tone\n漢x", cx);
        for (x, y, expected) in [
            (70.0, 9.0, (1, 1)),
            (85.0, 9.0, (1, 1)),
            (90.0, 9.0, (1, 2)),
            (70.0 + 6.4 * 8.4, 9.0, (1, 4)),
            (70.0 + 6.6 * 8.4, 9.0, (1, 5)),
            (400.0, 9.0, (1, 5)),
            // Below the text.
            (70.0, 300.0, (2, 3)),
        ] {
            down(cx, point(px(x), px(y)), 1, NONE);
            up(cx, point(px(x), px(y)));
            let (line, column) = expected;
            assert_selected(&view, cx, &[sel(line, column, line, column)]);
        }
    }

    #[gpui::test]
    fn clicks_in_wrapped_rows_go_to_their_part_of_the_line(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        cx.simulate_keystrokes("alt-z");
        // Rows of 91 columns: the second row starts at column 92.
        down(cx, at(2, 3), 1, NONE);
        up(cx, at(2, 3));
        assert_selected(&view, cx, &[sel(1, 94, 1, 94)]);
        // After the end of the first row, at 70 + 91 x 8.4 = 834 px, the cursor stays in it.
        down(cx, point(px(836.0), px(9.0)), 1, NONE);
        up(cx, point(px(836.0), px(9.0)));
        assert_selected(&view, cx, &[sel(1, 92, 1, 92)]);
        let row = cx.update(|_, cx| view.read(cx).editor.view_heads()[0].row);
        assert_eq!(row, 1);
    }

    #[gpui::test]
    fn clicks_select_a_word_a_line_and_everything(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree", cx);
        for (clicks, expected) in [
            (1, sel(1, 6, 1, 6)),
            (2, sel(1, 5, 1, 8)),
            (3, sel(1, 1, 2, 1)),
            (4, sel(1, 1, 2, 6)),
        ] {
            down(cx, at(1, 6), clicks, NONE);
            up(cx, at(1, 6));
            assert_selected(&view, cx, &[expected]);
        }
        down(cx, at(1, 2), 1, NONE);
        up(cx, at(1, 2));
        down(cx, at(2, 3), 1, SHIFT);
        up(cx, at(2, 3));
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
    }

    #[gpui::test]
    fn dragging_selects(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree", cx);
        down(cx, at(1, 2), 1, NONE);
        cx.simulate_mouse_move(at(2, 3), MouseButton::Left, NONE);
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
        up(cx, at(2, 3));
        cx.simulate_mouse_move(at(1, 1), None, NONE);
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
    }

    #[gpui::test]
    fn the_line_numbers_select_lines(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo\nthree", cx);
        let number = |line| point(px(30.0), at(line, 1).y);
        down(cx, number(1), 1, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 2, 1)]);
        cx.simulate_mouse_move(number(2), MouseButton::Left, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 3, 1)]);
        up(cx, number(2));
        // The space between the numbers and the text does nothing.
        down(cx, point(px(55.0), at(3, 1).y), 1, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 3, 1)]);
    }

    #[gpui::test]
    fn alt_adds_cursors_and_alt_shift_selects_a_rectangle(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree\nfour", cx);
        down(cx, at(2, 2), 1, ALT);
        cx.simulate_mouse_move(at(2, 4), MouseButton::Left, ALT);
        up(cx, at(2, 4));
        assert_selected(&view, cx, &[sel(1, 1, 1, 1), sel(2, 2, 2, 4)]);
        down(cx, at(1, 2), 1, NONE);
        up(cx, at(1, 2));
        down(cx, at(3, 4), 1, ALT_SHIFT);
        up(cx, at(3, 4));
        let rectangle = [sel(1, 2, 1, 4), sel(2, 2, 2, 4), sel(3, 2, 3, 4)];
        assert_selected(&view, cx, &rectangle);
    }

    #[gpui::test]
    fn dragging_below_the_editor_scrolls(cx: &mut TestAppContext) {
        let lines = vec!["line"; 500].join("\n");
        let (view, cx) = open(&lines, cx);
        down(cx, at(1, 1), 1, NONE);
        let below = point(px(100.0), px(477.0 + 19.0));
        cx.simulate_mouse_move(below, MouseButton::Left, NONE);
        for _ in 0..10 {
            cx.executor().advance_clock(DRAG_SCROLL_INTERVAL);
            cx.run_until_parked();
        }
        let (top, head) = cx.update(|_, cx| {
            let view = view.read(cx);
            (view.scroll.top(), view.editor.primary().head)
        });
        // 25.1 lines in view, one line outside: 50.2 lines per second.
        assert!((top - 0.16 * 50.2 * 19.0).abs() < 2.0, "{top}");
        assert_eq!(head, Position::new((top + 496.0) as usize / 19 + 1, 5));
        up(cx, below);
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| view.read(cx).scroll.top()), top);
    }

    fn scrolled(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (f64, f64) {
        cx.run_until_parked();
        cx.update(|_, cx| {
            let scroll = &view.read(cx).scroll;
            (scroll.left(), scroll.top())
        })
    }

    fn scroll(view: &Entity<EditorView>, cx: &mut VisualTestContext, dx: f64, dy: f64) {
        cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_by(dx, dy, cx)));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn alt_click_does_not_scroll_to_the_other_cursors(cx: &mut TestAppContext) {
        let (view, cx) = open(&vec!["line"; 500].join("\n"), cx);
        scroll(&view, cx, 0.0, 14.0 * 19.0);
        down(cx, at(6, 1), 1, ALT);
        assert_selected(&view, cx, &[sel(1, 1, 1, 1), sel(20, 1, 20, 1)]);
        assert_eq!(scrolled(&view, cx), (0.0, 14.0 * 19.0));
    }

    #[gpui::test]
    fn selecting_a_line_does_not_scroll_sideways(cx: &mut TestAppContext) {
        let (view, cx) = open(&vec!["x".repeat(200); 5].join("\n"), cx);
        scroll(&view, cx, 300.0, 0.0);
        down(cx, at(2, 3), 3, NONE);
        up(cx, at(2, 3));
        assert_eq!(scrolled(&view, cx), (300.0, 0.0));
        down(cx, point(px(30.0), at(3, 1).y), 1, NONE);
        assert_selected(&view, cx, &[sel(3, 1, 4, 1)]);
        assert_eq!(scrolled(&view, cx), (300.0, 0.0));
    }

    #[gpui::test]
    fn dragging_over_the_scrollbar_scrolls_sideways(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(500), cx);
        down(cx, at(1, 1), 1, NONE);
        // The editor is 852 px wide, and its scrollbar 14 px.
        cx.simulate_mouse_move(point(px(848.0), px(9.0)), MouseButton::Left, NONE);
        cx.executor().advance_clock(DRAG_SCROLL_INTERVAL);
        assert!(scrolled(&view, cx).0 > 0.0);
    }

    #[gpui::test]
    fn a_rectangle_ends_at_the_character_under_the_mouse(cx: &mut TestAppContext) {
        // Drawn as wide as other characters by the test font, but counted as two columns.
        let (view, cx) = open("漢字漢字漢字", cx);
        down(cx, at(1, 5), 1, ALT_SHIFT);
        assert_selected(&view, cx, &[sel(1, 1, 1, 5)]);
    }

    #[gpui::test]
    fn losing_the_window_ends_the_drag(cx: &mut TestAppContext) {
        let (view, cx) = open(&vec!["line"; 500].join("\n"), cx);
        down(cx, at(1, 1), 1, NONE);
        cx.simulate_mouse_move(point(px(100.0), px(496.0)), MouseButton::Left, NONE);
        cx.deactivate_window();
        let before = scrolled(&view, cx);
        cx.executor().advance_clock(Duration::from_secs(1));
        assert_eq!(scrolled(&view, cx), before);
    }
}
