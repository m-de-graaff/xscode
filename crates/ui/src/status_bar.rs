//! The status bar's items, as VS Code 1.150.0 has them for a text editor
//! (`workbench/browser/parts/editor/editorStatus.ts`): on the right the cursor and selection, the
//! indentation, the encoding, the line endings and the language, each a click away from changing;
//! on the left what the keys wait for (`abstractKeybindingService.ts`) and why a save without
//! asking failed, until a save works. Sizes from `statusbarpart.css`, without Modern UI: 2 px in
//! from the window's sides, items as high as the bar with 3 px beside them and 5 px inside, square,
//! in 12 px text; an item with a color of its own touches its neighbours and has 8 px inside. The
//! bar's border, when the theme sets one, is a line along its top.

use buffer::Eol;
use editor::Editor;
use gpui::{AnyElement, App, Context, IntoElement, SharedString, div, prelude::*, px, rgba, svg};

use crate::colors::Colors;
use crate::keymap;
use crate::layout::Rect;
use crate::shell::Shell;

const PADDING_SIDE: f32 = 2.0;
const ITEM_MARGIN: f32 = 3.0;
const ITEM_PADDING: f32 = 5.0;
/// Inside an item with a color of its own, which has no margin.
const COLORED_ITEM_PADDING: f32 = 8.0;
const BORDER: f32 = 1.0;
const FONT_SIZE: f32 = 12.0;
/// A codicon's size: `font: 16px codicon`.
const ICON_SIZE: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    /// Its name in the element tree.
    pub name: &'static str,
    pub side: Side,
    pub text: String,
    /// An icon in place of the text, as VS Code's `$(bell)`.
    pub icon: Option<&'static str>,
    /// What shows under the mouse.
    pub tooltip: Option<String>,
    /// The command a click runs.
    pub command: Option<&'static str>,
    /// VS Code's `statusBarItem.errorBackground`.
    pub error: bool,
}

/// The column the status bar shows: tabs to the next tab stop, every other character one
/// (`cursorColumns.ts` `toStatusbarColumn`).
pub fn status_column(line: &str, column: usize, tab_size: usize) -> usize {
    let tab_size = tab_size.max(1);
    let mut result = 0;
    for c in line.chars().take(column.saturating_sub(1)) {
        result = if c == '\t' {
            (result / tab_size + 1) * tab_size
        } else {
            result + 1
        };
    }
    result + 1
}

/// `Ln 3, Col 7 (12 selected)`, or `2 selections (5 characters selected)`.
pub fn selection_label(editor: &Editor) -> String {
    let buffer = editor.buffer();
    let selections = editor.selections();
    let selected: usize = selections
        .iter()
        .map(|selection| {
            let range = selection.range();
            buffer.offset_at(range.end) - buffer.offset_at(range.start)
        })
        .sum();
    if let [only] = selections.as_slice() {
        let head = only.head;
        let column = status_column(
            &buffer.line(head.line),
            head.column,
            editor.options().tab_size,
        );
        let position = format!("Ln {}, Col {column}", head.line);
        return if selected > 0 {
            format!("{position} ({selected} selected)")
        } else {
            position
        };
    }
    if selected > 0 {
        format!(
            "{} selections ({selected} characters selected)",
            selections.len()
        )
    } else {
        format!("{} selections", selections.len())
    }
}

/// `Spaces: 4`, `Spaces: 2 (Tab Size: 4)` or `Tab Size: 4`.
pub fn indentation_label(insert_spaces: bool, tab_size: usize, indent_size: usize) -> String {
    if !insert_spaces {
        format!("Tab Size: {tab_size}")
    } else if tab_size == indent_size {
        format!("Spaces: {indent_size}")
    } else {
        format!("Spaces: {indent_size} (Tab Size: {tab_size})")
    }
}

pub fn eol_label(eol: Eol) -> &'static str {
    match eol {
        Eol::Lf => "LF",
        Eol::CrLf => "CRLF",
    }
}

impl Shell {
    /// The items, left ones first, each side in the order they are shown. The notifications' bell
    /// is the first on the left or the last on the right (`notificationsStatus.ts`).
    pub fn status_items(&self, cx: &App) -> Vec<StatusItem> {
        let mut items = self.editor_status_items(cx);
        if let Some(bell) = self
            .notifications
            .read(cx)
            .bell(self.settings.workbench.notifications_position)
        {
            match bell.side {
                Side::Left => items.insert(0, bell),
                Side::Right => items.push(bell),
            }
        }
        items
    }

    fn editor_status_items(&self, cx: &App) -> Vec<StatusItem> {
        let item = |name, side, text: String| StatusItem {
            name,
            side,
            text,
            icon: None,
            tooltip: None,
            command: None,
            error: false,
        };
        let mut items = Vec::new();
        if let Some(failure) = self.active_doc().and_then(|doc| doc.save_failure()) {
            items.push(StatusItem {
                command: Some("workbench.action.files.save"),
                error: true,
                ..item("status-save-error", Side::Left, failure.to_owned())
            });
        }
        if let Some(message) = keymap::status_message(cx) {
            items.push(item("status-message", Side::Left, message.to_owned()));
        }
        let (Some(doc), Some(view)) = (self.active_doc(), self.active_view()) else {
            return items;
        };
        let editor = &view.read(cx).editor;
        let options = editor.options();
        items.extend([
            StatusItem {
                command: Some("workbench.action.gotoLine"),
                ..item("status-selection", Side::Right, selection_label(editor))
            },
            StatusItem {
                command: Some("changeEditorIndentation"),
                ..item(
                    "status-indentation",
                    Side::Right,
                    indentation_label(
                        options.insert_spaces,
                        options.tab_size,
                        editor.indent_size(),
                    ),
                )
            },
            StatusItem {
                command: Some("workbench.action.editor.changeEncoding"),
                ..item("status-encoding", Side::Right, doc.encoding().label_short())
            },
            StatusItem {
                command: Some("workbench.action.editor.changeEOL"),
                ..item(
                    "status-eol",
                    Side::Right,
                    eol_label(editor.buffer().eol()).to_owned(),
                )
            },
            StatusItem {
                command: Some("workbench.action.editor.changeLanguageMode"),
                ..item(
                    "status-language",
                    Side::Right,
                    syntax::language_name(doc.language_id).to_owned(),
                )
            },
        ]);
        items
    }

    /// The status bar at `bounds`.
    pub fn render_status_bar(
        &self,
        bounds: Rect,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let items = self.status_items(cx);
        let side = |side: Side, cx: &mut Context<Self>| {
            let elements: Vec<AnyElement> = items
                .iter()
                .filter(|item| item.side == side)
                .map(|item| status_item(item, colors, cx))
                .collect();
            div().h_full().flex().flex_row().children(elements)
        };
        let border = (colors.status_bar_border & 0xff != 0).then(|| {
            div()
                .debug_selector(|| "status-bar-border".into())
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(BORDER))
                .bg(rgba(colors.status_bar_border))
        });
        let left = side(Side::Left, cx);
        let right = side(Side::Right, cx);
        div()
            .debug_selector(|| "status-bar".into())
            .absolute()
            .left(px(bounds.x))
            .top(px(bounds.y))
            .w(px(bounds.width))
            .h(px(bounds.height))
            .px(px(PADDING_SIDE))
            .flex()
            .flex_row()
            .justify_between()
            .bg(rgba(colors.status_bar_bg))
            .text_color(rgba(colors.status_bar_fg))
            .text_size(px(FONT_SIZE))
            .child(left)
            .child(right)
            .children(border)
    }
}

fn status_item(item: &StatusItem, colors: &Colors, cx: &mut Context<Shell>) -> AnyElement {
    let name = item.name;
    let (margin, padding) = if item.error {
        (0.0, COLORED_ITEM_PADDING)
    } else {
        (ITEM_MARGIN, ITEM_PADDING)
    };
    let (bg, fg) = if item.error {
        (colors.status_item_error_bg, colors.status_item_error_fg)
    } else {
        (0, colors.status_bar_fg)
    };
    let hover_bg = colors.status_item_hover_bg;
    let hover_fg = if item.error {
        colors.status_item_error_fg
    } else {
        colors.status_item_hover_fg
    };
    let command = item.command;
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .h_full()
        .mx(px(margin))
        .px(px(padding))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .bg(rgba(bg))
        .text_color(rgba(fg))
        .when(command.is_some(), |element| {
            element.hover(move |style| style.bg(rgba(hover_bg)).text_color(rgba(hover_fg)))
        })
        .map(|element| match item.icon {
            Some(icon) => element.child(
                svg()
                    .data(icon.as_bytes())
                    .size(px(ICON_SIZE))
                    .text_color(rgba(fg)),
            ),
            None => element.child(SharedString::from(item.text.clone())),
        })
        .when_some(command, |element, command| {
            element.on_click(cx.listener(move |shell, _, window, cx| {
                shell.run(command, window, cx);
            }))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use editor::EditorOptions;
    use gpui::{Entity, TestAppContext, VisualTestContext, size};

    use super::*;

    #[test]
    fn the_column_counts_tabs_to_their_stop() {
        assert_eq!(status_column("abc", 1, 4), 1);
        assert_eq!(status_column("abc", 4, 4), 4);
        assert_eq!(status_column("\tx", 2, 4), 5);
        assert_eq!(status_column("a\tx", 3, 4), 5);
        // Every character is one, wide or not.
        assert_eq!(status_column("日本", 3, 4), 3);
    }

    #[test]
    fn indentation_is_labeled_as_vs_code() {
        assert_eq!(indentation_label(true, 4, 4), "Spaces: 4");
        assert_eq!(indentation_label(true, 4, 2), "Spaces: 2 (Tab Size: 4)");
        assert_eq!(indentation_label(false, 4, 4), "Tab Size: 4");
    }

    fn editor(text: &str, eol: Eol) -> Editor {
        Editor::new(
            buffer::TextBuffer::exact(text, eol),
            EditorOptions::default(),
        )
    }

    #[test]
    fn the_selection_is_labeled_as_vs_code() {
        let mut editor = editor("one\r\ntwo", Eol::CrLf);
        assert_eq!(selection_label(&editor), "Ln 1, Col 1");
        let selection =
            buffer::Selection::new(buffer::Position::new(1, 2), buffer::Position::new(2, 2));
        editor.set_selections(&[selection]);
        // The line break counts as two.
        assert_eq!(selection_label(&editor), "Ln 2, Col 2 (5 selected)");
        let cursor = buffer::Selection::cursor(buffer::Position::new(1, 1));
        editor.set_selections(&[selection, cursor]);
        assert_eq!(
            selection_label(&editor),
            "2 selections (5 characters selected)"
        );
        let other = buffer::Selection::cursor(buffer::Position::new(2, 1));
        editor.set_selections(&[cursor, other]);
        assert_eq!(selection_label(&editor), "2 selections");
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

    fn texts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
        shell.update(cx, |shell, cx| {
            shell
                .status_items(cx)
                .into_iter()
                // The notifications' bell has tests of its own (`notifications/center.rs`).
                .filter(|item| item.name != "status-notifications")
                .map(|item| item.text)
                .collect()
        })
    }

    #[gpui::test]
    fn the_status_bar_shows_the_editors_state(cx: &mut TestAppContext) {
        let (shell, cx) = start("a\tb", cx);
        assert_eq!(
            texts(&shell, cx),
            ["Ln 1, Col 1", "Spaces: 4", "UTF-8", "CRLF", "Plain Text"]
        );
        cx.simulate_keystrokes("end");
        cx.run_until_parked();
        assert_eq!(texts(&shell, cx)[0], "Ln 1, Col 6");
        // The last item, the notifications' bell, 3 px inside its edge, 2 px from the window's;
        // the language 3 px before it, with its own 3 px.
        let bell = cx.debug_bounds("status-notifications").unwrap();
        assert_eq!(bell.origin.x + bell.size.width, px(1200.0 - 2.0 - 3.0));
        let language = cx.debug_bounds("status-language").unwrap();
        assert_eq!(
            language.origin.x + language.size.width,
            bell.origin.x - px(3.0 + 3.0)
        );
        let bar = cx.debug_bounds("status-bar").unwrap();
        assert_eq!(bar.size.height, px(22.0));
        assert_eq!(language.size.height, bar.size.height);
    }

    #[gpui::test]
    fn the_status_bar_says_what_a_chord_waits_for(cx: &mut TestAppContext) {
        let (shell, cx) = start("", cx);
        cx.simulate_keystrokes("ctrl-k");
        cx.run_until_parked();
        assert_eq!(
            texts(&shell, cx)[0],
            "(Ctrl+K) was pressed. Waiting for second key of chord..."
        );
        assert!(cx.debug_bounds("status-message").is_some());
    }
}
