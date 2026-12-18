//! Foldable ranges from the syntax tree, for each language with a grammar.

use buffer::{Eol, TextBuffer};
use syntax::{Fold, FoldKind, Language, Syntax};

/// The folds of a text, ordered by their first line, as (first, last, kind).
fn folds(language: Language, lines: &[&str]) -> Vec<(usize, usize, Option<FoldKind>)> {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).expect("a parse to run");
    syntax.parsed(job.run());
    let snapshot = syntax.snapshot().expect("a tree that matches the text");
    let mut folds: Vec<_> = snapshot
        .folds(&buffer)
        .into_iter()
        .map(|Fold { start, end, kind }| (start, end, kind))
        .collect();
    folds.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
    folds
}

#[test]
fn every_language_has_a_folding_query() {
    for language in Language::ALL {
        folds(language, &[""]);
    }
}

/// Each block and bracket that spans lines; line comments in a row, block comments, `use`s in a row. A range ends on the line before its closing bracket. Region markers are folded by the editor.
#[test]
fn rust_blocks_brackets_comments_and_imports() {
    let rust = folds(
        Language::Rust,
        &[
            "use std::io;",
            "use std::fmt::{",
            "    Display,",
            "    Debug,",
            "};",
            "",
            "// one",
            "// two",
            "fn main() {",
            "    let v = vec![",
            "        1,",
            "    ];",
            "    match v.len() {",
            "        0 => {}",
            "        _ => {",
            "            println!(\"many\");",
            "        }",
            "    }",
            "}",
            "/* block",
            "   comment */",
            "// #region",
            "struct S {",
            "    a: u32,",
            "}",
            "// #endregion",
        ],
    );
    assert_eq!(
        rust,
        [
            (1, 5, Some(FoldKind::Imports)),
            (2, 4, None),
            (7, 8, Some(FoldKind::Comment)),
            (9, 18, None),
            (10, 11, None),
            (13, 17, None),
            (15, 16, None),
            (20, 21, Some(FoldKind::Comment)),
            (23, 24, None),
        ]
    );
}

/// A template string of two lines ends on its first, so it does not fold.
#[test]
fn typescript_classes_objects_and_imports() {
    let ts = folds(
        Language::TypeScript,
        &[
            "import { a } from 'a';",
            "import {",
            "  b,",
            "} from 'b';",
            "/**",
            " * Doc.",
            " */",
            "export class C {",
            "  m(",
            "    x: number,",
            "  ): void {",
            "    const o = {",
            "      k: `one",
            "two`,",
            "    };",
            "  }",
            "}",
            "interface I {",
            "  a: string;",
            "}",
        ],
    );
    assert_eq!(
        ts,
        [
            (1, 4, Some(FoldKind::Imports)),
            (2, 3, None),
            (5, 7, Some(FoldKind::Comment)),
            (8, 16, None),
            (9, 10, None),
            (11, 15, None),
            (12, 14, None),
            (18, 19, None),
        ]
    );
}

/// A case has no closing bracket, so it folds to its last line.
#[test]
fn javascript_switch_cases_and_arrays() {
    let js = folds(
        Language::JavaScript,
        &[
            "function f() {",
            "  switch (x) {",
            "    case 1:",
            "      g();",
            "      break;",
            "  }",
            "  return [",
            "    1,",
            "  ];",
            "}",
        ],
    );
    assert_eq!(
        js,
        [(1, 9, None), (2, 5, None), (3, 5, None), (7, 8, None),]
    );
}

/// An empty object on one line does not fold.
#[test]
fn json_objects_and_arrays() {
    let json = folds(
        Language::Json,
        &["{", "  \"a\": [", "    1", "  ],", "  \"b\": {}", "}"],
    );
    assert_eq!(json, [(1, 5, None), (2, 3, None),]);
}

/// A block that error recovery ends after a char of more than one byte: reading the char before
/// its end must not split it.
#[test]
fn a_fold_may_end_in_a_wide_char() {
    folds(Language::Rust, &["fn f() {", "    g();", "// café"]);
    folds(Language::Rust, &["fn f() {", "    g(\"café"]);
    folds(Language::Rust, &["m!(", "    café"]);
    folds(Language::Rust, &["fn f() {", "    café"]);
    folds(Language::JavaScript, &["f(", "  café"]);
    folds(Language::JavaScript, &["const s = `", "café"]);
    folds(Language::Json, &["[", "  \"café"]);
}
