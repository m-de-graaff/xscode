//! Adding cursors. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts`.

mod common;

use buffer::{Eol, Selection};
use common::{assert_lines, assert_selections, cur, open, sel};
use editor::{Clip, Editor, Motion};

const ABC: [&str; 3] = ["abc pizza", "abc house", "abc bar"];

/// Presses Ctrl+D once for every expected list of selections.
#[track_caller]
fn next(editor: &mut Editor, expected: &[&[Selection]]) {
    for expected in expected {
        editor.select_next_occurrence(false);
        assert_selections(editor, expected);
    }
}

#[test]
fn cursors_above_and_below_keep_the_visible_column() {
    let mut editor = open(&["long line", "x", "long line"]);
    editor.set_selections(&[sel(1, 5, 1, 7)]);
    editor.add_cursors(true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), cur(2, 2)]);
    editor.add_cursors(true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), cur(2, 2), sel(3, 5, 3, 7)]);
    editor.set_selections(&[cur(3, 4)]);
    editor.add_cursors(false);
    assert_selections(&editor, &[cur(3, 4), cur(2, 2)]);
}

#[test]
fn issue_1336_no_cursor_below_the_last_line() {
    let mut editor = open(&["abc"]);
    editor.add_cursors(true);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn issue_2205_pasting_goes_from_the_top() {
    let mut editor = open(&["abc", "def"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.add_cursors(false);
    editor.paste(&Clip {
        text: "1\n2".into(),
        whole_line: false,
        pieces: vec!["1".into(), "2".into()],
    });
    assert_lines(&editor, &["1abc", "2def"]);
}

#[test]
fn cursors_at_the_ends_of_the_selected_lines() {
    for (from, expected) in [
        (sel(1, 3, 3, 2), vec![cur(1, 10), cur(2, 10), cur(3, 2)]),
        (sel(1, 3, 3, 1), vec![cur(1, 10), cur(2, 10)]),
        (cur(1, 3), vec![cur(1, 3)]),
    ] {
        let mut editor = open(&ABC);
        editor.set_selections(&[from]);
        editor.cursors_at_line_ends();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_8817_all_occurrences_keep_the_primary_cursor() {
    let mut editor = open(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"]);
    editor.set_selections(&[sel(2, 9, 2, 16)]);
    editor.select_all_occurrences();
    let expected = [sel(2, 9, 2, 16), sel(1, 9, 1, 16), sel(3, 9, 3, 16)];
    assert_selections(&editor, &expected);
    editor.remove_secondary_cursors();
    assert_selections(&editor, &[sel(2, 9, 2, 16)]);
}

#[test]
fn issue_23541_a_selection_over_several_lines() {
    for eol in [Eol::Lf, Eol::CrLf] {
        let mut editor = open(&["", "qwe", "rty", "", "qwe", "", "rty", "qwe", "rty"]);
        editor.set_eol(eol);
        editor.set_selections(&[sel(2, 1, 3, 4)]);
        next(&mut editor, &[&[sel(2, 1, 3, 4), sel(8, 1, 9, 4)]]);
        editor.remove_secondary_cursors();
        assert_selections(&editor, &[sel(2, 1, 3, 4)]);
    }
}

#[test]
fn issue_6661_occurrences_that_touch() {
    let mut editor = open(&["abcabc", "abc", "abcabc"]);
    editor.set_selections(&[sel(1, 1, 1, 4)]);
    let all = [(1, 1), (1, 4), (2, 1), (3, 1), (3, 4)];
    let all = all.map(|(line, column)| sel(line, column, line, column + 3));
    next(&mut editor, &[&all[..2], &all[..3], &all[..4], &all]);
    editor.type_text("z");
    let typed = [cur(1, 2), cur(1, 3), cur(2, 2), cur(3, 2), cur(3, 3)];
    assert_selections(&editor, &typed);
    assert_lines(&editor, &["zz", "z", "zz"]);
}

#[test]
fn from_a_cursor_in_a_word() {
    let all = [sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)];
    let mut editor = open(&ABC);
    editor.set_selections(&[cur(1, 2)]);
    next(&mut editor, &[&all[..1], &all[..2], &all, &all]);
    for start in [[sel(1, 1, 1, 4), cur(2, 2)], [cur(1, 2), sel(2, 1, 2, 4)]] {
        editor.set_selections(&start);
        next(&mut editor, &[&all[..2], &all, &all]);
    }
    editor.set_selections(&[cur(1, 2), cur(2, 2), cur(3, 1)]);
    next(&mut editor, &[&all, &all]);
}

#[test]
fn from_cursors_in_different_words() {
    let mut editor = open(&ABC);
    editor.set_selections(&[cur(1, 6), cur(2, 6), cur(3, 6)]);
    let words = [sel(1, 5, 1, 10), sel(2, 5, 2, 10), sel(3, 5, 3, 8)];
    next(&mut editor, &[&words, &words]);
}

#[test]
fn issue_20651_a_word_is_whole_and_a_selection_is_not() {
    let mut editor = open(&["test", "testte", "Test", "testte", "test"]);
    editor.set_selections(&[cur(1, 1)]);
    let whole = [sel(1, 1, 1, 5), sel(5, 1, 5, 5)];
    next(&mut editor, &[&whole[..1], &whole, &whole]);
    let all = [1, 2, 3, 4, 5].map(|line| sel(line, 1, line, 5));
    editor.set_selections(&all[..1]);
    next(&mut editor, &[&all[..2], &all[..3], &all[..4], &all, &all]);
}

#[test]
fn skipping_an_occurrence() {
    let mut editor = open(&ABC);
    editor.set_selections(&[sel(1, 1, 1, 4)]);
    next(&mut editor, &[&[sel(1, 1, 1, 4), sel(2, 1, 2, 4)]]);
    editor.select_next_occurrence(true);
    assert_selections(&editor, &[sel(1, 1, 1, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn a_move_ends_the_search() {
    let mut editor = open(&["ab abx", "ab"]);
    editor.set_selections(&[cur(1, 1)]);
    next(&mut editor, &[&[sel(1, 1, 1, 3)]]);
    editor.move_cursors(Motion::Right, false);
    editor.move_cursors(Motion::LineStart, true);
    // Now it is a selection, so it need not be a whole word.
    next(&mut editor, &[&[sel(1, 3, 1, 1), sel(1, 4, 1, 6)]]);
}

/// `getSelectionTextFromEditor` of VS Code's `searchView.ts`: what Ctrl+Shift+F puts in the
/// Search view.
#[test]
fn the_search_view_takes_the_selection_or_the_word_at_the_cursor() {
    let mut editor = open(&["abc pizza", "abc house"]);
    editor.set_selections(&[cur(1, 6)]);
    assert_eq!(editor.search_seed(true).as_deref(), Some("pizza"));
    assert_eq!(editor.search_seed(false), None);
    editor.set_selections(&[sel(1, 5, 2, 4)]);
    assert_eq!(editor.search_seed(false).as_deref(), Some("pizza\nabc"));
    let mut options = editor.options().clone();
    options.find.seed_search_string_from_selection = editor::SeedSearchString::Never;
    editor.set_options(options);
    assert_eq!(editor.search_seed(true), None);
}
