//! Selecting a rectangle. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use buffer::Selection;
use common::{assert_selections, cur, open, sel};
use editor::Motion;

const REQUIRES: [&str; 7] = [
    "var gulp = require(\"gulp\");",
    "var path = require(\"path\");",
    "var rimraf = require(\"rimraf\");",
    "var isarray = require(\"isarray\");",
    "var merge = require(\"merge-stream\");",
    "var concat = require(\"gulp-concat\");",
    "var newer = require(\"gulp-newer\");",
];

#[test]
fn with_tabs() {
    let mut editor = open(&[
        "\tprivate compute(a:number): boolean {",
        "\t\tif (a + 3 === 0 || a + 5 === 0) {",
        "\t\t\treturn false;",
        "\t\t}",
        "\t}",
    ]);
    editor.set_selections(&[cur(1, 7)]);
    editor.column_select_to(4, 14, true);
    let expected = [
        sel(1, 7, 1, 12),
        sel(2, 4, 2, 9),
        sel(3, 3, 3, 6),
        cur(4, 4),
    ];
    assert_selections(&editor, &expected);
}

#[test]
fn issue_4905_to_the_left() {
    let mut editor = open(&REQUIRES);
    editor.set_selections(&[cur(1, 4)]);
    editor.column_select_to(4, 0, true);
    assert_selections(&editor, &[1, 2, 3, 4].map(|line| sel(line, 4, line, 1)));
}

#[test]
fn issue_20087_upwards_with_the_mouse() {
    let mut editor = open(&["<property id=\"SomeThing\" key=\"SomeKey\" value=\"000\"/>"; 10]);
    editor.set_selections(&[cur(10, 10)]);
    for _ in 0..2 {
        editor.column_select_to(1, 0, true);
        let expected: Vec<Selection> = (1..=10).rev().map(|n| sel(n, 10, n, 1)).collect();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_20087_with_the_keyboard() {
    let mut editor = open(&["<property id=\"SomeThing\" key=\"SomeKey\" value=\"000\"/>"; 10]);
    editor.set_selections(&[cur(10, 10)]);
    for (motion, expected) in [
        (Motion::Left, vec![sel(10, 10, 10, 9)]),
        (Motion::Left, vec![sel(10, 10, 10, 8)]),
        (Motion::Right, vec![sel(10, 10, 10, 9)]),
        (Motion::Up, vec![sel(10, 10, 10, 9), sel(9, 10, 9, 9)]),
        (Motion::Down, vec![sel(10, 10, 10, 9)]),
    ] {
        editor.column_select(motion);
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_118062_the_first_column() {
    let mut editor = open(&["hello world"]);
    editor.set_selections(&[cur(1, 2)]);
    editor.column_select(Motion::Left);
    assert_selections(&editor, &[sel(1, 2, 1, 1)]);
}

#[test]
fn to_the_right_until_the_longest_line_ends() {
    let mut editor = open(&REQUIRES);
    editor.set_selections(&[cur(1, 4)]);
    let mut right = |times: usize, ends: &[usize]| {
        for _ in 0..times {
            editor.column_select(Motion::Right);
        }
        while editor.selections().len() < ends.len() {
            editor.column_select(Motion::Down);
        }
        let line = |(index, end): (usize, &usize)| sel(index + 1, 4, index + 1, *end);
        let expected: Vec<Selection> = ends.iter().enumerate().map(line).collect();
        assert_selections(&editor, &expected);
    };
    right(1, &[5]);
    right(0, &[5; 7]);
    right(1, &[6; 7]);
    right(20, &[26; 7]);
    right(2, &[28; 7]);
    right(4, &[28, 28, 32, 32, 32, 32, 32]);
    right(2, &[28, 28, 32, 34, 34, 34, 34]);
    right(1, &[28, 28, 32, 34, 35, 35, 35]);
    right(3, &[28, 28, 32, 34, 37, 37, 35]);
    right(5, &[28, 28, 32, 34, 37, 37, 35]);
    editor.column_select(Motion::Left);
    let ends = [28, 28, 32, 34, 36, 36, 35];
    let expected: Vec<Selection> = (1..=7).map(|n| sel(n, 4, n, ends[n - 1])).collect();
    assert_selections(&editor, &expected);
}

#[test]
fn lines_that_end_before_the_rectangle_get_no_cursor() {
    let mut editor = open(&["long line", "x", "long line"]);
    editor.column_select_to(1, 4, false);
    editor.column_select_to(3, 6, true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), sel(3, 5, 3, 7)]);
}

// Not from VS Code: rectangles over rows, where lines wrap or fold.

#[test]
fn a_rectangle_goes_by_wrapped_rows() {
    let mut editor = open(&["aaaa bbbb cccc"]);
    let options = editor::WrapOptions {
        indent: editor::WrappingIndent::None,
        ..editor::WrapOptions::new(5)
    };
    editor.set_wrap(Some(options));
    let rows: Vec<String> = (1..=editor.view_row_count())
        .map(|row| editor.view_row_text(&editor.view_row(row), usize::MAX))
        .collect();
    assert_eq!(rows, ["aaaa ", "bbbb ", "cccc"]);
    editor.set_selections(&[cur(1, 2)]);
    editor.column_select_to(3, 3, true);
    assert_selections(
        &editor,
        &[sel(1, 2, 1, 4), sel(1, 7, 1, 9), sel(1, 12, 1, 14)],
    );
    // Down from the second row adds the third, by keys too.
    editor.set_selections(&[cur(1, 7)]);
    editor.column_select(Motion::Right);
    editor.column_select(Motion::Down);
    assert_selections(&editor, &[sel(1, 7, 1, 8), sel(1, 12, 1, 13)]);
}

#[test]
fn a_rectangle_skips_folded_lines() {
    let options = editor::EditorOptions {
        folding_strategy: editor::FoldingStrategy::Indentation,
        ..editor::EditorOptions::default()
    };
    let mut editor = common::open_with(&["abcd", "  ef", "  gh", "ijkl"], options);
    editor.refresh_folds();
    editor.fold(None, None, Some(vec![1]));
    assert_eq!(editor.hidden_ranges(), [(2, 3)]);
    editor.set_selections(&[cur(1, 2)]);
    editor.column_select_to(2, 3, true);
    assert_selections(&editor, &[sel(1, 2, 1, 4), sel(4, 2, 4, 4)]);
}
