//! The Search view's results, as VS Code 1.150.0 shows them: the renderers of folders, files and
//! matches of `searchResultsView.ts`, and the tree's commands of `searchView.ts` and
//! `searchActionsNav.ts` (`selectNextMatch`, `selectPreviousMatch`, `search.action.openResult`,
//! collapse and expand all, view as tree or list). Sizes from `media/searchview.css` and
//! `countBadge.css`: rows 22 px, indented 8 px a level after a 16 px twistie; a match's line
//! number 7 px in and 4 px before the text, at 0.9 of the font and 0.7 of the opacity; the count
//! badge at least 18 by 18 px, 5 px across, rounded 11 px, 12 px from the right.
//! MIT, Copyright (c) Microsoft Corporation.

#[cfg(test)]
mod tests {
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::search_view::run::tests::{found, setup, start, view};

    /// Searches for `hello` in the folder of [`setup`], and waits for the results.
    fn search_hello(cx: &mut VisualTestContext) {
        cx.simulate_input("hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    /// The file and the selection of the active editor, lines and columns from 1.
    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, Selection) {
        cx.update(|_, cx| {
            let shell = shell.read(cx);
            let doc = shell.active_doc().unwrap();
            let name = doc.path.as_ref().map_or_else(
                || doc.untitled.clone(),
                |path| path.file_name().unwrap().to_string_lossy().into_owned(),
            );
            let view = shell.active_view().unwrap();
            (name, view.read(cx).editor.selections()[0])
        })
    }

    fn selection(from: (usize, usize), to: (usize, usize)) -> Selection {
        Selection::new(Position::new(from.0, from.1), Position::new(to.0, to.1))
    }

    fn list_focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| {
            shell
                .read(cx)
                .search_view
                .read(cx)
                .list
                .focus
                .is_focused(window)
        })
    }

    #[gpui::test]
    fn the_list_shows_each_file_with_its_count_and_its_matches(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        let first = cx.debug_bounds("search-match-a.txt-0").unwrap();
        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
        assert_eq!(first.origin.y - a.origin.y, px(ROW_HEIGHT));
        assert_eq!(second.origin.y - first.origin.y, px(ROW_HEIGHT));
        // The matches are one level in.
        assert_eq!(first.origin.x - a.origin.x, px(INDENT));
        assert!(cx.debug_bounds("search-file-b.rs").is_some());
        assert!(cx.debug_bounds("search-match-notes.md-0").is_some());
        // No line numbers without `search.showLineNumbers`.
        assert!(cx.debug_bounds("search-line-number-a.txt-0").is_none());
    }

    #[gpui::test]
    fn line_numbers_show_with_the_setting(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                let mut search = shell.settings.search.clone();
                search.show_line_numbers = true;
                shell.search_view.update(cx, |view, cx| {
                    view.set_result_options(ResultOptions::new(&search), cx)
                });
            })
        });
        search_hello(cx);
        let number = cx.debug_bounds("search-line-number-a.txt-1").unwrap();
        let text = cx.debug_bounds("search-match-a.txt-1").unwrap();
        assert_eq!(number.origin.x - text.origin.x, px(LINE_NUMBER_LEFT));
    }

    #[gpui::test]
    fn a_click_on_a_match_opens_its_file_with_the_match_selected(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
        cx.simulate_click(second.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        // One click leaves the keyboard in the results; the editor is a preview.
        assert!(list_focused(&shell, cx));
        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
        assert!(preview);
        // Enter opens it for good, and the editor takes the keyboard.
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!list_focused(&shell, cx));
        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
        assert!(!preview);
    }

    #[gpui::test]
    fn a_click_on_a_file_hides_its_matches_and_shows_them_again(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        cx.simulate_click(a.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        cx.simulate_click(a.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
    }

    #[gpui::test]
    fn the_title_switches_to_a_tree_and_collapses_and_expands_all(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        assert!(cx.debug_bounds("search-folder-src").is_none());
        let tree = cx.debug_bounds("search-view-as-tree").unwrap();
        cx.simulate_click(tree.center(), Modifiers::none());
        cx.run_until_parked();
        let folder = cx.debug_bounds("search-folder-src").unwrap();
        let file = cx.debug_bounds("search-file-b.rs").unwrap();
        assert_eq!(file.origin.x - folder.origin.x, px(INDENT));
        assert!(cx.debug_bounds("search-view-as-list").is_some());
        let collapse = cx.debug_bounds("search-collapse-all").unwrap();
        cx.simulate_click(collapse.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-file-b.rs").is_none());
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        let expand = cx.debug_bounds("search-expand-all").unwrap();
        cx.simulate_click(expand.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-b.rs-0").is_some());
        assert!(cx.debug_bounds("search-collapse-all").is_some());
    }

    #[gpui::test]
    fn the_keyboard_goes_from_the_inputs_to_the_results_and_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        cx.simulate_keystrokes("ctrl-down");
        cx.run_until_parked();
        assert!(list_focused(&shell, cx));
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::File(path)) if path.ends_with("a.txt")));
        // Left hides the file's matches; Right shows them and then goes to the first.
        cx.simulate_keystrokes("left");
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        cx.simulate_keystrokes("right right");
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::Match(..))));
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        // Ctrl+Up from the first row goes back to the search input.
        run(&shell, "search.action.focusSearchList", cx);
        cx.simulate_keystrokes("home ctrl-up");
        let query = cx.update(|window, cx| {
            shell
                .read(cx)
                .search_view
                .read(cx)
                .query
                .read(cx)
                .is_focused(window)
        });
        assert!(query);
    }

    #[gpui::test]
    fn f4_goes_to_each_match_in_turn_and_round(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        cx.simulate_keystrokes("f4");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((1, 1), (1, 6)))
        );
        // The editor has the keyboard, and F4 still goes on.
        assert!(!list_focused(&shell, cx));
        cx.simulate_keystrokes("f4");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        cx.simulate_keystrokes("shift-f4 shift-f4");
        cx.run_until_parked();
        // Round from the first to the last: `notes.md`, then `src/b.rs`, in VS Code's order.
        let (name, _) = active(&shell, cx);
        assert_eq!(name, "b.rs");
    }

    #[gpui::test]
    fn f4_expands_the_file_of_the_next_match(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        run(&shell, "search.action.collapseSearchResults", cx);
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        run(&shell, "search.action.focusNextSearchResult", cx);
        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
        assert!(cx.debug_bounds("search-match-b.rs-0").is_none());
    }

    #[gpui::test]
    fn clear_empties_the_search_and_then_the_files(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_keystrokes("ctrl-shift-j ctrl-down");
        cx.simulate_input("src");
        cx.simulate_keystrokes("ctrl-up");
        search_hello(cx);
        assert_eq!(found(&shell, cx), (1, 1));
        let clear = cx.debug_bounds("search-clear").unwrap();
        cx.simulate_click(clear.center(), Modifiers::none());
        cx.run_until_parked();
        let texts = view(&shell, cx, |view, cx| {
            (view.query.read(cx).text(), view.includes.read(cx).text())
        });
        assert_eq!(texts, (String::new(), "src".to_owned()));
        assert!(cx.debug_bounds("search-file-b.rs").is_none());
        run(&shell, "search.action.clearSearchResults", cx);
        let includes = view(&shell, cx, |view, cx| view.includes.read(cx).text());
        assert_eq!(includes, "");
    }

    #[gpui::test]
    fn a_match_in_an_untitled_file_shows_its_editor(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        run(&shell, "workbench.action.files.newUntitledFile", cx);
        cx.simulate_input("say hello");
        run(&shell, "workbench.action.files.newUntitledFile", cx);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        search_hello(cx);
        let row = cx.debug_bounds("search-match-Untitled-1-0").unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("Untitled-1".to_owned(), selection((1, 5), (1, 10)))
        );
    }
}
