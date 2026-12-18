//! Foldable ranges from the syntax tree. The grammars come without folding queries, so the patterns
//! are our own: the nodes VS Code's TypeScript and JSON language servers make outlining spans of
//! (`services/outliningElementsCollector.ts` in TypeScript, `jsonFolding.ts` in
//! vscode-json-languageservice), for Rust the same kinds of nodes. A range ends on the line before
//! a closing bracket, as VS Code's `adjustFoldingEnd` in
//! `extensions/typescript-language-features/src/languageFeatures/folding.ts` does.

use std::sync::OnceLock;

use buffer::TextBuffer;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, Query, QueryCursor, Tree};

use crate::Language;

/// What a fold holds: commands fold all of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldKind {
    Comment,
    Imports,
}

/// Lines `start` to `end`, from 1, that fold to the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fold {
    pub start: usize,
    pub end: usize,
    pub kind: Option<FoldKind>,
}

/// The tree of a text as it was parsed, for work on another thread.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub(crate) language: Language,
    pub(crate) tree: Tree,
}

/// `@fold`: a node of brackets or a block; `@comment`: a comment, and lines of line comments in a
/// row; `@import`: an import, and imports in a row.
fn source(language: Language) -> &'static str {
    match language {
        Language::Rust => {
            r#"
            [(block) (declaration_list) (field_declaration_list)
             (ordered_field_declaration_list) (enum_variant_list) (match_block) (use_list)
             (token_tree) (arguments) (parameters) (type_parameters) (type_arguments)
             (array_expression) (tuple_expression) (field_initializer_list)
             (parenthesized_expression) (string_literal) (raw_string_literal)] @fold
            [(line_comment) (block_comment)] @comment
            (use_declaration) @import
            "#
        }
        Language::TypeScript => {
            r#"
            [(statement_block) (class_body) (object) (object_pattern) (array) (array_pattern)
             (arguments) (formal_parameters) (switch_body) (switch_case) (switch_default)
             (template_string) (named_imports) (export_clause) (parenthesized_expression)
             (enum_body) (interface_body) (object_type) (type_parameters) (type_arguments)] @fold
            (comment) @comment
            (import_statement) @import
            "#
        }
        Language::Tsx => {
            r#"
            [(statement_block) (class_body) (object) (object_pattern) (array) (array_pattern)
             (arguments) (formal_parameters) (switch_body) (switch_case) (switch_default)
             (template_string) (named_imports) (export_clause) (parenthesized_expression)
             (enum_body) (interface_body) (object_type) (type_parameters) (type_arguments)
             (jsx_element) (jsx_self_closing_element)] @fold
            (comment) @comment
            (import_statement) @import
            "#
        }
        Language::JavaScript => {
            r#"
            [(statement_block) (class_body) (object) (object_pattern) (array) (array_pattern)
             (arguments) (formal_parameters) (switch_body) (switch_case) (switch_default)
             (template_string) (named_imports) (export_clause) (parenthesized_expression)
             (jsx_element) (jsx_self_closing_element)] @fold
            (comment) @comment
            (import_statement) @import
            "#
        }
        Language::Json => {
            r#"
            [(object) (array)] @fold
            (comment) @comment
            "#
        }
    }
}

impl Language {
    /// The folding query, compiled once.
    pub(crate) fn folds(self) -> &'static Query {
        static QUERIES: [OnceLock<Query>; 5] = [const { OnceLock::new() }; 5];
        let index = Language::ALL.iter().position(|l| *l == self).unwrap_or(0);
        QUERIES[index].get_or_init(|| {
            // Our own patterns, which a test compiles for each language.
            Query::new(&self.grammar(), source(self)).expect("the folding query of a language")
        })
    }
}

/// The closing brackets after which a range ends a line early, so that the bracket stays in view.
const PAIR_ENDS: &[u8] = b"}])`>";

/// The first and last line of a node, from 1. A node that ends at the start of a line, such as a
/// line comment with its line break, ends on the line before.
fn lines_of(node: &Node) -> (usize, usize) {
    let (start, end) = (node.start_position(), node.end_position());
    let last = if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    };
    (start.row + 1, last + 1)
}

/// A comment on a line of its own, not after code.
fn alone_on_line(node: &Node, buffer: &TextBuffer) -> bool {
    let (line, column) = (node.start_position().row + 1, node.start_position().column);
    // At least `column` bytes, as a char is at least one byte.
    let before = buffer.line_prefix(line, column);
    before
        .get(..column)
        .is_some_and(|before| before.chars().all(char::is_whitespace))
}

impl Snapshot {
    pub fn language(&self) -> Language {
        self.language
    }

    /// The foldable ranges of the text the tree was parsed from, in no particular order. Ranges of
    /// one line are left out.
    pub fn folds(&self, buffer: &TextBuffer) -> Vec<Fold> {
        let query = self.language.folds();
        let names = query.capture_names();
        let mut cursor = QueryCursor::new();
        let mut folds = Vec::new();
        // Line comments and imports in a row become one range: the last one so far.
        let mut comments: Option<(usize, usize)> = None;
        let mut imports: Option<(usize, usize)> = None;
        let push_group = |folds: &mut Vec<Fold>, group: Option<(usize, usize)>, kind| {
            if let Some((start, end)) = group.filter(|(start, end)| end > start) {
                folds.push(Fold {
                    start,
                    end,
                    kind: Some(kind),
                });
            }
        };
        let bytes = |node: &Node| {
            let mut text = String::new();
            for chunk in buffer.byte_chunks(node.byte_range()) {
                text.push_str(chunk);
            }
            text
        };
        let mut found = cursor.captures(query, self.tree.root_node(), &[] as &[u8]);
        while let Some((found, index)) = found.next() {
            let capture = found.captures()[*index];
            let node = capture.node;
            let (start, end) = lines_of(&node);
            match names[capture.index as usize] {
                "fold" => {
                    if end <= start {
                        continue;
                    }
                    let last = buffer
                        .byte_chunks(node.end_byte() - 1..node.end_byte())
                        .next()
                        .and_then(|chunk| chunk.bytes().next());
                    let end = if last.is_some_and(|byte| PAIR_ENDS.contains(&byte)) {
                        (end - 1).max(start)
                    } else {
                        end
                    };
                    if end > start {
                        folds.push(Fold {
                            start,
                            end,
                            kind: None,
                        });
                    }
                }
                "comment" => {
                    let text = bytes(&node);
                    let line_comment = text.starts_with("//");
                    if !line_comment {
                        if end > start {
                            folds.push(Fold {
                                start,
                                end,
                                kind: Some(FoldKind::Comment),
                            });
                        }
                        continue;
                    }
                    // Region markers fold of their own, and end a group of comments.
                    let marker = is_region_marker(&text);
                    let joins = comments.is_some_and(|(_, last)| last + 1 == start);
                    if marker || !alone_on_line(&node, buffer) || !joins {
                        push_group(&mut folds, comments.take(), FoldKind::Comment);
                    }
                    if !marker && alone_on_line(&node, buffer) {
                        comments = Some(match comments {
                            Some((first, _)) => (first, end),
                            None => (start, end),
                        });
                    }
                }
                "import" => {
                    let joins = imports.is_some_and(|(_, last)| last + 1 == start);
                    if !joins {
                        push_group(&mut folds, imports.take(), FoldKind::Imports);
                    }
                    imports = Some(match imports {
                        Some((first, _)) if joins => (first, end),
                        _ => (start, end),
                    });
                }
                _ => {}
            }
        }
        push_group(&mut folds, comments, FoldKind::Comment);
        push_group(&mut folds, imports, FoldKind::Imports);
        folds
    }
}

/// `// #region` or `// #endregion`, with or without `#`.
fn is_region_marker(comment: &str) -> bool {
    let rest = comment.trim_start_matches('/').trim_start();
    let rest = rest.strip_prefix('#').unwrap_or(rest);
    ["region", "endregion"].iter().any(|word| {
        rest.strip_prefix(word)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}
