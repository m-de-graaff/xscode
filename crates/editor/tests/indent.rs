//! Enter, Tab, Shift+Tab and Backspace in indentation. Ported from VS Code 1.150.0 (MIT,
//! Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Editor, EditorOptions, Motion};

fn with_tabs() -> EditorOptions {
    EditorOptions {
        insert_spaces: false,
        ..EditorOptions::default()
    }
}

/// Puts the cursor at a place and runs a command.
fn at(editor: &mut Editor, line: usize, column: usize, command: fn(&mut Editor)) {
    editor.set_selections(&[cur(line, column)]);
    command(editor);
}

fn enter(editor: &mut Editor) {
    editor.type_text("\n");
}

#[test]
fn enter_keeps_the_indentation_in_spaces_or_tabs() {
    let mut editor = open(&["    \tMy First Line\t ", "1"]);
    at(&mut editor, 1, 21, enter);
    assert_lines(&editor, &["    \tMy First Line\t ", "        ", "1"]);
    // Issue #148256.
    let mut editor = open(&["  \t"]);
    at(&mut editor, 1, 4, enter);
    assert_lines(&editor, &["  \t", "    "]);
    let mut editor = open_with(&["  \t"], with_tabs());
    at(&mut editor, 1, 4, enter);
    assert_lines(&editor, &["  \t", "\t"]);
}

#[test]
fn tab_goes_to_the_next_tab_stop() {
    for (column, expected) in [
        (1, "             My Second Line123"),
        (2, "M            y Second Line123"),
        (3, "My            Second Line123"),
        (4, "My           Second Line123"),
        (5, "My S         econd Line123"),
        (13, "My Second Li ne123"),
        (14, "My Second Lin             e123"),
    ] {
        let options = EditorOptions {
            tab_size: 13,
            ..EditorOptions::default()
        };
        let mut editor = open_with(&["My Second Line123"], options);
        at(&mut editor, 1, column, Editor::tab);
        assert_lines(&editor, &[expected]);
        editor.undo();
        assert_lines(&editor, &["My Second Line123"]);
    }
}

#[test]
fn issue_3463_tab_between_tabs() {
    let mut editor = open(&["\t\tx: 3"]);
    at(&mut editor, 1, 2, Editor::tab);
    assert_lines(&editor, &["\t    \tx: 3"]);
}

#[test]
fn issue_4312_tab_replaces_a_part_of_a_line() {
    let mut editor = open_with(&["var foo = 123;       // a comment"], with_tabs());
    editor.set_selections(&[sel(1, 15, 1, 22)]);
    editor.tab();
    assert_lines(&editor, &["var foo = 123;\t// a comment"]);
}

#[test]
fn issue_443_tab_indents_a_whole_selected_line() {
    let mut editor = open_with(&["Hello world!", "another line"], with_tabs());
    editor.set_selections(&[sel(1, 1, 1, 13)]);
    editor.tab();
    assert_lines(&editor, &["\tHello world!", "another line"]);
    assert_selections(&editor, &[sel(1, 1, 1, 14)]);
}

#[test]
fn issue_16657_tab_on_an_empty_line() {
    let mut editor = open_with(&["function baz() {", ""], with_tabs());
    at(&mut editor, 2, 1, Editor::tab);
    assert_lines(&editor, &["function baz() {", "\t"]);
    assert_selections(&editor, &[cur(2, 2)]);
}

#[test]
fn tab_and_shift_tab_over_several_lines() {
    let mut editor = open(&["a {", "  b", "", "}", "c"]);
    editor.set_selections(&[sel(5, 1, 1, 2)]);
    editor.tab();
    assert_lines(&editor, &["    a {", "    b", "", "    }", "c"]);
    assert_selections(&editor, &[sel(5, 1, 1, 6)]);
    editor.outdent();
    assert_lines(&editor, &["a {", "b", "", "}", "c"]);
}

#[test]
fn shift_tab_goes_back_to_a_tab_stop() {
    // Issues #16815 and #18293.
    for (text, column, expected, after) in [
        ("     function baz() {", 6, "    function baz() {", 5),
        ("      ", 7, "    ", 5),
        ("    x", 6, "x", 2),
        ("x", 2, "x", 2),
    ] {
        let mut editor = open(&[text]);
        at(&mut editor, 1, column, Editor::outdent);
        assert_lines(&editor, &[expected]);
        assert_selections(&editor, &[cur(1, after)]);
    }
}

#[test]
fn without_tab_stops() {
    let options = EditorOptions {
        use_tab_stops: false,
        ..EditorOptions::default()
    };
    // Issue #95591.
    let mut editor = open_with(&["        ", "  \tx", "        a"], options);
    at(&mut editor, 1, 9, Editor::outdent);
    assert_selections(&editor, &[cur(1, 5)]);
    at(&mut editor, 2, 5, Editor::outdent);
    at(&mut editor, 3, 9, Editor::delete_left);
    assert_lines(&editor, &["    ", "x", "       a"]);
    editor.set_selections(&[sel(2, 1, 3, 1)]);
    editor.tab();
    assert_lines(&editor, &["    ", "    x", "       a"]);
}

#[test]
fn backspace_goes_back_to_a_tab_stop() {
    let mut editor = open(&[" \t \t     x", "        a    ", "    "]);
    let line = |editor: &Editor, line| editor.buffer().line(line).into_owned();
    at(&mut editor, 2, 14, Editor::delete_left);
    assert_eq!(line(&editor, 2), "        a   ");
    at(&mut editor, 2, 9, Editor::delete_left);
    assert_eq!(line(&editor, 2), "    a   ");
    editor.delete_left();
    assert_eq!(line(&editor, 2), "a   ");
    editor.undo();
    assert_eq!(line(&editor, 2), "        a   ");
    at(&mut editor, 1, 1, Editor::delete_left);
    assert_eq!(line(&editor, 1), " \t \t     x");
    editor.set_selections(&[cur(1, 10)]);
    for expected in [" \t \t    x", " \t \tx", " \tx", "x"] {
        editor.delete_left();
        assert_eq!(line(&editor, 1), expected);
    }
    at(&mut editor, 3, 5, Editor::delete_left);
    assert_eq!(line(&editor, 3), "");
    editor.delete_left();
    assert_lines(&editor, &["x", "        a   "]);
    editor.set_selections(&[sel(2, 3, 2, 4)]);
    editor.delete_left();
    assert_eq!(line(&editor, 2), "       a   ");
}

#[test]
fn auto_whitespace_stays_when_the_setting_is_off() {
    let options = EditorOptions {
        trim_auto_whitespace: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["    some  line abc  "], options);
    at(&mut editor, 1, 21, enter);
    enter(&mut editor);
    assert_lines(&editor, &["    some  line abc  ", "    ", "    "]);
}

#[test]
fn only_whitespace_that_enter_added_is_removed() {
    let mut editor = open(&["    "]);
    at(&mut editor, 1, 5, enter);
    assert_lines(&editor, &["    ", "    "]);
    enter(&mut editor);
    assert_lines(&editor, &["    ", "", "    "]);
}

#[test]
fn whitespace_from_tab_is_removed_too() {
    let mut editor = open(&["    if (a) {", "        ", "", "", "    }"]);
    at(&mut editor, 3, 1, Editor::tab);
    assert_lines(&editor, &["    if (a) {", "        ", "    ", "", "    }"]);
    at(&mut editor, 4, 1, Editor::tab);
    assert_lines(&editor, &["    if (a) {", "        ", "", "    ", "    }"]);
    editor.set_selections(&[cur(5, 6)]);
    editor.type_text("something");
    assert_lines(
        &editor,
        &["    if (a) {", "        ", "", "", "    }something"],
    );
}

#[test]
fn auto_whitespace_after_enter_tab_and_enter() {
    let text = "    some  line abc  ";
    let mut editor = open(&[text]);
    at(&mut editor, 1, 21, enter);
    assert_lines(&editor, &[text, "    "]);
    enter(&mut editor);
    assert_lines(&editor, &[text, "", "    "]);
    editor.tab();
    assert_lines(&editor, &[text, "", "        "]);
    enter(&mut editor);
    assert_lines(&editor, &[text, "", "", "        "]);
    at(&mut editor, 1, 5, enter);
    assert_lines(&editor, &["    ", text, "", "", ""]);
    editor.set_selections(&[sel(2, 5, 3, 1)]);
    enter(&mut editor);
    assert_lines(&editor, &["    ", "    ", "    ", "", ""]);
}

/// Bug 9121 and PR #5423: what the text is after each step, and back.
#[test]
fn undo_and_redo_after_enter_and_tab() {
    let options = EditorOptions {
        trim_auto_whitespace: false,
        ..with_tabs()
    };
    let mut editor = open_with(&[""], options);
    let text = |editor: &Editor| editor.buffer().text();
    enter(&mut editor);
    assert_eq!(text(&editor), "\n");
    editor.tab();
    assert_eq!(text(&editor), "\n\t");
    enter(&mut editor);
    assert_eq!(text(&editor), "\n\t\n\t");
    editor.type_text("x");
    editor.move_cursors(Motion::Left, false);
    for expected in ["\n\t\nx", "\n\tx", "\nx", "x"] {
        editor.delete_left();
        assert_eq!(text(&editor), expected);
    }
    for expected in ["\nx", "\n\t\nx", "\n\t\n\tx"] {
        editor.undo();
        assert_eq!(text(&editor), expected);
    }
    for expected in ["\n\t\nx", "\nx", "x"] {
        editor.redo();
        assert_eq!(text(&editor), expected);
    }
}
