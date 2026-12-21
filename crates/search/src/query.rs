//! What to search for in the files' text, made into a matcher as VS Code 1.150.0 has ripgrep make
//! it (`src/vs/workbench/services/search/node/ripgrepTextSearchEngine.ts`, `getRgArgs`, MIT,
//! Copyright (c) Microsoft Corporation): `--crlf`, `--ignore-case` or `--case-sensitive`,
//! `--fixed-strings` for plain text, a whole word through `createRegExp`
//! (`src/vs/base/common/strings.ts`), `--multiline` when the text or pattern spans lines, and
//! `--engine auto` for a regular expression: Rust's `regex` first, PCRE2 when that cannot take
//! the pattern (look-around, backreferences). `fixRegexNewline`, `fixNewline` and
//! `unicodeEscapesToPCRE2` are ported from the same file.

use std::fmt;

use grep_matcher::{ByteSet, LineMatchKind, LineTerminator, Match, Matcher, NoCaptures, NoError};
use regex_syntax::ast::{self, Ast, ClassSet, ClassSetItem, LiteralKind, SpecialLiteralKind};

/// What the search view asks for: the text and its three toggles.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextQuery {
    pub pattern: String,
    pub is_regex: bool,
    pub is_case_sensitive: bool,
    pub is_word_match: bool,
    /// The pattern can match across lines: `queryBuilder.ts` sets it for a regular expression
    /// that names a line break, or text that holds one.
    pub is_multiline: bool,
}

impl TextQuery {
    /// A query as `QueryBuilder.text` makes it: `is_multiline` from the pattern, and with
    /// `search.smartCase` a pattern without capitals ignores case.
    pub fn new(
        pattern: &str,
        is_regex: bool,
        match_case: bool,
        whole_word: bool,
        smart_case: bool,
    ) -> Self {
        let is_case_sensitive = if smart_case && !match_case {
            if is_regex {
                regex_has_capital(pattern)
            } else {
                pattern.chars().any(char::is_uppercase)
            }
        } else {
            match_case
        };
        let is_multiline = if is_regex {
            is_multiline_regex_source(pattern)
        } else {
            pattern.contains('\n')
        };
        Self {
            pattern: pattern.to_owned(),
            is_regex,
            is_case_sensitive,
            is_word_match: whole_word,
            is_multiline,
        }
    }
}

/// `strings.isMultilineRegexSource`: the pattern names `\n`, `\r` or `\W`.
pub fn is_multiline_regex_source(search: &str) -> bool {
    if search.is_empty() {
        return false;
    }
    let chars: Vec<char> = search.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\n' {
            return true;
        }
        if chars[i] == '\\' {
            i += 1;
            if i >= chars.len() {
                break;
            }
            if matches!(chars[i], 'n' | 'r' | 'W') {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// `strings.containsUppercaseCharacter(pattern, true)`: a capital outside an escape.
fn regex_has_capital(pattern: &str) -> bool {
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c.is_uppercase() {
            return true;
        }
    }
    false
}

/// Why a query could not be searched for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError(pub String);

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueryError {}

/// The compiled query: Rust's regex engine, or PCRE2 for what it cannot take.
#[derive(Debug, Clone)]
pub enum TextMatcher {
    Rust(grep_regex::RegexMatcher),
    Pcre2(grep_pcre2::RegexMatcher),
}

impl TextMatcher {
    /// Compiles the query as `getRgArgs` has ripgrep do it.
    pub fn new(query: &TextQuery) -> Result<Self, QueryError> {
        let mut pattern = query.pattern.clone();
        let mut is_regex = query.is_regex;
        // ripgrep takes `--` for its separator; VS Code searches for it as a regular expression.
        if pattern == "--" {
            is_regex = true;
            pattern = "\\-\\-".to_owned();
        }
        if query.is_multiline && !is_regex {
            pattern = escape_regex(&pattern);
            is_regex = true;
        }
        if is_regex {
            pattern = unicode_escapes_to_pcre2(&pattern);
        }
        let fixed_strings;
        if query.is_word_match {
            pattern = whole_word_source(&pattern, is_regex);
            fixed_strings = false;
        } else if is_regex {
            pattern = fix_newline(&fix_regex_newline(&pattern));
            fixed_strings = false;
        } else {
            fixed_strings = true;
        }
        let mut rust = grep_regex::RegexMatcherBuilder::new();
        rust.case_insensitive(!query.is_case_sensitive)
            .multi_line(true)
            .fixed_strings(fixed_strings);
        // `crlf` sets the line terminator to `\r\n`, which the searcher is given too; a search
        // over several lines has none.
        if query.is_multiline {
            rust.crlf(true).line_terminator(None);
        } else {
            rust.crlf(true);
        }
        let rust_error = match rust.build(&pattern) {
            Ok(matcher) => return Ok(Self::Rust(matcher)),
            Err(err) => err,
        };
        if fixed_strings {
            return Err(QueryError(rust_error.to_string()));
        }
        let mut pcre2 = grep_pcre2::RegexMatcherBuilder::new();
        pcre2
            .caseless(!query.is_case_sensitive)
            .multi_line(true)
            .crlf(true)
            .utf(true)
            .ucp(true)
            .jit_if_available(true);
        pcre2
            .build(&pattern)
            .map(Self::Pcre2)
            // The first engine's message: it is the one ripgrep shows when both fail.
            .map_err(|_| QueryError(rust_error.to_string()))
    }

    /// Whether PCRE2 took the pattern.
    pub fn is_pcre2(&self) -> bool {
        matches!(self, Self::Pcre2(_))
    }
}

impl Matcher for TextMatcher {
    type Captures = NoCaptures;
    type Error = NoError;

    fn find_at(&self, haystack: &[u8], at: usize) -> Result<Option<Match>, NoError> {
        Ok(match self {
            Self::Rust(matcher) => matcher.find_at(haystack, at).unwrap_or(None),
            Self::Pcre2(matcher) => matcher.find_at(haystack, at).unwrap_or(None),
        })
    }

    fn new_captures(&self) -> Result<NoCaptures, NoError> {
        Ok(NoCaptures::new())
    }

    fn non_matching_bytes(&self) -> Option<&ByteSet> {
        match self {
            Self::Rust(matcher) => matcher.non_matching_bytes(),
            Self::Pcre2(matcher) => matcher.non_matching_bytes(),
        }
    }

    fn line_terminator(&self) -> Option<LineTerminator> {
        match self {
            Self::Rust(matcher) => matcher.line_terminator(),
            Self::Pcre2(matcher) => matcher.line_terminator(),
        }
    }

    fn find_candidate_line(&self, haystack: &[u8]) -> Result<Option<LineMatchKind>, NoError> {
        Ok(match self {
            Self::Rust(matcher) => matcher.find_candidate_line(haystack).unwrap_or(None),
            Self::Pcre2(matcher) => matcher.find_candidate_line(haystack).unwrap_or(None),
        })
    }
}

/// `strings.escapeRegExpCharacters`.
pub fn escape_regex(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        if "\\{}*+?|^$.[]()".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// `createRegExp(pattern, isRegex, { wholeWord: true }).source`: `\b` on each side that starts
/// or ends with a word character.
pub(crate) fn whole_word_source(pattern: &str, is_regex: bool) -> String {
    let mut source = if is_regex {
        pattern.to_owned()
    } else {
        escape_regex(pattern)
    };
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    if is_word(source.chars().next()) {
        source.insert_str(0, "\\b");
    }
    if is_word(source.chars().last()) {
        source.push_str("\\b");
    }
    source
}

/// `unicodeEscapesToPCRE2`: `\u1234` and `\u{1234}` become `\x{1234}`, which both engines take.
pub fn unicode_escapes_to_pcre2(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // A backslash: `\\` stays as it is, `\u` with four hex digits (or four in braces) turns.
        let Some(&next) = chars.get(i + 1) else {
            out.push('\\');
            break;
        };
        if next == 'u' || next == 'U' {
            let hex = |from: usize| -> Option<String> {
                let digits: String = chars.get(from..from + 4)?.iter().collect();
                digits
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric())
                    .then_some(digits)
            };
            if let Some(digits) = hex(i + 2) {
                out.push_str(&format!("\\x{{{digits}}}"));
                i += 6;
                continue;
            }
            if chars.get(i + 2) == Some(&'{')
                && let Some(digits) = hex(i + 3)
                && chars.get(i + 7) == Some(&'}')
            {
                out.push_str(&format!("\\x{{{digits}}}"));
                i += 8;
                continue;
            }
        }
        out.push('\\');
        out.push(next);
        i += 2;
    }
    out
}

/// `fixNewline`: a line break in the text matches `\r\n` too.
pub fn fix_newline(pattern: &str) -> String {
    pattern.replace('\n', "\\r?\\n")
}

/// `fixRegexNewline`: each `\n` of a regular expression matches `\r\n` too, with the care that a
/// character class and a quantifier need. A pattern that does not parse is left as it is, as is a
/// `\n` in a lookbehind (which `regex-syntax` does not parse either).
pub fn fix_regex_newline(pattern: &str) -> String {
    let Ok(ast) = ast::parse::Parser::new().parse(pattern) else {
        return pattern.to_owned();
    };
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    collect_newline_fixes(pattern, &ast, false, &mut edits);
    edits.sort_by_key(|edit| edit.0);
    let mut output = String::with_capacity(pattern.len() + 8 * edits.len());
    let mut emitted = 0;
    for (start, end, text) in edits {
        if start < emitted {
            continue;
        }
        output.push_str(&pattern[emitted..start]);
        output.push_str(&text);
        emitted = end;
    }
    output.push_str(&pattern[emitted..]);
    output
}

fn is_line_feed(kind: &LiteralKind) -> bool {
    matches!(kind, LiteralKind::Special(SpecialLiteralKind::LineFeed))
}

/// Walks the pattern. `quantified`: the node is the operand of a quantifier.
fn collect_newline_fixes(
    pattern: &str,
    node: &Ast,
    quantified: bool,
    edits: &mut Vec<(usize, usize, String)>,
) {
    match node {
        Ast::Literal(literal) if is_line_feed(&literal.kind) => {
            let text = if quantified { "(?:\\r?\\n)" } else { "\\r?\\n" };
            edits.push((
                literal.span.start.offset,
                literal.span.end.offset,
                text.into(),
            ));
        }
        Ast::ClassBracketed(class) => {
            let ClassSet::Item(ClassSetItem::Union(union)) = &class.kind else {
                if let ClassSet::Item(ClassSetItem::Literal(literal)) = &class.kind
                    && is_line_feed(&literal.kind)
                {
                    fix_class(pattern, class, literal, quantified, edits);
                }
                return;
            };
            let line_feed = union.items.iter().find_map(|item| match item {
                ClassSetItem::Literal(literal) if is_line_feed(&literal.kind) => Some(literal),
                _ => None,
            });
            if let Some(literal) = line_feed {
                fix_class(pattern, class, literal, quantified, edits);
            }
        }
        Ast::Repetition(repetition) => {
            collect_newline_fixes(pattern, &repetition.ast, true, edits);
        }
        // A group passes on whether it is quantified: VS Code looks at the nearest quantifier.
        Ast::Group(group) => collect_newline_fixes(pattern, &group.ast, quantified, edits),
        Ast::Concat(concat) => {
            for ast in &concat.asts {
                collect_newline_fixes(pattern, ast, quantified, edits);
            }
        }
        Ast::Alternation(alternation) => {
            for ast in &alternation.asts {
                collect_newline_fixes(pattern, ast, quantified, edits);
            }
        }
        _ => {}
    }
}

/// A `\n` in a bracket expression: `[a-z\n]` becomes `(?:[a-z]|\r?\n)`, `[^a-z\n]` becomes
/// `(?!\r?\n|[a-z])`, or `[^a-z]` (`.` when nothing is left) when quantified.
fn fix_class(
    pattern: &str,
    class: &ast::ClassBracketed,
    literal: &ast::Literal,
    quantified: bool,
    edits: &mut Vec<(usize, usize, String)>,
) {
    let (start, end) = (class.span.start.offset, class.span.end.offset);
    let (char_start, char_end) = (literal.span.start.offset, literal.span.end.offset);
    let open = if class.negated { 2 } else { 1 };
    let other = format!(
        "{}{}",
        &pattern[start + open..char_start],
        &pattern[char_end..end - 1]
    );
    let text = if class.negated {
        if quantified {
            if other.is_empty() {
                ".".to_owned()
            } else {
                format!("[^{other}]")
            }
        } else if other.is_empty() {
            "(?!\\r?\\n)".to_owned()
        } else {
            format!("(?!\\r?\\n|[{other}])")
        }
    } else if other.is_empty() {
        "\\r?\\n".to_owned()
    } else {
        format!("(?:[{other}]|\\r?\\n)")
    };
    edits.push((start, end, text));
}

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
