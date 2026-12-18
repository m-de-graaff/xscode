//! Moving cursors in wrapped lines. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft
//! Corporation): `src/vs/editor/test/browser/controller/cursor.test.ts`, and #26393 of
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts`. Not ported: #140195,
//! which needs injected text.

mod common;

use buffer::{Edit, Eol, Position, Range};
use common::{assert_selections, cur, open, sel};
use editor::{Editor, Motion, ViewPosition, WrapOptions, WrappingIndent};

fn wrapped(lines: &[&str], column: usize, indent: WrappingIndent) -> Editor {
    let mut editor = open(lines);
    let options = WrapOptions {
        indent,
        ..WrapOptions::new(column)
    };
    assert!(editor.set_wrap(Some(options)));
    editor
}

fn view_head(editor: &Editor) -> (usize, usize) {
    let ViewPosition { row, column } = editor.view_heads()[0];
    (row, column)
}

#[test]
fn issue_144041_cursor_up_down_works() {
    let mut editor = wrapped(
        &["Word1 Word2 Word3 Word4", "Word5 Word6 Word7 Word8"],
        20,
        WrappingIndent::Indent,
    );
    editor.set_selections(&[cur(1, 1)]);
    let mut positions = vec![view_head(&editor)];
    for motion in [Motion::Down; 4].into_iter().chain([Motion::Up; 4]) {
        editor.move_cursors(motion, false);
        positions.push(view_head(&editor));
    }
    assert_eq!(
        positions,
        [
            (1, 1),
            (2, 5),
            (3, 1),
            (4, 5),
            (4, 10),
            (3, 1),
            (2, 5),
            (1, 1),
            (1, 1)
        ]
    );
}

#[test]
fn issue_36740_no_extra_step_at_the_wrapping_point() {
    let mut editor = wrapped(
        &["Lorem ipsum dolor sit amet consectetur adipiscing elit"],
        16,
        WrappingIndent::Same,
    );
    editor.set_selections(&[cur(1, 7)]);
    for column in 8..=14 {
        editor.move_cursors(Motion::Right, false);
        assert_selections(&editor, &[cur(1, column)]);
    }
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 13)]);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 12)]);
}

#[test]
fn issue_110376_multiple_selections_with_wordwrap() {
    let mut editor = wrapped(
        &["just a sentence. just a sentence. just a sentence."],
        25,
        WrappingIndent::Same,
    );
    let selections = [sel(1, 1, 1, 16), sel(1, 18, 1, 33), sel(1, 35, 1, 50)];
    editor.set_selections(&selections);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 1), cur(1, 18), cur(1, 35)]);
    editor.set_selections(&selections);
    editor.move_cursors(Motion::Right, false);
    assert_selections(&editor, &[cur(1, 16), cur(1, 33), cur(1, 50)]);
}

#[test]
fn issue_98320_multi_cursor_select_right_stays_in_sync() {
    let mut editor = wrapped(
        &[
            "lorem_ipsum-1993x11x13",
            "dolor_sit_amet-1998x04x27",
            "consectetur-2007x10x08",
            "adipiscing-2012x07x27",
            "elit-2015x02x27",
        ],
        16,
        WrappingIndent::Same,
    );
    let starts = [(1, 13), (2, 16), (3, 13), (4, 12), (5, 6)];
    let cursors: Vec<_> = starts
        .iter()
        .map(|&(line, column)| cur(line, column))
        .collect();
    editor.set_selections(&cursors);
    for step in 1..=4 {
        editor.move_cursors(Motion::Right, true);
        let expected: Vec<_> = starts
            .iter()
            .map(|&(line, column)| sel(line, column, line, column + step))
            .collect();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_41573_delete_across_multiple_lines_shrinks_the_selection() {
    let mut editor = wrapped(
        &[
            "Authorization: 'Bearer pHKRfCTFSnGxs6akKlb9ddIXcca0sIUSZJutPHYqz7vEeHdMTMh0SGN0IGU3a0n59DXjTLRsj5EJ2u33qLNIFi9fk5XF8pK39PndLYUZhPt4QvHGLScgSkK0L4gwzkzMloTQPpKhqiikiIOvyNNSpd2o8j29NnOmdTUOKi9DVt74PD2ohKxyOrWZ6oZprTkb3eKajcpnS0LABKfaw2rmv4',",
        ],
        100,
        WrappingIndent::Same,
    );
    editor.set_selections(&[sel(1, 43, 1, 147)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 43), "")]);
    assert_selections(&editor, &[sel(1, 1, 1, 105)]);
}

#[test]
fn issue_112301_sticky_tab_stops_and_word_wrap() {
    let mut editor = wrapped(
        &[
            "function hello() {",
            "        console.log(`this is a long console message`)",
            "}",
        ],
        32,
        WrappingIndent::Same,
    );
    editor.set_selections(&[cur(2, 31)]);
    for column in [32, 33, 34] {
        editor.move_cursors(Motion::Right, false);
        assert_selections(&editor, &[cur(2, column)]);
    }
    for column in [33, 32, 31] {
        editor.move_cursors(Motion::Left, false);
        assert_selections(&editor, &[cur(2, column)]);
    }
}

// The tests below are this editor's own.

#[test]
fn end_goes_to_the_end_of_the_row_then_of_the_line() {
    let mut editor = wrapped(&["aaaa bbbb cccc dddd"], 10, WrappingIndent::None);
    // Rows: "aaaa bbbb " | "cccc dddd".
    editor.set_selections(&[cur(1, 2)]);
    editor.move_cursors(Motion::LineEnd, false);
    assert_selections(&editor, &[cur(1, 11)]);
    assert_eq!(view_head(&editor), (1, 11));
    editor.move_cursors(Motion::LineEnd, false);
    assert_selections(&editor, &[cur(1, 20)]);
    assert_eq!(view_head(&editor), (2, 10));
}

#[test]
fn home_goes_to_the_start_of_the_row_then_of_the_line() {
    let mut editor = wrapped(&["  aaaa bbbb cccc dddd"], 12, WrappingIndent::Same);
    // Rows: "  aaaa bbbb " | "  cccc dddd", the second indented by 2.
    editor.set_selections(&[cur(1, 18)]);
    assert_eq!(view_head(&editor), (2, 8));
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 13)]);
    assert_eq!(view_head(&editor), (2, 3));
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 3)]);
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn down_from_a_row_end_stays_at_row_ends() {
    let mut editor = wrapped(&["aaaa bbbb cccc dddd eeee ffff"], 10, WrappingIndent::None);
    editor.set_selections(&[cur(1, 1)]);
    editor.move_cursors(Motion::LineEnd, false);
    assert_eq!(view_head(&editor), (1, 11));
    editor.move_cursors(Motion::Down, false);
    assert_eq!(view_head(&editor), (2, 11));
    assert_selections(&editor, &[cur(1, 21)]);
    editor.move_cursors(Motion::Down, false);
    assert_eq!(view_head(&editor), (3, 10));
}

#[test]
fn edits_wrap_the_changed_lines_again() {
    let mut editor = wrapped(
        &["short", "aaaa bbbb cccc", "end"],
        10,
        WrappingIndent::None,
    );
    assert_eq!(editor.view_row_count(), 4);
    editor.edit(&[Edit::new(Range::new(1, 6, 1, 6), " and now long enough")]);
    // "short and " | "now long " | "enough".
    assert_eq!(editor.view_row_count(), 6);
    editor.push_undo_stop();
    editor.edit(&[Edit::new(Range::new(1, 1, 2, 15), "x")]);
    assert_eq!(editor.view_row_count(), 2);
    editor.undo();
    assert_eq!(editor.view_row_count(), 6);
    assert_eq!(editor.first_view_row(3), 6);
    assert_eq!(
        editor.to_model(ViewPosition { row: 6, column: 1 }),
        Position::new(3, 1)
    );
}

#[test]
fn without_wrap_rows_are_lines() {
    let mut editor = open(&["a very long line that would wrap", "b"]);
    assert!(!editor.wrapping());
    assert_eq!(editor.view_row_count(), 2);
    assert!(!editor.set_wrap(None));
    assert!(editor.set_wrap(Some(WrapOptions::new(5))));
    assert!(editor.view_row_count() > 2);
    assert!(editor.set_wrap(None));
    assert_eq!(editor.view_row_count(), 2);
}

/// Cursors are added a line above or below, not a row.
#[test]
fn issue_26393_multiple_cursors_and_word_wrap() {
    let mut editor = wrapped(
        &[&"a".repeat(20), &"a".repeat(20)],
        10,
        WrappingIndent::Same,
    );
    editor.add_cursors(true);
    let rows: Vec<usize> = editor.view_heads().iter().map(|head| head.row).collect();
    assert_eq!(rows, [1, 3]);
    // VS Code's (4, 1) is past the end of the text: the end of line 2.
    editor.set_selections(&[cur(4, 1)]);
    editor.add_cursors(false);
    let rows: Vec<usize> = editor.view_heads().iter().map(|head| head.row).collect();
    assert_eq!(rows, [4, 2]);
}

#[test]
fn a_wrapped_row_knows_where_its_line_is_drawn_from() {
    let editor = wrapped(&["aaaa bbbbbbbb"], 10, WrappingIndent::None);
    let starts: Vec<_> = (1..=2)
        .map(|row| editor.view_row(row).start_visible)
        .collect();
    assert_eq!(starts, [0, 5]);
}

#[test]
fn undoing_edits_and_a_new_line_ending_together_wraps_again() {
    let mut editor = wrapped(&["aaaa bbbbbbbb", "end"], 10, WrappingIndent::None);
    assert_eq!(editor.view_row_count(), 3);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "x\ny\nz\n")]);
    // The new line ending joins the step of the edit.
    editor.set_eol(Eol::CrLf);
    assert_eq!(editor.view_row_count(), 6);
    editor.undo();
    assert_eq!(editor.view_row_count(), 3);
    assert_eq!(editor.view_row(2).start_column, 6);
    editor.redo();
    assert_eq!(editor.view_row_count(), 6);
}

/// With measured widths, a short ASCII line can be too wide for its row too.
#[test]
fn measured_widths_wrap_short_ascii_lines() {
    let mut editor = open(&["mmmm mmmm"]);
    let measure = |c: char| if c == 'm' { 2.0 } else { 1.0 };
    let options = WrapOptions {
        widths: Some(editor::CharWidths {
            key: "test".into(),
            measure: std::rc::Rc::new(measure),
        }),
        ..WrapOptions::new(10)
    };
    editor.set_wrap(Some(options));
    assert_eq!(editor.view_row_count(), 2);
}
