//! Cut, copy and paste. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`, and the copy tests of
//! `src/vs/editor/test/browser/viewModel/viewModelImpl.test.ts`.

mod common;

use buffer::{Eol, Selection, TextBuffer};
use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Clip, Editor, EditorOptions};

fn line(text: &str) -> Clip {
    Clip {
        text: text.into(),
        whole_line: true,
        pieces: Vec::new(),
    }
}

fn text(text: &str, pieces: &[&str]) -> Clip {
    Clip {
        text: text.into(),
        whole_line: false,
        pieces: pieces.iter().map(|piece| (*piece).into()).collect(),
    }
}

#[track_caller]
fn copies(selections: &[Selection], expected: Option<&str>) {
    let mut editor = open(&["line1", "line2", "line3", "line4"]);
    editor.set_selections(selections);
    let copied = editor.copy().map(|clip| clip.text.replace("\r\n", "\n"));
    assert_eq!(copied.as_deref(), expected);
}

#[test]
fn copy_takes_selections_from_the_top_and_whole_lines_once() {
    copies(&[sel(3, 2, 1, 3)], Some("ne1\nline2\nl"));
    copies(&[sel(2, 2, 2, 6), sel(1, 2, 1, 6)], Some("ine1\nine2"));
    copies(&[cur(2, 2)], Some("line2\n"));
    copies(&[cur(2, 2), cur(2, 4)], Some("line2\n"));
    copies(&[cur(2, 2), sel(1, 2, 1, 4)], Some("in\nline2\n"));
}

#[test]
fn copy_without_a_selection_can_be_off() {
    let options = EditorOptions {
        empty_selection_clipboard: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["line1", "line2"], options);
    assert_eq!(editor.copy(), None);
    assert_eq!(editor.cut(), None);
    assert_lines(&editor, &["line1", "line2"]);
}

#[test]
fn copy_and_paste_with_several_cursors_gives_each_its_own() {
    let mut editor = open(&["one 1", "two 2", ""]);
    editor.set_selections(&[sel(2, 1, 2, 4), sel(1, 1, 1, 4)]);
    let clip = editor.cut().unwrap();
    assert_lines(&editor, &[" 1", " 2", ""]);
    editor.set_selections(&[cur(2, 3), cur(1, 3)]);
    editor.paste(&Clip::from_clipboard(
        clip.text.clone(),
        Some(&clip.metadata()),
    ));
    assert_lines(&editor, &[" 1one", " 2two", ""]);
    assert_selections(&editor, &[cur(2, 6), cur(1, 6)]);
}

#[test]
fn issue_16740_cut_takes_the_last_line() {
    let mut editor = open(&["asdasd", "qwerty"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.cut();
    assert_lines(&editor, &["asdasd"]);
    let mut editor = open(&["asdasd", ""]);
    editor.set_selections(&[cur(2, 1)]);
    editor.cut();
    assert_lines(&editor, &["asdasd"]);
    editor.cut();
    assert_lines(&editor, &[""]);
}

#[test]
fn issue_128602_cut_takes_the_line_of_every_cursor() {
    let mut editor = open(&["a1", "a2", "a3"]);
    editor.set_selections(&[cur(1, 1), cur(2, 1), cur(3, 1)]);
    editor.cut();
    assert_lines(&editor, &[""]);
}

#[test]
fn a_whole_line_replaces_a_selection() {
    // Issues #10212 and #74722.
    let mut editor = open(&["line1", "line2"]);
    editor.set_selections(&[sel(2, 1, 2, 6)]);
    editor.paste(&line("line1\n"));
    assert_lines(&editor, &["line1", "line1", ""]);
    let mut editor = open(&["line1", "line sel 2", "line3"]);
    editor.set_selections(&[sel(2, 6, 2, 9)]);
    editor.paste(&line("line1\n"));
    assert_lines(&editor, &["line1", "line line1", " 2", "line3"]);
}

#[test]
fn a_whole_line_goes_above_the_cursor() {
    // Issues #85712 and #40695.
    let mut editor = open(&["abc123", ""]);
    editor.set_selections(&[cur(2, 1)]);
    editor.paste(&line("something\r\n"));
    assert_lines(&editor, &["abc123", "something", ""]);
    assert_selections(&editor, &[cur(3, 1)]);
    let mut editor = open(&["// Another line", "        return 3;"]);
    editor.set_selections(&[cur(2, 10)]);
    editor.paste(&line("// copy\n"));
    let expected = ["// Another line", "// copy", "        return 3;"];
    assert_lines(&editor, &expected);
    assert_selections(&editor, &[cur(3, 10)]);
}

#[test]
fn issue_15118_a_pasted_line_replaces_auto_whitespace() {
    let mut editor = open(&["        return 3;", "    }"]);
    editor.set_selections(&[cur(1, 18)]);
    editor.type_text("\n");
    assert_lines(&editor, &["        return 3;", "        ", "    }"]);
    editor.paste(&line("        // copy\n"));
    let expected = ["        return 3;", "        // copy", "", "    }"];
    assert_lines(&editor, &expected);
    assert_selections(&editor, &[cur(3, 1)]);
}

#[test]
fn issue_4996_every_cursor_gets_its_piece() {
    let mut editor = open(&["line1", "line2", "line3"]);
    editor.set_selections(&[cur(1, 1), cur(2, 1)]);
    editor.paste(&text("a\nb\nc\nd", &["a\nb", "c\nd"]));
    assert_lines(&editor, &["a", "bline1", "c", "dline2", "line3"]);
}

#[test]
fn lines_are_spread_when_there_is_one_for_each_cursor() {
    let all = |line: usize| sel(line, 1, line, 5);
    // Issue #16155: one line fewer than there are cursors.
    let mut editor = open(&["test", "test"]);
    editor.set_selections(&[all(1), all(2)]);
    editor.paste(&text("aaa\n", &[]));
    assert_lines(&editor, &["aaa", "", "aaa", ""]);
    // Issue #43722.
    let mut editor = open(&["test", "test"]);
    editor.set_selections(&[all(1), all(2)]);
    editor.paste(&text("aaa\r\nbbb\r\n", &[]));
    assert_lines(&editor, &["aaa", "bbb"]);
    // Issue #46440.
    for pasted in ["a\nb\nc", "a\nb\nc\n"] {
        let mut editor = open(&["line1", "line2", "line3"]);
        editor.set_selections(&[cur(1, 1), cur(2, 1), cur(3, 1)]);
        editor.paste(&text(pasted, &[]));
        assert_lines(&editor, &["aline1", "bline2", "cline3"]);
    }
}

#[test]
fn issue_256039_full_paste_still_gives_each_cursor_its_piece() {
    let options = EditorOptions {
        spread_paste: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["line1", "line2", "line3"], options);
    editor.set_selections(&[cur(1, 1), cur(2, 1)]);
    editor.paste(&text("line1\nline2\n", &["line1\n", "line2\n"]));
    assert_lines(&editor, &["line1", "line1", "line2", "line2", "line3"]);
    editor.undo();
    editor.paste(&text("a\nb", &[]));
    assert_lines(&editor, &["a", "bline1", "a", "bline2", "line3"]);
}

#[test]
fn a_copy_has_the_same_line_ending_everywhere() {
    let buffer = TextBuffer::exact("a\rb\r\nc\nd", Eol::Lf);
    let mut editor = Editor::new(buffer, EditorOptions::default());
    editor.select_all();
    let clip = editor.copy().unwrap();
    let eol = if cfg!(windows) {
        Eol::CrLf
    } else {
        editor.buffer().eol()
    };
    assert_eq!(clip.text, ["a", "b", "c", "d"].join(eol.as_str()));
}
