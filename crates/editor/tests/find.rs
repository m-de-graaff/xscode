//! Find and replace where xscode chose its own way: matches are found again before the next
//! frame, Find in Selection moves with edits, and replacing is one undo step.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange};

fn editor(text: &str) -> Editor {
    Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
}

fn search(editor: &mut Editor, search: &str, replace: &str) {
    editor.start_find_action();
    let change = FindChange {
        search_string: Some(search.into()),
        replace_string: Some(replace.into()),
        ..FindChange::default()
    };
    editor.change_find(change, false);
}

fn matches(editor: &mut Editor) -> Vec<Range> {
    editor.refresh_find();
    editor
        .find_highlights()
        .map(|h| h.matches)
        .unwrap_or_default()
}

fn scopes(editor: &Editor) -> Vec<Range> {
    editor
        .find_highlights()
        .map(|h| h.scopes)
        .unwrap_or_default()
}

#[test]
fn matches_are_found_again_after_an_edit() {
    let mut editor = editor("a a\nb");
    search(&mut editor, "a", "");
    assert_eq!(matches(&mut editor).len(), 2);
    editor.edit(&[Edit::new(Range::new(2, 1, 2, 2), "a")]);
    assert_eq!(matches(&mut editor).len(), 3);
    assert_eq!(editor.find_state().matches_count, 3);
}

#[test]
fn find_in_selection_moves_with_edits_and_grows_at_its_edges() {
    let mut editor = editor("x\none a\ntwo a\nthree a");
    editor.set_selections(&[Selection::new(Position::new(2, 1), Position::new(3, 6))]);
    editor.start_find_action();
    editor.toggle_find_in_selection();
    let change = FindChange {
        search_string: Some("a".into()),
        ..FindChange::default()
    };
    editor.change_find(change, false);
    assert_eq!(scopes(&editor), [Range::new(2, 1, 3, 6)]);
    assert_eq!(matches(&mut editor).len(), 2);

    // A line above moves the scope down.
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "new\n")]);
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 6)]);
    // Text typed at the end of the scope becomes part of it.
    editor.edit(&[Edit::new(Range::new(4, 6, 4, 6), " a")]);
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 8)]);
    assert_eq!(matches(&mut editor).len(), 3);
}

#[test]
fn find_again_keeps_the_scope_that_moved_with_edits() {
    let mut editor = editor("x\none a\ntwo a\nthree a");
    editor.set_selections(&[Selection::new(Position::new(2, 1), Position::new(3, 6))]);
    editor.start_find_action();
    editor.toggle_find_in_selection();
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "new\n")]);
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 6)]);
    // Ctrl+F with the widget open, as VS Code, keeps the find model and its scope.
    editor.start_find_action();
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 6)]);
}

#[test]
fn changing_the_line_endings_leaves_the_scope_where_it_is() {
    // Short lines, so that the \r of each line above would add up to more than a line.
    let text = "a\r\n".repeat(20);
    let mut editor = Editor::new(TextBuffer::new(&text, Eol::CrLf), EditorOptions::default());
    editor.set_selections(&[Selection::new(Position::new(10, 1), Position::new(12, 2))]);
    editor.start_find_action();
    editor.toggle_find_in_selection();
    assert_eq!(scopes(&editor), [Range::new(10, 1, 12, 2)]);
    editor.set_eol(Eol::Lf);
    assert!(!editor.buffer().text().contains('\r'));
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(10, 1, 12, 2)]);
}

#[test]
fn replace_all_is_one_undo_step() {
    let mut editor = editor("a b a\na");
    search(&mut editor, "a", "c");
    editor.replace_all();
    assert_eq!(editor.buffer().text(), "c b c\nc");
    editor.undo();
    assert_eq!(editor.buffer().text(), "a b a\na");
    editor.refresh_find();
    assert_eq!(editor.find_state().matches_count, 3);
}

#[test]
fn replace_one_is_one_undo_step_each() {
    let mut editor = editor("a a");
    search(&mut editor, "a", "bb");
    editor.find_next();
    editor.replace_one();
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "bb bb");
    editor.undo();
    assert_eq!(editor.buffer().text(), "bb a");
}

#[test]
fn replace_one_puts_the_cursor_behind_the_replacement_then_selects_the_next_match() {
    let mut editor = editor("a a a");
    search(&mut editor, "a", "bb");
    editor.find_next();
    assert_eq!(editor.primary().range(), Range::new(1, 1, 1, 2));
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "bb a a");
    assert_eq!(editor.primary().range(), Range::new(1, 4, 1, 5));
    assert_eq!(editor.find_state().matches_position, 1);
    assert_eq!(editor.find_state().matches_count, 2);
}

#[test]
fn closing_find_takes_the_highlights_away() {
    let mut editor = editor("a");
    search(&mut editor, "a", "");
    assert!(editor.find_highlights().is_some());
    editor.close_find();
    assert_eq!(editor.find_highlights(), None);
    assert!(!editor.find_next(), "Find Next needs the widget");
}

#[test]
fn a_match_is_counted_in_chars() {
    let mut editor = editor("😀 x 😀 x");
    search(&mut editor, "x", "");
    assert_eq!(
        matches(&mut editor),
        [Range::new(1, 3, 1, 4), Range::new(1, 7, 1, 8)]
    );
}
