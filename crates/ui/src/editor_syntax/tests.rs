use std::fs;
use std::sync::Arc;

use backend::LocalBackend;
use editor::ViewRow;
use gpui::TestAppContext;
use syntax::{Highlight, Language, Span};
use tempfile::tempdir;

use super::colored;
use crate::colors::{EDITOR_FG, SYNTAX_COMMENT, SYNTAX_KEYWORD};
use crate::shell::Shell;

fn row(start_column: usize, end_column: usize, indent: usize) -> ViewRow {
    ViewRow {
        line: 1,
        index: usize::from(start_column > 1),
        start_column,
        end_column,
        indent,
        start_visible: start_column - 1,
    }
}

fn keyword(chars: std::ops::Range<usize>) -> Span {
    Span {
        chars,
        highlight: Highlight::Keyword,
    }
}

#[test]
fn a_row_gets_the_colors_of_its_parts() {
    let spans = [keyword(0..3)];
    assert_eq!(
        colored(&row(1, 6, 0), "let x", 5, &spans, 4),
        [(3, SYNTAX_KEYWORD), (2, EDITOR_FG)]
    );
}

#[test]
fn tabs_are_drawn_as_spaces_in_the_color_of_their_part() {
    let spans = [keyword(1..3)];
    assert_eq!(
        colored(&row(1, 4, 0), "\tfn", 6, &spans, 4),
        [(4, EDITOR_FG), (2, SYNTAX_KEYWORD)]
    );
}

#[test]
fn a_wrapped_row_gets_the_colors_of_its_part_of_the_line() {
    // "abcd efgh" wraps after "abcd ", the second row indented by two.
    let spans = [keyword(0..7)];
    assert_eq!(
        colored(&row(6, 10, 2), "  efgh", 6, &spans, 4),
        [(2, EDITOR_FG), (2, SYNTAX_KEYWORD), (2, EDITOR_FG)]
    );
}

#[gpui::test]
fn a_rust_file_is_colored_and_stays_colored_while_typing(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("main.rs");
    fs::write(&path, "fn main() {\n}\n").unwrap();
    cx.update(crate::keymap::install);
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.open(path, window, cx);
        shell
    });
    cx.run_until_parked();
    let first = |cx: &mut gpui::VisualTestContext, line: usize| {
        shell.read_with(cx, |shell, cx| {
            let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
            assert_eq!(editor.language(), Some(Language::Rust));
            assert!(editor.is_parsed());
            let spans = editor.syntax_highlights(line..line + 1);
            spans[0].first().map(|span| span.highlight)
        })
    };
    assert_eq!(first(cx, 1), Some(Highlight::Keyword));
    cx.simulate_keystrokes("down");
    cx.simulate_input("// a note\n");
    cx.run_until_parked();
    assert_eq!(first(cx, 2), Some(Highlight::Comment));
    assert_eq!(super::color(Highlight::Comment), SYNTAX_COMMENT);
}

#[gpui::test]
fn a_text_file_is_not_colored(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("notes.txt");
    fs::write(&path, "fn main() {}").unwrap();
    cx.update(crate::keymap::install);
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.open(path, window, cx);
        shell
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, cx| {
        let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
        assert_eq!(editor.language(), None);
    });
}

#[test]
fn a_long_row_with_many_parts_is_colored_quickly() {
    // Minified code: 10,000 chars in 5,000 parts.
    let text = "a,".repeat(5_000);
    let spans: Vec<Span> = (0..5_000).map(|i| keyword(2 * i..2 * i + 1)).collect();
    let start = std::time::Instant::now();
    let runs = colored(&row(1, 10_001, 0), &text, text.len(), &spans, 4);
    assert!(start.elapsed() < std::time::Duration::from_millis(500));
    assert_eq!(runs.len(), 10_000);
    assert_eq!(runs.iter().map(|(len, _)| len).sum::<usize>(), text.len());
}
