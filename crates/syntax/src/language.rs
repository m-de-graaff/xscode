//! The languages with a tree-sitter grammar, and which files are in them. The extensions follow
//! the `contributes.languages` of VS Code 1.150.0's built-in `extensions/rust`,
//! `extensions/typescript-basics`, `extensions/javascript` and `extensions/json`.

use std::path::Path;
use std::sync::OnceLock;

use tree_sitter::Query;

/// The pattern of JSON's keys, again after the rest of its query.
const JSON_KEYS: &str = "(pair key: (_) @string.special.key)";

/// A language with a grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Rust,
    TypeScript,
    /// TypeScript with JSX: VS Code's `typescriptreact`.
    Tsx,
    /// JavaScript, with JSX: VS Code's `javascript` and `javascriptreact`.
    JavaScript,
    /// JSON, also with comments: VS Code's `json` and `jsonc`.
    Json,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::Rust,
        Language::TypeScript,
        Language::Tsx,
        Language::JavaScript,
        Language::Json,
    ];

    /// The language of a file, by its extension or its name, as VS Code picks it.
    pub fn for_path(path: &Path) -> Option<Language> {
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        let by_name = match name.as_str() {
            ".babelrc" | ".eslintrc" | ".jshintrc" | ".jscsrc" | ".swcrc" | ".hintrc"
            | ".jsfmtrc" | ".bowerrc" | ".code-workspace" => Some(Language::Json),
            _ => None,
        };
        if by_name.is_some() {
            return by_name;
        }
        let extension = name.rsplit_once('.')?.1;
        match extension {
            "rs" => Some(Language::Rust),
            "ts" | "cts" | "mts" => Some(Language::TypeScript),
            "tsx" => Some(Language::Tsx),
            "js" | "mjs" | "cjs" | "es6" | "pac" | "jsx" => Some(Language::JavaScript),
            "json" | "jsonc" | "jsonl" | "webmanifest" | "har" | "jsonld" | "geojson"
            | "code-workspace" | "code-snippets" => Some(Language::Json),
            _ => None,
        }
    }

    /// The name VS Code shows for it.
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::TypeScript => "TypeScript",
            Language::Tsx => "TypeScript JSX",
            Language::JavaScript => "JavaScript",
            Language::Json => "JSON",
        }
    }

    pub(crate) fn grammar(self) -> tree_sitter::Language {
        match self {
            Language::Rust => tree_sitter_rust::LANGUAGE.into(),
            Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Language::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Language::Json => tree_sitter_json::LANGUAGE.into(),
        }
    }

    /// The highlight query that comes with the grammar. TypeScript's adds to JavaScript's, as
    /// the grammar says; a later pattern wins over an earlier one for the same node.
    pub(crate) fn highlights(self) -> &'static Query {
        static QUERIES: [OnceLock<Query>; 5] = [const { OnceLock::new() }; 5];
        let index = Language::ALL.iter().position(|l| *l == self).unwrap_or(0);
        QUERIES[index].get_or_init(|| {
            let js = tree_sitter_javascript::HIGHLIGHT_QUERY;
            let jsx = tree_sitter_javascript::JSX_HIGHLIGHT_QUERY;
            let ts = tree_sitter_typescript::HIGHLIGHTS_QUERY;
            let source = match self {
                Language::Rust => tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned(),
                Language::TypeScript => [js, ts].join("\n"),
                Language::Tsx => [js, jsx, ts].join("\n"),
                Language::JavaScript => [js, jsx].join("\n"),
                // Its key pattern comes before `(string) @string`, which would win over it: keys
                // look different from strings in VS Code.
                Language::Json => [tree_sitter_json::HIGHLIGHTS_QUERY, JSON_KEYS].join("\n"),
            };
            // The queries come with the grammars, and a test compiles each.
            Query::new(&self.grammar(), &source).expect("the highlight query of a grammar")
        })
    }
}
