//! Ported from VS Code 1.150.0,
//! `src/vs/editor/test/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation).
//!
//! The recorded tests replay inserts and deletes, with mixed line endings, on the buffer and on a
//! plain list of chars, and compare all lines and positions after every step. Upstream compares
//! some of them at the end.

use proptest::prelude::*;

use super::*;

#[derive(Debug, Clone)]
enum Step {
    /// Offset and text.
    Insert(usize, &'static str),
    /// Offset and length.
    Delete(usize, usize),
}
use Step::{Delete, Insert};

fn replay(text: &str, steps: &[Step]) {
    let mut buffer = TextBuffer::from_raw(text, Eol::Lf);
    let mut chars: Vec<char> = text.chars().collect();
    assert_same(&buffer, &chars);
    for step in steps {
        match *step {
            Insert(at, text) => {
                buffer.replace(at, at, text);
                chars.splice(at..at, text.chars());
            }
            Delete(at, len) => {
                let end = (at + len).min(chars.len());
                buffer.replace(at, end, "");
                chars.drain(at..end);
            }
        }
        assert_same(&buffer, &chars);
    }
}

/// Compares everything the buffer says about lines and positions with a simple scan.
fn assert_same(buffer: &TextBuffer, chars: &[char]) {
    assert_eq!(buffer.text(), chars.iter().collect::<String>());
    assert_eq!(buffer.len_chars(), chars.len());

    let mut line = 1;
    let mut start = 0;
    let mut at = 0;
    loop {
        // `at` is the end of the text or a place between two chars, never inside a \r\n.
        let position = Position::new(line, at - start + 1);
        assert_eq!(buffer.position_at(at), position);
        assert_eq!(buffer.offset_at(position), at);

        let break_len = match chars[at..] {
            ['\r', '\n', ..] => 2,
            ['\r' | '\n', ..] => 1,
            [] => 0,
            _ => {
                at += 1;
                continue;
            }
        };
        assert_eq!(
            buffer.line(line),
            chars[start..at].iter().collect::<String>()
        );
        assert_eq!(buffer.line_len(line), at - start);
        if break_len == 0 {
            break;
        }
        if break_len == 2 {
            assert_eq!(buffer.position_at(at + 1), position);
        }
        at += break_len;
        start = at;
        line += 1;
    }
    assert_eq!(buffer.line_count(), line);
}

fn random_step() -> impl Strategy<Value = (bool, f64, usize, String)> {
    (
        prop::bool::weighted(0.6),
        0.0..=1.0,
        0..10usize,
        "[a-cé📚\r\n]{1,100}",
    )
}

proptest! {
    // Each case compares thousands of positions.
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Upstream's "random insert delete" and "random chunks". The first text is long enough for
    /// the rope to need several nodes.
    #[test]
    fn random_inserts_and_deletes(
        text in "[a-cé📚\r\n]{0,2000}",
        steps in prop::collection::vec(random_step(), 1..40),
    ) {
        let mut buffer = TextBuffer::from_raw(&text, Eol::Lf);
        let mut chars: Vec<char> = text.chars().collect();
        for (insert, at, len, text) in steps {
            let at = (at * chars.len() as f64) as usize;
            if insert {
                buffer.replace(at, at, &text);
                chars.splice(at..at, text.chars());
            } else {
                let end = (at + len).min(chars.len());
                buffer.replace(at, end, "");
                chars.drain(at..end);
            }
        }
        assert_same(&buffer, &chars);
    }
}

#[test]
fn inserts_and_deletes_basic_insert_delete() {
    replay(
        "This is a document with some text.",
        &[
            Insert(34, "This is some more text to insert at offset 34."),
            Delete(42, 5),
        ],
    );
}

#[test]
fn inserts_and_deletes_more_inserts() {
    replay(
        "",
        &[
            Insert(0, "AAA"),
            Insert(0, "BBB"),
            Insert(6, "CCC"),
            Insert(5, "DDD"),
        ],
    );
}

#[test]
fn inserts_and_deletes_more_deletes() {
    replay(
        "012345678",
        &[
            Delete(8, 1),
            Delete(0, 1),
            Delete(5, 1),
            Delete(5, 1),
            Delete(0, 5),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_test_1() {
    replay(
        "",
        &[
            Insert(0, "ceLPHmFzvCtFeHkCBej "),
            Insert(8, "gDCEfNYiBUNkSwtvB K "),
            Insert(38, "cyNcHxjNPPoehBJldLS "),
            Insert(59, "ejMx\nOTgWlbpeDExjOk "),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_test_2() {
    replay(
        "",
        &[
            Insert(0, "VgPG "),
            Insert(2, "DdWF "),
            Insert(0, "hUJc "),
            Insert(8, "lQEq "),
            Insert(10, "Gbtp "),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_test_3() {
    replay(
        "",
        &[
            Insert(0, "gYSz"),
            Insert(1, "mDQe"),
            Insert(1, "DTMQ"),
            Insert(2, "GGZB"),
            Insert(12, "wXpq"),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_delete_1() {
    replay(
        "",
        &[
            Insert(0, "vfb"),
            Insert(0, "zRq"),
            Delete(5, 1),
            Insert(1, "UNw"),
            Delete(4, 3),
            Delete(1, 4),
            Delete(0, 1),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_delete_2() {
    replay(
        "",
        &[
            Insert(0, "IDT"),
            Insert(3, "wwA"),
            Insert(3, "Gnr"),
            Delete(6, 3),
            Insert(4, "eHp"),
            Insert(1, "UAi"),
            Insert(2, "FrR"),
            Delete(6, 7),
            Delete(3, 5),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_delete_3() {
    replay(
        "",
        &[
            Insert(0, "PqM"),
            Delete(1, 2),
            Insert(1, "zLc"),
            Insert(0, "MEX"),
            Insert(0, "jZh"),
            Insert(8, "GwQ"),
            Delete(5, 6),
            Insert(4, "ktw"),
            Insert(5, "GVu"),
            Insert(9, "jdm"),
            Insert(15, "na\n"),
            Delete(5, 8),
            Delete(3, 4),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_insert_delete_cr_bug_1() {
    replay(
        "a",
        &[
            Delete(0, 1),
            Insert(0, "\r\r\n\n"),
            Delete(3, 1),
            Insert(2, "\n\n\ra"),
            Delete(4, 3),
            Insert(2, "\na\r\r"),
            Insert(6, "\ra\n\n"),
            Insert(0, "aa\n\n"),
            Insert(5, "\n\na\r"),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_insert_delete_cr_bug_2() {
    replay(
        "a",
        &[
            Insert(1, "\naa\r"),
            Delete(0, 4),
            Insert(1, "\r\r\na"),
            Insert(2, "\n\r\ra"),
            Delete(4, 1),
            Insert(8, "\r\n\r\r"),
            Insert(7, "\n\n\na"),
            Insert(13, "a\n\na"),
            Delete(17, 3),
            Insert(2, "a\ra\n"),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_insert_delete_cr_bug_3() {
    replay(
        "a",
        &[
            Insert(0, "\r\na\r"),
            Delete(2, 3),
            Insert(2, "a\r\n\r"),
            Delete(4, 2),
            Insert(4, "a\n\r\n"),
            Insert(1, "aa\n\r"),
            Insert(7, "\na\r\n"),
            Insert(5, "\n\na\r"),
            Insert(10, "\r\r\n\r"),
            Delete(21, 3),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_insert_delete_cr_bug_4s() {
    replay(
        "a",
        &[
            Delete(0, 1),
            Insert(0, "\naaa"),
            Insert(2, "\n\naa"),
            Delete(1, 4),
            Delete(3, 1),
            Delete(1, 2),
            Delete(0, 1),
            Insert(0, "a\n\n\r"),
            Insert(2, "aa\r\n"),
            Insert(3, "a\naa"),
        ],
    );
}

#[test]
fn inserts_and_deletes_random_insert_delete_cr_bug_5() {
    replay(
        "",
        &[
            Insert(0, "\n\n\n\r"),
            Insert(1, "\n\n\n\r"),
            Insert(2, "\n\r\r\r"),
            Insert(8, "\n\r\n\r"),
            Delete(5, 2),
            Insert(4, "\n\r\r\r"),
            Insert(8, "\n\n\n\r"),
            Delete(0, 7),
            Insert(1, "\r\n\r\r"),
            Insert(15, "\n\r\r\r"),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_basic() {
    replay("1\n2\n3\n4", &[]);
}

#[test]
fn prefix_sum_for_line_feed_append() {
    replay("a\nb\nc\nde", &[Insert(8, "fh\ni\njk")]);
}

#[test]
fn prefix_sum_for_line_feed_insert() {
    replay("a\nb\nc\nde", &[Insert(7, "fh\ni\njk")]);
}

#[test]
fn prefix_sum_for_line_feed_delete() {
    replay("a\nb\nc\ndefh\ni\njk", &[Delete(7, 2)]);
}

#[test]
fn prefix_sum_for_line_feed_add_delete_1() {
    replay("a\nb\nc\nde", &[Insert(8, "fh\ni\njk"), Delete(7, 2)]);
}

#[test]
fn prefix_sum_for_line_feed_insert_random_bug_1_prefixsumcomputer_removevalues_start_cnt_cnt_is_1_based()
 {
    replay(
        "",
        &[
            Insert(0, " ZX \n Z\nZ\n YZ\nY\nZXX "),
            Insert(14, "X ZZ\nYZZYZXXY Y XY\n "),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_insert_random_bug_2_prefixsumcomputer_initialize_does_not_do_deep_copy_of_uint32array()
 {
    replay(
        "",
        &[
            Insert(0, "ZYZ\nYY XY\nX \nZ Y \nZ "),
            Insert(3, "XXY \n\nY Y YYY  ZYXY "),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_delete_random_bug_1_i_forgot_to_update_the_linefeedcnt_when_deletion_is_on_one_single_piece()
 {
    replay(
        "",
        &[
            Insert(0, "ba\na\nca\nba\ncbab\ncaa "),
            Insert(13, "cca\naabb\ncac\nccc\nab "),
            Delete(5, 8),
            Delete(30, 2),
            Insert(24, "cbbacccbac\nbaaab\n\nc "),
            Delete(29, 3),
            Delete(23, 9),
            Delete(21, 5),
            Delete(30, 3),
            Insert(3, "cb\nac\nc\n\nacc\nbb\nb\nc "),
            Delete(19, 5),
            Insert(18, "\nbb\n\nacbc\ncbb\nc\nbb\n "),
            Insert(65, "cbccbac\nbc\n\nccabba\n "),
            Insert(77, "a\ncacb\n\nac\n\n\n\n\nabab "),
            Delete(30, 9),
            Insert(45, "b\n\nc\nba\n\nbbbba\n\naa\n "),
            Insert(82, "ab\nbb\ncabacab\ncbc\na "),
            Delete(123, 9),
            Delete(71, 2),
            Insert(33, "acaa\nacb\n\naa\n\nc\n\n\n\n "),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_delete_random_bug_rb_tree_1() {
    replay(
        "",
        &[
            Insert(0, "YXXZ\n\nYY\n"),
            Delete(0, 5),
            Insert(0, "ZXYY\nX\nZ\n"),
            Insert(10, "\nXY\nYXYXY"),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_delete_random_bug_rb_tree_2() {
    replay(
        "",
        &[
            Insert(0, "YXXZ\n\nYY\n"),
            Insert(0, "ZXYY\nX\nZ\n"),
            Insert(10, "\nXY\nYXYXY"),
            Insert(8, "YZXY\nZ\nYX"),
            Insert(12, "XX\nXXYXYZ"),
            Delete(0, 4),
        ],
    );
}

#[test]
fn prefix_sum_for_line_feed_delete_random_bug_rb_tree_3() {
    replay(
        "",
        &[
            Insert(0, "YXXZ\n\nYY\n"),
            Delete(7, 2),
            Delete(6, 1),
            Delete(0, 5),
            Insert(0, "ZXYY\nX\nZ\n"),
            Insert(10, "\nXY\nYXYXY"),
            Insert(8, "YZXY\nZ\nYX"),
            Insert(12, "XX\nXXYXYZ"),
            Delete(0, 4),
            Delete(30, 3),
        ],
    );
}

#[test]
fn offset_2_position_random_tests_bug_1() {
    replay(
        "",
        &[
            Insert(0, "huuyYzUfKOENwGgZLqn "),
            Delete(18, 2),
            Delete(3, 1),
            Delete(12, 4),
            Insert(3, "hMbnVEdTSdhLlPevXKF "),
            Delete(22, 8),
            Insert(4, "S umSnYrqOmOAV\nEbZJ "),
        ],
    );
}

#[test]
fn get_text_in_range_getcontentinrange() {
    replay("a\nb\nc\nde", &[Insert(8, "fh\ni\njk"), Delete(7, 2)]);
}

#[test]
fn get_text_in_range_random_test_value_in_range() {
    replay(
        "",
        &[
            Insert(0, "ZXXY"),
            Insert(1, "XZZY"),
            Insert(5, "\nX\n\n"),
            Insert(3, "\nXX\n"),
            Insert(12, "YYYX"),
        ],
    );
}

#[test]
fn get_text_in_range_random_test_value_in_range_exception() {
    replay(
        "",
        &[
            Insert(0, "XZ\nZ"),
            Delete(0, 3),
            Delete(0, 1),
            Insert(0, "ZYX\n"),
            Delete(0, 4),
        ],
    );
}

#[test]
fn get_text_in_range_random_tests_bug_1() {
    replay(
        "",
        &[
            Insert(0, "huuyYzUfKOENwGgZLqn "),
            Delete(18, 2),
            Delete(3, 1),
            Delete(12, 4),
            Insert(3, "hMbnVEdTSdhLlPevXKF "),
            Delete(22, 8),
            Insert(4, "S umSnYrqOmOAV\nEbZJ "),
        ],
    );
}

#[test]
fn get_text_in_range_random_tests_bug_2() {
    replay(
        "",
        &[
            Insert(0, "xfouRDZwdAHjVXJAMV\n "),
            Insert(16, "dBGndxpFZBEAIKykYYx "),
            Delete(7, 6),
            Delete(9, 7),
            Delete(17, 6),
            Delete(0, 4),
            Insert(9, "qvEFXCNvVkWgvykahYt "),
            Delete(4, 6),
            Insert(11, "OcSChUYT\nzPEBOpsGmR "),
            Insert(15, "KJCozaXTvkE\nxnqAeTz "),
        ],
    );
}

#[test]
fn get_text_in_range_get_line_content() {
    replay("1", &[Insert(1, "2")]);
}

#[test]
fn get_text_in_range_get_line_content_basic() {
    replay("1\n2\n3\n4", &[]);
}

#[test]
fn get_text_in_range_get_line_content_after_inserts_deletes() {
    replay("a\nb\nc\nde", &[Insert(8, "fh\ni\njk"), Delete(7, 2)]);
}

#[test]
fn get_text_in_range_random_1() {
    replay(
        "",
        &[
            Insert(0, "J eNnDzQpnlWyjmUu\ny "),
            Insert(0, "QPEeRAQmRwlJqtZSWhQ "),
            Delete(5, 1),
        ],
    );
}

#[test]
fn get_text_in_range_random_2() {
    replay(
        "",
        &[
            Insert(0, "DZoQ tglPCRHMltejRI "),
            Insert(10, "JRXiyYqJ qqdcmbfkKX "),
            Delete(16, 3),
            Delete(25, 1),
            Insert(18, "vH\nNlvfqQJPm\nSFkhMc "),
        ],
    );
}

#[test]
fn crlf_delete_cr_in_crlf_1() {
    replay("", &[Insert(0, "a\r\nb"), Delete(0, 2)]);
}

#[test]
fn crlf_delete_cr_in_crlf_2() {
    replay("", &[Insert(0, "a\r\nb"), Delete(2, 2)]);
}

#[test]
fn crlf_random_bug_1() {
    replay(
        "",
        &[
            Insert(0, "\n\n\r\r"),
            Insert(1, "\r\n\r\n"),
            Delete(5, 3),
            Delete(2, 3),
        ],
    );
}

#[test]
fn crlf_random_bug_2() {
    replay(
        "",
        &[Insert(0, "\n\r\n\r"), Insert(2, "\n\r\r\r"), Delete(4, 1)],
    );
}

#[test]
fn crlf_random_bug_3() {
    replay(
        "",
        &[
            Insert(0, "\n\n\n\r"),
            Delete(2, 2),
            Delete(0, 2),
            Insert(0, "\r\r\r\r"),
            Insert(2, "\r\n\r\r"),
            Insert(3, "\r\r\r\n"),
        ],
    );
}

#[test]
fn crlf_random_bug_4() {
    replay(
        "",
        &[
            Insert(0, "\n\n\n\n"),
            Delete(3, 1),
            Insert(1, "\r\r\r\r"),
            Insert(6, "\r\n\n\r"),
            Delete(5, 3),
        ],
    );
}

#[test]
fn crlf_random_bug_5() {
    replay(
        "",
        &[
            Insert(0, "\n\n\n\n"),
            Delete(3, 1),
            Insert(0, "\n\r\r\n"),
            Insert(4, "\n\r\r\n"),
            Delete(4, 3),
            Insert(5, "\r\r\n\r"),
            Insert(12, "\n\n\n\r"),
            Insert(5, "\r\r\r\n"),
            Insert(20, "\n\n\r\n"),
        ],
    );
}

#[test]
fn crlf_random_bug_6() {
    replay(
        "",
        &[
            Insert(0, "\n\r\r\n"),
            Insert(4, "\r\n\n\r"),
            Insert(3, "\r\n\n\n"),
            Delete(4, 8),
            Insert(4, "\r\n\n\r"),
            Insert(0, "\r\n\n\r"),
            Delete(4, 0),
            Delete(8, 4),
        ],
    );
}

#[test]
fn crlf_random_bug_8() {
    replay(
        "",
        &[
            Insert(0, "\r\n\n\r"),
            Delete(1, 0),
            Insert(3, "\n\n\n\r"),
            Insert(7, "\n\n\r\n"),
        ],
    );
}

#[test]
fn crlf_random_bug_7() {
    replay(
        "",
        &[
            Insert(0, "\r\r\n\n"),
            Insert(4, "\r\n\n\r"),
            Insert(7, "\n\r\r\r"),
            Insert(11, "\n\n\r\n"),
        ],
    );
}

#[test]
fn crlf_random_bug_10() {
    replay(
        "",
        &[
            Insert(0, "qneW"),
            Insert(0, "YhIl"),
            Insert(0, "qdsm"),
            Delete(7, 0),
            Insert(12, "iiPv"),
            Insert(9, "V\rSA"),
        ],
    );
}

#[test]
fn crlf_random_bug_9() {
    replay(
        "",
        &[
            Insert(0, "\n\n\n\n"),
            Insert(3, "\n\r\n\r"),
            Insert(2, "\n\r\n\n"),
            Insert(0, "\n\n\r\r"),
            Insert(3, "\r\r\r\r"),
            Insert(3, "\n\n\r\r"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_delete_cr_in_crlf_1() {
    replay("a\r\nb", &[Delete(2, 2)]);
}

#[test]
fn centralized_linestarts_with_crlf_delete_cr_in_crlf_2() {
    replay("a\r\nb", &[Delete(0, 2)]);
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_1() {
    replay(
        "\n\n\r\r",
        &[Insert(1, "\r\n\r\n"), Delete(5, 3), Delete(2, 3)],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_2() {
    replay("\n\r\n\r", &[Insert(2, "\n\r\r\r"), Delete(4, 1)]);
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_3() {
    replay(
        "\n\n\n\r",
        &[
            Delete(2, 2),
            Delete(0, 2),
            Insert(0, "\r\r\r\r"),
            Insert(2, "\r\n\r\r"),
            Insert(3, "\r\r\r\n"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_4() {
    replay(
        "\n\n\n\n",
        &[
            Delete(3, 1),
            Insert(1, "\r\r\r\r"),
            Insert(6, "\r\n\n\r"),
            Delete(5, 3),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_5() {
    replay(
        "\n\n\n\n",
        &[
            Delete(3, 1),
            Insert(0, "\n\r\r\n"),
            Insert(4, "\n\r\r\n"),
            Delete(4, 3),
            Insert(5, "\r\r\n\r"),
            Insert(12, "\n\n\n\r"),
            Insert(5, "\r\r\r\n"),
            Insert(20, "\n\n\r\n"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_6() {
    replay(
        "\n\r\r\n",
        &[
            Insert(4, "\r\n\n\r"),
            Insert(3, "\r\n\n\n"),
            Delete(4, 8),
            Insert(4, "\r\n\n\r"),
            Insert(0, "\r\n\n\r"),
            Delete(4, 0),
            Delete(8, 4),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_7() {
    replay(
        "\r\n\n\r",
        &[Delete(1, 0), Insert(3, "\n\n\n\r"), Insert(7, "\n\n\r\n")],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_8() {
    replay(
        "\r\r\n\n",
        &[
            Insert(4, "\r\n\n\r"),
            Insert(7, "\n\r\r\r"),
            Insert(11, "\n\n\r\n"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_9() {
    replay(
        "qneW",
        &[
            Insert(0, "YhIl"),
            Insert(0, "qdsm"),
            Delete(7, 0),
            Insert(12, "iiPv"),
            Insert(9, "V\rSA"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_bug_10() {
    replay(
        "\n\n\n\n",
        &[
            Insert(3, "\n\r\n\r"),
            Insert(2, "\n\r\n\n"),
            Insert(0, "\n\n\r\r"),
            Insert(3, "\r\r\r\r"),
            Insert(3, "\n\n\r\r"),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_chunk_bug_1() {
    replay(
        "\n\r\r\n\n\n\r\n\r",
        &[Delete(0, 2), Insert(1, "\r\r\n\n"), Insert(7, "\r\r\r\r")],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_chunk_bug_2() {
    replay(
        "\n\r\n\n\n\r\n\r\n\r\r\n\n\n\r\r\n\r\n",
        &[
            Insert(16, "\r\n\r\r"),
            Insert(13, "\n\n\r\r"),
            Insert(19, "\n\n\r\n"),
            Delete(5, 0),
            Delete(11, 2),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_chunk_bug_3() {
    replay(
        "\r\n\n\n\n\n\n\r\n",
        &[
            Insert(4, "\n\n\r\n\r\r\n\n\r"),
            Delete(4, 4),
            Insert(11, "\r\n\r\n\n\r\r\n\n"),
            Delete(1, 2),
        ],
    );
}

#[test]
fn centralized_linestarts_with_crlf_random_chunk_bug_4() {
    replay("\n\r\n\r", &[Insert(4, "\n\n\r\n"), Insert(3, "\r\n\n\n")]);
}

#[test]
fn random_is_unsupervised_splitting_large_change_buffer() {
    replay(
        "",
        &[
            Insert(0, "WUZ\nXVZY\n"),
            Insert(8, "\r\r\nZXUWVW"),
            Delete(10, 7),
            Delete(10, 1),
            Insert(4, "VX\r\r\nWZVZ"),
            Delete(11, 3),
            Delete(12, 4),
            Delete(8, 0),
            Delete(10, 2),
            Insert(0, "VZXXZYZX\r"),
        ],
    );
}

#[test]
fn search_offset_cache_render_white_space_exception() {
    replay(
        "class Name{\n\t\n\t\t\tget() {\n\n\t\t\t}\n\t\t}",
        &[
            Insert(12, "s"),
            Insert(13, "e"),
            Insert(14, "t"),
            Insert(15, "()"),
            Delete(16, 1),
            Insert(17, "()"),
            Delete(18, 1),
            Insert(18, "}"),
            Insert(12, "\n"),
            Delete(12, 1),
            Delete(18, 1),
            Insert(18, "}"),
            Delete(17, 2),
            Delete(16, 1),
            Insert(16, ")"),
            Delete(15, 2),
        ],
    );
}

#[test]
fn search_offset_cache_line_breaks_replacement_is_not_necessary_when_eol_is_normalized() {
    replay("abc", &[Insert(3, "def\nabc")]);
}

#[test]
fn search_offset_cache_line_breaks_replacement_is_not_necessary_when_eol_is_normalized_2() {
    replay("abc\n", &[Insert(4, "def\nabc")]);
}

#[test]
fn search_offset_cache_line_breaks_replacement_is_not_necessary_when_eol_is_normalized_3() {
    replay("abc\n", &[Insert(2, "def\nabc")]);
}

#[test]
fn search_offset_cache_line_breaks_replacement_is_not_necessary_when_eol_is_normalized_4() {
    replay("abc\n", &[Insert(3, "def\nabc")]);
}
