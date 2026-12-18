//! Ported from VS Code 1.150.0, `src/vs/editor/contrib/find/test/browser/replacePattern.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation). Where upstream compares with JavaScript's own
//! `String.replace`, the result is written out.

use editor::{ReplacePattern, ReplacePiece, with_case_preserved};

fn text(value: &str) -> ReplacePiece {
    ReplacePiece::Static(value.to_owned())
}

fn group(index: usize) -> ReplacePiece {
    ReplacePiece::Match {
        index,
        case_ops: Vec::new(),
    }
}

fn group_with(index: usize, case_ops: &[char]) -> ReplacePiece {
    ReplacePiece::Match {
        index,
        case_ops: case_ops.to_vec(),
    }
}

#[track_caller]
fn check_parse(input: &str, expected: Vec<ReplacePiece>) {
    assert_eq!(
        ReplacePattern::parse(input),
        ReplacePattern::new(expected),
        "parsing {input}"
    );
}

/// The whole match and its groups of the first match in `target`, as JavaScript's `exec`.
fn exec(target: &str, search: &str) -> Vec<String> {
    let regex = regress::Regex::new(search).unwrap();
    let found = regex.find(target).unwrap();
    std::iter::once(Some(found.range.clone()))
        .chain(found.captures.iter().cloned())
        .map(|group| group.map_or(String::new(), |range| target[range].to_owned()))
        .collect()
}

#[track_caller]
fn check_replace(target: &str, search: &str, replace: &str, expected: &str) {
    let matches = exec(target, search);
    let actual = ReplacePattern::parse(replace).build(Some(&matches), false);
    assert_eq!(actual, expected, "{target} with /{search}/ and {replace}");
}

#[test]
fn parse_replace_string() {
    // No backslash: nothing to do.
    check_parse("hello", vec![text("hello")]);

    // \t is a tab.
    check_parse(r"\thello", vec![text("\thello")]);
    check_parse(r"h\tello", vec![text("h\tello")]);
    check_parse(r"hello\t", vec![text("hello\t")]);

    // \n is a line feed.
    check_parse(r"\nhello", vec![text("\nhello")]);

    // \\t is \t.
    check_parse(r"\\thello", vec![text(r"\thello")]);
    check_parse(r"h\\tello", vec![text(r"h\tello")]);
    check_parse(r"hello\\t", vec![text(r"hello\t")]);

    // \\\t is \ and a tab.
    check_parse(r"\\\thello", vec![text("\\\thello")]);

    // \\\\t is \\t.
    check_parse(r"\\\\thello", vec![text(r"\\thello")]);

    // A \ at the end, before another character or before a digit stays.
    check_parse(r"hello\", vec![text(r"hello\")]);
    check_parse(r"hello\x", vec![text(r"hello\x")]);
    check_parse(r"hello\0", vec![text(r"hello\0")]);

    check_parse("hello$&", vec![text("hello"), group(0)]);
    check_parse("hello$0", vec![text("hello"), group(0)]);
    check_parse("hello$02", vec![text("hello"), group(0), text("2")]);
    check_parse("hello$1", vec![text("hello"), group(1)]);
    check_parse("hello$2", vec![text("hello"), group(2)]);
    check_parse("hello$9", vec![text("hello"), group(9)]);
    check_parse("$9hello", vec![group(9), text("hello")]);

    check_parse("hello$12", vec![text("hello"), group(12)]);
    check_parse("hello$99", vec![text("hello"), group(99)]);
    check_parse("hello$99a", vec![text("hello"), group(99), text("a")]);
    check_parse("hello$1a", vec![text("hello"), group(1), text("a")]);
    check_parse("hello$100", vec![text("hello"), group(10), text("0")]);
    check_parse("hello$100a", vec![text("hello"), group(10), text("0a")]);
    check_parse("hello$10a0", vec![text("hello"), group(10), text("a0")]);
    check_parse("hello$$", vec![text("hello$")]);
    check_parse("hello$$0", vec![text("hello$0")]);

    check_parse("hello$`", vec![text("hello$`")]);
    check_parse("hello$'", vec![text("hello$'")]);
}

#[test]
fn parse_replace_string_with_case_modifiers() {
    check_parse(r"hello\U$1", vec![text("hello"), group_with(1, &['U'])]);
    check_replace(
        "func privateFunc(",
        r"func (\w+)\(",
        r"func \U$1(",
        "func PRIVATEFUNC(",
    );

    check_parse(r"hello\u$1", vec![text("hello"), group_with(1, &['u'])]);
    check_replace(
        "func privateFunc(",
        r"func (\w+)\(",
        r"func \u$1(",
        "func PrivateFunc(",
    );

    check_parse(r"hello\L$1", vec![text("hello"), group_with(1, &['L'])]);
    check_replace(
        "func privateFunc(",
        r"func (\w+)\(",
        r"func \L$1(",
        "func privatefunc(",
    );

    check_parse(r"hello\l$1", vec![text("hello"), group_with(1, &['l'])]);
    check_replace(
        "func PrivateFunc(",
        r"func (\w+)\(",
        r"func \l$1(",
        "func privateFunc(",
    );

    check_parse(
        r"hello$1\u\u\U$4goodbye",
        vec![
            text("hello"),
            group(1),
            group_with(4, &['u', 'u', 'U']),
            text("goodbye"),
        ],
    );
    check_replace(
        "hellogooDbye",
        r"hello(\w+)",
        r"hello\u\u\l\l\U$1",
        "helloGOodBYE",
    );
}

#[test]
fn replace_has_javascript_semantics() {
    check_replace("hi", "hi", "hello", "hello");
    check_replace("hi", "hi", r"\t", "\t");
    check_replace("hi", "hi", r"\n", "\n");
    check_replace("hi", "hi", r"\\t", r"\t");
    check_replace("hi", "hi", r"\\n", r"\n");

    // Group 0 is the whole match.
    check_replace("hi", "hi", "hello$&", "hellohi");
    check_replace("hi", "hi", "hello$0", "hellohi");
    check_replace("hi", "hi", "hello$&1", "hellohi1");
    check_replace("hi", "hi", "hello$01", "hellohi1");

    // $nn is a group only if the regular expression has that many.
    check_replace("hi", "(hi)", "hello$10", "hellohi0");
    check_replace("hi", "(hi)()()()()()()()()()", "hello$10", "hello");
    check_replace("hi", "(hi)", "hello$100", "hellohi00");
    check_replace("hi", "(hi)", "hello$20", "hello$20");
}

#[test]
fn replace_string_for_a_complete_match() {
    check_replace("bla", "bla", "hello", "hello");
    check_replace("bla", "(bla)", "hello", "hello");
    check_replace("bla", "(bla)", "hello$0", "hellobla");

    let search = r#"let\s+(\w+)\s*=\s*require\s*\(\s*['"]([\w\.\-/]+)\s*['"]\s*\)\s*"#;
    check_replace(
        "let fs = require('fs')",
        search,
        "import * as $1 from '$2';",
        "import * as fs from 'fs';",
    );
    check_replace(
        "let something = require('fs')",
        search,
        "import * as $1 from '$2';",
        "import * as something from 'fs';",
    );
    check_replace(
        "let something = require('fs')",
        search,
        "import * as $1 from '$1';",
        "import * as something from 'something';",
    );
    check_replace(
        "let something = require('fs')",
        search,
        "import * as $2 from '$1';",
        "import * as fs from 'something';",
    );
    check_replace(
        "let something = require('fs')",
        search,
        "import * as $0 from '$0';",
        "import * as let something = require('fs') from 'let something = require('fs')';",
    );
    check_replace("for ()", "for(.*)", "cat$1", "cat ()");

    // issue #18111
    check_replace(
        "HRESULT OnAmbientPropertyChange(DISPID   dispid);",
        r"\b\s{3}\b",
        " ",
        " ",
    );
}

#[test]
fn replace_string_for_part_of_the_text() {
    let target = "this is a bla text";
    check_replace(target, "bla", "hello", "hello");
    check_replace(target, "this(?=.*bla)", "that", "that");
    check_replace(target, "(th)is(?=.*bla)", "$1at", "that");
    check_replace(target, "(th)is(?=.*bla)", "$1e", "the");
    check_replace(target, "(th)is(?=.*bla)", "$1ere", "there");
    check_replace(target, "(th)is(?=.*bla)", "$1", "th");
    check_replace(target, "(th)is(?=.*bla)", "ma$1", "math");
    check_replace(target, "(th)is(?=.*bla)", "ma$1s", "maths");
    check_replace(target, "(th)is(?=.*bla)", "$0", "this");
    check_replace(target, "(th)is(?=.*bla)", "$0$1", "thisth");
    check_replace(target, r"bla(?=\stext$)", "foo", "foo");
    check_replace(target, r"b(la)(?=\stext$)", "f$1", "fla");
    check_replace(target, r"b(la)(?=\stext$)", "f$0", "fbla");
    check_replace(target, r"b(la)(?=\stext$)", "$0ah", "blaah");
}

#[test]
fn issue_19740_a_group_that_did_not_match_is_empty() {
    check_replace("abcd", "a(z)?", "a{$1}", "a{}");
}

const PRESERVE_CASE: &[(&[&str], &str, &str)] = &[
    (&["abc"], "Def", "def"),
    (&["Abc"], "Def", "Def"),
    (&["ABC"], "Def", "DEF"),
    (&["abc", "Abc"], "Def", "def"),
    (&["Abc", "abc"], "Def", "Def"),
    (&["ABC", "abc"], "Def", "DEF"),
    (&["aBc", "abc"], "Def", "def"),
    (&["AbC"], "Def", "Def"),
    (&["aBC"], "Def", "def"),
    (&["aBc"], "DeF", "deF"),
    (&["Foo-Bar"], "newfoo-newbar", "Newfoo-Newbar"),
    (
        &["Foo-Bar-Abc"],
        "newfoo-newbar-newabc",
        "Newfoo-Newbar-Newabc",
    ),
    (&["Foo-Bar-abc"], "newfoo-newbar", "Newfoo-newbar"),
    (&["foo-Bar"], "newfoo-newbar", "newfoo-Newbar"),
    (&["foo-BAR"], "newfoo-newbar", "newfoo-NEWBAR"),
    (&["foO-BAR"], "NewFoo-NewBar", "newFoo-NEWBAR"),
    (&["Foo_Bar"], "newfoo_newbar", "Newfoo_Newbar"),
    (
        &["Foo_Bar_Abc"],
        "newfoo_newbar_newabc",
        "Newfoo_Newbar_Newabc",
    ),
    (&["Foo_Bar_abc"], "newfoo_newbar", "Newfoo_newbar"),
    (&["Foo_Bar-abc"], "newfoo_newbar-abc", "Newfoo_newbar-abc"),
    (&["foo_Bar"], "newfoo_newbar", "newfoo_Newbar"),
];

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn build_replace_string_with_case_preserved() {
    for (matches, pattern, expected) in PRESERVE_CASE {
        let actual = with_case_preserved(Some(&strings(matches)), pattern);
        assert_eq!(actual, *expected, "{matches:?} {pattern}");
    }
    let actual = with_case_preserved(Some(&strings(&["Foo_BAR"])), "newfoo_newbar");
    assert_eq!(actual, "Newfoo_NEWBAR");
}

#[test]
fn preserve_case() {
    for (matches, pattern, expected) in PRESERVE_CASE {
        let actual = ReplacePattern::parse(pattern).build(Some(&strings(matches)), true);
        assert_eq!(actual, *expected, "{matches:?} {pattern}");
    }
    let actual = ReplacePattern::parse("newfoo_newbar").build(Some(&strings(&["foo_BAR"])), true);
    assert_eq!(actual, "newfoo_NEWBAR");
}
