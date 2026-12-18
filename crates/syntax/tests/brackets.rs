//! The brackets of each language with a grammar, as VS Code finds them: not in strings, comments
//! or regular expressions, and `<` `>` only where they bracket types.

use buffer::{Eol, TextBuffer};
use syntax::{Bracket, BracketToken, Brackets, Language, Syntax};

/// The brackets of a text, as `text@line:column`.
fn brackets(language: Language, lines: &[&str]) -> Vec<String> {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).expect("a parse to run");
    syntax.parsed(job.run());
    let snapshot = syntax.snapshot().expect("a tree that matches the text");
    snapshot
        .bracket_tokens(&buffer)
        .into_iter()
        .map(|token| describe(&buffer, &token))
        .collect()
}

fn describe(buffer: &TextBuffer, token: &BracketToken) -> String {
    let text = buffer.text_in_range(token.range);
    format!(
        "{text}@{}:{}",
        token.range.start.line, token.range.start.column
    )
}

/// `brackets.test.ts` "Basic": each bracket text, its kind and the opening brackets it closes,
/// with VS Code's Verilog and LaTeX brackets.
#[test]
fn bracket_kinds() {
    let brackets = Brackets::new(
        &[
            ("{", "}"),
            ("[", "]"),
            ("(", ")"),
            ("begin", "end"),
            ("case", "endcase"),
            ("casez", "endcase"),
            ("\\left(", "\\right)"),
            ("\\left(", "\\right."),
            ("\\left.", "\\right)"),
            ("\\left[", "\\right]"),
            ("\\left[", "\\right."),
            ("\\left.", "\\right]"),
        ],
        None,
    );
    let id = |text: &str| brackets.opening_id(text).expect("an opening bracket");
    let set = |texts: &[&str]| texts.iter().fold(0u64, |set, text| set | 1 << id(text));
    for text in [
        "{", "[", "(", "begin", "case", "casez", "\\left(", "\\left.", "\\left[",
    ] {
        assert_eq!(
            brackets.kind(text),
            Some(Bracket::Opening(id(text))),
            "{text}"
        );
    }
    let closing = [
        ("}", vec!["{"]),
        ("]", vec!["["]),
        (")", vec!["("]),
        ("end", vec!["begin"]),
        ("endcase", vec!["case", "casez"]),
        ("\\right)", vec!["\\left(", "\\left."]),
        ("\\right.", vec!["\\left(", "\\left["]),
        ("\\right]", vec!["\\left[", "\\left."]),
    ];
    for (text, closes) in closing {
        let ids = set(&closes);
        assert_eq!(
            brackets.kind(text),
            Some(Bracket::Closing {
                closes: ids,
                colorized: ids,
            }),
            "{text}"
        );
    }
    // Matched without case, as VS Code's regular expression with `i`.
    assert_eq!(brackets.kind("BEGIN"), brackets.kind("begin"));
}

/// Word brackets need a word boundary on their word side, and the longest bracket wins where
/// several start, as in VS Code's `prepareBracketForRegExp` and its reverse-sorted alternatives.
#[test]
fn word_brackets_and_longest_first() {
    let brackets = Brackets::new(
        &[("begin", "end"), ("case", "endcase"), ("casez", "endcase")],
        None,
    );
    let buffer = TextBuffer::new("begin beginner end casez endcase legend end", Eol::Lf);
    let found: Vec<String> = brackets
        .tokens(&buffer)
        .iter()
        .map(|token| describe(&buffer, token))
        .collect();
    assert_eq!(
        found,
        [
            "begin@1:1",
            "end@1:16",
            "casez@1:20",
            "endcase@1:26",
            "end@1:41"
        ]
    );
}

/// `colorizedBracketPairs` add brackets and are the only ones colored; without them, every pair
/// but `<` `>` is (`languageBracketsConfiguration.ts`).
#[test]
fn colorized_pairs() {
    let brackets = Brackets::new(&[("<", ">")], Some(&[("{", "}"), ("(", ")")]));
    let angle = brackets.opening_id("<").unwrap();
    let curly = brackets.opening_id("{").unwrap();
    assert_eq!(
        brackets.kind(">"),
        Some(Bracket::Closing {
            closes: 1 << angle,
            colorized: 0,
        })
    );
    assert_eq!(
        brackets.kind("}"),
        Some(Bracket::Closing {
            closes: 1 << curly,
            colorized: 1 << curly,
        })
    );
    let default = Brackets::new(&[("{", "}"), ("<", ">")], None);
    assert!(matches!(
        default.kind(">"),
        Some(Bracket::Closing { colorized: 0, .. })
    ));
}

#[test]
fn rust_skips_strings_chars_and_comments() {
    let found = brackets(
        Language::Rust,
        &[
            "fn f(a: [u8; 2]) -> Vec<u8> {",
            "    // (comment)",
            "    let s = \"(string)\"; let r = r#\"[raw]\"#;",
            "    let c = '(';",
            "    /* {block} */",
            "    g(&a[0..])",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "(@1:5", "[@1:9", "]@1:15", ")@1:16", "{@1:29", "(@6:6", "[@6:9", "]@6:13", ")@6:14",
            "}@7:1",
        ]
    );
}

#[test]
fn typescript_angles_only_around_types() {
    let found = brackets(
        Language::TypeScript,
        &[
            "const m = new Map<string, Array<number>>();",
            "if (a < b && c > d) { f = (x) => x >> 1; }",
            "let y = <T>x; // (comment)",
            "const t = `(${a(1)})`; const r = /[(]/;",
        ],
    );
    assert_eq!(
        found,
        [
            "<@1:18", "<@1:32", ">@1:39", ">@1:40", "(@1:41", ")@1:42", "(@2:4", ")@2:19",
            "{@2:21", "(@2:27", ")@2:29", "}@2:42", "${@4:13", "(@4:16", ")@4:18", "}@4:19",
        ]
    );
}

#[test]
fn tsx_text_brackets_count() {
    let found = brackets(
        Language::Tsx,
        &["const e = <div title=\"(x)\">(y) {z}</div>;"],
    );
    assert_eq!(found, ["(@1:28", ")@1:30", "{@1:32", "}@1:34"]);
}

#[test]
fn javascript_imports_and_templates() {
    let found = brackets(
        Language::JavaScript,
        &[
            "import x from \"./a(b)\";",
            "const t = `${[1]}`; // }",
            "f('(');",
        ],
    );
    assert_eq!(
        found,
        [
            "(@1:19", ")@1:21", "${@2:12", "[@2:14", "]@2:16", "}@2:17", "(@3:2", ")@3:6"
        ]
    );
}

#[test]
fn json_has_curly_and_square_brackets() {
    let found = brackets(Language::Json, &["{\"a(\": [1, {\"b\": \"]\"}]} // (x)"]);
    assert_eq!(
        found,
        ["{@1:1", "[@1:8", "{@1:12", "}@1:21", "]@1:22", "}@1:23"]
    );
}
