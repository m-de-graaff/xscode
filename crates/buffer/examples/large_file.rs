//! Times a buffer with 100 MB of text: `cargo run --release -p buffer --example large_file`.

use std::time::Instant;

use buffer::{Edit, Eol, Position, Range, TextBuffer, TextModel};

fn main() {
    let line = "    let total = items.iter().map(|item| item.price * item.count).sum();\n";
    let text = line.repeat(100_000_000 / line.len());

    let start = Instant::now();
    let buffer = TextBuffer::new(&text, Eol::Lf);
    println!(
        "open {} MB: {:.1?}",
        text.len() / 1_000_000,
        start.elapsed()
    );

    let lines = buffer.line_count();
    let mut model = TextModel::new(buffer);
    let start = Instant::now();
    let snapshot = model.buffer().clone();
    println!("snapshot: {:.1?}", start.elapsed());

    let count = 10_000;
    let start = Instant::now();
    for i in 0..count {
        // Jump around, so that no edit profits from the one before it.
        let at = Position::new(1 + i * 7919 % lines, 5);
        let edit = Edit::new(Range::between(at, at), "x");
        model
            .push_edits(None, &[edit], |_| None)
            .expect("one edit cannot overlap");
        model.push_undo_stop();
    }
    println!(
        "edit, mean of {count}: {:.1?}",
        start.elapsed() / count as u32
    );

    let start = Instant::now();
    while model.undo().is_some() {}
    println!(
        "undo, mean of {count}: {:.1?}",
        start.elapsed() / count as u32
    );
    assert_eq!(*model.buffer(), snapshot);

    let start = Instant::now();
    let read: usize = (1..=count)
        .map(|line| model.buffer().line(line).len())
        .sum();
    println!(
        "read a line, mean of {count} ({read} bytes): {:.1?}",
        start.elapsed() / count as u32
    );
}
