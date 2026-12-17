//! Moving, deleting and selecting by word. Ported from VS Code 1.150.0 (MIT, Copyright (c)
//! Microsoft Corporation):
//! `src/vs/editor/contrib/wordOperations/test/browser/wordOperations.test.ts`, and the mouse tests
//! of `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use buffer::{Position, Selection};
use common::{assert_lines, assert_selections, cur, open, parse_pipes, sel};
use editor::{Editor, Motion, Unit, WordStop};

const TEXT: [&str; 5] = [
    "    \tMy First Line\t ",
    "\tMy Second Line",
    "    Third Line🐶",
    "",
    "1",
];

/// Moves from one end of the text to the other, and compares where the cursor stops with the pipes.
#[track_caller]
fn stops(motion: Motion, marked: &str) {
    let (text, mut expected) = parse_pipes(marked);
    let mut editor = open(&[&text]);
    editor.move_cursors(Motion::Bottom, false);
    let end = editor.primary().head;
    let backwards = matches!(
        motion,
        Motion::WordLeft | Motion::WordStartLeft | Motion::WordEndLeft
    );
    let goal = if backwards {
        expected.reverse();
        Position::new(1, 1)
    } else {
        editor.move_cursors(Motion::Top, false);
        end
    };
    let mut actual = Vec::new();
    while editor.primary().head != goal && actual.len() <= expected.len() {
        editor.move_cursors(motion, false);
        actual.push(editor.primary().head);
    }
    assert_eq!(actual, expected, "{marked}");
}

/// Deletes until there is no text left. The pipes are where the deleted parts meet.
#[track_caller]
fn deletes(marked: &str, left: bool, stop: WordStop) {
    let (text, mut expected) = parse_pipes(marked);
    let length = text.chars().count();
    let mut editor = open(&[&text]);
    if left {
        editor.move_cursors(Motion::Bottom, false);
        expected.reverse();
    }
    let mut actual = Vec::new();
    while editor.buffer().len_chars() > 0 && actual.len() <= expected.len() {
        let column = if left {
            editor.delete_word_left(stop);
            editor.primary().head.column
        } else {
            let column = length - editor.buffer().len_chars() + 1;
            editor.delete_word_right(stop);
            column
        };
        actual.push(Position::new(1, column));
    }
    if !left {
        actual.push(Position::new(1, length + 1));
        expected.push(Position::new(1, length + 1));
        expected.dedup();
    }
    assert_eq!(actual, expected, "{marked}");
}

#[test]
fn word_left() {
    for marked in [
        "|    \t|My |First |Line\t \n|\t|My |Second |Line\n|    |Third |Line🐶\n|\n|1",
        "|   |/* |Just |some   |more   |text |a|+= |3 |+|5-|3 |+ |7 |*/  ",
        "|/* |これはテストです |/*",
        "|deep.|object.|property",
    ] {
        stops(Motion::WordLeft, marked);
    }
}

#[test]
fn word_start_left() {
    for marked in [
        "|   |/* |Just |some   |more   |text |a|+= |3 |+|5|-|3 |+ |7 |*/  ",
        "|this|.|is|.|a|.|test",
    ] {
        stops(Motion::WordStartLeft, marked);
    }
}

#[test]
fn word_end_left() {
    let marked = "|   /*| Just| some|   more|   text| a|+=| 3| +|5|-|3| +| 7| */|  ";
    stops(Motion::WordEndLeft, marked);
}

#[test]
fn word_right() {
    for marked in [
        "    \tMy| First| Line|\t |\n\tMy| Second| Line|\n    Third| Line🐶|\n|\n1|",
        "   /*| Just| some|   more|   text| a|+=| 3| +5|-3| +| 7| */|  |",
        "console|.log|(err|)|",
        "/*| これはテストです|/*|",
    ] {
        stops(Motion::WordRight, marked);
    }
}

#[test]
fn word_start_right() {
    for marked in [
        "   |/* |Just |some   |more   |text |a|+= |3 |+|5|-|3 |+ |7 |*/  |",
        "this|.|is|.|a|.|test|",
        "Hello |World|\n|Hei |mailman|",
    ] {
        stops(Motion::WordStartRight, marked);
    }
}

#[test]
fn moving_by_word_with_a_selection() {
    let mut editor = open(&TEXT);
    editor.move_cursors(Motion::WordRight, true);
    assert_selections(&editor, &[sel(1, 1, 1, 8)]);
    editor.set_selections(&[cur(5, 2)]);
    editor.move_cursors(Motion::WordLeft, true);
    assert_selections(&editor, &[sel(5, 2, 5, 1)]);
}

#[test]
fn issue_169904_several_cursors_stop_in_the_same_way() {
    let mut editor = open(&[
        "    [main-start] minmax(0, 40em) [main-end]",
        "    minmax(1em, 1fr) [full-end];",
    ]);
    editor.set_selections(&[cur(1, 44), cur(2, 32)]);
    editor.move_cursors(Motion::WordLeft, false);
    assert_selections(&editor, &[cur(1, 43), cur(2, 31)]);
}

#[test]
fn deleting_by_word_at_a_place() {
    type Delete = fn(&mut Editor, WordStop);
    let (left, right): (Delete, Delete) = (Editor::delete_word_left, Editor::delete_word_right);
    for (delete, at, line, column) in [
        (left, sel(3, 7, 3, 9), "    Thd Line🐶", 7),
        (left, cur(1, 1), TEXT[0], 1),
        (left, cur(3, 11), "    Line🐶", 5),
        (left, cur(2, 11), "\tMy  Line", 5),
        (left, cur(1, 12), "    \tMy st Line\t ", 9),
        (right, sel(3, 7, 3, 9), "    Thd Line🐶", 7),
        (right, cur(5, 3), "1", 2),
        (right, cur(3, 1), "Third Line🐶", 1),
        (right, cur(2, 5), "\tMy  Line", 5),
        (right, cur(1, 11), "    \tMy Fi Line\t ", 11),
    ] {
        let mut editor = open(&TEXT);
        editor.set_selections(&[at]);
        delete(&mut editor, WordStop::Whitespace);
        assert_eq!(editor.buffer().line(at.head.line), line);
        assert_selections(&editor, &[cur(at.head.line, column)]);
    }
}

#[test]
fn deleting_everything_by_word() {
    use WordStop::{End, Start, Whitespace};
    deletes(
        "|   |/* |Just |some |text |a|+= |3 |+|5 |*/|  ",
        true,
        Whitespace,
    );
    deletes("|   |/* |Just |some |text |a|+= |3 |+|5 |*/  ", true, Start);
    deletes("|   /*| Just| some| text| a|+=| 3| +|5| */|  ", true, End);
    let marked = "|   |/*| |Just| |some| |text| |a|+=| |3| |+|5|-|3| |*/|  |";
    deletes(marked, false, Whitespace);
    deletes(
        "|   |/* |Just |some |text |a|+= |3 |+|5|-|3 |*/  |",
        false,
        Start,
    );
    deletes(
        "|   /*| Just| some| text| a|+=| 3| +|5|-|3| */|  |",
        false,
        End,
    );
}

#[test]
fn deleting_by_word_over_a_line_break() {
    for stop in [WordStop::Whitespace, WordStop::Start, WordStop::End] {
        // Issue #24947.
        let mut editor = open(&["{", "}"]);
        editor.set_selections(&[cur(2, 1)]);
        editor.delete_word_left(stop);
        assert_lines(&editor, &["{}"]);
        // Issue #3882.
        let mut editor = open(&["A line with text.", "   And another one"]);
        editor.set_selections(&[cur(1, 18)]);
        editor.delete_word_right(stop);
        assert_lines(&editor, &["A line with text.And another one"]);
    }
}

#[track_caller]
fn double_click(editor: &mut Editor, line: usize, column: usize, expected: Selection) {
    editor.select_at(Position::new(line, column), Unit::Word, false);
    assert_selections(editor, &[expected]);
}

#[test]
fn double_click_selects_a_word_or_separators() {
    // Issues #33788 and #12887.
    double_click(&mut open(&["Just some text"]), 1, 8, sel(1, 6, 1, 10));
    double_click(&mut open(&["abc def"]), 1, 5, sel(1, 5, 1, 8));
    let mut editor = open(&["// a b c 1 2 3 ~ ! @ # $ % ^ & * ( ) _ + \\ /"]);
    for (column, start, end) in [
        (20, 20, 21),
        (18, 18, 19),
        (1, 1, 3),
        (2, 1, 3),
        (42, 42, 43),
    ] {
        double_click(&mut editor, 1, column, sel(1, start, 1, end));
    }
}

#[test]
fn issue_832_dragging_after_a_double_click() {
    let marked =
        "   |/|*| |Just| |some| | | |more| | | |text| |a|+|=| |3| |+|5|-|3| |+| |7| |*|/| | |";
    let (text, ends) = parse_pipes(marked);
    let mut editor = open(&[&text]);
    double_click(&mut editor, 1, 1, sel(1, 1, 1, 4));
    let is_word = |c: char| c.is_alphanumeric();
    let chars: Vec<char> = text.chars().collect();
    for column in 2..=chars.len() + 1 {
        editor.select_at(Position::new(1, column), Unit::Word, true);
        // Inside a word the selection goes to its end.
        let inside = column > 1
            && column <= chars.len()
            && is_word(chars[column - 2])
            && is_word(chars[column - 1]);
        let expected = if column < 4 {
            4
        } else if inside {
            ends.iter()
                .map(|end| end.column)
                .find(|end| *end >= column)
                .unwrap()
        } else {
            column
        };
        assert_selections(&editor, &[sel(1, 1, 1, expected)]);
    }
}

#[test]
fn extending_goes_by_the_unit_of_the_first_click() {
    // Issue #7100.
    let mut editor = open(&["before.a", "before", "hello:", "there:"]);
    double_click(&mut editor, 3, 7, cur(3, 7));
    editor.select_at(Position::new(4, 7), Unit::Word, true);
    assert_selections(&editor, &[sel(3, 7, 4, 7)]);
    // Issue #112039.
    let mut editor = open(&["just some text", "and another line", "and another one"]);
    double_click(&mut editor, 2, 6, sel(2, 5, 2, 12));
    editor.select_at(Position::new(1, 8), Unit::Char, true);
    assert_selections(&editor, &[sel(2, 12, 1, 6)]);
    // Issue #158236.
    editor.select_at(Position::new(3, 5), Unit::Char, false);
    editor.select_at(Position::new(2, 1), Unit::Line, true);
    assert_selections(&editor, &[sel(3, 5, 2, 1)]);
}

#[test]
fn selecting_lines() {
    let mut editor = open(&["one", "two", "three", "four"]);
    let mut line = |line, extend, expected| {
        editor.select_at(Position::new(line, 2), Unit::Line, extend);
        assert_selections(&editor, &[expected]);
    };
    line(2, false, sel(2, 1, 3, 1));
    line(3, true, sel(2, 1, 4, 1));
    line(1, true, sel(3, 1, 1, 1));
    line(2, true, sel(2, 1, 3, 1));
    line(4, true, sel(2, 1, 4, 5));
}

#[test]
fn adding_and_removing_cursors() {
    let mut editor = open(&["one two", "three", "e\u{301}x"]);
    let at = |line, column| Position::new(line, column);
    editor.toggle_cursor(at(2, 3), Unit::Char);
    editor.select_at_last(at(2, 5), Unit::Char, true);
    assert_selections(&editor, &[cur(1, 1), sel(2, 3, 2, 5)]);
    editor.toggle_cursor(at(1, 6), Unit::Word);
    assert_selections(&editor, &[cur(1, 1), sel(2, 3, 2, 5), sel(1, 5, 1, 8)]);
    editor.toggle_cursor(at(2, 4), Unit::Char);
    assert_selections(&editor, &[cur(1, 1), sel(1, 5, 1, 8)]);
    // Never inside a grapheme.
    editor.select_at(at(3, 2), Unit::Char, false);
    assert_selections(&editor, &[cur(3, 1)]);
}
