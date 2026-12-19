//! Finding rows, as VS Code 1.150.0's trees do (`abstractTree.ts` `FindController` and
//! `FindWidget`, `tree.css` `.monaco-tree-type-filter`; `listWidget.ts`
//! `TypeNavigationController`). Ctrl+Alt+F or F3 opens a box at the top right of the rows; what
//! is typed is highlighted in the rows shown, and the first row with it from the focus gets the
//! focus. The Filter toggle shows only those rows and the folders they are in. Enter or Down
//! goes back to the rows, Escape closes the box (`list.closeFind`). Typing in the rows themselves moves the focus
//! to the next row whose name starts with what was typed in the last 800 ms, or has it in it.
//! Matching ignores case and looks for the text in one piece, as `contiguous` match type.
//! (MIT, Copyright (c) Microsoft Corporation.)

use std::ops::Range;
use std::time::Duration;

use gpui::{
    AnyElement, BoxShadow, Context, Entity, KeyDownEvent, Subscription, Window, div, point,
    prelude::*, px, rgba, svg,
};

use super::Explorer;
use super::tree::Row;
use crate::active_theme;
use crate::icons;
use crate::keymap::RunCommand;
use crate::text_field::{self, FieldEvent, TextField};

/// Typed keys go together until this long after the last.
const TYPE_CLEAR: Duration = Duration::from_millis(800);
/// `.monaco-tree-type-filter`
const MAX_WIDTH: f32 = 200.0;
const PADDING: f32 = 3.0;
const MARGIN_LEFT: f32 = 6.0;
const MARGIN_RIGHT: f32 = 10.0;
const RADIUS: f32 = 4.0;
const INPUT_HEIGHT: f32 = 23.0;
const ACTION_SIZE: f32 = 20.0;
const ICON: f32 = 16.0;

/// Lucide's `list-filter` (`icons/LICENSE-LUCIDE`), for the codicon `list-filter`.
const FILTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 5h20"/><path d="M6 12h12"/><path d="M9 19h6"/></svg>"##;

/// The open find box.
pub struct FindBox {
    pub field: Entity<TextField>,
    /// `TreeFindMode.Filter`: only matching rows, and the folders they are in.
    pub filter: bool,
    _changed: Subscription,
}

/// What a row's name shows of the text: where it is, ignoring case.
pub fn find_in(label: &str, pattern: &str) -> Option<Range<usize>> {
    if pattern.is_empty() {
        return None;
    }
    let lower = label.to_lowercase();
    // Lowercasing keeps byte positions for ASCII; names that change length fall back to none.
    if lower.len() != label.len() {
        return label
            .find(pattern)
            .map(|start| start..start + pattern.len());
    }
    lower
        .find(&pattern.to_lowercase())
        .map(|start| start..start + pattern.len())
}

/// `matchesPrefix`, then a match in one piece of more than one character (`matchesFuzzy2` with
/// one match), as type navigation takes them.
fn navigates_to(label: &str, word: &str) -> bool {
    let label = label.to_lowercase();
    let word = word.to_lowercase();
    label.starts_with(&word) || (word.chars().count() > 1 && label.contains(&word))
}

/// Only the rows that match, and the rows of the folders they are in.
pub fn filtered(rows: Vec<Row>, pattern: &str) -> Vec<Row> {
    let matches: Vec<bool> = rows
        .iter()
        .map(|row| find_in(&row.label(), pattern).is_some())
        .collect();
    let mut keep = matches.clone();
    for (index, row) in rows.iter().enumerate() {
        if keep[index] {
            continue;
        }
        let inside = rows[index + 1..]
            .iter()
            .take_while(|next| next.depth > row.depth)
            .count();
        keep[index] = matches[index + 1..=index + inside].iter().any(|m| *m);
    }
    rows.into_iter()
        .zip(keep)
        .filter_map(|(row, keep)| keep.then_some(row))
        .collect()
}

impl Explorer {
    /// `list.find`: opens the box, or selects its text when it is open.
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            let field = cx.new(|cx| TextField::new("Type to search", "treeFindInput", cx));
            let changed = cx.subscribe(&field, |explorer, field, event: &FieldEvent, cx| {
                if matches!(event, FieldEvent::Changed) {
                    explorer.find_pattern = field.read(cx).text();
                    explorer.focus_match(cx);
                    cx.notify();
                }
            });
            self.find = Some(FindBox {
                field,
                filter: false,
                _changed: changed,
            });
        }
        if let Some(find) = &self.find {
            let field = find.field.clone();
            field.update(cx, |field, cx| field.focus_and_select(window, cx));
        }
        cx.notify();
    }

    /// `list.closeFind`: the box goes, with what it found, and the rows have the keyboard.
    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.take().is_some() {
            self.find_pattern.clear();
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// What the rows are filtered by, if the Filter toggle is on.
    pub(super) fn filter_pattern(&self) -> Option<&str> {
        self.find
            .as_ref()
            .filter(|find| find.filter && !self.find_pattern.is_empty())
            .map(|_| self.find_pattern.as_str())
    }

    /// Where the found text is in a row's name.
    pub(super) fn highlight(&self, label: &str) -> Option<Range<usize>> {
        self.find.as_ref()?;
        find_in(label, &self.find_pattern)
    }

    /// `focusNext(0, true, …)`: the first row with the text from the focus on, round the end.
    fn focus_match(&mut self, cx: &mut Context<Self>) {
        if self.find_pattern.is_empty() {
            return;
        }
        let rows = self.rows();
        let start = self
            .selection
            .focused()
            .and_then(|path| rows.iter().position(|row| row.path == path))
            .unwrap_or(0);
        let count = rows.len();
        let found = (0..count)
            .map(|step| (start + step) % count)
            .find(|&index| find_in(&rows[index].label(), &self.find_pattern).is_some());
        if let Some(index) = found {
            self.focus_row(index, false);
            cx.notify();
        }
    }

    /// A key typed in the rows: type navigation. True when it was taken.
    pub(super) fn type_navigate(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || self.edit.is_some() {
            return false;
        }
        let Some(typed) = keystroke.key_char.as_deref() else {
            return false;
        };
        // Space opens rows unless a word is being typed.
        if typed.chars().any(char::is_control) || (typed == " " && self.typed.is_empty()) {
            return false;
        }
        let idle = self.typed.is_empty();
        self.typed.push_str(typed);
        self.typed_clear = Some(cx.spawn(async |explorer, cx| {
            cx.background_executor().timer(TYPE_CLEAR).await;
            let _ = explorer.update(cx, |explorer, _| explorer.typed.clear());
        }));
        let rows = self.rows();
        let count = rows.len();
        if count == 0 {
            return true;
        }
        let start = self
            .selection
            .focused()
            .and_then(|path| rows.iter().position(|row| row.path == path))
            .unwrap_or(0);
        // A new word starts after the focus; more keys of the same word may stay on it.
        let delta = usize::from(idle);
        let found = (0..count)
            .map(|step| (start + step + delta) % count)
            .find(|&index| navigates_to(&rows[index].label(), &self.typed));
        if let Some(index) = found {
            self.focus_row(index, false);
            cx.notify();
        }
        true
    }

    /// The box, at the top right of the rows.
    pub(super) fn render_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let find = self.find.as_ref()?;
        let colors = active_theme::colors(cx);
        let no_matches = !self.find_pattern.is_empty()
            && !self
                .rows()
                .iter()
                .any(|row| find_in(&row.label(), &self.find_pattern).is_some());
        let shadow = BoxShadow {
            color: rgba(colors.widget_shadow).into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(8.0),
            spread_radius: px(2.0),
            inset: false,
        };
        let action =
            |name: &'static str, shape: &'static str, checked: bool| {
                div()
                    .id(name)
                    .debug_selector(move || name.into())
                    .flex_none()
                    .size(px(ACTION_SIZE))
                    .ml(px(2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(rgba(if checked {
                        colors.option_active_border
                    } else {
                        0
                    }))
                    .when(checked, |toggle| toggle.bg(rgba(colors.option_active_bg)))
                    .hover(move |style| style.bg(rgba(colors.option_hover)))
                    .child(svg().data(shape.as_bytes()).size(px(ICON)).text_color(rgba(
                        if checked {
                            colors.option_active_fg
                        } else {
                            colors.icon
                        },
                    )))
            };
        let border = if no_matches {
            colors.list_filter_no_match
        } else {
            colors.input_border
        };
        let input = div()
            .flex_1()
            .min_w_0()
            .h(px(INPUT_HEIGHT))
            .px(px(4.0))
            .flex()
            .items_center()
            .bg(rgba(colors.input_bg))
            .border_1()
            .border_color(rgba(border))
            .child(find.field.clone())
            .child(
                action("explorer-find-filter", FILTER, find.filter).on_click(cx.listener(
                    |explorer, _, _, cx| {
                        if let Some(find) = &mut explorer.find {
                            find.filter = !find.filter;
                            explorer.list_wanted(cx);
                            cx.notify();
                        }
                    },
                )),
            );
        let close = action("explorer-find-close", icons::CLOSE, false)
            .on_click(cx.listener(|explorer, _, window, cx| explorer.close_find(window, cx)));
        Some(
            div()
                .id("explorer-find")
                .debug_selector(|| "explorer-find".into())
                // Clicks on it are not on the row under it.
                .occlude()
                .absolute()
                .top_0()
                .right(px(MARGIN_RIGHT))
                .ml(px(MARGIN_LEFT))
                .max_w(px(MAX_WIDTH))
                .w(px(MAX_WIDTH))
                .p(px(PADDING))
                .flex()
                .items_center()
                .rounded_bl(px(RADIUS))
                .rounded_br(px(RADIUS))
                .bg(rgba(colors.widget_bg))
                .shadow(vec![shadow])
                .when(colors.widget_border_outer & 0xff != 0, |widget| {
                    widget
                        .border_1()
                        .border_color(rgba(colors.widget_border_outer))
                })
                // The keys come as commands: Enter types a line break, Down moves the cursor.
                .capture_action(cx.listener(|explorer, command: &RunCommand, window, cx| {
                    if text_field::is_line_break(command) || command.id == "cursorDown" {
                        // Back to the rows.
                        window.focus(&explorer.focus, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(input)
                .child(div().ml(px(4.0)).child(close))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::explorer::tests::{bounds, click_on, explorer, focus, keys};

    fn focused(explorer: &Entity<Explorer>, cx: &VisualTestContext) -> Option<String> {
        explorer.read_with(cx, |explorer, _| {
            let path = explorer.selection.focused()?;
            Some(path.file_name()?.to_string_lossy().into_owned())
        })
    }

    #[gpui::test]
    fn the_find_box_focuses_and_filters_the_rows_with_the_text(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        click_on(cx, "explorer-row-src");
        keys(cx, "ctrl-alt-f");
        assert!(bounds(cx, "explorer-find").is_some());
        cx.simulate_input("LIB");
        cx.run_until_parked();
        assert_eq!(focused(&explorer, cx).as_deref(), Some("lib.rs"));
        explorer.read_with(cx, |explorer, _| {
            assert_eq!(explorer.highlight("lib.rs"), Some(0..3));
        });
        assert!(bounds(cx, "explorer-row-README.md").is_some());
        // Filter: the rows with it, and their folders.
        click_on(cx, "explorer-find-filter");
        assert!(bounds(cx, "explorer-row-README.md").is_none());
        assert!(bounds(cx, "explorer-row-src").is_some());
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        // Enter goes back to the rows; Escape there closes the box, and all rows show.
        keys(cx, "enter");
        cx.update(|window, cx| {
            assert!(explorer.read(cx).focus.is_focused(window));
        });
        keys(cx, "escape");
        assert!(bounds(cx, "explorer-find").is_none());
        assert!(bounds(cx, "explorer-row-README.md").is_some());
    }

    #[gpui::test]
    fn escape_in_the_box_closes_it(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        focus(&explorer, cx);
        keys(cx, "f3");
        cx.simulate_input("zzz");
        cx.run_until_parked();
        explorer.read_with(cx, |explorer, _| {
            assert!(explorer.highlight("README.md").is_none())
        });
        keys(cx, "escape");
        assert!(bounds(cx, "explorer-find").is_none());
    }

    #[gpui::test]
    fn typing_in_the_rows_moves_to_the_next_name_that_starts_so(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        click_on(cx, "explorer-row-src");
        cx.simulate_input("r");
        cx.run_until_parked();
        assert_eq!(focused(&explorer, cx).as_deref(), Some("README.md"));
        // After a pause, a new word: "l" from README goes round to lib.rs.
        cx.executor().advance_clock(TYPE_CLEAR);
        cx.run_until_parked();
        cx.simulate_input("l");
        cx.run_until_parked();
        assert_eq!(focused(&explorer, cx).as_deref(), Some("lib.rs"));
        // Keys typed together make one word.
        cx.executor().advance_clock(TYPE_CLEAR);
        cx.run_until_parked();
        cx.simulate_input("sr");
        cx.run_until_parked();
        assert_eq!(focused(&explorer, cx).as_deref(), Some("src"));
    }

    #[test]
    fn text_is_found_in_one_piece_ignoring_case() {
        assert_eq!(find_in("README.md", "me.m"), Some(4..8));
        assert_eq!(find_in("lib.rs", "LIB"), Some(0..3));
        assert_eq!(find_in("lib.rs", "lrs"), None);
        assert_eq!(find_in("lib.rs", ""), None);
    }

    #[test]
    fn type_navigation_takes_prefixes_and_longer_pieces() {
        assert!(navigates_to("README.md", "r"));
        assert!(navigates_to("README.md", "rea"));
        // One character must start the name; more can be anywhere.
        assert!(!navigates_to("lib.rs", "r"));
        assert!(navigates_to("lib.rs", "rs"));
    }
}
