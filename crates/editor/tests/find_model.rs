//! Ported from VS Code 1.150.0, `src/vs/editor/contrib/find/test/browser/findModel.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation). Upstream runs each test twice, the second time on
//! a piece tree built from three chunks; a rope has no chunks to get wrong, so they run once.
//! `new FindModelBoundToEditorModel` is `open` here and `findModel.dispose()` is `close_find`.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange, FindStart, Seed};

const TEXT: &[&str] = &[
    "// my cool header",
    "#include \"cool.h\"",
    "#include <iostream>",
    "",
    "int main() {",
    "    cout << \"hello world, Hello!\" << endl;",
    "    cout << \"hello world again\" << endl;",
    "    cout << \"Hello world again\" << endl;",
    "    cout << \"helloworld again\" << endl;",
    "}",
    "// blablablaciao",
    "",
];

fn editor() -> Editor {
    Editor::new(
        TextBuffer::new(&TEXT.join("\n"), Eol::Lf),
        EditorOptions::default(),
    )
}

/// Opens the find model on the find state, as `new FindModelBoundToEditorModel` does.
fn open(editor: &mut Editor) {
    let start = FindStart {
        force_reveal_replace: false,
        seed: Seed::None,
        seed_from_non_empty_selection: false,
        update_search_scope: false,
        loop_search: editor.find_state().loop_search,
    };
    editor.start_find(start, FindChange::default());
}

fn range(r: [usize; 4]) -> Range {
    Range::new(r[0], r[1], r[2], r[3])
}

fn array(r: Range) -> [usize; 4] {
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

#[track_caller]
fn assert_find_state(
    editor: &mut Editor,
    cursor: [usize; 4],
    highlighted: Option<[usize; 4]>,
    decorations: &[[usize; 4]],
) {
    assert_eq!(array(editor.primary().range()), cursor, "cursor");
    let highlights = editor.find_highlights();
    let current = highlights.as_ref().and_then(|h| h.current).map(array);
    let matches: Vec<[usize; 4]> = highlights
        .map(|h| h.matches.into_iter().map(array).collect())
        .unwrap_or_default();
    assert_eq!(
        (current, matches),
        (highlighted, decorations.to_vec()),
        "state"
    );
}

/// A click: `CoreNavigationCommands.MoveTo`.
fn move_to(editor: &mut Editor, line: usize, column: usize) {
    editor.set_selections(&[Selection::cursor(Position::new(line, column))]);
}

fn select(editor: &mut Editor, r: [usize; 4]) {
    let r = range(r);
    editor.set_selections(&[Selection::new(r.start, r.end)]);
}

/// `model.setValue`
fn set_value(editor: &mut Editor, text: &str) {
    let buffer = editor.buffer();
    let last = buffer.line_count();
    let all = Range::new(1, 1, last, buffer.line_max_column(last));
    editor.edit(&[Edit::new(all, text)]);
}

#[track_caller]
fn assert_selections(editor: &Editor, expected: &[[usize; 4]]) {
    let actual: Vec<[usize; 4]> = editor
        .selections()
        .iter()
        .map(|s| array(s.range()))
        .collect();
    assert_eq!(actual, expected);
}

/// incremental find from beginning of file
#[test]
fn incremental_find_from_beginning_of_file() {
    let mut editor = editor();
    move_to(&mut editor, 1, 1);
    open(&mut editor);
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("H".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [1, 12, 1, 13],
        Some([1, 12, 1, 13]),
        &[
            [1, 12, 1, 13],
            [2, 16, 2, 17],
            [6, 14, 6, 15],
            [6, 27, 6, 28],
            [7, 14, 7, 15],
            [8, 14, 8, 15],
            [9, 14, 9, 15],
        ],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("He".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [1, 12, 1, 14],
        Some([1, 12, 1, 14]),
        &[
            [1, 12, 1, 14],
            [6, 14, 6, 16],
            [6, 27, 6, 29],
            [7, 14, 7, 16],
            [8, 14, 8, 16],
            [9, 14, 9, 16],
        ],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("Hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    // simulate toggling on `matchCase`
    editor.change_find(
        FindChange {
            match_case: Some(true),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[[6, 27, 6, 32], [8, 14, 8, 19]],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    // simulate toggling on `wholeWord`
    editor.change_find(
        FindChange {
            whole_word: Some(true),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19]],
    );
    // simulate toggling off `matchCase`
    editor.change_find(
        FindChange {
            match_case: Some(false),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    // simulate toggling off `wholeWord`
    editor.change_find(
        FindChange {
            whole_word: Some(false),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    // simulate adding a search scope
    editor.change_find(
        FindChange {
            search_scope: Some(Some(vec![Range::new(8, 1, 10, 1)])),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19], [9, 14, 9, 19]],
    );
    // simulate removing the search scope
    editor.change_find(
        FindChange {
            search_scope: Some(None),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
}

/// find model removes its decorations
#[test]
fn find_model_removes_its_decorations() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
}

/// find model updates state matchesCount
#[test]
fn find_model_updates_state_matchescount() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.change_find(
        FindChange {
            search_string: Some("helloo".into()),
            ..FindChange::default()
        },
        false,
    );
    assert_eq!(editor.find_state().matches_count, 0);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// find model reacts to position change
#[test]
fn find_model_reacts_to_position_change() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.change_find(
        FindChange {
            search_string: Some("Hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
}

/// find model next
#[test]
fn find_model_next() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find model next stays in scope
#[test]
fn find_model_next_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// multi-selection find model next stays in scope (overlap)
#[test]
fn multi_selection_find_model_next_stays_in_scope_overlap() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 8, 2), Range::new(8, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// multi-selection find model next stays in scope
#[test]
fn multi_selection_find_model_next_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            match_case: Some(true),
            whole_word: Some(false),
            search_scope: Some(Some(vec![Range::new(6, 1, 7, 38), Range::new(9, 3, 9, 38)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [9, 14, 9, 19],
        Some([9, 14, 9, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.close_find();
}

/// find model prev
#[test]
fn find_model_prev() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find model prev stays in scope
#[test]
fn find_model_prev_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// find model next/prev with no matches
#[test]
fn find_model_next_prev_with_no_matches() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("helloo".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.find_next();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.find_previous();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// find model next/prev respects cursor position
#[test]
fn find_model_next_prev_respects_cursor_position() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find ^
#[test]
fn find_caret() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 1, 2, 1],
        Some([2, 1, 2, 1]),
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [3, 1, 3, 1],
        Some([3, 1, 3, 1]),
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find $
#[test]
fn find_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [1, 18, 1, 18],
        Some([1, 18, 1, 18]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 18, 2, 18],
        Some([2, 18, 2, 18]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [3, 20, 3, 20],
        Some([3, 20, 3, 20]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find next ^$
#[test]
fn find_next_caret_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.close_find();
}

/// find .*
#[test]
fn find_dot_star() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some(".*".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find next ^.*$
#[test]
fn find_next_whole_lines() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^.*$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [1, 1, 1, 18],
        Some([1, 1, 1, 18]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 1, 2, 18],
        Some([2, 1, 2, 18]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find prev ^.*$
#[test]
fn find_prev_whole_lines() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^.*$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [11, 1, 11, 17],
        Some([11, 1, 11, 17]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find prev ^$
#[test]
fn find_prev_caret_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.close_find();
}

/// replace hello
#[test]
fn replace_hello() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, hi!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[6, 14, 6, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [6, 16, 6, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, hi!\" << endl;"
    );
    editor.close_find();
}

/// replace bla
#[test]
fn replace_bla() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("ciao".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 4, 11, 7],
        Some([11, 4, 11, 7]),
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    assert_eq!(editor.buffer().line(11), "// blablablaciao");
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 8, 11, 11],
        Some([11, 8, 11, 11]),
        &[[11, 8, 11, 11], [11, 11, 11, 14]],
    );
    assert_eq!(editor.buffer().line(11), "// ciaoblablaciao");
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 12, 11, 15],
        Some([11, 12, 11, 15]),
        &[[11, 12, 11, 15]],
    );
    assert_eq!(editor.buffer().line(11), "// ciaociaoblaciao");
    editor.replace_one();
    assert_find_state(&mut editor, [11, 16, 11, 16], None, &[]);
    assert_eq!(editor.buffer().line(11), "// ciaociaociaociao");
    editor.close_find();
}

/// replaceAll hello
#[test]
fn replaceall_hello() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_all();
    assert_find_state(&mut editor, [6, 17, 6, 17], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, hi!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll two spaces with one space
#[test]
fn replaceall_two_spaces_with_one_space() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("  ".into()),
            replace_string: Some(" ".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 1, 6, 3],
            [6, 3, 6, 5],
            [7, 1, 7, 3],
            [7, 3, 7, 5],
            [8, 1, 8, 3],
            [8, 3, 8, 5],
            [9, 1, 9, 3],
            [9, 3, 9, 5],
        ],
    );
    editor.replace_all();
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 1, 6, 3], [7, 1, 7, 3], [8, 1, 8, 3], [9, 1, 9, 3]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "  cout << \"hello world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "  cout << \"hello world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "  cout << \"Hello world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "  cout << \"helloworld again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll bla
#[test]
fn replaceall_bla() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("ciao".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(11), "// ciaociaociaociao");
    editor.close_find();
}

/// replaceAll bla with \\t\\n
#[test]
fn replaceall_bla_with_t_n() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("<\\n\\t>".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(11), "// <");
    assert_eq!(editor.buffer().line(12), "\t><");
    assert_eq!(editor.buffer().line(13), "\t><");
    assert_eq!(editor.buffer().line(14), "\t>ciao");
    editor.close_find();
}

/// issue #3516: "replace all" moves page/cursor/focus/scroll to the place of the last replacement
#[test]
fn issue_3516_replace_all_moves_page_cursor_focus_scroll_to_the_place_of_the_last_replacement() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("include".into()),
            replace_string: Some("bar".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[2, 2, 2, 9], [3, 2, 3, 9]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(2), "#bar \"cool.h\"");
    assert_eq!(editor.buffer().line(3), "#bar <iostream>");
    editor.close_find();
}

/// listens to model content changes
#[test]
fn listens_to_model_content_changes() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    set_value(&mut editor, "hello\nhi");
    // VS Code takes the matches away at once and searches again 100 ms later. Here the view
    // searches again before it draws.
    editor.refresh_find();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[1, 1, 1, 6]]);
    editor.close_find();
}

/// selectAllMatches
#[test]
fn selectallmatches() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.select_all_matches();
    assert_selections(
        &editor,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// issue #14143 selectAllMatches should maintain primary cursor if feasible
#[test]
fn issue_14143_selectallmatches_should_maintain_primary_cursor_if_feasible() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    select(&mut editor, [7, 14, 7, 19]);
    editor.select_all_matches();
    assert_selections(
        &editor,
        &[
            [7, 14, 7, 19],
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [8, 14, 8, 19],
        ],
    );
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// issue #1914: NPE when there is only one find match
#[test]
fn issue_1914_npe_when_there_is_only_one_find_match() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("cool.h".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[2, 11, 2, 17]]);
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 11, 2, 17],
        Some([2, 11, 2, 17]),
        &[[2, 11, 2, 17]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 11, 2, 17],
        Some([2, 11, 2, 17]),
        &[[2, 11, 2, 17]],
    );
    editor.close_find();
}

/// replace when search string has look ahed regex
#[test]
fn replace_when_search_string_has_look_ahed_regex() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [8, 16, 8, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replace when search string has look ahed regex and cursor is at the last find match
#[test]
fn replace_when_search_string_has_look_ahed_regex_and_cursor_is_at_the_last_find_match() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    move_to(&mut editor, 8, 14);
    assert_find_state(
        &mut editor,
        [8, 14, 8, 14],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [7, 16, 7, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll when search string has look ahed regex
#[test]
fn replaceall_when_search_string_has_look_ahed_regex() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replace when search string has look ahed regex and replace string has capturing groups
#[test]
fn replace_when_search_string_has_look_ahed_regex_and_replace_string_has_capturing_groups() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hel(lo)(?=\\sworld)".into()),
            replace_string: Some("hi$1".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hilo world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hilo world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [8, 18, 8, 18], None, &[]);
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hilo world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll when search string has look ahed regex and replace string has capturing groups
#[test]
fn replaceall_when_search_string_has_look_ahed_regex_and_replace_string_has_capturing_groups() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("wo(rl)d(?=.*;$)".into()),
            replace_string: Some("gi$1".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 20, 6, 25],
            [7, 20, 7, 25],
            [8, 20, 8, 25],
            [9, 19, 9, 24],
        ],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello girl, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hello girl again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello girl again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"hellogirl again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replaceAll when search string is multiline and has look ahed regex and replace string has capturing groups
#[test]
fn replaceall_when_search_string_is_multiline_and_has_look_ahed_regex_and_replace_string_has_capturing_groups()
 {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("wo(rl)d(.*;\\n)(?=.*hello)".into()),
            replace_string: Some("gi$1$2".into()),
            is_regex: Some(true),
            match_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 20, 7, 1], [8, 20, 9, 1]],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello girl, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello girl again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replaceAll preserving case
#[test]
fn replaceall_preserving_case() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("goodbye".into()),
            is_regex: Some(false),
            match_case: Some(false),
            preserve_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"goodbye world, Goodbye!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"goodbye world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Goodbye world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"goodbyeworld again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// issue #18711 replaceAll with empty string
#[test]
fn issue_18711_replaceall_with_empty_string() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \" world, !\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \" world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \" world again\" << endl;"
    );
    editor.close_find();
}

/// issue #32522 replaceAll with ^ on more than 1000 matches
#[test]
fn issue_32522_replaceall_with_caret_on_more_than_1000_matches() {
    let mut editor = editor();
    let initial: String = (0..1100).map(|i| format!("line{i}\n")).collect();
    set_value(&mut editor, &initial);
    editor.change_find(
        FindChange {
            search_string: Some("^".into()),
            replace_string: Some("a ".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    editor.replace_all();
    let expected: String = (0..1100).map(|i| format!("a line{i}\n")).collect();
    assert_eq!(editor.buffer().text(), expected + "a ");
    editor.close_find();
}

/// issue #19740 Find and replace capture group/backreference inserts `undefined` instead of empty string
#[test]
fn issue_19740_find_and_replace_capture_group_backreference_inserts_undefined_instead_of_empty_string()
 {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(z)?".into()),
            replace_string: Some("hi$1".into()),
            is_regex: Some(true),
            match_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"hiworld again\" << endl;"
    );
    editor.close_find();
}

/// issue #27083. search scope works even if it is a single line
#[test]
fn issue_27083_search_scope_works_even_if_it_is_a_single_line() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 8, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[7, 14, 7, 19]]);
    editor.close_find();
}

/// issue #3516: Control behavior of "Next" operations (not looping back to beginning)
#[test]
fn issue_3516_control_behavior_of_next_operations_not_looping_back_to_beginning() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            loop_search: Some(false),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    // Test next operations
    assert_eq!(editor.find_state().matches_position, 0);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    // Test previous operations
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
}

/// issue #3516: Control behavior of "Next" operations (looping back to beginning)
#[test]
fn issue_3516_control_behavior_of_next_operations_looping_back_to_beginning() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    // Test next operations
    assert_eq!(editor.find_state().matches_position, 0);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    // Test previous operations
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
}

/// issue #288515: Wrong current index in find widget if matches > 1000
#[test]
fn issue_288515_wrong_current_index_in_find_widget_if_matches_over_1000() {
    let text = vec!["hello"; 1001].join("\n");
    let mut editor = Editor::new(TextBuffer::new(&text, Eol::Lf), EditorOptions::default());
    // The cursor at line 900, selecting `hello`.
    select(&mut editor, [900, 1, 900, 6]);
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 1001);
    assert_eq!(editor.find_state().matches_position, 900);
}
