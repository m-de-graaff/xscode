# P16 Folding and Indent Guides Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Every file can be folded and unfolded as in VS Code: by its syntax tree in Rust, TypeScript, TSX, JavaScript and JSON, by indentation in other files, with VS Code's folding commands, keys, gutter chevrons and settings. The editor draws indent guides with the active one highlighted. Word wrap gets its last settings, `editor.wordBreak`, `editor.wordWrapBreakBeforeCharacters` and `AfterCharacters`, `editor.wrappingStrategy` `advanced`, and rectangle selection works on rows, which wrapping and folding both change.

**Architecture:** `syntax` gets a folding query of our own for each language (no grammar ships `folds.scm`), and turns a copy of the current tree into foldable line ranges, comments and imports marked as such. `editor` ports VS Code's folding model. That is `FoldRegions` (`foldingRanges.ts`), ranges by indentation (`indentRangeProvider.ts`), the checks on provider ranges (`syntaxRangeProvider.ts`), the folding commands (`foldingModel.ts`, `folding.ts`) and hidden lines (`hiddenRangeModel.ts`), which take no rows in `ViewLines`. A `FoldJob` finds the ranges away from the main thread, from a snapshot of the text and tree. Until it is done, the old ranges move with the edits. Indent guides port `guidesTextModelPart.ts`, per row. `ui` starts the fold job 200 ms after a change. It draws the chevrons, the "⋯" after a folded line, the fold background and the guides, and handles clicks on them. Rectangle selection takes rows and the visible columns of their text, as VS Code's view model does.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, tree-sitter 0.27.3 with the grammars of P14 (`tree-sitter-rust` 0.24.2, `tree-sitter-typescript` 0.23.2, `tree-sitter-javascript` 0.25.0, `tree-sitter-json` 0.24.8), `regress` 0.12 for region markers. No new crates. VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P16 row ("Syntax-based folding with an indentation fallback; indent guides; the rest of word wrap, which also changes rows: `editor.wrappingStrategy` `advanced`, `editor.wordBreak`, the break characters as settings, rectangle selection by rows" / "Fold and unfold work on every language with a grammar"), "Folding, brackets, indent guides, sticky scroll: all derived from the tree-sitter tree, with indentation-based fallbacks for languages without a grammar", and "Highlighting and folding are done lazily for visible ranges".

## Decisions made while planning

From the design document and VS Code's source. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **Folding queries** | No grammar we use ships a `folds.scm`, and Zed's are GPL, so `crates/syntax/src/folds.rs` has its own for each language. They capture blocks, bodies, lists, arguments, parameters, match and switch bodies, objects, arrays, template strings, `use` lists, and JSX elements, as `@fold`. Comments are `@comment` and imports `@import`. A range ends on the line before its closing `}`, `]`, `)`, `` ` `` or `>`, so that line stays visible, as VS Code's language servers report ranges. A range of one line is dropped. Line comments on lines of their own that follow each other make one range, which a region marker interrupts. Imports that follow each other make one range. |
| **"Every language with a grammar"** | Rust, TypeScript, TSX, JavaScript and JSON, each with a test (`crates/syntax/tests/folds.rs`). Plain text and files of other languages fold by indentation. |
| **Strategy** | `editor.foldingStrategy` `auto` uses the syntax tree when the language has a grammar, and indentation when it has none, as VS Code falls back when no provider answers. Region markers (`// #region`, `// #endregion`) fold in every language with a grammar, and not in plain text. Off-side folding (Python's) is ported and tested, but no language uses it yet. |
| **"Lazily"** | The ranges of the whole file are found on a background thread from a snapshot, 200 ms after the last change (the least of VS Code's debounce). A syntax fold waits for its parse. Until the ranges are found again, the old ones move with the edits, as VS Code's decorations do. Drawing uses only the visible rows. |
| **Limits** | `editor.foldingMaximumRegions` (default 5000; 10 to 65000): the deepest ranges are left out first, as in VS Code. VS Code's notice that ranges were left out is not shown. |
| **Cursors in folded lines** | A cursor that lands in hidden lines unfolds them at once. VS Code does this after its next update, at most 200 ms later. Left and Right skip a folded range. Up and Down go by rows, which hidden lines do not have. |
| **Commands and keys** | All of VS Code's folding commands, with its arguments (`levels`, `direction`, `selectionLines`) and keys, each `when` `editorTextFocus && foldingEnabled`. After a fold command the primary selection is revealed in the center when it is out of view. The order of the new entries among VS Code's default keybindings was not checked: none shares a key with another command. |
| **Mouse** | A chevron in the gutter at each range's first line: always for folded ranges, and for the others while the mouse is over the gutter (`editor.showFoldingControls` `mouseover`), always, or never. Clicking a chevron, the "⋯", or, with `editor.unfoldOnClickAfterEndOfLine`, the space after a folded line toggles the range. A click counts only if the mouse goes up on the same target. Shift or the middle button acts on the ranges inside too, and Alt on the ranges outside. |
| **Gutter** | `lineDecorationsWidth` is 10 px, plus 16 for the folding controls when `editor.folding` is on and `showFoldingControls` is not `never`. The chevrons are drawn as strokes in the shape of the codicons `chevron-down` and `chevron-right`, at 140 % of the font size as in `folding.css`. |
| **Colors** | Following the user's rule that every color comes from `crates/ui/src/colors.rs`, three palette constants are added, made from existing ones. `EDITOR_FOLD_BACKGROUND` is the selection color at 30 % (`0xa78bfa0f`), as VS Code makes `editor.foldBackground` from the selection. `EDITOR_FOLD_PLACEHOLDER` is `TEXT_MUTED`, and `EDITOR_FOLDING_CONTROL` is `ICON_DEFAULT`. The guides use the palette's `EDITOR_INDENT_GUIDE` and `EDITOR_INDENT_GUIDE_ACTIVE`. With a VS Code theme, the colors are `editorIndentGuide.background1`, `editorIndentGuide.activeBackground1`, `editor.foldBackground`, `editor.foldPlaceholderForeground` and `editorGutter.foldingControlForeground`, and VS Code's defaults are added for them and for the deprecated ids they fall back on. |
| **Indent guides** | `editor.guides.indentation` and `editor.guides.highlightActiveIndentation` (`true`, `false` or `"always"`). The active guide follows the primary cursor. A guide is 1 px at each indent level of the line, and blank lines take the guides around them. Wrapped rows without a wrapped indent get none, as in VS Code. Bracket pair guides come with P17. |
| **`wrappingStrategy` `advanced`** | VS Code breaks lines with the browser's layout. Here each char counts as wide as the font draws it, measured once per char and font, and the break rules stay those of `simple`, VS Code's monospace computer. Full-width chars and tabs keep their width in columns. |
| **Rectangles by rows** | The corners are a row and a visible column of the row's text, its wrapped indentation counted as spaces, as VS Code's view model has it. Past the end of a row the mouse's distance counts. Folded lines have no rows, so a rectangle passes them by. |
| Folds across restarts | Not kept. VS Code stores them with the workspace state, which comes later with the editor's view state. |

## VS Code tests ported

All from VS Code 1.150.0's `src/vs/editor`:

- `contrib/folding/test/browser/foldingRanges.test.ts`: all 7 tests (`crates/editor/tests/fold_ranges.rs`).
- `contrib/folding/test/browser/indentRangeProvider.test.ts`: 25 of 26 tests (`crates/editor/tests/indent_folds.rs`).
- `contrib/folding/test/browser/foldingModel.test.ts`: all 22 tests (`crates/editor/tests/folding.rs`), checked against the hidden ranges where VS Code checks decorations.
- `contrib/folding/test/browser/hiddenRangeModel.test.ts`: `hasRanges`.
- `contrib/folding/test/browser/indentFold.test.ts` and `syntaxFold.test.ts`: "Limit by indent" and "Limit by nesting level" (`crates/editor/tests/fold_limits.rs`), without the report of the limit.
- `test/common/model/textModelWithTokens.test.ts`: all 18 tests of the "TextModel.getLineIndentGuide" suite, each checking the guides and the active guide of every line (`crates/editor/tests/indent_guides.rs`).
- The ported `cursor.test.ts` column select tests (`crates/editor/tests/column_select.rs`) now run over rows, unchanged.

Not ported:

- "Markers with stateful flags" (`indentRangeProvider.test.ts`): it checks that a JavaScript regex with the `g` flag keeps no state between lines, which `regress` never does.
- The bracket pair guide tests of `guidesTextModelPart`: P17.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `syntax` and `editor` stay UI-free and build on Linux.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported VS Code code keeps "(MIT, Copyright (c) Microsoft Corporation)" in its module docs and names the file it follows. No GPL code or queries (Zed). The folding queries are our own.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, never picked in place.
- Every window a test, check or screenshot opens goes on the leftmost (laptop) screen, with no visible console window.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file is given whole.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`): the grammars are C.
- The user allowed opening and merging the P15 PR once CI passed (2026-12-18). Ask before merging this one if that is not given again.

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Level with `origin/main` at `efd0d0a` (README after P15). Work on `feat/p16-folding-and-indent-guides`. |
| `crates/syntax` | `Syntax` parses in the background and keeps the tree. `Language` has the four grammars and their highlight queries. There is no folding. |
| `crates/editor` | `ViewLines` maps lines to rows for wrapping (P12). `WrapOptions` has `keep_all`, `break_before` and `break_after`, set to VS Code's defaults and not read from settings. Rectangle selection (`column_select.rs`) goes by lines. `EditorLayout::DECORATIONS_WIDTH` is a constant 26. |
| `crates/ui` | The palette has `EDITOR_INDENT_GUIDE` and `EDITOR_INDENT_GUIDE_ACTIVE`, unused. `editor_syntax::parse` shows how a background task is started from `render`. |
| `.opensrc/vscode` | VS Code 1.150.0's source, with `src/vs/editor/contrib/folding` and its tests. |
| This plan | Its code was built and tested on a scratch branch (`wip/p16-plan`), one commit per task. The blocks below were generated from those commits. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/syntax/src/folds.rs` (new) | Folding queries per language; `Snapshot`, `Fold`, `FoldKind` |
| `crates/syntax/src/syntax.rs`, `lib.rs` | `Syntax::snapshot`; exports |
| `crates/editor/src/fold_ranges.rs` (new) | `FoldRange`, `FoldRegions`, `sanitize_ranges`: `foldingRanges.ts`, `syntaxRangeProvider.ts` |
| `crates/editor/src/indent_folds.rs` (new) | `indent_ranges`, `FoldMarkers`: `indentRangeProvider.ts` |
| `crates/editor/src/folding.rs` (new) | `Folding`, `FoldJob`, the folding commands on `Editor`: `foldingModel.ts`, `hiddenRangeModel.ts`, `folding.ts` |
| `crates/editor/src/view_lines.rs` | Hidden lines take no rows |
| `crates/editor/src/editor.rs`, `edit.rs`, `motion.rs`, `highlighting.rs`, `options.rs`, `lib.rs` | Folds follow edits, undo and languages; cursors leave hidden lines; the settings |
| `crates/editor/src/indent_guides.rs` (new) | Indent guides and the active guide, per line and per row |
| `crates/editor/src/layout.rs` | The decorations' width with and without folding controls |
| `crates/editor/src/column_select.rs` | Rectangles by rows |
| `crates/editor/src/wrap.rs` | `CharWidths`, measured widths for `advanced` |
| `crates/settings/src/values.rs`, `default_keybindings.json` | The folding, guide and wrap settings; the folding keys |
| `crates/theme/src/defaults.rs` | VS Code's defaults for the guide and fold colors |
| `crates/ui/src/editor_folding.rs` (new) | The fold job's schedule, fold targets, chevrons, clicks |
| `crates/ui/src/editor_view.rs`, `editor_mouse.rs`, `editor_font.rs`, `commands.rs`, `colors.rs`, `lib.rs` | Drawing, hit-testing, measured widths, the commands, the colors |

---

### Task 1: Foldable ranges from the syntax tree

**Files:**
- Create: `crates/syntax/src/folds.rs`
- Modify: `crates/syntax/src/lib.rs`, `crates/syntax/src/syntax.rs`
- Test: `crates/syntax/tests/folds.rs`

**Interfaces:**
- Consumes: from P14, `Syntax` (the tree of the text, parsed in the background), `Language` and its grammars.
- Produces, from `syntax`:
  - `FoldKind { Comment, Imports }`
  - `Fold { start: usize, end: usize, kind: Option<FoldKind> }`: lines from 1, `end > start`
  - `Snapshot`: a copy of a current tree, `Send`; `Snapshot::language(&self) -> Language`, `Snapshot::folds(&self, buffer: &TextBuffer) -> Vec<Fold>`
  - `Syntax::snapshot(&self) -> Option<Snapshot>`: `None` while the tree is out of date or a parse runs

- [ ] **Step 1: Write the failing tests**

`crates/syntax/tests/folds.rs` (new):

```rust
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
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p syntax --test folds`
Expect: does not compile, "unresolved imports `syntax::Fold`, `syntax::FoldKind`" and "no method named `snapshot`".

- [ ] **Step 3: Implement**

`crates/syntax/src/folds.rs` (new):

```rust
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
```

`crates/syntax/src/lib.rs`:

```diff
diff --git a/crates/syntax/src/lib.rs b/crates/syntax/src/lib.rs
index 47d7a41..b23633c 100644
--- a/crates/syntax/src/lib.rs
+++ b/crates/syntax/src/lib.rs
@@ -1,10 +1,12 @@
 //! Highlighting, folding, brackets and sticky scroll, from tree-sitter.
 
+mod folds;
 mod highlight;
 mod language;
 mod scopes;
 mod syntax;
 
+pub use folds::{Fold, FoldKind, Snapshot};
 pub use highlight::{MAX_LINE_CHARS, Span};
 pub use language::Language;
 pub use scopes::Scope;
```

`crates/syntax/src/syntax.rs`:

```diff
diff --git a/crates/syntax/src/syntax.rs b/crates/syntax/src/syntax.rs
index 1a430ff..a457a2a 100644
--- a/crates/syntax/src/syntax.rs
+++ b/crates/syntax/src/syntax.rs
@@ -9,6 +9,7 @@ use buffer::{TextBuffer, TextChange};
 use tree_sitter::{InputEdit, ParseOptions, Parser, Point, Tree};
 
 use crate::Language;
+use crate::folds::Snapshot;
 use crate::highlight::{Span, highlights};
 
 /// The tree of one text.
@@ -151,6 +152,19 @@ impl Syntax {
         spans
     }
 
+    /// The tree, while it matches the text: for folding on another thread.
+    pub fn snapshot(&self) -> Option<Snapshot> {
+        let tree = self
+            .tree
+            .as_ref()
+            .filter(|_| !self.stale && !self.running)?;
+        Some(Snapshot {
+            language: self.language,
+            // Cheap: a clone shares the tree.
+            tree: tree.clone(),
+        })
+    }
+
     /// The tree as an S-expression, for tests.
     pub fn sexp(&self) -> Option<String> {
         self.tree.as_ref().map(|tree| tree.root_node().to_sexp())
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p syntax`
Expect: all pass, the 5 of `folds.rs` among them.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/syntax
git commit -m "feat(syntax): foldable ranges from the syntax tree"
```

---

### Task 2: Fold by syntax or indentation, with VS Code's folding model and commands

**Files:**
- Create: `crates/editor/src/fold_ranges.rs`, `crates/editor/src/folding.rs`, `crates/editor/src/indent_folds.rs`
- Modify: `crates/editor/src/edit.rs`, `crates/editor/src/editor.rs`, `crates/editor/src/highlighting.rs`, `crates/editor/src/lib.rs`, `crates/editor/src/motion.rs`, `crates/editor/src/options.rs`, `crates/editor/src/view_lines.rs`, `crates/settings/src/values.rs`
- Test: `crates/editor/tests/fold_limits.rs`, `crates/editor/tests/fold_ranges.rs`, `crates/editor/tests/folding.rs`, `crates/editor/tests/indent_folds.rs`

**Interfaces:**
- Consumes: Task 1's `Snapshot`, `Fold`, `FoldKind` and `Syntax::snapshot`; from P12, `ViewLines` (rows), `Editor::view_row`, `view_row_count`, `to_view`, `to_model`; from P08, `Editor::move_cursors_to`, `set_selections`, `selections`, `primary`.
- Produces, from `editor`:
  - `FoldKind(pub &'static str)` with `COMMENT`, `IMPORTS`, `REGION`; `FoldSource { Provider, UserDefined, Recovered }`
  - `FoldRange { start, end, kind: Option<FoldKind>, collapsed: bool, source: FoldSource }` with `new(start, end)`, `contains_line`, `hides_line`, `contained_by`
  - `RawFold { start, end, kind }`; `sanitize_ranges(&mut [RawFold], limit: usize) -> Vec<FoldRange>`
  - `FoldRegions` with `new(Vec<FoldRange>)`, `len`, `is_empty`, `ranges`, `get`, `parent(index) -> Option<usize>`, `set_collapsed`, `has_kinds`, `find_range(line) -> Option<usize>`, `sanitize_and_merge(a, b, max_line, selection_starts) -> Vec<FoldRange>`
  - `FoldMarkers { start: Regex, end: Regex }` with `slash_region()`; `indent_ranges(&TextBuffer, tab_size, off_side, Option<&FoldMarkers>, limit) -> Vec<FoldRange>`
  - `FoldJob` (`Send`) with `run(self) -> FoundFolds`
  - On `Editor`: `fold_ranges() -> &[FoldRange]`, `fold_range_at(line) -> Option<FoldRange>`, `is_hidden(line)`, `hidden_ranges() -> Vec<(usize, usize)>`, `folds_stale()`, `fold_job() -> Option<FoldJob>`, `folds_found(FoundFolds)`, `refresh_folds()` (both at once, for tests)
  - Commands on `Editor`: `fold(levels: Option<usize>, up: Option<bool>, lines: Option<Vec<usize>>)`, `unfold(levels: Option<usize>, up: bool, lines: Option<Vec<usize>>)`, `toggle_fold`, `toggle_fold_recursively`, `fold_recursively`, `unfold_recursively`, `fold_all`, `unfold_all`, `fold_level(level)`, `fold_all_except(collapse)`, `fold_all_block_comments`, `fold_all_marker_regions(collapse)`, `toggle_import_fold`, `create_fold_from_selection`, `remove_manual_folds`, `goto_parent_fold`, `goto_previous_fold`, `goto_next_fold`, `click_fold(line, icon: bool, recursive: bool, surrounding: bool) -> bool`
  - The model functions VS Code's tests use: `set_fold_levels_down`, `set_fold_levels_up`, `set_fold_up`, `set_fold_at_level`, `set_fold_for_rest`, `set_fold_for_matching_lines`, `set_fold_ranges`, `toggle_folds_at`, `fold_ranges_at_line`, `fold_ranges_inside`, `remove_manual_folds_in`, `parent_fold_line`, `previous_fold_line`, `next_fold_line`
  - `EditorOptions` fields `folding`, `folding_strategy: FoldingStrategy { Auto, Indentation }`, `folding_highlight`, `folding_maximum_regions`, `folding_imports_by_default`, `show_folding_controls: ShowFoldingControls { Always, Never, Mouseover }`, `unfold_on_click_after_end_of_line`, `indent_guides`, `highlight_active_indentation: HighlightActiveIndentation { Off, On, Always }`, read from the `editor.*` settings of the same names

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/fold_limits.rs` (new):

```rust
//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/indentFold.test.ts` and
//! `syntaxFold.test.ts` (MIT, Copyright (c) Microsoft Corporation): at most
//! `editor.foldingMaximumRegions` ranges, the deepest left out first. VS Code also reports that
//! ranges were left out; that message is not here.

use buffer::{Eol, TextBuffer};
use editor::{RawFold, indent_ranges, sanitize_ranges};

type Range = (usize, usize);

#[test]
fn limit_by_indent() {
    let lines = [
        "A",
        "  A",
        "  A",
        "    A",
        "      A",
        "    A",
        "      A",
        "      A",
        "         A",
        "      A",
        "         A",
        "  A",
        "              A",
        "                 A",
        "A",
        "  A",
    ];
    let [r1, r2, r3, r4, r5, r6, r7, r8, r9] = [
        (1, 14),
        (3, 11),
        (4, 5),
        (6, 11),
        (8, 9),
        (10, 11),
        (12, 14),
        (13, 14),
        (15, 16),
    ];
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let assert_limit = |limit: usize, expected: &[Range]| {
        let ranges = indent_ranges(&buffer, 4, true, None, limit);
        let actual: Vec<Range> = ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(actual, expected, "{limit}");
    };
    assert_limit(1000, &[r1, r2, r3, r4, r5, r6, r7, r8, r9]);
    assert_limit(9, &[r1, r2, r3, r4, r5, r6, r7, r8, r9]);
    assert_limit(8, &[r1, r2, r3, r4, r5, r6, r7, r9]);
    assert_limit(7, &[r1, r2, r3, r4, r5, r7, r9]);
    assert_limit(6, &[r1, r2, r3, r4, r7, r9]);
    assert_limit(5, &[r1, r2, r3, r7, r9]);
    assert_limit(4, &[r1, r2, r7, r9]);
    assert_limit(3, &[r1, r2, r9]);
    assert_limit(2, &[r1, r9]);
    assert_limit(1, &[r1]);
    assert_limit(0, &[]);
}

#[test]
fn limit_by_nesting_level() {
    let [r1, r2, r3, r4, r5, r6, r7, r8, r9] = [
        (1, 20),
        (3, 19),
        (4, 5),
        (7, 18),
        (9, 10),
        (12, 17),
        (13, 16),
        (14, 15),
        (22, 23),
    ];
    let all = [r1, r2, r3, r4, r5, r6, r7, r8, r9];
    let assert_limit = |limit: usize, expected: &[Range]| {
        let mut raw: Vec<RawFold> = all
            .iter()
            .map(|&(start, end)| RawFold {
                start,
                end,
                kind: None,
            })
            .collect();
        let ranges = sanitize_ranges(&mut raw, limit);
        let actual: Vec<Range> = ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(actual, expected, "{limit}");
    };
    assert_limit(1000, &all);
    assert_limit(9, &all);
    assert_limit(8, &[r1, r2, r3, r4, r5, r6, r7, r9]);
    assert_limit(7, &[r1, r2, r3, r4, r5, r6, r9]);
    assert_limit(6, &[r1, r2, r3, r4, r5, r9]);
    assert_limit(5, &[r1, r2, r3, r4, r9]);
    assert_limit(4, &[r1, r2, r3, r9]);
    assert_limit(3, &[r1, r2, r9]);
    assert_limit(2, &[r1, r9]);
    assert_limit(1, &[r1]);
    assert_limit(0, &[]);
}
```

`crates/editor/tests/fold_ranges.rs` (new):

```rust
//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/foldingRanges.test.ts` (MIT,
//! Copyright (c) Microsoft Corporation): finding ranges, and merging the ranges found with those
//! that were folded.

use buffer::{Eol, TextBuffer};
use editor::{FoldKind, FoldMarkers, FoldRange, FoldRegions, FoldSource, indent_ranges};
use regress::Regex;

fn markers() -> FoldMarkers {
    FoldMarkers {
        start: Regex::new("^#region$").unwrap(),
        end: Regex::new("^#endregion$").unwrap(),
    }
}

fn regions_of(lines: &[&str]) -> FoldRegions {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    FoldRegions::new(indent_ranges(&buffer, 4, false, Some(&markers()), 5000))
}

fn fold_range(
    start: usize,
    end: usize,
    collapsed: bool,
    source: FoldSource,
    kind: Option<&'static str>,
) -> FoldRange {
    FoldRange {
        start,
        end,
        kind: kind.map(FoldKind),
        collapsed,
        source,
    }
}

fn provider(start: usize, end: usize, collapsed: bool, kind: &'static str) -> FoldRange {
    fold_range(start, end, collapsed, FoldSource::Provider, Some(kind))
}

#[test]
fn max_folding_regions() {
    // test max folding regions
    let mut lines = Vec::new();
    for _ in 0..5000 {
        lines.push("#region");
        lines.push("#endregion");
    }
    assert_eq!(regions_of(&lines).len(), 5000);
}

#[test]
fn find_range() {
    // findRange
    let regions = regions_of(&[
        "#region",
        "#endregion",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "        return;",
        "    }",
        "",
        "    if (true) {",
        "      return;",
        "    }",
        "  }",
        "}",
    ]);
    let expected = [
        Some(0),
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(3),
        Some(2),
        Some(2),
        Some(4),
        Some(4),
        Some(2),
        Some(1),
        None,
    ];
    for (line, expected) in (1..).zip(expected) {
        assert_eq!(regions.find_range(line), expected, "{line}");
    }
}

#[test]
fn set_collapsed() {
    // setCollapsed
    let mut lines = vec!["#region"; 500];
    lines.extend(vec!["#endregion"; 500]);
    let mut regions = regions_of(&lines);
    assert_eq!(regions.len(), 500);
    for index in 0..500 {
        regions.set_collapsed(index, index % 3 == 0);
    }
    for index in 0..500 {
        assert_eq!(regions.get(index).collapsed, index % 3 == 0, "{index}");
    }
}

#[test]
fn sanitize_and_merge_1() {
    // sanitizeAndMerge1
    let a = [
        fold_range(0, 100, false, FoldSource::Provider, None), // invalid, should be removed
        provider(1, 100, false, "A"),                          // valid
        provider(1, 100, false, "Z"),                          // invalid, duplicate start
        fold_range(10, 10, false, FoldSource::Provider, None), // invalid, should be removed
        provider(20, 80, false, "C1"),                         // valid inside 'B'
        provider(22, 80, true, "D1"),                          // valid inside 'C1'
        fold_range(90, 101, false, FoldSource::Provider, None), // invalid, should be removed
    ];
    let b = [
        fold_range(20, 80, true, FoldSource::Provider, None), // should merge with C1
        fold_range(18, 80, true, FoldSource::Provider, None), // invalid, out of order
        provider(21, 81, true, "Z"),                          // invalid, overlapping
        provider(22, 80, true, "D2"),                         // should merge with D1
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "A"),
            provider(20, 80, true, "C1"),
            provider(22, 80, true, "D1"),
        ]
    );
}

#[test]
fn sanitize_and_merge_2() {
    // sanitizeAndMerge2
    let user = |start, end, kind| fold_range(start, end, true, FoldSource::UserDefined, Some(kind));
    let a = [
        provider(1, 100, false, "a1"), // valid
        provider(2, 100, false, "a2"), // valid
        provider(3, 19, false, "a3"),  // valid
        provider(20, 71, false, "a4"), // overlaps b3
        provider(21, 29, false, "a5"), // valid
        provider(81, 91, false, "a6"), // overlaps b4
    ];
    let b = [
        provider(30, 39, true, "b1"), // valid, will be recovered
        user(40, 49, "b2"),           // valid
        user(50, 100, "b3"),          // overlaps a4
        user(80, 90, "b4"),           // overlaps a6
        user(92, 100, "b5"),          // valid
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            provider(2, 100, false, "a2"),
            provider(3, 19, false, "a3"),
            provider(21, 29, false, "a5"),
            fold_range(30, 39, true, FoldSource::Recovered, Some("b1")),
            user(40, 49, "b2"),
            user(50, 100, "b3"),
            user(80, 90, "b4"),
            user(92, 100, "b5"),
        ]
    );
}

#[test]
fn sanitize_and_merge_3() {
    // sanitizeAndMerge3
    let recovered =
        |start, end, kind| fold_range(start, end, true, FoldSource::Recovered, Some(kind));
    let a = [
        provider(1, 100, false, "a1"), // valid
        provider(10, 29, false, "a2"), // matches manual hidden
        recovered(35, 39, "a3"),       // valid
    ];
    let b = [
        recovered(10, 29, "b1"),      // matches a
        provider(20, 28, true, "b2"), // should remain
        recovered(30, 39, "b3"),      // should remain
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            provider(10, 29, true, "a2"),
            recovered(20, 28, "b2"),
            recovered(30, 39, "b3"),
            recovered(35, 39, "a3"),
        ]
    );
}

#[test]
fn sanitize_and_merge_4() {
    // sanitizeAndMerge4
    let a = [provider(1, 100, false, "a1")];
    let b = [
        provider(20, 28, true, "b1"), // hidden
        provider(30, 38, true, "b2"), // hidden
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            fold_range(20, 28, true, FoldSource::Recovered, Some("b1")),
            fold_range(30, 38, true, FoldSource::Recovered, Some("b2")),
        ]
    );
}
```

`crates/editor/tests/folding.rs` (new):

```rust
//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/foldingModel.test.ts` and
//! `hiddenRangeModel.test.ts` (MIT, Copyright (c) Microsoft Corporation): folding and unfolding
//! ranges, and the lines that folding hides. The ranges come from the indentation; the region
//! markers are those of the language, `//#region` and `//#endregion` among them.

mod common;

use buffer::{Edit, Range};
use common::{cur, open_with};
use editor::{Editor, EditorOptions, FoldRange, FoldSource, FoldingStrategy, Motion};
use syntax::Language;

/// First line, last line, folded.
type Expected = (usize, usize, bool);

fn r(start: usize, end: usize) -> Expected {
    (start, end, false)
}

fn folded(start: usize, end: usize) -> Expected {
    (start, end, true)
}

/// Text with its ranges found by indentation, with the markers of a language.
fn open(lines: &[&str]) -> Editor {
    let options = EditorOptions {
        folding_strategy: FoldingStrategy::Indentation,
        ..EditorOptions::default()
    };
    let mut editor = open_with(lines, options);
    editor.set_language(Some(Language::Rust));
    editor.refresh_folds();
    editor
}

fn expected(ranges: &[FoldRange]) -> Vec<Expected> {
    ranges
        .iter()
        .map(|range| (range.start, range.end, range.collapsed))
        .collect()
}

#[track_caller]
fn assert_ranges(editor: &Editor, ranges: &[Expected]) {
    assert_eq!(expected(editor.fold_ranges()), ranges);
}

/// Only the folded ranges.
#[track_caller]
fn assert_folded(editor: &Editor, ranges: &[Expected], message: &str) {
    let actual: Vec<Expected> = expected(editor.fold_ranges())
        .into_iter()
        .filter(|range| range.2)
        .map(|(start, end, _)| r(start, end))
        .collect();
    assert_eq!(actual, ranges, "{message}");
}

const CLASS: &[&str] = &[
    "/**",
    " * Comment",
    " */",
    "class A {",
    "  void foo() {",
    "    // comment {",
    "  }",
    "}",
];

/// Thirteen lines with a region at the top, used by most tests.
const REGION_CLASS: &[&str] = &[
    "//#region",
    "//#endregion",
    "class A {",
    "  void foo() {",
    "    if (true) {",
    "        return;",
    "    }",
    "",
    "    if (true) {",
    "      return;",
    "    }",
    "  }",
    "}",
];

#[test]
fn get_region_at_line() {
    // getRegionAtLine
    let editor = open(CLASS);
    let (r1, r2, r3) = (r(1, 3), r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r1, r2, r3]);
    let at = |line| {
        editor
            .fold_ranges_at_line(line)
            .first()
            .map(|range| (range.start, range.end, range.collapsed))
    };
    let expected = [
        Some(r1),
        Some(r1),
        Some(r1),
        Some(r2),
        Some(r3),
        Some(r3),
        Some(r2),
        None,
    ];
    for (line, expected) in (1..).zip(expected) {
        assert_eq!(at(line), expected, "{line}");
    }
}

#[test]
fn collapse() {
    // collapse
    let mut editor = open(CLASS);
    let (r2, r3) = (r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r(1, 3), r2, r3]);

    editor.toggle_folds_at(&[1]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), r2, r3]);

    editor.toggle_folds_at(&[5]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), r2, folded(5, 6)]);

    editor.toggle_folds_at(&[7]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), folded(4, 7), folded(5, 6)]);
}

#[test]
fn update() {
    // update
    let mut editor = open(CLASS);
    assert_ranges(&editor, &[r(1, 3), r(4, 7), r(5, 6)]);
    editor.toggle_folds_at(&[2, 5]);

    editor.edit(&[Edit::new(Range::new(4, 1, 4, 1), "//hello\n")]);
    editor.refresh_folds();

    assert_ranges(&editor, &[folded(1, 3), r(5, 8), folded(6, 7)]);
}

#[test]
fn delete() {
    // delete
    let mut editor = open(&[
        "function foo() {",
        "  switch (x) {",
        "    case 1:",
        "      //hello1",
        "      break;",
        "    case 2:",
        "      //hello2",
        "      break;",
        "    case 3:",
        "      //hello3",
        "      break;",
        "  }",
        "}",
    ]);
    assert_ranges(&editor, &[r(1, 12), r(2, 11), r(3, 5), r(6, 8), r(9, 11)]);
    editor.toggle_folds_at(&[6]);

    editor.edit(&[Edit::new(Range::new(6, 11, 9, 1), "")]);
    editor.set_selections(&[cur(7, 1)]);
    editor.refresh_folds();

    assert_ranges(&editor, &[r(1, 9), r(2, 8), r(3, 5), r(6, 8)]);
}

#[test]
fn get_regions_inside() {
    // getRegionsInside
    let editor = open(CLASS);
    let (r1, r2, r3) = (r(1, 3), r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r1, r2, r3]);
    let inside = |line| expected(&editor.fold_ranges_inside(line, |_, _| true));
    assert_eq!(inside(None), [r1, r2, r3], "1");
    assert_eq!(inside(Some(1)), [], "2");
    assert_eq!(inside(Some(4)), [r3], "3");
    assert_eq!(inside(Some(5)), [], "4");
}

#[test]
fn get_regions_inside_with_level() {
    // getRegionsInsideWithLevel
    let editor = open(&[
        "//#region",
        "//#endregion",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "        return;",
        "    }",
        "    if (true) {",
        "      return;",
        "    }",
        "  }",
        "}",
    ]);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 11), r(4, 10), r(5, 6), r(8, 9));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);
    let at_level = |line, level| expected(&editor.fold_ranges_inside(line, |_, at| at == level));
    assert_eq!(at_level(None, 1), [r1, r2], "1");
    assert_eq!(at_level(None, 2), [r3], "2");
    assert_eq!(at_level(None, 3), [r4, r5], "3");
    assert_eq!(at_level(Some(3), 1), [r3], "4");
    assert_eq!(at_level(Some(3), 2), [r4, r5], "5");
    assert_eq!(at_level(Some(4), 1), [r4, r5], "6");
    let hiding_9 = expected(&editor.fold_ranges_inside(Some(3), |range, _| range.hides_line(9)));
    assert_eq!(hiding_9, [r3, r5], "7");
    assert_eq!(at_level(Some(1), 1), [], "8");
}

#[test]
fn get_region_at_line_2() {
    // getRegionAtLine2
    let editor = open(&[
        "//#region",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      //hello",
        "    }",
        "",
        "  }",
        "}",
        "//#endregion",
        "",
    ]);
    let (r1, r2, r3, r4) = (r(1, 10), r(2, 8), r(3, 7), r(4, 5));
    assert_ranges(&editor, &[r1, r2, r3, r4]);
    let all_at = |line| expected(&editor.fold_ranges_at_line(line));
    assert_eq!(all_at(1), [r1], "1");
    assert_eq!(all_at(2), [r2, r1], "2");
    assert_eq!(all_at(3), [r3, r2, r1], "3");
    assert_eq!(all_at(4), [r4, r3, r2, r1], "4");
    assert_eq!(all_at(5), [r4, r3, r2, r1], "5");
    assert_eq!(all_at(6), [r3, r2, r1], "6");
    assert_eq!(all_at(7), [r3, r2, r1], "7");
    assert_eq!(all_at(8), [r2, r1], "8");
    assert_eq!(all_at(9), [r1], "9");
    assert_eq!(all_at(10), [r1], "10");
    assert_eq!(all_at(11), [], "11");
}

#[test]
fn set_collapse_state_recursively() {
    // setCollapseStateRecursivly
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_down(true, usize::MAX, Some(&[4]));
    assert_folded(&editor, &[r3, r4, r5], "1");

    editor.set_fold_levels_down(false, usize::MAX, Some(&[8]));
    assert_folded(&editor, &[], "2");

    editor.set_fold_levels_down(true, usize::MAX, Some(&[12]));
    assert_folded(&editor, &[r2, r3, r4, r5], "3");

    editor.set_fold_levels_down(false, usize::MAX, Some(&[7]));
    assert_folded(&editor, &[r2], "4");

    editor.set_fold_levels_down(false, usize::MAX, None);
    assert_folded(&editor, &[], "5");

    editor.set_fold_levels_down(true, usize::MAX, None);
    assert_folded(&editor, &[r1, r2, r3, r4, r5], "6");
}

#[test]
fn set_collapse_state_at_level() {
    // setCollapseStateAtLevel
    let mut editor = open(&[
        "//#region",
        "//#endregion",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "        return;",
        "    }",
        "",
        "    if (true) {",
        "      return;",
        "    }",
        "  }",
        "  //#region",
        "  const bar = 9;",
        "  //#endregion",
        "}",
    ]);
    let (r1, r2, r3, r4, r5, r6) = (r(1, 2), r(3, 15), r(4, 11), r(5, 6), r(9, 10), r(13, 15));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5, r6]);

    editor.set_fold_at_level(1, true, &[]);
    assert_folded(&editor, &[r1, r2], "1");

    editor.set_fold_at_level(1, false, &[5]);
    assert_folded(&editor, &[r2], "2");

    editor.set_fold_at_level(1, false, &[1]);
    assert_folded(&editor, &[], "3");

    editor.set_fold_at_level(2, true, &[]);
    assert_folded(&editor, &[r3, r6], "4");

    editor.set_fold_at_level(2, false, &[5, 6]);
    assert_folded(&editor, &[r3], "5");

    editor.set_fold_at_level(3, true, &[4, 9]);
    assert_folded(&editor, &[r3, r4], "6");

    editor.set_fold_at_level(3, false, &[4, 9]);
    assert_folded(&editor, &[r3], "7");
}

#[test]
fn set_collapse_state_levels_down() {
    // setCollapseStateLevelsDown
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_down(true, 1, Some(&[4]));
    assert_folded(&editor, &[r3], "1");

    editor.set_fold_levels_down(true, 2, Some(&[4]));
    assert_folded(&editor, &[r3, r4, r5], "2");

    editor.set_fold_levels_down(false, 2, Some(&[3]));
    assert_folded(&editor, &[r4, r5], "3");

    editor.set_fold_levels_down(false, 2, Some(&[2]));
    assert_folded(&editor, &[r4, r5], "4");

    editor.set_fold_levels_down(true, 4, Some(&[2]));
    assert_folded(&editor, &[r1, r4, r5], "5");

    editor.set_fold_levels_down(false, 4, Some(&[2, 3]));
    assert_folded(&editor, &[], "6");
}

#[test]
fn set_collapse_state_levels_up() {
    // setCollapseStateLevelsUp
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_up(true, 1, &[4]);
    assert_folded(&editor, &[r3], "1");

    editor.set_fold_levels_up(true, 2, &[4]);
    assert_folded(&editor, &[r2, r3], "2");

    editor.set_fold_levels_up(false, 4, &[1, 3, 4]);
    assert_folded(&editor, &[], "3");

    editor.set_fold_levels_up(true, 2, &[10]);
    assert_folded(&editor, &[r3, r5], "4");
}

#[test]
fn set_collapse_state_up() {
    // setCollapseStateUp
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_up(true, &[5]);
    assert_folded(&editor, &[r4], "1");

    editor.set_fold_up(true, &[5]);
    assert_folded(&editor, &[r3, r4], "2");

    editor.set_fold_up(true, &[4]);
    assert_folded(&editor, &[r2, r3, r4], "3");
}

#[test]
fn set_collapse_state_for_matching_lines() {
    // setCollapseStateForMatchingLines
    let mut editor = open(&[
        "/**",
        " * the class",
        " */",
        "class A {",
        "  /**",
        "   * the foo",
        "   */",
        "  void foo() {",
        "    /*",
        "     * the comment",
        "     */",
        "  }",
        "}",
    ]);
    let (r1, r2, r3, r4, r5) = (r(1, 3), r(4, 12), r(5, 7), r(8, 11), r(9, 11));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_for_matching_lines(true, |line| line.trim_start().starts_with("/*"));
    assert_folded(&editor, &[r1, r3, r5], "1");
}

#[test]
fn set_collapse_state_for_rest() {
    // setCollapseStateForRest
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_for_rest(true, &[5]);
    assert_folded(&editor, &[r1, r5], "1");

    editor.set_fold_for_rest(false, &[5]);
    assert_folded(&editor, &[], "2");

    editor.set_fold_for_rest(true, &[1]);
    assert_folded(&editor, &[r2, r3, r4, r5], "3");

    editor.set_fold_for_rest(true, &[3]);
    assert_folded(&editor, &[r1, r2, r3, r4, r5], "4");
}

#[test]
fn folding_decoration() {
    // folding decoration: what the gutter shows of each line, as the hidden lines and the folded
    // ranges.
    let mut editor = open(&[
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      hoo();",
        "    }",
        "  }",
        "}",
    ]);
    let (r1, r3) = (r(1, 6), r(3, 4));
    assert_ranges(&editor, &[r1, r(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), []);

    editor.toggle_folds_at(&[2]);
    assert_ranges(&editor, &[r1, folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[r1, folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.toggle_folds_at(&[1]);
    assert_ranges(&editor, &[folded(1, 6), folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(2, 6)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 6), folded(2, 5), r3]);

    editor.toggle_folds_at(&[1, 3]);
    assert_ranges(&editor, &[r1, folded(2, 5), folded(3, 4)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[r1, folded(2, 5), folded(3, 4)]);
}

#[test]
fn fold_jumping() {
    // fold jumping
    let editor = open(&[
        "class A {",
        "  void foo() {",
        "    if (1) {",
        "      a();",
        "    } else if (2) {",
        "      if (true) {",
        "        b();",
        "      }",
        "    } else {",
        "      c();",
        "    }",
        "  }",
        "}",
    ]);
    assert_ranges(
        &editor,
        &[r(1, 12), r(2, 11), r(3, 4), r(5, 8), r(6, 7), r(9, 10)],
    );

    // Test jump to parent.
    assert_eq!(editor.parent_fold_line(7), Some(6));
    assert_eq!(editor.parent_fold_line(6), Some(5));
    assert_eq!(editor.parent_fold_line(5), Some(2));
    assert_eq!(editor.parent_fold_line(2), Some(1));
    assert_eq!(editor.parent_fold_line(1), None);

    // Test jump to previous.
    assert_eq!(editor.previous_fold_line(10), Some(9));
    assert_eq!(editor.previous_fold_line(9), Some(5));
    assert_eq!(editor.previous_fold_line(5), Some(3));
    assert_eq!(editor.previous_fold_line(3), None);
    // Test when not on a folding region start line.
    assert_eq!(editor.previous_fold_line(4), Some(3));
    assert_eq!(editor.previous_fold_line(7), Some(6));
    assert_eq!(editor.previous_fold_line(8), Some(6));

    // Test jump to next.
    assert_eq!(editor.next_fold_line(3), Some(5));
    assert_eq!(editor.next_fold_line(5), Some(9));
    assert_eq!(editor.next_fold_line(9), None);
    // Test when not on a folding region start line.
    assert_eq!(editor.next_fold_line(4), Some(5));
    assert_eq!(editor.next_fold_line(7), Some(9));
    assert_eq!(editor.next_fold_line(8), Some(9));
}

#[test]
fn fold_jumping_issue_129503() {
    // fold jumping issue #129503
    let editor = open(&["", "if True:", "  print(1)", "if True:", "  print(1)", ""]);
    assert_ranges(&editor, &[r(2, 3), r(4, 6)]);

    let next: Vec<_> = (1..=6).map(|line| editor.next_fold_line(line)).collect();
    assert_eq!(next, [Some(2), Some(4), Some(4), None, None, None]);
    let previous: Vec<_> = (1..=6)
        .map(|line| editor.previous_fold_line(line))
        .collect();
    assert_eq!(previous, [None, None, Some(2), Some(2), Some(4), Some(4)]);
}

fn manual(start: usize, end: usize, source: FoldSource) -> FoldRange {
    FoldRange {
        source,
        ..FoldRange::new(start, end)
    }
}

const SEVEN: &[&str] = &[
    "class A {",
    "  void foo() {",
    "    if (true) {",
    "      return;",
    "    }",
    "  }",
    "}",
];

fn empty(line: usize, column: usize) -> Range {
    Range::new(line, column, line, column)
}

#[test]
fn remove_manual_ranges_innermost_only() {
    // removeManualRanges - cursor on manual range removes innermost only
    let mut editor = open(SEVEN);
    editor.set_fold_ranges(vec![
        manual(1, 6, FoldSource::Provider),
        manual(2, 5, FoldSource::UserDefined),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(1, 6), r(2, 5), r(3, 4)]);

    // Cursor on line 4 (inside innermost manual range 3-4): should remove only 3-4
    editor.remove_manual_folds_in(&[empty(4, 1)]);
    assert_ranges(&editor, &[r(1, 6), r(2, 5)]);

    // Cursor on line 3 (inside remaining manual range 2-5): should remove only 2-5
    editor.remove_manual_folds_in(&[empty(3, 1)]);
    assert_ranges(&editor, &[r(1, 6)]);
}

#[test]
fn remove_manual_ranges_skips_provider_ranges() {
    // removeManualRanges - cursor skips provider ranges to remove nearest manual range
    let mut editor = open(&["class A {", "  void foo() {", "    return;", "  }", "}"]);
    editor.set_fold_ranges(vec![
        manual(1, 5, FoldSource::UserDefined),
        manual(2, 4, FoldSource::Provider),
    ]);
    editor.remove_manual_folds_in(&[empty(3, 1)]);
    assert_ranges(&editor, &[r(2, 4)]);
}

#[test]
fn remove_manual_ranges_not_on_manual_range_removes_all() {
    // removeManualRanges - cursor not on manual range removes all manual ranges
    let mut editor = open(&[
        "// header",
        "class A {",
        "  void foo() {",
        "  }",
        "}",
        "// footer",
    ]);
    editor.set_fold_ranges(vec![
        manual(2, 4, FoldSource::Provider),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(2, 4), r(3, 4)]);

    // A single-line selection outside manual ranges should preserve them
    editor.remove_manual_folds_in(&[Range::new(6, 1, 6, 2)]);
    assert_ranges(&editor, &[r(2, 4), r(3, 4)]);

    // Cursor on line 6 (not inside any manual range): should remove all manual ranges
    editor.remove_manual_folds_in(&[empty(6, 1)]);
    assert_ranges(&editor, &[r(2, 4)]);
}

#[test]
fn remove_manual_ranges_single_line_selection() {
    // removeManualRanges - single-line selection removes all intersecting manual ranges
    let mut editor = open(SEVEN);
    editor.set_fold_ranges(vec![
        manual(1, 6, FoldSource::Provider),
        manual(2, 5, FoldSource::UserDefined),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    editor.remove_manual_folds_in(&[Range::new(4, 1, 4, 2)]);
    assert_ranges(&editor, &[r(1, 6)]);
}

#[test]
fn remove_manual_ranges_selection_range() {
    // removeManualRanges - selection range removes intersecting manual ranges
    let mut editor = open(&[
        "class A {",
        "  void foo() {",
        "  }",
        "  void bar() {",
        "  }",
        "}",
    ]);
    editor.set_fold_ranges(vec![
        manual(1, 5, FoldSource::Provider),
        manual(2, 3, FoldSource::UserDefined),
        manual(4, 5, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(1, 5), r(2, 3), r(4, 5)]);

    // Selection spanning lines 2-3: removes only the first manual range
    editor.remove_manual_folds_in(&[Range::new(2, 1, 3, 1)]);
    assert_ranges(&editor, &[r(1, 5), r(4, 5)]);
}

#[test]
fn has_ranges() {
    // Hidden Range Model: hasRanges
    let mut editor = open(&[
        "/**",
        " * Comment",
        " */",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      //hello",
        "    }",
        "  }",
        "}",
    ]);
    assert_eq!(editor.hidden_ranges(), []);

    editor.toggle_folds_at(&[1, 6]);
    assert_eq!(editor.hidden_ranges(), [(2, 3), (7, 7)]);
    let hidden: Vec<usize> = (1..=10).filter(|&line| editor.is_hidden(line)).collect();
    assert_eq!(hidden, [2, 3, 7]);

    editor.toggle_folds_at(&[4]);
    assert_eq!(editor.hidden_ranges(), [(2, 3), (5, 9)]);
    let hidden: Vec<usize> = (1..=10).filter(|&line| editor.is_hidden(line)).collect();
    assert_eq!(hidden, [2, 3, 5, 6, 7, 8, 9]);

    editor.toggle_folds_at(&[1, 6, 4]);
    assert_eq!(editor.hidden_ranges(), []);
    assert!((1..=10).all(|line| !editor.is_hidden(line)));
}

#[test]
fn folding_moves_cursors_out_of_hidden_lines() {
    // `adjustSelections`: a cursor in lines that get hidden goes to the end of the line above.
    let mut editor = open(SEVEN);
    editor.set_selections(&[cur(4, 3)]);
    editor.toggle_folds_at(&[2]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
    assert_eq!(editor.selections(), [cur(2, 15)]);
}

#[test]
fn moving_into_folded_lines_unfolds_them() {
    // `revealCursor`: a cursor that lands in hidden lines unfolds the ranges that hide them.
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[3]);
    assert_eq!(editor.hidden_ranges(), [(4, 4)]);
    editor.set_selections(&[cur(4, 1)]);
    assert_eq!(editor.hidden_ranges(), []);
    assert_eq!(editor.selections(), [cur(4, 1)]);
}

#[test]
fn edits_move_folded_ranges() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[3]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "// one\n// two\n")]);
    // Until the ranges are found again, they move with the text.
    assert_eq!(editor.hidden_ranges(), [(6, 6)]);
    editor.refresh_folds();
    assert_eq!(editor.hidden_ranges(), [(6, 6)]);
    assert!(
        editor
            .fold_ranges()
            .iter()
            .any(|range| range.start == 5 && range.collapsed)
    );
}

#[test]
fn up_and_down_skip_folded_lines() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[2]);
    editor.set_selections(&[cur(2, 3)]);
    editor.move_cursors(Motion::Down, false);
    assert_eq!(editor.selections(), [cur(6, 3)]);
    editor.move_cursors(Motion::Up, false);
    assert_eq!(editor.selections(), [cur(2, 3)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
}

#[test]
fn left_and_right_skip_folded_lines() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[2]);
    editor.set_selections(&[cur(2, 15)]);
    editor.move_cursors(Motion::Right, false);
    assert_eq!(editor.selections(), [cur(6, 1)]);
    editor.move_cursors(Motion::Left, false);
    assert_eq!(editor.selections(), [cur(2, 15)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
}

/// Rust text with ranges from its syntax tree.
fn open_rust(lines: &[&str]) -> Editor {
    let mut editor = open_with(lines, EditorOptions::default());
    editor.set_language(Some(Language::Rust));
    // No ranges before the tree is there.
    assert!(editor.fold_job().is_none());
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    editor.refresh_folds();
    editor
}

const REGIONS: &[&str] = &[
    "// #region imports",
    "use a::b;",
    "use c::d;",
    "// #endregion",
    "/* a",
    "   comment */",
    "fn f() {",
    "    g();",
    "}",
];

#[test]
fn ranges_come_from_the_syntax_tree_with_kinds() {
    let editor = open_rust(REGIONS);
    let ranges: Vec<_> = editor
        .fold_ranges()
        .iter()
        .map(|range| (range.start, range.end, range.kind.map(|kind| kind.0)))
        .collect();
    assert_eq!(
        ranges,
        [
            (1, 4, Some("region")),
            (2, 3, Some("imports")),
            (5, 6, Some("comment")),
            (7, 8, None),
        ]
    );
}

#[test]
fn fold_all_by_kind() {
    let mut editor = open_rust(REGIONS);
    editor.fold_all_block_comments();
    assert_folded(&editor, &[r(5, 6)], "comments");
    editor.fold_all_marker_regions(true);
    assert_folded(&editor, &[r(1, 4), r(5, 6)], "regions");
    editor.fold_all_marker_regions(false);
    editor.toggle_import_fold();
    assert_folded(&editor, &[r(2, 3), r(5, 6)], "imports");
}

#[test]
fn indentation_strategy_ignores_the_tree() {
    let mut editor = open_rust(REGIONS);
    let mut options = editor.options().clone();
    options.folding_strategy = FoldingStrategy::Indentation;
    editor.set_options(options);
    editor.refresh_folds();
    assert_ranges(&editor, &[r(1, 4), r(5, 6), r(7, 8)]);
}

#[test]
fn folding_off_has_no_ranges() {
    let mut editor = open_rust(REGIONS);
    let mut options = editor.options().clone();
    options.folding = false;
    editor.set_options(options);
    editor.refresh_folds();
    assert_ranges(&editor, &[]);
}

#[test]
fn create_and_remove_a_range_from_a_selection() {
    let mut editor = open(SEVEN);
    editor.set_selections(&[common::sel(2, 3, 4, 2)]);
    editor.create_fold_from_selection();
    assert_eq!(editor.selections(), [cur(2, 1)]);
    let manual = editor.fold_range_at(2).unwrap();
    assert_eq!(
        (manual.end, manual.collapsed, manual.source),
        (4, true, FoldSource::UserDefined)
    );
    assert_eq!(editor.hidden_ranges(), [(3, 4)]);
    // A user-defined range stays when the ranges are found again.
    editor.refresh_folds();
    assert_eq!(editor.fold_range_at(2).unwrap().end, 4);
    editor.remove_manual_folds();
    assert_eq!(editor.fold_range_at(2), None);
    editor.refresh_folds();
    assert_eq!(editor.fold_range_at(2).unwrap().end, 5);
}
```

`crates/editor/tests/indent_folds.rs` (new):

```rust
//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/indentRangeProvider.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation): folding by indentation and region markers.

use buffer::{Eol, TextBuffer};
use editor::{FoldMarkers, FoldRegions, indent_ranges};
use regress::Regex;

/// First line, last line and the index of the parent range, -1 for none.
type Expected = (usize, usize, isize);

fn r(start: usize, end: usize, parent: isize) -> Expected {
    (start, end, parent)
}

/// `#region` and `#endregion`, as the tests use.
fn markers() -> FoldMarkers {
    FoldMarkers {
        start: Regex::new(r"^\s*#region\b").unwrap(),
        end: Regex::new(r"^\s*#endregion\b").unwrap(),
    }
}

#[track_caller]
fn assert_ranges(
    lines: &[&str],
    expected: &[Expected],
    off_side: bool,
    markers: Option<&FoldMarkers>,
) {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let regions = FoldRegions::new(indent_ranges(&buffer, 4, off_side, markers, 5000));
    let actual: Vec<Expected> = (0..regions.len())
        .map(|index| {
            let range = regions.get(index);
            let parent = regions.parent(index).map_or(-1, |parent| parent as isize);
            (range.start, range.end, parent)
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn fold_one_level() {
    // Fold one level
    assert_ranges(&["A", "  A", "  A", "  A"], &[r(1, 4, -1)], true, None);
    assert_ranges(&["A", "  A", "  A", "  A"], &[r(1, 4, -1)], false, None);
}

#[test]
fn fold_two_levels() {
    // Fold two levels
    assert_ranges(
        &["A", "  A", "  A", "    A", "    A"],
        &[r(1, 5, -1), r(3, 5, 0)],
        true,
        None,
    );
    assert_ranges(
        &["A", "  A", "  A", "    A", "    A"],
        &[r(1, 5, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn fold_three_levels() {
    // Fold three levels
    assert_ranges(
        &["A", "  A", "    A", "      A", "A"],
        &[r(1, 4, -1), r(2, 4, 0), r(3, 4, 1)],
        true,
        None,
    );
    assert_ranges(
        &["A", "  A", "    A", "      A", "A"],
        &[r(1, 4, -1), r(2, 4, 0), r(3, 4, 1)],
        false,
        None,
    );
}

#[test]
fn fold_decreasing_indent() {
    // Fold decreasing indent
    assert_ranges(&["    A", "  A", "A"], &[], true, None);
    assert_ranges(&["    A", "  A", "A"], &[], false, None);
}

#[test]
fn fold_java() {
    // Fold Java
    assert_ranges(
        &[
            "class A {",
            "  void foo() {",
            "    console.log();",
            "    console.log();",
            "  }",
            "",
            "  void bar() {",
            "    console.log();",
            "  }",
            "}",
            "interface B {",
            "  void bar();",
            "}",
        ],
        &[r(1, 9, -1), r(2, 4, 0), r(7, 8, 0), r(11, 12, -1)],
        false,
        None,
    );
}

#[test]
fn fold_javadoc() {
    // Fold Javadoc
    assert_ranges(
        &[
            "/**",
            " * Comment",
            " */",
            "class A {",
            "  void foo() {",
            "  }",
            "}",
        ],
        &[r(1, 3, -1), r(4, 6, -1)],
        false,
        None,
    );
}

#[test]
fn fold_whitespace_java() {
    // Fold Whitespace Java
    assert_ranges(
        &[
            "class A {",
            "",
            "  void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "      ",
            "}",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn fold_whitespace_python() {
    // Fold Whitespace Python
    assert_ranges(
        &[
            "def a:",
            "  pass",
            "   ",
            "  def b:",
            "    pass",
            "  ",
            "      ",
            "def c: # since there was a deintent here",
        ],
        &[r(1, 5, -1), r(4, 5, 0)],
        true,
        None,
    );
}

#[test]
fn fold_tabs() {
    // Fold Tabs
    assert_ranges(
        &[
            "class A {",
            "\t\t",
            "\tvoid foo() {",
            "\t \t//hello",
            "\t    return 0;",
            "  \t}",
            "      ",
            "}",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn inside_region_indented() {
    // Inside region, indented
    assert_ranges(
        &[
            "class A {",
            "  #region",
            "  void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "  #endregion",
            "}",
        ],
        &[r(1, 7, -1), r(2, 7, 0), r(3, 5, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn inside_region_not_indented() {
    // Inside region, not indented
    assert_ranges(
        &[
            "var x;",
            "#region",
            "void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "#endregion",
            "",
        ],
        &[r(2, 7, -1), r(3, 6, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn empty_regions() {
    // Empty Regions
    assert_ranges(
        &[
            "var x;",
            "#region",
            "#endregion",
            "#region",
            "",
            "#endregion",
            "var y;",
        ],
        &[r(2, 3, -1), r(4, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn nested_regions() {
    // Nested Regions
    assert_ranges(
        &[
            "var x;",
            "#region",
            "#region",
            "",
            "#endregion",
            "#endregion",
            "var y;",
        ],
        &[r(2, 6, -1), r(3, 5, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn nested_regions_2() {
    // Nested Regions 2
    assert_ranges(
        &[
            "class A {",
            "  #region",
            "",
            "  #region",
            "",
            "  #endregion",
            "  // comment",
            "  #endregion",
            "}",
        ],
        &[r(1, 8, -1), r(2, 8, 0), r(4, 6, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn incomplete_regions() {
    // Incomplete Regions
    assert_ranges(
        &["class A {", "#region", "  // comment", "}"],
        &[r(2, 3, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn incomplete_regions_2() {
    // Incomplete Regions 2
    assert_ranges(
        &[
            "",
            "#region",
            "#region",
            "#region",
            "  // comment",
            "#endregion",
            "#endregion",
            " // hello",
        ],
        &[r(3, 7, -1), r(4, 6, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_before() {
    // Indented region before
    assert_ranges(
        &[
            "if (x)",
            "  return;",
            "",
            "#region",
            "  // comment",
            "#endregion",
        ],
        &[r(1, 3, -1), r(4, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_before_2() {
    // Indented region before 2
    assert_ranges(
        &[
            "if (x)",
            "  log();",
            "",
            "    #region",
            "      // comment",
            "    #endregion",
        ],
        &[r(1, 6, -1), r(2, 6, 0), r(4, 6, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_in_between() {
    // Indented region in-between
    assert_ranges(
        &[
            "#region",
            "  // comment",
            "  if (x)",
            "    return;",
            "",
            "#endregion",
        ],
        &[r(1, 6, -1), r(3, 5, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_after() {
    // Indented region after
    assert_ranges(
        &[
            "#region",
            "  // comment",
            "",
            "#endregion",
            "  if (x)",
            "    return;",
        ],
        &[r(1, 4, -1), r(5, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn with_off_side() {
    // With off-side
    assert_ranges(
        &["#region", "  ", "", "#endregion", ""],
        &[r(1, 4, -1)],
        true,
        Some(&markers()),
    );
}

#[test]
fn nested_with_off_side() {
    // Nested with off-side
    assert_ranges(
        &[
            "#region",
            "  ",
            "#region",
            "",
            "#endregion",
            "",
            "#endregion",
            "",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        true,
        Some(&markers()),
    );
}

#[test]
fn issue_35981() {
    // Issue 35981
    assert_ranges(
        &[
            "function thisFoldsToEndOfPage() {",
            "  const variable = []",
            "    // #region",
            "    .reduce((a, b) => a,[]);",
            "}",
            "",
            "function thisFoldsProperly() {",
            "  const foo = \"bar\"",
            "}",
        ],
        &[r(1, 4, -1), r(2, 4, 0), r(7, 8, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn misspelled_markers() {
    // Misspelled Markers
    assert_ranges(
        &[
            "#Region",
            "#endregion",
            "#regionsandmore",
            "#endregion",
            "#region",
            "#end region",
            "#region",
            "#endregionff",
        ],
        &[],
        true,
        Some(&markers()),
    );
}

#[test]
fn issue_79359() {
    // Issue 79359
    assert_ranges(
        &[
            "#region",
            "",
            "class A",
            "  foo",
            "",
            "class A",
            "  foo",
            "",
            "#endregion",
        ],
        &[r(1, 9, -1), r(3, 4, 0), r(6, 7, 0)],
        true,
        Some(&markers()),
    );
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test indent_folds --test fold_ranges --test fold_limits --test folding`
Expect: does not compile, "unresolved imports" of `FoldMarkers`, `FoldRegions`, `indent_ranges`, `FoldingStrategy` and the rest.

- [ ] **Step 3: Implement**

`crates/settings/src/values.rs` reads the new settings; its diff extends the `every_setting_is_read` test too.

`crates/editor/src/edit.rs`:

```diff
diff --git a/crates/editor/src/edit.rs b/crates/editor/src/edit.rs
index 24fc91a..305b0fd 100644
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -191,8 +191,10 @@ impl Editor {
             self.auto_whitespace.clear();
             self.set_cursors_after_edit(after);
             self.view.text_changed(self.model.buffer(), &pushed.edits);
+            self.folds_text_changed(&old, &pushed.edits);
             self.syntax_edited(&pushed.edits);
             self.find_text_changed(&old, &pushed.edits);
+            self.reveal_folded_cursors();
         }
     }
 
@@ -271,12 +273,15 @@ impl Editor {
         if outcome.eol_changed {
             // The step's edits may count other line endings than the text has now.
             self.view.rebuild(self.model.buffer());
+            self.folds_reset();
             self.syntax_reset();
         } else {
             self.view.text_changed(self.model.buffer(), &outcome.edits);
+            self.folds_text_changed(old, &outcome.edits);
             self.syntax_edited(&outcome.edits);
             self.find_text_changed(old, &outcome.edits);
         }
+        self.reveal_folded_cursors();
     }
 
     /// Removes indentation that Enter or Tab added, where nothing was typed after it and all
```

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index c8b1417..fb4c055 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -10,6 +10,7 @@ use crate::cursor::Cursor;
 use crate::cursors::Cursors;
 use crate::edit::EditKind;
 use crate::find::{FindModel, FindState};
+use crate::folding::Folding;
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
 use crate::options::WordWrap;
@@ -51,6 +52,8 @@ pub struct Editor {
     pub(crate) large_text: usize,
     /// The syntax tree, for the colors.
     pub(crate) syntax: Option<Syntax>,
+    /// The foldable ranges, and which are folded.
+    pub(crate) folding: Folding,
 }
 
 impl Editor {
@@ -73,7 +76,14 @@ impl Editor {
             word_wrap_override: None,
             large_text: crate::find::LARGE_TEXT,
             syntax: None,
+            folding: Folding::default(),
         }
+        .with_folding()
+    }
+
+    fn with_folding(mut self) -> Self {
+        self.folding_options_changed();
+        self
     }
 
     pub fn buffer(&self) -> &TextBuffer {
@@ -106,11 +116,22 @@ impl Editor {
         } else {
             for_text(&options, self.buffer())
         };
+        let folding = |options: &EditorOptions| {
+            (
+                options.folding,
+                options.folding_strategy,
+                options.folding_maximum_regions,
+            )
+        };
+        let refold = folding(&options) != folding(&self.settings);
         if options.find.loop_search != self.settings.find.loop_search {
             // As the find widget follows `editor.find.loop`.
             self.find.loop_search = options.find.loop_search;
         }
         self.settings = options;
+        if refold {
+            self.folding_options_changed();
+        }
     }
 
     /// Goes up with every change of the text.
@@ -185,6 +206,7 @@ impl Editor {
             }
             self.cursor_history.push(before);
             self.find_cursors_moved();
+            self.reveal_folded_cursors();
         }
     }
 
```

`crates/editor/src/fold_ranges.rs` (new):

```rust
//! Foldable ranges of lines, with whether each is folded. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/foldingRanges.ts` and `sanitizeRanges` of
//! `syntaxRangeProvider.ts` (MIT, Copyright (c) Microsoft Corporation).

/// What a range holds, as VS Code's `FoldingRangeKind`: commands fold all ranges of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FoldKind(pub &'static str);

impl FoldKind {
    pub const COMMENT: FoldKind = FoldKind("comment");
    pub const IMPORTS: FoldKind = FoldKind("imports");
    /// Between `// #region` and `// #endregion`.
    pub const REGION: FoldKind = FoldKind("region");
}

/// Where a range came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoldSource {
    /// The language or the indentation.
    #[default]
    Provider,
    /// The user made it from a selection.
    UserDefined,
    /// It was folded, and the language no longer has it.
    Recovered,
}

/// `FoldRange`: lines `start` to `end`, from 1. The first line stays visible when it is folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRange {
    pub start: usize,
    pub end: usize,
    pub kind: Option<FoldKind>,
    pub collapsed: bool,
    pub source: FoldSource,
}

impl FoldRange {
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            kind: None,
            collapsed: false,
            source: FoldSource::Provider,
        }
    }

    pub fn contains_line(&self, line: usize) -> bool {
        self.start <= line && line <= self.end
    }

    /// The lines that folding it hides.
    pub fn hides_line(&self, line: usize) -> bool {
        self.start < line && line <= self.end
    }

    /// Whether it lies inside `other`, or is the same.
    pub fn contained_by(&self, other: &FoldRange) -> bool {
        other.start <= self.start && self.end <= other.end
    }
}

/// A range as a language gives it, before the ranges are made to nest: `IFoldingRangeData`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawFold {
    pub start: usize,
    pub end: usize,
    pub kind: Option<FoldKind>,
}

/// `FoldingRegions`: ranges ordered by their first line, each inside the one before it or after
/// its end, with the index of the range around each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldRegions {
    ranges: Vec<FoldRange>,
    parents: Vec<Option<usize>>,
}

impl FoldRegions {
    /// The ranges must already nest, as `sanitize_and_merge` and the providers make them.
    pub fn new(ranges: Vec<FoldRange>) -> Self {
        let mut parents = Vec::with_capacity(ranges.len());
        let mut open: Vec<usize> = Vec::new();
        for (index, range) in ranges.iter().enumerate() {
            while let Some(&last) = open.last() {
                if ranges[last].start <= range.start && ranges[last].end >= range.end {
                    break;
                }
                open.pop();
            }
            parents.push(open.last().copied());
            open.push(index);
        }
        Self { ranges, parents }
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn ranges(&self) -> &[FoldRange] {
        &self.ranges
    }

    pub fn get(&self, index: usize) -> &FoldRange {
        &self.ranges[index]
    }

    pub fn parent(&self, index: usize) -> Option<usize> {
        self.parents[index]
    }

    pub fn set_collapsed(&mut self, index: usize, collapsed: bool) {
        self.ranges[index].collapsed = collapsed;
    }

    /// Whether any range has a kind.
    pub fn has_kinds(&self) -> bool {
        self.ranges.iter().any(|range| range.kind.is_some())
    }

    /// `findRange`: the innermost range that contains `line`.
    pub fn find_range(&self, line: usize) -> Option<usize> {
        let index = self
            .ranges
            .partition_point(|range| range.start <= line)
            .checked_sub(1)?;
        let mut index = Some(index);
        while let Some(at) = index {
            if self.ranges[at].contains_line(line) {
                return Some(at);
            }
            index = self.parents[at];
        }
        None
    }

    /// `sanitizeAndMerge`: the ranges of a provider (`a`, all of them) with the folded and
    /// user-defined ones from before (`b`), both ordered by their first line. On the same first
    /// line, a user-defined range wins, and a folded one stays folded if it has as many lines or
    /// no selection starts inside it. Where they overlap, `b` wins. Ranges that do not nest, are
    /// out of order, are a single line or end after `max_line` are dropped.
    pub fn sanitize_and_merge(
        a: &[FoldRange],
        b: &[FoldRange],
        max_line: usize,
        selection_starts: &[usize],
    ) -> Vec<FoldRange> {
        let starts_inside =
            |start: usize, end: usize| selection_starts.iter().any(|l| (start..=end).contains(l));
        let (mut index_a, mut index_b) = (0, 0);
        let mut stack: Vec<FoldRange> = Vec::new();
        let mut top: Option<FoldRange> = None;
        let mut previous_start = 0;
        let mut result = Vec::new();
        while index_a < a.len() || index_b < b.len() {
            let next_a = a.get(index_a).copied();
            let next_b = b.get(index_b).copied();
            let mut use_range = None;
            match (next_a, next_b) {
                (next_a, Some(next_b)) if next_a.is_none_or(|a| a.start >= next_b.start) => {
                    match next_a {
                        Some(mut next_a) if next_a.start == next_b.start => {
                            if next_b.source == FoldSource::UserDefined {
                                use_range = Some(next_b);
                            } else {
                                // Stays folded with the same lines, or when no selection starts
                                // inside it now.
                                next_a.collapsed = next_b.collapsed
                                    && (next_a.end == next_b.end
                                        || !starts_inside(next_a.start + 1, next_a.end + 1));
                                next_a.source = FoldSource::Provider;
                                use_range = Some(next_a);
                            }
                            index_a += 1;
                        }
                        _ => {
                            let mut range = next_b;
                            if range.collapsed && range.source == FoldSource::Provider {
                                range.source = FoldSource::Recovered;
                            }
                            use_range = Some(range);
                        }
                    }
                    index_b += 1;
                }
                (Some(next_a), _) => {
                    // A user-defined range of `b` that this one would overlap wins.
                    let mut scan = index_b;
                    loop {
                        match b.get(scan) {
                            Some(scanned) if scanned.start <= next_a.end => {
                                if scanned.source == FoldSource::UserDefined
                                    && scanned.end > next_a.end
                                {
                                    break;
                                }
                                scan += 1;
                            }
                            _ => {
                                use_range = Some(next_a);
                                break;
                            }
                        }
                    }
                    index_a += 1;
                }
                (None, _) => break,
            }
            let Some(range) = use_range else { continue };
            while top.is_some_and(|top| top.end < range.start) {
                top = stack.pop();
            }
            if range.end > range.start
                && range.start > previous_start
                && range.end <= max_line
                && top.is_none_or(|top| top.end >= range.end)
            {
                result.push(range);
                previous_start = range.start;
                if let Some(top) = top {
                    stack.push(top);
                }
                top = Some(range);
            }
        }
        result
    }
}

/// `sanitizeRanges` of the syntax provider: the ranges of a language, ordered and nested, at most
/// `limit` of them. Ranges that start on the same line as another keep the first; a range that
/// starts inside another and ends after it is kept, as in VS Code. Over the limit, the most
/// deeply nested go first.
pub fn sanitize_ranges(raw: &mut [RawFold], limit: usize) -> Vec<FoldRange> {
    // A stable sort keeps the order of ranges with the same start, as `rank` does in VS Code.
    raw.sort_by_key(|range| range.start);
    let mut kept: Vec<(RawFold, usize)> = Vec::new();
    let mut top: Option<RawFold> = None;
    let mut previous: Vec<RawFold> = Vec::new();
    for &entry in raw.iter() {
        match top {
            None => {
                top = Some(entry);
                kept.push((entry, previous.len()));
            }
            Some(current) if entry.start > current.start => {
                if entry.end <= current.end {
                    previous.push(current);
                    top = Some(entry);
                    kept.push((entry, previous.len()));
                } else {
                    if entry.start > current.end {
                        let mut popped = previous.pop();
                        while popped.is_some_and(|p| entry.start > p.end) {
                            popped = previous.pop();
                        }
                        if let Some(popped) = popped {
                            previous.push(popped);
                        }
                        top = Some(entry);
                    }
                    kept.push((entry, previous.len()));
                }
            }
            Some(_) => {}
        }
    }
    let ranges = limit_by_level(kept, limit);
    ranges
        .into_iter()
        .map(|range| FoldRange {
            kind: range.kind,
            ..FoldRange::new(range.start, range.end)
        })
        .collect()
}

/// At most `limit` ranges: all of the outer levels that fit, then of the next level the first
/// that fit. Each range comes with its level: how many ranges it is inside, or its indentation.
pub(crate) fn limit_by_level(ranges: Vec<(RawFold, usize)>, limit: usize) -> Vec<RawFold> {
    if ranges.len() <= limit {
        return ranges.into_iter().map(|(range, _)| range).collect();
    }
    let mut counts: Vec<usize> = Vec::new();
    for &(_, level) in &ranges {
        if counts.len() <= level {
            counts.resize(level + 1, 0);
        }
        counts[level] += 1;
    }
    let mut entries = 0;
    let mut max_level = counts.len();
    for (level, &count) in counts.iter().enumerate() {
        if count > 0 {
            if count + entries > limit {
                max_level = level;
                break;
            }
            entries += count;
        }
    }
    let mut kept = Vec::with_capacity(limit);
    for (range, level) in ranges {
        if level < max_level || (level == max_level && entries < limit) {
            if level == max_level {
                entries += 1;
            }
            kept.push(range);
        }
    }
    kept
}
```

`crates/editor/src/folding.rs` (new):

```rust
//! Folding: which ranges of lines fold, which are folded, and the commands. Follows VS Code
//! 1.150.0's `src/vs/editor/contrib/folding/browser/{folding,foldingModel,hiddenRangeModel}.ts`
//! (MIT, Copyright (c) Microsoft Corporation). The ranges come from the syntax tree, or from the
//! indentation ([`FoldJob`]); the editor keeps them in place while the text changes until they are
//! found again.

use buffer::{AppliedEdit, Position, Range, Selection, TextBuffer};
use syntax::{Language, Snapshot};

use crate::Editor;
use crate::cursor::Cursor;
use crate::fold_ranges::{FoldKind, FoldRange, FoldRegions, FoldSource, RawFold, sanitize_ranges};
use crate::indent_folds::{FoldMarkers, indent_ranges};
use crate::options::FoldingStrategy;

/// The folding state of an editor.
#[derive(Debug, Clone, Default)]
pub(crate) struct Folding {
    pub(crate) regions: FoldRegions,
    /// The text changed since the ranges were found.
    stale: bool,
    /// A job is running for this version of the text.
    running: Option<u64>,
    /// The imports were folded once, with `editor.foldingImportsByDefault`.
    imports_folded: bool,
}

/// Finds the foldable ranges of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct FoldJob {
    buffer: TextBuffer,
    version: u64,
    syntax: Option<Snapshot>,
    tab_size: usize,
    markers: Option<FoldMarkers>,
    limit: usize,
}

/// The ranges a [`FoldJob`] found, for [`Editor::folds_found`].
#[derive(Debug)]
pub struct FoundFolds {
    version: u64,
    ranges: Vec<FoldRange>,
}

/// The markers of a language's regions. Text without a language has none.
fn markers_of(language: Option<Language>) -> Option<FoldMarkers> {
    language.map(|_| FoldMarkers::slash_region())
}

impl FoldJob {
    pub fn run(self) -> FoundFolds {
        let ranges = match &self.syntax {
            Some(snapshot) => {
                let mut raw: Vec<RawFold> = snapshot
                    .folds(&self.buffer)
                    .into_iter()
                    .map(|fold| RawFold {
                        start: fold.start,
                        end: fold.end,
                        kind: fold.kind.map(|kind| match kind {
                            syntax::FoldKind::Comment => FoldKind::COMMENT,
                            syntax::FoldKind::Imports => FoldKind::IMPORTS,
                        }),
                    })
                    .collect();
                // Regions between markers, as the language servers give them.
                if let Some(markers) = &self.markers {
                    raw.extend(region_ranges(&self.buffer, markers));
                }
                sanitize_ranges(&mut raw, self.limit)
            }
            None => indent_ranges(
                &self.buffer,
                self.tab_size,
                false,
                self.markers.as_ref(),
                self.limit,
            ),
        };
        FoundFolds {
            version: self.version,
            ranges,
        }
    }
}

/// From each start marker to its end marker, nested.
fn region_ranges(buffer: &TextBuffer, markers: &FoldMarkers) -> Vec<RawFold> {
    let mut open = Vec::new();
    let mut ranges = Vec::new();
    for (index, line) in buffer.lines_from(1).enumerate() {
        if markers.start.find(&line).is_some() {
            open.push(index + 1);
        } else if markers.end.find(&line).is_some()
            && let Some(start) = open.pop()
        {
            ranges.push(RawFold {
                start,
                end: index + 1,
                kind: Some(FoldKind::REGION),
            });
        }
    }
    ranges
}

/// Where a place goes when the text changes, as a decoration that grows when text is typed at its
/// edges. `start` is the first place of the range: an insertion there stays after it.
fn moved(at: Position, edits: &[AppliedEdit], start: bool) -> Position {
    // The last edit that starts at or before the place.
    let Some(edit) = edits
        .iter()
        .filter(|edit| edit.old_range.start <= at)
        .max_by_key(|edit| edit.old_range.start)
    else {
        return at;
    };
    let (old, new) = (edit.old_range, edit.new_range);
    let insertion_here = old.start == old.end && old.start == at;
    if at < old.end || (insertion_here && start) {
        return if start { new.start } else { new.end };
    }
    // After the edit: as far from its end as before.
    if at.line == old.end.line {
        Position::new(new.end.line, new.end.column + at.column - old.end.column)
    } else {
        Position::new(at.line - old.end.line + new.end.line, at.column)
    }
}

impl Editor {
    /// Whether folding is on: `editor.folding`.
    fn folding_on(&self) -> bool {
        self.options().folding
    }

    /// The foldable ranges, ordered by their first line.
    pub fn fold_ranges(&self) -> &[FoldRange] {
        self.folding.regions.ranges()
    }

    /// The range that starts at a line, for the gutter.
    pub fn fold_range_at(&self, line: usize) -> Option<FoldRange> {
        let ranges = self.fold_ranges();
        let index = ranges.partition_point(|range| range.start < line);
        ranges
            .get(index)
            .filter(|range| range.start == line)
            .copied()
    }

    /// Whether a line is in a folded range, and not its first line.
    pub fn is_hidden(&self, line: usize) -> bool {
        self.view.hidden_range(line).is_some()
    }

    /// Whether the ranges need finding again.
    pub fn folds_stale(&self) -> bool {
        self.folding_on() && self.folding.stale && self.folding.running.is_none()
    }

    /// A job that finds the ranges of the text as it is now, if they need finding and the syntax
    /// tree is up to date. Hand the result to [`Editor::folds_found`].
    pub fn fold_job(&mut self) -> Option<FoldJob> {
        if !self.folds_stale() {
            return None;
        }
        let by_syntax = self.options().folding_strategy == FoldingStrategy::Auto;
        let syntax = match (&self.syntax, by_syntax) {
            (Some(syntax), true) => Some(syntax.snapshot()?),
            _ => None,
        };
        let version = self.version();
        self.folding.running = Some(version);
        Some(FoldJob {
            buffer: self.buffer().clone(),
            version,
            syntax,
            tab_size: self.tab_size(),
            markers: markers_of(self.language()),
            limit: self.options().folding_maximum_regions,
        })
    }

    /// Finds the ranges now, on this thread: for tests, and texts without a tree.
    pub fn refresh_folds(&mut self) {
        if let Some(job) = self.fold_job() {
            let found = job.run();
            self.folds_found(found);
        }
    }

    /// Takes the ranges of a finished [`FoldJob`]. Ranges that were folded stay folded, unless a
    /// cursor starts inside one that changed. When the text changed meanwhile, they are found
    /// again.
    pub fn folds_found(&mut self, found: FoundFolds) {
        self.folding.running = None;
        if found.version != self.version() || !self.folding_on() {
            return;
        }
        self.folding.stale = false;
        let mut ranges = found.ranges;
        if self.options().folding_imports_by_default && !self.folding.imports_folded {
            for range in &mut ranges {
                if range.kind == Some(FoldKind::IMPORTS) {
                    range.collapsed = true;
                    self.folding.imports_folded = true;
                }
            }
        }
        let starts = self.selection_start_lines();
        let mut kept: Vec<FoldRange> = Vec::new();
        for range in self.fold_ranges() {
            let mut range = *range;
            if range.collapsed || range.source != FoldSource::Provider {
                // A folded range that a cursor starts in opens.
                if range.collapsed && starts.iter().any(|&l| range.hides_line(l)) {
                    range.collapsed = false;
                }
                kept.push(range);
            }
        }
        let line_count = self.buffer().line_count();
        let merged = FoldRegions::sanitize_and_merge(&ranges, &kept, line_count, &starts);
        self.set_fold_regions(FoldRegions::new(merged));
    }

    /// The text changed: the ranges move with it until they are found again.
    pub(crate) fn folds_text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
        if !self.folding_on() {
            return;
        }
        self.folding.stale = true;
        if self.folding.regions.is_empty() {
            return;
        }
        let buffer = self.model.buffer();
        let line_count = buffer.line_count();
        let ranges: Vec<FoldRange> = self
            .fold_ranges()
            .iter()
            .filter_map(|range| {
                let start = Position::new(range.start, old.line_max_column(range.start));
                let end = Position::new(range.end, old.line_max_column(range.end));
                let (start, end) = (moved(start, edits, true), moved(end, edits, false));
                (start.line < end.line && end.line <= line_count).then_some(FoldRange {
                    start: start.line,
                    end: end.line,
                    ..*range
                })
            })
            .collect();
        let merged = FoldRegions::sanitize_and_merge(&[], &ranges, line_count, &[]);
        self.set_fold_regions(FoldRegions::new(merged));
    }

    /// The text changed everywhere: all ranges are found again, none is folded.
    pub(crate) fn folds_reset(&mut self) {
        self.folding.stale = self.folding_on();
        self.set_fold_regions(FoldRegions::default());
    }

    /// Folding was turned on or off, or its strategy changed.
    pub(crate) fn folding_options_changed(&mut self) {
        self.folding = Folding {
            stale: self.folding_on(),
            ..Folding::default()
        };
        self.update_hidden();
    }

    fn set_fold_regions(&mut self, regions: FoldRegions) {
        self.folding.regions = regions;
        self.update_hidden();
    }

    /// `updateHiddenRanges`: the lines below the first of each folded range, outside other folded
    /// ranges.
    fn update_hidden(&mut self) {
        let mut hidden: Vec<(usize, usize)> = Vec::new();
        for range in self.fold_ranges().iter().filter(|range| range.collapsed) {
            let (start, end) = (range.start + 1, range.end);
            if hidden.last().is_some_and(|&(s, e)| s <= start && end <= e) {
                continue;
            }
            hidden.push((start, end));
        }
        self.view.set_hidden(&hidden);
    }

    /// The line each selection starts on: the anchor's, as `selectionStartLineNumber`.
    fn selection_start_lines(&self) -> Vec<usize> {
        self.selections()
            .iter()
            .map(|selection| selection.anchor.line)
            .collect()
    }

    /// The first line of each selection, for the commands: `getSelectedLines`.
    fn selected_lines(&self) -> Vec<usize> {
        self.selections()
            .iter()
            .map(|selection| selection.range().start.line)
            .collect()
    }

    /// `toggleCollapseState`: folds or unfolds these ranges, by index. Cursors in lines that get
    /// hidden move to the end of the first line of their range.
    fn toggle_ranges(&mut self, mut indexes: Vec<usize>) {
        if indexes.is_empty() {
            return;
        }
        indexes.sort_unstable();
        indexes.dedup();
        for index in indexes {
            let collapsed = self.folding.regions.get(index).collapsed;
            self.folding.regions.set_collapsed(index, !collapsed);
        }
        self.update_hidden();
        self.adjust_hidden_selections();
    }

    /// `adjustSelections`: an end of a selection in a hidden line goes to the end of the line
    /// above the hidden lines.
    fn adjust_hidden_selections(&mut self) {
        let buffer = self.model.buffer();
        let adjust = |at: Position| match self.view.hidden_range(at.line) {
            Some((start, _)) => Position::new(start - 1, buffer.line_max_column(start - 1)),
            None => at,
        };
        let before = self.cursors.all().to_vec();
        let after: Vec<Cursor> = before
            .iter()
            .map(|cursor| {
                let Selection { anchor, head } = cursor.selection();
                let (new_anchor, new_head) = (adjust(anchor), adjust(head));
                if (new_anchor, new_head) == (anchor, head) {
                    *cursor
                } else {
                    Cursor::from_selection(Selection::new(new_anchor, new_head))
                }
            })
            .collect();
        if after != before {
            self.cursors.set(after);
            self.column_select = None;
        }
    }

    /// `revealCursor`: unfolds the ranges that hide the line a selection starts on. Returns
    /// whether anything unfolded.
    pub(crate) fn reveal_folded_cursors(&mut self) -> bool {
        if !self.view.has_hidden() {
            return false;
        }
        let mut toggle = Vec::new();
        for line in self.selection_start_lines() {
            if self.is_hidden(line) {
                toggle
                    .extend(self.ranges_at(line, |range, _| range.collapsed && line > range.start));
            }
        }
        let unfolded = !toggle.is_empty();
        self.toggle_ranges(toggle);
        unfolded
    }

    /// `getAllRegionsAtLine`: the ranges that contain a line, the innermost first, with their
    /// level counted from it.
    fn ranges_at(&self, line: usize, filter: impl Fn(&FoldRange, usize) -> bool) -> Vec<usize> {
        let regions = &self.folding.regions;
        let mut found = Vec::new();
        let mut index = regions.find_range(line);
        let mut level = 1;
        while let Some(at) = index {
            if filter(regions.get(at), level) {
                found.push(at);
            }
            level += 1;
            index = regions.parent(at);
        }
        found
    }

    /// `getRegionsInside`: the ranges inside `outer` (all with `None`), with their level counted
    /// from it.
    fn ranges_inside(
        &self,
        outer: Option<usize>,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<usize> {
        let regions = &self.folding.regions;
        let first = outer.map_or(0, |index| index + 1);
        let end = outer.map_or(usize::MAX, |index| regions.get(index).end);
        let mut levels: Vec<FoldRange> = Vec::new();
        let mut found = Vec::new();
        for index in first..regions.len() {
            let range = *regions.get(index);
            if range.start >= end {
                break;
            }
            while levels
                .last()
                .is_some_and(|outer| !range.contained_by(outer))
            {
                levels.pop();
            }
            levels.push(range);
            if filter(&range, levels.len()) {
                found.push(index);
            }
        }
        found
    }

    /// `setCollapseStateLevelsDown`: the ranges at these lines and `levels - 1` levels inside
    /// them; all ranges without lines.
    pub fn set_fold_levels_down(&mut self, collapse: bool, levels: usize, lines: Option<&[usize]>) {
        let mut toggle = Vec::new();
        let inside = |r: &FoldRange, level: usize| r.collapsed != collapse && level < levels;
        match lines {
            Some(lines) if !lines.is_empty() => {
                for &line in lines {
                    let Some(index) = self.folding.regions.find_range(line) else {
                        continue;
                    };
                    if self.folding.regions.get(index).collapsed != collapse {
                        toggle.push(index);
                    }
                    if levels > 1 {
                        toggle.extend(self.ranges_inside(Some(index), inside));
                    }
                }
            }
            _ => toggle.extend(self.ranges_inside(None, inside)),
        }
        self.toggle_ranges(toggle);
    }

    /// `setCollapseStateLevelsUp`: the ranges at these lines and `levels - 1` levels around them.
    pub fn set_fold_levels_up(&mut self, collapse: bool, levels: usize, lines: &[usize]) {
        let mut toggle = Vec::new();
        for &line in lines {
            toggle.extend(
                self.ranges_at(line, |r, level| r.collapsed != collapse && level <= levels),
            );
        }
        self.toggle_ranges(toggle);
    }

    /// `setCollapseStateUp`: the innermost range at each line that is not folded (or unfolded)
    /// yet.
    pub fn set_fold_up(&mut self, collapse: bool, lines: &[usize]) {
        let mut toggle = Vec::new();
        for &line in lines {
            if let Some(&first) = self.ranges_at(line, |r, _| r.collapsed != collapse).first() {
                toggle.push(first);
            }
        }
        self.toggle_ranges(toggle);
    }

    /// `editor.unfold`: `levels` (1 by default) of the ranges at the cursors, or around them with
    /// `up`. `lines` (from 1) replaces the cursors.
    pub fn unfold(&mut self, levels: Option<usize>, up: bool, lines: Option<Vec<usize>>) {
        let lines = lines.unwrap_or_else(|| self.selected_lines());
        let levels = levels.unwrap_or(1);
        if up {
            self.set_fold_levels_up(false, levels, &lines);
        } else {
            self.set_fold_levels_down(false, levels, Some(&lines));
        }
    }

    /// `editor.fold`: without levels and direction the range at each cursor, or the first around
    /// it that is not folded.
    pub fn fold(&mut self, levels: Option<usize>, up: Option<bool>, lines: Option<Vec<usize>>) {
        let lines = lines.unwrap_or_else(|| self.selected_lines());
        match (levels, up) {
            (None, None) => self.set_fold_up(true, &lines),
            (levels, Some(true)) => self.set_fold_levels_up(true, levels.unwrap_or(1), &lines),
            (levels, _) => self.set_fold_levels_down(true, levels.unwrap_or(1), Some(&lines)),
        }
    }

    /// `editor.toggleFold`
    pub fn toggle_fold(&mut self) {
        self.toggle_levels(1);
    }

    /// `editor.toggleFoldRecursively`
    pub fn toggle_fold_recursively(&mut self) {
        self.toggle_levels(usize::MAX);
    }

    /// `toggleCollapseState`: the range at each cursor, and the ranges inside it to `levels`.
    fn toggle_levels(&mut self, levels: usize) {
        let mut toggle = Vec::new();
        for line in self.selected_lines() {
            let Some(index) = self.folding.regions.find_range(line) else {
                continue;
            };
            let collapse = !self.folding.regions.get(index).collapsed;
            toggle.push(index);
            if levels > 1 {
                toggle.extend(self.ranges_inside(Some(index), |r, level| {
                    r.collapsed != collapse && level < levels
                }));
            }
        }
        self.toggle_ranges(toggle);
    }

    /// `editor.foldRecursively`
    pub fn fold_recursively(&mut self) {
        let lines = self.selected_lines();
        self.set_fold_levels_down(true, usize::MAX, Some(&lines));
    }

    /// `editor.unfoldRecursively`
    pub fn unfold_recursively(&mut self) {
        let lines = self.selected_lines();
        self.set_fold_levels_down(false, usize::MAX, Some(&lines));
    }

    /// `editor.foldAll`
    pub fn fold_all(&mut self) {
        self.set_fold_levels_down(true, usize::MAX, None);
    }

    /// `editor.unfoldAll`
    pub fn unfold_all(&mut self) {
        self.set_fold_levels_down(false, usize::MAX, None);
    }

    /// `editor.foldLevel1` to `7`: `setCollapseStateAtLevel`, all ranges at a level except those
    /// that hold a cursor.
    pub fn fold_level(&mut self, level: usize) {
        let blocked = self.selected_lines();
        self.set_fold_at_level(level, true, &blocked);
    }

    /// `setCollapseStateAtLevel`: the ranges at a level, but not those that hold a blocked line.
    pub fn set_fold_at_level(&mut self, level: usize, collapse: bool, blocked: &[usize]) {
        let toggle = self.ranges_inside(None, |r, at| {
            at == level
                && r.collapsed != collapse
                && !blocked.iter().any(|&line| r.contains_line(line))
        });
        self.toggle_ranges(toggle);
    }

    /// `editor.foldAllExcept` and `editor.unfoldAllExcept`: `setCollapseStateForRest`, all
    /// ranges outside and around the innermost range at each cursor.
    pub fn fold_all_except(&mut self, collapse: bool) {
        let lines = self.selected_lines();
        self.set_fold_for_rest(collapse, &lines);
    }

    /// `setCollapseStateForRest`: all ranges outside and around the innermost range at each line.
    pub fn set_fold_for_rest(&mut self, collapse: bool, lines: &[usize]) {
        let mut kept: Vec<FoldRange> = Vec::new();
        for &line in lines {
            if let Some(&first) = self.ranges_at(line, |_, _| true).first() {
                kept.push(*self.folding.regions.get(first));
            }
        }
        let toggle = self.ranges_inside(None, |r, _| {
            kept.iter()
                .all(|kept| !kept.contained_by(r) && !r.contained_by(kept))
                && r.collapsed != collapse
        });
        self.toggle_ranges(toggle);
    }

    /// Folds or unfolds all ranges of a kind: `setCollapseStateForType`.
    fn set_kind(&mut self, kind: FoldKind, collapse: bool) {
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| {
                let range = self.folding.regions.get(index);
                range.kind == Some(kind) && range.collapsed != collapse
            })
            .collect();
        self.toggle_ranges(toggle);
    }

    /// Folds or unfolds all ranges whose first line starts so: `setCollapseStateForMatchingLines`,
    /// for ranges without kinds.
    pub fn set_fold_for_matching_lines(&mut self, collapse: bool, matches: impl Fn(&str) -> bool) {
        let buffer = self.buffer().clone();
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| {
                let range = self.folding.regions.get(index);
                range.collapsed != collapse && matches(&buffer.line(range.start))
            })
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `editor.foldAllBlockComments`
    pub fn fold_all_block_comments(&mut self) {
        if self.folding.regions.has_kinds() {
            self.set_kind(FoldKind::COMMENT, true);
        } else if self.language().is_some() {
            // `^\s*` and the block comment start of the language: `/*` in all of ours.
            self.set_fold_for_matching_lines(true, |line| line.trim_start().starts_with("/*"));
        }
    }

    /// `editor.foldAllMarkerRegions` and `editor.unfoldAllMarkerRegions`
    pub fn fold_all_marker_regions(&mut self, collapse: bool) {
        if self.folding.regions.has_kinds() {
            self.set_kind(FoldKind::REGION, collapse);
        } else if let Some(markers) = markers_of(self.language()) {
            self.set_fold_for_matching_lines(collapse, |line| markers.start.find(line).is_some());
        }
    }

    /// `editor.toggleImportFold`
    pub fn toggle_import_fold(&mut self) {
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| self.folding.regions.get(index).kind == Some(FoldKind::IMPORTS))
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `editor.createFoldingRangeFromSelection`: a folded range of each selection of more than
    /// one line, without a selection's last line when it ends at its start.
    pub fn create_fold_from_selection(&mut self) {
        let mut ranges: Vec<FoldRange> = Vec::new();
        let mut cursors = Vec::new();
        for selection in self.selections() {
            let range = selection.range();
            let end = if range.end.column == 1 {
                range.end.line - 1
            } else {
                range.end.line
            };
            if end > range.start.line {
                ranges.push(FoldRange {
                    collapsed: true,
                    source: FoldSource::UserDefined,
                    ..FoldRange::new(range.start.line, end)
                });
                cursors.push(Cursor::at(Position::new(range.start.line, 1)));
            } else {
                cursors.push(Cursor::from_selection(selection));
            }
        }
        if ranges.is_empty() {
            return;
        }
        self.move_cursors_to(cursors);
        ranges.sort_by_key(|range| range.start);
        let line_count = self.buffer().line_count();
        let merged = FoldRegions::sanitize_and_merge(self.fold_ranges(), &ranges, line_count, &[]);
        self.set_fold_regions(FoldRegions::new(merged));
    }

    /// `editor.removeManualFoldingRanges`: the ranges made from selections that the cursors are
    /// in (the innermost of them), and those that the selections touch.
    pub fn remove_manual_folds(&mut self) {
        let selections: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        self.remove_manual_folds_in(&selections);
    }

    /// `removeManualRanges`: for each empty range, the innermost range made from a selection
    /// around it, or all of them when there is none; and those that the other ranges touch.
    pub fn remove_manual_folds_in(&mut self, selections: &[Range]) {
        let regions = &self.folding.regions;
        let mut remove = Vec::new();
        let mut all = false;
        for range in selections.iter().filter(|range| range.is_empty()) {
            let mut index = regions.find_range(range.start.line);
            while let Some(at) = index {
                if regions.get(at).source != FoldSource::Provider {
                    break;
                }
                index = regions.parent(at);
            }
            match index {
                Some(index) => remove.push(index),
                None => all = true,
            }
        }
        let touched = |range: &FoldRange| {
            selections.iter().any(|selection| {
                !selection.is_empty()
                    && !(selection.start.line > range.end || range.start > selection.end.line)
            })
        };
        let kept: Vec<FoldRange> = regions
            .ranges()
            .iter()
            .enumerate()
            .filter(|(index, range)| {
                range.source == FoldSource::Provider
                    || (!all && !remove.contains(index) && !touched(range))
            })
            .map(|(_, range)| *range)
            .collect();
        self.set_fold_regions(FoldRegions::new(kept));
        self.folding.stale = self.folding_on();
    }

    /// `editor.gotoParentFold`: the start of the range around the cursor, or of the one around
    /// that when the cursor is on its first line.
    pub fn goto_parent_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.parent_fold_line(line));
        self.go_to_line(target);
    }

    /// `getParentFoldLine`
    pub fn parent_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        regions.find_range(line).and_then(|index| {
            let start = regions.get(index).start;
            if line == start {
                regions
                    .parent(index)
                    .map(|parent| regions.get(parent).start)
            } else {
                Some(start)
            }
        })
    }

    /// `editor.gotoPreviousFold`: on the first line of a range, the one before it at the same
    /// level; elsewhere, the last range that starts above.
    pub fn goto_previous_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.previous_fold_line(line));
        self.go_to_line(target);
    }

    /// `getPreviousFoldLine`
    pub fn previous_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        match regions.find_range(line) {
            Some(index) if regions.get(index).start == line => {
                let parent = regions.parent(index);
                let min = parent.map_or(0, |parent| regions.get(parent).start);
                (0..index)
                    .rev()
                    .map_while(|i| (regions.get(i).start > min).then_some(i))
                    .find(|&i| regions.parent(i) == parent)
                    .map(|i| regions.get(i).start)
            }
            _ => regions
                .ranges()
                .iter()
                .rev()
                .find(|range| range.start < line)
                .map(|range| range.start),
        }
    }

    /// `editor.gotoNextFold`: on the first line of a range, the next at the same level; elsewhere,
    /// the first range that starts below.
    pub fn goto_next_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.next_fold_line(line));
        self.go_to_line(target);
    }

    /// `getNextFoldLine`
    pub fn next_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        match regions.find_range(line) {
            Some(index) if regions.get(index).start == line => {
                let parent = regions.parent(index);
                let max = parent.map_or_else(
                    || regions.ranges().last().map_or(0, |last| last.end),
                    |parent| regions.get(parent).end,
                );
                (index + 1..regions.len())
                    .map_while(|i| (regions.get(i).start < max).then_some(i))
                    .find(|&i| regions.parent(i) == parent)
                    .map(|i| regions.get(i).start)
            }
            _ => regions
                .ranges()
                .iter()
                .find(|range| range.start > line)
                .map(|range| range.start),
        }
    }

    fn go_to_line(&mut self, line: Option<usize>) {
        if let Some(line) = line {
            self.move_cursors_to(vec![Cursor::at(Position::new(line, 1))]);
        }
    }

    /// Replaces the ranges, as they are: `updatePost`.
    pub fn set_fold_ranges(&mut self, ranges: Vec<FoldRange>) {
        self.set_fold_regions(FoldRegions::new(ranges));
    }

    /// `toggleCollapseState` of the innermost range at each line.
    pub fn toggle_folds_at(&mut self, lines: &[usize]) {
        let toggle = lines
            .iter()
            .filter_map(|&line| self.folding.regions.find_range(line))
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `getAllRegionsAtLine`: the ranges that contain a line, the innermost first.
    pub fn fold_ranges_at_line(&self, line: usize) -> Vec<FoldRange> {
        self.ranges_at(line, |_, _| true)
            .into_iter()
            .map(|index| *self.folding.regions.get(index))
            .collect()
    }

    /// `getRegionsInside`: the ranges inside the innermost range at `line` (all ranges with
    /// `None`) that pass `filter`, which is given each range and its level counted from there.
    pub fn fold_ranges_inside(
        &self,
        line: Option<usize>,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<FoldRange> {
        let outer = match line {
            Some(line) => match self.folding.regions.find_range(line) {
                Some(index) => Some(index),
                None => return Vec::new(),
            },
            None => None,
        };
        self.ranges_inside(outer, filter)
            .into_iter()
            .map(|index| *self.folding.regions.get(index))
            .collect()
    }

    /// The hidden lines, as ranges from the first to the last line.
    pub fn hidden_ranges(&self) -> Vec<(usize, usize)> {
        self.view.hidden_ranges()
    }

    /// A click on the folding control of a line (`icon`), or after the end of a folded line:
    /// folds or unfolds its range. With `recursive` (Shift, or the middle button) the ranges
    /// inside it first; with `surrounding` (Alt) all ranges outside it. Returns whether the line
    /// starts a range.
    pub fn click_fold(
        &mut self,
        line: usize,
        icon: bool,
        recursive: bool,
        surrounding: bool,
    ) -> bool {
        let regions = &self.folding.regions;
        let Some(index) = regions
            .find_range(line)
            .filter(|&i| regions.get(i).start == line)
        else {
            return false;
        };
        let range = *regions.get(index);
        if !icon && !range.collapsed {
            return false;
        }
        let mut toggle = Vec::new();
        if surrounding {
            let outside = self.ranges_inside(None, |r, _| {
                !r.contained_by(&range) && !range.contained_by(r)
            });
            toggle = outside
                .iter()
                .copied()
                .filter(|&i| self.folding.regions.get(i).collapsed)
                .collect();
            // Unfolds the folded ones around it, or else folds them all.
            if toggle.is_empty() {
                toggle = outside;
            }
        } else {
            if recursive {
                toggle = self.ranges_inside(Some(index), |r, _| r.collapsed == range.collapsed);
            }
            // Recursively, first only the ranges inside; when they all are, this one too.
            if range.collapsed || !recursive || toggle.is_empty() {
                toggle.push(index);
            }
        }
        self.toggle_ranges(toggle);
        true
    }
}
```

`crates/editor/src/highlighting.rs`:

```diff
diff --git a/crates/editor/src/highlighting.rs b/crates/editor/src/highlighting.rs
index c451fe6..bc8bcf9 100644
--- a/crates/editor/src/highlighting.rs
+++ b/crates/editor/src/highlighting.rs
@@ -14,6 +14,8 @@ impl Editor {
     pub fn set_language(&mut self, language: Option<Language>) {
         let colored = language.filter(|_| crate::view_lines::can_wrap(self.buffer()));
         self.syntax = colored.map(Syntax::new);
+        // The ranges come from the tree now, or from the indentation.
+        self.folding_options_changed();
     }
 
     /// The language the text is colored as.
```

`crates/editor/src/indent_folds.rs` (new):

```rust
//! Folding by indentation, for text without a grammar or with `editor.foldingStrategy`
//! `indentation`. Follows `computeRanges` in VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/indentRangeProvider.ts` (MIT, Copyright (c) Microsoft
//! Corporation).

use buffer::TextBuffer;
use regress::Regex;

use crate::fold_ranges::{FoldRange, RawFold, limit_by_level};

/// The lines that start and end a region, as a language configuration's `folding.markers`.
#[derive(Debug, Clone)]
pub struct FoldMarkers {
    pub start: Regex,
    pub end: Regex,
}

impl FoldMarkers {
    /// `// #region` and `// #endregion`, which Rust, TypeScript, JavaScript and JSON all use in
    /// VS Code's language configurations.
    pub fn slash_region() -> Self {
        // Constant patterns, which a test compiles.
        Self {
            start: Regex::new(r"^\s*//\s*#?region\b").expect("the region start pattern"),
            end: Regex::new(r"^\s*//\s*#?endregion\b").expect("the region end pattern"),
        }
    }
}

/// `computeIndentLevel`: the visible width of the indentation, or `None` for a line of only
/// whitespace.
pub(crate) fn indent_level(line: &str, tab_size: usize) -> Option<usize> {
    let mut indent = 0;
    for c in line.chars() {
        match c {
            ' ' => indent += 1,
            '\t' => indent = indent - indent % tab_size + tab_size,
            _ => return Some(indent),
        }
    }
    None
}

/// A region still open, going up from the end of the text.
struct Open {
    /// The indentation; -1 for the sentinel, -2 for an end marker.
    indent: isize,
    /// The line after the last one of the region above it.
    end_above: usize,
    /// The first line: for markers, where the end marker is.
    line: usize,
}

/// What `indent_ranges` needs of a line.
#[derive(Clone, Copy)]
enum Line {
    Blank,
    Start(usize),
    End,
    Text(usize),
}

/// `computeRanges`: a range from each line to the last one after it that is indented more, and
/// from each start marker to its end marker. With `off_side`, empty lines at the end of a block
/// belong to it, as in Python. At most `limit` ranges, the least indented first.
pub fn indent_ranges(
    buffer: &TextBuffer,
    tab_size: usize,
    off_side: bool,
    markers: Option<&FoldMarkers>,
    limit: usize,
) -> Vec<FoldRange> {
    let tab_size = tab_size.max(1);
    // Read in order, which is fast, and kept small; the ranges are found from the bottom up.
    let lines: Vec<Line> = buffer
        .lines_from(1)
        .map(|text| {
            let text: &str = &text;
            let Some(indent) = indent_level(text, tab_size) else {
                return Line::Blank;
            };
            match markers {
                Some(markers) if markers.start.find(text).is_some() => Line::Start(indent),
                Some(markers) if markers.end.find(text).is_some() => Line::End,
                _ => Line::Text(indent),
            }
        })
        .collect();
    let line_count = lines.len();
    let mut found: Vec<(RawFold, usize)> = Vec::new();
    let mut open = vec![Open {
        indent: -1,
        end_above: line_count + 1,
        line: line_count + 1,
    }];
    for line in (1..=line_count).rev() {
        let indent = match lines[line - 1] {
            Line::Blank => {
                if off_side {
                    // Empty lines belong to the block above; the one below is already done.
                    if let Some(previous) = open.last_mut() {
                        previous.end_above = line;
                    }
                }
                continue;
            }
            Line::Start(indent) => {
                // Back to the end marker: the regions inside it end here.
                if let Some(at) = open.iter().rposition(|open| open.indent == -2)
                    && at > 0
                {
                    open.truncate(at + 1);
                    let previous = &mut open[at];
                    let range = RawFold {
                        start: line,
                        end: previous.line,
                        kind: None,
                    };
                    found.push((range, indent));
                    previous.line = line;
                    previous.indent = indent as isize;
                    previous.end_above = line;
                    continue;
                }
                // Without an end marker, a line like any other.
                indent
            }
            Line::End => {
                open.push(Open {
                    indent: -2,
                    end_above: line,
                    line,
                });
                continue;
            }
            Line::Text(indent) => indent,
        };
        let level = indent as isize;
        let mut previous = open.len() - 1;
        if open[previous].indent > level {
            while open[previous].indent > level {
                open.pop();
                previous -= 1;
            }
            let end = open[previous].end_above - 1;
            if end > line {
                let range = RawFold {
                    start: line,
                    end,
                    kind: None,
                };
                found.push((range, indent));
            }
        }
        if open[previous].indent == level {
            open[previous].end_above = line;
        } else {
            open.push(Open {
                indent: level,
                end_above: line,
                line,
            });
        }
    }
    found.reverse();
    let found = found
        .into_iter()
        .map(|(range, indent)| (range, indent.min(1000)))
        .collect();
    limit_by_level(found, limit)
        .into_iter()
        .map(|range| FoldRange::new(range.start, range.end))
        .collect()
}
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index f598101..77da147 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -10,9 +10,12 @@ mod display;
 mod edit;
 mod editor;
 mod find;
+mod fold_ranges;
+mod folding;
 mod guess;
 mod highlighting;
 mod indent;
+mod indent_folds;
 mod layout;
 mod motion;
 mod multi_cursor;
@@ -38,11 +41,14 @@ pub use find::{
     FindArgs, FindChange, FindFocus, FindHighlights, FindStart, FindState, FindToggle,
     MATCHES_LIMIT, RESEARCH_DELAY, Seed,
 };
+pub use fold_ranges::{FoldKind, FoldRange, FoldRegions, FoldSource, RawFold, sanitize_ranges};
+pub use folding::{FoldJob, FoundFolds};
+pub use indent_folds::{FoldMarkers, indent_ranges};
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
 pub use options::{
-    AutoFindInSelection, EditorOptions, FindOptions, FontOptions, LineNumbers, SeedSearchString,
-    WordWrap,
+    AutoFindInSelection, EditorOptions, FindOptions, FoldingStrategy, FontOptions,
+    HighlightActiveIndentation, LineNumbers, SeedSearchString, ShowFoldingControls, WordWrap,
 };
 pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
```

`crates/editor/src/motion.rs`:

```diff
diff --git a/crates/editor/src/motion.rs b/crates/editor/src/motion.rs
index c9554d6..48a2055 100644
--- a/crates/editor/src/motion.rs
+++ b/crates/editor/src/motion.rs
@@ -80,9 +80,9 @@ impl Editor {
         let separators = &self.options().word_separators;
         let to = match motion {
             Motion::Left if collapse => range.start,
-            Motion::Left => left(buffer, head),
+            Motion::Left => self.past_hidden(left(buffer, head), false),
             Motion::Right if collapse => range.end,
-            Motion::Right => right(buffer, head),
+            Motion::Right => self.past_hidden(right(buffer, head), true),
             Motion::Up => return vertical_move(false, 1),
             Motion::Down => return vertical_move(true, 1),
             Motion::PageUp => return vertical_move(false, self.page_lines),
@@ -124,6 +124,17 @@ impl Editor {
 }
 
 impl Editor {
+    /// A place in hidden lines moves past them, as Left and Right move in rows in VS Code: to the
+    /// line below them going forward, to the end of the line above them going back.
+    fn past_hidden(&self, at: Position, forward: bool) -> Position {
+        let buffer = self.buffer();
+        match self.view.hidden_range(at.line) {
+            Some((_, end)) if forward && end < buffer.line_count() => Position::new(end + 1, 1),
+            Some((start, _)) => Position::new(start - 1, buffer.line_max_column(start - 1)),
+            None => at,
+        }
+    }
+
     /// `count` rows up or down, as [`vertical`] does for lines, and whether the cursor shows at
     /// the end of its row. Follows `MoveOperations.up` and `down`, which move in rows.
     pub(crate) fn vertical_rows(
@@ -136,7 +147,7 @@ impl Editor {
         to_edge: bool,
     ) -> (Position, isize, bool) {
         let (buffer, tab_size) = (self.buffer(), self.tab_size());
-        if !self.wrapping() {
+        if !self.wrapping() && !self.view.has_hidden() {
             let (to, leftover) = vertical(buffer, tab_size, from, leftover, down, count, to_edge);
             return (to, leftover, false);
         }
```

`crates/editor/src/options.rs`:

```diff
diff --git a/crates/editor/src/options.rs b/crates/editor/src/options.rs
index 7490642..4c65fbc 100644
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -68,6 +68,24 @@ pub struct EditorOptions {
     pub wrapping_indent: WrappingIndent,
     /// `editor.find.*`.
     pub find: FindOptions,
+    /// `editor.folding`.
+    pub folding: bool,
+    /// `editor.foldingStrategy`.
+    pub folding_strategy: FoldingStrategy,
+    /// `editor.foldingHighlight`: a background behind folded lines.
+    pub folding_highlight: bool,
+    /// `editor.foldingMaximumRegions`: at most this many ranges fold, from 10 to 65000.
+    pub folding_maximum_regions: usize,
+    /// `editor.foldingImportsByDefault`.
+    pub folding_imports_by_default: bool,
+    /// `editor.showFoldingControls`.
+    pub show_folding_controls: ShowFoldingControls,
+    /// `editor.unfoldOnClickAfterEndOfLine`.
+    pub unfold_on_click_after_end_of_line: bool,
+    /// `editor.guides.indentation`.
+    pub indent_guides: bool,
+    /// `editor.guides.highlightActiveIndentation`.
+    pub highlight_active_indentation: HighlightActiveIndentation,
 }
 
 impl Default for EditorOptions {
@@ -89,10 +107,46 @@ impl Default for EditorOptions {
             word_wrap_column: 80,
             wrapping_indent: WrappingIndent::Same,
             find: FindOptions::default(),
+            folding: true,
+            folding_strategy: FoldingStrategy::Auto,
+            folding_highlight: true,
+            folding_maximum_regions: 5000,
+            folding_imports_by_default: false,
+            show_folding_controls: ShowFoldingControls::Mouseover,
+            unfold_on_click_after_end_of_line: false,
+            indent_guides: true,
+            highlight_active_indentation: HighlightActiveIndentation::On,
         }
     }
 }
 
+/// `editor.foldingStrategy`: where the foldable ranges come from.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum FoldingStrategy {
+    /// The syntax tree, where the language has a grammar, else the indentation.
+    Auto,
+    Indentation,
+}
+
+/// `editor.showFoldingControls`: when the gutter shows the folding controls.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ShowFoldingControls {
+    Always,
+    /// Never, and the gutter is narrower.
+    Never,
+    /// Folded ranges always, the others while the mouse is over the gutter.
+    Mouseover,
+}
+
+/// `editor.guides.highlightActiveIndentation`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum HighlightActiveIndentation {
+    Off,
+    On,
+    /// Also where bracket pair guides are highlighted (P17).
+    Always,
+}
+
 /// `editor.wordWrap`: where long lines wrap.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum WordWrap {
```

`crates/editor/src/view_lines.rs`:

```diff
diff --git a/crates/editor/src/view_lines.rs b/crates/editor/src/view_lines.rs
index 851268d..cd10f7d 100644
--- a/crates/editor/src/view_lines.rs
+++ b/crates/editor/src/view_lines.rs
@@ -1,6 +1,7 @@
 //! The rows that lines are drawn in. Follows `ViewModelLinesFromProjectedModel` in VS Code
 //! 1.150.0's `src/vs/editor/common/viewModel/viewModelLines.ts` and `ModelLineProjectionData` in
-//! `src/vs/editor/common/modelLineProjectionData.ts`. Without word wrap a line is one row.
+//! `src/vs/editor/common/modelLineProjectionData.ts`. Without word wrap a line is one row. The
+//! lines of a folded range are hidden: they have no rows (`setHiddenAreas`).
 
 use buffer::{AppliedEdit, Position, Range, TextBuffer};
 
@@ -70,6 +71,28 @@ pub(crate) struct ViewLines {
     breaks: Vec<Option<LineBreaks>>,
     /// The rows before each line, and the number of rows at the end. Empty without wrapping.
     starts: Vec<usize>,
+    /// The lines without rows, in order and apart.
+    hidden: Vec<Hidden>,
+}
+
+/// Lines without rows: `start..=end`, after `before` lines that are hidden too.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+struct Hidden {
+    start: usize,
+    end: usize,
+    before: usize,
+}
+
+impl Hidden {
+    /// The row of the line above, the first line shown before it.
+    fn row_above(&self) -> usize {
+        self.start - 1 - self.before
+    }
+
+    /// How many lines are hidden up to its end.
+    fn through(&self) -> usize {
+        self.before + self.end - self.start + 1
+    }
 }
 
 /// Whether VS Code would wrap this text at all.
@@ -125,13 +148,79 @@ impl ViewLines {
         }
         self.starts.reserve(self.breaks.len() + 1);
         let mut rows = 0;
-        for breaks in &self.breaks {
+        let mut hidden = self.hidden.iter().peekable();
+        for (index, breaks) in self.breaks.iter().enumerate() {
+            let line = index + 1;
             self.starts.push(rows);
+            while hidden.next_if(|range| range.end < line).is_some() {}
+            if hidden.peek().is_some_and(|range| range.start <= line) {
+                continue;
+            }
             rows += breaks.as_ref().map_or(1, |breaks| breaks.offsets.len());
         }
         self.starts.push(rows);
     }
 
+    /// Hides these lines, given as ranges from the first to the last line, in order and apart, and
+    /// shows all others. Returns whether anything changed.
+    pub(crate) fn set_hidden(&mut self, ranges: &[(usize, usize)]) -> bool {
+        let mut before = 0;
+        let hidden: Vec<Hidden> = ranges
+            .iter()
+            .map(|&(start, end)| {
+                let range = Hidden { start, end, before };
+                before = range.through();
+                range
+            })
+            .collect();
+        if hidden == self.hidden {
+            return false;
+        }
+        self.hidden = hidden;
+        self.count();
+        true
+    }
+
+    /// The hidden lines, as ranges from the first to the last line.
+    pub(crate) fn hidden_ranges(&self) -> Vec<(usize, usize)> {
+        self.hidden
+            .iter()
+            .map(|range| (range.start, range.end))
+            .collect()
+    }
+
+    /// Whether any line is hidden.
+    pub(crate) fn has_hidden(&self) -> bool {
+        !self.hidden.is_empty()
+    }
+
+    /// The range of hidden lines that `line` is in, from the first to the last line.
+    pub(crate) fn hidden_range(&self, line: usize) -> Option<(usize, usize)> {
+        let index = self.hidden.partition_point(|range| range.end < line);
+        self.hidden
+            .get(index)
+            .filter(|range| range.start <= line)
+            .map(|range| (range.start, range.end))
+    }
+
+    /// The last line with rows at or before `line`. The first line is never hidden.
+    fn shown_at_or_before(&self, line: usize) -> usize {
+        self.hidden_range(line).map_or(line, |(start, _)| start - 1)
+    }
+
+    /// How many lines before `line` are hidden.
+    fn hidden_lines_before(&self, line: usize) -> usize {
+        let index = self.hidden.partition_point(|range| range.start < line);
+        index.checked_sub(1).map_or(0, |last| {
+            let range = self.hidden[last];
+            range.before + range.end.min(line - 1) - range.start + 1
+        })
+    }
+
+    fn hidden_line_count(&self) -> usize {
+        self.hidden.last().map_or(0, Hidden::through)
+    }
+
     /// Follows edits: wraps the lines they changed again.
     pub(crate) fn text_changed(&mut self, buffer: &TextBuffer, edits: &[AppliedEdit]) {
         let Some(options) = self.options.clone() else {
@@ -165,29 +254,42 @@ impl ViewLines {
     }
 
     pub(crate) fn row_count(&self, buffer: &TextBuffer) -> usize {
-        self.starts.last().copied().unwrap_or(buffer.line_count())
+        self.starts
+            .last()
+            .copied()
+            .unwrap_or_else(|| buffer.line_count() - self.hidden_line_count())
     }
 
     fn breaks(&self, line: usize) -> Option<&LineBreaks> {
         self.breaks.get(line - 1).and_then(Option::as_ref)
     }
 
-    /// The first row of a line.
+    /// The first row of a line. A hidden line has the row after the lines before it.
     pub(crate) fn first_row(&self, line: usize) -> usize {
-        self.starts.get(line - 1).map_or(line, |rows| rows + 1)
+        match self.starts.get(line - 1) {
+            Some(rows) => rows + 1,
+            None => line - self.hidden_lines_before(line),
+        }
     }
 
-    /// The rows of a line.
+    /// The rows of a line: none when it is hidden.
     pub(crate) fn rows_of(&self, line: usize) -> usize {
+        if self.hidden_range(line).is_some() {
+            return 0;
+        }
         self.breaks(line).map_or(1, |breaks| breaks.offsets.len())
     }
 
     pub(crate) fn row(&self, buffer: &TextBuffer, row: usize) -> ViewRow {
         let row = row.clamp(1, self.row_count(buffer));
-        let line = if self.starts.is_empty() {
-            row
-        } else {
+        let line = if !self.starts.is_empty() {
             self.starts.partition_point(|&before| before < row)
+        } else {
+            // The ranges hidden before the line of this row.
+            let ranges = self.hidden.partition_point(|range| range.row_above() < row);
+            row + ranges
+                .checked_sub(1)
+                .map_or(0, |last| self.hidden[last].through())
         };
         self.row_of_line(buffer, line, row - self.first_row(line))
     }
@@ -230,6 +332,14 @@ impl ViewLines {
         at: Position,
         affinity: Affinity,
     ) -> ViewPosition {
+        // A hidden place shows at the end of the line above, as in VS Code's
+        // `convertModelPositionToViewPosition`.
+        let shown = self.shown_at_or_before(at.line);
+        let at = if shown == at.line {
+            at
+        } else {
+            Position::new(shown, buffer.line_max_column(shown))
+        };
         let row = self.row_at(buffer, at, affinity);
         ViewPosition {
             row: self.first_row(at.line) + row.index,
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index b9b339e..bcdb8dc 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -4,7 +4,8 @@
 
 use buffer::Eol;
 use editor::{
-    AutoFindInSelection, EditorOptions, LineNumbers, SeedSearchString, WordWrap, WrappingIndent,
+    AutoFindInSelection, EditorOptions, FoldingStrategy, HighlightActiveIndentation, LineNumbers,
+    SeedSearchString, ShowFoldingControls, WordWrap, WrappingIndent,
 };
 use serde_json::{Map, Value};
 
@@ -244,6 +245,49 @@ impl Settings {
             }
             "editor.find.loop" => set(&mut editor.find.loop_search, flag(value)),
             "editor.find.closeOnResult" => set(&mut editor.find.close_on_result, flag(value)),
+            "editor.folding" => set(&mut editor.folding, flag(value)),
+            "editor.foldingStrategy" => {
+                let strategy = match value.as_str() {
+                    Some("auto") => Some(FoldingStrategy::Auto),
+                    Some("indentation") => Some(FoldingStrategy::Indentation),
+                    _ => None,
+                };
+                set(&mut editor.folding_strategy, strategy);
+            }
+            "editor.foldingHighlight" => set(&mut editor.folding_highlight, flag(value)),
+            "editor.foldingMaximumRegions" => set(
+                &mut editor.folding_maximum_regions,
+                number(value).map(|limit| limit.clamp(10.0, 65000.0) as usize),
+            ),
+            "editor.foldingImportsByDefault" => {
+                set(&mut editor.folding_imports_by_default, flag(value));
+            }
+            "editor.showFoldingControls" => {
+                let controls = match value.as_str() {
+                    Some("always") => Some(ShowFoldingControls::Always),
+                    Some("never") => Some(ShowFoldingControls::Never),
+                    Some("mouseover") => Some(ShowFoldingControls::Mouseover),
+                    _ => None,
+                };
+                set(&mut editor.show_folding_controls, controls);
+            }
+            "editor.unfoldOnClickAfterEndOfLine" => {
+                set(&mut editor.unfold_on_click_after_end_of_line, flag(value));
+            }
+            "editor.guides.indentation" => set(&mut editor.indent_guides, flag(value)),
+            "editor.guides.highlightActiveIndentation" => {
+                let highlight = match value.as_str() {
+                    Some("always") => Some(HighlightActiveIndentation::Always),
+                    _ => flag(value).map(|on| {
+                        if on {
+                            HighlightActiveIndentation::On
+                        } else {
+                            HighlightActiveIndentation::Off
+                        }
+                    }),
+                };
+                set(&mut editor.highlight_active_indentation, highlight);
+            }
             _ => {}
         }
     }
@@ -333,6 +377,15 @@ mod tests {
             "editor.find.autoFindInSelection": "multiline",
             "editor.find.loop": false,
             "editor.find.closeOnResult": true,
+            "editor.folding": false,
+            "editor.foldingStrategy": "indentation",
+            "editor.foldingHighlight": false,
+            "editor.foldingMaximumRegions": 1,
+            "editor.foldingImportsByDefault": true,
+            "editor.showFoldingControls": "always",
+            "editor.unfoldOnClickAfterEndOfLine": true,
+            "editor.guides.indentation": false,
+            "editor.guides.highlightActiveIndentation": "always",
             "files.eol": "\n",
             "files.autoSave": "afterDelay",
             "files.autoSaveDelay": 500,
@@ -370,6 +423,16 @@ mod tests {
                     loop_search: false,
                     close_on_result: true,
                 },
+                folding: false,
+                folding_strategy: FoldingStrategy::Indentation,
+                folding_highlight: false,
+                // At least 10.
+                folding_maximum_regions: 10,
+                folding_imports_by_default: true,
+                show_folding_controls: ShowFoldingControls::Always,
+                unfold_on_click_after_end_of_line: true,
+                indent_guides: false,
+                highlight_active_indentation: HighlightActiveIndentation::Always,
             },
             eol: Eol::Lf,
             files: FileOptions {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor; cargo test -p settings`
Expect: all pass: 25 in `indent_folds.rs`, 7 in `fold_ranges.rs`, 2 in `fold_limits.rs`, 33 in `folding.rs`, and the earlier ones, motion and wrapping among them, unchanged.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings
git commit -m "feat(editor): fold by syntax or indentation, with VS Code's commands"
```

---

### Task 3: Indent guides and the active guide

**Files:**
- Create: `crates/editor/src/indent_guides.rs`
- Modify: `crates/editor/src/lib.rs`
- Test: `crates/editor/tests/indent_guides.rs`

**Interfaces:**
- Consumes: Task 2's hidden lines (`Editor::view_row` skips them) and `EditorOptions::indent_guides`, `highlight_active_indentation`.
- Produces, from `editor`:
  - `line_indent_guides(&TextBuffer, lines: Range<usize>, tab_size, indent_size) -> Vec<usize>`: guides per line, as `getLinesIndentGuides`
  - `ActiveIndentGuide { start, end, indent }`; `active_indent_guide(&TextBuffer, line, min, max, tab_size, indent_size) -> ActiveIndentGuide`, as `getActiveIndentGuide`
  - On `Editor`: `indent_guides(lines) -> Vec<usize>` (zeros when guides are off), `row_indent_guides(rows: Range<usize>) -> Vec<usize>` (rows from 1), `active_indent_guide(lines) -> Option<ActiveIndentGuide>`

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/indent_guides.rs` (new):

```rust
//! VS Code 1.150.0's `TextModel.getLineIndentGuide` suite in
//! `src/vs/editor/test/common/model/textModelWithTokens.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation): the guides of each line, and the active guide on each line.

use buffer::{Eol, TextBuffer};
use editor::{ActiveIndentGuide, active_indent_guide, line_indent_guides};

/// Per line: its guides, the start, end and level of the active guide there, and its text.
type Line<'a> = (usize, usize, usize, usize, &'a str);

/// With VS Code's test model, whose tabs are 4 wide.
#[track_caller]
fn assert_indent_guides(lines: &[Line], indent_size: usize) {
    let text: Vec<&str> = lines.iter().map(|line| line.4).collect();
    let buffer = TextBuffer::new(&text.join("\n"), Eol::Lf);
    let count = buffer.line_count();
    let guides = line_indent_guides(&buffer, 1..count + 1, 4, indent_size);
    let actual: Vec<Line> = (1..=count)
        .map(|line| {
            let active = active_indent_guide(&buffer, line, 1, count, 4, indent_size);
            (
                guides[line - 1],
                active.start,
                active.end,
                active.indent,
                text[line - 1],
            )
        })
        .collect();
    assert_eq!(actual, lines);
}

#[test]
fn getlineindentguide_one_level_2() {
    // getLineIndentGuide one level 2
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, "  A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_two_levels() {
    // getLineIndentGuide two levels
    assert_indent_guides(
        &[
            (0, 2, 5, 1, "A"),
            (1, 2, 5, 1, "  A"),
            (1, 4, 5, 2, "  A"),
            (2, 4, 5, 2, "    A"),
            (2, 4, 5, 2, "    A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_three_levels() {
    // getLineIndentGuide three levels
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 3, 4, 2, "  A"),
            (2, 4, 4, 3, "    A"),
            (3, 4, 4, 3, "      A"),
            (0, 5, 5, 0, "A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_decreasing_indent() {
    // getLineIndentGuide decreasing indent
    assert_indent_guides(
        &[
            (2, 1, 1, 2, "    A"),
            (1, 1, 1, 2, "  A"),
            (0, 1, 2, 1, "A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_java() {
    // getLineIndentGuide Java
    assert_indent_guides(
        &[
            (0, 2, 9, 1, "class A {"),
            (1, 3, 4, 2, "  void foo() {"),
            (2, 3, 4, 2, "    console.log(1);"),
            (2, 3, 4, 2, "    console.log(2);"),
            (1, 3, 4, 2, "  }"),
            (1, 2, 9, 1, ""),
            (1, 8, 8, 2, "  void bar() {"),
            (2, 8, 8, 2, "    console.log(3);"),
            (1, 8, 8, 2, "  }"),
            (0, 2, 9, 1, "}"),
            (0, 12, 12, 1, "interface B {"),
            (1, 12, 12, 1, "  void bar();"),
            (0, 12, 12, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_javadoc() {
    // getLineIndentGuide Javadoc
    assert_indent_guides(
        &[
            (0, 2, 3, 1, "/**"),
            (1, 2, 3, 1, " * Comment"),
            (1, 2, 3, 1, " */"),
            (0, 5, 6, 1, "class A {"),
            (1, 5, 6, 1, "  void foo() {"),
            (1, 5, 6, 1, "  }"),
            (0, 5, 6, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_whitespace() {
    // getLineIndentGuide Whitespace
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "class A {"),
            (1, 2, 7, 1, ""),
            (1, 4, 5, 2, "  void foo() {"),
            (2, 4, 5, 2, "    "),
            (2, 4, 5, 2, "    return 1;"),
            (1, 4, 5, 2, "  }"),
            (1, 2, 7, 1, "      "),
            (0, 2, 7, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_tabs() {
    // getLineIndentGuide Tabs
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "class A {"),
            (1, 2, 7, 1, "\t\t"),
            (1, 4, 5, 2, "\tvoid foo() {"),
            (2, 4, 5, 2, "\t \t//hello"),
            (2, 4, 5, 2, "\t    return 2;"),
            (1, 4, 5, 2, "  \t}"),
            (1, 2, 7, 1, "      "),
            (0, 2, 7, 1, "}"),
        ],
        4,
    );
}

#[test]
fn getlineindentguide_checker_ts() {
    // getLineIndentGuide checker.ts
    assert_indent_guides(
        &[
            (0, 1, 1, 0, "/// <reference path=\"binder.ts\"/>"),
            (0, 2, 2, 0, ""),
            (0, 3, 3, 0, "/* @internal */"),
            (0, 5, 16, 1, "namespace ts {"),
            (1, 5, 16, 1, "    let nextSymbolId = 1;"),
            (1, 5, 16, 1, "    let nextNodeId = 1;"),
            (1, 5, 16, 1, "    let nextMergeId = 1;"),
            (1, 5, 16, 1, "    let nextFlowId = 1;"),
            (1, 5, 16, 1, ""),
            (
                1,
                11,
                15,
                2,
                "    export function getNodeId(node: Node): number {",
            ),
            (2, 12, 13, 3, "        if (!node.id) {"),
            (3, 12, 13, 3, "            node.id = nextNodeId;"),
            (3, 12, 13, 3, "            nextNodeId++;"),
            (2, 12, 13, 3, "        }"),
            (2, 11, 15, 2, "        return node.id;"),
            (1, 11, 15, 2, "    }"),
            (0, 5, 16, 1, "}"),
        ],
        4,
    );
}

#[test]
fn issue_8425_missing_indentation_lines_for_first_level_indentation() {
    // issue #8425 - Missing indentation lines for first level indentation
    assert_indent_guides(
        &[
            (1, 2, 3, 2, "\tindent1"),
            (2, 2, 3, 2, "\t\tindent2"),
            (2, 2, 3, 2, "\t\tindent2"),
            (1, 2, 3, 2, "\tindent1"),
        ],
        4,
    );
}

#[test]
fn issue_8952_indentation_guide_lines_going_through_text_on_yml_file() {
    // issue #8952 - Indentation guide lines going through text on .yml file
    assert_indent_guides(
        &[
            (0, 2, 5, 1, "properties:"),
            (1, 3, 5, 2, "    emailAddress:"),
            (2, 3, 5, 2, "        - bla"),
            (2, 5, 5, 3, "        - length:"),
            (3, 5, 5, 3, "            max: 255"),
            (0, 6, 6, 0, "getters:"),
        ],
        4,
    );
}

#[test]
fn issue_11892_indent_guides_look_funny() {
    // issue #11892 - Indent guides look funny
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "function test(base) {"),
            (1, 3, 6, 2, "\tswitch (base) {"),
            (2, 4, 4, 3, "\t\tcase 1:"),
            (3, 4, 4, 3, "\t\t\treturn 1;"),
            (2, 6, 6, 3, "\t\tcase 2:"),
            (3, 6, 6, 3, "\t\t\treturn 2;"),
            (1, 2, 7, 1, "\t}"),
            (0, 2, 7, 1, "}"),
        ],
        4,
    );
}

#[test]
fn issue_12398_problem_in_indent_guidelines() {
    // issue #12398 - Problem in indent guidelines
    assert_indent_guides(
        &[
            (2, 2, 2, 3, "\t\t.bla"),
            (3, 2, 2, 3, "\t\t\tlabel(for)"),
            (0, 3, 3, 0, "include script"),
        ],
        4,
    );
}

#[test]
fn tweaks_no_active() {
    // tweaks - no active
    assert_indent_guides(&[(0, 1, 1, 0, "A"), (0, 2, 2, 0, "A")], 2);
}

#[test]
fn tweaks_inside_scope() {
    // tweaks - inside scope
    assert_indent_guides(&[(0, 2, 2, 1, "A"), (1, 2, 2, 1, "  A")], 2);
}

#[test]
fn tweaks_scope_start() {
    // tweaks - scope start
    assert_indent_guides(
        &[(0, 2, 2, 1, "A"), (1, 2, 2, 1, "  A"), (0, 2, 2, 1, "A")],
        2,
    );
}

#[test]
fn tweaks_empty_line() {
    // tweaks - empty line
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, ""),
            (1, 2, 4, 1, "  A"),
            (0, 2, 4, 1, "A"),
        ],
        2,
    );
}

#[test]
fn issue_49173() {
    // issue #49173
    let buffer = TextBuffer::new(
        &[
            "class A {",
            "\tpublic m1(): void {",
            "\t}",
            "\tpublic m2(): void {",
            "\t}",
            "\tpublic m3(): void {",
            "\t}",
            "\tpublic m4(): void {",
            "\t}",
            "\tpublic m5(): void {",
            "\t}",
            "}",
        ]
        .join("\n"),
        Eol::Lf,
    );
    let actual = active_indent_guide(&buffer, 2, 4, 9, 4, 4);
    assert_eq!(
        actual,
        ActiveIndentGuide {
            start: 2,
            end: 9,
            indent: 1
        }
    );
}

mod rows {
    use buffer::{Eol, TextBuffer};
    use editor::{Editor, EditorOptions, WrapOptions, WrappingIndent};

    fn wrapped(lines: &[&str], indent: WrappingIndent) -> Editor {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..EditorOptions::default()
        };
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        let mut wrap = WrapOptions::new(10);
        wrap.indent = indent;
        editor.set_wrap(Some(wrap));
        editor
    }

    const TEXT: &[&str] = &["a {", "  bbbb cccc dddd", "}"];

    /// `getViewLinesIndentGuides`: rows a line wraps to that start at the left edge show no
    /// guides.
    #[test]
    fn wrapped_rows_at_the_left_edge_block_the_guides() {
        let editor = wrapped(TEXT, WrappingIndent::None);
        let rows = editor.view_row_count();
        assert!(rows > 3, "the second line wraps");
        let mut expected = vec![0; rows];
        expected[1] = 1;
        assert_eq!(editor.row_indent_guides(1..rows + 1), expected);
    }

    #[test]
    fn wrapped_rows_with_an_indent_show_the_guides() {
        let editor = wrapped(TEXT, WrappingIndent::Same);
        let rows = editor.view_row_count();
        assert!(rows > 3, "the second line wraps");
        let mut expected = vec![1; rows];
        expected[0] = 0;
        expected[rows - 1] = 0;
        assert_eq!(editor.row_indent_guides(1..rows + 1), expected);
    }

    #[test]
    fn rows_after_folded_lines_show_their_own_guides() {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..EditorOptions::default()
        };
        let lines = ["a {", "  b {", "    c", "  }", "  d", "}"];
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        editor.refresh_folds();
        editor.toggle_folds_at(&[2]);
        assert_eq!(editor.hidden_ranges(), [(3, 3)]);
        assert_eq!(editor.view_row_count(), 5);
        assert_eq!(editor.row_indent_guides(1..6), [0, 1, 1, 1, 0]);
    }
}

mod settings {
    use buffer::{Eol, Position, Selection, TextBuffer};
    use editor::{ActiveIndentGuide, Editor, EditorOptions, HighlightActiveIndentation};

    fn open(options: EditorOptions) -> Editor {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..options
        };
        let lines = ["a {", "  b", "  c", "}"];
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        let at = Position::new(3, 1);
        editor.set_selections(&[Selection::new(at, at)]);
        editor
    }

    #[test]
    fn the_active_guide_is_at_the_primary_cursor() {
        let editor = open(EditorOptions::default());
        let guide = ActiveIndentGuide {
            start: 2,
            end: 3,
            indent: 1,
        };
        assert_eq!(editor.active_indent_guide(1..5), Some(guide));
    }

    #[test]
    fn settings_turn_the_guides_off() {
        let editor = open(EditorOptions {
            highlight_active_indentation: HighlightActiveIndentation::Off,
            ..EditorOptions::default()
        });
        assert_eq!(editor.active_indent_guide(1..5), None);
        assert_eq!(editor.indent_guides(1..5), [0, 1, 1, 0]);

        let editor = open(EditorOptions {
            indent_guides: false,
            ..EditorOptions::default()
        });
        assert_eq!(editor.active_indent_guide(1..5), None);
        assert_eq!(editor.indent_guides(1..5), [0, 0, 0, 0]);
    }
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test indent_guides`
Expect: does not compile, "unresolved imports `editor::line_indent_guides`, `editor::active_indent_guide`, `editor::ActiveIndentGuide`".

- [ ] **Step 3: Implement**

`crates/editor/src/indent_guides.rs` (new):

```rust
//! Indent guides: how many guides each line shows, and which guide is active around the cursor.
//! Follows `getLinesIndentGuides` and `getActiveIndentGuide` in VS Code 1.150.0's
//! `src/vs/editor/common/model/guidesTextModelPart.ts` (MIT, Copyright (c) Microsoft
//! Corporation).

use std::ops::Range;

use buffer::TextBuffer;

use crate::Editor;
use crate::indent_folds::indent_level;

/// The guide at the cursor: `indent` guides deep, from line `start` to `end`. An `indent` of 0
/// shows no guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveIndentGuide {
    pub start: usize,
    pub end: usize,
    pub indent: usize,
}

/// Reads the indentation of lines, for the guides.
struct Indents<'a> {
    buffer: &'a TextBuffer,
    tab_size: usize,
    indent_size: usize,
    /// Python-like languages, where a block ends at the line that is indented less. None of ours.
    off_side: bool,
}

/// Where the nearest line with content is, and how far it is indented. `None` before it is
/// looked for (VS Code's -2), `Some(None)` when there is none (-1).
type Content = Option<Option<(usize, usize)>>;

impl Indents<'_> {
    /// `_computeIndentLevel`: of the line at `index`, from 0.
    fn indent(&self, index: usize) -> Option<usize> {
        indent_level(&self.buffer.line(index + 1), self.tab_size)
    }

    fn levels(&self, indent: usize) -> usize {
        indent.div_ceil(self.indent_size)
    }

    fn above(&self, line: usize) -> Option<(usize, usize)> {
        (0..line.saturating_sub(1))
            .rev()
            .find_map(|index| self.indent(index).map(|indent| (index, indent)))
    }

    fn below(&self, line: usize) -> Option<(usize, usize)> {
        (line..self.buffer.line_count())
            .find_map(|index| self.indent(index).map(|indent| (index, indent)))
    }

    /// `_getIndentLevelForWhitespaceLine`
    fn whitespace_level(&self, above: Option<usize>, below: Option<usize>) -> usize {
        let (Some(above), Some(below)) = (above, below) else {
            // At the top or bottom of the file.
            return 0;
        };
        if above < below {
            // Inside the region above.
            1 + above / self.indent_size
        } else if above == below || self.off_side {
            // Between two regions, or at the level of the region below.
            self.levels(below)
        } else {
            // Inside the region that ends below.
            1 + below / self.indent_size
        }
    }
}

fn indent_of(content: Content) -> Option<usize> {
    content.flatten().map(|(_, indent)| indent)
}

/// `getLinesIndentGuides`: how many guides each of `lines` (from 1, the end not included) shows.
/// A line of only whitespace shows those of the lines around it.
pub fn line_indent_guides(
    buffer: &TextBuffer,
    lines: Range<usize>,
    tab_size: usize,
    indent_size: usize,
) -> Vec<usize> {
    let indents = Indents {
        buffer,
        tab_size: tab_size.max(1),
        indent_size: indent_size.max(1),
        off_side: false,
    };
    let mut above: Content = None;
    let mut below: Content = None;
    let mut result = Vec::with_capacity(lines.len());
    for (line, text) in lines.clone().zip(buffer.lines_from(lines.start)) {
        if let Some(indent) = indent_level(&text, indents.tab_size) {
            above = Some(Some((line - 1, indent)));
            result.push(indents.levels(indent));
            continue;
        }
        if above.is_none() {
            above = Some(indents.above(line));
        }
        let stale = match below {
            None => true,
            Some(Some((index, _))) => index < line - 1,
            Some(None) => false,
        };
        if stale {
            below = Some(indents.below(line));
        }
        result.push(indents.whitespace_level(indent_of(above), indent_of(below)));
    }
    result
}

/// `getActiveIndentGuide`: the guide that the cursor on `line` is in, looked for within `min` to
/// `max`: the deepest level of the line, from where it starts to where it ends. On the first line
/// of a block, the guide of the block; on its last, the same.
pub fn active_indent_guide(
    buffer: &TextBuffer,
    line: usize,
    min: usize,
    max: usize,
    tab_size: usize,
    indent_size: usize,
) -> ActiveIndentGuide {
    let indents = Indents {
        buffer,
        tab_size: tab_size.max(1),
        indent_size: indent_size.max(1),
        off_side: false,
    };
    let line_count = buffer.line_count();
    let (mut up_above, mut up_below): (Content, Content) = (None, None);
    let (mut down_above, mut down_below): (Content, Content) = (None, None);
    let (mut go_up, mut go_down) = (true, true);
    let (mut start, mut end, mut indent) = (0, 0, 0);
    let mut initial = 0;
    for distance in 0usize.. {
        if !(go_up || go_down) {
            break;
        }
        let up = line.checked_sub(distance).filter(|&up| up >= 1);
        let down = line + distance;
        if distance > 1 && up.is_none_or(|up| up < min) {
            go_up = false;
        }
        if distance > 1 && (down > line_count || down > max) {
            go_down = false;
        }
        if distance > 50_000 {
            // Stop looking.
            go_up = false;
            go_down = false;
        }

        let mut up_level = None;
        if let Some(up) = up.filter(|_| go_up) {
            if let Some(current) = indents.indent(up - 1) {
                up_below = Some(Some((up - 1, current)));
                up_level = Some(indents.levels(current));
            } else {
                // `up_resolveIndents`
                let stale = match up_above {
                    None => true,
                    Some(Some((index, _))) => index > up - 1,
                    Some(None) => false,
                };
                if stale {
                    up_above = Some(indents.above(up));
                }
                if up_below.is_none() {
                    up_below = Some(indents.below(up));
                }
                up_level = Some(indents.whitespace_level(indent_of(up_above), indent_of(up_below)));
            }
        }

        let mut down_level = None;
        if go_down && down <= line_count {
            if let Some(current) = indents.indent(down - 1) {
                down_above = Some(Some((down - 1, current)));
                down_level = Some(indents.levels(current));
            } else {
                // `down_resolveIndents`
                if down_above.is_none() {
                    down_above = Some(indents.above(down));
                }
                let stale = match down_below {
                    None => true,
                    Some(Some((index, _))) => index < down - 1,
                    Some(None) => false,
                };
                if stale {
                    down_below = Some(indents.below(down));
                }
                down_level =
                    Some(indents.whitespace_level(indent_of(down_above), indent_of(down_below)));
            }
        }

        if distance == 0 {
            initial = up_level.unwrap_or(0);
            continue;
        }

        if distance == 1 {
            if down <= line_count && down_level == Some(initial + 1) {
                // The start of a block: the guide of the block, not of the one around it.
                go_up = false;
                (start, end) = (down, down);
                indent = initial + 1;
                continue;
            }
            if let Some(up) = up
                && up_level.is_some_and(|level| level == initial + 1)
            {
                // The end of a block, as above.
                go_down = false;
                (start, end) = (up, up);
                indent = initial + 1;
                continue;
            }
            (start, end) = (line, line);
            indent = initial;
            if indent == 0 {
                return ActiveIndentGuide { start, end, indent };
            }
        }

        if go_up {
            match (up, up_level) {
                (Some(up), Some(level)) if level >= indent => start = up,
                _ => go_up = false,
            }
        }
        if go_down {
            match down_level {
                Some(level) if level >= indent => end = down,
                _ => go_down = false,
            }
        }
    }
    ActiveIndentGuide { start, end, indent }
}

impl Editor {
    /// How many indent guides each of `lines` (from 1, the end not included) shows, or none with
    /// `editor.guides.indentation` off.
    pub fn indent_guides(&self, lines: Range<usize>) -> Vec<usize> {
        if !self.options().indent_guides {
            return vec![0; lines.len()];
        }
        line_indent_guides(self.buffer(), lines, self.tab_size(), self.indent_size())
    }

    /// How many guides each of `rows` (from 1, the end not included) shows: those of its line,
    /// and none on the rows a long line wraps to when they start at the left edge, as VS Code's
    /// `getViewLinesIndentGuides` blocks them. Hidden lines are not read.
    pub fn row_indent_guides(&self, rows: Range<usize>) -> Vec<usize> {
        let rows: Vec<crate::ViewRow> = rows.map(|row| self.view_row(row)).collect();
        // The lines of the rows, in runs of lines one after the other.
        let mut guides: Vec<(usize, usize)> = Vec::new();
        let mut run: Option<Range<usize>> = None;
        let mut flush = |run: &mut Option<Range<usize>>| {
            if let Some(lines) = run.take() {
                let levels = self.indent_guides(lines.clone());
                guides.extend(lines.zip(levels));
            }
        };
        for row in &rows {
            match &mut run {
                Some(lines) if lines.end == row.line => lines.end += 1,
                Some(lines) if lines.end > row.line => {}
                _ => {
                    flush(&mut run);
                    run = Some(row.line..row.line + 1);
                }
            }
        }
        flush(&mut run);
        rows.iter()
            .map(|row| {
                if row.index > 0 && row.indent == 0 {
                    return 0;
                }
                let at = guides.partition_point(|&(line, _)| line < row.line);
                guides.get(at).map_or(0, |&(_, levels)| levels)
            })
            .collect()
    }

    /// The guide at the primary cursor, looked for within `lines` (from 1, the end not
    /// included), such as those in view. `None` when it is not highlighted.
    pub fn active_indent_guide(&self, lines: Range<usize>) -> Option<ActiveIndentGuide> {
        let options = self.options();
        if !options.indent_guides
            || options.highlight_active_indentation == crate::HighlightActiveIndentation::Off
        {
            return None;
        }
        let line = self.primary().head.line;
        let guide = active_indent_guide(
            self.buffer(),
            line,
            lines.start.max(1),
            lines.end.saturating_sub(1).max(1),
            self.tab_size(),
            self.indent_size(),
        );
        (guide.indent > 0).then_some(guide)
    }
}
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 77da147..fc54c79 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -16,6 +16,7 @@ mod guess;
 mod highlighting;
 mod indent;
 mod indent_folds;
+mod indent_guides;
 mod layout;
 mod motion;
 mod multi_cursor;
@@ -44,6 +45,7 @@ pub use find::{
 pub use fold_ranges::{FoldKind, FoldRange, FoldRegions, FoldSource, RawFold, sanitize_ranges};
 pub use folding::{FoldJob, FoundFolds};
 pub use indent_folds::{FoldMarkers, indent_ranges};
+pub use indent_guides::{ActiveIndentGuide, active_indent_guide, line_indent_guides};
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
 pub use options::{
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor --test indent_guides`
Expect: 23 pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor
git commit -m "feat(editor): indent guides and the active guide, per row"
```

---

### Task 4: Folding and indent guides in the window

**Files:**
- Create: `crates/ui/src/editor_folding.rs`
- Modify: `crates/editor/src/editor.rs`, `crates/editor/src/layout.rs`, `crates/settings/src/default_keybindings.json`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editor_view.rs`, `crates/ui/src/lib.rs`
- Test: `crates/theme/tests/themes.rs`, `crates/ui/src/editor_folding.rs`

**Interfaces:**
- Consumes: Task 2's `Editor` folding commands, `fold_job`, `folds_found`, `folds_stale`, `fold_range_at`, `click_fold`, `EditorOptions` folding fields; Task 3's `row_indent_guides`, `active_indent_guide`; from P15, `Colors` and `theme`'s `DEFAULTS`.
- Produces:
  - `editor::EditorLayout::decorations_width(folding_controls: bool) -> f32` (26 or 10) and `EditorLayout::FOLDING_WIDTH` (16)
  - `Editor::indent_size()` is public
  - In `ui`: `editor_folding::FOLD_DELAY` (200 ms), `FoldTarget`, `Chevron`, `shows_expanded`, `paint_chevron`; `EditorView::find_folds`, `press_fold`, `release_fold`
  - Palette constants `EDITOR_FOLD_BACKGROUND`, `EDITOR_FOLD_PLACEHOLDER`, `EDITOR_FOLDING_CONTROL`, and `Colors` fields `indent_guide`, `indent_guide_active`, `fold_background`, `fold_placeholder`, `folding_control`
  - The 26 `editor.fold*`, `editor.unfold*`, `editor.toggleFold*`, `editor.goto*Fold`, `editor.createFoldingRangeFromSelection`, `editor.removeManualFoldingRanges` and `editor.toggleImportFold` commands, with VS Code's keys when `editorTextFocus && foldingEnabled`

- [ ] **Step 1: Write the failing tests**

Add `mod editor_folding;` to `crates/ui/src/lib.rs` (its diff in Step 3) so that the tests below are built.

`crates/theme/tests/themes.rs`:

```diff
diff --git a/crates/theme/tests/themes.rs b/crates/theme/tests/themes.rs
index e92210a..32bcde2 100644
--- a/crates/theme/tests/themes.rs
+++ b/crates/theme/tests/themes.rs
@@ -74,6 +74,56 @@ fn colors_a_theme_does_not_set_have_vs_codes_defaults() {
     );
 }
 
+#[test]
+fn guides_and_folding_have_vs_codes_defaults() {
+    // Each id falls back on the one it replaced, and that on the color of whitespace.
+    let chain = [
+        "editorIndentGuide.background1",
+        "editorIndentGuide.background",
+        "editorWhitespace.foreground",
+    ];
+    let active_chain = [
+        "editorIndentGuide.activeBackground1",
+        "editorIndentGuide.activeBackground",
+        "editorWhitespace.foreground",
+    ];
+    for entry in &built_in_themes() {
+        let theme = entry.load().unwrap();
+        for chain in [chain, active_chain] {
+            for pair in chain.windows(2) {
+                if !theme.defines(pair[0]) {
+                    assert_eq!(
+                        theme.color(pair[0]),
+                        theme.color(pair[1]),
+                        "{}",
+                        entry.label
+                    );
+                }
+            }
+        }
+        if !theme.defines("editorWhitespace.foreground") && theme.kind == ThemeKind::Dark {
+            let whitespace = theme.color("editorWhitespace.foreground");
+            assert_eq!(whitespace, Color::parse("#e3e4e229"), "{}", entry.label);
+        }
+    }
+    let theme = built_in("Visual Studio Dark");
+    let selection = theme.color("editor.selectionBackground").unwrap();
+    assert_eq!(
+        theme.color("editor.foldBackground"),
+        Some(selection.transparent(0.3))
+    );
+    assert_eq!(
+        theme.color("editor.foldPlaceholderForeground"),
+        Color::parse("#808080")
+    );
+    assert_eq!(
+        theme.color("editorGutter.foldingControlForeground"),
+        theme.color("icon.foreground")
+    );
+    let high_contrast = built_in("Default High Contrast");
+    assert_eq!(high_contrast.color("editor.foldBackground"), None);
+}
+
 #[test]
 fn old_names_of_the_built_in_themes_still_work() {
     let themes = built_in_themes();
```

`crates/ui/src/editor_folding.rs` (new), its tests; Step 3 puts the code above them:

```rust
#[cfg(test)]
mod tests {
    use editor::{EditorOptions, ShowFoldingControls};
    use gpui::{Entity, MouseDownEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_view::tests::open;

    const TEXT: &str = "a {\n    b\n    c\n}\nd";

    /// The ranges are found a moment after the text is opened or changed.
    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(FOLD_DELAY);
        cx.run_until_parked();
    }

    fn hidden(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(usize, usize)> {
        cx.update(|_, cx| view.read(cx).editor.hidden_ranges())
    }

    fn click(cx: &mut VisualTestContext, at: Point<Pixels>, button: MouseButton) {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_event(MouseDownEvent {
            button,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, button, Modifiers::none());
    }

    /// The chevron of a line: the decorations are 26 px left of the text at 70 px.
    fn chevron(line: usize) -> Point<Pixels> {
        point(px(58.0), px((line - 1) as f32 * 19.0 + 9.0))
    }

    #[gpui::test]
    fn the_ranges_are_found_a_moment_after_a_change(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        let ranges = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| view.read(cx).editor.fold_ranges().len())
        };
        assert_eq!(ranges(cx), 0);
        settle(cx);
        assert_eq!(ranges(cx), 1);
        cx.simulate_keystrokes("ctrl-end enter space space x");
        cx.run_until_parked();
        // Moved with the text, not found again yet.
        assert_eq!(ranges(cx), 1);
        settle(cx);
        assert_eq!(ranges(cx), 2);
    }

    #[gpui::test]
    fn keys_fold_and_unfold(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        settle(cx);
        cx.simulate_keystrokes("ctrl-shift-[");
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        cx.simulate_keystrokes("ctrl-shift-]");
        assert_eq!(hidden(&view, cx), []);
        cx.simulate_keystrokes("ctrl-k ctrl-0");
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        cx.simulate_keystrokes("ctrl-k ctrl-j");
        assert_eq!(hidden(&view, cx), []);
    }

    #[gpui::test]
    fn the_chevron_and_the_dots_fold_and_unfold(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        settle(cx);
        click(cx, chevron(1), MouseButton::Left);
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        // Line 4 is drawn second now, with no chevron.
        click(cx, chevron(2), MouseButton::Left);
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        // "⋯" after "a {": 70 + 3 x 8.4 px, then 0.2 em.
        click(cx, point(px(102.0), px(9.0)), MouseButton::Left);
        assert_eq!(hidden(&view, cx), []);
        let cursor = cx.update(|_, cx| view.read(cx).editor.primary().head);
        assert_eq!((cursor.line, cursor.column), (1, 4));
    }

    #[gpui::test]
    fn the_gutter_is_narrower_without_controls(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        let left =
            |cx: &mut VisualTestContext| cx.update(|_, cx| view.read(cx).text_area.unwrap().left());
        assert_eq!(left(cx), px(70.0));
        view.update(cx, |view, cx| {
            let options = EditorOptions {
                show_folding_controls: ShowFoldingControls::Never,
                ..EditorOptions::default()
            };
            view.set_options(options, cx);
        });
        cx.run_until_parked();
        assert_eq!(left(cx), px(54.0));
    }
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui editor_folding; cargo test -p theme --test themes`
Expect: `ui` does not compile ("cannot find value `FOLD_DELAY`", "no field `folding`"); in `theme`, `guides_and_folding_have_vs_codes_defaults` fails: `editor.foldBackground` is `None`.

- [ ] **Step 3: Implement**

`commands.rs` gives the folding commands VS Code's arguments: `levels`, `direction` and `selectionLines` (from 0, as VS Code takes them). Each reveals the primary selection in the center when it is out of view, as VS Code's folding actions do.

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index fb4c055..dce11fe 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -156,7 +156,7 @@ impl Editor {
     }
 
     /// The width of one step of indentation, at least 1.
-    pub(crate) fn indent_size(&self) -> usize {
+    pub fn indent_size(&self) -> usize {
         self.options.indent_size.unwrap_or(self.tab_size()).max(1)
     }
 
```

`crates/editor/src/layout.rs`:

```diff
diff --git a/crates/editor/src/layout.rs b/crates/editor/src/layout.rs
index 75d39b6..dcc7e63 100644
--- a/crates/editor/src/layout.rs
+++ b/crates/editor/src/layout.rs
@@ -25,12 +25,20 @@ pub struct EditorLayout {
 }
 
 impl EditorLayout {
-    /// `lineDecorationsWidth` (10) and the folding controls (16).
+    /// `lineDecorationsWidth` (10) and the folding controls (16), as by default.
     pub const DECORATIONS_WIDTH: f32 = 26.0;
+    /// The width of the folding controls, at the right of the decorations.
+    pub const FOLDING_WIDTH: f32 = 16.0;
     /// `lineNumbersMinChars`. 5 by default, but the workbench sets 3 for files
     /// (`src/vs/workbench/browser/parts/editor/textEditor.ts`).
     pub const MIN_DIGITS: usize = 3;
 
+    /// `lineDecorationsWidth`, and 16 more for the folding controls when folding is on and
+    /// `editor.showFoldingControls` is not `never`.
+    pub fn decorations_width(folding_controls: bool) -> f32 {
+        if folding_controls { 26.0 } else { 10.0 }
+    }
+
     pub fn compute(input: LayoutInput) -> Self {
         let line_numbers_width = if input.line_numbers {
             let digits = input.line_count.max(1).ilog10() as usize + 1;
```

`crates/settings/src/default_keybindings.json`:

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 3ff06c4..24a5b2e 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -83,6 +83,28 @@
     { "key": "ctrl+shift+l", "command": "editor.action.selectHighlights", "when": "editorFocus" },
     { "key": "ctrl+h", "command": "editor.action.startFindReplaceAction", "when": "editorFocus || editorIsOpen" },
     { "key": "alt+z", "command": "editor.action.toggleWordWrap" },
+    { "key": "ctrl+k ctrl+,", "command": "editor.createFoldingRangeFromSelection", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+shift+[", "command": "editor.fold", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+0", "command": "editor.foldAll", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+/", "command": "editor.foldAllBlockComments", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+-", "command": "editor.foldAllExcept", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+8", "command": "editor.foldAllMarkerRegions", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+1", "command": "editor.foldLevel1", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+2", "command": "editor.foldLevel2", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+3", "command": "editor.foldLevel3", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+4", "command": "editor.foldLevel4", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+5", "command": "editor.foldLevel5", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+6", "command": "editor.foldLevel6", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+7", "command": "editor.foldLevel7", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+[", "command": "editor.foldRecursively", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+.", "command": "editor.removeManualFoldingRanges", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+l", "command": "editor.toggleFold", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+shift+l", "command": "editor.toggleFoldRecursively", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+shift+]", "command": "editor.unfold", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+j", "command": "editor.unfoldAll", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+=", "command": "editor.unfoldAllExcept", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+9", "command": "editor.unfoldAllMarkerRegions", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "ctrl+k ctrl+]", "command": "editor.unfoldRecursively", "when": "editorTextFocus && foldingEnabled" },
     { "key": "shift+escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "ctrl+alt+enter", "command": "editor.action.replaceAll", "when": "editorFocus && findWidgetVisible" },
```

`crates/theme/src/defaults.rs`:

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 83932b6..6d8e3a4 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -380,6 +380,50 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
     ),
     ("statusBar.noFolderBorder", [Ref("statusBar.border"); 4]),
+    // Indent guides, through the ids that are now deprecated.
+    (
+        "editorWhitespace.foreground",
+        [
+            Hex(0xe3e4e229),
+            Hex(0x33333333),
+            Hex(0xe3e4e229),
+            Hex(0xccccccff),
+        ],
+    ),
+    (
+        "editorIndentGuide.background",
+        [Ref("editorWhitespace.foreground"); 4],
+    ),
+    (
+        "editorIndentGuide.activeBackground",
+        [Ref("editorWhitespace.foreground"); 4],
+    ),
+    (
+        "editorIndentGuide.background1",
+        [Ref("editorIndentGuide.background"); 4],
+    ),
+    (
+        "editorIndentGuide.activeBackground1",
+        [Ref("editorIndentGuide.activeBackground"); 4],
+    ),
+    // Folding: `foldingDecorations.ts` and `editorColorRegistry.ts`.
+    (
+        "editor.foldBackground",
+        [
+            Transparent("editor.selectionBackground", 0.3),
+            Transparent("editor.selectionBackground", 0.3),
+            Unset,
+            Unset,
+        ],
+    ),
+    (
+        "editor.foldPlaceholderForeground",
+        [Hex(0x808080ff), Hex(0x808080ff), Unset, Unset],
+    ),
+    (
+        "editorGutter.foldingControlForeground",
+        [Ref("icon.foreground"); 4],
+    ),
 ];
 
 /// The default of a color, `None` when it has none or is not known.
```

`crates/ui/src/colors.rs`:

```diff
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 4ef0ec5..a6a5b50 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -150,6 +150,12 @@ pub const EDITOR_SEARCH_MATCH_ACTIVE: u32 = 0xfbbf2466;
 pub const EDITOR_BRACKET_MATCH: u32 = 0xa78bfa26;
 pub const EDITOR_GHOST_TEXT: u32 = 0x85858f;
 pub const EDITOR_BREAKPOINT: u32 = 0xf87171;
+/// Behind the first line of a folded range: the selection at 30 %, as VS Code's default.
+pub const EDITOR_FOLD_BACKGROUND: u32 = 0xa78bfa0f;
+/// The "⋯" after the first line of a folded range.
+pub const EDITOR_FOLD_PLACEHOLDER: u32 = TEXT_MUTED;
+/// The chevrons in the gutter.
+pub const EDITOR_FOLDING_CONTROL: u32 = ICON_DEFAULT;
 
 // ── Syntax highlighting (Graphite) ───────
 
@@ -387,6 +393,14 @@ pub struct Colors {
     pub scrollbar_slider: u32,
     pub scrollbar_slider_hover: u32,
     pub scrollbar_slider_active: u32,
+    pub indent_guide: u32,
+    pub indent_guide_active: u32,
+    /// Behind the first line of a folded range.
+    pub fold_background: u32,
+    /// The "⋯" after it.
+    pub fold_placeholder: u32,
+    /// The chevrons in the gutter.
+    pub folding_control: u32,
 
     /// The find widget.
     pub widget_bg: u32,
@@ -446,6 +460,11 @@ impl Colors {
             scrollbar_slider: SCROLLBAR_THUMB,
             scrollbar_slider_hover: SCROLLBAR_HOVER,
             scrollbar_slider_active: SCROLLBAR_ACTIVE,
+            indent_guide: opaque(EDITOR_INDENT_GUIDE),
+            indent_guide_active: opaque(EDITOR_INDENT_GUIDE_ACTIVE),
+            fold_background: EDITOR_FOLD_BACKGROUND,
+            fold_placeholder: opaque(EDITOR_FOLD_PLACEHOLDER),
+            folding_control: opaque(EDITOR_FOLDING_CONTROL),
             widget_bg: opaque(POPOVER_BG),
             widget_fg: opaque(TEXT_PRIMARY),
             widget_border: opaque(BORDER_DEFAULT),
@@ -522,6 +541,11 @@ impl Colors {
             scrollbar_slider: color("scrollbarSlider.background"),
             scrollbar_slider_hover: color("scrollbarSlider.hoverBackground"),
             scrollbar_slider_active: color("scrollbarSlider.activeBackground"),
+            indent_guide: color("editorIndentGuide.background1"),
+            indent_guide_active: color("editorIndentGuide.activeBackground1"),
+            fold_background: color("editor.foldBackground"),
+            fold_placeholder: color("editor.foldPlaceholderForeground"),
+            folding_control: color("editorGutter.foldingControlForeground"),
             widget_bg: color("editorWidget.background"),
             widget_fg: color("editorWidget.foreground"),
             widget_border: color("editorWidget.border"),
```

`crates/ui/src/commands.rs`:

```diff
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 49640b3..9ece380 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -152,6 +152,112 @@ const COMMANDS: &[(&str, Command)] = &[
         Edit(Editor::toggle_word_wrap, Reveal::Nothing),
     ),
     ("editor.action.changeAll", View(select_highlights)),
+    // Folding, as `folding.ts` registers it. VS Code scrolls the primary selection into the
+    // middle of the view after each, if it is outside.
+    ("editor.unfold", View(unfold)),
+    (
+        "editor.unfoldRecursively",
+        Edit(Editor::unfold_recursively, Reveal::LastInCenter),
+    ),
+    ("editor.fold", View(fold)),
+    (
+        "editor.foldRecursively",
+        Edit(Editor::fold_recursively, Reveal::LastInCenter),
+    ),
+    (
+        "editor.toggleFoldRecursively",
+        Edit(Editor::toggle_fold_recursively, Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldAll",
+        Edit(Editor::fold_all, Reveal::LastInCenter),
+    ),
+    (
+        "editor.unfoldAll",
+        Edit(Editor::unfold_all, Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldAllBlockComments",
+        Edit(Editor::fold_all_block_comments, Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldAllMarkerRegions",
+        Edit(
+            |editor| editor.fold_all_marker_regions(true),
+            Reveal::LastInCenter,
+        ),
+    ),
+    (
+        "editor.unfoldAllMarkerRegions",
+        Edit(
+            |editor| editor.fold_all_marker_regions(false),
+            Reveal::LastInCenter,
+        ),
+    ),
+    (
+        "editor.foldAllExcept",
+        Edit(|editor| editor.fold_all_except(true), Reveal::LastInCenter),
+    ),
+    (
+        "editor.unfoldAllExcept",
+        Edit(|editor| editor.fold_all_except(false), Reveal::LastInCenter),
+    ),
+    (
+        "editor.toggleFold",
+        Edit(Editor::toggle_fold, Reveal::LastInCenter),
+    ),
+    (
+        "editor.gotoParentFold",
+        Edit(Editor::goto_parent_fold, Reveal::LastInCenter),
+    ),
+    (
+        "editor.gotoPreviousFold",
+        Edit(Editor::goto_previous_fold, Reveal::LastInCenter),
+    ),
+    (
+        "editor.gotoNextFold",
+        Edit(Editor::goto_next_fold, Reveal::LastInCenter),
+    ),
+    (
+        "editor.createFoldingRangeFromSelection",
+        Edit(Editor::create_fold_from_selection, Reveal::LastInCenter),
+    ),
+    (
+        "editor.removeManualFoldingRanges",
+        Edit(Editor::remove_manual_folds, Reveal::LastInCenter),
+    ),
+    (
+        "editor.toggleImportFold",
+        Edit(Editor::toggle_import_fold, Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel1",
+        Edit(|e| e.fold_level(1), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel2",
+        Edit(|e| e.fold_level(2), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel3",
+        Edit(|e| e.fold_level(3), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel4",
+        Edit(|e| e.fold_level(4), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel5",
+        Edit(|e| e.fold_level(5), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel6",
+        Edit(|e| e.fold_level(6), Reveal::LastInCenter),
+    ),
+    (
+        "editor.foldLevel7",
+        Edit(|e| e.fold_level(7), Reveal::LastInCenter),
+    ),
     (
         "workbench.action.files.newUntitledFile",
         Command::Window(Shell::new_file),
@@ -262,6 +368,43 @@ fn select_highlights(view: &mut EditorView, _: &Value, cx: &mut Context<EditorVi
     view.changed(Reveal::Nothing, cx);
 }
 
+/// The arguments of `editor.fold` and `editor.unfold`: how many `levels`, the `direction` `up` or
+/// `down`, and `selectionLines` from 0 in place of the cursors.
+fn fold_args(args: &Value) -> (Option<usize>, Option<bool>, Option<Vec<usize>>) {
+    let levels = args
+        .get("levels")
+        .and_then(Value::as_f64)
+        .map(|levels| levels.max(1.0) as usize);
+    let up = match args.get("direction").and_then(Value::as_str) {
+        Some("up") => Some(true),
+        Some("down") => Some(false),
+        _ => None,
+    };
+    let lines = args
+        .get("selectionLines")
+        .and_then(Value::as_array)
+        .map(|lines| {
+            lines
+                .iter()
+                .filter_map(Value::as_f64)
+                .map(|line| line.max(0.0) as usize + 1)
+                .collect()
+        });
+    (levels, up, lines)
+}
+
+fn fold(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
+    let (levels, up, lines) = fold_args(args);
+    view.editor.fold(levels, up, lines);
+    view.changed(Reveal::LastInCenter, cx);
+}
+
+fn unfold(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
+    let (levels, up, lines) = fold_args(args);
+    view.editor.unfold(levels, up == Some(true), lines);
+    view.changed(Reveal::LastInCenter, cx);
+}
+
 fn copy(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
     if let Some(clip) = view.editor.copy() {
         write_clip(clip, cx);
```

`crates/ui/src/editor_folding.rs`, above the tests of Step 1:

```rust
//! Folding in the view: the ranges are found again on a background thread a moment after the text
//! changes, the gutter shows a chevron at each range, and a click on it, or on the "⋯" after a
//! folded line, folds or unfolds. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/{folding.ts,folding.css}` (MIT, Copyright (c) Microsoft
//! Corporation).

use std::time::Duration;

use editor::ShowFoldingControls;
use gpui::{
    Bounds, Context, Modifiers, MouseButton, PathBuilder, Pixels, Point, Window, point, prelude::*,
    px, rgba,
};

use crate::editor_view::{EditorView, Reveal};

/// How long the text must stay the same before its ranges are found again: the least of VS Code's
/// `updateDebounceInfo`.
pub const FOLD_DELAY: Duration = Duration::from_millis(200);

/// A folding control in the gutter, or the "⋯" after a folded line: what a click there folds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldTarget {
    /// Where clicks go to it.
    pub bounds: Bounds<Pixels>,
    pub line: usize,
    /// A chevron in the gutter, not the "⋯".
    pub icon: bool,
}

/// A chevron to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chevron {
    pub center: Point<Pixels>,
    /// The size of the codicon: 140 % of the font, as `folding.css` has it.
    pub size: Pixels,
    pub collapsed: bool,
}

impl EditorView {
    /// Finds the ranges again on a background thread, a moment after the last change, when they
    /// need it and the syntax tree is up to date.
    pub(crate) fn find_folds(&mut self, cx: &mut Context<Self>) {
        if self.folding.is_some() || !self.editor.folds_stale() {
            return;
        }
        self.folding = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(FOLD_DELAY).await;
            let Ok(Some(job)) = view.update(cx, |view, _| view.editor.fold_job()) else {
                // The editor is gone, or the tree is not there yet: drawing asks again later.
                let _ = view.update(cx, |view, _| view.folding = None);
                return;
            };
            let found = cx.background_spawn(async move { job.run() }).await;
            let _ = view.update(cx, |view, cx| {
                view.editor.folds_found(found);
                view.folding = None;
                cx.notify();
            });
        }));
    }

    /// The mouse went down at `pointer` on one of `targets`: remembered until it goes up there.
    pub(crate) fn press_fold(&mut self, targets: &[FoldTarget], pointer: Point<Pixels>) -> bool {
        self.fold_press = hit(targets, pointer);
        self.fold_press.is_some_and(|target| target.icon)
    }

    /// `onEditorMouseUp`: on the same target as it went down, folds or unfolds its range. Shift or
    /// the middle button does the ranges inside it too, Alt those outside it.
    pub(crate) fn release_fold(
        &mut self,
        targets: &[FoldTarget],
        pointer: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(pressed) = self.fold_press.take() else {
            return;
        };
        let released = hit(targets, pointer);
        if released.is_none_or(|target| (target.line, target.icon) != (pressed.line, pressed.icon))
        {
            return;
        }
        let recursive = button == MouseButton::Middle || modifiers.shift;
        if self
            .editor
            .click_fold(pressed.line, pressed.icon, recursive, modifiers.alt)
        {
            self.changed(Reveal::Nothing, cx);
        }
    }
}

fn hit(targets: &[FoldTarget], pointer: Point<Pixels>) -> Option<FoldTarget> {
    targets
        .iter()
        .find(|target| target.bounds.contains(&pointer))
        .copied()
}

/// Whether the chevron of a range that is not folded shows: always, or while the mouse is over the
/// gutter. Those of folded ranges always show.
pub fn shows_expanded(controls: ShowFoldingControls, mouse_over_gutter: bool) -> bool {
    match controls {
        ShowFoldingControls::Always => true,
        ShowFoldingControls::Mouseover => mouse_over_gutter,
        ShowFoldingControls::Never => false,
    }
}

/// Draws the codicon `chevron-down`, or `chevron-right` when folded: a stroke over 9 of its 16
/// units, as wide as one.
pub fn paint_chevron(chevron: &Chevron, color: u32, window: &mut Window) {
    let unit = chevron.size / 16.0;
    let at = |x: f32, y: f32| {
        point(
            chevron.center.x + unit * (x - 8.0),
            chevron.center.y + unit * (y - 8.0),
        )
    };
    let points = if chevron.collapsed {
        [at(6.0, 3.5), at(10.5, 8.0), at(6.0, 12.5)]
    } else {
        [at(3.5, 6.0), at(8.0, 10.5), at(12.5, 6.0)]
    };
    let mut path = PathBuilder::stroke(unit.max(px(1.0)));
    path.move_to(points[0]);
    path.line_to(points[1]);
    path.line_to(points[2]);
    if let Ok(path) = path.build() {
        window.paint_path(path, rgba(color));
    }
}
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index fe90c1e..436a46b 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -8,8 +8,8 @@ use std::time::Duration;
 use buffer::{Position, Range, Selection, TextBuffer};
 use editor::{
     Affinity, Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS,
-    Scroll, ScrollSize, Scrollbar, ViewPosition, ViewRow, display_offset_from, display_text_from,
-    visible_lines, wheel_pixels, wheel_scroll,
+    Scroll, ScrollSize, Scrollbar, ShowFoldingControls, ViewPosition, ViewRow, display_offset_from,
+    display_text_from, visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
     App, Axis, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
@@ -21,6 +21,7 @@ use gpui::{
 use syntax::{Scope, Span};
 
 use crate::active_theme::{self, Theme, TokenStyle};
+use crate::editor_folding::{Chevron, FoldTarget, paint_chevron, shows_expanded};
 use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_mouse::Selecting;
@@ -120,6 +121,10 @@ pub struct EditorView {
     pub find_selections: Option<Vec<Selection>>,
     /// The parse of the text that runs in the background.
     pub(crate) parsing: Option<Task<()>>,
+    /// Finding the foldable ranges again, after a moment, in the background.
+    pub(crate) folding: Option<Task<()>>,
+    /// The folding control or "⋯" the mouse went down on.
+    pub(crate) fold_press: Option<FoldTarget>,
 }
 
 /// Everything one frame paints.
@@ -138,7 +143,20 @@ struct Frame {
     find_matches: Vec<(Bounds<Pixels>, u32, u32)>,
     /// The line under text that an input method is composing.
     composing: Option<Bounds<Pixels>>,
+    /// Indent guides, and whether each is the active one.
+    guides: Vec<(Bounds<Pixels>, bool)>,
+    /// Behind the first line of each folded range.
+    fold_backgrounds: Vec<Bounds<Pixels>>,
+    /// The "⋯" after it.
+    fold_placeholders: Vec<(Point<Pixels>, ShapedLine)>,
+    /// The chevrons in the gutter, and when those of unfolded ranges show.
+    chevrons: Vec<Chevron>,
+    controls: ShowFoldingControls,
+    /// What clicks fold or unfold.
+    fold_targets: Vec<FoldTarget>,
     editor: Hitbox,
+    /// Line numbers and decorations: the chevrons show while the mouse is over them.
+    margin: Hitbox,
     numbers_area: Hitbox,
     text: Hitbox,
     bars: Vec<Bar>,
@@ -165,6 +183,8 @@ impl EditorView {
             find_fields: FindFields::new(cx),
             find_selections: None,
             parsing: None,
+            folding: None,
+            fold_press: None,
         }
     }
 
@@ -189,6 +209,9 @@ impl EditorView {
             .font
             .get_or_insert_with(|| EditorFont::resolve(&options.font, window))
             .clone();
+        let decorations_width = EditorLayout::decorations_width(
+            options.folding && options.show_folding_controls != ShowFoldingControls::Never,
+        );
         let layout = EditorLayout::compute(LayoutInput {
             width: bounds.size.width.as_f32(),
             glyph_margin_width: font.line_height,
@@ -196,9 +219,15 @@ impl EditorView {
             line_count: self.editor.buffer().line_count(),
             min_digits: EditorLayout::MIN_DIGITS,
             digit_width: font.digit_width,
-            decorations_width: EditorLayout::DECORATIONS_WIDTH,
+            decorations_width,
         });
         let (line_numbers, tab_size) = (options.line_numbers, options.tab_size);
+        let folding_highlight = options.folding_highlight;
+        let controls = if options.folding {
+            options.show_folding_controls
+        } else {
+            ShowFoldingControls::Never
+        };
         let content = Bounds::new(
             point(bounds.left() + px(layout.content_left), bounds.top()),
             size(px(layout.content_width), bounds.size.height),
@@ -243,8 +272,21 @@ impl EditorView {
             find_lines: Vec::new(),
             find_matches: Vec::new(),
             composing: None,
+            guides: Vec::new(),
+            fold_backgrounds: Vec::new(),
+            fold_placeholders: Vec::new(),
+            chevrons: Vec::new(),
+            controls,
+            fold_targets: Vec::new(),
             // Order matters: later hitboxes lie on top.
             editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
+            margin: window.insert_hitbox(
+                Bounds::new(
+                    bounds.origin,
+                    size(px(layout.content_left), bounds.size.height),
+                ),
+                HitboxBehavior::Normal,
+            ),
             numbers_area: window.insert_hitbox(
                 Bounds::new(
                     point(numbers_left, bounds.top()),
@@ -301,8 +343,14 @@ impl EditorView {
                 .range_highlight
                 .map(|range| (range, colors.range_highlight)),
         );
+        let guides = self.editor.row_indent_guides(visible.clone());
+        let active_guide = self.editor.active_indent_guide(lines_in_view.clone());
+        let guide_width = px(font.char_width * self.editor.indent_size() as f32);
+        // The chevrons, centered in the decorations, 2 px to the right as in `folding.css`.
+        let chevron_size = font.size * 1.4;
+        let chevron_x = content.left() - px(decorations_width) / 2.0 + px(1.0);
         let mut width = 0.0_f64;
-        for row in visible.clone() {
+        for (guides, row) in guides.into_iter().zip(visible.clone()) {
             let view_row = self.editor.view_row(row);
             let line = view_row.line;
             // Subtract as f64: both numbers can be too large for f32, the result is not.
@@ -410,6 +458,68 @@ impl EditorView {
                 let underline = Bounds::new(point(left, top), size(right - left, px(1.0)));
                 frame.composing = Some(underline);
             }
+            for level in 1..=guides {
+                let left = origin.x + guide_width * (level - 1) as f32;
+                let guide = Bounds::new(point(left, origin.y), size(px(1.0), frame.line_height));
+                let active = active_guide.is_some_and(|active| {
+                    active.indent == level && (active.start..=active.end).contains(&line)
+                });
+                frame.guides.push((guide, active));
+            }
+            // Without folding there are no ranges.
+            let fold = self.editor.fold_range_at(line);
+            if let Some(fold) = fold.filter(|_| view_row.index == 0) {
+                let center = point(chevron_x, origin.y + frame.line_height / 2.0);
+                if controls != ShowFoldingControls::Never {
+                    frame.chevrons.push(Chevron {
+                        center,
+                        size: chevron_size,
+                        collapsed: fold.collapsed,
+                    });
+                    // Only the chevron takes clicks, 10/16 of the icon wide.
+                    let hit_width = chevron_size * 0.625;
+                    frame.fold_targets.push(FoldTarget {
+                        bounds: Bounds::new(
+                            point(center.x - hit_width / 2.0, origin.y),
+                            size(hit_width, frame.line_height),
+                        ),
+                        line,
+                        icon: true,
+                    });
+                }
+            }
+            if fold.is_some_and(|fold| fold.collapsed) {
+                if folding_highlight {
+                    frame.fold_backgrounds.push(current_row());
+                }
+                if view_row.end_column == buffer.line_max_column(line) {
+                    // `.inline-folded:after`: 0.2 em on either side.
+                    let gap = font.size * 0.2;
+                    let dots = shape("⋯".into(), &font, colors.fold_placeholder, window);
+                    let left = origin.x + shaped.width() + gap;
+                    let target = Bounds::new(
+                        point(left - gap, origin.y),
+                        size(dots.width() + gap * 2.0, frame.line_height),
+                    );
+                    frame.fold_targets.push(FoldTarget {
+                        bounds: target,
+                        line,
+                        icon: false,
+                    });
+                    frame.fold_placeholders.push((point(left, origin.y), dots));
+                    if self.editor.options().unfold_on_click_after_end_of_line {
+                        let right = content.right().max(target.right());
+                        frame.fold_targets.push(FoldTarget {
+                            bounds: Bounds::new(
+                                point(target.right(), origin.y),
+                                size(right - target.right(), frame.line_height),
+                            ),
+                            line,
+                            icon: false,
+                        });
+                    }
+                }
+            }
             if !shaped.text.is_empty() {
                 frame.lines.push((origin, shaped));
             }
@@ -544,6 +654,9 @@ impl EditorView {
         if self.editor.find_state().is_revealed {
             context.add("findWidgetVisible");
         }
+        if self.editor.options().folding {
+            context.add("foldingEnabled");
+        }
         let selections = self.editor.selections();
         if selections.len() > 1 {
             context.add("editorHasMultipleSelections");
@@ -840,6 +953,15 @@ fn paint(
     let colors = active_theme::colors(cx);
     // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
     window.with_content_mask(Some(ContentMask { bounds }), |window| {
+        let expanded = shows_expanded(
+            frame.controls,
+            window.is_window_hovered() && frame.margin.is_hovered(window),
+        );
+        for chevron in &frame.chevrons {
+            if chevron.collapsed || expanded {
+                paint_chevron(chevron, colors.folding_control, window);
+            }
+        }
         for (origin, number) in &frame.numbers {
             let width = Some(frame.numbers_width);
             let _ = number.paint(
@@ -865,6 +987,9 @@ fn paint(
                     2.0,
                 ));
             }
+            for bounds in &frame.fold_backgrounds {
+                window.paint_quad(fill(*bounds, rgba(colors.fold_background)));
+            }
             for (bounds, color) in &frame.find_lines {
                 window.paint_quad(fill(*bounds, rgba(*color)));
             }
@@ -879,6 +1004,14 @@ fn paint(
             for (bounds, corners) in &frame.selections {
                 window.paint_quad(fill(*bounds, rgba(color)).corner_radii(*corners));
             }
+            for (bounds, active) in &frame.guides {
+                let color = if *active {
+                    colors.indent_guide_active
+                } else {
+                    colors.indent_guide
+                };
+                window.paint_quad(fill(window.pixel_snap_bounds(*bounds), rgba(color)));
+            }
             for (origin, line) in &frame.lines {
                 let _ = line.paint(
                     *origin,
@@ -889,6 +1022,16 @@ fn paint(
                     cx,
                 );
             }
+            for (origin, dots) in &frame.fold_placeholders {
+                let _ = dots.paint(
+                    *origin,
+                    frame.line_height,
+                    TextAlign::Left,
+                    None,
+                    window,
+                    cx,
+                );
+            }
             if let Some(underline) = frame.composing {
                 window.paint_quad(fill(underline, rgba(colors.editor_fg)));
             }
@@ -943,8 +1086,11 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
         bars,
         text,
         numbers_area,
+        margin,
+        fold_targets,
         ..
     } = frame;
+    let fold_targets = Rc::new(fold_targets);
 
     let (target, area) = (view.clone(), editor.clone());
     window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
@@ -969,6 +1115,7 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
     });
 
     let (target, pressable) = (view.clone(), bars.clone());
+    let down_targets = fold_targets.clone();
     window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
         let left = event.button == MouseButton::Left;
         if phase != DispatchPhase::Bubble || !(left || event.button == MouseButton::Middle) {
@@ -976,9 +1123,12 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
         }
         let bar = pressable.iter().find(|bar| bar.track.is_hovered(window));
         let on_numbers = numbers_area.is_hovered(window);
+        let targets = down_targets.clone();
         target.update(cx, |view, cx| match bar {
             Some(bar) if left => view.start_drag(bar, event.position, cx),
             Some(_) => {}
+            // A chevron takes the click; the "⋯" is text too.
+            None if view.press_fold(&targets, event.position) => {}
             None if on_numbers || text.is_hovered(window) => {
                 view.press(event, on_numbers, window, cx);
             }
@@ -988,7 +1138,8 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
 
     let target = view.clone();
     // Redraw only when the mouse enters or leaves something that looks different for it.
-    let watched: Vec<Hitbox> = std::iter::once(editor)
+    let watched: Vec<Hitbox> = [editor, margin]
+        .into_iter()
         .chain(bars.into_iter().map(|bar| bar.slider))
         .collect();
     let before: Vec<bool> = watched
@@ -1016,6 +1167,13 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
     window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
         if phase == DispatchPhase::Bubble {
             target.update(cx, |view, cx| {
+                view.release_fold(
+                    &fold_targets,
+                    event.position,
+                    event.button,
+                    event.modifiers,
+                    cx,
+                );
                 view.release(event.button);
                 if event.button == MouseButton::Left {
                     view.end_drag(cx);
@@ -1042,6 +1200,7 @@ impl Render for EditorView {
             self.restart_blink(cx);
         }
         self.parse(cx);
+        self.find_folds(cx);
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
```

`crates/ui/src/lib.rs`:

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index f9515d7..9f79463 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -3,6 +3,7 @@
 mod active_theme;
 mod colors;
 mod commands;
+mod editor_folding;
 mod editor_font;
 mod editor_input;
 mod editor_mouse;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui; cargo test -p theme; cargo test -p settings`
Expect: all pass, the 4 of `editor_folding` among them.

Run: `cargo build -p app`. Start it on a scratch `--user-data-dir` whose `User/settings.json` has `{ "editor.showFoldingControls": "always", "editor.foldingImportsByDefault": true }`, with a Rust file that has a `// #region`, two `use` lines, a struct and nested blocks, the window on the leftmost screen. Look: a chevron at each foldable line, the `use` lines folded to one with "⋯" and the fold background, indent guides in nested blocks. Ctrl+Shift+[ on `fn main` folds it, Ctrl+Shift+] unfolds it, a click on a chevron toggles.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings crates/theme crates/ui
git commit -m "feat(ui): fold from the gutter and the keys, draw indent guides"
```

---

### Task 5: Rectangle selection by rows

**Files:**
- Modify: `crates/editor/src/column_select.rs`, `crates/ui/src/editor_mouse.rs`
- Test: `crates/editor/tests/column_select.rs`

**Interfaces:**
- Consumes: Task 2's hidden lines; from P12, `Editor::view_row`, `view_row_text`, `to_view`, `to_model`, `Affinity`.
- Produces: `Editor::column_select_to(row, visible, extend)` takes a row, not a line; `Editor::row_visible_column(row, view_column) -> usize`. `column_select(Motion)` moves by rows. The mouse's `Place::cell` is `(row, cells)`.

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/column_select.rs`:

```diff
diff --git a/crates/editor/tests/column_select.rs b/crates/editor/tests/column_select.rs
index 43dacf0..5aec637 100644
--- a/crates/editor/tests/column_select.rs
+++ b/crates/editor/tests/column_select.rs
@@ -118,3 +118,45 @@ fn lines_that_end_before_the_rectangle_get_no_cursor() {
     editor.column_select_to(3, 6, true);
     assert_selections(&editor, &[sel(1, 5, 1, 7), sel(3, 5, 3, 7)]);
 }
+
+// Not from VS Code: rectangles over rows, where lines wrap or fold.
+
+#[test]
+fn a_rectangle_goes_by_wrapped_rows() {
+    let mut editor = open(&["aaaa bbbb cccc"]);
+    let options = editor::WrapOptions {
+        indent: editor::WrappingIndent::None,
+        ..editor::WrapOptions::new(5)
+    };
+    editor.set_wrap(Some(options));
+    let rows: Vec<String> = (1..=editor.view_row_count())
+        .map(|row| editor.view_row_text(&editor.view_row(row), usize::MAX))
+        .collect();
+    assert_eq!(rows, ["aaaa ", "bbbb ", "cccc"]);
+    editor.set_selections(&[cur(1, 2)]);
+    editor.column_select_to(3, 3, true);
+    assert_selections(
+        &editor,
+        &[sel(1, 2, 1, 4), sel(1, 7, 1, 9), sel(1, 12, 1, 14)],
+    );
+    // Down from the second row adds the third, by keys too.
+    editor.set_selections(&[cur(1, 7)]);
+    editor.column_select(Motion::Right);
+    editor.column_select(Motion::Down);
+    assert_selections(&editor, &[sel(1, 7, 1, 8), sel(1, 12, 1, 13)]);
+}
+
+#[test]
+fn a_rectangle_skips_folded_lines() {
+    let options = editor::EditorOptions {
+        folding_strategy: editor::FoldingStrategy::Indentation,
+        ..editor::EditorOptions::default()
+    };
+    let mut editor = common::open_with(&["abcd", "  ef", "  gh", "ijkl"], options);
+    editor.refresh_folds();
+    editor.fold(None, None, Some(vec![1]));
+    assert_eq!(editor.hidden_ranges(), [(2, 3)]);
+    editor.set_selections(&[cur(1, 2)]);
+    editor.column_select_to(2, 3, true);
+    assert_selections(&editor, &[sel(1, 2, 1, 4), sel(4, 2, 4, 4)]);
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test column_select`
Expect: `a_rectangle_goes_by_wrapped_rows` and `a_rectangle_skips_folded_lines` fail: the rectangle is taken over lines, so row 3 is clamped to line 1 and the folded lines get cursors.

- [ ] **Step 3: Implement**

`crates/editor/src/column_select.rs`:

```diff
diff --git a/crates/editor/src/column_select.rs b/crates/editor/src/column_select.rs
index 15c3569..b832eb9 100644
--- a/crates/editor/src/column_select.rs
+++ b/crates/editor/src/column_select.rs
@@ -1,13 +1,15 @@
 //! Selecting a rectangle, with a cursor on every line. Follows VS Code 1.150.0's
-//! `src/vs/editor/common/cursor/cursorColumnSelection.ts`.
+//! `src/vs/editor/common/cursor/cursorColumnSelection.ts`, over rows as VS Code's view model has
+//! them: where lines wrap or fold, the rectangle goes by what is drawn.
 
 use buffer::{Position, Selection};
 
 use crate::columns::{column_at_visible, visible_column};
 use crate::cursor::Cursor;
-use crate::{Editor, Motion};
+use crate::{Affinity, Editor, Motion, ViewPosition};
 
-/// The corners of the rectangle, as a line and a visible column. They can lie outside the text.
+/// The corners of the rectangle, as a row and a visible column of the row's text. They can lie
+/// outside the text.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub(crate) struct ColumnSelect {
     from: (usize, usize),
@@ -15,20 +17,20 @@ pub(crate) struct ColumnSelect {
 }
 
 impl Editor {
-    /// `cursorColumnSelectLeft` and the like: moves the second corner of the rectangle. Only the
-    /// motions by character, line and page exist.
+    /// `cursorColumnSelectLeft` and the like: moves the second corner of the rectangle by a
+    /// character, a row or a page. Only those motions exist.
     pub fn column_select(&mut self, motion: Motion) {
         let ColumnSelect { from, to } = self.column_select_corners();
-        let last = self.buffer().line_count();
-        let (line, visible) = to;
+        let last = self.view_row_count();
+        let (row, visible) = to;
         let to = match motion {
-            Motion::Left => (line, visible.saturating_sub(1)),
+            Motion::Left => (row, visible.saturating_sub(1)),
             Motion::Right => {
-                let widest = (from.0.min(line)..=from.0.max(line))
-                    .map(|line| self.visible_column(line, usize::MAX))
+                let widest = (from.0.min(row)..=from.0.max(row))
+                    .map(|row| visible_column(&self.row_text(row), usize::MAX, self.tab_size()))
                     .max();
                 (
-                    line,
+                    row,
                     if Some(visible) < widest {
                         visible + 1
                     } else {
@@ -36,19 +38,19 @@ impl Editor {
                     },
                 )
             }
-            Motion::Up => (line.saturating_sub(1).max(1), visible),
-            Motion::PageUp => (line.saturating_sub(self.page_lines).max(1), visible),
-            Motion::Down => ((line + 1).min(last), visible),
-            Motion::PageDown => ((line + self.page_lines).min(last), visible),
+            Motion::Up => (row.saturating_sub(1).max(1), visible),
+            Motion::PageUp => (row.saturating_sub(self.page_lines).max(1), visible),
+            Motion::Down => ((row + 1).min(last), visible),
+            Motion::PageDown => ((row + self.page_lines).min(last), visible),
             _ => return,
         };
         self.select_rectangle(from, to);
     }
 
-    /// `columnSelect`: selects from the first corner to a place under the mouse. Without `extend`
-    /// the place becomes the first corner too.
-    pub fn column_select_to(&mut self, line: usize, visible: usize, extend: bool) {
-        let to = (line.clamp(1, self.buffer().line_count()), visible);
+    /// `columnSelect`: selects from the first corner to a place under the mouse, a row and a
+    /// visible column of it. Without `extend` the place becomes the first corner too.
+    pub fn column_select_to(&mut self, row: usize, visible: usize, extend: bool) {
+        let to = (row.clamp(1, self.view_row_count()), visible);
         let from = if extend {
             self.column_select_corners().from
         } else {
@@ -61,42 +63,62 @@ impl Editor {
     fn column_select_corners(&self) -> ColumnSelect {
         self.column_select.unwrap_or_else(|| {
             let Selection { anchor, head } = self.primary();
+            let corner = |at: Position| {
+                let at = self.to_view(at, Affinity::Right);
+                let text = self.row_text(at.row);
+                (at.row, visible_column(&text, at.column, self.tab_size()))
+            };
             ColumnSelect {
-                from: (anchor.line, self.visible_column(anchor.line, anchor.column)),
-                to: (head.line, self.visible_column(head.line, head.column)),
+                from: corner(anchor),
+                to: corner(head),
             }
         })
     }
 
-    /// How many cells lie before a column, as [`Editor::column_select_to`] counts them.
+    /// How many cells lie before a column of a line.
     pub fn visible_column(&self, line: usize, column: usize) -> usize {
         visible_column(&self.buffer().line(line), column, self.tab_size())
     }
 
+    /// How many cells lie before a view column of a row, as [`Editor::column_select_to`] counts
+    /// them: in the row's text, its indentation as spaces, as VS Code's view model has it.
+    pub fn row_visible_column(&self, row: usize, view_column: usize) -> usize {
+        visible_column(&self.row_text(row), view_column, self.tab_size())
+    }
+
+    fn row_text(&self, row: usize) -> String {
+        self.view_row_text(&self.view_row(row), usize::MAX)
+    }
+
     fn select_rectangle(&mut self, from: (usize, usize), to: (usize, usize)) {
-        let (buffer, tab_size) = (self.buffer(), self.tab_size());
-        let lines: Vec<usize> = if from.0 <= to.0 {
+        let tab_size = self.tab_size();
+        let rows: Vec<usize> = if from.0 <= to.0 {
             (from.0..=to.0).collect()
         } else {
             (to.0..=from.0).rev().collect()
         };
         let (left, right) = (from.1.min(to.1), from.1.max(to.1));
-        let select = |line: usize| {
-            let text = buffer.line(line);
+        let select = |row: usize| {
+            let text = self.row_text(row);
             let ends = [from.1, to.1].map(|visible| column_at_visible(&text, visible, tab_size));
-            // A line that ends before the rectangle starts gets no cursor.
+            // A row that ends before the rectangle starts gets no cursor.
             let reached = ends.map(|column| visible_column(&text, column, tab_size));
             let outside = left != right
                 && (reached[0].min(reached[1]) > right || reached[0].max(reached[1]) < left);
-            let [anchor, head] = ends.map(|column| Position::new(line, column));
+            let [anchor, head] = ends.map(|column| self.to_model(ViewPosition { row, column }));
             (!outside).then(|| Cursor::from_selection(Selection::new(anchor, head)))
         };
-        let mut cursors: Vec<Cursor> = lines.iter().filter_map(|line| select(*line)).collect();
+        let mut cursors: Vec<Cursor> = rows.iter().filter_map(|row| select(*row)).collect();
         if cursors.is_empty() {
-            // All lines end before the rectangle.
-            let end =
-                |line: &usize| Cursor::at(Position::new(*line, buffer.line_max_column(*line)));
-            cursors = lines.iter().map(end).collect();
+            // All rows end before the rectangle.
+            let end = |row: &usize| {
+                let max = self.view_row(*row).max_column();
+                Cursor::at(self.to_model(ViewPosition {
+                    row: *row,
+                    column: max,
+                }))
+            };
+            cursors = rows.iter().map(end).collect();
         }
         self.move_cursors_to(cursors);
         self.column_select = Some(ColumnSelect { from, to });
```

`crates/ui/src/editor_mouse.rs`:

```diff
diff --git a/crates/ui/src/editor_mouse.rs b/crates/ui/src/editor_mouse.rs
index 7547b0f..d851271 100644
--- a/crates/ui/src/editor_mouse.rs
+++ b/crates/ui/src/editor_mouse.rs
@@ -21,7 +21,7 @@ pub struct Place {
     pub at: Position,
     /// At a break of a wrapped line, the place is the end of the row above.
     row_end: bool,
-    /// The line, and how many cells lie to the left. Can lie outside the text.
+    /// The row, and how many cells of it lie to the left. Can lie outside the text.
     cell: (usize, usize),
 }
 
@@ -60,19 +60,21 @@ impl EditorView {
         let column = row.column(view_column);
         let row_end =
             view_column == row.max_column() && column < self.editor.buffer().line_max_column(line);
-        // Characters are not always drawn as wide as they count. Rectangles go by the columns of
-        // whole lines, also where lines wrap.
+        // Characters are not always drawn as wide as they count, so in the text rectangles go by
+        // the columns of the row; after it, by the distance.
         let cells = if on_row && column < row.end_column {
-            self.editor.visible_column(line, column)
-        } else if row.start_column == 1 && row.indent == 0 {
-            (x.max(0.0) / f64::from(font.char_width)).round() as usize
+            self.editor.row_visible_column(row_number, view_column)
+        } else if on_row {
+            let end = self.editor.row_visible_column(row_number, row.max_column());
+            let past = (x.max(0.0) / f64::from(font.char_width)).round() as usize;
+            end.max(past)
         } else {
-            self.editor.visible_column(line, row.end_column)
+            self.editor.row_visible_column(row_number, view_column)
         };
         Some(Place {
             at: Position::new(line, column),
             row_end,
-            cell: (line, cells),
+            cell: (row_number, cells),
         })
     }
 
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor --test column_select; cargo test -p ui editor_mouse`
Expect: all pass: the 7 VS Code ports unchanged, as rows and lines are the same without wrapping or folds.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/ui
git commit -m "feat(editor): select rectangles by rows"
```

---

### Task 6: `editor.wordBreak`, the break characters and `editor.wrappingStrategy`

**Files:**
- Modify: `crates/editor/src/editor.rs`, `crates/editor/src/lib.rs`, `crates/editor/src/options.rs`, `crates/editor/src/wrap.rs`, `crates/settings/src/values.rs`, `crates/ui/src/editor_font.rs`, `crates/ui/src/editor_view.rs`
- Test: `crates/editor/tests/line_breaks.rs`

**Interfaces:**
- Consumes: from P12, `WrapOptions` (`keep_all`, `break_before`, `break_after` exist, set to VS Code's defaults), `line_breaks`; `EditorFont`.
- Produces:
  - `editor::CharWidths { key: String, measure: Rc<dyn Fn(char) -> f64> }` (equal when the keys are) and `WrapOptions::widths: Option<CharWidths>`
  - `EditorOptions` fields `wrapping_strategy: WrappingStrategy { Simple, Advanced }`, `word_break_keep_all`, `break_before`, `break_after`
  - `Editor::wrap_options(column, full_width_columns, widths: Option<CharWidths>)`
  - `EditorFont::char_widths(&self, &Window) -> CharWidths`

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/line_breaks.rs`:

```diff
diff --git a/crates/editor/tests/line_breaks.rs b/crates/editor/tests/line_breaks.rs
index b88c755..1088093 100644
--- a/crates/editor/tests/line_breaks.rs
+++ b/crates/editor/tests/line_breaks.rs
@@ -42,6 +42,7 @@ fn breaks(
         keep_all,
         break_before: factory.before.into(),
         break_after: factory.after.into(),
+        widths: None,
     };
     line_breaks(text, &options)
 }
@@ -560,3 +561,33 @@ fn cjk_word_break_normal() {
 fn cjk_word_break_keep_all() {
     assert_breaks(&DEFAULT, 4, 8, "你好1111", WrappingIndent::Same, true);
 }
+
+// Not from VS Code: `editor.wrappingStrategy` `advanced` measures chars.
+
+#[test]
+fn measured_widths_move_the_breaks() {
+    let text = "iiii mmmm iiii";
+    let simple = WrapOptions::new(10);
+    assert_eq!(
+        annotated(text, line_breaks(text, &simple).as_ref()),
+        "iiii mmmm |iiii"
+    );
+    // `m` drawn twice as wide as `n`, `i` half as wide.
+    let measure = |c: char| match c {
+        'm' => 2.0,
+        'i' => 0.5,
+        _ => 1.0,
+    };
+    let advanced = WrapOptions {
+        widths: Some(editor::CharWidths {
+            key: "test".into(),
+            measure: std::rc::Rc::new(measure),
+        }),
+        ..WrapOptions::new(10)
+    };
+    // 2 + 1 = 3 columns before "mmmm", which takes 8.
+    assert_eq!(
+        annotated(text, line_breaks(text, &advanced).as_ref()),
+        "iiii |mmmm |iiii"
+    );
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test line_breaks`
Expect: does not compile, "missing field `widths`" and "cannot find struct `CharWidths`".

- [ ] **Step 3: Implement**

`crates/settings/src/values.rs` reads the four settings; its diff extends `every_setting_is_read` too.

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index dce11fe..db04601 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -13,9 +13,9 @@ use crate::find::{FindModel, FindState};
 use crate::folding::Folding;
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
-use crate::options::WordWrap;
+use crate::options::{WordWrap, WrappingStrategy};
 use crate::view_lines::{Affinity, ViewLines, ViewPosition, ViewRow};
-use crate::wrap::WrapOptions;
+use crate::wrap::{CharWidths, WrapOptions};
 
 /// How many cursor positions [`Editor::cursor_undo`] remembers.
 const CURSOR_UNDO_LIMIT: usize = 50;
@@ -265,12 +265,23 @@ impl Editor {
     }
 
     /// The options to wrap at `column` with, in a font where full-width characters are this many
-    /// times as wide as `n`.
-    pub fn wrap_options(&self, column: usize, full_width_columns: f64) -> WrapOptions {
+    /// times as wide as `n`. `widths` measures chars in the font, for `editor.wrappingStrategy`
+    /// `advanced`; it is left out with `simple`.
+    pub fn wrap_options(
+        &self,
+        column: usize,
+        full_width_columns: f64,
+        widths: Option<CharWidths>,
+    ) -> WrapOptions {
+        let options = &self.options;
         WrapOptions {
             tab_size: self.tab_size(),
             full_width_columns,
-            indent: self.options.wrapping_indent,
+            indent: options.wrapping_indent,
+            keep_all: options.word_break_keep_all,
+            break_before: options.break_before.clone(),
+            break_after: options.break_after.clone(),
+            widths: widths.filter(|_| options.wrapping_strategy == WrappingStrategy::Advanced),
             ..WrapOptions::new(column)
         }
     }
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index fc54c79..3113308 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -51,6 +51,7 @@ pub use motion::Motion;
 pub use options::{
     AutoFindInSelection, EditorOptions, FindOptions, FoldingStrategy, FontOptions,
     HighlightActiveIndentation, LineNumbers, SeedSearchString, ShowFoldingControls, WordWrap,
+    WrappingStrategy,
 };
 pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
@@ -63,4 +64,6 @@ pub use search::{
 };
 pub use view_lines::{Affinity, ViewPosition, ViewRow};
 pub use words::WordStop;
-pub use wrap::{BREAK_AFTER, BREAK_BEFORE, LineBreaks, WrapOptions, WrappingIndent, line_breaks};
+pub use wrap::{
+    BREAK_AFTER, BREAK_BEFORE, CharWidths, LineBreaks, WrapOptions, WrappingIndent, line_breaks,
+};
```

`crates/editor/src/options.rs`:

```diff
diff --git a/crates/editor/src/options.rs b/crates/editor/src/options.rs
index 4c65fbc..f544b70 100644
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -66,6 +66,14 @@ pub struct EditorOptions {
     pub word_wrap_column: usize,
     /// `editor.wrappingIndent`.
     pub wrapping_indent: WrappingIndent,
+    /// `editor.wrappingStrategy`.
+    pub wrapping_strategy: WrappingStrategy,
+    /// `editor.wordBreak` `keepAll`: no breaks within Chinese, Japanese and Korean text.
+    pub word_break_keep_all: bool,
+    /// `editor.wordWrapBreakBeforeCharacters`.
+    pub break_before: String,
+    /// `editor.wordWrapBreakAfterCharacters`.
+    pub break_after: String,
     /// `editor.find.*`.
     pub find: FindOptions,
     /// `editor.folding`.
@@ -106,6 +114,10 @@ impl Default for EditorOptions {
             word_wrap: WordWrap::Off,
             word_wrap_column: 80,
             wrapping_indent: WrappingIndent::Same,
+            wrapping_strategy: WrappingStrategy::Simple,
+            word_break_keep_all: false,
+            break_before: crate::BREAK_BEFORE.into(),
+            break_after: crate::BREAK_AFTER.into(),
             find: FindOptions::default(),
             folding: true,
             folding_strategy: FoldingStrategy::Auto,
@@ -387,3 +399,11 @@ mod tests {
         assert_eq!(WordWrap::On.column(80, 0.0, 14.0, 7.0), Some(1));
     }
 }
+
+/// `editor.wrappingStrategy`: count columns, or measure how wide chars are drawn.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum WrappingStrategy {
+    #[default]
+    Simple,
+    Advanced,
+}
```

`crates/editor/src/wrap.rs`:

```diff
diff --git a/crates/editor/src/wrap.rs b/crates/editor/src/wrap.rs
index f67b4a9..8aa0e0a 100644
--- a/crates/editor/src/wrap.rs
+++ b/crates/editor/src/wrap.rs
@@ -3,6 +3,9 @@
 //! `wrapOnEscapedLineFeeds`. Offsets count chars, where VS Code counts UTF-16 units; a char that
 //! takes two units is two columns wide in both.
 
+use std::fmt;
+use std::rc::Rc;
+
 use crate::columns::is_full_width;
 
 /// `editor.wordWrapBreakBeforeCharacters`.
@@ -24,6 +27,28 @@ pub enum WrappingIndent {
     DeepIndent,
 }
 
+/// `editor.wrappingStrategy` `advanced`: how many columns wide each char is drawn, measured in the
+/// font, where `simple` counts every char as one column and a full-width one as two. VS Code
+/// measures whole lines in the DOM; this measures chars, and keeps the breaks of `simple`.
+#[derive(Clone)]
+pub struct CharWidths {
+    /// Names the font, so that options stay equal while it does.
+    pub key: String,
+    pub measure: Rc<dyn Fn(char) -> f64>,
+}
+
+impl PartialEq for CharWidths {
+    fn eq(&self, other: &Self) -> bool {
+        self.key == other.key
+    }
+}
+
+impl fmt::Debug for CharWidths {
+    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
+        f.debug_tuple("CharWidths").field(&self.key).finish()
+    }
+}
+
 /// How lines are wrapped.
 #[derive(Debug, Clone, PartialEq)]
 pub struct WrapOptions {
@@ -39,6 +64,8 @@ pub struct WrapOptions {
     pub keep_all: bool,
     pub break_before: String,
     pub break_after: String,
+    /// Measured widths, for `editor.wrappingStrategy` `advanced`.
+    pub widths: Option<CharWidths>,
 }
 
 impl WrapOptions {
@@ -53,6 +80,7 @@ impl WrapOptions {
             keep_all: false,
             break_before: BREAK_BEFORE.into(),
             break_after: BREAK_AFTER.into(),
+            widths: None,
         }
     }
 }
@@ -126,6 +154,8 @@ fn char_width(c: char, visible: f64, options: &WrapOptions) -> f64 {
     } else if (c as u32) < 32 {
         // Control characters are drawn as wide pictures.
         options.full_width_columns
+    } else if let Some(widths) = &options.widths {
+        (widths.measure)(c)
     } else {
         1.0
     }
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index bcdb8dc..15b51cc 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -5,7 +5,7 @@
 use buffer::Eol;
 use editor::{
     AutoFindInSelection, EditorOptions, FoldingStrategy, HighlightActiveIndentation, LineNumbers,
-    SeedSearchString, ShowFoldingControls, WordWrap, WrappingIndent,
+    SeedSearchString, ShowFoldingControls, WordWrap, WrappingIndent, WrappingStrategy,
 };
 use serde_json::{Map, Value};
 
@@ -213,6 +213,28 @@ impl Settings {
                 };
                 set(&mut editor.wrapping_indent, indent);
             }
+            "editor.wrappingStrategy" => {
+                let strategy = match value.as_str() {
+                    Some("simple") => Some(WrappingStrategy::Simple),
+                    Some("advanced") => Some(WrappingStrategy::Advanced),
+                    _ => None,
+                };
+                set(&mut editor.wrapping_strategy, strategy);
+            }
+            "editor.wordBreak" => {
+                let keep_all = match value.as_str() {
+                    Some("normal") => Some(false),
+                    Some("keepAll") => Some(true),
+                    _ => None,
+                };
+                set(&mut editor.word_break_keep_all, keep_all);
+            }
+            "editor.wordWrapBreakBeforeCharacters" => {
+                set(&mut editor.break_before, value.as_str().map(str::to_owned))
+            }
+            "editor.wordWrapBreakAfterCharacters" => {
+                set(&mut editor.break_after, value.as_str().map(str::to_owned))
+            }
             "editor.find.cursorMoveOnType" => {
                 set(&mut editor.find.cursor_move_on_type, flag(value))
             }
@@ -371,6 +393,10 @@ mod tests {
             "editor.wordWrap": "bounded",
             "editor.wordWrapColumn": 100,
             "editor.wrappingIndent": "deepIndent",
+            "editor.wrappingStrategy": "advanced",
+            "editor.wordBreak": "keepAll",
+            "editor.wordWrapBreakBeforeCharacters": "(",
+            "editor.wordWrapBreakAfterCharacters": " ,",
             "editor.find.cursorMoveOnType": false,
             "editor.find.findOnType": false,
             "editor.find.seedSearchStringFromSelection": "selection",
@@ -415,6 +441,10 @@ mod tests {
                 word_wrap: WordWrap::Bounded,
                 word_wrap_column: 100,
                 wrapping_indent: WrappingIndent::DeepIndent,
+                wrapping_strategy: WrappingStrategy::Advanced,
+                word_break_keep_all: true,
+                break_before: "(".into(),
+                break_after: " ,".into(),
                 find: FindOptions {
                     cursor_move_on_type: false,
                     find_on_type: false,
```

`crates/ui/src/editor_font.rs`:

```diff
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index e498c56..7ef1b59 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -1,9 +1,12 @@
 //! The editor's font: which installed family is used, and how wide its characters are. Follows
 //! VS Code 1.150.0's `src/vs/editor/browser/config/fontMeasurements.ts`.
 
+use std::cell::RefCell;
+use std::collections::HashMap;
+use std::rc::Rc;
 use std::sync::Arc;
 
-use editor::FontOptions;
+use editor::{CharWidths, FontOptions};
 use gpui::{
     Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, SharedString,
     StrikethroughStyle, TextRun, UnderlineStyle, Window, px, rgba,
@@ -71,6 +74,27 @@ impl EditorFont {
         }
     }
 
+    /// How many columns wide each char is drawn in this font, for `editor.wrappingStrategy`
+    /// `advanced`: its advance over that of `n`, measured once per char.
+    pub fn char_widths(&self, window: &Window) -> CharWidths {
+        let text_system = window.text_system().clone();
+        let (id, size, column) = (
+            text_system.resolve_font(&self.font),
+            self.size,
+            self.char_width,
+        );
+        let measured = RefCell::new(HashMap::new());
+        let measure = move |c: char| {
+            *measured.borrow_mut().entry(c).or_insert_with(|| {
+                f64::from(text_system.layout_width(id, size, c).as_f32() / column)
+            })
+        };
+        CharWidths {
+            key: format!("{:?} {:?} {}", self.font, self.size, self.char_width),
+            measure: Rc::new(measure),
+        }
+    }
+
     /// The style for `len` bytes of text in a 0xRRGGBBAA colour.
     pub fn run(&self, len: usize, color: u32) -> TextRun {
         TextRun {
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 436a46b..8d59874 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -8,8 +8,8 @@ use std::time::Duration;
 use buffer::{Position, Range, Selection, TextBuffer};
 use editor::{
     Affinity, Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS,
-    Scroll, ScrollSize, Scrollbar, ShowFoldingControls, ViewPosition, ViewRow, display_offset_from,
-    display_text_from, visible_lines, wheel_pixels, wheel_scroll,
+    Scroll, ScrollSize, Scrollbar, ShowFoldingControls, ViewPosition, ViewRow, WrappingStrategy,
+    display_offset_from, display_text_from, visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
     App, Axis, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
@@ -235,7 +235,7 @@ impl EditorView {
         self.text_area = Some(content);
         let view_height = f64::from(bounds.size.height.as_f32());
         let line_height = f64::from(font.line_height);
-        self.wrap(&layout, &font);
+        self.wrap(&layout, &font, window);
         // Cheap: a clone shares the text.
         let buffer = self.editor.buffer().clone();
         let row_count = self.editor.view_row_count();
@@ -544,7 +544,7 @@ impl EditorView {
 
     /// Wraps the lines for the width of the view, as `editor.wordWrap` says. The line at the top
     /// stays there.
-    fn wrap(&mut self, layout: &EditorLayout, font: &EditorFont) {
+    fn wrap(&mut self, layout: &EditorLayout, font: &EditorFont, window: &Window) {
         let char_width = f64::from(font.char_width);
         let column = self.editor.word_wrap().column(
             self.editor.options().word_wrap_column,
@@ -553,7 +553,9 @@ impl EditorView {
             char_width,
         );
         let full_width = f64::from(font.full_width_char_width) / char_width;
-        let options = column.map(|column| self.editor.wrap_options(column, full_width));
+        let widths = (self.editor.options().wrapping_strategy == WrappingStrategy::Advanced)
+            .then(|| font.char_widths(window));
+        let options = column.map(|column| self.editor.wrap_options(column, full_width, widths));
         let line_height = f64::from(font.line_height);
         let top_row = (self.scroll.top() / line_height) as usize + 1;
         let top = self.editor.to_model(ViewPosition {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor; cargo test -p settings; cargo test -p ui`
Expect: all pass, `measured_widths_move_the_breaks` and the extended `every_setting_is_read` among them.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings crates/ui
git commit -m "feat(editor): wordBreak, the break characters and wrappingStrategy"
```

---

### Task 7: Review, measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, this plan ("Changes made while building")

**Interfaces:**
- Consumes: the app from Task 6; the `bench` program from P04; `D:\bench\p12.json`.
- Produces: the measured P16 row, and the PR.

- [ ] **Step 1: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test that fails first, and record it under "Changes made while building". Check a finding against VS Code's behaviour before acting on it.

- [ ] **Step 2: The "done when", in the app**

Build the app and open, one at a time, a Rust, a TypeScript, a TSX, a JavaScript and a JSON file of more than 100 lines, the window on the leftmost screen. In each, fold and unfold with a chevron, with Ctrl+Shift+[ and Ctrl+Shift+], with Ctrl+K Ctrl+0 and Ctrl+K Ctrl+J, and check that the ranges are those VS Code shows for the same file. Then open a `.txt` file with indented lines and check that it folds by indentation. Type in a folded file and check that the folds stay in place.

- [ ] **Step 3: Measure startup and idle use**

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p16.jsonl
& $bench idle --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p16.jsonl
& $bench report D:\bench\results\p16.jsonl
```

Expect: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P15 had 879 ms, 63 MiB and 0.32 %. The idle runs take about 21 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P15" row, with the measured values:

```markdown
| Our app, P16 (folding and indent guides, a Rust file) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the design document's "Syntax and looks" section, after the "Folding, brackets, indent guides, sticky scroll" bullet, add:

```markdown
- **Folding and indent guides, as built in P16:** folding queries of our own for each grammar, comments and imports included, and VS Code's ranges by indentation for other files; VS Code's folding model, commands, keys and chevrons, ported; the ranges are found on a background thread 200 ms after a change, and move with the edits until then. Indent guides and the active guide as VS Code draws them. `editor.wrappingStrategy` `advanced` measures each char in the font and keeps VS Code's monospace break rules.
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Folding by syntax (Rust, TypeScript, JavaScript, JSON) or by indentation, with VS Code's commands, keys and gutter, and indent guides
```

- In the word wrap line, after `wrappingIndent`, add `` `wordBreak`, `wrappingStrategy` ``.
- Replace "**Next:** folding and indent guides." with "**Next:** bracket matching and pair colors."
- In the performance table, put the new startup, memory and CPU.
- In the roadmap, set M2 to "In progress: 3 of 6 phases done".

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1; pwsh -NoProfile -File scripts/check-hot-exit.ps1`.

- [ ] **Step 6: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P16 folding decisions and measurements"
git push -u origin feat/p16-folding-and-indent-guides
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the decisions above, and the measurements. Wait for CI (fmt, linux, windows, deny, advisories). Merge only with the user's go-ahead (see Global Constraints): squash-merge with the title "P16: folding and indent guides (#<number>)", then delete the branch locally and on `origin`, delete `wip/p16-plan`, and pull `main`.

---

## Done when

- Fold and unfold work in Rust, TypeScript, TSX, JavaScript and JSON files from their syntax trees (`crates/syntax/tests/folds.rs`, `crates/editor/tests/folding.rs`), and by indentation in other files, from the keys, the commands and the gutter (Task 7 Step 2).
- VS Code's folding, limit and indent guide tests pass as ported.
- `editor.wordBreak`, the break characters and `editor.wrappingStrategy` are read and change where lines break, and rectangles follow rows (`crates/editor/tests/line_breaks.rs`, `column_select.rs`).
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **Bracket pair guides** and bracket colors: P17.
- **Sticky scroll:** P18.
- **Folds kept across restarts:** with the editor's view state.
- **Language server folding ranges:** M5. The provider model here takes them as another source.
- **The notice when `editor.foldingMaximumRegions` cuts ranges**, and VS Code's folding range limit status bar entry.
- **Off-side folding for Python and the like**: ported and tested, waiting for such a language.

## Changes made while building

- **Tasks 1–6** were taken from the six commits on `wip/p16-plan` that the blocks were made from. Each task's tests were first run against the code before it and failed as the plan expects.
- **The chevrons are Lucide's** `chevron-down` and `chevron-right`, not the codicons' shapes (the "Gutter" decision): the user asked for Lucide's icons everywhere, as the find widget and the title bar already had them. Size and place are unchanged.
- **Task 7 Step 2 is tests, not hands on the app.** Driving the app took the user's mouse and keyboard, so the user asked for programmed checks. `crates/ui/src/editor_folding.rs` opens a file of more than 100 lines in Rust, TypeScript, TSX, JavaScript, JSON and plain text in GPUI's test window, and checks the ranges, a chevron, Ctrl+Shift+[ and ], Ctrl+K Ctrl+0 and Ctrl+K Ctrl+J, and folds that stay in place while typing. GPUI's test window does not map keys as Windows does; from GPUI's Windows keyboard code, Ctrl+Shift+[ arrives as `ctrl-{`, which the keymap's `ctrl+shift+[` also becomes.
- **Review (`/code-review` on `main..HEAD`), each fix with a test that failed first:**
  - A fold that ends in a char of several bytes no longer panics (`TextBuffer::byte`).
  - Ranges from a job started before the language or the folding options changed are dropped.
  - Ranges that come back folded move the cursors out of hidden lines (`onHiddenRangesChanges`), and Cursor Undo reveals folded cursors.
  - Whether a folded range opens when found again goes by each selection's first line (`toSelectedLines`), not its anchor.
  - Down from the last row stays there when a fold ends the file.
  - Ranges keep their source while they move with edits, so Remove Manual Folding Ranges does not remove a language's fold.
  - Hidden lines are not highlighted.
  - Fold targets take a click only where the editor is under the mouse. No test: GPUI's test window cannot put something over the gutter.
  - With measured widths, short ASCII lines wrap too.
  - Not changed: when the first import spans several lines, its bracket range wins over the import group, so the imports do not fold as one. That may be VS Code's own behaviour too, since TypeScript reports the group after the brackets inside it, but TypeScript's source is not in `.opensrc` to check.
- **Measured** before the review fixes (none of them runs in an idle, unfolded file): startup 681 ms (624–949), 63 MiB idle, 0.07 % idle CPU.

## Self-review (2026-12-18)

1. **Spec coverage.** "Syntax-based folding": Task 1 (queries) and Task 2 (`FoldJob` with a snapshot). "With an indentation fallback": Task 2 (`indent_ranges`, `FoldingStrategy`). "Indent guides": Task 3, drawn in Task 4. "`editor.wrappingStrategy` `advanced`, `editor.wordBreak`, the break characters as settings": Task 6. "Rectangle selection by rows": Task 5. "Fold and unfold work on every language with a grammar": Task 1's test of every language, Task 2's tests from the syntax tree, and Task 7 Step 2 in the app. "Done lazily": the fold job runs after a pause, off the main thread, and drawing takes only the visible rows (decision above).
2. **Placeholders.** Only the `<…>` values in Task 7 Step 4, which are measured in Step 3.
3. **Names.** The code blocks were generated from the six task commits on `wip/p16-plan`. Each commit was built, linted and tested: at the last one, 900 tests passed, clippy was clean with `-D warnings`, and `cargo deny` and the GPUI boundary check passed. Task 4 was also run in the app (chevrons, the folded imports with "⋯" and their background, guides). The Interfaces blocks were checked against the commits.
4. **Order.** Each task needs only the tasks before it. Task 2 uses Task 1's `Snapshot`. Task 3 uses Task 2's hidden lines. Task 4 uses Tasks 2 and 3. Task 5 uses Task 2's rows without hidden lines. Task 6 changes only the wrapping, and its test does not depend on Task 5.
