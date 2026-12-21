//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts` and `searchWidget.ts`
//! (`src/vs/workbench/contrib/search/browser/`, MIT, Copyright (c) Microsoft Corporation), and
//! the commands that open it: `workbench.view.search`, `workbench.action.findInFiles`
//! (Ctrl+Shift+F) and `workbench.action.replaceInFiles` (Ctrl+Shift+H). Sizes from
//! `media/searchview.css`: the widget 2 px from the left and 12 px from the right with 6 px above
//! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
//! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].

// The view shows the results from the results tree on; until then they are only tested.
#[allow(dead_code)]
pub mod results;

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
    use state::StateStore;

    use super::*;
    use crate::keymap;

    fn start(
        cx: &mut TestAppContext,
        store: Option<Rc<StateStore>>,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn shown(name: &'static str, cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds(name).is_some()
    }

    /// The search input's text, and whether the search input and the replace input have the
    /// keyboard.
    fn inputs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool, bool) {
        cx.update(|window, cx| {
            let view = shell.read(cx).search_view.read(cx);
            (
                view.query.read(cx).text(),
                view.query.read(cx).is_focused(window),
                view.replace.read(cx).is_focused(window),
            )
        })
    }

    /// A new file with `text` typed in it.
    fn type_file(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        run(shell, "workbench.action.files.newUntitledFile", cx);
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_search_item_is_below_the_explorer_item(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        let search = cx.debug_bounds("activity-search").unwrap();
        assert_eq!(search.origin.y, px(35.0 + 48.0));
        assert_eq!(search.size, size(px(48.0), px(48.0)));
        assert!(!shown("activity-search-indicator", cx));
    }

    #[gpui::test]
    fn the_search_item_shows_the_search_view_and_hides_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        assert!(shown("activity-search-indicator", cx));
        assert!(!shown("activity-explorer-indicator", cx));
        assert!(inputs(&shell, cx).1);
        click("activity-search", cx);
        assert!(!shown("side-bar", cx));
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        // The Explorer item switches back without hiding the side bar.
        click("activity-explorer", cx);
        assert!(shown("side-bar", cx));
        assert!(!shown("search-view", cx));
        assert!(shown("activity-explorer-indicator", cx));
    }

    #[gpui::test]
    fn ctrl_shift_f_puts_the_selected_text_in_the_search_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza = 1;", cx);
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(!shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), ("let pizza = 1;".into(), true, false));
        // Again from the Search view, it keeps what is there.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "let pizza = 1;");
    }

    #[gpui::test]
    fn the_word_at_the_cursor_only_with_seed_with_nearest_word(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza", cx);
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "");
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.settings.search.seed_with_nearest_word = true
            })
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "pizza");
        // Replace in Files takes only a selection.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| view.set_query("", cx))
            })
        });
        run(&shell, "workbench.action.replaceInFiles", cx);
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
    }

    #[gpui::test]
    fn ctrl_shift_h_shows_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "foo bar", cx);
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert!(shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
        // With text from the editor, the replace input takes the keyboard.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx), ("foo bar".into(), false, true));
        // Find in Files hides it again.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn a_regular_expression_gets_the_text_escaped(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "a.b(c)", cx);
        cx.simulate_keystrokes("shift-home");
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, _| view.is_regex = true)
            })
        });
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, r"a\.b\(c\)");
    }

    #[gpui::test]
    fn the_button_at_the_left_shows_and_hides_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        let button = cx.debug_bounds("search-toggle-replace").unwrap();
        let input = cx.debug_bounds("search-input").unwrap();
        assert_eq!(button.size.width, px(16.0));
        assert_eq!(input.origin.x - button.origin.x, px(18.0));
        click("search-toggle-replace", cx);
        let replace = cx.debug_bounds("search-replace-input").unwrap();
        assert_eq!(replace.origin.y, input.origin.y + px(26.0 + 6.0));
        click("search-toggle-replace", cx);
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn ctrl_b_and_ctrl_0_bring_back_the_search_view(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(!shown("side-bar", cx));
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(inputs(&shell, cx).1);
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        cx.simulate_keystrokes("ctrl-0");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        cx.simulate_keystrokes("ctrl-shift-e");
        cx.run_until_parked();
        assert!(!shown("search-view", cx));
    }

    #[gpui::test]
    fn the_search_view_shows_again_after_a_restart(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, window) = start(cx, Some(store.clone()));
        run(&shell, "workbench.view.search", window);
        assert_eq!(
            store.load_layout().unwrap().side_bar_view,
            SideBarView::Search
        );
        let (_shell, window) = start(cx, Some(store));
        assert!(shown("search-view", window));
    }
}
