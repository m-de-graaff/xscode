//! Ported from VS Code 1.150.0's
//! `src/vs/editor/contrib/bracketMatching/test/browser/bracketMatching.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation), and the brackets that `editor.matchBrackets` highlights. VS Code's test
//! language has the brackets `{}`, `[]` and `()`; JavaScript has those too.

mod common;

use buffer::{Position, Range, Selection};
use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Editor, EditorOptions, MatchBrackets};
use syntax::Language;

/// An editor of JavaScript, its brackets found.
fn with_brackets(lines: &[&str]) -> Editor {
    let mut editor = open(lines);
    editor.set_language(Some(Language::JavaScript));
    sync(&mut editor);
    editor
}

/// Parses and finds the brackets again, as VS Code's model does at once after an edit.
fn sync(editor: &mut Editor) {
    while let Some(job) = editor.parse_job() {
        let parsed = job.run();
        editor.parsed(parsed);
    }
    editor.refresh_brackets();
}

fn position(editor: &Editor) -> Position {
    editor.selections()[0].head
}

#[test]
fn issue_183_jump_to_matching_bracket_position() {
    let mut editor = with_brackets(&["var x = (3 + (5-7)) + ((5+3)+5);"]);
    // On a closing bracket.
    editor.set_selections(&[cur(1, 20)]);
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 9));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 19));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 9));
    // On an opening bracket.
    editor.set_selections(&[cur(1, 23)]);
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 31));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 23));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 31));
}

#[test]
fn jump_to_next_bracket() {
    let mut editor = with_brackets(&["var x = (3 + (5-7)); y();"]);
    // Between brackets.
    editor.set_selections(&[cur(1, 16)]);
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 18));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 14));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 18));
    // Outside: the next bracket.
    editor.set_selections(&[cur(1, 21)]);
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 23));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 24));
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 23));
    // No bracket after.
    editor.set_selections(&[cur(1, 26)]);
    editor.jump_to_bracket();
    assert_eq!(position(&editor), Position::new(1, 26));
}

#[test]
fn select_to_next_bracket() {
    let mut editor = with_brackets(&["var x = (3 + (5-7)); y();"]);
    // At an opening bracket.
    editor.set_selections(&[cur(1, 9)]);
    editor.select_to_bracket(true);
    assert_selections(&editor, &[sel(1, 9, 1, 20)]);
    // At a closing bracket: backwards.
    editor.set_selections(&[cur(1, 20)]);
    editor.select_to_bracket(true);
    assert_selections(&editor, &[sel(1, 20, 1, 9)]);
    // Between brackets.
    editor.set_selections(&[cur(1, 16)]);
    editor.select_to_bracket(true);
    assert_selections(&editor, &[sel(1, 14, 1, 19)]);
    // Outside brackets.
    editor.set_selections(&[cur(1, 21)]);
    editor.select_to_bracket(true);
    assert_selections(&editor, &[sel(1, 23, 1, 25)]);
    // No bracket after.
    editor.set_selections(&[cur(1, 26)]);
    editor.select_to_bracket(true);
    assert_selections(&editor, &[cur(1, 26)]);
}

const OBJECT: [&str; 5] = [
    "const x = {",
    "    something: [0, 1, 2],",
    "    another: true,",
    "    somethingmore: [0, 2, 4]",
    "};",
];

#[test]
fn issue_1772_jump_to_enclosing_brackets() {
    let mut editor = with_brackets(&OBJECT);
    editor.set_selections(&[cur(3, 5)]);
    editor.jump_to_bracket();
    assert_selections(&editor, &[cur(5, 1)]);
}

#[test]
fn issue_43371_argument_to_not_select_brackets() {
    let mut editor = with_brackets(&OBJECT);
    editor.set_selections(&[cur(3, 5)]);
    editor.select_to_bracket(false);
    assert_selections(&editor, &[sel(1, 12, 5, 1)]);
}

#[test]
fn issue_45369_select_to_bracket_with_multicursor() {
    let mut editor = with_brackets(&["{  }   {   }   { }"]);
    // Inside brackets: all of the pair.
    editor.set_selections(&[cur(1, 3), cur(1, 10), cur(1, 17)]);
    editor.select_to_bracket(true);
    assert_selections(
        &editor,
        &[sel(1, 1, 1, 5), sel(1, 8, 1, 13), sel(1, 16, 1, 19)],
    );
    // Left of a pair.
    editor.set_selections(&[cur(1, 1), cur(1, 6), cur(1, 14)]);
    editor.select_to_bracket(true);
    assert_selections(
        &editor,
        &[sel(1, 1, 1, 5), sel(1, 8, 1, 13), sel(1, 16, 1, 19)],
    );
    // Just right of a pair.
    editor.set_selections(&[cur(1, 5), cur(1, 13), cur(1, 19)]);
    editor.select_to_bracket(true);
    assert_selections(
        &editor,
        &[sel(1, 5, 1, 1), sel(1, 13, 1, 8), sel(1, 19, 1, 16)],
    );
}

#[test]
fn removes_brackets() {
    let mut editor = with_brackets(&["var x = (3 + (5-7)); y();"]);
    // Before a bracket.
    editor.set_selections(&[cur(1, 9)]);
    editor.remove_brackets();
    assert_lines(&editor, &["var x = 3 + (5-7); y();"]);
    editor.undo();
    sync(&mut editor);
    // Between brackets.
    editor.set_selections(&[cur(1, 16)]);
    editor.remove_brackets();
    assert_lines(&editor, &["var x = (3 + 5-7); y();"]);
    sync(&mut editor);
    editor.remove_brackets();
    assert_lines(&editor, &["var x = 3 + 5-7; y();"]);
    sync(&mut editor);
    editor.remove_brackets();
    assert_lines(&editor, &["var x = 3 + 5-7; y();"]);
    // One undo step for each.
    editor.undo();
    assert_lines(&editor, &["var x = (3 + 5-7); y();"]);
}

/// `_recomputeBrackets`: the pair at each cursor, or with `always` the pair around it.
#[test]
fn highlighted_brackets() {
    let mut editor = with_brackets(&["f(a, [b]);", "g(c);"]);
    editor.set_selections(&[cur(1, 6), cur(1, 4), cur(2, 1), sel(2, 2, 2, 3)]);
    assert_eq!(
        editor.matching_brackets(),
        [
            // Inside `( )`, not next to a bracket.
            (Range::new(1, 2, 1, 3), Range::new(1, 9, 1, 10)),
            // Before `[`.
            (Range::new(1, 6, 1, 7), Range::new(1, 8, 1, 9)),
        ]
    );
    let mut near = open_with(
        &["f(a, [b]);"],
        EditorOptions {
            match_brackets: MatchBrackets::Near,
            ..EditorOptions::default()
        },
    );
    near.set_language(Some(Language::JavaScript));
    sync(&mut near);
    near.set_selections(&[cur(1, 6), cur(1, 4)]);
    assert_eq!(
        near.matching_brackets(),
        [(Range::new(1, 6, 1, 7), Range::new(1, 8, 1, 9))]
    );
    near.set_options(EditorOptions {
        match_brackets: MatchBrackets::Never,
        ..EditorOptions::default()
    });
    assert_eq!(near.matching_brackets(), []);
    // More than 100 cursors: none.
    let mut many = with_brackets(&[&"()".repeat(60)]);
    let cursors: Vec<Selection> = (1..=101).map(|column| cur(1, column)).collect();
    many.set_selections(&cursors);
    assert_eq!(many.matching_brackets(), []);
}
