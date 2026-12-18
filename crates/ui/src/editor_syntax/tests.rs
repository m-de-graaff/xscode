use std::fs;
use std::sync::Arc;

use backend::LocalBackend;
use editor::ViewRow;
use gpui::{TestAppContext, TextRun, font, rgba};
use syntax::{Language, Scope, Span};
use tempfile::tempdir;

use super::{recolor, scoped};
use crate::active_theme;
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

const KEYWORD: Scope = Scope {
    context: None,
    name: Some("keyword.control"),
};

fn keyword(chars: std::ops::Range<usize>) -> Span {
    Span {
        chars,
        scope: KEYWORD,
    }
}

#[test]
fn a_row_gets_the_colors_of_its_parts() {
    let spans = [keyword(0..3)];
    assert_eq!(
        scoped(&row(1, 6, 0), "let x", 5, &spans, 4),
        [(3, Some(KEYWORD)), (2, None)]
    );
}

#[test]
fn tabs_are_drawn_as_spaces_in_the_color_of_their_part() {
    let spans = [keyword(1..3)];
    assert_eq!(
        scoped(&row(1, 4, 0), "\tfn", 6, &spans, 4),
        [(4, None), (2, Some(KEYWORD))]
    );
}

#[test]
fn a_wrapped_row_gets_the_colors_of_its_part_of_the_line() {
    // "abcd efgh" wraps after "abcd ", the second row indented by two.
    let spans = [keyword(0..7)];
    assert_eq!(
        scoped(&row(6, 10, 2), "  efgh", 6, &spans, 4),
        [(2, None), (2, Some(KEYWORD)), (2, None)]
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
            spans[0].first().and_then(|span| span.scope.name)
        })
    };
    assert_eq!(first(cx, 1), Some("keyword.other.fn"));
    cx.simulate_keystrokes("down");
    cx.simulate_input("// a note\n");
    cx.run_until_parked();
    assert_eq!(first(cx, 2), Some("comment.line.double-slash"));
    // The palette's comments: SYNTAX_COMMENT.
    let comment = Scope {
        context: None,
        name: Some("comment.line.double-slash"),
    };
    let style = cx.update(|_, cx| active_theme::active(cx).style(Language::Rust, comment));
    assert_eq!(style.color, crate::colors::SYNTAX_COMMENT << 8 | 0xff);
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
    let runs = scoped(&row(1, 10_001, 0), &text, text.len(), &spans, 4);
    assert!(start.elapsed() < std::time::Duration::from_millis(500));
    assert_eq!(runs.len(), 10_000);
    assert_eq!(runs.iter().map(|(len, _)| len).sum::<usize>(), text.len());
}

#[test]
fn text_without_a_scope_has_the_style_of_the_files_root_scope() {
    let rules = r##"{ "tokenColors": [{ "scope": "source.rust", "settings": { "foreground": "#abcdef" } }] }"##;
    let read = |_: &str| Ok(rules.to_owned());
    let theme =
        theme::ColorTheme::load("Test", "Test", theme::ThemeKind::Dark, "t.json", &read).unwrap();
    let theme = active_theme::Theme::new(&theme);
    assert_eq!(theme.plain(Some(Language::Rust)).color, 0xabcdefff);
    // A text without a language is not Rust.
    assert_ne!(theme.plain(None).color, 0xabcdefff);
}

fn plain(len: usize) -> TextRun {
    TextRun {
        len,
        font: font("Mono"),
        color: rgba(0xffffffff).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

#[test]
fn brackets_take_their_colors_inside_the_runs() {
    // "f(a) {" with "f(a)" in one run and " {" in another; "(" and "{" colored, ")" too.
    let runs = vec![plain(4), plain(2)];
    let brackets = [(1..2, 0xff0000ff), (3..4, 0xff0000ff), (5..6, 0x0000ffff)];
    let recolored = recolor(runs, &row(1, 7, 0), "f(a) {", 6, 4, &brackets);
    let parts: Vec<(usize, u32)> = recolored
        .iter()
        .map(|run| (run.len, u32::from(gpui::Rgba::from(run.color))))
        .collect();
    assert_eq!(
        parts,
        [
            (1, 0xffffffff),
            (1, 0xff0000ff),
            (1, 0xffffffff),
            (1, 0xff0000ff),
            (1, 0xffffffff),
            (1, 0x0000ffff),
        ]
    );
}

#[test]
fn brackets_outside_a_wrapped_row_are_not_colored() {
    // "ab(cd)" wrapped after "ab(": the second row is "cd)".
    let brackets = [(2..3, 0xff0000ff), (5..6, 0x0000ffff)];
    let recolored = recolor(vec![plain(3)], &row(4, 7, 0), "cd)", 3, 4, &brackets);
    let lens: Vec<usize> = recolored.iter().map(|run| run.len).collect();
    assert_eq!(lens, [2, 1]);
}
