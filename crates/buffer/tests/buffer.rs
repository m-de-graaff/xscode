//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): `linesTextBuffer/*.test.ts`, `model.test.ts`, `textModel.test.ts` and the equality
//! tests of `pieceTreeTextBuffer.test.ts`. Columns count chars, so a test around 📚 has other
//! columns than upstream.

use buffer::{Eol, Position, Range, TextBuffer};

const LINES: [&str; 5] = [
    "My First Line",
    "\t\tMy Second Line",
    "    Third Line",
    "",
    "1",
];

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text, Eol::Lf)
}

/// The text upstream's model tests start from: `LINES` with mixed line endings.
fn five_lines() -> TextBuffer {
    buffer("My First Line\r\n\t\tMy Second Line\n    Third Line\n\r\n1")
}

fn lines(buffer: &TextBuffer) -> Vec<String> {
    (1..=buffer.line_count())
        .map(|line| buffer.line(line).into_owned())
        .collect()
}

fn range(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Range {
    Range::new(start_line, start_column, end_line, end_column)
}

#[test]
fn detects_line_ending_and_characters() {
    // Text, line ending, might contain non basic ASCII, might contain RTL.
    let cases = [
        ("", Eol::Lf, false, false),
        ("Hello world", Eol::Lf, false, false),
        ("Hello world\nHow are you?", Eol::Lf, false, false),
        ("a\nb\nc\nd", Eol::Lf, false, false),
        ("a\r\nb\nc\nd", Eol::Lf, false, false),
        ("a\r\nb\r\nc\nd", Eol::CrLf, false, false),
        ("a\r\nb\r\nc\r\nd", Eol::CrLf, false, false),
        ("\u{FEFF}Hello world!", Eol::Lf, false, false),
        ("Hello world!זוהי עובדה מבוססת שדעתו", Eol::Lf, true, true),
        ("Hello world!זוהי \nעובדה מבוססת שדעתו", Eol::Lf, true, true),
        ("Hello world!!\nHow do you do?", Eol::Lf, false, false),
        ("How do you do?Züricha📚📚b", Eol::Lf, true, false),
    ];
    for (text, eol, non_basic_ascii, rtl) in cases {
        let buffer = buffer(text);
        assert_eq!(buffer.eol(), eol, "{text:?}");
        assert_eq!(
            buffer.might_contain_non_basic_ascii(),
            non_basic_ascii,
            "{text:?}"
        );
        assert_eq!(buffer.might_contain_rtl(), rtl, "{text:?}");
    }
}

#[test]
fn splits_lines_and_makes_line_endings_the_same() {
    let mixed = buffer("Hello,\r\ndear friend\nHow\rare\r\nyou?");
    assert_eq!(mixed.eol(), Eol::CrLf);
    assert_eq!(
        lines(&mixed),
        ["Hello,", "dear friend", "How", "are", "you?"]
    );
    assert_eq!(mixed.text(), "Hello,\r\ndear friend\r\nHow\r\nare\r\nyou?");

    assert_eq!(lines(&buffer("Hello world!")), ["Hello world!"]);
    assert_eq!(lines(&buffer("Hello,\nZürich")), ["Hello,", "Zürich"]);
    assert_eq!(five_lines().text(), LINES.join("\n"));
    assert_eq!(lines(&five_lines()), LINES);
}

#[test]
fn bug_13333_a_lonely_cr_ends_a_line() {
    let buffer = buffer("Hello\rWorld!\r\nAnother line");
    assert_eq!(buffer.line_count(), 3);
    assert_eq!(buffer.text(), "Hello\r\nWorld!\r\nAnother line");
}

#[test]
fn unicode_line_separators_do_not_end_a_line() {
    let text = "My First Line\u{2028}\t\tMy Second Line\n    Third Line\u{2028}\n1";
    let separators = buffer(text);
    assert_eq!(separators.text(), text);
    assert_eq!(separators.line_count(), 3);
    assert_eq!(
        buffer("a\u{2029}b\u{85}c\u{b}d\u{c}e").line_count(),
        1,
        "other characters Unicode calls line breaks"
    );
}

#[test]
fn the_byte_order_mark_is_not_text() {
    let with = buffer("\u{FEFF}Hello");
    assert!(with.has_bom());
    assert_eq!(with.line(1), "Hello");
    assert_eq!(with.text(), "Hello");
    assert!(!buffer("Hello").has_bom());
}

#[test]
fn equal_compares_text_line_ending_and_byte_order_mark() {
    assert_eq!(buffer("abc"), buffer("abc"));
    assert_ne!(buffer("abc"), buffer("abd"));
    assert_ne!(buffer("abc"), buffer("abcd"));
    assert_eq!(buffer(""), buffer(""));
    assert_ne!(buffer("a"), buffer(""));
    assert_ne!(buffer("a\n"), buffer("a\r\n"));
    assert_ne!(buffer("a"), buffer("\u{FEFF}a"));
}

#[test]
fn text_in_range() {
    let buffer = five_lines();
    let cases = [
        (range(1, 1, 1, 1), ""),
        (range(1, 1, 1, 2), "M"),
        (range(1, 2, 1, 3), "y"),
        (range(1, 1, 1, 14), "My First Line"),
        (range(1, 1, 2, 1), "My First Line\n"),
        (range(1, 1, 2, 2), "My First Line\n\t"),
        (range(1, 1, 2, 3), "My First Line\n\t\t"),
        (range(1, 1, 2, 17), "My First Line\n\t\tMy Second Line"),
        (range(1, 1, 3, 1), "My First Line\n\t\tMy Second Line\n"),
        (
            range(1, 1, 4, 1),
            "My First Line\n\t\tMy Second Line\n    Third Line\n",
        ),
    ];
    for (range, expected) in cases {
        assert_eq!(buffer.text_in_range(range), expected, "{range:?}");
    }
}

#[test]
fn text_in_range_clamps() {
    for eol in ["\r\n", "\n"] {
        let text = ["My First Line", "My Second Line", "My Third Line"].join(eol);
        let buffer = buffer(&text);
        let from_y = &text[1..];
        let cases = [
            (range(1, 2, 2, 1), format!("y First Line{eol}")),
            (range(1, 2, 2, 2), format!("y First Line{eol}M")),
            (
                range(1, 2, 2, 1000),
                format!("y First Line{eol}My Second Line"),
            ),
            (range(1, 2, 3, 1000), from_y.to_string()),
            (range(1, 1, 1000, 1000), text.clone()),
            (range(1, 0, 1, 3), "My".to_string()),
            (range(0, 0, 0, 0), String::new()),
        ];
        for (range, expected) in cases {
            assert_eq!(buffer.text_in_range(range), expected, "{range:?}");
        }
    }
}

/// Not upstream: the fields of a `Range` are public, so its ends can be in either order.
#[test]
fn text_in_a_range_with_its_ends_reversed() {
    let reversed = Range {
        start: Position::new(1, 4),
        end: Position::new(1, 2),
    };
    assert_eq!(buffer("hello").text_in_range(reversed), "el");
}

#[test]
fn clamp_position() {
    let buffer = buffer("line one\nline two");
    let cases = [
        ((0, 0), (1, 1)),
        ((0, 1), (1, 1)),
        ((0, 7), (1, 1)),
        ((1, 1), (1, 1)),
        ((1, 2), (1, 2)),
        ((1, 30), (1, 9)),
        ((2, 0), (2, 1)),
        ((2, 1), (2, 1)),
        ((2, 2), (2, 2)),
        ((2, 30), (2, 9)),
        ((3, 0), (2, 9)),
        ((3, 1), (2, 9)),
        ((30, 30), (2, 9)),
        ((usize::MAX, usize::MAX), (2, 9)),
    ];
    for ((line, column), (clamped_line, clamped_column)) in cases {
        assert_eq!(
            buffer.clamp_position(Position::new(line, column)),
            Position::new(clamped_line, clamped_column),
            "{line}:{column}"
        );
    }
}

/// Upstream's tests around surrogate pairs: here 📚 is one column, so no position is inside it.
#[test]
fn an_emoji_is_one_column() {
    let buffer = buffer("a📚📚b");
    assert_eq!(buffer.line_len(1), 4);
    assert_eq!(buffer.offset_at(Position::new(1, 3)), 2);
    assert_eq!(buffer.text_in_range(range(1, 2, 1, 3)), "📚");
    assert_eq!(
        buffer.clamp_range(range(1, 3, 1, 30)),
        range(1, 3, 1, 5),
        "the end moves, the start does not"
    );
}

/// Upstream's `modifyPosition`: go to the offset, add, and come back.
#[test]
fn positions_and_offsets_stay_in_the_text() {
    let buffer = buffer("line one\nline two");
    let cases = [
        ((1, 1), 0, (1, 1)),
        ((0, 0), 0, (1, 1)),
        ((30, 1), 0, (2, 9)),
        ((1, 1), 17, (2, 9)),
        ((1, 1), 1, (1, 2)),
        ((1, 1), 3, (1, 4)),
        ((1, 2), 10, (2, 3)),
        ((1, 5), 13, (2, 9)),
        ((1, 2), 16, (2, 9)),
        ((2, 9), -17, (1, 1)),
        ((1, 2), -1, (1, 1)),
        ((1, 4), -3, (1, 1)),
        ((2, 3), -10, (1, 2)),
        ((2, 9), -13, (1, 5)),
        ((2, 9), -16, (1, 2)),
        ((1, 2), 100, (2, 9)),
    ];
    for ((line, column), by, (to_line, to_column)) in cases {
        let offset = buffer.offset_at(Position::new(line, column));
        let moved = buffer.position_at(offset.strict_add_signed(by));
        assert_eq!(moved, Position::new(to_line, to_column), "{line}:{column}");
    }
}

#[test]
fn first_non_whitespace_column() {
    let buffer = buffer("asd\n asd\n\tasd\n  asd\n\t\tasd\n \n  \n\t\n\t\t\n  \tasd\n\n");
    let columns: Vec<_> = (1..=12)
        .map(|line| buffer.first_non_whitespace_column(line).unwrap_or(0))
        .collect();
    assert_eq!(columns, [1, 2, 2, 3, 3, 0, 0, 0, 0, 4, 0, 0]);
}

#[test]
fn last_non_whitespace_column() {
    let buffer = buffer("asd\nasd \nasd\t\nasd  \nasd\t\t\n \n  \n\t\n\t\t\nasd  \t\n\n");
    let columns: Vec<_> = (1..=12)
        .map(|line| buffer.last_non_whitespace_column(line).unwrap_or(0))
        .collect();
    assert_eq!(columns, [4, 4, 4, 4, 4, 0, 0, 0, 0, 4, 0, 0]);
}

#[test]
fn issue_1580_set_eol_changes_every_line() {
    let mut buffer = buffer("Hello\nWorld!");
    assert!(buffer.set_eol(Eol::CrLf));
    assert_eq!(buffer.text(), "Hello\r\nWorld!");
    assert_eq!(buffer.offset_at(Position::new(2, 1)), 7);
    assert!(!buffer.set_eol(Eol::CrLf));
    assert!(buffer.set_eol(Eol::Lf));
    assert_eq!(buffer.text(), "Hello\nWorld!");
}

#[test]
fn chunks_are_the_whole_text() {
    assert_eq!(buffer("").chunks().collect::<String>(), "");
    let text = ["Just some text that is a bit long"; 1000].join("\n");
    assert_eq!(buffer(&text).chunks().collect::<String>(), text);
}

#[test]
fn line_prefix_stops_at_the_limit_or_the_line_break() {
    let buffer = TextBuffer::new("a📚cd\r\nef", Eol::CrLf);
    assert_eq!(buffer.line_prefix(1, 2), "a📚");
    assert_eq!(buffer.line_prefix(1, 4), "a📚cd");
    assert_eq!(buffer.line_prefix(1, 100), "a📚cd");
    assert_eq!(buffer.line_prefix(2, 1), "e");
    assert_eq!(buffer.line_prefix(2, 0), "");
}
