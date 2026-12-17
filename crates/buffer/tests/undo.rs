//! Undo, redo and versions. Tests named after an issue are ported from VS Code 1.150.0 (MIT,
//! Copyright (c) Microsoft Corporation): `src/vs/editor/test/common/model/editStack.test.ts`,
//! `model.test.ts` and the undo tests of `src/vs/editor/test/browser/controller/cursor.test.ts`
//! that need no typing rules.

use buffer::{Edit, EditError, Eol, Position, Range, Selection, TextBuffer, TextModel};
use proptest::prelude::*;

fn model(text: &str) -> TextModel {
    TextModel::new(TextBuffer::new(text, Eol::Lf))
}

fn insert(line: usize, column: usize, text: &str) -> Edit {
    Edit::new(Range::new(line, column, line, column), text)
}

fn cursor(line: usize, column: usize) -> Vec<Selection> {
    vec![Selection::cursor(Position::new(line, column))]
}

/// Pushes edits without recording cursors.
fn push(model: &mut TextModel, edits: &[Edit]) {
    model.push_edits(None, edits, |_| None).unwrap();
}

/// Types at the cursor, as P08 will: the cursor ends after the new text.
fn type_text(model: &mut TextModel, line: usize, column: usize, text: &str) {
    let outcome = model
        .push_edits(
            Some(cursor(line, column)),
            &[insert(line, column, text)],
            |edits| Some(vec![Selection::cursor(edits[0].new_range.end)]),
        )
        .unwrap();
    assert!(outcome.selections.is_some());
}

#[test]
fn edits_are_one_step_until_an_undo_stop() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    type_text(&mut model, 1, 2, "b");
    model.push_undo_stop();
    type_text(&mut model, 1, 3, "c");
    assert_eq!(model.buffer().text(), "abc");

    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "ab");
    assert_eq!(undone.selections, Some(cursor(1, 3)));
    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "");
    assert_eq!(undone.selections, Some(cursor(1, 1)));
    assert_eq!(model.undo(), None);

    let redone = model.redo().unwrap();
    assert_eq!(model.buffer().text(), "ab");
    assert_eq!(redone.selections, Some(cursor(1, 3)));
    let redone = model.redo().unwrap();
    assert_eq!(model.buffer().text(), "abc");
    assert_eq!(redone.selections, Some(cursor(1, 4)));
    assert_eq!(model.redo(), None);
}

#[test]
fn an_edit_after_undo_is_a_new_step_and_drops_the_redo() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    model.push_undo_stop();
    type_text(&mut model, 1, 2, "b");
    model.undo();
    assert!(model.can_redo());

    type_text(&mut model, 1, 2, "c");
    assert!(!model.can_redo());
    assert_eq!(model.buffer().text(), "ac");
    model.undo();
    assert_eq!(model.buffer().text(), "a");
    model.undo();
    assert_eq!(model.buffer().text(), "");
    assert!(!model.can_undo());
}

#[test]
fn an_edit_after_redo_is_a_new_step() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    model.undo();
    model.redo();
    type_text(&mut model, 1, 2, "b");
    model.undo();
    assert_eq!(model.buffer().text(), "a");
}

#[test]
fn undo_brings_back_the_alternative_version() {
    let mut model = model("");
    let saved = model.alternative_version();
    type_text(&mut model, 1, 1, "a");
    let typed = model.alternative_version();
    assert_ne!(typed, saved);
    let version = model.version();

    model.undo();
    assert_eq!(model.alternative_version(), saved);
    assert!(model.version() > version);
    model.redo();
    assert_eq!(model.alternative_version(), typed);
    assert!(model.version() > version + 1);
}

/// Upstream's "does not trigger eventing" tests.
#[test]
fn an_edit_that_does_nothing_keeps_the_version() {
    let mut model = model("My First Line");
    let outcome = model
        .push_edits(None, &[insert(1, 1, "")], |_| None)
        .unwrap();
    assert!(outcome.edits[0].is_noop());
    assert_eq!(model.version(), 1);
    push(&mut model, &[insert(1, 1, "foo ")]);
    assert_eq!(model.version(), 2);
}

#[test]
fn overlapping_edits_leave_the_model_alone() {
    let mut model = model("hello");
    let edits = [
        Edit::new(Range::new(1, 1, 1, 3), "a"),
        Edit::new(Range::new(1, 2, 1, 4), "b"),
    ];
    let result = model.push_edits(None, &edits, |_| unreachable!());
    assert_eq!(result, Err(EditError::Overlapping));
    assert_eq!(model.buffer().text(), "hello");
    assert_eq!(model.version(), 1);
    assert!(!model.can_undo());
}

#[test]
fn issue_118041_undo_restores_a_zero_width_char() {
    let mut model = model("a\u{FEFF}b");
    push(&mut model, &[Edit::new(Range::new(1, 2, 1, 3), "")]);
    assert_eq!(model.buffer().text(), "ab");
    model.undo();
    assert_eq!(model.buffer().text(), "a\u{FEFF}b");
}

#[test]
fn issue_47733_undo_next_to_an_emoji() {
    let mut model = model("'👁'");
    push(&mut model, &[insert(1, 1, "%"), insert(1, 2, "%")]);
    assert_eq!(model.buffer().text(), "%'%👁'");
    model.undo();
    assert_eq!(model.buffer().text(), "'👁'");
}

#[test]
fn issue_93585_undo_multi_cursor_edit() {
    let mut model = model("hello world\nhello world");
    for (from, to, text) in [(7, 12, "n"), (8, 8, "o")] {
        push(
            &mut model,
            &[
                Edit::new(Range::new(2, from, 2, to), text),
                Edit::new(Range::new(1, from, 1, to), text),
            ],
        );
    }
    assert_eq!(model.buffer().text(), "hello no\nhello no");
    model.undo();
    assert_eq!(model.buffer().text(), "hello world\nhello world");
}

#[test]
fn issue_46208_empty_selections_are_kept() {
    let mut model = model("Hello world ");
    let edit = Edit::new(Range::new(1, 12, 1, 13), "");
    model
        .push_edits(Some(vec![]), &[edit], |_| Some(vec![]))
        .unwrap();
    assert_eq!(model.undo().unwrap().selections, Some(vec![]));
    assert_eq!(model.redo().unwrap().selections, Some(vec![]));
}

#[test]
fn issue_23539_a_line_ending_change_can_be_undone() {
    let mut model = model("Hello\nworld");
    assert!(!model.push_eol(Eol::Lf));
    assert!(!model.can_undo());

    assert!(model.push_eol(Eol::CrLf));
    assert_eq!(model.buffer().text(), "Hello\r\nworld");
    let undone = model.undo().unwrap();
    assert!(undone.eol_changed);
    assert_eq!(model.buffer().text(), "Hello\nworld");
    assert_eq!(model.alternative_version(), 1);
    assert!(model.redo().unwrap().eol_changed);
    assert_eq!(model.buffer().text(), "Hello\r\nworld");
}

#[test]
fn typing_and_a_line_ending_change_are_one_step() {
    let mut model = model("A  line\nAnother line");
    type_text(&mut model, 1, 3, "first");
    model.push_eol(Eol::CrLf);
    assert_eq!(model.buffer().text(), "A first line\r\nAnother line");
    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "A  line\nAnother line");
    assert_eq!(undone.selections, Some(cursor(1, 3)));
    assert!(!model.can_undo());
}

/// Not upstream: there, char offsets from before and after the line ending change get mixed up.
#[test]
fn edits_below_the_first_line_survive_a_line_ending_change() {
    let mut model = model("a\nb\nc");
    push(&mut model, &[insert(3, 2, "\nd")]);
    model.push_eol(Eol::CrLf);
    push(&mut model, &[insert(4, 2, "\ne")]);
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd\r\ne");

    model.undo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd");
    model.undo();
    assert_eq!(model.buffer().text(), "a\nb\nc");
    model.redo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd");
    model.redo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd\r\ne");
}

#[test]
fn mixed_line_endings_come_back() {
    let mut model = TextModel::new(TextBuffer::exact("a\r\nb\nc\rd", Eol::Lf));
    push(&mut model, &[insert(1, 2, "x")]);
    assert!(model.push_eol(Eol::Lf));
    assert_eq!(model.buffer().text(), "ax\nb\nc\nd");
    model.undo();
    assert_eq!(model.buffer().text(), "a\r\nb\nc\rd");
    model.redo();
    assert_eq!(model.buffer().text(), "ax\nb\nc\nd");
}

#[derive(Debug, Clone)]
enum Action {
    /// Two lines and columns, and the new text.
    Edit(usize, usize, usize, usize, String),
    Stop,
    Eol(Eol),
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        6 => (0..6usize, 0..6usize, 0..6usize, 0..6usize, "[aé📚\r\n]{0,5}")
            .prop_map(|(a, b, c, d, text)| Action::Edit(a, b, c, d, text)),
        2 => Just(Action::Stop),
        1 => Just(Action::Eol(Eol::Lf)),
        1 => Just(Action::Eol(Eol::CrLf)),
    ]
}

proptest! {
    /// Undoing everything gives the first text and redoing everything the last, and a version
    /// number always stands for the same text.
    #[test]
    fn undo_all_and_redo_all(
        text in "[ab\r\n]{0,20}",
        exact in any::<bool>(),
        actions in prop::collection::vec(action(), 0..25),
    ) {
        let mut model = if exact {
            TextModel::new(TextBuffer::exact(&text, Eol::Lf))
        } else {
            model(&text)
        };
        let mut seen = std::collections::HashMap::new();
        seen.insert(model.alternative_version(), model.buffer().clone());
        for action in actions {
            match action {
                Action::Edit(a, b, c, d, text) => {
                    push(&mut model, &[Edit::new(Range::new(a, b, c, d), text)]);
                }
                Action::Stop => model.push_undo_stop(),
                Action::Eol(eol) => {
                    model.push_eol(eol);
                }
            }
            seen.insert(model.alternative_version(), model.buffer().clone());
        }
        let last = model.buffer().clone();
        while model.undo().is_some() {
            prop_assert_eq!(&seen[&model.alternative_version()], model.buffer());
        }
        prop_assert_eq!(model.alternative_version(), 1);
        while model.redo().is_some() {
            prop_assert_eq!(&seen[&model.alternative_version()], model.buffer());
        }
        prop_assert_eq!(&last, model.buffer());
    }
}
