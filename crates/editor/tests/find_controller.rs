//! Ported from VS Code 1.150.0, `src/vs/editor/contrib/find/test/browser/find.test.ts`,
//! `findController.test.ts` and one test of
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation). The tests of the macOS
//! find clipboard and of the options kept per workspace are not here: neither exists yet.
//! `TestFindController` says the find input has the keyboard when the last start focused it;
//! here the test passes that to the action.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{
    AutoFindInSelection, Editor, EditorOptions, FindArgs, FindChange, FindFocus, FindStart,
    FindToggle, Seed,
};

fn editor(lines: &[&str]) -> Editor {
    editor_with(lines, EditorOptions::default())
}

fn editor_with(lines: &[&str], options: EditorOptions) -> Editor {
    Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options)
}

fn select(editor: &mut Editor, r: [usize; 4]) {
    editor.set_selections(&[selection(r)]);
}

fn selection(r: [usize; 4]) -> Selection {
    Selection::new(Position::new(r[0], r[1]), Position::new(r[2], r[3]))
}

fn array(r: Range) -> [usize; 4] {
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

fn selections(editor: &Editor) -> Vec<[usize; 4]> {
    editor
        .selections()
        .iter()
        .map(|s| array(s.range()))
        .collect()
}

fn search_string(editor: &Editor) -> &str {
    &editor.find_state().search_string
}

/// `controller.start` with no seed and no focus change.
fn start(editor: &mut Editor, update_search_scope: bool) {
    let start = FindStart {
        force_reveal_replace: false,
        seed: Seed::None,
        seed_from_non_empty_selection: false,
        update_search_scope,
        loop_search: true,
    };
    editor.start_find(start, FindChange::default());
}

// find.test.ts

#[test]
fn search_string_at_position() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    // The cursor is at the very top of the file, at the first ABC.
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    assert_eq!(at(&editor).as_deref(), Some("ABC"));
    // The cursor at the end of ABC.
    select(&mut editor, [1, 3, 1, 3]);
    assert_eq!(at(&editor).as_deref(), Some("ABC"));
    // The cursor in DEF.
    select(&mut editor, [1, 5, 1, 5]);
    assert_eq!(at(&editor).as_deref(), Some("DEF"));
}

#[test]
fn search_string_with_selection() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    select(&mut editor, [1, 1, 1, 2]);
    assert_eq!(at(&editor).as_deref(), Some("A"));
    select(&mut editor, [1, 2, 1, 4]);
    assert_eq!(at(&editor).as_deref(), Some("BC"));
    select(&mut editor, [1, 2, 1, 7]);
    assert_eq!(at(&editor).as_deref(), Some("BC DE"));
}

#[test]
fn search_string_with_multiline_selection() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    // The first line and its line break.
    select(&mut editor, [1, 1, 2, 1]);
    assert_eq!(at(&editor), None);
    // The first line and part of the second.
    select(&mut editor, [1, 1, 2, 4]);
    assert_eq!(at(&editor), None);
    // The end of the first line and part of the second.
    select(&mut editor, [1, 7, 2, 4]);
    assert_eq!(at(&editor), None);
}

// findController.test.ts

#[test]
fn issue_151311_find_with_args_respects_search_string() {
    for search in [None, Some(""), Some("explicit")] {
        let mut editor = editor(&["needle"]);
        select(&mut editor, [1, 1, 1, 7]);
        for _ in 0..3 {
            editor.start_find_with_args(FindArgs {
                search_string: search.map(str::to_owned),
                is_regex: Some(true),
                ..FindArgs::default()
            });
            assert_eq!(search_string(&editor), search.unwrap_or("needle"));
        }
    }
}

#[test]
fn issue_1857_f3_find_next_acts_like_find_under_cursor() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC"]);
    // Ctrl+F shows the find widget.
    editor.start_find_action();
    // Typing ABC.
    for typed in ["A", "AB", "ABC"] {
        let typed = FindChange {
            search_string: Some(typed.into()),
            ..FindChange::default()
        };
        editor.change_find(typed, true);
    }
    // The first ABC is selected.
    assert_eq!(selections(&editor), [[1, 1, 1, 4]]);
    // Escape closes the find widget, and the selection stays.
    editor.close_find();
    assert_eq!(selections(&editor), [[1, 1, 1, 4]]);

    // Delete it and type XYZ.
    editor.push_undo_stop();
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 4), "")]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "XYZ")]);
    editor.push_undo_stop();
    assert_eq!(editor.buffer().line(1), "XYZ");
    assert_eq!(selections(&editor), [[1, 4, 1, 4]]);

    // F3 finds the next ABC, not the XYZ under the cursor.
    let focus = editor.find_match_action(true, false);
    assert_eq!(search_string(&editor), "ABC");
    assert_eq!(focus, FindFocus::Keep);
}

#[test]
fn issue_3090_f3_loops_with_two_matches_on_one_line() {
    let mut editor = editor(&["import nls = require('vs/nls');"]);
    select(&mut editor, [1, 9, 1, 9]);
    editor.find_match_action(true, false);
    assert_eq!(selections(&editor), [[1, 26, 1, 29]]);
    editor.find_match_action(true, false);
    assert_eq!(selections(&editor), [[1, 8, 1, 11]]);
}

#[test]
fn issue_6149_selected_text_is_escaped_for_a_regex_search() {
    let mut editor = editor(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3  * 5)"]);
    select(&mut editor, [1, 9, 1, 13]);
    editor.toggle_find(FindToggle::Regex);
    editor.start_find_action();
    editor.find_match_action(true, true);
    assert_eq!(selections(&editor), [[2, 9, 2, 13]]);
    editor.find_match_action(true, true);
    assert_eq!(selections(&editor), [[1, 9, 1, 13]]);
}

#[test]
fn issue_41027_replace_keeps_the_search_string_while_the_find_input_has_focus() {
    let mut editor = editor(&["test"]);
    // Upstream toggles regex here, but its tests share a store of find options in which
    // issue #6149 left regex on: the toggle turns it off, and `tes.` is not escaped.
    editor.set_find_search_string("tes.");
    start(&mut editor, false);
    // The start focused the find input.
    editor.find_match_action(true, true);
    editor.start_find_replace_action(true);
    assert_eq!(search_string(&editor), "tes.");
}

fn close_on_result(close: bool) -> EditorOptions {
    let mut options = EditorOptions::default();
    options.find.close_on_result = close;
    options
}

#[test]
fn close_on_result_closes_the_find_widget_when_navigation_finds_a_match() {
    let mut editor = editor_with(&["ABC", "ABC", "XYZ"], close_on_result(true));
    assert_eq!(editor.start_find_action(), FindFocus::FindInput);
    assert!(editor.find_state().is_revealed);
    let abc = FindChange {
        search_string: Some("ABC".into()),
        ..FindChange::default()
    };
    editor.change_find(abc, true);
    assert_eq!(editor.find_match_action(true, true), FindFocus::Editor);
    assert!(!editor.find_state().is_revealed);
}

#[test]
fn close_on_result_keeps_the_find_widget_open_without_a_match() {
    let mut editor = editor_with(&["ABC", "DEF", "XYZ"], close_on_result(true));
    editor.start_find_action();
    assert!(editor.find_state().is_revealed);
    let none = FindChange {
        search_string: Some("NO_MATCH".into()),
        ..FindChange::default()
    };
    editor.change_find(none, true);
    editor.find_match_action(true, true);
    assert_eq!(editor.find_state().matches_count, 0);
    assert!(editor.find_state().is_revealed);
}

#[test]
fn close_on_result_off_keeps_the_find_widget_open_after_navigation() {
    let mut editor = editor_with(&["ABC", "ABC", "XYZ"], close_on_result(false));
    editor.start_find_action();
    assert!(editor.find_state().is_revealed);
    let abc = FindChange {
        search_string: Some("ABC".into()),
        ..FindChange::default()
    };
    editor.change_find(abc, true);
    editor.find_match_action(true, true);
    assert!(editor.find_state().is_revealed);
}

#[test]
fn issue_9043_closing_the_find_widget_clears_the_search_scope() {
    let mut editor = editor(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"]);
    start(&mut editor, false);
    assert_eq!(editor.find_state().search_scope, None);
    let scope = vec![Range::new(1, 1, 1, 5)];
    editor.change_find(
        FindChange {
            search_scope: Some(Some(scope.clone())),
            ..FindChange::default()
        },
        false,
    );
    assert_eq!(editor.find_state().search_scope, Some(scope));
    editor.close_find();
    assert_eq!(editor.find_state().search_scope, None);
}

#[test]
fn issue_18111_regex_replace_with_a_single_space() {
    let mut editor = editor(&["HRESULT OnAmbientPropertyChange(DISPID   dispid);"]);
    editor.start_find_action();
    let search = FindChange {
        search_string: Some(r"\b\s{3}\b".into()),
        replace_string: Some(" ".into()),
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(search, false);
    editor.find_next();
    assert_eq!(selections(&editor), [[1, 39, 1, 42]]);
    editor.replace_one();
    assert_eq!(
        editor.buffer().text(),
        "HRESULT OnAmbientPropertyChange(DISPID dispid);"
    );
}

#[test]
fn issue_24714_regex_with_caret_in_search_and_replace() {
    let mut editor = editor(&["", "line2", "line3"]);
    editor.start_find_action();
    let search = FindChange {
        search_string: Some("^".into()),
        replace_string: Some("x".into()),
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(search, false);
    editor.find_next();
    assert_eq!(selections(&editor), [[2, 1, 2, 1]]);
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "\nxline2\nline3");
}

#[test]
fn issue_38232_find_next_selection_with_regex() {
    let mut editor = editor(&["([funny]", "", "([funny]"]);
    let regex = FindChange {
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(regex, false);
    select(&mut editor, [1, 1, 1, 9]);
    // Ctrl+F3
    editor.selection_match_find_action(true);
    assert_eq!(selections(&editor), [[3, 1, 3, 9]]);
}

#[test]
fn issue_38232_find_next_selection_with_regex_and_the_find_widget_open() {
    let mut editor = editor(&["([funny]", "", "([funny]"]);
    editor.start_find_action();
    let regex = FindChange {
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(regex, false);
    select(&mut editor, [1, 1, 1, 9]);
    editor.selection_match_find_action(true);
    assert_eq!(selections(&editor), [[3, 1, 3, 9]]);
}

#[test]
fn issue_47400_find_with_selection_takes_several_lines() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC", "ABC"]);
    select(&mut editor, [1, 1, 1, 1]);
    editor.start_find_action();
    select(&mut editor, [1, 1, 2, 4]);
    editor.start_find_with_selection();
    let lines: Vec<&str> = search_string(&editor).split('\n').collect();
    assert_eq!(lines, ["ABC", "ABC"]);
    select(&mut editor, [3, 1, 3, 1]);
    editor.start_find_with_selection();
}

#[test]
fn issue_109756_find_with_selection_takes_the_word_at_the_cursor() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC", "ABC"]);
    select(&mut editor, [1, 2, 1, 2]);
    editor.start_find_with_selection();
    assert_eq!(search_string(&editor), "ABC");
}

fn auto_find_in_selection(auto: AutoFindInSelection) -> EditorOptions {
    let mut options = EditorOptions::default();
    options.find.auto_find_in_selection = auto;
    options
}

const VARS: &[&str] = &["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"];

#[test]
fn issue_27083_the_search_scope_follows_the_selection_when_the_widget_opens() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 1, 2, 1]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 1, 2, 1)])
    );
    editor.close_find();
    editor.set_selections(&[selection([1, 1, 2, 1]), selection([2, 1, 2, 5])]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 1, 2, 1), Range::new(2, 1, 2, 5)])
    );
}

#[test]
fn issue_58604_an_empty_selection_is_no_search_scope() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 2, 1, 2]);
    start(&mut editor, true);
    assert_eq!(editor.find_state().search_scope, None);
}

#[test]
fn issue_58604_a_selection_is_the_search_scope() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 2, 1, 3]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 2, 1, 3)])
    );
}

#[test]
fn issue_27083_find_in_selection_when_lines_are_selected() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Multiline));
    select(&mut editor, [1, 6, 2, 1]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 6, 2, 1)])
    );
}

// multicursor.test.ts

#[test]
fn issue_5400_select_all_occurrences_uses_the_find_regex() {
    let mut editor = editor(&["something", "someething", "someeething", "nothing"]);
    select(&mut editor, [1, 1, 1, 1]);
    let find = FindChange {
        search_string: Some("some+thing".into()),
        is_regex: Some(true),
        is_revealed: Some(true),
        ..FindChange::default()
    };
    editor.change_find(find, false);
    // The keyboard is in the find widget.
    editor.select_highlights(false);
    assert_eq!(
        selections(&editor),
        [[1, 1, 1, 10], [2, 1, 2, 11], [3, 1, 3, 12]]
    );
    assert_eq!(search_string(&editor), "some+thing");
}
