//! What to search for in the files' text, made into a matcher as VS Code 1.150.0 has ripgrep make
//! it (`src/vs/workbench/services/search/node/ripgrepTextSearchEngine.ts`, `getRgArgs`, MIT,
//! Copyright (c) Microsoft Corporation): `--crlf`, `--ignore-case` or `--case-sensitive`,
//! `--fixed-strings` for plain text, a whole word through `createRegExp`
//! (`src/vs/base/common/strings.ts`), `--multiline` when the text or pattern spans lines, and
//! `--engine auto` for a regular expression: Rust's `regex` first, PCRE2 when that cannot take
//! the pattern (look-around, backreferences). `fixRegexNewline`, `fixNewline` and
//! `unicodeEscapesToPCRE2` are ported from the same file.

#[cfg(test)]
mod tests {
    use super::*;

    // From `ripgrepTextSearchEngineUtils.test.ts`.

    #[test]
    fn unicode_escapes_to_pcre2_as_vs_code() {
        let cases = [
            ("\\u1234", "\\x{1234}"),
            ("\\u1234\\u0001", "\\x{1234}\\x{0001}"),
            ("foo\\u1234bar", "foo\\x{1234}bar"),
            ("\\\\\\u1234", "\\\\\\x{1234}"),
            ("foo\\\\\\u1234", "foo\\\\\\x{1234}"),
            ("\\u{1234}", "\\x{1234}"),
            ("\\u{1234}\\u{0001}", "\\x{1234}\\x{0001}"),
            ("foo\\u{1234}bar", "foo\\x{1234}bar"),
            ("[\\u00A0-\\u00FF]", "[\\x{00A0}-\\x{00FF}]"),
            ("foo\\u{123456}7bar", "foo\\u{123456}7bar"),
            ("\\u123", "\\u123"),
            ("foo", "foo"),
            ("", ""),
        ];
        for (input, expected) in cases {
            assert_eq!(unicode_escapes_to_pcre2(input), expected, "{input}");
        }
    }

    #[test]
    fn fix_regex_newline_src() {
        let cases = [
            ("foo", "foo"),
            ("invalid(", "invalid("),
            ("fo\\no", "fo\\r?\\no"),
            ("f\\no\\no", "f\\r?\\no\\r?\\no"),
            ("f[a-z\\n1]", "f(?:[a-z1]|\\r?\\n)"),
            ("f[\\n-a]", "f[\\n-a]"),
            ("(?<=\\n)\\w", "(?<=\\n)\\w"),
            ("fo\\n+o", "fo(?:\\r?\\n)+o"),
            ("fo[^\\n]o", "fo(?!\\r?\\n)o"),
            ("fo[^\\na-z]o", "fo(?!\\r?\\n|[a-z])o"),
            ("foo[^\\n]+o", "foo.+o"),
            ("foo[^\\nzq]+o", "foo[^zq]+o"),
            // preserves quantifiers, #137899
            ("fo[^\\S\\n]*o", "fo[^\\S]*o"),
            ("fo[^\\S\\n]{3,}o", "fo[^\\S]{3,}o"),
        ];
        for (input, expected) in cases {
            assert_eq!(fix_regex_newline(input), expected, "{input}");
        }
    }

    #[test]
    fn fix_regex_newline_re() {
        let cases = [
            ("foo", "foo", true),
            ("foo\\n", "foo\r\n", true),
            ("foo\\n\\n", "foo\n\n", true),
            ("foo\\n\\n", "foo\r\n\r\n", true),
            ("foo\\n", "foo\n", true),
            ("foo\\nabc", "foo\r\nabc", true),
            ("foo\\nabc", "foo\nabc", true),
            ("foo\\r\\n", "foo\r\n", true),
            ("foo\\n+abc", "foo\r\nabc", true),
            ("foo\\n+abc", "foo\n\n\nabc", true),
            ("foo\\n+abc", "foo\r\n\r\n\r\nabc", true),
            ("foo[\\n-9]+abc", "foo1abc", true),
        ];
        for (input, text, should_match) in cases {
            let fixed = fix_regex_newline(input);
            let regex = regex::Regex::new(&fixed).unwrap();
            assert_eq!(
                regex.is_match(text),
                should_match,
                "{input} => {fixed}, {text:?}"
            );
        }
    }

    #[test]
    fn fix_newline_matching() {
        let cases = [
            ("foo", "foo", true),
            ("foo\n", "foo\r\n", true),
            ("foo\n", "foo\n", true),
            ("foo\nabc", "foo\r\nabc", true),
            ("foo\nabc", "foo\nabc", true),
            ("foo\r\n", "foo\r\n", true),
            ("foo\nbarc", "foobar", false),
            ("foobar", "foo\nbar", false),
        ];
        for (input, text, should_match) in cases {
            let fixed = fix_newline(input);
            let regex = regex::Regex::new(&fixed).unwrap();
            assert_eq!(
                regex.is_match(text),
                should_match,
                "{input:?} => {fixed}, {text:?}"
            );
        }
    }

    // The rest is this crate's.

    fn finds(query: &TextQuery, text: &str) -> Vec<String> {
        let matcher = TextMatcher::new(query).unwrap();
        let mut found = Vec::new();
        matcher
            .find_iter(text.as_bytes(), |m| {
                found.push(text[m.start()..m.end()].to_owned());
                true
            })
            .unwrap();
        found
    }

    #[test]
    fn plain_text_is_found_as_it_is_and_ignores_case_unless_asked() {
        let query = TextQuery::new("a.b", false, false, false, false);
        assert_eq!(finds(&query, "a.b axb A.B"), ["a.b", "A.B"]);
        let query = TextQuery::new("a.b", false, true, false, false);
        assert_eq!(finds(&query, "a.b axb A.B"), ["a.b"]);
    }

    #[test]
    fn smart_case_matches_case_only_with_a_capital() {
        assert!(!TextQuery::new("foo", false, false, false, true).is_case_sensitive);
        assert!(TextQuery::new("Foo", false, false, false, true).is_case_sensitive);
        // An escape is not a capital.
        assert!(!TextQuery::new("\\Wfoo", true, false, false, true).is_case_sensitive);
        assert!(!TextQuery::new("Foo", false, false, false, false).is_case_sensitive);
    }

    #[test]
    fn a_whole_word_has_boundaries_where_it_starts_and_ends_with_a_word_character() {
        let query = TextQuery::new("foo", false, false, true, false);
        assert_eq!(finds(&query, "foo food foo_ (foo)"), ["foo", "foo"]);
        assert_eq!(whole_word_source("-foo", false), "-foo\\b");
        assert_eq!(whole_word_source("a.b", false), "\\ba\\.b\\b");
    }

    #[test]
    fn a_regex_that_rust_cannot_take_goes_to_pcre2() {
        let query = TextQuery::new("(?<=a)b", true, true, false, false);
        let matcher = TextMatcher::new(&query).unwrap();
        assert!(matcher.is_pcre2());
        assert_eq!(finds(&query, "ab cb ab"), ["b", "b"]);
        let query = TextQuery::new("(a)\\1", true, true, false, false);
        assert_eq!(finds(&query, "ab aa"), ["aa"]);
        assert!(
            !TextMatcher::new(&TextQuery::new("a+", true, true, false, false))
                .unwrap()
                .is_pcre2()
        );
    }

    #[test]
    fn a_broken_regex_says_why() {
        let query = TextQuery::new("a(", true, true, false, false);
        let err = TextMatcher::new(&query).unwrap_err();
        assert!(err.0.contains("unclosed group"), "{err}");
    }

    #[test]
    fn a_line_break_makes_the_query_multiline_and_matches_crlf() {
        let query = TextQuery::new("a\\nb", true, true, false, false);
        assert!(query.is_multiline);
        assert_eq!(finds(&query, "a\r\nb a\nb"), ["a\r\nb", "a\nb"]);
        let query = TextQuery::new("a\nb", false, true, false, false);
        assert!(query.is_multiline);
        assert_eq!(finds(&query, "a\r\nb"), ["a\r\nb"]);
        assert!(!TextQuery::new("a\\.b", true, true, false, false).is_multiline);
    }

    #[test]
    fn two_dashes_are_text() {
        let query = TextQuery::new("--", false, true, false, false);
        assert_eq!(finds(&query, "a -- b"), ["--"]);
    }

    #[test]
    fn dollar_matches_before_crlf() {
        let query = TextQuery::new("b$", true, true, false, false);
        assert_eq!(finds(&query, "ab\r\ncd"), ["b"]);
    }
}
