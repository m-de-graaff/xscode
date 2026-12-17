//! Typing and deleting. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`. Tests named after an issue have the
//! number of the upstream test.

mod common;

use buffer::{Edit, Eol, Range};
use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Editor, EditorOptions, Motion};

/// Runs `delete` until there is no text left, and compares the text after each time.
#[track_caller]
fn delete_all(mut editor: Editor, steps: &[&str]) {
    for expected in steps {
        editor.delete_left();
        assert_eq!(editor.buffer().text(), *expected);
    }
}

#[test]
fn typing_replaces_every_selection() {
    let mut editor = open(&["hello world", "hello world"]);
    editor.set_selections(&[sel(2, 7, 2, 12), sel(1, 7, 1, 12)]);
    editor.type_text("no");
    assert_lines(&editor, &["hello no", "hello no"]);
    assert_selections(&editor, &[cur(2, 9), cur(1, 9)]);
}

#[test]
fn issue_12950_an_emoji() {
    let mut editor = open(&["some lines", "just some text"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.type_text("😍");
    assert_lines(&editor, &["some lines", "😍just some text"]);
    assert_selections(&editor, &[cur(2, 2)]);
}

#[test]
fn all_cursors_delete_left() {
    let mut editor = open(&["var a = ()"]);
    editor.set_selections(&[cur(1, 4), cur(1, 10)]);
    editor.delete_left();
    assert_lines(&editor, &["va a = )"]);
    assert_selections(&editor, &[cur(1, 3), cur(1, 8)]);
}

#[test]
fn issue_1140_backspace_deletes_the_selection() {
    let mut editor = open(&["function baz() {", "  return 1;", "};"]);
    editor.set_selections(&[sel(3, 2, 1, 14)]);
    editor.delete_left();
    assert_lines(&editor, &["function baz(;"]);
    assert_selections(&editor, &[cur(1, 14)]);
}

#[test]
fn delete_right_takes_a_character_or_the_line_break() {
    let mut editor = open(&["a👶🏾", "b"]);
    editor.set_selections(&[cur(1, 2)]);
    editor.delete_right();
    assert_lines(&editor, &["a", "b"]);
    editor.delete_right();
    assert_lines(&editor, &["ab"]);
    editor.delete_right();
    editor.delete_right();
    assert_lines(&editor, &["a"]);
}

#[test]
fn issue_84897_backspace_takes_one_code_point() {
    for use_tab_stops in [true, false] {
        let options = EditorOptions {
            use_tab_stops,
            ..EditorOptions::default()
        };
        let mut editor = open_with(&["สวัสดี"], options);
        editor.set_selections(&[cur(1, 7)]);
        delete_all(editor, &["สวัสด", "สวัส", "สวั", "สว", "ส", ""]);
    }
}

#[test]
fn issue_99629_backspace_takes_an_emoji_with_its_modifiers() {
    let mut editor = open(&["👶🏾"]);
    editor.set_selections(&[cur(1, 99)]);
    delete_all(editor, &[""]);
    let mut editor = open(&["👨\u{200d}👩🏽\u{200d}👧\u{200d}👦"]);
    editor.set_selections(&[cur(1, 99)]);
    let steps = ["👨\u{200d}👩🏽\u{200d}👧", "👨\u{200d}👩🏽", "👨", ""];
    delete_all(editor, &steps);
}

#[test]
fn overlapping_edits_keep_the_first_cursor() {
    let mut editor = open(&["        x"]);
    editor.set_selections(&[cur(1, 7), cur(1, 9)]);
    editor.delete_left();
    assert_lines(&editor, &["      x"]);
    assert_selections(&editor, &[cur(1, 5)]);
}

#[test]
fn issue_9675_composing_is_one_undo_step() {
    let mut editor = open(&[""]);
    editor.type_text("ｓ");
    for (text, replace) in [
        ("せ", 1),
        ("せｎ", 1),
        ("せん", 2),
        ("せんｓ", 2),
        ("せんせ", 3),
    ] {
        editor.compose(text, (replace, 0), 0);
    }
    editor.compose("せんせい", (3, 0), 0);
    editor.compose("せんせい", (4, 0), 0);
    assert_lines(&editor, &["せんせい"]);
    assert_selections(&editor, &[cur(1, 5)]);
    editor.undo();
    assert_lines(&editor, &[""]);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn composing_replaces_the_selection_and_can_place_the_cursor_inside() {
    let mut editor = open(&["one two"]);
    editor.set_selections(&[sel(1, 5, 1, 8)]);
    editor.compose("ni", (0, 0), 1);
    assert_lines(&editor, &["one ni"]);
    assert_selections(&editor, &[cur(1, 6)]);
    editor.compose("に", (1, 1), 0);
    assert_lines(&editor, &["one に"]);
}

#[test]
fn an_outside_edit_moves_the_cursor_with_its_text() {
    let mut editor = open(&["    \tMy First Line\t ", "\tMy Second Line"]);
    editor.set_selections(&[cur(1, 8)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 8), "")]);
    assert_lines(&editor, &[" First Line\t ", "\tMy Second Line"]);
    assert_selections(&editor, &[cur(1, 1)]);
    editor.set_selections(&[sel(2, 5, 2, 11)]);
    editor.edit(&[
        Edit::new(Range::new(1, 1, 1, 1), "\n"),
        Edit::new(Range::new(2, 1, 2, 2), ""),
    ]);
    assert_selections(&editor, &[sel(3, 4, 3, 10)]);
}

#[test]
fn issue_15761_redo_moves_the_cursor() {
    let mut editor = open(&["hello"]);
    editor.set_selections(&[cur(1, 4)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "*")]);
    assert_selections(&editor, &[cur(1, 5)]);
    editor.undo();
    assert_selections(&editor, &[cur(1, 4)]);
    editor.redo();
    assert_selections(&editor, &[cur(1, 5)]);
}

#[test]
fn issue_42783_undo_of_an_outside_edit_keeps_the_cursor() {
    let mut editor = open(&["ab"]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 3), "")]);
    assert_selections(&editor, &[cur(1, 1)]);
    editor.undo();
    assert_selections(&editor, &[cur(1, 1)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 2), "")]);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn issue_46208_undo_and_redo_restore_plain_cursors() {
    let mut editor = open(&[""]);
    editor.type_text("Hello world ");
    editor.move_cursors(Motion::Left, false);
    editor.move_cursors(Motion::Right, false);
    editor.edit(&[Edit::new(Range::new(1, 12, 1, 13), "")]);
    assert_selections(&editor, &[cur(1, 12)]);
    for (text, column) in [
        ("Hello world ", 13),
        ("Hello world", 12),
        ("Hello", 6),
        ("", 1),
    ] {
        editor.undo();
        assert_lines(&editor, &[text]);
        assert_selections(&editor, &[cur(1, column)]);
    }
    for (text, column) in [
        ("Hello", 6),
        ("Hello world", 12),
        ("Hello world ", 13),
        ("Hello world", 12),
    ] {
        editor.redo();
        assert_lines(&editor, &[text]);
        assert_selections(&editor, &[cur(1, column)]);
    }
}

#[test]
fn issue_23539_the_line_ending_can_be_undone() {
    let mut editor = open(&["Hello", "world"]);
    editor.set_selections(&[cur(2, 2)]);
    editor.set_eol(Eol::CrLf);
    assert_eq!(editor.buffer().text(), "Hello\r\nworld");
    assert_selections(&editor, &[cur(2, 2)]);
    editor.undo();
    assert_eq!(editor.buffer().text(), "Hello\nworld");
}
