//! Ported from VS Code 1.150.0's
//! `src/vs/editor/test/common/model/bracketPairColorizer/getBracketPairsInRange.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation), and the bracket pairs of an editor.

mod common;

use buffer::{Eol, Position, Range, TextBuffer};
use common::open;
use editor::{BracketInfo, BracketPair, BracketPairs, Editor, EditorOptions, MAX_BRACKET_CHARS};
use syntax::{Brackets, Language};

/// Text with `¹` and `²` (and the other superscript digits) at the places that matter, as
/// VS Code's `AnnotatedDocument`. Returns the text and a range between two marks.
struct Annotated {
    text: String,
    marks: [Option<Position>; 10],
}

impl Annotated {
    fn new(source: &str) -> Annotated {
        const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
        let (mut text, mut marks) = (String::new(), [None; 10]);
        let mut at = Position::new(1, 1);
        for c in source.chars() {
            if let Some(digit) = DIGITS.iter().position(|d| *d == c) {
                marks[digit] = Some(at);
                continue;
            }
            text.push(c);
            if c == '\n' {
                at = Position::new(at.line + 1, 1);
            } else {
                at.column += 1;
            }
        }
        Annotated { text, marks }
    }

    fn range(&self, start: usize, end: usize) -> Range {
        Range::between(self.marks[start].unwrap(), self.marks[end].unwrap())
    }
}

/// VS Code's test language: `<` `>` are brackets, `{}`, `[]` and `()` the colored pairs.
fn parse(text: &str) -> BracketPairs {
    let brackets = Brackets::new(&[("<", ">")], Some(&[("{", "}"), ("[", "]"), ("(", ")")]));
    let buffer = TextBuffer::new(text, Eol::Lf);
    BracketPairs::parse(&brackets.tokens(&buffer), &buffer, 4)
}

fn show(range: Range) -> String {
    format!(
        "[{},{} -> {},{}]",
        range.start.line, range.start.column, range.end.line, range.end.column
    )
}

/// `bracketPairToJSON`: the level, the opening and the closing bracket.
fn pairs(pairs: Vec<BracketPair>) -> Vec<(usize, String, Option<String>)> {
    pairs
        .into_iter()
        .map(|pair| (pair.level, show(pair.open), pair.close.map(show)))
        .collect()
}

fn brackets(brackets: Vec<BracketInfo>) -> Vec<(isize, usize, String)> {
    brackets
        .into_iter()
        .map(|b| (b.level, b.level_of_type, show(b.range)))
        .collect()
}

fn pair(level: usize, open: &str, close: &str) -> (usize, String, Option<String>) {
    (level, open.to_owned(), Some(close.to_owned()))
}

fn bracket(level: isize, level_of_type: usize, range: &str) -> (isize, usize, String) {
    (level, level_of_type, range.to_owned())
}

#[test]
fn basic_1() {
    let doc = Annotated::new("{ ( [] ¹ ) [ ² { } ] () } []");
    let found = parse(&doc.text).pairs_in(doc.range(1, 2));
    assert_eq!(
        pairs(found),
        [
            pair(0, "[1,1 -> 1,2]", "[1,23 -> 1,24]"),
            pair(1, "[1,3 -> 1,4]", "[1,9 -> 1,10]"),
            pair(1, "[1,11 -> 1,12]", "[1,18 -> 1,19]"),
        ]
    );
}

#[test]
fn basic_2() {
    let doc = Annotated::new("{ ( [] ¹ ²) [  { } ] () } []");
    let found = parse(&doc.text).pairs_in(doc.range(1, 2));
    assert_eq!(
        pairs(found),
        [
            pair(0, "[1,1 -> 1,2]", "[1,23 -> 1,24]"),
            pair(1, "[1,3 -> 1,4]", "[1,9 -> 1,10]"),
        ]
    );
}

#[test]
fn basic_empty() {
    let doc = Annotated::new("¹ ² { ( [] ) [  { } ] () } []");
    assert_eq!(parse(&doc.text).pairs_in(doc.range(1, 2)), []);
}

#[test]
fn basic_all() {
    let doc = Annotated::new("¹ { ( [] ) [  { } ] () } [] ²");
    let found = parse(&doc.text).pairs_in(doc.range(1, 2));
    assert_eq!(
        pairs(found),
        [
            pair(0, "[1,2 -> 1,3]", "[1,23 -> 1,24]"),
            pair(1, "[1,4 -> 1,5]", "[1,9 -> 1,10]"),
            pair(2, "[1,6 -> 1,7]", "[1,7 -> 1,8]"),
            pair(1, "[1,11 -> 1,12]", "[1,18 -> 1,19]"),
            pair(2, "[1,14 -> 1,15]", "[1,16 -> 1,17]"),
            pair(1, "[1,20 -> 1,21]", "[1,21 -> 1,22]"),
            pair(0, "[1,25 -> 1,26]", "[1,26 -> 1,27]"),
        ]
    );
}

#[test]
fn get_brackets_in_range() {
    let doc = Annotated::new("¹ { [ ( [ [ (  ) ] ] ) ] } { } ²");
    let found = parse(&doc.text).brackets_in(doc.range(1, 2), false);
    assert_eq!(
        brackets(found),
        [
            bracket(0, 0, "[1,2 -> 1,3]"),
            bracket(1, 0, "[1,4 -> 1,5]"),
            bracket(2, 0, "[1,6 -> 1,7]"),
            bracket(3, 1, "[1,8 -> 1,9]"),
            bracket(4, 2, "[1,10 -> 1,11]"),
            bracket(5, 1, "[1,12 -> 1,13]"),
            bracket(5, 1, "[1,15 -> 1,16]"),
            bracket(4, 2, "[1,17 -> 1,18]"),
            bracket(3, 1, "[1,19 -> 1,20]"),
            bracket(2, 0, "[1,21 -> 1,22]"),
            bracket(1, 0, "[1,23 -> 1,24]"),
            bracket(0, 0, "[1,25 -> 1,26]"),
            bracket(0, 0, "[1,27 -> 1,28]"),
            bracket(0, 0, "[1,29 -> 1,30]"),
        ]
    );
}

#[test]
fn error_brackets() {
    let doc = Annotated::new("¹ { () ] ² ");
    let found: Vec<(isize, String, bool)> = parse(&doc.text)
        .brackets_in(doc.range(1, 2), false)
        .into_iter()
        .map(|b| (b.level, show(b.range), b.invalid))
        .collect();
    assert_eq!(
        found,
        [
            (0, "[1,2 -> 1,3]".to_owned(), true),
            (1, "[1,4 -> 1,5]".to_owned(), false),
            (1, "[1,5 -> 1,6]".to_owned(), false),
            (0, "[1,7 -> 1,8]".to_owned(), true),
        ]
    );
}

#[test]
fn colorized_brackets_vs_brackets() {
    let doc = Annotated::new("¹ {} [<()>] <{>} ²");
    let parsed = parse(&doc.text);
    assert_eq!(
        brackets(parsed.brackets_in(doc.range(1, 2), true)),
        [
            bracket(0, 0, "[1,2 -> 1,3]"),
            bracket(0, 0, "[1,3 -> 1,4]"),
            bracket(0, 0, "[1,5 -> 1,6]"),
            bracket(1, 0, "[1,7 -> 1,8]"),
            bracket(1, 0, "[1,8 -> 1,9]"),
            bracket(0, 0, "[1,10 -> 1,11]"),
            bracket(0, 0, "[1,13 -> 1,14]"),
            bracket(-1, 0, "[1,15 -> 1,16]"),
        ]
    );
    assert_eq!(
        brackets(parsed.brackets_in(doc.range(1, 2), false)),
        [
            bracket(0, 0, "[1,2 -> 1,3]"),
            bracket(0, 0, "[1,3 -> 1,4]"),
            bracket(0, 0, "[1,5 -> 1,6]"),
            bracket(1, 0, "[1,6 -> 1,7]"),
            bracket(2, 0, "[1,7 -> 1,8]"),
            bracket(2, 0, "[1,8 -> 1,9]"),
            bracket(1, 0, "[1,9 -> 1,10]"),
            bracket(0, 0, "[1,10 -> 1,11]"),
            bracket(0, 0, "[1,12 -> 1,13]"),
            bracket(1, 0, "[1,13 -> 1,14]"),
            bracket(0, 0, "[1,14 -> 1,15]"),
            bracket(-1, 0, "[1,15 -> 1,16]"),
        ]
    );
}

/// `matchBracket` and `findEnclosingBrackets` of `bracketPairsImpl.ts`, and the first bracket
/// before and after a place.
#[test]
fn match_and_enclosing() {
    let parsed = parse("a(b[c]d)e)(");
    let at = |column| Position::new(1, column);
    let range = |start, end| Range::new(1, start, 1, end);
    // Next to a bracket: its pair.
    assert_eq!(
        parsed.match_bracket(at(2)),
        Some((range(2, 3), range(8, 9)))
    );
    assert_eq!(
        parsed.match_bracket(at(9)),
        Some((range(2, 3), range(8, 9)))
    );
    // Between `]` and `d`: the `[ ]` pair.
    assert_eq!(
        parsed.match_bracket(at(7)),
        Some((range(4, 5), range(6, 7)))
    );
    // Not next to a bracket.
    assert_eq!(parsed.match_bracket(at(1)), None);
    // An unclosed bracket has no match.
    assert_eq!(parsed.match_bracket(at(12)), None);
    // Inside `( )`, not next to a bracket.
    assert_eq!(parsed.enclosing(at(4)), Some((range(2, 3), range(8, 9))));
    assert_eq!(parsed.enclosing(at(5)), Some((range(4, 5), range(6, 7))));
    assert_eq!(parsed.enclosing(at(10)), None);
    // The unexpected `)` is no bracket to go to.
    assert_eq!(parsed.first_after(at(9)), Some(range(11, 12)));
    assert_eq!(parsed.first_before(at(11)), Some(range(8, 9)));
    assert_eq!(parsed.first_before(at(2)), None);
}

/// Brackets nested deeper than 150 are text, as VS Code's parser has it.
#[test]
fn deep_nesting_is_text() {
    let text = format!("{}{}", "(".repeat(160), ")".repeat(160));
    let parsed = parse(&text);
    let all = parsed.brackets_in(Range::new(1, 1, 1, 400), false);
    // 150 pairs, then 10 unexpected `)`.
    assert_eq!(all.len(), 310);
    assert_eq!(all.iter().filter(|b| b.invalid).count(), 10);
}

fn parse_editor(editor: &mut Editor) {
    while let Some(job) = editor.parse_job() {
        let parsed = job.run();
        editor.parsed(parsed);
    }
    editor.refresh_brackets();
}

fn colored(editor: &Editor) -> Vec<String> {
    let pairs = editor.bracket_pairs().expect("brackets found");
    let lines = editor.buffer().line_count();
    pairs
        .brackets_in(Range::new(1, 1, lines, usize::MAX), true)
        .into_iter()
        .map(|b| format!("{}{}", show(b.range), if b.invalid { "!" } else { "" }))
        .collect()
}

/// The brackets of an editor come from its syntax tree, and are none without a language.
#[test]
fn editor_brackets_from_the_tree() {
    let mut editor = open(&["fn f() { \"(\" }"]);
    parse_editor(&mut editor);
    assert!(editor.bracket_pairs().is_none());
    editor.set_language(Some(Language::Rust));
    parse_editor(&mut editor);
    assert_eq!(
        colored(&editor),
        [
            "[1,5 -> 1,6]",
            "[1,6 -> 1,7]",
            "[1,8 -> 1,9]",
            "[1,14 -> 1,15]"
        ]
    );
}

/// Until they are found again, the brackets move with the text; a bracket an edit touches goes.
#[test]
fn brackets_move_with_edits() {
    let mut editor = open(&["fn f() {}", "g(1)"]);
    editor.set_language(Some(Language::Rust));
    parse_editor(&mut editor);
    editor.set_selections(&[common::cur(1, 1)]);
    editor.type_text("x");
    assert!(editor.brackets_stale());
    assert_eq!(
        colored(&editor),
        [
            "[1,6 -> 1,7]",
            "[1,7 -> 1,8]",
            "[1,9 -> 1,10]",
            "[1,10 -> 1,11]",
            "[2,2 -> 2,3]",
            "[2,4 -> 2,5]"
        ]
    );
    // Typing over `(` of line 2.
    editor.set_selections(&[common::sel(2, 2, 2, 3)]);
    editor.type_text("[");
    assert_eq!(
        colored(&editor),
        [
            "[1,6 -> 1,7]",
            "[1,7 -> 1,8]",
            "[1,9 -> 1,10]",
            "[1,10 -> 1,11]"
        ]
    );
    parse_editor(&mut editor);
    assert!(!editor.brackets_stale());
    assert_eq!(
        colored(&editor),
        [
            "[1,6 -> 1,7]",
            "[1,7 -> 1,8]",
            "[1,9 -> 1,10]",
            "[1,10 -> 1,11]",
            "[2,2 -> 2,3]!",
            "[2,4 -> 2,5]!"
        ]
    );
}

/// Text typed right after a closing bracket is not inside its pair until the pairs are found again.
#[test]
fn text_after_a_closing_bracket_is_outside_its_pair() {
    let mut editor = open(&["f(a)"]);
    editor.set_language(Some(Language::Rust));
    parse_editor(&mut editor);
    editor.set_selections(&[common::cur(1, 5)]);
    editor.type_text("xyz");
    let pairs = editor.bracket_pairs().expect("brackets found");
    assert_eq!(pairs.enclosing(Position::new(1, 6)), None);
    assert_eq!(
        pairs.pairs_in(Range::new(1, 3, 1, 3))[0].range,
        Range::new(1, 2, 1, 5)
    );
}

/// Text that grows past `MAX_BRACKET_CHARS` has no pairs, as VS Code drops its tree
/// (`updateBracketPairsTree` in `bracketPairsImpl.ts`); they come back when it shrinks.
#[test]
fn text_grown_too_large_has_no_pairs() {
    let filler = " ".repeat(MAX_BRACKET_CHARS - 10);
    let mut editor = open(&["[1]", &filler]);
    editor.set_language(Some(Language::Json));
    parse_editor(&mut editor);
    assert!(editor.bracket_pairs().is_some());
    editor.set_selections(&[common::cur(1, 1)]);
    editor.type_text("[2] [3] [4]");
    assert!(editor.bracket_pairs().is_none());
    parse_editor(&mut editor);
    assert!(editor.bracket_pairs().is_none());
    // Typing is undone a word at a time.
    while editor.buffer().len_chars() > MAX_BRACKET_CHARS {
        editor.undo();
    }
    parse_editor(&mut editor);
    assert!(editor.bracket_pairs().is_some());
}

/// A change of the tab size while the pairs are being found: they are found again, as the guides
/// measure indentation in tabs.
#[test]
fn a_tab_size_change_while_finding_finds_the_pairs_again() {
    let mut editor = open(&["fn f() {", "\tg();", "}"]);
    editor.set_language(Some(Language::Rust));
    while let Some(job) = editor.parse_job() {
        let parsed = job.run();
        editor.parsed(parsed);
    }
    let job = editor.bracket_job().expect("a job to run");
    let tab_size = editor.options().tab_size;
    editor.set_options(EditorOptions {
        tab_size: tab_size * 2,
        ..editor.options().clone()
    });
    assert_eq!(editor.options().tab_size, tab_size * 2);
    editor.brackets_found(job.run());
    assert!(editor.brackets_stale());
    editor.refresh_brackets();
    assert!(!editor.brackets_stale());
}
