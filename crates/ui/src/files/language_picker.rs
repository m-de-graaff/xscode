//! The status bar's language item (Ctrl+K M): the language of the open text. Follows VS Code
//! 1.150.0's `ChangeLanguageAction` in `src/vs/workbench/browser/parts/editor/editorStatus.ts`
//! (MIT, Copyright (c) Microsoft Corporation). Configuring file associations and language
//! settings from it is not here yet.

use gpui::{Context, Window};
use syntax::Language;

use super::language_id;
use crate::quick_access::Purpose;
use crate::quick_pick::QuickItem;
use crate::shell::Shell;

const AUTO_DETECT: &str = "Auto Detect";

/// The rows: Auto Detect for text that is not empty, then the languages by name, the one in use
/// said so. Returns their ids too: `None` for Auto Detect.
pub fn language_items(current: &str, empty: bool) -> (Vec<QuickItem>, Vec<Option<&'static str>>) {
    let mut languages: Vec<(&'static str, &'static str)> = syntax::languages().collect();
    languages.sort_by_key(|(_, name)| name.to_lowercase());
    let current_name = syntax::language_name(current);
    let mut items: Vec<QuickItem> = languages
        .iter()
        .enumerate()
        .map(|(index, (id, name))| {
            let description = if *name == current_name {
                format!("({id}) - Configured Language")
            } else {
                format!("({id})")
            };
            let item = QuickItem::new(*name).with_description(description);
            if index == 0 {
                item.with_separator("languages (identifier)")
            } else {
                item
            }
        })
        .collect();
    let mut ids: Vec<Option<&'static str>> = languages.iter().map(|(id, _)| Some(*id)).collect();
    if !empty {
        items.insert(0, QuickItem::new(AUTO_DETECT));
        ids.insert(0, None);
    }
    (items, ids)
}

impl Shell {
    /// `workbench.action.editor.changeLanguageMode`.
    pub fn change_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.active_text_doc() else {
            return;
        };
        let empty = doc.view.read(cx).editor.buffer().len_bytes() == 0;
        let (items, ids) = language_items(doc.language_id, empty);
        let pick = self.open_quick_pick(
            "Select Language Mode",
            items,
            Purpose::Language(ids),
            window,
            cx,
        );
        pick.update(cx, |pick, cx| pick.set_match_description(true, cx));
    }

    /// A language was chosen, or Auto Detect: the language of the name and first line.
    pub(crate) fn language_pick_accepted(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Purpose::Language(ids)) = self.quick_input.as_ref().map(|input| &input.purpose)
        else {
            return;
        };
        let Some(chosen) = ids.get(index).copied() else {
            return;
        };
        self.close_quick_pick(false, window, cx);
        if let Some(doc) = self.active_doc_mut() {
            let id = chosen.unwrap_or_else(|| {
                language_id(doc.path.as_deref(), doc.view.read(cx).editor.buffer())
            });
            doc.language_id = id;
            for view in doc.views() {
                view.update(cx, |view, cx| view.set_language(Language::for_id(id), cx));
            }
        }
        self.focus_editor(window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use super::*;

    #[test]
    fn languages_are_sorted_by_name_and_the_one_in_use_says_so() {
        let (items, ids) = language_items("rust", false);
        assert_eq!(items[0].label, "Auto Detect");
        assert_eq!(ids[0], None);
        assert_eq!(
            items[1].separator.as_deref(),
            Some("languages (identifier)")
        );
        let names: Vec<&str> = items[1..].iter().map(|item| item.label.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|name| name.to_lowercase());
        assert_eq!(names, sorted);
        let rust = items.iter().find(|item| item.label == "Rust").unwrap();
        assert_eq!(
            rust.description.as_deref(),
            Some("(rust) - Configured Language")
        );
        let (items, _) = language_items("rust", true);
        assert_ne!(items[0].label, "Auto Detect");
    }

    fn start<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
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

    fn language(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, Option<Language>) {
        shell.update(cx, |shell, cx| {
            let label = shell
                .status_items(cx)
                .into_iter()
                .find(|item| item.name == "status-language")
                .map(|item| item.text)
                .unwrap_or_default();
            let doc = shell.active_doc().unwrap();
            (label, doc.view.read(cx).editor.language())
        })
    }

    #[gpui::test]
    fn ctrl_k_m_sets_the_language(cx: &mut TestAppContext) {
        let (shell, cx) = start("fn main() {}", cx);
        assert_eq!(language(&shell, cx), ("Plain Text".into(), None));
        cx.simulate_keystrokes("ctrl-k m");
        cx.run_until_parked();
        // By the id in the description, too.
        cx.simulate_input("(rust)");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(language(&shell, cx), ("Rust".into(), Some(Language::Rust)));
        // Auto Detect: a file without a name is plain text.
        let bounds = cx.debug_bounds("status-language").unwrap();
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(language(&shell, cx), ("Plain Text".into(), None));
    }
}
