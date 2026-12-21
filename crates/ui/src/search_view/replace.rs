//! Replacing what the Search view found, as VS Code 1.150.0 does: a match, a file's matches, a
//! folder's or all of them (`searchActionsRemoveReplace.ts`, `replaceService.ts` and
//! `searchView.replaceAll`), and dismissing results (`search.action.remove`). A file open in an
//! editor takes the replacements as one edit, which its editor undoes, and is saved, as
//! `ReplaceService.replace` saves each file it changed; any other file is read, changed and
//! written in its own encoding and line endings. Undo with the results focused takes the last
//! replacement back in all its files, if none changed since, as VS Code's workspace undo.
//! A match whose text is no longer there is left as it is.
//! MIT, Copyright (c) Microsoft Corporation.

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::search_view::run::tests::{found, press_alt, setup, start, view};

    fn search(text: &str, cx: &mut VisualTestContext) {
        cx.simulate_input(text);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn replace_with(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_search_replace(text, cx)));
        cx.run_until_parked();
    }

    /// The results take the keyboard on a row.
    fn focus_row(shell: &Entity<Shell>, key: RowKey, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.list.focused = Some(key);
                    window.focus(&view.list.focus, cx);
                    cx.notify();
                });
            })
        });
        cx.run_until_parked();
    }

    fn match_key(
        shell: &Entity<Shell>,
        name: &str,
        at: usize,
        cx: &mut VisualTestContext,
    ) -> RowKey {
        view(shell, cx, |view, _| {
            let file = view
                .results
                .files()
                .iter()
                .find(|file| file.path.ends_with(name))
                .unwrap();
            RowKey::Match(file.path.clone(), file.matches[at].id)
        })
    }

    #[test]
    fn the_messages_are_vs_codes() {
        assert_eq!(
            replace_all_confirmation(4, 3, "bye"),
            "Replace 4 occurrences across 3 files with 'bye'?"
        );
        assert_eq!(
            replace_all_confirmation(1, 1, ""),
            "Replace 1 occurrence across 1 file?"
        );
        let long = (0..12)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(replace_all_confirmation(2, 1, &long).ends_with("9\n...'?"));
        assert_eq!(
            after_replace_all_message(4, 3, "bye"),
            "Replaced 4 occurrences across 3 files with 'bye'."
        );
        assert_eq!(
            after_replace_all_message(1, 2, ""),
            "Replaced 1 occurrence across 2 files."
        );
    }

    #[gpui::test]
    fn replacing_a_match_changes_only_it_in_its_file(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        let second = match_key(&shell, "a.txt", 1, cx);
        focus_row(&shell, second, cx);
        cx.simulate_keystrokes("ctrl-shift-1");
        cx.run_until_parked();
        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
        assert_eq!(a, "hello world\nbye again\n");
        assert_eq!(found(&shell, cx), (3, 3));
        // The keyboard is on the next match; the replacement goes in the history.
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::Match(path, _)) if path.ends_with("notes.md")));
        let history = view(&shell, cx, |view, _| view.replace_history.items().to_vec());
        assert_eq!(history, ["bye"]);
    }

    #[gpui::test]
    fn replace_all_asks_first_then_changes_every_file(cx: &mut TestAppContext) {
        let setup = setup();
        fs::write(setup.project.path().join("crlf.txt"), "hello\r\nhello\r\n").unwrap();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        let button = cx.debug_bounds("search-replace-all").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
        assert_eq!(read("a.txt"), "bye world\nbye again\n");
        assert_eq!(read("src/b.rs"), "fn bye() {}\n");
        assert_eq!(read("notes.md"), "bye\n");
        // The line endings stay.
        assert_eq!(read("crlf.txt"), "bye\r\nbye\r\n");
        assert_eq!(found(&shell, cx), (0, 0));
        let message = view(&shell, cx, |view, _| view.replace_message.clone());
        assert_eq!(
            message.as_deref(),
            Some("Replaced 6 occurrences across 4 files with 'bye'.")
        );
    }

    #[gpui::test]
    fn cancelling_replace_all_changes_nothing(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        run(&shell, "search.action.replaceAll", cx);
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
        assert_eq!(a, "hello world\nhello again\n");
        assert_eq!(found(&shell, cx), (3, 4));
    }

    #[gpui::test]
    fn a_regular_expression_replaces_with_its_groups(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        press_alt("alt-r", cx);
        search("(h|H)ello", cx);
        replace_with(&shell, "$1i", cx);
        let notes = match_key(&shell, "notes.md", 0, cx);
        focus_row(&shell, notes, cx);
        run(&shell, "search.action.replace", cx);
        let notes = fs::read_to_string(setup.project.path().join("notes.md")).unwrap();
        assert_eq!(notes, "Hi\n");
    }

    #[gpui::test]
    fn an_open_file_takes_the_replacement_as_one_edit_and_is_saved(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        let path = setup.project.path().join("a.txt");
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_file_selecting(path.clone(), None, true, false, false, window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        focus_row(&shell, RowKey::File(path.clone()), cx);
        cx.simulate_keystrokes("ctrl-shift-1");
        cx.run_until_parked();
        let text = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let view = shell.read(cx).active_view().unwrap();
                view.read(cx).editor.buffer().text()
            })
        };
        assert_eq!(text(cx), "bye world\nbye again\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "bye world\nbye again\n");
        // One undo in the editor takes both back.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_active_editor(window, cx)));
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(text(cx), "hello world\nhello again\n");
    }

    #[gpui::test]
    fn undo_in_the_results_takes_the_last_replacement_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        run(&shell, "search.action.replaceAll", cx);
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| window.focus(&view.list.focus, cx));
            })
        });
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
        assert_eq!(read("a.txt"), "hello world\nhello again\n");
        assert_eq!(read("notes.md"), "Hello\n");
    }

    #[gpui::test]
    fn a_match_that_changed_since_the_search_stays(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let a = setup.project.path().join("a.txt");
        fs::write(&a, "jello world\nhello again\n").unwrap();
        replace_with(&shell, "bye", cx);
        focus_row(&shell, RowKey::File(a.clone()), cx);
        run(&shell, "search.action.replaceAllInFile", cx);
        assert_eq!(fs::read_to_string(&a).unwrap(), "jello world\nbye again\n");
        // The match that was not replaced is still a result.
        let left = view(&shell, cx, |view, _| {
            view.results.file(&a).map(|file| file.count())
        });
        assert_eq!(left, Some(1));
    }

    #[gpui::test]
    fn delete_dismisses_a_result_and_the_next_takes_the_keyboard(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let first = match_key(&shell, "a.txt", 0, cx);
        let second = match_key(&shell, "a.txt", 1, cx);
        focus_row(&shell, first, cx);
        cx.simulate_keystrokes("delete");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (3, 3));
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert_eq!(focused, Some(second));
        // A file goes with all its matches; nothing changes on disk.
        let notes = setup.project.path().join("notes.md");
        focus_row(&shell, RowKey::File(notes.clone()), cx);
        let dismiss = cx.debug_bounds("search-dismiss-notes.md").unwrap();
        cx.simulate_click(dismiss.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (2, 2));
        assert_eq!(fs::read_to_string(notes).unwrap(), "Hello\n");
    }

    #[gpui::test]
    fn the_row_actions_replace_only_while_the_replace_input_shows(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let notes = setup.project.path().join("notes.md");
        focus_row(&shell, RowKey::File(notes.clone()), cx);
        assert!(cx.debug_bounds("search-replace-notes.md").is_none());
        replace_with(&shell, "bye", cx);
        let button = cx.debug_bounds("search-replace-notes.md").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(notes).unwrap(), "bye\n");
    }
}
