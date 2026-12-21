//! What a match becomes when replaced across files: VS Code 1.150.0's `ReplacePattern`
//! (`src/vs/workbench/services/search/common/replace.ts`) with `buildReplaceStringWithCasePreserved`
//! (`src/vs/base/common/search.ts`), MIT, Copyright (c) Microsoft Corporation. As in VS Code, the
//! replacement is worked out by running the query again as a JavaScript regular expression on
//! the matched text (through `regress`) and substituting as `String.prototype.replace` does: `$1`,
//! `$&`, `` $` ``, `$'`, `$$`, and `\u`, `\U`, `\l`, `\L` before a `$n`.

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
        assert_eq!(pattern("hello", regex_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
        assert_eq!(pattern("hello", text_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
        assert_eq!(pattern("hello", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hello"));
        assert_eq!(pattern("hello$0", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hellobla"));
        let require = "let\\s+(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([\\w.\\-/]+)\\s*['\"]\\s*\\)\\s*";
        let p = pattern("import * as $1 from '$2';", regex_query(require));
        assert_eq!(p.replace_string("let fs = require('fs')", false).as_deref(), Some("import * as fs from 'fs';"));
        assert_eq!(
            p.replace_string("let something = require('fs')", false).as_deref(),
            Some("import * as something from 'fs';")
        );
        assert_eq!(p.replace_string("let require('fs')", false), None);
        let p = pattern("import * as $1 from '$1';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs')", false).as_deref(),
            Some("import * as something from 'something';")
        );
        let p = pattern("import * as $2 from '$1';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs')", false).as_deref(),
            Some("import * as fs from 'something';")
        );
        let p = pattern("import * as $0 from '$0';", regex_query(require));
        assert_eq!(
            p.replace_string("let something = require('fs');", false).as_deref(),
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
        assert_eq!(p.replace_string("allgoodmen", false).as_deref(), Some("aLlGoODMen"));
    }

    #[test]
    fn case_operations_no_false_positive() {
        let p = pattern("\\left $1", regex_query("(pattern)"));
        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\left pattern"));
        let p = pattern("\\hi \\left $1", regex_query("(pattern)"));
        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\hi \\left pattern"));
        let p = pattern("\\left \\L$1", regex_query("PATT(ERN)"));
        assert_eq!(p.replace_string("PATTERN", false).as_deref(), Some("\\left ern"));
    }

    #[test]
    fn case_operations_and_newline() {
        let p = pattern("$1\n\\U$2", regex_query("(multi)(line)"));
        assert_eq!(p.replace_string("multiline", false).as_deref(), Some("multi\nLINE"));
    }

    #[test]
    fn get_replace_string_for_no_matches() {
        assert_eq!(pattern("hello", regex_query("bla")).replace_string("foo", false), None);
        assert_eq!(pattern("hello", text_query("bla")).replace_string("foo", false), None);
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
                pattern(replace, query).replace_string(text, false).as_deref(),
                Some(expected),
                "{replace} for {source}"
            );
        }
        let preserved = |replace: &str, regex: &str, text: &str| {
            ReplacePattern::with_regex(replace, true, Regex::new(regex).unwrap())
                .replace_string(text, true)
        };
        assert_eq!(preserved("newrege$1", "Testrege(\\w*)", "Testregex").as_deref(), Some("Newregex"));
        assert_eq!(preserved("newrege$1", "TESTREGE(\\w*)", "TESTREGEX").as_deref(), Some("NEWREGEX"));
        assert_eq!(preserved("new_rege$1", "Test_Rege(\\w*)", "Test_Regex").as_deref(), Some("New_Regex"));
        assert_eq!(preserved("new-rege$1", "Test-Rege(\\w*)", "Test-Regex").as_deref(), Some("New-Regex"));
    }
}
