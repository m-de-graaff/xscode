//! A file keeps its mixed line endings. Every command has to do the same with them as without.

mod common;

use buffer::{Eol, Selection, TextBuffer};
use common::sel;
use editor::{Editor, EditorOptions, Motion, WordStop};
use proptest::prelude::*;

fn lines(editor: &Editor) -> Vec<String> {
    let buffer = editor.buffer();
    (1..=buffer.line_count())
        .map(|line| buffer.line(line).into_owned())
        .collect()
}

fn run(editor: &mut Editor, command: usize, at: &[Selection]) {
    match command {
        0 => editor.type_text("x"),
        1 => editor.type_text("\n"),
        2 => editor.delete_left(),
        3 => editor.delete_right(),
        4 => editor.tab(),
        5 => editor.outdent(),
        6 => editor.undo(),
        7 => editor.redo(),
        8 => editor.move_cursors(Motion::Left, false),
        9 => editor.move_cursors(Motion::Down, true),
        10 => editor.move_cursors(Motion::WordRight, true),
        11 => editor.add_cursors(true),
        12 => editor.select_next_occurrence(false),
        13 => editor.select_all_occurrences(),
        14 => editor.cursors_at_line_ends(),
        15 => editor.delete_word_left(WordStop::Start),
        16 => {
            if let Some(clip) = editor.cut() {
                editor.paste(&clip);
                editor.paste(&clip);
            }
        }
        _ => editor.set_selections(at),
    }
}

proptest! {
    #[test]
    fn commands_do_not_depend_on_the_line_endings(
        text in "[ab \\r\\n]{0,24}",
        steps in prop::collection::vec(
            (0..24usize, prop::collection::vec((1..8usize, 1..6usize, 1..8usize, 1..6usize), 1..3)),
            0..25,
        ),
    ) {
        let open = |buffer| Editor::new(buffer, EditorOptions::default());
        let mut exact = open(TextBuffer::exact(&text, Eol::Lf));
        let mut same = open(TextBuffer::new(&text, Eol::Lf));
        for (command, at) in steps {
            let at: Vec<_> = at.into_iter().map(|(a, b, c, d)| sel(a, b, c, d)).collect();
            run(&mut exact, command, &at);
            run(&mut same, command, &at);
            prop_assert_eq!(lines(&exact), lines(&same), "command {}", command);
            prop_assert_eq!(exact.selections(), same.selections(), "command {}", command);
        }
        while exact.alternative_version() != 1 {
            let before = exact.alternative_version();
            exact.undo();
            prop_assert_ne!(exact.alternative_version(), before);
        }
        prop_assert_eq!(exact.buffer().text(), text);
    }
}
