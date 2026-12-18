//! Times editor commands on a large file: `cargo run --release -p editor --example large_file_ops -- <file>`.

use std::time::Instant;

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange, Motion};

fn time<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let start = Instant::now();
    let r = f();
    println!(
        "{name:<32} {:>8.1} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    r
}

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let text = std::fs::read_to_string(path).expect("text");
    let buffer = time("TextBuffer::exact", || TextBuffer::exact(&text, Eol::Lf));
    let mut editor = time("Editor::new", || {
        Editor::new(buffer, EditorOptions::default())
    });
    time("type at start", || editor.type_text("x"));
    time("type again", || editor.type_text("y"));
    time("ctrl+end", || editor.move_cursors(Motion::Bottom, false));
    time("type at end", || editor.type_text("z"));
    time("undo", || editor.undo());
    time("redo", || editor.redo());
    time("select all", || editor.select_all());
    time("copy all", || editor.copy());
    editor.set_selections(&[Selection::cursor(Position::new(1, 1))]);
    time("find start", || editor.start_find_action());
    time("find 'zz_no_match'", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_no_match".into()),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find 'fn'", || {
        editor.change_find(
            FindChange {
                search_string: Some("fn".into()),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find 'zz_no_match' match case", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_no_match".into()),
                match_case: Some(true),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find regex 'zz_\\w+'", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_\\w+".into()),
                is_regex: Some(true),
                ..FindChange::default()
            },
            true,
        )
    });
    time("type with find open", || editor.type_text("q"));
    time("refresh find", || editor.refresh_find());
}
