//! The editor keeps the syntax tree up to date through typing, undo and line ending changes.

mod common;

use buffer::{Eol, TextBuffer};
use common::{cur, open};
use editor::{Editor, EditorOptions};
use syntax::Language;

fn parse(editor: &mut Editor) {
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    assert!(editor.is_parsed());
}

/// The highlights of every line, as a fresh parse of the same text gives them.
#[track_caller]
fn assert_up_to_date(editor: &Editor) {
    let mut fresh = Editor::new(editor.buffer().clone(), EditorOptions::default());
    fresh.set_language(editor.language());
    parse(&mut fresh);
    let all = 1..editor.buffer().line_count() + 1;
    assert_eq!(
        editor.syntax_highlights(all.clone()),
        fresh.syntax_highlights(all)
    );
}

/// The scope of the first part of a line.
fn first_scope(editor: &Editor, line: usize) -> Option<&'static str> {
    let spans = editor.syntax_highlights(line..line + 1);
    spans[0].first().and_then(|span| span.scope.name)
}

#[test]
fn typing_and_undo_keep_the_colors_right() {
    let mut editor = open(&["fn a() {", "    1", "}"]);
    editor.set_language(Some(Language::Rust));
    parse(&mut editor);
    editor.set_selections(&[cur(2, 5)]);
    editor.type_text("// note\n    let s = \"x\";\n    ");
    parse(&mut editor);
    assert_eq!(first_scope(&editor, 2), Some("comment.line.double-slash"));
    assert_up_to_date(&editor);
    editor.undo();
    parse(&mut editor);
    assert_up_to_date(&editor);
    editor.redo();
    parse(&mut editor);
    assert_up_to_date(&editor);
}

#[test]
fn a_change_of_line_endings_parses_again() {
    let mut editor = open(&["fn a() {}", "// b"]);
    editor.set_language(Some(Language::Rust));
    parse(&mut editor);
    editor.set_eol(Eol::CrLf);
    assert!(!editor.is_parsed());
    parse(&mut editor);
    assert_eq!(first_scope(&editor, 2), Some("comment.line.double-slash"));
    assert_up_to_date(&editor);
    editor.undo();
    parse(&mut editor);
    assert_up_to_date(&editor);
}

#[test]
fn without_a_language_nothing_is_colored() {
    let mut editor = open(&["fn a() {}"]);
    assert_eq!(editor.parse_job().map(|_| ()), None);
    assert_eq!(editor.syntax_highlights(1..2), vec![Vec::new()]);
}

#[test]
fn text_too_large_to_color_is_not_colored_as_in_vs_code() {
    let text = "x\n".repeat(300_001);
    let mut editor = Editor::new(TextBuffer::new(&text, Eol::Lf), EditorOptions::default());
    editor.set_language(Some(Language::Rust));
    assert_eq!(editor.language(), None);
}
