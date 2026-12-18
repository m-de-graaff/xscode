//! Parsing, parsing again after edits, and highlights.

use std::path::Path;

use buffer::{Edit, Eol, Range, TextBuffer, TextChange};
use syntax::{Highlight, Language, MAX_LINE_CHARS, Span, Syntax};

fn parsed(language: Language, buffer: &TextBuffer) -> Syntax {
    let mut syntax = Syntax::new(language);
    parse(&mut syntax, buffer);
    syntax
}

fn parse(syntax: &mut Syntax, buffer: &TextBuffer) {
    let job = syntax.parse_job(buffer).expect("a parse to run");
    syntax.parsed(job.run());
    assert!(syntax.is_parsed());
}

/// Applies edits to the buffer and tells the tree. Returns the changes.
fn edit(syntax: &mut Syntax, buffer: &mut TextBuffer, edits: &[Edit]) -> Vec<TextChange> {
    let applied = buffer.apply_edits(edits).unwrap();
    let changes: Vec<TextChange> = applied.into_iter().map(|edit| edit.change).collect();
    syntax.edited(buffer, &changes);
    changes
}

fn insert(line: usize, column: usize, text: &str) -> Edit {
    Edit::new(Range::new(line, column, line, column), text)
}

/// What a line looks like: each span as `text:highlight`.
fn looks(buffer: &TextBuffer, syntax: &Syntax, line: usize) -> Vec<String> {
    let text: Vec<char> = buffer.line(line).chars().collect();
    syntax.highlights(buffer, line..line + 1)[0]
        .iter()
        .map(|Span { chars, highlight }| {
            let part: String = text[chars.clone()].iter().collect();
            format!("{part}:{highlight:?}")
        })
        .collect()
}

#[track_caller]
fn assert_same_as_fresh(syntax: &Syntax, buffer: &TextBuffer) {
    let fresh = parsed(syntax.language(), buffer);
    assert_eq!(syntax.sexp(), fresh.sexp());
    let all = 1..buffer.line_count() + 1;
    assert_eq!(
        syntax.highlights(buffer, all.clone()),
        fresh.highlights(buffer, all)
    );
}

const RUST: &str =
    "/// Adds.\nfn add(a: u32, b: u32) -> u32 {\n    let s = \"sum\\n\";\n    a + b // done\n}\n";

#[test]
fn every_language_parses_and_highlights() {
    let samples = [
        (Language::Rust, "fn main() {}"),
        (Language::TypeScript, "let x: number = 1;"),
        (Language::Tsx, "const a = <div>{x}</div>;"),
        (Language::JavaScript, "const a = <b/>; // c"),
        (Language::Json, "{\"a\": [1, true, null] // c\n}"),
    ];
    for (language, text) in samples {
        let buffer = TextBuffer::new(text, Eol::Lf);
        let syntax = parsed(language, &buffer);
        let line = &syntax.highlights(&buffer, 1..2)[0];
        assert!(!line.is_empty(), "{language:?}: {line:?}");
        assert!(!syntax.sexp().unwrap().contains("ERROR"), "{language:?}");
    }
}

#[test]
fn files_get_vs_codes_languages() {
    let cases = [
        ("main.rs", Some(Language::Rust)),
        ("a/b.ts", Some(Language::TypeScript)),
        ("x.mts", Some(Language::TypeScript)),
        ("App.tsx", Some(Language::Tsx)),
        ("index.js", Some(Language::JavaScript)),
        ("App.JSX", Some(Language::JavaScript)),
        ("package.json", Some(Language::Json)),
        ("settings.jsonc", Some(Language::Json)),
        (".babelrc", Some(Language::Json)),
        ("notes.txt", None),
        ("Makefile", None),
    ];
    for (name, language) in cases {
        assert_eq!(Language::for_path(Path::new(name)), language, "{name}");
    }
}

#[test]
fn capture_names_become_highlights() {
    let cases = [
        ("keyword", Some(Highlight::Keyword)),
        ("keyword.control.return", Some(Highlight::Keyword)),
        ("function.method", Some(Highlight::Function)),
        ("function.macro", Some(Highlight::Macro)),
        ("string.special.key", Some(Highlight::Property)),
        ("string.special", Some(Highlight::String)),
        ("comment.documentation", Some(Highlight::Comment)),
        ("variable.builtin", Some(Highlight::Keyword)),
        ("variable.parameter", Some(Highlight::Parameter)),
        ("type.builtin", Some(Highlight::Type)),
        ("constant.builtin", Some(Highlight::Constant)),
        ("punctuation.bracket", Some(Highlight::Punctuation)),
        ("keywords", None),
        ("embedded", None),
    ];
    for (name, highlight) in cases {
        assert_eq!(Highlight::from_capture(name), highlight, "{name}");
    }
}

#[test]
fn rust_is_highlighted() {
    let buffer = TextBuffer::new(RUST, Eol::Lf);
    let syntax = parsed(Language::Rust, &buffer);
    assert_eq!(looks(&buffer, &syntax, 1), ["/// Adds.:Comment"]);
    assert_eq!(
        looks(&buffer, &syntax, 2),
        [
            "fn:Keyword",
            "add:Function",
            "(:Punctuation",
            "a:Parameter",
            "::Punctuation",
            "u32:Type",
            ",:Punctuation",
            "b:Parameter",
            "::Punctuation",
            "u32:Type",
            "):Punctuation",
            // The query has no capture for `->`.
            "u32:Type",
            "{:Punctuation",
        ]
    );
    assert_eq!(
        looks(&buffer, &syntax, 3),
        [
            "let:Keyword",
            "\"sum:String",
            "\\n:Escape",
            "\":String",
            ";:Punctuation",
        ]
    );
    // Rust's query has few operators: not `=`, `->` or `+`.
    assert_eq!(looks(&buffer, &syntax, 4), ["// done:Comment"]);
}

#[test]
fn json_keys_are_properties() {
    let buffer = TextBuffer::new("{\"a\": 1, \"b\": \"c\"}", Eol::Lf);
    let syntax = parsed(Language::Json, &buffer);
    assert_eq!(
        looks(&buffer, &syntax, 1),
        [
            "\"a\":Property",
            "1:Number",
            "\"b\":Property",
            "\"c\":String",
        ]
    );
}

#[test]
fn a_string_over_lines_is_highlighted_on_each() {
    let buffer = TextBuffer::new("let s = `a\nb\nc`;", Eol::Lf);
    let syntax = parsed(Language::TypeScript, &buffer);
    assert_eq!(looks(&buffer, &syntax, 2), ["b:String"]);
    assert_eq!(looks(&buffer, &syntax, 3), ["c`:String", ";:Punctuation"]);
}

#[test]
fn a_long_line_is_highlighted_up_to_vs_codes_limit() {
    let text = format!("let s = \"{}\";", "x".repeat(MAX_LINE_CHARS));
    let buffer = TextBuffer::new(&text, Eol::Lf);
    let syntax = parsed(Language::Rust, &buffer);
    let spans = &syntax.highlights(&buffer, 1..2)[0];
    assert_eq!(spans.last().unwrap().chars.end, MAX_LINE_CHARS);
}

#[test]
fn typing_parses_the_same_as_starting_over() {
    let mut buffer = TextBuffer::new(RUST, Eol::Lf);
    let mut syntax = parsed(Language::Rust, &buffer);
    for (index, c) in "let t = a * 2; ".chars().enumerate() {
        edit(
            &mut syntax,
            &mut buffer,
            &[insert(4, 5 + index, &c.to_string())],
        );
        parse(&mut syntax, &buffer);
        assert_same_as_fresh(&syntax, &buffer);
    }
    // Deleting a line, and two edits at once.
    edit(
        &mut syntax,
        &mut buffer,
        &[Edit::new(Range::new(1, 1, 2, 1), "")],
    );
    edit(
        &mut syntax,
        &mut buffer,
        &[insert(1, 1, "pub "), insert(3, 1, "    // x\n")],
    );
    parse(&mut syntax, &buffer);
    assert_same_as_fresh(&syntax, &buffer);
}

#[test]
fn edits_with_other_line_endings_and_wide_chars() {
    let mut buffer = TextBuffer::new("let a = \"é€\";\r\nlet b = 1;\r\n", Eol::CrLf);
    let mut syntax = parsed(Language::Rust, &buffer);
    edit(&mut syntax, &mut buffer, &[insert(1, 11, "😀\r\n")]);
    edit(&mut syntax, &mut buffer, &[insert(3, 1, "// 漢字\r\n")]);
    parse(&mut syntax, &buffer);
    assert_same_as_fresh(&syntax, &buffer);
}

#[test]
fn edits_while_a_parse_runs_go_to_its_tree() {
    let mut buffer = TextBuffer::new(RUST, Eol::Lf);
    let mut syntax = parsed(Language::Rust, &buffer);
    edit(&mut syntax, &mut buffer, &[insert(1, 1, "\n")]);
    let job = syntax.parse_job(&buffer).unwrap();
    // A second parse waits for the first.
    assert!(syntax.parse_job(&buffer).is_none());
    edit(&mut syntax, &mut buffer, &[insert(1, 1, "\n\n")]);
    // The old tree moved with the text: the keyword is on line 5 now.
    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:Keyword");
    syntax.parsed(job.run());
    assert!(!syntax.is_parsed());
    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:Keyword");
    parse(&mut syntax, &buffer);
    assert_same_as_fresh(&syntax, &buffer);
}

#[test]
fn after_a_reset_the_next_parse_starts_over() {
    let mut buffer = TextBuffer::new(RUST, Eol::Lf);
    let mut syntax = parsed(Language::Rust, &buffer);
    let job = syntax.parse_job(&buffer);
    assert!(job.is_none(), "nothing changed");
    edit(&mut syntax, &mut buffer, &[insert(1, 1, "x")]);
    let job = syntax.parse_job(&buffer).unwrap();
    buffer.set_eol(Eol::CrLf);
    syntax.reset();
    assert!(syntax.highlights(&buffer, 1..3).iter().all(Vec::is_empty));
    // The parse that ran is of the old text: thrown away.
    syntax.parsed(job.run());
    assert_eq!(syntax.sexp(), None);
    parse(&mut syntax, &buffer);
    assert_same_as_fresh(&syntax, &buffer);
}

#[test]
fn a_minified_file_is_highlighted_quickly() {
    // One line of 600,000 numbers: only the first 20,000 chars are colored.
    let text = format!("[{}1]", "1,".repeat(300_000));
    let buffer = TextBuffer::new(&text, Eol::Lf);
    let syntax = parsed(Language::Json, &buffer);
    let start = std::time::Instant::now();
    let spans = &syntax.highlights(&buffer, 1..2)[0];
    assert!(
        start.elapsed() < std::time::Duration::from_millis(500),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(spans.last().unwrap().chars.end, MAX_LINE_CHARS);
    // Drawn again, the same lines cost nothing.
    let start = std::time::Instant::now();
    assert_eq!(&syntax.highlights(&buffer, 1..2)[0], spans);
    assert!(start.elapsed() < std::time::Duration::from_millis(5));
}
