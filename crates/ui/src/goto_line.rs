//! Go to Line (Ctrl+G, or `:` in quick access): a line, and a column after `,`, `:` or `#`.
//! Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/quickAccess/browser/gotoLineQuickAccess.ts` and
//! `editorNavigationQuickAccess.ts` (MIT, Copyright (c) Microsoft Corporation): the line comes
//! into the middle of the view and is highlighted while it is typed, Enter puts the cursor there,
//! and Escape gives back the view as it was. Offsets after `::` are not here.

use buffer::{Position, Selection};
use editor::{Affinity, Editor};
use gpui::{Context, Window};

use crate::editor_view::{EditorView, Reveal};
use crate::quick_pick::QuickItem;
use crate::shell::Shell;

/// `GO_TO_LINE_PREFIX`.
pub const GO_TO_LINE_PREFIX: &str = ":";

/// Where to go, and the row that says so.
#[derive(Debug, PartialEq)]
pub struct Target {
    /// `None` until a line number is typed.
    pub position: Option<Position>,
    pub label: String,
}

/// JavaScript's `parseInt(text, 10)`: a sign and digits after spaces; what follows is ignored.
fn parse_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let value: i64 = digits[..end].parse().ok()?;
    Some(if negative { -value } else { value })
}

/// `parsePosition`: negative numbers count from the end, and numbers out of range are clamped.
/// The column counts cells, so that a tab is as wide as it looks.
pub fn parse(editor: &Editor, value: &str) -> Target {
    let buffer = editor.buffer();
    let max_line = buffer.line_count() as i64;
    let mut parts = value.split([',', ':', '#']);
    let Some(line) = parts.next().and_then(|part| parse_int(part.trim())) else {
        return Target {
            position: None,
            label: format!("Type a line number to go to (from 1 to {max_line})."),
        };
    };
    let line = if line >= 0 { line } else { max_line + 1 + line };
    let line = line.clamp(1, max_line) as usize;
    let max_column = editor.visible_column(line, buffer.line_len(line) + 1) as i64 + 1;
    let column_part = parts.next();
    let Some(column) = column_part.and_then(|part| parse_int(part.trim())) else {
        let label = if column_part.is_none() {
            format!("Press 'Enter' to go to line {line} or enter colon : to add a column number.")
        } else {
            format!(
                "Press 'Enter' to go to line {line} or enter a column number (from 1 to {max_column})."
            )
        };
        return Target {
            position: Some(Position::new(line, 1)),
            label,
        };
    };
    let column = if column >= 0 {
        column
    } else {
        max_column + column
    };
    let column = column.clamp(1, max_column);
    Target {
        position: Some(Position::new(
            line,
            editor.column_at_visible(line, column as usize - 1),
        )),
        label: format!("Press 'Enter' to go to line {line} at column {column}."),
    }
}

/// What to give back when Go to Line is cancelled.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub selections: Vec<Selection>,
    pub left: f64,
    pub top: f64,
}

impl EditorView {
    pub fn view_state(&self) -> ViewState {
        ViewState {
            selections: self.editor.selections(),
            left: self.scroll.left(),
            top: self.scroll.top(),
        }
    }

    pub fn restore_view_state(&mut self, state: &ViewState, cx: &mut Context<Self>) {
        self.preview_line = None;
        self.center_line = None;
        self.editor.set_selections(&state.selections);
        self.scroll.scroll_to(state.left, state.top);
        self.changed(Reveal::Nothing, cx);
    }

    /// Go to Line closed without taking the view back: `editorNavigationQuickAccess.ts` keeps the
    /// view state up to date as the cursor moves, so a cursor moved since, as by a click in the
    /// editor, stays where it is. Otherwise the view is given back.
    pub fn end_preview(&mut self, state: &ViewState, cx: &mut Context<Self>) {
        if self.editor.selections() == state.selections {
            self.restore_view_state(state, cx);
        } else {
            self.preview_line = None;
            self.center_line = None;
            cx.notify();
        }
    }

    /// Highlights this line and brings it into the middle of the view; `None` takes the highlight
    /// away.
    pub fn preview_line(&mut self, line: Option<usize>, cx: &mut Context<Self>) {
        self.preview_line = line;
        self.center_line = line;
        cx.notify();
    }

    /// `revealRangeInCenter`: the middle of the line in the middle of the view.
    pub(crate) fn scroll_to_center(&mut self, line: usize) {
        let Some(font) = &self.font else { return };
        let line_height = f64::from(font.line_height);
        let row = self
            .editor
            .to_view(Position::new(line, 1), Affinity::Right)
            .row;
        let middle = (row - 1) as f64 * line_height + line_height / 2.0;
        let top = middle - self.scroll.size().view_height / 2.0;
        self.scroll.scroll_to(self.scroll.left(), top);
    }
}

impl Shell {
    /// `workbench.action.gotoLine`: quick access with `:`. Again, the view to give back is still
    /// the one before the first.
    pub fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access(GO_TO_LINE_PREFIX, window, cx);
    }

    /// The text after `:` changed: the row says what Enter does, and the line shows.
    pub(crate) fn go_to_line_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let Some(view) = self.active_view() else {
            let label = "Open a text editor first to go to a line or an offset.";
            input.pick.update(cx, |pick, cx| {
                pick.set_items(vec![QuickItem::new(label)], cx)
            });
            return;
        };
        let target = parse(&view.read(cx).editor, text);
        let line = target.position.map(|position| position.line);
        input.pick.update(cx, |pick, cx| {
            pick.set_items(vec![QuickItem::new(target.label)], cx)
        });
        view.update(cx, |view, cx| view.preview_line(line, cx));
    }

    /// Enter: the cursor goes to the place typed. Nothing happens before a line is typed.
    pub(crate) fn go_to_line_accepted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(view), Some(input)) = (self.active_view(), &self.quick_input) else {
            return;
        };
        let text = input.pick.read(cx).text(cx);
        let text = text.strip_prefix(GO_TO_LINE_PREFIX).unwrap_or(&text);
        let Some(position) = parse(&view.read(cx).editor, text).position else {
            return;
        };
        self.close_quick_pick(false, window, cx);
        view.update(cx, |view, cx| {
            view.preview_line = None;
            view.center_line = None;
            view.editor.set_selections(&[Selection::cursor(position)]);
            view.changed(Reveal::LastInCenter, cx);
        });
        self.focus_editor(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use buffer::{Eol, TextBuffer};
    use editor::EditorOptions;
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

    use super::*;
    use crate::keymap;

    fn editor(text: &str) -> Editor {
        Editor::new(TextBuffer::exact(text, Eol::Lf), EditorOptions::default())
    }

    #[test]
    fn a_number_is_a_line_and_another_a_column() {
        let editor = editor("one\n\tx\nthree");
        assert_eq!(
            parse(&editor, ""),
            Target {
                position: None,
                label: "Type a line number to go to (from 1 to 3).".into(),
            }
        );
        assert_eq!(
            parse(&editor, "2"),
            Target {
                position: Some(Position::new(2, 1)),
                label: "Press 'Enter' to go to line 2 or enter colon : to add a column number."
                    .into(),
            }
        );
        // A tab is four cells: the line is six wide, with the end.
        assert_eq!(
            parse(&editor, "2:").label,
            "Press 'Enter' to go to line 2 or enter a column number (from 1 to 6)."
        );
        assert_eq!(
            parse(&editor, "2,5"),
            Target {
                position: Some(Position::new(2, 2)),
                label: "Press 'Enter' to go to line 2 at column 5.".into(),
            }
        );
        assert_eq!(parse(&editor, "3#2").position, Some(Position::new(3, 2)));
    }

    #[test]
    fn numbers_out_of_range_are_clamped_and_negative_ones_count_back() {
        let editor = editor("one\ntwo\nthree");
        assert_eq!(parse(&editor, "99").position, Some(Position::new(3, 1)));
        assert_eq!(parse(&editor, "0").position, Some(Position::new(1, 1)));
        assert_eq!(parse(&editor, "-1").position, Some(Position::new(3, 1)));
        assert_eq!(parse(&editor, "1:-1").position, Some(Position::new(1, 3)));
        assert_eq!(parse(&editor, "1:99").position, Some(Position::new(1, 4)));
        assert_eq!(parse(&editor, "x").position, None);
        assert_eq!(parse(&editor, " 2x").position, Some(Position::new(2, 1)));
    }

    fn start<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(keymap::install);
        let text = text.to_owned();
        let (shell, cx) = cx.add_window_view(move |window, cx| {
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
            shell.show_text(&text, window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn lines(count: usize) -> String {
        (1..=count)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
        shell.read_with(cx, |shell, cx| {
            shell
                .active_doc()
                .unwrap()
                .view
                .read(cx)
                .editor
                .primary()
                .head
        })
    }

    fn top(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> f64 {
        shell.read_with(cx, |shell, cx| {
            shell.active_doc().unwrap().view.read(cx).scroll.top()
        })
    }

    #[gpui::test]
    fn ctrl_g_goes_to_the_line_typed(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.run_until_parked();
        let labels = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, cx| {
                let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
                pick.shown_labels()
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(labels(cx), ["Type a line number to go to (from 1 to 500)."]);
        assert!(cx.debug_bounds("quick-input").is_some());
        cx.simulate_input("300");
        cx.run_until_parked();
        assert_eq!(
            labels(cx),
            ["Press 'Enter' to go to line 300 or enter colon : to add a column number."]
        );
        // The line is in the middle of the view before Enter; the cursor has not moved.
        assert!(top(&shell, cx) > 0.0);
        assert_eq!(cursor(&shell, cx), Position::new(1, 1));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(300, 1));
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        // Keys go to the editor again.
        cx.simulate_keystrokes("end");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(300, 9));
    }

    #[gpui::test]
    fn escape_gives_the_view_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_input("400");
        cx.run_until_parked();
        assert!(top(&shell, cx) > 0.0);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
        assert_eq!(cursor(&shell, cx), Position::new(1, 1));
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        // It fades out, then it is gone.
        assert!(cx.debug_bounds("quick-input").is_some());
        cx.executor()
            .advance_clock(crate::quick_pick::CLOSE_DURATION);
        cx.run_until_parked();
        assert!(cx.debug_bounds("quick-input").is_none());
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(2, 1));
    }

    fn previewed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
        shell.read_with(cx, |shell, cx| {
            shell.active_doc().unwrap().view.read(cx).preview_line
        })
    }

    #[gpui::test]
    fn escape_before_the_preview_is_painted_still_gives_the_view_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.go_to_line(window, cx);
                shell.go_to_line_changed("400", cx);
                shell.close_quick_pick(true, window, cx);
            })
        });
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
        assert_eq!(previewed(&shell, cx), None);
    }

    #[gpui::test]
    fn a_click_in_the_editor_is_not_taken_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        // Focus moves only in an active window.
        cx.update(|window, _| window.activate_window());
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_input("300");
        cx.run_until_parked();
        let previewed_top = top(&shell, cx);
        assert!(previewed_top > 0.0);
        // A click in the middle of the view, where line 300 is.
        let editor = cx.debug_bounds("editor-area").unwrap();
        cx.simulate_click(editor.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        assert_eq!(top(&shell, cx), previewed_top);
        let line = cursor(&shell, cx).line;
        assert!((290..=310).contains(&line), "{line}");
        assert_eq!(previewed(&shell, cx), None);
    }

    #[gpui::test]
    fn another_pick_in_its_place_gives_the_view_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_input("400");
        cx.run_until_parked();
        assert!(top(&shell, cx) > 0.0);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.change_language(window, cx)));
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
        assert_eq!(previewed(&shell, cx), None);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
    }

    fn text(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
        shell.read_with(cx, |shell, cx| {
            shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
        })
    }

    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_labels().iter().map(|s| s.to_string()).collect()
        })
    }

    #[gpui::test]
    fn ctrl_g_is_quick_access_with_a_colon(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.run_until_parked();
        assert_eq!(text(&shell, cx), ":");
        cx.simulate_input("12");
        cx.run_until_parked();
        assert_eq!(
            shown(&shell, cx),
            ["Press 'Enter' to go to line 12 or enter colon : to add a column number."]
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(12, 1));
    }

    #[gpui::test]
    fn a_question_mark_lists_the_providers_and_a_row_goes_to_one(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_input("400");
        cx.run_until_parked();
        assert!(top(&shell, cx) > 0.0);
        // Another prefix: the line preview is taken back and help fills the pick.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("?");
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
        assert!(shown(&shell, cx).contains(&":".to_owned()));
        assert!(!shown(&shell, cx).contains(&"?".to_owned()));
        let line = shell.read_with(cx, |_, _| {
            crate::quick_access::providers::help_rows()
                .iter()
                .position(|row| row.prefix == ":")
                .unwrap()
        });
        let pick = shell.read_with(cx, |shell, _| {
            shell.quick_input.as_ref().unwrap().pick.clone()
        });
        pick.update(cx, |pick, _| pick.set_active_item(line));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(text(&shell, cx), ":");
        assert_eq!(
            shown(&shell, cx),
            ["Type a line number to go to (from 1 to 500)."]
        );
    }

    #[gpui::test]
    fn a_prefix_typed_after_the_question_mark_goes_to_its_provider(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_keystrokes("backspace");
        cx.simulate_input("?:");
        cx.run_until_parked();
        assert_eq!(text(&shell, cx), ":");
        cx.simulate_input("7");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(7, 1));
    }

    #[gpui::test]
    fn without_an_editor_a_colon_says_to_open_one(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_access(":", window, cx)));
        cx.run_until_parked();
        assert_eq!(
            shown(&shell, cx),
            ["Open a text editor first to go to a line or an offset."]
        );
    }

    #[gpui::test]
    fn ctrl_g_again_keeps_the_view_to_give_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(&lines(500), cx);
        cx.simulate_keystrokes("ctrl-g");
        cx.simulate_input("400");
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.go_to_line(window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(top(&shell, cx), 0.0);
        assert_eq!(cursor(&shell, cx), Position::new(1, 1));
    }
}
