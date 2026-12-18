//! The pickers of the status bar's end of line and indentation items. Follow VS Code 1.150.0's
//! `ChangeEOLAction` and `showIndentationPicker` in
//! `src/vs/workbench/browser/parts/editor/editorStatus.ts`, and `ChangeIndentationSizeAction` in
//! `src/vs/editor/contrib/indentation/browser/indentation.ts` (MIT, Copyright (c) Microsoft
//! Corporation). Converting the indentation of the file and trimming trailing whitespace are not
//! here yet.

use buffer::Eol;
use gpui::{Context, Window};

use crate::editor_view::Reveal;
use crate::quick_access::Purpose;
use crate::quick_pick::QuickItem;
use crate::shell::Shell;

/// The rows of the indentation picker, in order.
pub const INDENTATION_ACTIONS: [&str; 4] = [
    "Indent Using Spaces",
    "Indent Using Tabs",
    "Change Tab Display Size",
    "Detect Indentation from Content",
];

/// The rows of the tab size picker: 1 to 8, with what each is to this text.
pub fn tab_size_items(configured: usize, current: usize) -> Vec<QuickItem> {
    (1..=8)
        .map(|size| {
            let item = QuickItem::new(size.to_string());
            match (size == configured, size == current) {
                (true, true) => item.with_description("Configured Tab Size"),
                (true, false) => item.with_description("Default Tab Size"),
                (false, true) => item.with_description("Current Tab Size"),
                (false, false) => item,
            }
        })
        .collect()
}

impl Shell {
    /// `workbench.action.editor.changeEOL`: LF or CRLF, the text's own first.
    pub fn change_eol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = &self.document else {
            return;
        };
        let active = match doc.view.read(cx).editor.buffer().eol() {
            Eol::Lf => 0,
            Eol::CrLf => 1,
        };
        let items = vec![QuickItem::new("LF"), QuickItem::new("CRLF")];
        let pick = self.open_quick_pick(
            "Select End of Line Sequence",
            items,
            Purpose::Eol,
            window,
            cx,
        );
        pick.update(cx, |pick, _| pick.set_active_item(active));
    }

    /// `changeEditorIndentation`: what to change about the indentation.
    pub fn change_indentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.is_none() {
            return;
        }
        let items = INDENTATION_ACTIONS
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let item = QuickItem::new(*label);
                if index == 0 {
                    item.with_separator("change view")
                } else {
                    item
                }
            })
            .collect();
        self.open_quick_pick("Select Action", items, Purpose::Indentation, window, cx);
    }

    /// A tab size for this text; with `insert_spaces`, also spaces or tabs.
    fn pick_tab_size(
        &mut self,
        insert_spaces: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = &self.document else {
            return;
        };
        let editor = &doc.view.read(cx).editor;
        let (configured, current) = (editor.settings().tab_size, editor.options().tab_size);
        let pick = self.open_quick_pick(
            "Select Tab Size for Current File",
            tab_size_items(configured, current),
            Purpose::TabSize(insert_spaces),
            window,
            cx,
        );
        pick.update(cx, |pick, _| pick.set_active_item(current.clamp(1, 8) - 1));
    }

    /// A row of a status bar picker was chosen.
    pub(crate) fn status_pick_accepted(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let purpose = match input.purpose {
            Purpose::Eol => Purpose::Eol,
            Purpose::Indentation => Purpose::Indentation,
            Purpose::TabSize(spaces) => Purpose::TabSize(spaces),
            _ => return,
        };
        self.close_quick_pick(false, window, cx);
        let Some(doc) = &self.document else {
            return;
        };
        let view = doc.view.clone();
        match purpose {
            Purpose::Eol => {
                let eol = if index == 0 { Eol::Lf } else { Eol::CrLf };
                view.update(cx, |view, cx| {
                    view.editor.push_undo_stop();
                    view.editor.set_eol(eol);
                    view.editor.push_undo_stop();
                    view.changed(Reveal::Nothing, cx);
                });
            }
            Purpose::Indentation => match index {
                0 => self.pick_tab_size(Some(true), window, cx),
                1 => self.pick_tab_size(Some(false), window, cx),
                2 => self.pick_tab_size(None, window, cx),
                _ => view.update(cx, |view, cx| {
                    view.editor.detect_indentation();
                    view.changed(Reveal::Nothing, cx);
                }),
            },
            Purpose::TabSize(insert_spaces) => view.update(cx, |view, cx| {
                view.editor.set_indentation(index + 1, insert_spaces);
                view.changed(Reveal::Nothing, cx);
            }),
            Purpose::GoToLine(_) => {}
        }
        // As VS Code, the keyboard goes to the editor, unless another pick has it.
        if self.quick_input.is_none() {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use super::*;
    use crate::keymap;

    #[test]
    fn the_tab_sizes_say_which_is_configured_and_which_is_in_use() {
        let items = tab_size_items(4, 2);
        assert_eq!(items.len(), 8);
        assert_eq!(items[1].description.as_deref(), Some("Current Tab Size"));
        assert_eq!(items[3].description.as_deref(), Some("Default Tab Size"));
        assert_eq!(items[0].description, None);
        let items = tab_size_items(4, 4);
        assert_eq!(items[3].description.as_deref(), Some("Configured Tab Size"));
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

    fn status(shell: &Entity<Shell>, name: &str, cx: &mut VisualTestContext) -> String {
        shell.update(cx, |shell, cx| {
            shell
                .status_items(cx)
                .into_iter()
                .find(|item| item.name == name)
                .map(|item| item.text)
                .unwrap_or_default()
        })
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"));
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_eol_item_picks_lf_or_crlf(cx: &mut TestAppContext) {
        let (shell, cx) = start("one\r\ntwo", cx);
        assert_eq!(status(&shell, "status-eol", cx), "CRLF");
        click("status-eol", cx);
        // The text's own is the one with the keyboard.
        let active = shell.read_with(cx, |shell, cx| {
            shell
                .quick_input
                .as_ref()
                .unwrap()
                .pick
                .read(cx)
                .active_item()
        });
        assert_eq!(active, Some(1));
        cx.simulate_keystrokes("up enter");
        cx.run_until_parked();
        assert_eq!(status(&shell, "status-eol", cx), "LF");
        let text = shell.read_with(cx, |shell, cx| {
            shell
                .document
                .as_ref()
                .unwrap()
                .view
                .read(cx)
                .editor
                .buffer()
                .text()
        });
        assert_eq!(text, "one\ntwo");
        // One step undoes it.
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(status(&shell, "status-eol", cx), "CRLF");
    }

    #[gpui::test]
    fn the_indentation_item_sets_spaces_and_a_size(cx: &mut TestAppContext) {
        let (shell, cx) = start("a\n    b", cx);
        assert_eq!(status(&shell, "status-indentation", cx), "Spaces: 4");
        click("status-indentation", cx);
        assert!(cx.debug_bounds("quick-input-row-3").is_some());
        // Indent Using Tabs, then a size of 2.
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        let active = shell.read_with(cx, |shell, cx| {
            shell
                .quick_input
                .as_ref()
                .unwrap()
                .pick
                .read(cx)
                .active_item()
        });
        assert_eq!(active, Some(3), "the size in use");
        cx.simulate_input("2");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(status(&shell, "status-indentation", cx), "Tab Size: 2");
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        // Detect Indentation from Content brings the spaces back.
        click("status-indentation", cx);
        cx.simulate_input("detect");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(status(&shell, "status-indentation", cx), "Spaces: 4");
    }
}
