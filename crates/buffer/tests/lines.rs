//! `TextBuffer::lines_from` gives the same lines as `TextBuffer::line`, also where a line or a
//! `\r\n` spans two pieces of the rope.

use buffer::{Eol, TextBuffer};

fn assert_same_lines(text: &str) {
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let count = buffer.line_count();
    for first in [1, 2, count / 2, count.saturating_sub(1), count] {
        if first == 0 || first > count {
            continue;
        }
        let expected: Vec<String> = (first..=count).map(|n| buffer.line(n).into()).collect();
        let actual: Vec<String> = buffer.lines_from(first).map(String::from).collect();
        assert_eq!(actual, expected, "from line {first}");
    }
}

#[test]
fn short_texts() {
    for text in [
        "",
        "a",
        "\n",
        "a\n",
        "a\nb",
        "\r\n",
        "a\r\nb\r\n",
        "a\rb\rc",
        "\r",
        "\r\r\n\n",
        "é\n漢\n😀",
    ] {
        assert_same_lines(text);
    }
}

#[test]
fn only_cr_and_lf_break_lines() {
    let text = "a\u{2028}b\u{85}c\u{b}d\u{c}e";
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let lines: Vec<String> = buffer.lines_from(1).map(String::from).collect();
    assert_eq!(lines, [text]);
}

#[test]
fn lines_across_the_pieces_of_the_rope() {
    // Lines of every length up to past the size of a piece, with every kind of line break.
    let mut text = String::new();
    for n in 0..3_000 {
        text.push_str(&"x".repeat(n % 1_500));
        text.push_str(["\n", "\r\n", "\r"][n % 3]);
    }
    assert_same_lines(&text);
    text.push_str("end");
    assert_same_lines(&text);
}

#[test]
fn crlf_split_by_a_piece_boundary() {
    // Shift the text one byte at a time, so that some `\r\n` falls on the edge of a piece.
    for shift in 0..64 {
        let mut text = "y".repeat(shift);
        for _ in 0..400 {
            text.push_str(&"z".repeat(37));
            text.push_str("\r\n");
        }
        assert_same_lines(&text);
    }
}
