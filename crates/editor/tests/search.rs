//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model/textModelSearch.test.ts` and the
//! "chunk based search" suite of `pieceTreeTextBuffer.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation). Columns count chars, so the tests around emoji have other columns than upstream.

use buffer::{Edit, Eol, Position, Range, TextBuffer};
use editor::{
    EditorOptions, FindMatch, SearchParams, find_matches, find_next_match, find_previous_match,
    is_multiline_regex_source,
};

fn separators() -> String {
    EditorOptions::default().word_separators
}

fn found(range: [usize; 4]) -> FindMatch {
    FindMatch {
        range: Range::new(range[0], range[1], range[2], range[3]),
        matches: None,
    }
}

fn captured(range: [usize; 4], matches: &[&str]) -> FindMatch {
    FindMatch {
        range: Range::new(range[0], range[1], range[2], range[3]),
        matches: Some(matches.iter().map(|m| m.to_string()).collect()),
    }
}

fn whole(buffer: &TextBuffer) -> Range {
    let last = buffer.line_count();
    Range::new(1, 1, last, buffer.line_max_column(last))
}

#[track_caller]
fn check_buffer(buffer: &TextBuffer, params: &SearchParams, expected: &[FindMatch]) {
    let actual = find_matches(buffer, params, &[whole(buffer)], false, 1000);
    assert_eq!(actual, expected, "find_matches");

    let first = find_next_match(buffer, params, Position::new(1, 1), false);
    assert_eq!(first.as_ref(), expected.first(), "find_next_match from 1,1");
    for expected in expected {
        let start = expected.range.start;
        let actual = find_next_match(buffer, params, start, false);
        assert_eq!(
            actual.as_ref(),
            Some(expected),
            "find_next_match from {start:?}"
        );
    }

    let end = whole(buffer).end;
    let last = find_previous_match(buffer, params, end, false);
    assert_eq!(
        last.as_ref(),
        expected.last(),
        "find_previous_match from the end"
    );
    for expected in expected {
        let start = expected.range.end;
        let actual = find_previous_match(buffer, params, start, false);
        assert_eq!(
            actual.as_ref(),
            Some(expected),
            "find_previous_match from {start:?}"
        );
    }
}

/// The same with `\n` and with `\r\n` between the lines.
#[track_caller]
fn check(
    text: &str,
    search: &str,
    is_regex: bool,
    match_case: bool,
    separators: Option<&str>,
    expected: &[[usize; 4]],
) {
    let expected: Vec<FindMatch> = expected.iter().copied().map(found).collect();
    let params = SearchParams::new(search, is_regex, match_case, separators);
    let mut buffer = TextBuffer::new(text, Eol::Lf);
    check_buffer(&buffer, &params, &expected);
    buffer.set_eol(Eol::CrLf);
    check_buffer(&buffer, &params, &expected);
}

const REGULAR_TEXT: &str =
    "This is some foo - bar text which contains foo and bar - as in Barcelona.
Now it begins a word fooBar and now it is caps Foo-isn't this great?
And here's a dull line with nothing interesting in it
It is also interesting if it's part of a word like amazingFooBar
Again nothing interesting here";

#[test]
fn simple_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        false,
        None,
        &[
            [1, 14, 1, 17],
            [1, 44, 1, 47],
            [2, 22, 2, 25],
            [2, 48, 2, 51],
            [4, 59, 4, 62],
        ],
    );
}

#[test]
fn case_sensitive_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        true,
        None,
        &[[1, 14, 1, 17], [1, 44, 1, 47], [2, 22, 2, 25]],
    );
}

#[test]
fn whole_words_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        false,
        Some(&separators()),
        &[[1, 14, 1, 17], [1, 44, 1, 47], [2, 48, 2, 51]],
    );
}

#[test]
fn line_start_find() {
    check(
        REGULAR_TEXT,
        "^",
        true,
        false,
        None,
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
        ],
    );
}

#[test]
fn line_end_find() {
    check(
        REGULAR_TEXT,
        "$",
        true,
        false,
        None,
        &[
            [1, 74, 1, 74],
            [2, 69, 2, 69],
            [3, 54, 3, 54],
            [4, 65, 4, 65],
            [5, 31, 5, 31],
        ],
    );
}

#[test]
fn any_find() {
    check(
        REGULAR_TEXT,
        ".*",
        true,
        false,
        None,
        &[
            [1, 1, 1, 74],
            [2, 1, 2, 69],
            [3, 1, 3, 54],
            [4, 1, 4, 65],
            [5, 1, 5, 31],
        ],
    );
}

#[test]
fn empty_line_find() {
    check(
        "This is some foo - bar text which contains foo and bar - as in Barcelona.\n\nAnd here's a dull line with nothing interesting in it\n\nAgain nothing interesting here",
        "^$",
        true,
        false,
        None,
        &[[2, 1, 2, 1], [4, 1, 4, 1]],
    );
}

const JUST_SOME_TEXT: &str =
    "Just some text text\nJust some text text\nsome text again\nagain some text";

#[test]
fn multiline_find_1() {
    check(
        JUST_SOME_TEXT,
        r"text\n",
        true,
        false,
        None,
        &[[1, 16, 2, 1], [2, 16, 3, 1]],
    );
}

#[test]
fn multiline_find_2() {
    check(
        JUST_SOME_TEXT,
        r"text\nJust",
        true,
        false,
        None,
        &[[1, 16, 2, 5]],
    );
}

#[test]
fn multiline_find_3() {
    check(
        JUST_SOME_TEXT,
        r"\nagain",
        true,
        false,
        None,
        &[[3, 16, 4, 6]],
    );
}

#[test]
fn multiline_find_4() {
    check(
        JUST_SOME_TEXT,
        r".*\nJust.*\n",
        true,
        false,
        None,
        &[[1, 1, 3, 1]],
    );
}

#[test]
fn multiline_find_with_line_beginning_regex() {
    check(
        "if\nelse\n\nif\nelse",
        r"^if\nelse",
        true,
        false,
        None,
        &[[1, 1, 2, 5], [4, 1, 5, 5]],
    );
}

#[test]
fn matching_empty_lines_using_boundary_expression() {
    check(
        "if\n\nelse\n  \nif\n \nelse",
        r"^\s*$\n",
        true,
        false,
        None,
        &[[2, 1, 3, 1], [4, 1, 5, 1], [6, 1, 7, 1]],
    );
}

#[test]
fn matching_lines_starting_with_a_and_ending_with_b() {
    check(
        "a if b\na\nab\neb",
        "^a.*b$",
        true,
        false,
        None,
        &[[1, 1, 1, 7], [3, 1, 3, 3]],
    );
}

#[test]
fn multiline_find_with_line_ending_regex() {
    check(
        "if\nelse\n\nif\nelseif\nelse",
        r"if\nelse$",
        true,
        false,
        None,
        &[[1, 1, 2, 5], [5, 5, 6, 5]],
    );
}

#[test]
fn issue_4836_whole_lines() {
    check(
        "Just some text text\n\nsome text again\n\nagain some text",
        "^.*$",
        true,
        false,
        None,
        &[
            [1, 1, 1, 20],
            [2, 1, 2, 1],
            [3, 1, 3, 16],
            [4, 1, 4, 1],
            [5, 1, 5, 16],
        ],
    );
}

#[test]
fn multiline_find_for_non_regex_string() {
    check(
        "Just some text text\nsome text text\nsome text again\nagain some text\nbut not some",
        "text\nsome",
        false,
        false,
        None,
        &[[1, 16, 2, 5], [2, 11, 3, 5]],
    );
}

#[test]
fn issue_3623_whole_words_of_non_latin_characters() {
    check(
        "я\nкомпилятор\nобфускация\n:я-я",
        "я",
        false,
        false,
        Some(&separators()),
        &[[1, 1, 1, 2], [4, 2, 4, 3], [4, 4, 4, 5]],
    );
}

#[test]
fn issue_27459_whole_words_regression() {
    check(
        "this._register(this._textAreaInput.onKeyDown((e: IKeyboardEvent) => {\n\tthis._viewController.emitKeyDown(e);\n}));",
        "((e: ",
        false,
        false,
        Some(&separators()),
        &[[1, 45, 1, 50]],
    );
}

#[test]
fn issue_27594_search_results_disappear() {
    check(
        "this.server.listen(0);",
        "listen(",
        false,
        false,
        Some(&separators()),
        &[[1, 13, 1, 20]],
    );
}

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text, Eol::Lf)
}

#[track_caller]
fn next(
    buffer: &TextBuffer,
    params: &SearchParams,
    from: Position,
    expected: [usize; 4],
) -> Position {
    let actual = find_next_match(buffer, params, from, false).unwrap();
    assert_eq!(actual, found(expected));
    actual.range.end
}

#[test]
fn find_next_match_without_regex() {
    let buffer = buffer("line line one\nline two\nthree");
    let params = SearchParams::new("line", false, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [1, 6, 1, 10]);
    let end = next(&buffer, &params, Position::new(1, 3), [1, 6, 1, 10]);
    let end = next(&buffer, &params, end, [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_regex() {
    let buffer = buffer("line one\nline two\nthree");
    let params = SearchParams::new("^line", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [2, 1, 2, 5]);
    let end = next(&buffer, &params, Position::new(1, 3), [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_regex_and_repeated_beginnings() {
    let buffer = buffer("line line one\nline two\nthree");
    let params = SearchParams::new("^line", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [2, 1, 2, 5]);
    let end = next(&buffer, &params, Position::new(1, 3), [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_multiline_regex_and_repeated_beginnings() {
    let buffer = buffer("line line one\nline two\nline three\nline four");
    let params = SearchParams::new(r"^line.*\nline", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 2, 5]);
    next(&buffer, &params, end, [3, 1, 4, 5]);
    next(&buffer, &params, Position::new(2, 1), [2, 1, 3, 5]);
}

#[test]
fn find_next_match_with_ending_boundary_regex() {
    let buffer = buffer("one line line\ntwo line\nthree");
    let params = SearchParams::new("line$", true, false, None);
    next(&buffer, &params, Position::new(1, 1), [1, 10, 1, 14]);
    let end = next(&buffer, &params, Position::new(1, 4), [1, 10, 1, 14]);
    let end = next(&buffer, &params, end, [2, 5, 2, 9]);
    next(&buffer, &params, end, [1, 10, 1, 14]);
}

const LINES: &str = "one line line\ntwo line\nthree";

#[test]
fn find_matches_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    let groups = ["line", "line", "in"];
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 5, 1, 9], &groups),
            captured([1, 10, 1, 14], &groups),
            captured([2, 5, 2, 9], &groups),
        ]
    );
}

#[test]
fn find_matches_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    let groups = ["line\n", "line", "in"];
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 10, 2, 1], &groups),
            captured([2, 5, 3, 1], &groups),
        ]
    );
}

#[test]
fn find_next_match_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([1, 5, 1, 9], &["line", "line", "in"]))
    );
}

#[test]
fn find_next_match_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([1, 10, 2, 1], &["line\n", "line", "in"]))
    );
}

#[test]
fn find_previous_match_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    assert_eq!(
        find_previous_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([2, 5, 2, 9], &["line", "line", "in"]))
    );
}

#[test]
fn find_previous_match_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    assert_eq!(
        find_previous_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([2, 5, 3, 1], &["line\n", "line", "in"]))
    );
}

const CRLF_TEXT: &str = "a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni";

#[test]
fn a_line_feed_matches_crlf() {
    let buffer = buffer(CRLF_TEXT);
    assert_eq!(buffer.eol(), Eol::CrLf);
    let first = |search: &str| {
        let params = SearchParams::new(search, true, false, None);
        find_matches(&buffer, &params, &[whole(&buffer)], true, 1000).remove(0)
    };
    assert_eq!(first(r"h\n"), captured([8, 1, 9, 1], &["h\n"]));
    assert_eq!(first(r"g\nh\n"), captured([7, 1, 9, 1], &["g\nh\n"]));
    assert_eq!(first(r"\ni"), captured([8, 2, 9, 2], &["\ni"]));
}

#[test]
fn a_carriage_return_can_never_be_found() {
    let buffer = buffer(CRLF_TEXT);
    let params = SearchParams::new(r"\r\n", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        None
    );
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 1000),
        []
    );
}

/// The pattern, the flags, whether there are word separators and the plain search.
#[track_caller]
fn check_parse(
    search: &str,
    is_regex: bool,
    match_case: bool,
    separators: Option<&str>,
    expected: Option<(&str, &str, Option<&str>)>,
) {
    let actual = SearchParams::new(search, is_regex, match_case, separators).parse();
    let Some((source, flags, simple)) = expected else {
        assert!(actual.is_none());
        return;
    };
    let actual = actual.unwrap();
    assert_eq!(actual.source, source);
    assert_eq!(actual.flags, flags);
    assert_eq!(actual.simple_search.as_deref(), simple);
    assert_eq!(actual.word_separators.is_some(), separators.is_some());
}

#[test]
fn parse_invalid() {
    check_parse("", true, true, Some(&separators()), None);
    check_parse("(", true, false, None, None);
}

#[test]
fn parse_non_regex() {
    let words = Some(separators());
    let words = words.as_deref();
    check_parse("foo", false, false, None, Some(("foo", "giu", None)));
    check_parse("foo", false, false, words, Some(("foo", "giu", None)));
    check_parse("foo", false, true, None, Some(("foo", "gu", Some("foo"))));
    check_parse("foo", false, true, words, Some(("foo", "gu", Some("foo"))));
    check_parse(r"foo\n", false, false, None, Some((r"foo\\n", "giu", None)));
    check_parse(
        r"foo\\n",
        false,
        false,
        None,
        Some((r"foo\\\\n", "giu", None)),
    );
    check_parse(r"foo\r", false, false, None, Some((r"foo\\r", "giu", None)));
    check_parse(
        r"foo\\r",
        false,
        false,
        None,
        Some((r"foo\\\\r", "giu", None)),
    );
}

#[test]
fn parse_regex() {
    let words = Some(separators());
    let words = words.as_deref();
    check_parse("foo", true, false, None, Some(("foo", "giu", None)));
    check_parse("foo", true, false, words, Some(("foo", "giu", None)));
    check_parse("foo", true, true, None, Some(("foo", "gu", None)));
    check_parse("foo", true, true, words, Some(("foo", "gu", None)));
    check_parse(r"foo\n", true, false, None, Some((r"foo\n", "gimu", None)));
    check_parse(r"foo\\n", true, false, None, Some((r"foo\\n", "giu", None)));
    check_parse(r"foo\r", true, false, None, Some((r"foo\r", "gimu", None)));
    check_parse(r"foo\\r", true, false, None, Some((r"foo\\r", "giu", None)));
}

#[test]
fn issue_53415_non_word_matches_a_line_break() {
    check(
        "text\n180702-\n180703-180704",
        r"\d{6}-\W",
        true,
        false,
        None,
        &[[2, 1, 3, 1]],
    );
    let expected = [[1, 5, 1, 6], [1, 10, 1, 11], [1, 15, 2, 1], [2, 1, 3, 1]];
    check(
        "Just some text\n\nJust",
        r"\W",
        true,
        false,
        None,
        &expected,
    );
    // The line break does not matter: a search always runs over lines joined with \n.
    check(
        "Just some text\r\n\r\nJust",
        r"\W",
        true,
        false,
        None,
        &expected,
    );
    check(
        "Just some text\n\tJust\nJust",
        r"\W",
        true,
        false,
        None,
        &[
            [1, 5, 1, 6],
            [1, 10, 1, 11],
            [1, 15, 2, 1],
            [2, 1, 2, 2],
            [2, 6, 3, 1],
        ],
    );
    // A line break is one character that is not part of a word, even \r\n.
    let expected = [[1, 5, 1, 7], [1, 16, 3, 1]];
    check(
        "Just  some text\n\nJust",
        r"\W{2}",
        true,
        false,
        None,
        &expected,
    );
    check(
        "Just  some text\r\n\r\nJust",
        r"\W{2}",
        true,
        false,
        None,
        &expected,
    );
}

#[test]
fn simple_find_using_unicode_escape_sequences() {
    check(
        REGULAR_TEXT,
        r"\u{0066}\u006f\u006F",
        true,
        false,
        None,
        &[
            [1, 14, 1, 17],
            [1, 44, 1, 47],
            [2, 22, 2, 25],
            [2, 48, 2, 51],
            [4, 59, 4, 62],
        ],
    );
}

#[test]
fn multiline_regex_sources() {
    assert!(!is_multiline_regex_source("foo"));
    assert!(!is_multiline_regex_source(""));
    assert!(!is_multiline_regex_source(r"foo\sbar"));
    assert!(!is_multiline_regex_source(r"\\notnewline"));

    assert!(is_multiline_regex_source(r"foo\nbar"));
    assert!(is_multiline_regex_source(r"foo\nbar\s"));
    assert!(is_multiline_regex_source(r"foo\r\n"));
    assert!(is_multiline_regex_source(r"\n"));
    assert!(is_multiline_regex_source(r"foo\W"));
    assert!(is_multiline_regex_source("foo\n"));
    assert!(is_multiline_regex_source("foo\r\n"));
}

#[test]
fn multiline_regex_sources_of_real_patterns() {
    for pattern in [r"MARK:\s*(?<label>.*)$", "^// Header$", r"\s*[-=]+\s*"] {
        assert!(!is_multiline_regex_source(pattern), "{pattern}");
    }
    for pattern in [
        r"^// =+\n^// (?<label>[^\n]+?)\n^// =+$",
        r"header\r\nfooter",
        r"start\r|\nend",
        "top\nmiddle\r\nbottom",
    ] {
        assert!(is_multiline_regex_source(pattern), "{pattern}");
    }
}

#[test]
fn issue_74715_empty_digits_do_not_stop_the_search() {
    let buffer = buffer("10.243.30.10");
    let params = SearchParams::new(r"\d*", true, false, None);
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 1, 1, 3], &["10"]),
            captured([1, 3, 1, 3], &[""]),
            captured([1, 4, 1, 7], &["243"]),
            captured([1, 7, 1, 7], &[""]),
            captured([1, 8, 1, 10], &["30"]),
            captured([1, 10, 1, 10], &[""]),
            captured([1, 11, 1, 13], &["10"]),
        ]
    );
}

#[test]
fn issue_100134_empty_matches_step_over_whole_characters() {
    // 1, a laptop, 1: no match inside the laptop. Upstream's columns count UTF-16 units: 4 and 5.
    check(
        "1\u{1F4BB}1",
        "()",
        true,
        false,
        None,
        &[[1, 1, 1, 1], [1, 2, 1, 2], [1, 3, 1, 3], [1, 4, 1, 4]],
    );
    // A hacker cat: a cat face, a zero width joiner and a laptop. Matches between them.
    check(
        "1\u{1F431}\u{200D}\u{1F4BB}1",
        "()",
        true,
        false,
        None,
        &[
            [1, 1, 1, 1],
            [1, 2, 1, 2],
            [1, 3, 1, 3],
            [1, 4, 1, 4],
            [1, 5, 1, 5],
            [1, 6, 1, 6],
        ],
    );
}

// "chunk based search" of pieceTreeTextBuffer.test.ts. VS Code searches the pieces of its piece
// table there; here the same searches run on a buffer after the same edits.

/// Replaces `length` chars at a char offset.
fn splice(buffer: &mut TextBuffer, offset: usize, length: usize, text: &str) {
    let range = Range::between(
        buffer.position_at(offset),
        buffer.position_at(offset + length),
    );
    buffer.apply_edits(&[Edit::new(range, text)]).unwrap();
}

fn search_in(
    buffer: &TextBuffer,
    search: &str,
    separators: Option<&str>,
    range: [usize; 4],
) -> Vec<Range> {
    let params = SearchParams::new(search, false, false, separators);
    let range = Range::new(range[0], range[1], range[2], range[3]);
    let found = find_matches(buffer, &params, &[range], true, 1000);
    found.into_iter().map(|found| found.range).collect()
}

#[test]
fn issue_45892_an_empty_buffer_is_searched() {
    let mut buffer = buffer("");
    splice(&mut buffer, 0, 1, "");
    assert_eq!(search_in(&buffer, "abc", Some(",./"), [1, 1, 1, 1]), []);
}

#[test]
fn issue_45770_matches_stay_in_their_line() {
    let mut buffer = buffer(
        "balabalababalabalababalabalaba\nbalabalababalabalababalabalaba\n\n* [ ] task1\n* [x] task2 balabalaba\n* [ ] task 3",
    );
    splice(&mut buffer, 0, 62, "");
    splice(&mut buffer, 16, 1, "");
    splice(&mut buffer, 16, 0, " ");
    assert_eq!(
        search_in(&buffer, "[", Some(",./"), [1, 1, 4, 13]),
        [
            Range::new(2, 3, 2, 4),
            Range::new(3, 3, 3, 4),
            Range::new(4, 3, 4, 4)
        ]
    );
}

#[test]
fn searching_from_the_middle() {
    let mut buffer = buffer("def\ndbcabc");
    splice(&mut buffer, 4, 1, "");
    assert_eq!(
        search_in(&buffer, "a", None, [2, 3, 2, 6]),
        [Range::new(2, 3, 2, 4)]
    );
    splice(&mut buffer, 4, 1, "");
    assert_eq!(
        search_in(&buffer, "a", None, [2, 2, 2, 5]),
        [Range::new(2, 2, 2, 3)]
    );
}

#[test]
fn issue_348942_nothing_past_the_end_of_the_range_is_read() {
    let mut buffer = buffer("");
    splice(&mut buffer, 0, 0, "abc foo");
    assert_eq!(search_in(&buffer, "foo", None, [1, 1, 1, 7]), []);
    splice(&mut buffer, 6, 1, "");
    assert_eq!(search_in(&buffer, "foo", None, [1, 1, 1, 7]), []);
}
