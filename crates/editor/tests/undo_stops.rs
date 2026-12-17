//! Where undo stops. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! the suite "Undo stops" in `src/vs/editor/test/browser/controller/cursor.test.ts`, and
//! `src/vs/editor/contrib/cursorUndo/test/browser/cursorUndo.test.ts`.

mod common;

use buffer::{Eol, Selection};
use common::{assert_lines, assert_selections, cur, open};
use editor::{Editor, Motion};

/// A second kind of edit, the line after it and the column of the cursor.
type Case = (fn(&mut Editor), &'static str, usize);

#[track_caller]
fn check(editor: &Editor, line: &str, cursor: Selection) {
    assert_eq!(editor.buffer().line(cursor.head.line), line);
    assert_selections(editor, &[cursor]);
}

#[test]
fn between_typing_and_deleting() {
    let cases: [Case; 2] = [
        (Editor::delete_left, "A fir line", 6),
        (Editor::delete_right, "A firstine", 8),
    ];
    for (delete, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(1, 3)]);
        editor.type_text("first");
        check(&editor, "A first line", cur(1, 8));
        delete(&mut editor);
        delete(&mut editor);
        check(&editor, text, cur(1, column));
        editor.undo();
        check(&editor, "A first line", cur(1, 8));
        editor.undo();
        check(&editor, "A  line", cur(1, 3));
    }
}

#[test]
fn between_deleting_left_and_typing_or_deleting_right() {
    let cases: [Case; 2] = [
        (|editor| editor.type_text("Second"), "Second line", 7),
        (|editor| (0..5).for_each(|_| editor.delete_right()), "", 1),
    ];
    for (edit, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(2, 8)]);
        (0..7).for_each(|_| editor.delete_left());
        check(&editor, " line", cur(2, 1));
        edit(&mut editor);
        check(&editor, text, cur(2, column));
        editor.undo();
        check(&editor, " line", cur(2, 1));
        editor.undo();
        check(&editor, "Another line", cur(2, 8));
    }
}

#[test]
fn between_deleting_right_and_typing_or_deleting_left() {
    let cases: [Case; 2] = [
        (|editor| editor.type_text("text"), "Another text", 13),
        (|editor| (0..6).for_each(|_| editor.delete_left()), "An", 3),
    ];
    for (edit, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(2, 9)]);
        (0..4).for_each(|_| editor.delete_right());
        check(&editor, "Another ", cur(2, 9));
        edit(&mut editor);
        check(&editor, text, cur(2, column));
        editor.undo();
        check(&editor, "Another ", cur(2, 9));
        editor.undo();
        check(&editor, "Another line", cur(2, 9));
    }
}

#[test]
fn before_every_word() {
    let mut editor = open(&["A  line"]);
    editor.set_selections(&[cur(1, 3)]);
    editor.type_text("first and interesting");
    check(&editor, "A first and interesting line", cur(1, 24));
    for (text, column) in [
        ("A first and line", 12),
        ("A first line", 8),
        ("A  line", 3),
    ] {
        editor.undo();
        check(&editor, text, cur(1, column));
    }
}

#[test]
fn several_spaces_are_a_step_and_one_space_is_not() {
    for (typed, steps) in [
        ("ab  cd", vec!["ab  ", "ab", ""]),
        ("ab cd", vec!["ab", ""]),
    ] {
        let mut editor = open(&[""]);
        editor.type_text(typed);
        for expected in steps {
            editor.undo();
            assert_lines(&editor, &[expected]);
        }
    }
}

#[test]
fn a_new_line_ending_belongs_to_the_typing_before_it() {
    let mut editor = open(&["A  line", "Another line"]);
    editor.set_selections(&[cur(1, 3)]);
    editor.type_text("first");
    editor.set_eol(Eol::CrLf);
    assert_eq!(editor.buffer().text(), "A first line\r\nAnother line");
    assert_selections(&editor, &[cur(1, 8)]);
    editor.undo();
    assert_eq!(editor.buffer().text(), "A  line\nAnother line");
    assert_selections(&editor, &[cur(1, 3)]);
}

#[test]
fn issue_93585_undo_with_cursors_in_reverse_order() {
    let mut editor = open(&["hello world", "hello world"]);
    editor.set_selections(&[common::sel(2, 7, 2, 12), common::sel(1, 7, 1, 12)]);
    editor.type_text("no");
    editor.undo();
    assert_lines(&editor, &["hello world", "hello world"]);
}

#[test]
fn issue_82535_cursor_undo_stops_at_an_edit() {
    let mut editor = open(&[""]);
    editor.type_text("hello");
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 6)]);
    editor.move_cursors(Motion::Left, false);
    editor.delete_right();
    check(&editor, "hell", cur(1, 5));
    editor.move_cursors(Motion::Left, false);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 5)]);
}
