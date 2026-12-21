//! What a match becomes when replaced across files: VS Code 1.150.0's `ReplacePattern`
//! (`src/vs/workbench/services/search/common/replace.ts`) with `buildReplaceStringWithCasePreserved`
//! (`src/vs/base/common/search.ts`), MIT, Copyright (c) Microsoft Corporation. As in VS Code, the
//! replacement is worked out by running the query again as a JavaScript regular expression on
//! the matched text (through `regress`) and substituting as `String.prototype.replace` does: `$1`,
//! `$&`, `` $` ``, `$'`, `$$`, and `\u`, `\U`, `\l`, `\L` before a `$n`.

use regress::{Match, Regex};

use crate::query::{TextQuery, escape_regex, whole_word_source};

/// A replacement and the regular expression it is worked out with.
#[derive(Debug)]
pub struct ReplacePattern {
    pattern: String,
    has_parameters: bool,
    regex: Regex,
}

impl ReplacePattern {
    /// `new ReplacePattern(replaceString, searchPatternInfo)`: `$` and `\` are read only for a
    /// regular expression.
    pub fn new(replace: &str, query: &TextQuery) -> Result<Self, String> {
        let regex = create_regexp(query)?;
        Ok(Self::with_regex(replace, query.is_regex, regex))
    }

    /// `new ReplacePattern(replaceString, parseParameters, regExp)`.
    pub fn with_regex(replace: &str, parse_parameters: bool, regex: Regex) -> Self {
        let mut pattern = Self {
            pattern: replace.to_owned(),
            has_parameters: false,
            regex,
        };
        if parse_parameters {
            pattern.parse_replace_string(replace);
        }
        pattern
    }

    /// The replacement as given, with `\n`, `\t`, `\\` and `$0` read.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// It refers to what was matched.
    pub fn has_parameters(&self) -> bool {
        self.has_parameters
    }

    /// `getReplaceString`: what the first match in `text` becomes; `None` when nothing matches.
    pub fn replace_string(&self, text: &str, preserve_case: bool) -> Option<String> {
        let found = self.regex.find(text)?;
        let groups = groups(text, &found);
        if self.has_parameters {
            let replaced = self.replace_with_case_operations(
                text,
                &found,
                &self.build_replace_string(&groups, preserve_case),
            );
            let range = found.range();
            if range.start == 0 && range.end == text.len() {
                return Some(replaced);
            }
            let length = range.len() as isize - (text.len() as isize - replaced.len() as isize);
            let end = (range.start as isize + length).max(range.start as isize) as usize;
            return replaced.get(range.start..end).map(str::to_owned);
        }
        Some(self.build_replace_string(&groups, preserve_case))
    }

    fn build_replace_string(&self, groups: &[Option<String>], preserve_case: bool) -> String {
        if preserve_case {
            let matched: Vec<String> = groups
                .iter()
                .map(|g| g.clone().unwrap_or_default())
                .collect();
            with_case_preserved(&matched, &self.pattern)
        } else {
            self.pattern.clone()
        }
    }

    /// `replaceWithCaseOperations`: `\u`, `\U`, `\l` and `\L` before a `$n` change its case; the
    /// rest goes to `String.prototype.replace`.
    fn replace_with_case_operations(&self, text: &str, found: &Match, replace: &str) -> String {
        let has_case_ops = Regex::new(r"\\[uUlL]")
            .ok()
            .is_some_and(|ops| ops.find(replace).is_some());
        if !has_case_ops {
            return js_replace(text, found, replace);
        }
        let groups = groups(text, found);
        let Ok(case_ops) = Regex::new(r"([\s\S]*?)((?:\\[uUlL])+?|)(\$[0-9]+)([\s\S]*?)") else {
            return js_replace(text, found, replace);
        };
        let mut new_replace = String::new();
        let (mut last_index, mut last_len) = (0, 0);
        for found_op in case_ops.find_iter(replace) {
            let part = |idx: usize| found_op.group(idx).map_or("", |range| &replace[range]);
            last_index = found_op.range().start;
            last_len = found_op.range().len();
            let full = part(0);
            let ops = part(2);
            let money = part(3);
            if ops.is_empty() {
                new_replace.push_str(full);
                continue;
            }
            let index: usize = money[1..].parse().unwrap_or(usize::MAX);
            let Some(Some(replacement)) = groups.get(index) else {
                new_replace.push_str(full);
                continue;
            };
            if replacement.is_empty() {
                new_replace.push_str(full);
                continue;
            }
            let chars: Vec<char> = replacement.chars().collect();
            new_replace.push_str(part(1));
            let ops: Vec<char> = ops.chars().filter(|&c| c != '\\').collect();
            let mut i = 0;
            while i < ops.len() {
                if i >= chars.len() {
                    break;
                }
                match ops[i] {
                    'U' => {
                        new_replace.push_str(&chars[i..].iter().collect::<String>().to_uppercase());
                        i = chars.len();
                    }
                    'u' => new_replace.extend(chars[i].to_uppercase()),
                    'L' => {
                        new_replace.push_str(&chars[i..].iter().collect::<String>().to_lowercase());
                        i = chars.len();
                    }
                    'l' => new_replace.extend(chars[i].to_lowercase()),
                    _ => {}
                }
                i += 1;
            }
            if i < chars.len() {
                new_replace.extend(&chars[i..]);
            }
            new_replace.push_str(part(4));
        }
        new_replace.push_str(&replace[(last_index + last_len).min(replace.len())..]);
        js_replace(text, found, &new_replace)
    }

    /// `parseReplaceString`: `\n` is a line break, `\t` a tab, `\\` a backslash and `$0` is
    /// `$&`; `$n`, `` $` `` and `$'` mean the pattern has parameters.
    fn parse_replace_string(&mut self, replace: &str) {
        let chars: Vec<char> = replace.chars().collect();
        let len = chars.len();
        let mut result = String::new();
        let mut from = 0;
        let mut i = 0;
        let slice = |from: usize, to: usize| -> String { chars[from..to].iter().collect() };
        while i < len {
            let c = chars[i];
            if c == '\\' {
                i += 1;
                if i >= len {
                    break;
                }
                let with = match chars[i] {
                    '\\' => Some('\\'),
                    'n' => Some('\n'),
                    't' => Some('\t'),
                    _ => None,
                };
                if let Some(with) = with {
                    result.push_str(&slice(from, i - 1));
                    result.push(with);
                    from = i + 1;
                }
            }
            if c == '$' {
                i += 1;
                if i >= len {
                    break;
                }
                let next = chars[i];
                let mut with_amp = false;
                match next {
                    '0' => {
                        with_amp = true;
                        self.has_parameters = true;
                    }
                    '`' | '\'' => self.has_parameters = true,
                    '1'..='9' => {
                        if i == len - 1 {
                            self.has_parameters = true;
                        } else {
                            i += 1;
                            if !chars[i].is_ascii_digit() {
                                self.has_parameters = true;
                                i -= 1;
                            } else if i == len - 1 {
                                self.has_parameters = true;
                            } else {
                                i += 1;
                                if !chars[i].is_ascii_digit() {
                                    self.has_parameters = true;
                                    i -= 1;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if with_amp {
                    result.push_str(&slice(from, i - 1));
                    result.push_str("$&");
                    from = i + 1;
                }
            }
            i += 1;
        }
        if from == 0 {
            return;
        }
        self.pattern = result + &slice(from.min(len), len);
    }
}

/// `strings.createRegExp(pattern, isRegExp, { matchCase, wholeWord, multiline, unicode })`.
pub(crate) fn create_regexp(query: &TextQuery) -> Result<Regex, String> {
    let source = if query.is_word_match {
        whole_word_source(&query.pattern, query.is_regex)
    } else if query.is_regex {
        query.pattern.clone()
    } else {
        escape_regex(&query.pattern)
    };
    let mut flags = String::from("u");
    if !query.is_case_sensitive {
        flags.push('i');
    }
    if query.is_multiline {
        flags.push('m');
    }
    Regex::with_flags(&source, flags.as_str()).map_err(|err| err.to_string())
}

/// The match and its groups' text: `match[0]`, `match[1]`, ….
fn groups(text: &str, found: &Match) -> Vec<Option<String>> {
    let mut groups = vec![Some(text[found.range()].to_owned())];
    groups.extend(
        found
            .captures
            .iter()
            .map(|range| range.clone().map(|range| text[range].to_owned())),
    );
    groups
}

/// `text.replace(regex, replacement)` for the first match: `GetSubstitution`.
fn js_replace(text: &str, found: &Match, replacement: &str) -> String {
    let range = found.range();
    let groups = groups(text, found);
    let count = groups.len() - 1;
    let chars: Vec<char> = replacement.chars().collect();
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..range.start]);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '$' || i + 1 >= chars.len() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let next = chars[i + 1];
        match next {
            '$' => {
                out.push('$');
                i += 2;
            }
            '&' => {
                out.push_str(&text[range.clone()]);
                i += 2;
            }
            '`' => {
                out.push_str(&text[..range.start]);
                i += 2;
            }
            '\'' => {
                out.push_str(&text[range.end..]);
                i += 2;
            }
            '0'..='9' => {
                let one = next.to_digit(10).unwrap_or(0) as usize;
                let two = chars
                    .get(i + 2)
                    .and_then(|c| c.to_digit(10))
                    .map(|d| one * 10 + d as usize);
                if let Some(two) = two.filter(|&n| n >= 1 && n <= count) {
                    out.push_str(groups[two].as_deref().unwrap_or(""));
                    i += 3;
                } else if one >= 1 && one <= count {
                    out.push_str(groups[one].as_deref().unwrap_or(""));
                    i += 2;
                } else {
                    out.push('$');
                    i += 1;
                }
            }
            _ => {
                out.push('$');
                i += 1;
            }
        }
    }
    out.push_str(&text[range.end..]);
    out
}

/// `buildReplaceStringWithCasePreserved`: the replacement takes the case of what it replaces,
/// part by part across `-` or `_`.
pub fn with_case_preserved(matches: &[String], pattern: &str) -> String {
    let Some(first) = matches.first().filter(|first| !first.is_empty()) else {
        return pattern.to_owned();
    };
    let hyphens = same_parts(first, pattern, '-');
    let underscores = same_parts(first, pattern, '_');
    if hyphens && !underscores {
        return by_parts(first, pattern, '-');
    } else if !hyphens && underscores {
        return by_parts(first, pattern, '_');
    }
    let mut pattern_chars = pattern.chars();
    if first.to_uppercase() == *first {
        pattern.to_uppercase()
    } else if first.to_lowercase() == *first {
        pattern.to_lowercase()
    } else if first.chars().next().is_some_and(char::is_uppercase) && !pattern.is_empty() {
        let head: String = pattern_chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        head + pattern_chars.as_str()
    } else if first
        .chars()
        .next()
        .is_some_and(|c| c.to_uppercase().next() != Some(c))
        && !pattern.is_empty()
    {
        let head: String = pattern_chars
            .next()
            .into_iter()
            .flat_map(char::to_lowercase)
            .collect();
        head + pattern_chars.as_str()
    } else {
        pattern.to_owned()
    }
}

fn same_parts(matched: &str, pattern: &str, separator: char) -> bool {
    matched.contains(separator)
        && pattern.contains(separator)
        && matched.split(separator).count() == pattern.split(separator).count()
}

fn by_parts(matched: &str, pattern: &str, separator: char) -> String {
    let matched: Vec<&str> = matched.split(separator).collect();
    pattern
        .split(separator)
        .enumerate()
        .map(|(index, part)| {
            with_case_preserved(
                &[matched.get(index).copied().unwrap_or("").to_owned()],
                part,
            )
        })
        .collect::<Vec<String>>()
        .join(&separator.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regex_query(pattern: &str) -> TextQuery {
        TextQuery {
            pattern: pattern.into(),
            is_regex: true,
            ..TextQuery::default()
        }
    }

    fn text_query(pattern: &str) -> TextQuery {
        TextQuery {
            pattern: pattern.into(),
            ..TextQuery::default()
        }
    }

    fn pattern(replace: &str, query: TextQuery) -> ReplacePattern {
        ReplacePattern::new(replace, &query).unwrap()
    }

    // From `replace.test.ts`.

    #[test]
    fn parse_replace_string() {
        let check = |input: &str, expected: &str, has_parameters: bool| {
            let actual = pattern(input, regex_query("somepattern"));
            assert_eq!(actual.pattern(), expected, "{input}");
            assert_eq!(actual.has_parameters(), has_parameters, "{input}");
            let actual = pattern(&format!("hello{input}hi"), regex_query("sonepattern"));
            assert_eq!(actual.pattern(), format!("hello{expected}hi"), "{input}");
            assert_eq!(actual.has_parameters(), has_parameters, "{input}");
        };
        check("hello", "hello", false);
        check("\\thello", "\thello", false);
        check("\\nhello", "\nhello", false);
        check("\\\\thello", "\\thello", false);
        check("\\\\\\thello", "\\\thello", false);
        check("\\\\\\\\thello", "\\\\thello", false);
        check("hello\\", "hello\\", false);
        check("hello\\x", "hello\\x", false);
        check("hello\\0", "hello\\0", false);
        check("hello$1", "hello$1", true);
        check("hello$2", "hello$2", true);
        check("hello$12", "hello$12", true);
        check("hello$99", "hello$99", true);
        check("hello$99a", "hello$99a", true);
        check("hello$100", "hello$100", false);
        check("hello$100a", "hello$100a", false);
        check("hello$10a0", "hello$10a0", true);
        check("hello$$", "hello$$", false);
        check("hello$$0", "hello$$0", false);
        check("hello$0", "hello$&", true);
        check("hello$02", "hello$&2", true);
        check("hello$`", "hello$`", true);
        check("hello$'", "hello$'", true);
    }

    #[test]
    fn create_pattern_by_passing_a_regex() {
        let regex = || Regex::new("abc").unwrap();
        assert!(!ReplacePattern::with_regex("hello$0", false, regex()).has_parameters());
        assert!(ReplacePattern::with_regex("hello$0", true, regex()).has_parameters());
    }

    #[test]
    fn get_replace_string_if_given_text_is_a_complete_match() {
        assert_eq!(
            pattern("hello", regex_query("bla"))
                .replace_string("bla", false)
                .as_deref(),
            Some("hello")
        );
        assert_eq!(
            pattern("hello", text_query("bla"))
                .replace_string("bla", false)
                .as_deref(),
            Some("hello")
        );
        assert_eq!(
            pattern("hello", regex_query("(bla)"))
                .replace_string("bla", false)
                .as_deref(),
            Some("hello")
        );
        assert_eq!(
            pattern("hello$0", regex_query("(bla)"))
                .replace_string("bla", false)
                .as_deref(),
            Some("hellobla")
        );
        let require =
            "let\\s+(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([\\w.\\-/]+)\\s*['\"]\\s*\\)\\s*";
        let p = pattern("import * as $1 from '$2';", regex_query(require));
        assert_eq!(
            p.replace_string("let fs = require('fs')", false).as_deref(),
            Some("import * as fs from 'fs';")
        );
        assert_eq!(
            p.replace_string("let something = require('fs')", false)
                .as_deref(),
            Some("import * as something from 'fs';")
        );
        assert_eq!(p.replace_string("let require('fs')", false), None);
        let p = pattern("import * as $1 from '$1';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs')", false)
                .as_deref(),
            Some("import * as something from 'something';")
        );
        let p = pattern("import * as $2 from '$1';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs')", false)
                .as_deref(),
            Some("import * as fs from 'something';")
        );
        let p = pattern("import * as $0 from '$0';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs');", false)
                .as_deref(),
            Some("import * as let something = require('fs') from 'let something = require('fs')';")
        );
        let p = pattern("import * as $1 from '$2';", text_query(require));
        assert_eq!(p.replace_string("let fs = require('fs');", false), None);
        let p = pattern("cat$1", regex_query("for(.*)"));
        assert_eq!(p.replace_string("for ()", false).as_deref(), Some("cat ()"));
    }

    #[test]
    fn case_operations() {
        let p = pattern("a\\u$1l\\u\\l\\U$2M$3n", regex_query("a(l)l(good)m(e)n"));
        assert_eq!(
            p.replace_string("allgoodmen", false).as_deref(),
            Some("aLlGoODMen")
        );
    }

    #[test]
    fn case_operations_no_false_positive() {
        let p = pattern("\\left $1", regex_query("(pattern)"));
        assert_eq!(
            p.replace_string("pattern", false).as_deref(),
            Some("\\left pattern")
        );
        let p = pattern("\\hi \\left $1", regex_query("(pattern)"));
        assert_eq!(
            p.replace_string("pattern", false).as_deref(),
            Some("\\hi \\left pattern")
        );
        let p = pattern("\\left \\L$1", regex_query("PATT(ERN)"));
        assert_eq!(
            p.replace_string("PATTERN", false).as_deref(),
            Some("\\left ern")
        );
    }

    #[test]
    fn case_operations_and_newline() {
        let p = pattern("$1\n\\U$2", regex_query("(multi)(line)"));
        assert_eq!(
            p.replace_string("multiline", false).as_deref(),
            Some("multi\nLINE")
        );
    }

    #[test]
    fn get_replace_string_for_no_matches() {
        assert_eq!(
            pattern("hello", regex_query("bla")).replace_string("foo", false),
            None
        );
        assert_eq!(
            pattern("hello", text_query("bla")).replace_string("foo", false),
            None
        );
    }

    #[test]
    fn get_replace_string_if_match_is_sub_string_of_the_text() {
        let text = "this is a bla text";
        let cases = [
            ("hello", regex_query("bla"), "hello"),
            ("hello", text_query("bla"), "hello"),
            ("that", regex_query("this(?=.*bla)"), "that"),
            ("$1at", regex_query("(th)is(?=.*bla)"), "that"),
            ("$1e", regex_query("(th)is(?=.*bla)"), "the"),
            ("$1ere", regex_query("(th)is(?=.*bla)"), "there"),
            ("$1", regex_query("(th)is(?=.*bla)"), "th"),
            ("ma$1", regex_query("(th)is(?=.*bla)"), "math"),
            ("ma$1s", regex_query("(th)is(?=.*bla)"), "maths"),
            ("$0", regex_query("(th)is(?=.*bla)"), "this"),
            ("$0$1", regex_query("(th)is(?=.*bla)"), "thisth"),
            ("foo", regex_query("bla(?=\\stext$)"), "foo"),
            ("f$1", regex_query("b(la)(?=\\stext$)"), "fla"),
            ("f$0", regex_query("b(la)(?=\\stext$)"), "fbla"),
            ("$0ah", regex_query("b(la)(?=\\stext$)"), "blaah"),
        ];
        for (replace, query, expected) in cases {
            let source = query.pattern.clone();
            assert_eq!(
                pattern(replace, query)
                    .replace_string(text, false)
                    .as_deref(),
                Some(expected),
                "{replace} for {source}"
            );
        }
        let preserved = |replace: &str, regex: &str, text: &str| {
            ReplacePattern::with_regex(replace, true, Regex::new(regex).unwrap())
                .replace_string(text, true)
        };
        assert_eq!(
            preserved("newrege$1", "Testrege(\\w*)", "Testregex").as_deref(),
            Some("Newregex")
        );
        assert_eq!(
            preserved("newrege$1", "TESTREGE(\\w*)", "TESTREGEX").as_deref(),
            Some("NEWREGEX")
        );
        assert_eq!(
            preserved("new_rege$1", "Test_Rege(\\w*)", "Test_Regex").as_deref(),
            Some("New_Regex")
        );
        assert_eq!(
            preserved("new-rege$1", "Test-Rege(\\w*)", "Test-Regex").as_deref(),
            Some("New-Regex")
        );
    }
}
