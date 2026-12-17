//! Helpers for the tests ported from VS Code.
// Every test file uses a part of them.
#![allow(dead_code)]

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions};

pub fn open(lines: &[&str]) -> Editor {
    open_with(lines, EditorOptions::default())
}

/// Without looking at how the lines are indented, like most of VS Code's tests.
pub fn open_with(lines: &[&str], options: EditorOptions) -> Editor {
    let options = EditorOptions {
        detect_indentation: false,
        ..options
    };
    Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options)
}

/// A selection from (line, column) to (line, column), where the cursor is.
pub fn sel(line: usize, column: usize, head_line: usize, head_column: usize) -> Selection {
    Selection::new(
        Position::new(line, column),
        Position::new(head_line, head_column),
    )
}

pub fn cur(line: usize, column: usize) -> Selection {
    sel(line, column, line, column)
}

#[track_caller]
pub fn assert_selections(editor: &Editor, expected: &[Selection]) {
    assert_eq!(editor.selections(), expected);
}

#[track_caller]
pub fn assert_lines(editor: &Editor, expected: &[&str]) {
    let text = editor.buffer().text();
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines, expected);
}

/// Text with a `|` at every place that matters, as VS Code's word tests write it. Returns the text
/// and the places.
pub fn parse_pipes(marked: &str) -> (String, Vec<Position>) {
    let (mut text, mut places) = (String::new(), Vec::new());
    let mut at = Position::new(1, 1);
    for c in marked.chars() {
        match c {
            '|' => places.push(at),
            '\n' => {
                text.push(c);
                at = Position::new(at.line + 1, 1);
            }
            _ => {
                text.push(c);
                at.column += 1;
            }
        }
    }
    (text, places)
}
