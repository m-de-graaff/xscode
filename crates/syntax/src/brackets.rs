//! The brackets of a language, and where they are in a text. Follows VS Code 1.150.0's
//! `src/vs/editor/common/languages/supports/languageBracketsConfiguration.ts` and
//! `src/vs/editor/common/model/bracketPairsTextModelPart/bracketPairsTree/{brackets,tokenizer}.ts`
//! (MIT, Copyright (c) Microsoft Corporation). The pairs of each language are those of its
//! `language-configuration.json` in VS Code's built-in extensions.
//!
//! VS Code looks for brackets only in tokens of the type "other", not in strings, comments or
//! regular expressions, and not in the scopes a grammar marks as unbalanced. Here the syntax tree
//! says where those are: the nodes of strings, comments and regular expressions, and for `<` `>`
//! whether they bracket type parameters or arguments.

use std::sync::OnceLock;

use buffer::{Range, TextBuffer};
use tree_sitter::{Node, TreeCursor};

use crate::{Language, Snapshot};

/// The opening brackets a closing bracket closes: a bit for each id.
pub type BracketIds = u64;

/// What a bracket text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bracket {
    /// An opening bracket, by the id of its text.
    Opening(u8),
    /// A closing bracket. `colorized` are the opening brackets with which it makes a colored pair.
    Closing {
        closes: BracketIds,
        colorized: BracketIds,
    },
}

/// A bracket in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketToken {
    pub range: Range,
    pub bracket: Bracket,
}

/// The brackets of a language.
#[derive(Debug, Clone)]
pub struct Brackets {
    /// By the opening bracket's id.
    openings: Vec<String>,
    /// In the order VS Code's regular expression tries them: the texts sorted, then reversed.
    entries: Vec<Entry>,
    /// The first bytes of the brackets, in lower case.
    first: [bool; 256],
}

#[derive(Debug, Clone)]
struct Entry {
    /// In lower case.
    text: String,
    bracket: Bracket,
    /// A word char starts or ends it: it needs a word boundary there.
    word_start: bool,
    word_end: bool,
}

/// VS Code's `\w`.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Brackets {
    /// The pairs of `brackets`, and those of `colorized`, which are the ones colored. Without
    /// `colorized`, every pair of `brackets` but `<` `>` is colored, as VS Code does.
    pub fn new(brackets: &[(&str, &str)], colorized: Option<&[(&str, &str)]>) -> Brackets {
        let valid = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .filter(|(open, close)| !open.is_empty() && !close.is_empty())
                .map(|(open, close)| (open.to_lowercase(), close.to_lowercase()))
                .collect()
        };
        let pairs = valid(brackets);
        let colorized = match colorized {
            Some(colorized) => valid(colorized),
            None => pairs
                .iter()
                .filter(|(open, close)| !(open == "<" && close == ">"))
                .cloned()
                .collect(),
        };
        let mut openings: Vec<String> = Vec::new();
        // Closing text, the ids it closes, the ids it colors.
        let mut closings: Vec<(String, BracketIds, BracketIds)> = Vec::new();
        let mut add = |open: &str, close: &str, colored: bool| {
            let id = match openings.iter().position(|o| o == open) {
                Some(id) => id,
                None => {
                    openings.push(open.to_owned());
                    openings.len() - 1
                }
            };
            let index = match closings.iter().position(|(c, _, _)| c == close) {
                Some(index) => index,
                None => {
                    closings.push((close.to_owned(), 0, 0));
                    closings.len() - 1
                }
            };
            closings[index].1 |= 1 << id;
            if colored {
                closings[index].2 |= 1 << id;
            }
        };
        for (open, close) in &pairs {
            add(open, close, false);
        }
        for (open, close) in &colorized {
            add(open, close, true);
        }
        let entry = |text: &str, bracket| Entry {
            text: text.to_owned(),
            bracket,
            word_start: text.starts_with(|c| is_word(c) || c == ' '),
            word_end: text.ends_with(|c| is_word(c) || c == ' '),
        };
        let mut entries: Vec<Entry> = openings
            .iter()
            .enumerate()
            .map(|(id, text)| entry(text, Bracket::Opening(id as u8)))
            .collect();
        for (text, closes, colorized) in &closings {
            // A text that both opens and closes is an opening bracket, as in VS Code's map.
            if !openings.contains(text) {
                entries.push(entry(
                    text,
                    Bracket::Closing {
                        closes: *closes,
                        colorized: *colorized,
                    },
                ));
            }
        }
        entries.sort_by(|a, b| b.text.cmp(&a.text));
        let mut first = [false; 256];
        for entry in &entries {
            first[entry.text.as_bytes()[0] as usize] = true;
            first[entry.text.to_uppercase().as_bytes()[0] as usize] = true;
        }
        Brackets {
            openings,
            entries,
            first,
        }
    }

    /// The brackets of a language, from its `language-configuration.json`.
    pub fn of(language: Language) -> &'static Brackets {
        static BRACKETS: [OnceLock<Brackets>; 5] = [const { OnceLock::new() }; 5];
        let index = Language::ALL
            .iter()
            .position(|l| *l == language)
            .unwrap_or(0);
        BRACKETS[index].get_or_init(|| match language {
            Language::Rust => Brackets::new(&[("{", "}"), ("[", "]"), ("(", ")")], None),
            // `typescript-basics`, for TypeScript and TSX.
            Language::TypeScript | Language::Tsx => Brackets::new(
                &[("${", "}"), ("{", "}"), ("[", "]"), ("(", ")")],
                Some(&[("(", ")"), ("[", "]"), ("{", "}"), ("<", ">")]),
            ),
            Language::JavaScript => {
                Brackets::new(&[("${", "}"), ("{", "}"), ("[", "]"), ("(", ")")], None)
            }
            Language::Json => Brackets::new(&[("{", "}"), ("[", "]")], None),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The id of an opening bracket's text.
    pub fn opening_id(&self, text: &str) -> Option<u8> {
        let text = text.to_lowercase();
        self.openings
            .iter()
            .position(|o| *o == text)
            .map(|id| id as u8)
    }

    /// The text of an opening bracket.
    pub fn opening_text(&self, id: u8) -> &str {
        &self.openings[id as usize]
    }

    /// What a text is, if it is a bracket; without case.
    pub fn kind(&self, text: &str) -> Option<Bracket> {
        let text = text.to_lowercase();
        self.entries
            .iter()
            .find(|entry| entry.text == text)
            .map(|entry| entry.bracket)
    }

    /// The brackets of a text that has no tokens: all of it is "other", as VS Code's
    /// `FastTokenizer` has it.
    pub fn tokens(&self, buffer: &TextBuffer) -> Vec<BracketToken> {
        let text = buffer.text();
        let mut found = Vec::new();
        self.scan(&text, 0, text.len(), &mut found);
        to_tokens(buffer, &text, &found)
    }

    /// The brackets between two bytes of `text`, as (byte, length in bytes, bracket).
    fn scan(&self, text: &str, start: usize, end: usize, found: &mut Vec<(usize, usize, Bracket)>) {
        let region = &text[start..end];
        let bytes = region.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            if !self.first[bytes[at] as usize] || !region.is_char_boundary(at) {
                at += 1;
                continue;
            }
            match self.match_at(region, at) {
                Some((length, bracket)) => {
                    found.push((start + at, length, bracket));
                    at += length;
                }
                None => at += 1,
            }
        }
    }

    /// The bracket that starts at `at`, the first that matches in VS Code's order.
    fn match_at(&self, region: &str, at: usize) -> Option<(usize, Bracket)> {
        let rest = &region[at..];
        let before = region[..at].chars().next_back();
        let boundary =
            |a: Option<char>, b: Option<char>| a.is_some_and(is_word) != b.is_some_and(is_word);
        self.entries.iter().find_map(|entry| {
            let length = entry.text.len();
            let candidate = rest.get(..length)?;
            if candidate.to_lowercase() != entry.text {
                return None;
            }
            if entry.word_start && !boundary(before, candidate.chars().next()) {
                return None;
            }
            if entry.word_end
                && !boundary(candidate.chars().next_back(), rest[length..].chars().next())
            {
                return None;
            }
            Some((length, entry.bracket))
        })
    }
}

/// Byte offsets to ranges of the buffer.
fn to_tokens(
    buffer: &TextBuffer,
    text: &str,
    found: &[(usize, usize, Bracket)],
) -> Vec<BracketToken> {
    let mut tokens = Vec::with_capacity(found.len());
    // Chars before the byte `byte`, counted on from the last one.
    let (mut byte, mut chars) = (0, 0);
    for &(start, length, bracket) in found {
        chars += text[byte..start].chars().count();
        byte = start;
        let begin = buffer.position_at(chars);
        let length_chars = text[start..start + length].chars().count();
        let end = buffer.position_at(chars + length_chars);
        tokens.push(BracketToken {
            range: Range::between(begin, end),
            bracket,
        });
    }
    tokens
}

/// Where brackets are not looked for, and which `<` `>` are brackets.
struct Skips {
    /// Byte ranges, ordered and apart.
    skipped: Vec<std::ops::Range<usize>>,
    /// The bytes of `<` and `>` that bracket types.
    angles: Vec<usize>,
}

/// The nodes in which brackets are not looked for, as VS Code's grammars make strings, comments
/// and regular expressions of them.
fn is_skipped(language: Language, node: &Node) -> bool {
    match language {
        Language::Rust => matches!(
            node.kind(),
            "line_comment"
                | "block_comment"
                | "string_literal"
                | "raw_string_literal"
                | "char_literal"
        ),
        Language::TypeScript | Language::Tsx | Language::JavaScript => match node.kind() {
            "comment" | "regex" | "template_string" => true,
            // `meta.import string.quoted` is "other" in VS Code's JavaScript and TypeScript
            // grammars.
            "string" => node
                .parent()
                .is_none_or(|parent| parent.kind() != "import_statement"),
            _ => false,
        },
        Language::Json => matches!(node.kind(), "comment" | "string"),
    }
}

/// `<` and `>` of type parameters and arguments, not of a type assertion (`meta.brace.angle`,
/// unbalanced in VS Code's TypeScript grammar).
fn is_type_angle(node: &Node) -> bool {
    if !matches!(node.kind(), "<" | ">") {
        return false;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        "type_parameters" => true,
        "type_arguments" => parent
            .parent()
            .is_none_or(|grand| grand.kind() != "type_assertion"),
        _ => false,
    }
}

fn skips(snapshot: &Snapshot) -> Skips {
    let language = snapshot.language;
    let mut skips = Skips {
        skipped: Vec::new(),
        angles: Vec::new(),
    };
    let mut cursor = snapshot.tree.walk();
    walk(language, &mut cursor, &mut skips);
    skips
}

/// Visits every node once, in order, without going into skipped ones.
fn walk(language: Language, cursor: &mut TreeCursor, skips: &mut Skips) {
    loop {
        let node = cursor.node();
        let mut descend = true;
        if is_skipped(language, &node) {
            descend = false;
            skip(language, &node, skips);
        } else if is_type_angle(&node) {
            skips.angles.push(node.start_byte());
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

/// Skips a node, but not the substitutions of a template string, which are code.
fn skip(language: Language, node: &Node, skips: &mut Skips) {
    let mut start = node.start_byte();
    if node.kind() == "template_string" {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "template_substitution" {
                skips.skipped.push(start..child.start_byte());
                start = child.end_byte();
                // A cursor of its own stays inside it.
                walk(language, &mut child.walk(), skips);
            }
        }
    }
    skips.skipped.push(start..node.end_byte());
}

impl Snapshot {
    /// The brackets of the text the tree was parsed from, in order.
    pub fn bracket_tokens(&self, buffer: &TextBuffer) -> Vec<BracketToken> {
        let brackets = Brackets::of(self.language);
        let skips = skips(self);
        let text = buffer.text();
        let mut found = Vec::new();
        let mut at = 0;
        for skipped in &skips.skipped {
            if skipped.start > at {
                brackets.scan(&text, at, skipped.start, &mut found);
            }
            at = at.max(skipped.end);
        }
        if at < text.len() {
            brackets.scan(&text, at, text.len(), &mut found);
        }
        found.retain(|(byte, _, _)| {
            let angle = matches!(text.as_bytes()[*byte], b'<' | b'>');
            !angle || skips.angles.binary_search(byte).is_ok()
        });
        to_tokens(buffer, &text, &found)
    }
}
