//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): `model.test.ts`, `modelEditOperation.test.ts`, `editableTextModel.test.ts` and the
//! snapshot tests of `pieceTreeTextBuffer.test.ts`. Columns count chars, so a test around 📚 has
//! other columns than upstream.

use buffer::{Edit, EditError, Eol, Range, TextBuffer};
use proptest::prelude::*;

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

fn insert(line: usize, column: usize, text: &str) -> Edit {
    Edit::new(range(line, column, line, column), text)
}

fn delete(range: Range) -> Edit {
    Edit::new(range, "")
}

/// Applies one edit to `five_lines` and compares all lines, then undoes it with the inverse.
fn check_edit(edit: Edit, expected: &[&str]) {
    let mut buffer = five_lines();
    let applied = buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
    assert_eq!(lines(&buffer), expected);

    let applied = buffer.apply_edits(&[applied[0].inverse()]).unwrap();
    assert_eq!(lines(&buffer), LINES);
    assert_eq!(applied[0].inverse(), edit);
}

#[test]
fn single_inserts() {
    let [_, second, third, fourth, fifth] = LINES;
    check_edit(insert(1, 1, ""), &LINES);
    check_edit(
        insert(1, 1, "foo "),
        &["foo My First Line", second, third, fourth, fifth],
    );
    check_edit(
        insert(1, 3, " incredibly awesome"),
        &[
            "My incredibly awesome First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 14, " with text at the end."),
        &[
            "My First Line with text at the end.",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 3, " new line\nOne more line in the middle\nNo longer"),
        &[
            "My new line",
            "One more line in the middle",
            "No longer First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 3, "\n\n\n\n"),
        &[
            "My",
            "",
            "",
            "",
            " First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 1, "1\n2\n3\n4\n"),
        &["1", "2", "3", "4", LINES[0], second, third, fourth, fifth],
    );
}

#[test]
fn single_deletes_and_replaces() {
    let [_, second, third, fourth, fifth] = LINES;
    check_edit(
        delete(range(1, 1, 1, 2)),
        &["y First Line", second, third, fourth, fifth],
    );
    check_edit(
        delete(range(1, 1, 1, 14)),
        &["", second, third, fourth, fifth],
    );
    check_edit(
        delete(range(1, 4, 2, 6)),
        &["My Second Line", third, fourth, fifth],
    );
    check_edit(delete(range(1, 4, 3, 5)), &["My Third Line", fourth, fifth]);
    check_edit(delete(range(1, 1, 5, 2)), &[""]);
    check_edit(
        Edit::new(range(1, 1, 1, 14), "My new First Line."),
        &["My new First Line.", second, third, fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 1, 3, 15), "My new First Line."),
        &["My new First Line.", fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 2, 3, 15), "My new First Line."),
        &["MMy new First Line.", fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 2, 3, 2), "My new First Line."),
        &["MMy new First Line.   Third Line", fourth, fifth],
    );
}

/// Upstream's `_getInverseEditRanges` tests: where the new text of each edit ends up.
#[test]
fn new_ranges() {
    type Ops<'a> = &'a [(usize, usize, usize, usize, &'a str)];
    type Expected<'a> = &'a [(usize, usize, usize, usize)];
    let cases: [(Ops, Expected); 18] = [
        (&[(1, 1, 1, 1, "hello")], &[(1, 1, 1, 6)]),
        (
            &[(2, 1, 2, 2, ""), (3, 1, 4, 2, "")],
            &[(2, 1, 2, 1), (3, 1, 3, 1)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (2, 1, 2, 1, "world")],
            &[(1, 1, 1, 6), (2, 1, 2, 6)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (1, 2, 1, 2, "world")],
            &[(1, 1, 1, 6), (1, 7, 1, 12)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (1, 4, 1, 4, "world")],
            &[(1, 1, 1, 6), (1, 9, 1, 14)],
        ),
        (&[(1, 1, 1, 1, "hello\nworld")], &[(1, 1, 2, 6)]),
        (
            &[(1, 1, 1, 1, "hello\nworld"), (2, 1, 2, 1, "how\nare\nyou?")],
            &[(1, 1, 2, 6), (3, 1, 5, 5)],
        ),
        (
            &[(1, 1, 1, 1, "hello\nworld"), (1, 2, 1, 2, "how\nare\nyou?")],
            &[(1, 1, 2, 6), (2, 7, 4, 5)],
        ),
        (&[(1, 1, 1, 6, "")], &[(1, 1, 1, 1)]),
        (
            &[(1, 1, 1, 6, ""), (2, 1, 2, 6, "")],
            &[(1, 1, 1, 1), (2, 1, 2, 1)],
        ),
        (
            &[(1, 1, 1, 6, ""), (1, 7, 1, 12, "")],
            &[(1, 1, 1, 1), (1, 2, 1, 2)],
        ),
        (
            &[(1, 1, 1, 6, ""), (1, 9, 1, 14, "")],
            &[(1, 1, 1, 1), (1, 4, 1, 4)],
        ),
        (&[(1, 1, 2, 6, "")], &[(1, 1, 1, 1)]),
        (
            &[(1, 1, 2, 6, ""), (3, 1, 5, 5, "")],
            &[(1, 1, 1, 1), (2, 1, 2, 1)],
        ),
        (
            &[(1, 1, 2, 6, ""), (2, 7, 4, 5, "")],
            &[(1, 1, 1, 1), (1, 2, 1, 2)],
        ),
        (&[(1, 1, 1, 6, "Hello world")], &[(1, 1, 1, 12)]),
        (
            &[(1, 1, 1, 6, "Hello world"), (1, 7, 1, 8, "How are you?")],
            &[(1, 1, 1, 12), (1, 13, 1, 25)],
        ),
        (
            &[(1, 2, 1, 2, "\n  "), (1, 5, 1, 6, ""), (1, 9, 1, 9, "\n")],
            &[(1, 2, 2, 3), (2, 6, 2, 6), (2, 9, 3, 1)],
        ),
    ];
    for (ops, expected) in cases {
        let mut buffer = buffer(&["xxxxxxxxxxxxxxxxxxxx"; 6].join("\n"));
        let edits: Vec<Edit> = ops
            .iter()
            .map(|&(a, b, c, d, text)| Edit::new(range(a, b, c, d), text))
            .collect();
        let applied = buffer.apply_edits(&edits).unwrap();
        let actual: Vec<Range> = applied.iter().map(|edit| edit.new_range).collect();
        let expected: Vec<Range> = expected
            .iter()
            .map(|&(a, b, c, d)| range(a, b, c, d))
            .collect();
        assert_eq!(actual, expected, "{ops:?}");
    }
}

#[test]
fn issue_46342_results_are_in_the_order_given() {
    let applied = five_lines()
        .apply_edits(&[insert(2, 1, "a"), insert(1, 1, "b")])
        .unwrap();
    assert_eq!(applied[0].new_range, range(2, 1, 2, 2));
    assert_eq!(applied[1].new_range, range(1, 1, 1, 2));
}

#[test]
fn issue_48741_inverse_of_touching_edits_out_of_order() {
    let mut buffer = buffer("line1\nline2\nline3\n");
    let applied = buffer
        .apply_edits(&[
            insert(4, 1, "line3"),
            delete(range(3, 1, 3, 6)),
            delete(range(2, 1, 3, 1)),
            insert(3, 6, "\nline2"),
        ])
        .unwrap();
    let inverse: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    buffer.apply_edits(&inverse).unwrap();
    assert_eq!(buffer.text(), "line1\nline2\nline3\n");
}

#[test]
fn issue_47733_edits_next_to_an_emoji() {
    let mut buffer = buffer("'👁'");
    buffer
        .apply_edits(&[insert(1, 1, "\""), insert(1, 2, "\"")])
        .unwrap();
    assert_eq!(buffer.text(), "\"'\"👁'");
    buffer
        .apply_edits(&[delete(range(1, 1, 1, 2)), delete(range(1, 3, 1, 4))])
        .unwrap();
    assert_eq!(buffer.text(), "'👁'");
}

#[test]
fn high_low_surrogates_replace_an_emoji() {
    let mut buffer = buffer("📚some\nvery nice\ntext");
    buffer
        .apply_edits(&[Edit::new(range(1, 1, 1, 2), "a")])
        .unwrap();
    assert_eq!(buffer.text(), "asome\nvery nice\ntext");
}

#[test]
fn overlapping_edits_fail_and_change_nothing() {
    let edits = [
        [
            Edit::new(range(1, 1, 1, 2), "b"),
            Edit::new(range(1, 1, 1, 3), "ab"),
        ],
        [delete(range(1, 1, 1, 2)), delete(range(1, 1, 1, 3))],
    ];
    for edits in edits {
        let mut buffer = buffer("hello world");
        assert_eq!(buffer.apply_edits(&edits), Err(EditError::Overlapping));
        assert_eq!(buffer.text(), "hello world");
    }
}

#[test]
fn inserted_text_updates_what_the_buffer_might_contain() {
    let (hebrew, arabic) = ("זוהי עובדה מבוססת שדעתו", "هناك حقيقة مثبتة منذ زمن طويل");
    let everything = range(1, 1, 10, 10);
    // Text, edit, and then might contain non basic ASCII and might contain RTL.
    let cases = [
        (
            format!("Hello,\n{hebrew}"),
            insert(1, 1, "hello"),
            (true, true),
        ),
        (
            format!("Hello,\n{hebrew}"),
            delete(everything),
            (true, true),
        ),
        (
            format!("Hello,\n{hebrew}"),
            insert(1, 1, arabic),
            (true, true),
        ),
        (
            "Hello,\nworld!".into(),
            insert(1, 1, "hello\nsecond line"),
            (false, false),
        ),
        ("Hello,\nworld!".into(), insert(1, 1, arabic), (true, true)),
        ("Hello,\nworld!".into(), insert(1, 1, hebrew), (true, true)),
        (
            "Hello,\nZürich".into(),
            insert(1, 1, "hello\nsecond line"),
            (true, false),
        ),
        ("Hello,\nZürich".into(), delete(everything), (true, false)),
        (
            "Hello,\nZürich".into(),
            insert(1, 1, "Zürich"),
            (true, false),
        ),
        (
            "Hello,\nworld!".into(),
            insert(1, 1, "Zürich\nZürich"),
            (true, false),
        ),
    ];
    for (text, edit, expected) in cases {
        let mut buffer = buffer(&text);
        buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
        let actual = (
            buffer.might_contain_non_basic_ascii(),
            buffer.might_contain_rtl(),
        );
        assert_eq!(actual, expected, "{text:?} {edit:?}");
    }
}

/// Upstream's "CRLF edit normalization": new text that ends in half a line break.
#[test]
fn a_trailing_cr_joins_the_line_break_after_the_range() {
    let abc = range(1, 1, 1, 4);
    // Text, edit, text afterwards.
    let cases = [
        ("abc\r\ndef\r\n", Edit::new(abc, "xyz\r"), "xyz\r\ndef\r\n"),
        (
            "abc\r\ndef\r\n",
            Edit::new(abc, "xyz\r\n"),
            "xyz\r\n\r\ndef\r\n",
        ),
        ("abc\ndef\n", Edit::new(abc, "xyz\r"), "xyz\n\ndef\n"),
        (
            "#include \"a.h\"\r\n#include \"c.h\"\r\n#include \"b.h\"\r\n",
            Edit::new(
                range(1, 1, 3, 15),
                "#include \"a.h\"\r\n#include \"b.h\"\r\n#include \"c.h\"\r",
            ),
            "#include \"a.h\"\r\n#include \"b.h\"\r\n#include \"c.h\"\r\n",
        ),
        // Not upstream: at the end of the text there is no line break to join, so it stays.
        // Upstream drops it.
        ("a\r\nb", insert(2, 2, "c\r"), "a\r\nbc\r\n"),
    ];
    for (text, edit, expected) in cases {
        let mut buffer = buffer(text);
        buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
        assert_eq!(buffer.text(), expected, "{text:?} {edit:?}");
    }

    let mut one_line = TextBuffer::new("abcdef", Eol::CrLf);
    one_line.apply_edits(&[Edit::new(abc, "xyz\r")]).unwrap();
    assert_eq!(one_line.text(), "xyz\r\ndef");
}

#[test]
fn a_snapshot_does_not_change() {
    let mut buffer = buffer("abc\ndef");
    let snapshot = buffer.clone();
    buffer
        .apply_edits(&[delete(range(2, 1, 2, 4)), insert(1, 1, "!")])
        .unwrap();
    assert_eq!(buffer.text(), "!abc\n");
    assert_eq!(snapshot.text(), "abc\ndef");
}

#[test]
fn a_buffer_made_by_edits_equals_one_made_at_once() {
    let mut edited = buffer("ade");
    edited.apply_edits(&[insert(1, 2, "bc")]).unwrap();
    assert_eq!(edited, buffer("abcde"));
}

#[test]
fn an_edit_leaves_other_line_endings_alone() {
    let mut buffer = TextBuffer::exact("a\r\nb\nc\rd\r\n", Eol::Lf);
    assert_eq!(buffer.eol(), Eol::CrLf);
    let edit = Edit::new(Range::new(2, 2, 2, 2), "\nx");
    buffer.apply_edits(&[edit]).unwrap();
    assert_eq!(buffer.text(), "a\r\nb\r\nx\nc\rd\r\n");
}

#[test]
fn two_line_breaks_never_become_one() {
    // Enter behind a lone \r, and deleting the text between a lone \r and a \n.
    for (text, range, new) in [
        ("a\rb\nc\n", Range::new(2, 1, 2, 1), "\n"),
        ("a\rb\nc\n", Range::new(2, 1, 2, 2), ""),
    ] {
        let mut exact = TextBuffer::exact(text, Eol::Lf);
        let mut same = TextBuffer::new(text, Eol::Lf);
        exact.apply_edits(&[Edit::new(range, new)]).unwrap();
        same.apply_edits(&[Edit::new(range, new)]).unwrap();
        assert_eq!(lines(&exact), lines(&same));
    }
}

#[test]
fn two_line_breaks_never_become_one_in_a_batch() {
    // The first edit takes the \n of line 2, so the \r of line 1 comes before the \n of line 3.
    let mut buffer = TextBuffer::exact("a\rb\n\nc", Eol::Lf);
    let edits = [
        Edit::new(Range::new(2, 1, 2, 2), ""),
        Edit::new(Range::new(2, 2, 3, 1), ""),
    ];
    buffer.apply_edits(&edits).unwrap();
    assert_eq!(lines(&buffer), ["a", "", "c"]);
}

proptest! {
    /// Whatever the line endings are, an edit gives the same lines and the same places.
    #[test]
    fn edits_do_not_depend_on_the_line_endings(
        text in "[ab\r\n]{0,20}",
        edits in prop::collection::vec(
            (0..8usize, 0..6usize, 0..8usize, 0..6usize, "[xy\n]{0,4}"),
            0..10,
        ),
    ) {
        let mut exact = TextBuffer::exact(&text, Eol::Lf);
        let mut same = TextBuffer::new(&text, Eol::Lf);
        for (a, b, c, d, text) in edits {
            let edit = Edit::new(Range::new(a, b, c, d), text);
            let one = exact.apply_edits(std::slice::from_ref(&edit)).unwrap();
            let other = same.apply_edits(&[edit]).unwrap();
            prop_assert_eq!(lines(&exact), lines(&same));
            prop_assert_eq!(one[0].old_range, other[0].old_range);
            prop_assert_eq!(one[0].new_range, other[0].new_range);
        }
    }
}
