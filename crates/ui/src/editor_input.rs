//! Text from the keyboard and from input methods, such as the ones for Chinese and Japanese.
//! Windows sees one line as the whole text: the line of the primary cursor. Its offsets count
//! UTF-16 units from the start of that line.

use std::ops::Range;

use buffer::{Position, Selection};
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, px, size};

use crate::editor_view::{EditorView, Reveal};

/// Text that an input method is still composing, as a number of columns around the cursor.
#[derive(Debug, Clone, Copy)]
pub struct Composing {
    pub before: usize,
    pub after: usize,
}

fn to_utf16(line: &str, column: usize) -> usize {
    line.chars().take(column - 1).map(char::len_utf16).sum()
}

fn to_column(line: &str, offset: usize) -> usize {
    let mut units = 0;
    let before = |c: &char| {
        units += c.len_utf16();
        units <= offset
    };
    line.chars().take_while(before).count() + 1
}

impl EditorView {
    fn input_line(&self) -> String {
        let line = self.editor.primary().head.line;
        self.editor.buffer().line(line).into_owned()
    }

    /// Selects a range that Windows named.
    fn select_offsets(&mut self, range: Range<usize>) {
        let text = self.input_line();
        let line = self.editor.primary().head.line;
        let [start, end] =
            [range.start, range.end].map(|offset| Position::new(line, to_column(&text, offset)));
        self.editor.set_selections(&[Selection::new(start, end)]);
    }

    fn compose(&mut self, text: &str, caret: usize) -> Composing {
        let replace = self
            .composing
            .take()
            .map_or((0, 0), |composing| (composing.before, composing.after));
        let after = text.chars().count() - caret;
        self.editor.compose(text, replace, after);
        Composing {
            before: caret,
            after,
        }
    }
}

impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let line = self.input_line();
        let (start, end) = (to_column(&line, range.start), to_column(&line, range.end));
        Some(line.chars().skip(start - 1).take(end - start).collect())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let line = self.input_line();
        let Selection { anchor, head } = self.editor.primary();
        // The other end can be on another line.
        let anchor_column = match anchor.line.cmp(&head.line) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Equal => anchor.column,
            std::cmp::Ordering::Greater => line.chars().count() + 1,
        };
        let (from, to) = (to_utf16(&line, anchor_column), to_utf16(&line, head.column));
        Some(UTF16Selection {
            range: from.min(to)..from.max(to),
            reversed: to < from,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let Composing { before, after } = self.composing?;
        let line = self.input_line();
        let column = self.editor.primary().head.column;
        let start = column.saturating_sub(before).max(1);
        Some(to_utf16(&line, start)..to_utf16(&line, column + after))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.composing = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composing.is_some() {
            self.compose(text, text.chars().count());
        } else if text.is_empty() && range.is_none() {
            // Windows sends this when composing ends without text. A selection stays.
            return;
        } else {
            if let Some(range) = range {
                self.select_offsets(range);
            }
            self.editor.type_text(text);
        }
        self.changed(Reveal::All, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if text.is_empty() && range.is_none() && self.composing.is_none() {
            // There is nothing to cancel. A selection stays.
            return;
        }
        if let Some(range) = range
            && self.composing.is_none()
        {
            self.select_offsets(range);
        }
        let caret = selected.map_or(text.chars().count(), |range| to_column(text, range.end) - 1);
        let composing = self.compose(text, caret);
        self.changed(Reveal::All, cx);
        self.composing = (!text.is_empty()).then_some(composing);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.input_line();
        let at = Position::new(
            self.editor.primary().head.line,
            to_column(&line, range.start),
        );
        let (origin, line_height) = self.point_at(at, window)?;
        Some(Bounds::new(origin, size(px(1.0), line_height)))
    }

    /// GPUI asks this on macOS only.
    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use buffer::Position;
    use gpui::{Entity, EntityInputHandler, Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::editor_view::tests::open;

    /// What Windows sends while an input method composes: the text and where its cursor is.
    fn compose(view: &Entity<EditorView>, text: &str, caret: usize, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let caret = Some(caret..caret);
                view.replace_and_mark_text_in_range(None, text, caret, window, cx);
            });
        });
    }

    fn state(
        view: &Entity<EditorView>,
        cx: &mut VisualTestContext,
    ) -> (String, usize, Option<Range<usize>>) {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let selected = view.selected_text_range(false, window, cx).unwrap();
                let marked = view.marked_text_range(window, cx);
                (view.editor.buffer().text(), selected.range.end, marked)
            })
        })
    }

    #[test]
    fn utf16_offsets() {
        let line = "a🐶b";
        assert_eq!([1, 2, 3, 4].map(|c| to_utf16(line, c)), [0, 1, 3, 4]);
        assert_eq!(
            [0, 1, 2, 3, 4, 9].map(|o| to_column(line, o)),
            [1, 2, 2, 3, 4, 4]
        );
    }

    #[gpui::test]
    fn typing_goes_to_every_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_input("if x {");
        cx.simulate_keystrokes("enter tab");
        cx.simulate_input("é🐶");
        cx.simulate_keystrokes("enter shift-tab");
        cx.simulate_input("}");
        assert_eq!(state(&view, cx).0, "if x {\n    é🐶\n}");
        cx.simulate_keystrokes("ctrl-alt-up");
        cx.simulate_input("//");
        assert_eq!(state(&view, cx).0, "if x {\n //   é🐶\n}//");
    }

    #[gpui::test]
    fn no_text_changes_nothing(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        cx.simulate_keystrokes("ctrl-a");
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace_text_in_range(None, "", window, cx)
            });
        });
        assert_eq!(state(&view, cx).0, "ab");
    }

    #[gpui::test]
    fn composing_replaces_itself_until_it_is_done(cx: &mut TestAppContext) {
        let (view, cx) = open("🐶 x", cx);
        cx.simulate_keystrokes("right");
        compose(&view, "ni", 2, cx);
        assert_eq!(state(&view, cx), ("🐶ni x".into(), 4, Some(2..4)));
        compose(&view, "nih", 1, cx);
        assert_eq!(state(&view, cx), ("🐶nih x".into(), 3, Some(2..5)));
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace_text_in_range(None, "你", window, cx)
            });
        });
        assert_eq!(state(&view, cx), ("🐶你 x".into(), 3, None));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(state(&view, cx).0, "🐶 x");
    }

    #[gpui::test]
    fn cancelling_removes_the_composed_text(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        cx.simulate_keystrokes("right");
        compose(&view, "ni", 2, cx);
        compose(&view, "", 0, cx);
        assert_eq!(state(&view, cx), ("ab".into(), 1, None));
    }

    #[gpui::test]
    fn the_candidate_window_goes_to_the_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo", cx);
        cx.simulate_keystrokes("down right");
        let bounds = cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let end = view.editor.primary().head;
                assert_eq!(end, Position::new(2, 2));
                view.bounds_for_range(1..1, Bounds::default(), window, cx)
            })
        });
        let bounds = bounds.unwrap();
        // The text starts at 70 px, and a character is 8.4 px wide.
        assert!((bounds.origin.x.as_f32() - 78.4).abs() < 0.5, "{bounds:?}");
        assert_eq!(bounds.origin.y, px(19.0));
    }

    #[gpui::test]
    fn cancelling_keeps_text_that_was_selected(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        cx.simulate_keystrokes("ctrl-a");
        compose(&view, "", 0, cx);
        assert_eq!(state(&view, cx).0, "ab");
    }

    #[gpui::test]
    fn clicks_and_commands_wait_for_the_input_method(cx: &mut TestAppContext) {
        let (view, cx) = open("\nab", cx);
        compose(&view, "ni", 2, cx);
        cx.simulate_click(point(px(72.0), px(28.0)), Modifiers::default());
        cx.simulate_keystrokes("down");
        compose(&view, "nih", 3, cx);
        assert_eq!(state(&view, cx), ("nih\nab".into(), 3, Some(0..3)));
    }
}
