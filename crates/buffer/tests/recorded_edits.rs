//! Ported from VS Code 1.150.0, `editableTextModel.test.ts` and `editableTextModelAuto.test.ts` in
//! `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft Corporation). Columns count
//! chars, so a test around 📚 has other columns than upstream.

use buffer::{Edit, Eol, Range, TextBuffer};
use proptest::prelude::*;

fn op(
    start_line: usize,
    start_column: usize,
    end_line: usize,
    end_column: usize,
    text: &[&str],
) -> Edit {
    Edit::new(
        Range::new(start_line, start_column, end_line, end_column),
        text.join("\n"),
    )
}

/// The edits give the expected text, their inverses give the original back, and the inverses of
/// those are the edits again.
fn check(original: &[&str], edits: &[Edit], expected: &[&str]) {
    check_text(&original.join("\n"), edits, &expected.join("\n"));
}

fn check_text(original: &str, edits: &[Edit], expected: &str) {
    let mut buffer = TextBuffer::new(original, Eol::Lf);
    let applied = buffer.apply_edits(edits).unwrap();
    assert_eq!(buffer.text(), expected);

    let inverse: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    let applied = buffer.apply_edits(&inverse).unwrap();
    assert_eq!(buffer.text(), original);

    let again: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    assert_eq!(again, edits);
}

/// Turns random fractions into edits that are sorted and do not overlap, and applies them to a
/// plain list of chars. Upstream's `TestModel`, which it leaves switched off.
fn random_edits(original: &str, picks: &[(f64, f64, String)]) -> (Vec<Edit>, String) {
    let buffer = TextBuffer::new(original, Eol::Lf);
    let mut chars: Vec<char> = original.chars().collect();
    let mut edits = Vec::new();
    let mut max = chars.len();
    for (offset, length, text) in picks {
        let start = (offset * max as f64) as usize;
        let end = start + (length * (max - start) as f64) as usize;
        let range = Range::between(buffer.position_at(start), buffer.position_at(end));
        edits.push(Edit::new(range, text.as_str()));
        chars.splice(start..end, text.chars());
        max = start;
    }
    edits.reverse();
    (edits, chars.into_iter().collect())
}

proptest! {
    #[test]
    fn random_edits_and_back(
        original in "[a-zé📚\n]{0,80}",
        picks in prop::collection::vec((0.0..=1.0, 0.0..=1.0, "[a-zé📚\n]{0,8}"), 1..=5),
    ) {
        let (edits, expected) = random_edits(&original, &picks);
        check_text(&original, &edits, &expected);
    }

    /// Whatever line breaks come in, the buffer only ever holds its own.
    #[test]
    fn a_crlf_buffer_stays_crlf(
        original in "[ab\r\n]{0,30}",
        picks in prop::collection::vec((0..8usize, 0..8usize, 0..8usize, 0..8usize, "[a\r\n]{0,4}"), 1..4),
    ) {
        let mut buffer = TextBuffer::new(&original, Eol::CrLf);
        let eol = buffer.eol();
        for (a, b, c, d, text) in picks {
            buffer.apply_edits(&[Edit::new(Range::new(a, b, c, d), text)]).unwrap();
            let text = buffer.text();
            prop_assert_eq!(text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', eol.as_str()), text);
        }
    }
}

#[test]
fn bug_19872_undo_is_funky() {
    check(
        &["something", " A", "", " B", "something else"],
        &[op(2, 1, 2, 2, &[""]), op(3, 1, 4, 2, &[""])],
        &["something", "A", "B", "something else"],
    );
}

#[test]
fn bug_19872_undo_is_funky_2() {
    check(
        &["something", "A", "B", "something else"],
        &[op(2, 1, 2, 1, &[" "]), op(3, 1, 3, 1, &["", " "])],
        &["something", " A", "", " B", "something else"],
    );
}

#[test]
fn insert_empty_text() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 1, &[""])],
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn last_op_is_no_op() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 2, &[""]), op(4, 1, 4, 1, &[""])],
        &[
            "y First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_text_without_newline_1() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 1, &["foo "])],
        &[
            "foo My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_text_without_newline_2() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 3, 1, 3, &[" foo"])],
        &[
            "My foo First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_one_newline() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 4, 1, 4, &["", ""])],
        &[
            "My ",
            "First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_text_with_one_newline() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 3, 1, 3, &[" new line", "No longer"])],
        &[
            "My new line",
            "No longer First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_text_with_two_newlines() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(
            1,
            3,
            1,
            3,
            &[" new line", "One more line in the middle", "No longer"],
        )],
        &[
            "My new line",
            "One more line in the middle",
            "No longer First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_text_with_many_newlines() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 3, 1, 3, &["", "", "", "", ""])],
        &[
            "My",
            "",
            "",
            "",
            " First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn insert_multiple_newlines() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[
            op(1, 3, 1, 3, &["", "", "", "", ""]),
            op(3, 15, 3, 15, &["a", "b"]),
        ],
        &[
            "My",
            "",
            "",
            "",
            " First Line",
            "\t\tMy Second Line",
            "    Third Linea",
            "b",
            "",
            "1",
        ],
    );
}

#[test]
fn delete_empty_text() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 1, &[""])],
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn delete_text_from_one_line() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 2, &[""])],
        &[
            "y First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn delete_text_from_one_line_2() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 3, &["a"])],
        &[
            "a First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
    );
}

#[test]
fn delete_all_text_from_a_line() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 1, 14, &[""])],
        &["", "\t\tMy Second Line", "    Third Line", "", "1"],
    );
}

#[test]
fn delete_text_from_two_lines() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 4, 2, 6, &[""])],
        &["My Second Line", "    Third Line", "", "1"],
    );
}

#[test]
fn delete_text_from_many_lines() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 4, 3, 5, &[""])],
        &["My Third Line", "", "1"],
    );
}

#[test]
fn delete_everything() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "1",
        ],
        &[op(1, 1, 5, 2, &[""])],
        &[""],
    );
}

#[test]
fn two_unrelated_edits() {
    check(
        &[
            "My First Line",
            "\t\tMy Second Line",
            "    Third Line",
            "",
            "123",
        ],
        &[op(2, 1, 2, 3, &["\t"]), op(3, 1, 3, 5, &[""])],
        &["My First Line", "\tMy Second Line", "Third Line", "", "123"],
    );
}

#[test]
fn two_edits_on_one_line() {
    check(
        &[
            "\t\tfirst\t    ",
            "\t\tsecond line",
            "\tthird line",
            "fourth line",
            "\t\t<!@#fifth#@!>\t\t",
        ],
        &[op(5, 3, 5, 7, &[""]), op(5, 12, 5, 16, &[""])],
        &[
            "\t\tfirst\t    ",
            "\t\tsecond line",
            "\tthird line",
            "fourth line",
            "\t\tfifth\t\t",
        ],
    );
}

#[test]
fn many_edits() {
    check(
        &["{\"x\" : 1}"],
        &[
            op(1, 2, 1, 2, &["\n  "]),
            op(1, 5, 1, 6, &[""]),
            op(1, 9, 1, 9, &["\n"]),
        ],
        &["{", "  \"x\": 1", "}"],
    );
}

#[test]
fn many_edits_reversed() {
    check(
        &["{", "  \"x\": 1", "}"],
        &[
            op(1, 2, 2, 3, &[""]),
            op(2, 6, 2, 6, &[" "]),
            op(2, 9, 3, 1, &[""]),
        ],
        &["{\"x\" : 1}"],
    );
}

#[test]
fn replacing_newlines_1() {
    check(
        &["{", "\"a\": true,", "", "\"b\": true", "}"],
        &[op(1, 2, 2, 1, &["", "\t"]), op(2, 11, 4, 1, &["", "\t"])],
        &["{", "\t\"a\": true,", "\t\"b\": true", "}"],
    );
}

#[test]
fn replacing_newlines_2() {
    check(
        &[
            "some text",
            "some more text",
            "now comes an empty line",
            "",
            "after empty line",
            "and the last line",
        ],
        &[
            op(1, 5, 3, 1, &[" text", "some more text", "some more text"]),
            op(3, 2, 4, 1, &["o more lines", "asd", "asd", "asd"]),
            op(5, 1, 5, 6, &["zzzzzzzz"]),
            op(5, 11, 6, 16, &["1", "2", "3", "4"]),
        ],
        &[
            "some text",
            "some more text",
            "some more textno more lines",
            "asd",
            "asd",
            "asd",
            "zzzzzzzz empt1",
            "2",
            "3",
            "4ne",
        ],
    );
}

#[test]
fn advanced_1() {
    check(
        &[
            " {       \"d\": [",
            "             null",
            "        ] /*comment*/",
            "        ,\"e\": /*comment*/ [null] }",
        ],
        &[
            op(1, 1, 1, 2, &[""]),
            op(1, 3, 1, 10, &["", "  "]),
            op(1, 16, 2, 14, &["", "    "]),
            op(2, 18, 3, 9, &["", "  "]),
            op(3, 22, 4, 9, &[""]),
            op(4, 10, 4, 10, &["", "  "]),
            op(4, 28, 4, 28, &["", "    "]),
            op(4, 32, 4, 32, &["", "  "]),
            op(4, 33, 4, 34, &["", ""]),
        ],
        &[
            "{",
            "  \"d\": [",
            "    null",
            "  ] /*comment*/,",
            "  \"e\": /*comment*/ [",
            "    null",
            "  ]",
            "}",
        ],
    );
}

#[test]
fn advanced_simplified() {
    check(
        &["   abc", " ,def"],
        &[
            op(1, 1, 1, 4, &[""]),
            op(1, 7, 2, 2, &[""]),
            op(2, 3, 2, 3, &["", ""]),
        ],
        &["abc,", "def"],
    );
}

#[test]
fn issue_144() {
    check(
        &[
            "package caddy",
            "",
            "func main() {",
            "\tfmt.Println(\"Hello World! :)\")",
            "}",
            "",
        ],
        &[op(
            1,
            1,
            6,
            1,
            &[
                "package caddy",
                "",
                "import \"fmt\"",
                "",
                "func main() {",
                "\tfmt.Println(\"Hello World! :)\")",
                "}",
                "",
            ],
        )],
        &[
            "package caddy",
            "",
            "import \"fmt\"",
            "",
            "func main() {",
            "\tfmt.Println(\"Hello World! :)\")",
            "}",
            "",
        ],
    );
}

#[test]
fn issue_2586_replacing_selected_end_of_line_with_newline_locks_up_the_document() {
    check(
        &["something", "interesting"],
        &[op(1, 10, 2, 1, &["", ""])],
        &["something", "interesting"],
    );
}

#[test]
fn issue_3980() {
    check(
        &[
            "class A {",
            "    someProperty = false;",
            "    someMethod() {",
            "    this.someMethod();",
            "    }",
            "}",
        ],
        &[
            op(1, 8, 1, 9, &["", ""]),
            op(3, 17, 3, 18, &["", ""]),
            op(3, 18, 3, 18, &["    "]),
            op(4, 5, 4, 5, &["    "]),
        ],
        &[
            "class A",
            "{",
            "    someProperty = false;",
            "    someMethod()",
            "    {",
            "        this.someMethod();",
            "    }",
            "}",
        ],
    );
}

#[test]
fn touching_edits_two_inserts_at_the_same_position() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 1, &["a"]), op(1, 1, 1, 1, &["b"])],
        &["abhello world"],
    );
}

#[test]
fn touching_edits_insert_and_replace_touching() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 1, &["b"]), op(1, 1, 1, 3, &["ab"])],
        &["babllo world"],
    );
}

#[test]
fn touching_edits_two_touching_replaces() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 2, &["H"]), op(1, 2, 1, 3, &["E"])],
        &["HEllo world"],
    );
}

#[test]
fn touching_edits_two_touching_deletes() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 2, &[""]), op(1, 2, 1, 3, &[""])],
        &["llo world"],
    );
}

#[test]
fn touching_edits_insert_and_replace() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 1, &["H"]), op(1, 1, 1, 3, &["e"])],
        &["Hello world"],
    );
}

#[test]
fn touching_edits_replace_and_insert() {
    check(
        &["hello world"],
        &[op(1, 1, 1, 3, &["H"]), op(1, 3, 1, 3, &["e"])],
        &["Hello world"],
    );
}

#[test]
fn auto1() {
    check(
        &["ioe", "", "yjct", "", ""],
        &[op(1, 2, 1, 2, &["b", "r", "fq"]), op(1, 4, 2, 1, &["", ""])],
        &["ib", "r", "fqoe", "", "yjct", "", ""],
    );
}

#[test]
fn auto2() {
    check(
        &["f", "littnhskrq", "utxvsizqnk", "lslqz", "jxn", "gmm"],
        &[
            op(1, 2, 1, 2, &["", "o"]),
            op(2, 4, 2, 4, &["zaq", "avb"]),
            op(2, 5, 6, 2, &["jlr", "zl", "j"]),
        ],
        &["f", "o", "litzaq", "avbtjlr", "zl", "jmm"],
    );
}

#[test]
fn auto3() {
    check(
        &[
            "ofw",
            "qsxmziuvzw",
            "rp",
            "qsnymek",
            "elth",
            "wmgzbwudxz",
            "iwsdkndh",
            "bujlbwb",
            "asuouxfv",
            "xuccnb",
        ],
        &[op(4, 3, 4, 3, &[""])],
        &[
            "ofw",
            "qsxmziuvzw",
            "rp",
            "qsnymek",
            "elth",
            "wmgzbwudxz",
            "iwsdkndh",
            "bujlbwb",
            "asuouxfv",
            "xuccnb",
        ],
    );
}

#[test]
fn auto4() {
    check(
        &["fefymj", "qum", "vmiwxxaiqq", "dz", "lnqdgorosf"],
        &[
            op(1, 3, 1, 5, &["hp"]),
            op(1, 7, 2, 1, &["kcg", "", "mpx"]),
            op(2, 2, 2, 2, &["", "aw", ""]),
            op(2, 2, 2, 2, &["vqr", "mo"]),
            op(4, 2, 5, 3, &["xyc"]),
        ],
        &[
            "fehpmjkcg",
            "",
            "mpxq",
            "aw",
            "vqr",
            "moum",
            "vmiwxxaiqq",
            "dxycqdgorosf",
        ],
    );
}
