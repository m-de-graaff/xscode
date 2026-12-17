//! Moving cursors. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`. Columns count chars here, so positions
//! behind an emoji are one lower.

mod common;

use common::{assert_selections, cur, open, sel};
use editor::{Editor, Motion};

const LINE1: &str = "    \tMy First Line\t ";
const LINE2: &str = "\tMy Second Line";
const LINE3: &str = "    Third Line🐶";

fn start() -> Editor {
    open(&[LINE1, LINE2, LINE3, "", "1"])
}

/// The cursor at a place, moved once.
#[track_caller]
fn check(from: buffer::Selection, motion: Motion, select: bool, expected: buffer::Selection) {
    let mut editor = start();
    editor.set_selections(&[from]);
    editor.move_cursors(motion, select);
    assert_selections(&editor, &[expected]);
}

#[test]
fn a_new_editor_has_one_cursor_at_the_start() {
    assert_selections(&start(), &[cur(1, 1)]);
}

#[test]
fn places_outside_the_text_are_clamped() {
    let mut editor = start();
    for (at, expected) in [
        (cur(1, 25), cur(1, 21)),
        (cur(4, 20), cur(4, 1)),
        (cur(5, 20), cur(5, 2)),
        (cur(99, 1), cur(5, 2)),
    ] {
        editor.set_selections(&[at]);
        assert_selections(&editor, &[expected]);
    }
}

#[test]
fn left() {
    check(cur(1, 1), Motion::Left, false, cur(1, 1));
    check(cur(1, 3), Motion::Left, false, cur(1, 2));
    check(cur(3, 16), Motion::Left, false, cur(3, 15));
    check(cur(2, 1), Motion::Left, false, cur(1, 21));
    check(cur(2, 1), Motion::Left, true, sel(2, 1, 1, 21));
    check(sel(1, 3, 2, 4), Motion::Left, false, cur(1, 3));
}

#[test]
fn right() {
    check(cur(5, 2), Motion::Right, false, cur(5, 2));
    check(cur(1, 3), Motion::Right, false, cur(1, 4));
    check(cur(3, 15), Motion::Right, false, cur(3, 16));
    check(cur(1, 21), Motion::Right, false, cur(2, 1));
    check(cur(1, 21), Motion::Right, true, sel(1, 21, 2, 1));
    check(sel(2, 4, 1, 3), Motion::Right, false, cur(2, 4));
}

/// Makes the same motion again and again, and compares the cursor after each.
#[track_caller]
fn steps(editor: &mut Editor, motion: Motion, select: bool, expected: &[buffer::Selection]) {
    for expected in expected {
        editor.move_cursors(motion, select);
        assert_selections(editor, &[*expected]);
    }
}

#[test]
fn down() {
    let down = [cur(2, 1), cur(3, 1), cur(4, 1), cur(5, 1), cur(5, 2)];
    steps(&mut start(), Motion::Down, false, &down);
    let select = [(2, 1), (3, 1), (4, 1), (5, 1), (5, 2)].map(|(l, c)| sel(1, 1, l, c));
    steps(&mut start(), Motion::Down, true, &select);
}

#[test]
fn up_and_down_keep_the_visible_column() {
    let mut editor = start();
    editor.set_selections(&[cur(1, 5)]);
    let down = [cur(2, 2), cur(3, 5), cur(4, 1), cur(5, 2)];
    steps(&mut editor, Motion::Down, false, &down);
    let up = [cur(4, 1), cur(3, 5), cur(2, 2), cur(1, 5)];
    steps(&mut editor, Motion::Up, false, &up);
}

#[test]
fn up_with_a_selection() {
    let mut editor = start();
    editor.set_selections(&[cur(3, 5)]);
    let up = [sel(3, 5, 2, 2), sel(3, 5, 1, 5)];
    steps(&mut editor, Motion::Up, true, &up);
}

#[test]
fn down_and_up_from_the_end_of_a_long_line() {
    let mut editor = start();
    steps(
        &mut editor,
        Motion::LineEnd,
        false,
        &[cur(1, 21), cur(1, 21)],
    );
    let down = [cur(2, 16), cur(3, 16), cur(4, 1), cur(5, 2)];
    steps(&mut editor, Motion::Down, false, &down);
    let up = [cur(4, 1), cur(3, 16), cur(2, 16), cur(1, 21)];
    steps(&mut editor, Motion::Up, false, &up);
}

#[test]
fn issue_44465_up_on_the_first_line_keeps_the_column_once() {
    let mut editor = start();
    editor.set_selections(&[cur(1, 5)]);
    steps(&mut editor, Motion::Up, false, &[cur(1, 1)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 2)]);
    steps(
        &mut editor,
        Motion::Up,
        false,
        &[cur(1, 5), cur(1, 1), cur(1, 1)],
    );
    steps(&mut editor, Motion::Down, false, &[cur(2, 1)]);
}

#[test]
fn line_start_goes_to_the_text_and_then_to_column_1() {
    let mut editor = start();
    let toggles = [cur(1, 6), cur(1, 1), cur(1, 6)];
    steps(&mut editor, Motion::LineStart, false, &toggles);
    check(cur(1, 8), Motion::LineStart, false, cur(1, 6));
    check(cur(1, 2), Motion::LineStart, false, cur(1, 6));
    check(cur(1, 8), Motion::LineStart, true, sel(1, 8, 1, 6));
}

#[test]
fn line_start_goes_by_the_line_of_the_cursor() {
    check(sel(1, 8, 3, 9), Motion::LineStart, false, cur(3, 5));
    check(sel(3, 9, 1, 8), Motion::LineStart, false, cur(1, 6));
    check(sel(3, 2, 3, 9), Motion::LineStart, false, cur(3, 5));
    check(sel(3, 9, 3, 2), Motion::LineStart, false, cur(3, 5));
    // Issue #17011.
    check(sel(1, 8, 3, 9), Motion::LineStart, true, sel(1, 8, 3, 5));
}

#[test]
fn line_end() {
    check(cur(1, 6), Motion::LineEnd, false, cur(1, 21));
    check(cur(1, 20), Motion::LineEnd, false, cur(1, 21));
    check(cur(1, 6), Motion::LineEnd, true, sel(1, 6, 1, 21));
    check(sel(1, 1, 3, 9), Motion::LineEnd, false, cur(3, 16));
    check(sel(3, 9, 1, 1), Motion::LineEnd, false, cur(1, 21));
    check(sel(3, 1, 3, 9), Motion::LineEnd, false, cur(3, 16));
    check(sel(3, 9, 3, 1), Motion::LineEnd, false, cur(3, 16));
}

#[test]
fn top_and_bottom() {
    check(cur(3, 3), Motion::Top, false, cur(1, 1));
    check(cur(3, 3), Motion::Top, true, sel(3, 3, 1, 1));
    check(cur(3, 3), Motion::Bottom, false, cur(5, 2));
    check(cur(3, 3), Motion::Bottom, true, sel(3, 3, 5, 2));
}

#[test]
fn a_page_is_the_view_less_two_lines() {
    let lines: Vec<String> = (1..=100).map(|n| format!("line {n}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut editor = open(&lines);
    editor.set_view_lines(25);
    steps(
        &mut editor,
        Motion::PageDown,
        false,
        &[cur(24, 1), cur(47, 1)],
    );
    steps(&mut editor, Motion::PageUp, true, &[sel(47, 1, 24, 1)]);
}

#[test]
fn select_all_and_cancel() {
    let mut editor = start();
    editor.select_all();
    assert_selections(&editor, &[sel(1, 1, 5, 2)]);
    editor.cancel_selection();
    assert_selections(&editor, &[cur(5, 2)]);
    editor.set_selections(&[sel(2, 1, 2, 3), cur(1, 1)]);
    editor.remove_secondary_cursors();
    assert_selections(&editor, &[sel(2, 1, 2, 3)]);
}

#[test]
fn expand_line_selection() {
    let mut editor = start();
    editor.set_selections(&[cur(3, 4)]);
    for expected in [sel(3, 1, 4, 1), sel(3, 1, 5, 1), sel(3, 1, 5, 2)] {
        editor.expand_line_selection();
        assert_selections(&editor, &[expected]);
    }
}

#[test]
fn a_grapheme_is_one_step() {
    let mut editor = open(&[
        "abcabc",
        "a\u{303}a\u{303}a\u{303}a\u{303}a\u{303}a\u{303}",
        "辻\u{e0100}辻\u{e0100}辻\u{e0100}",
        "\u{baa}\u{bc1}",
    ]);
    for line in [2, 3, 4] {
        editor.set_selections(&[cur(line, 1)]);
        steps(&mut editor, Motion::Right, false, &[cur(line, 3)]);
        steps(&mut editor, Motion::Left, false, &[cur(line, 1)]);
    }
    editor.set_selections(&[cur(1, 3)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 5), cur(3, 3)]);
    steps(&mut editor, Motion::Up, false, &[cur(2, 5), cur(1, 3)]);
}

#[test]
fn issue_22717_wide_characters() {
    let mut editor = open(&["一二三四五六七八九十", "12345678901234567890"]);
    editor.set_selections(&[cur(1, 5)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 9)]);
    steps(&mut editor, Motion::Right, false, &[cur(2, 10), cur(2, 11)]);
    steps(&mut editor, Motion::Up, false, &[cur(1, 6)]);
}

#[test]
fn issue_105730_every_cursor_moves_the_same_way() {
    let mut editor = open(&["asdfghjkl, asdfghjkl, asdfghjkl, "]);
    let selected = [sel(1, 10, 1, 12), sel(1, 21, 1, 23), sel(1, 32, 1, 34)];
    editor.set_selections(&selected);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 10), cur(1, 21), cur(1, 32)]);
    editor.set_selections(&selected);
    editor.move_cursors(Motion::Left, true);
    let shorter = [sel(1, 10, 1, 11), sel(1, 21, 1, 22), sel(1, 32, 1, 33)];
    assert_selections(&editor, &shorter);
}

#[test]
fn cursor_undo_goes_back_through_the_cursors() {
    let mut editor = start();
    editor.move_cursors(Motion::Right, false);
    editor.move_cursors(Motion::Down, true);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 2)]);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 1)]);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 1)]);
}
