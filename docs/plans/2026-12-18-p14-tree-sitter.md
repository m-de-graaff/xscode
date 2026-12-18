# P14 tree-sitter Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Rust, TypeScript, JavaScript and JSON files are colored from a tree-sitter tree that is parsed again on a background thread after each change, and the colors keep up while typing in a 5,000-line file.

**Architecture:** The `syntax` crate wraps tree-sitter: `Language` picks the grammar by file name as VS Code picks the language, `Syntax` keeps one text's tree, moves it with each edit (`Tree::edit`) and hands out a `ParseJob` that parses a snapshot of the text on any thread, reusing the old tree. `Syntax::highlights` runs the grammar's own highlight query over the lines in view and returns spans of `Highlight`s. The `editor` crate keeps a `Syntax` next to its text and tells it every edit, undo and change of line endings; the `ui` crate runs the parse jobs on GPUI's background executor, draws again when one is done, and colors each row with the palette's syntax colors. The `buffer` crate gets byte offsets, which tree-sitter works in.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, `tree-sitter` 0.27.3, `tree-sitter-rust` 0.24.2, `tree-sitter-typescript` 0.23.2, `tree-sitter-javascript` 0.25.0, `tree-sitter-json` 0.24.8, `streaming-iterator` 0.1.9 (all MIT, or MIT or Apache-2.0). The grammars are C, built by `cc` with the compiler of the Visual Studio dev shell (Windows) or `gcc` (Linux CI).

**Design source:** `docs/design/XSCode design document.md`: P14 row ("Incremental parsing on a background thread; TypeScript, Rust, JSON" / "Highlighting keeps up while typing in a 5k-line file"), "Syntax and looks" ("Highlighting: tree-sitter, incremental, on a background thread"), and Tech stack ("Parsing: `tree-sitter` + per-language grammar crates").

## Decisions made while planning

From the design document, VS Code's source and measurements on 5,000-line files. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **Languages** | Rust, TypeScript, TypeScript JSX, JavaScript (with JSX) and JSON (also with comments), by the extensions and file names of VS Code's built-in language extensions. JavaScript comes free: TypeScript's highlight query builds on JavaScript's grammar crate. Other files, and untitled text, are not colored. |
| **Highlight queries** | The ones that come with the grammar crates; Zed's and Neovim's are not used (Zed's are GPL). For one node the last matching pattern wins, as in tree-sitter's own highlighter (`tree-sitter-highlight` 0.27); an inner node is painted over an outer one. TypeScript's query is JavaScript's plus TypeScript's. JSON's key pattern comes before `(string) @string` in its query, so it is repeated after it: keys look different from strings, as in VS Code. Local-variable tracking (`locals.scm`) is not used. |
| Colors | The `SYNTAX_*` colors of XSCode's own dark palette in `colors.rs`, by capture name (`keyword`, `string`, `function.method` …, the longest known prefix). P15 replaces them with VS Code themes and the mapping of captures to TextMate scopes. What a query does not capture (Rust's `=`, `+` and `->`) keeps the editor's text color. |
| Parsing | Off the UI thread: after each change the editor moves its tree with the edit, and GPUI's background executor parses a snapshot of the text with the moved tree, so unchanged parts are reused. One parse at a time; edits made while it runs are applied to its tree when it is done. Until then the moved old tree colors the text. A change of all line endings (`set_eol`, or its undo) parses from scratch. |
| Which lines | Only the lines in view are highlighted, when they are drawn: about 0.5 ms for 60 lines. |
| Large texts | Not colored over 20 MB or 300,000 lines (VS Code's `isTooLargeForTokenization`, the same test as word wrap). Lines over 20,000 chars are colored up to there (`editor.maxTokenizationLineLength`). |
| "Keeps up" | Measured by `crates/syntax/examples/typing.rs`: typing five lines into the middle of 5,000 lines of Rust and of TypeScript. The UI thread's part of each keystroke (moving the tree, the highlights of 60 lines) must fit in a frame at 60 Hz, and each parse must be done before the next keystroke of someone typing 150 words a minute (80 ms), so the colors are never more than one keystroke behind. Measured while planning: UI thread at most 1.8 ms; parses at most 36 ms (an unclosed `(` or `|` makes tree-sitter reparse much of the file), median 0.3 ms (Rust) and 3 ms (TypeScript). |
| The query's first use | Compiling a highlight query takes 20 to 40 ms; the first parse does it, on the background thread. |

## VS Code tests not ported

- `treeSitterTokenizationFeature.test.ts`: it checks VS Code's token metadata, which comes from its theme and the TextMate scopes of its tree-sitter queries. Themes come in P15. Its cases (a token over several lines, `\r\n`, tabs, template strings, three quick changes) are covered by the tests of this plan with this plan's highlights.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `buffer`, `syntax` and `editor` stay UI-free and build on Linux.
- The UI thread never waits for a parse.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. No GPL code or queries (Zed).
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. `Cargo.lock` is not shown: cargo adds the new crates to it, and it goes in the commit of the task that adds them.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'` or a C compiler error from `cc`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- The user allowed opening and merging the PR once CI passes (2026-12-18).

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `68257b3` (P13). |
| `crates/syntax` | An empty crate in the workspace: a doc comment, no dependencies. |
| `crates/buffer` | `TextBuffer` wraps a `ropey::Rope` and counts in chars; no byte offsets in its API. `TextChange` has `new_position` (chars, in the text after the edit) and the old and new text. |
| `crates/editor` | Every change of the text goes through `Editor::push` (edits), `after_undo` (undo, redo) or `set_eol`, each of which tells `ViewLines`. |
| `crates/ui` | `EditorView::shape_row` shapes each row in one color (`colors::EDITOR_FG`). `colors.rs` already has `SYNTAX_*` colors. `Shell::show` makes the `EditorView` of a file. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/buffer/src/text_buffer.rs` | `len_bytes`, `char_to_byte`, `line_to_byte`, `byte_to_line`, `text_from_byte`, `byte_chunks` |
| `crates/syntax/src/language.rs` (new) | `Language`: file names, grammars and highlight queries |
| `crates/syntax/src/highlight.rs` (new) | `Highlight`, `Span`, `MAX_LINE_CHARS`, the highlights of lines |
| `crates/syntax/src/syntax.rs` (new) | `Syntax`, `ParseJob`, `Parsed`: the tree, its edits and its parses |
| `crates/syntax/examples/typing.rs` (new) | The "done when": typing into 5,000 lines |
| `crates/syntax/tests/syntax.rs` (new) | Languages, highlights, parsing again after edits |
| `crates/editor/src/highlighting.rs` (new) | `Editor::set_language`, `parse_job`, `parsed`, `syntax_highlights` |
| `crates/editor/src/edit.rs`, `editor.rs`, `lib.rs` | The `syntax` field, told of every edit |
| `crates/editor/tests/highlighting.rs` (new) | Typing, undo and line endings keep the tree right |
| `crates/ui/src/editor_syntax.rs` (new) | Background parses, the color of a highlight, the color runs of a row |
| `crates/ui/src/editor_syntax/tests.rs` (new) | Runs of rows, and a colored file in a test window |
| `crates/ui/src/editor_view.rs`, `editor_mouse.rs`, `files.rs`, `lib.rs` | Rows drawn in colors; the language of a shown file |

---

### Task 1: Bytes of the text

**Files:**
- Modify: `crates/buffer/src/text_buffer.rs`
- Test: `crates/buffer/tests/lines.rs`

**Interfaces:**
- Consumes: `TextBuffer` as it is on `main`.
- Produces, on `TextBuffer`: `len_bytes(&self) -> usize`, `char_to_byte(&self, offset: usize) -> usize`, `line_to_byte(&self, line: usize) -> usize` (lines from 1; past the last line the length), `byte_to_line(&self, byte: usize) -> usize`, `text_from_byte(&self, byte: usize) -> &str` and `byte_chunks(&self, bytes: std::ops::Range<usize>) -> impl Iterator<Item = &str>`.

- [ ] **Step 1: Write the failing test**

`crates/buffer/tests/lines.rs`:

```diff
diff --git a/crates/buffer/tests/lines.rs b/crates/buffer/tests/lines.rs
index 862e503..5317e13 100644
--- a/crates/buffer/tests/lines.rs
+++ b/crates/buffer/tests/lines.rs
@@ -68,3 +68,25 @@ fn crlf_split_by_a_piece_boundary() {
         assert_same_lines(&text);
     }
 }
+
+#[test]
+fn bytes_of_the_text() {
+    let buffer = TextBuffer::exact("aé\r\nb€\nc", Eol::Lf);
+    assert_eq!(buffer.len_bytes(), "aé\r\nb€\nc".len());
+    assert_eq!(buffer.char_to_byte(2), 3);
+    assert_eq!(buffer.char_to_byte(100), buffer.len_bytes());
+    assert_eq!(buffer.line_to_byte(1), 0);
+    assert_eq!(buffer.line_to_byte(2), 5);
+    assert_eq!(buffer.line_to_byte(3), 10);
+    assert_eq!(buffer.line_to_byte(4), buffer.len_bytes());
+    assert_eq!(buffer.byte_to_line(0), 1);
+    assert_eq!(buffer.byte_to_line(6), 2);
+    assert_eq!(buffer.byte_to_line(10), 3);
+    assert_eq!(buffer.byte_to_line(100), 3);
+    assert_eq!(buffer.text_from_byte(5), "b€\nc");
+    assert_eq!(buffer.text_from_byte(11), "");
+    let middle: String = buffer.byte_chunks(1..9).collect();
+    assert_eq!(middle, "é\r\nb€");
+    let clamped: String = buffer.byte_chunks(9..100).collect();
+    assert_eq!(clamped, "\nc");
+}
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p buffer --test lines bytes_of_the_text`
Expect: a build error, `no method named len_bytes found for struct TextBuffer`.

- [ ] **Step 3: Implement**

`crates/buffer/src/text_buffer.rs`:

```diff
diff --git a/crates/buffer/src/text_buffer.rs b/crates/buffer/src/text_buffer.rs
index 714a1b5..2ed7bd0 100644
--- a/crates/buffer/src/text_buffer.rs
+++ b/crates/buffer/src/text_buffer.rs
@@ -254,6 +254,49 @@ impl TextBuffer {
         self.rope.slice(start..end).to_string()
     }
 
+    /// The length of the text in bytes of UTF-8, without the byte order mark.
+    pub fn len_bytes(&self) -> usize {
+        self.rope.len_bytes()
+    }
+
+    /// The byte where the char at a char offset starts. Past the end: the length.
+    pub fn char_to_byte(&self, offset: usize) -> usize {
+        self.rope.char_to_byte(offset.min(self.len_chars()))
+    }
+
+    /// The byte where a line starts. Past the last line: the length.
+    ///
+    /// # Panics
+    /// When `line` is 0. Lines start at 1.
+    pub fn line_to_byte(&self, line: usize) -> usize {
+        assert!(line >= 1, "no line 0");
+        if line > self.line_count() {
+            return self.len_bytes();
+        }
+        self.rope.line_to_byte(line - 1)
+    }
+
+    /// The line that holds a byte. Lines start at 1.
+    pub fn byte_to_line(&self, byte: usize) -> usize {
+        self.rope.byte_to_line(byte.min(self.len_bytes())) + 1
+    }
+
+    /// The piece of the text that holds a byte, from that byte on. Empty at the end.
+    pub fn text_from_byte(&self, byte: usize) -> &str {
+        if byte >= self.len_bytes() {
+            return "";
+        }
+        let (chunk, start, _, _) = self.rope.chunk_at_byte(byte);
+        &chunk[byte - start..]
+    }
+
+    /// The text between two bytes, in pieces. Both are clamped to the text.
+    pub fn byte_chunks(&self, bytes: std::ops::Range<usize>) -> impl Iterator<Item = &str> {
+        let end = bytes.end.min(self.len_bytes());
+        let start = bytes.start.min(end);
+        self.rope.byte_slice(start..end).chunks()
+    }
+
     fn line_start(&self, line: usize) -> usize {
         self.rope.line_to_char(line - 1)
     }
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p buffer`
Expect: all pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/buffer
git commit -m "feat(buffer): bytes of the text, for tree-sitter"
```

---

### Task 2: tree-sitter trees and highlights

**Files:**
- Create: `crates/syntax/src/language.rs`, `crates/syntax/src/highlight.rs`, `crates/syntax/src/syntax.rs`, `crates/syntax/examples/typing.rs`
- Modify: `crates/syntax/Cargo.toml`, `crates/syntax/src/lib.rs`, `Cargo.lock`
- Test: `crates/syntax/tests/syntax.rs` (new)

**Interfaces:**
- Consumes: the byte methods of `TextBuffer` (Task 1); `TextChange` and `TextBuffer::apply_edits` from `buffer`.
- Produces, from `syntax`:
  - `Language { Rust, TypeScript, Tsx, JavaScript, Json }` with `ALL`, `for_path(&Path) -> Option<Language>` and `name(self) -> &'static str`
  - `Highlight` (`Keyword`, `String`, `Escape`, `Comment`, `Number`, `Constant`, `Type`, `Function`, `Macro`, `Variable`, `Parameter`, `Property`, `Attribute`, `Label`, `Namespace`, `Tag`, `Operator`, `Punctuation`) with `from_capture(&str) -> Option<Highlight>`
  - `Span { chars: Range<usize>, highlight: Highlight }`: chars of a line, from 0
  - `MAX_LINE_CHARS: usize` (20,000)
  - `Syntax::new(Language)`, and on it `language()`, `is_parsed() -> bool`, `edited(&mut self, after: &TextBuffer, changes: &[TextChange])`, `reset(&mut self)`, `parse_job(&mut self, &TextBuffer) -> Option<ParseJob>`, `parsed(&mut self, Parsed)`, `highlights(&self, &TextBuffer, lines: Range<usize>) -> Vec<Vec<Span>>` (lines from 1, end not included) and `sexp(&self) -> Option<String>`
  - `ParseJob::run(self) -> Parsed`; both are `Send`

- [ ] **Step 1: Write the failing tests**

`crates/syntax/tests/syntax.rs` (new):

```rust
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
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p syntax`
Expect: build errors, `unresolved import buffer` and `unresolved imports syntax::Highlight, syntax::Language` …

- [ ] **Step 3: Implement**

Cargo adds the tree-sitter crates to `Cargo.lock`. The first build compiles the grammars' C code, a minute or two.

`crates/syntax/Cargo.toml`:

```diff
diff --git a/crates/syntax/Cargo.toml b/crates/syntax/Cargo.toml
index 2decb6c..c9cb158 100644
--- a/crates/syntax/Cargo.toml
+++ b/crates/syntax/Cargo.toml
@@ -9,3 +9,12 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+buffer.workspace = true
+tree-sitter = "0.27.3"
+# The grammars, with their own highlight queries. TypeScript's builds on JavaScript's.
+tree-sitter-javascript = "0.25.0"
+tree-sitter-json = "0.24.8"
+tree-sitter-rust = "0.24.2"
+tree-sitter-typescript = "0.23.2"
+# tree-sitter's query matches are a streaming iterator.
+streaming-iterator = "0.1.9"
```

`crates/syntax/examples/typing.rs` (new):

```rust
//! Whether highlighting keeps up while typing in a 5,000-line file. Each keystroke costs the UI
//! thread the edit of the tree and the highlights of the lines in view, which must fit in a frame
//! at 60 Hz. The parse runs on another thread and must be done before the next keystroke of a
//! fast typist, 80 ms later (150 words a minute): then the colors are never more than one
//! keystroke behind.
//!
//! Run: `cargo run --release -p syntax --example typing`

use std::time::{Duration, Instant};

use buffer::{Edit, Eol, Range, TextBuffer, TextChange};
use syntax::{Language, Syntax};

const LINES: usize = 5_000;
const FRAME: Duration = Duration::from_micros(16_667);
const KEYSTROKE: Duration = Duration::from_millis(80);
/// What is typed: a line of code, then Enter, five times over.
const TYPED: &str = "let total = values.iter().map(|v| v * 2).sum::<u32>();\n";
const VIEW_LINES: usize = 60;

fn main() {
    let rust = include_str!("../../editor/src/editor.rs");
    let typescript = "export class Point<T extends number> {\n  constructor(private readonly x: T, \
                      public y: T) {}\n  /** The length. */\n  length(): number {\n    return \
                      Math.sqrt(this.x * this.x + this.y * this.y); // root\n  }\n}\nconst p = \
                      new Point(3, 4);\nconsole.log(`length: ${p.length()}`);\n";
    let mut kept_up = true;
    for (language, sample) in [(Language::Rust, rust), (Language::TypeScript, typescript)] {
        kept_up &= measure(language, &repeat_to_lines(sample, LINES));
    }
    println!("{}", if kept_up { "keeps up" } else { "FALLS BEHIND" });
}

fn repeat_to_lines(sample: &str, lines: usize) -> String {
    sample
        .lines()
        .cycle()
        .take(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Types into the middle of the text. Returns whether it kept up.
fn measure(language: Language, text: &str) -> bool {
    let mut buffer = TextBuffer::new(text, Eol::Lf);
    let mut syntax = Syntax::new(language);
    let start = Instant::now();
    let job = syntax.parse_job(&buffer).expect("a first parse");
    syntax.parsed(job.run());
    let first = start.elapsed();

    let (mut line, mut column) = (LINES / 2, 1);
    let (mut ui, mut parse) = (Vec::new(), Vec::new());
    for _ in 0..5 {
        for c in TYPED.chars() {
            let at = Range::new(line, column, line, column);
            let applied = buffer
                .apply_edits(&[Edit::new(at, c.to_string())])
                .expect("an edit in the text");
            let changes: Vec<TextChange> = applied.into_iter().map(|edit| edit.change).collect();
            if c == '\n' {
                (line, column) = (line + 1, 1);
            } else {
                column += 1;
            }

            let start = Instant::now();
            syntax.edited(&buffer, &changes);
            let job = syntax.parse_job(&buffer).expect("a parse after an edit");
            let mut spent = start.elapsed();

            let start = Instant::now();
            let parsed = job.run();
            parse.push(start.elapsed());

            let start = Instant::now();
            syntax.parsed(parsed);
            let top = line.saturating_sub(VIEW_LINES / 2).max(1);
            std::hint::black_box(syntax.highlights(&buffer, top..top + VIEW_LINES));
            spent += start.elapsed();
            ui.push(spent);
        }
    }
    let ui = Times::of(ui);
    let parse = Times::of(parse);
    println!(
        "{language:?}, {LINES} lines, first parse {:.1} ms, {} keystrokes. UI thread: {ui}. \
         Parse: {parse}",
        ms(first),
        TYPED.len() * 5,
    );
    ui.worst < FRAME && parse.worst < KEYSTROKE
}

struct Times {
    median: Duration,
    p99: Duration,
    worst: Duration,
}

impl Times {
    fn of(mut times: Vec<Duration>) -> Times {
        times.sort();
        let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        Times {
            median: at(0.5),
            p99: at(0.99),
            worst: at(1.0),
        }
    }
}

impl std::fmt::Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "median {:.2} ms, p99 {:.2} ms, worst {:.2} ms",
            ms(self.median),
            ms(self.p99),
            ms(self.worst)
        )
    }
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
```

`crates/syntax/src/highlight.rs` (new):

```rust
//! What the parts of a line are, for their colors.

use std::ops::Range;

use buffer::TextBuffer;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, QueryCursor, TextProvider, Tree};

use crate::Language;

/// `editor.maxTokenizationLineLength` (default 20000): VS Code does not color the rest of a longer
/// line.
pub const MAX_LINE_CHARS: usize = 20_000;

/// What a part of the text is. The names follow tree-sitter's capture names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Highlight {
    Keyword,
    String,
    Escape,
    Comment,
    Number,
    Constant,
    Type,
    Function,
    Macro,
    Variable,
    Parameter,
    Property,
    Attribute,
    Label,
    Namespace,
    Tag,
    Operator,
    Punctuation,
}

impl Highlight {
    /// The highlight of a capture name, by its longest known prefix: `function.method.call` is a
    /// function. `None` for names without one, such as `embedded`.
    pub fn from_capture(name: &str) -> Option<Highlight> {
        const NAMES: &[(&str, Highlight)] = &[
            ("keyword", Highlight::Keyword),
            ("string.special.key", Highlight::Property),
            ("string.escape", Highlight::Escape),
            ("string", Highlight::String),
            ("escape", Highlight::Escape),
            ("comment", Highlight::Comment),
            ("number", Highlight::Number),
            ("constant.numeric", Highlight::Number),
            ("constant", Highlight::Constant),
            ("boolean", Highlight::Constant),
            ("type", Highlight::Type),
            ("constructor", Highlight::Type),
            ("function.macro", Highlight::Macro),
            ("function", Highlight::Function),
            ("method", Highlight::Function),
            ("variable.parameter", Highlight::Parameter),
            // `self` and `this` look like keywords, as in VS Code.
            ("variable.builtin", Highlight::Keyword),
            ("variable", Highlight::Variable),
            ("property", Highlight::Property),
            ("attribute", Highlight::Attribute),
            ("label", Highlight::Label),
            ("module", Highlight::Namespace),
            ("namespace", Highlight::Namespace),
            ("tag", Highlight::Tag),
            ("operator", Highlight::Operator),
            ("punctuation", Highlight::Punctuation),
        ];
        NAMES
            .iter()
            .filter(|(prefix, _)| {
                name == *prefix
                    || name
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with('.'))
            })
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(_, highlight)| *highlight)
    }
}

/// A part of a line with a highlight. Offsets count chars from the start of the line, from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub chars: Range<usize>,
    pub highlight: Highlight,
}

/// The highlights of `lines` (from 1, the end not included), one list per line, in order.
pub(crate) fn highlights(
    tree: &Tree,
    language: Language,
    buffer: &TextBuffer,
    lines: Range<usize>,
) -> Vec<Vec<Span>> {
    let lines = lines.start.max(1)..lines.end.min(buffer.line_count() + 1);
    if lines.is_empty() {
        return Vec::new();
    }
    let start = buffer.line_to_byte(lines.start);
    let end = buffer.line_to_byte(lines.end);
    let query = language.highlights();
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    cursor.set_byte_range(start..end);
    // (start, end, pattern, highlight) of each capture of a node.
    let mut captures = Vec::new();
    let mut found = cursor.captures(query, tree.root_node(), Text(buffer));
    while let Some((found, index)) = found.next() {
        let capture = found.captures()[*index];
        let range = capture.node.byte_range();
        let highlight = Highlight::from_capture(names[capture.index as usize]);
        captures.push((range.start, range.end, found.pattern_index, highlight));
    }
    // Outer nodes first, so inner ones are painted over them. For one node the last pattern
    // wins, as in tree-sitter's own highlighter.
    captures.sort_by_key(|&(start, end, pattern, _)| (start, std::cmp::Reverse(end), pattern));
    captures.dedup_by(|later, earlier| {
        let same = later.0 == earlier.0 && later.1 == earlier.1;
        if same {
            *earlier = *later;
        }
        same
    });

    let mut result = Vec::with_capacity(lines.len());
    for line in lines {
        let line_start = buffer.line_to_byte(line);
        let text = buffer.line_prefix(line, MAX_LINE_CHARS);
        let line_end = line_start + text.len();
        let mut paint: Vec<Option<Highlight>> = vec![None; text.len()];
        for &(start, end, _, highlight) in &captures {
            if end <= line_start || start >= line_end {
                continue;
            }
            let from = start.max(line_start) - line_start;
            let to = end.min(line_end) - line_start;
            paint[from..to].fill(highlight);
        }
        result.push(spans(&text, &paint));
    }
    result
}

/// The painted bytes of a line as spans of chars.
fn spans(text: &str, paint: &[Option<Highlight>]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (index, (byte, _)) in text.char_indices().enumerate() {
        let Some(highlight) = paint[byte] else {
            continue;
        };
        match spans.last_mut() {
            Some(last) if last.chars.end == index && last.highlight == highlight => {
                last.chars.end += 1;
            }
            _ => spans.push(Span {
                chars: index..index + 1,
                highlight,
            }),
        }
    }
    spans
}

/// The text of a node, for the `#match?` and `#eq?` of the queries.
struct Text<'a>(&'a TextBuffer);

impl<'a> TextProvider<&'a [u8]> for Text<'a> {
    type I = std::iter::Map<Box<dyn Iterator<Item = &'a str> + 'a>, fn(&'a str) -> &'a [u8]>;

    fn text(&mut self, node: Node) -> Self::I {
        let chunks: Box<dyn Iterator<Item = &'a str> + 'a> =
            Box::new(self.0.byte_chunks(node.byte_range()));
        chunks.map(str::as_bytes)
    }
}
```

`crates/syntax/src/language.rs` (new):

```rust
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
```

`crates/syntax/src/lib.rs`:

```diff
diff --git a/crates/syntax/src/lib.rs b/crates/syntax/src/lib.rs
index 2470986..4e6e94f 100644
--- a/crates/syntax/src/lib.rs
+++ b/crates/syntax/src/lib.rs
@@ -1 +1,9 @@
 //! Highlighting, folding, brackets and sticky scroll, from tree-sitter.
+
+mod highlight;
+mod language;
+mod syntax;
+
+pub use highlight::{Highlight, MAX_LINE_CHARS, Span};
+pub use language::Language;
+pub use syntax::{ParseJob, Parsed, Syntax};
```

`crates/syntax/src/syntax.rs` (new):

```rust
//! The syntax tree of a text, kept up to date while it is edited. Parsing runs elsewhere, on a
//! snapshot of the text ([`ParseJob`]); until it is done, the old tree, moved by the edits,
//! colors the text.

use std::ops::Range;

use buffer::{TextBuffer, TextChange};
use tree_sitter::{InputEdit, ParseOptions, Parser, Point, Tree};

use crate::Language;
use crate::highlight::{Span, highlights};

/// The tree of one text.
#[derive(Debug)]
pub struct Syntax {
    language: Language,
    /// The latest tree, moved by the edits since it was parsed.
    tree: Option<Tree>,
    /// The tree does not match the text: it needs a parse.
    stale: bool,
    /// A parse is running.
    running: bool,
    /// The edits since the running parse took its snapshot, for its tree. `None` when the text
    /// changed in a way that needs a whole new parse.
    since: Option<Vec<InputEdit>>,
}

/// A parse of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct ParseJob {
    language: Language,
    buffer: TextBuffer,
    old: Option<Tree>,
}

/// A finished parse, for [`Syntax::parsed`].
#[derive(Debug)]
pub struct Parsed {
    tree: Tree,
}

impl Syntax {
    /// Nothing is parsed until the first [`ParseJob`] is done.
    pub fn new(language: Language) -> Self {
        Self {
            language,
            tree: None,
            stale: true,
            running: false,
            since: Some(Vec::new()),
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether the tree matches the text.
    pub fn is_parsed(&self) -> bool {
        self.tree.is_some() && !self.stale
    }

    /// The text changed by `changes`, ordered by their place in the text. `after` is the text
    /// after them.
    pub fn edited(&mut self, after: &TextBuffer, changes: &[TextChange]) {
        let mut changes: Vec<&TextChange> = changes.iter().collect();
        changes.sort_by_key(|change| change.new_position);
        for change in changes {
            let edit = input_edit(after, change);
            if let Some(tree) = &mut self.tree {
                tree.edit(&edit);
            }
            if self.running
                && let Some(since) = &mut self.since
            {
                since.push(edit);
            }
        }
        self.stale = true;
    }

    /// The text changed everywhere, as when its line endings change: the next parse starts over.
    pub fn reset(&mut self) {
        self.tree = None;
        self.stale = true;
        if self.running {
            self.since = None;
        }
    }

    /// A parse of `buffer`, the text as it is now, unless the tree is up to date or a parse is
    /// running. Hand the result to [`Syntax::parsed`].
    pub fn parse_job(&mut self, buffer: &TextBuffer) -> Option<ParseJob> {
        if self.running || !self.stale {
            return None;
        }
        self.running = true;
        self.stale = false;
        self.since = Some(Vec::new());
        Some(ParseJob {
            language: self.language,
            // Cheap: a clone shares the text.
            buffer: buffer.clone(),
            old: self.tree.clone(),
        })
    }

    /// Takes the tree of a finished [`ParseJob`], moved by the edits made while it ran.
    pub fn parsed(&mut self, parsed: Parsed) {
        self.running = false;
        // The text changed everywhere meanwhile: the tree is of nothing now.
        let Some(edits) = self.since.take() else {
            self.stale = true;
            return;
        };
        let mut tree = parsed.tree;
        for edit in &edits {
            tree.edit(edit);
        }
        self.tree = Some(tree);
    }

    /// The highlights of `lines` (from 1, the end not included), one list per line. Empty lists
    /// before the first parse.
    pub fn highlights(&self, buffer: &TextBuffer, lines: Range<usize>) -> Vec<Vec<Span>> {
        match &self.tree {
            Some(tree) => highlights(tree, self.language, buffer, lines),
            None => vec![Vec::new(); lines.len()],
        }
    }

    /// The tree as an S-expression, for tests.
    pub fn sexp(&self) -> Option<String> {
        self.tree.as_ref().map(|tree| tree.root_node().to_sexp())
    }
}

impl ParseJob {
    /// Parses the snapshot, reusing what is the same in the old tree.
    pub fn run(self) -> Parsed {
        // The highlight query compiles once, in tens of milliseconds: here rather than when the
        // text is drawn.
        self.language.highlights();
        let mut parser = Parser::new();
        // The grammars are built with this tree-sitter, and a test sets each one.
        parser
            .set_language(&self.language.grammar())
            .expect("a grammar of this tree-sitter version");
        let buffer = &self.buffer;
        let mut read = |byte: usize, _: Point| buffer.text_from_byte(byte).as_bytes();
        let tree = parser
            .parse_with_options(&mut read, self.old.as_ref(), None::<ParseOptions>)
            // Only a cancelled parse gives no tree, and nothing cancels it.
            .expect("a parse without cancel");
        Parsed { tree }
    }
}

/// The edit of one change. `after` is the text after all changes of the edit; the changes before
/// this one are already applied to the tree, so its start is the same in both texts.
fn input_edit(after: &TextBuffer, change: &TextChange) -> InputEdit {
    let start_byte = after.char_to_byte(change.new_position);
    let start_position = point_at(after, start_byte);
    InputEdit {
        start_byte,
        old_end_byte: start_byte + change.old_text.len(),
        new_end_byte: start_byte + change.new_text.len(),
        start_position,
        old_end_position: advance(start_position, &change.old_text),
        new_end_position: advance(start_position, &change.new_text),
    }
}

fn point_at(buffer: &TextBuffer, byte: usize) -> Point {
    let line = buffer.byte_to_line(byte);
    Point::new(line - 1, byte - buffer.line_to_byte(line))
}

/// The point after `text` when it starts at `start`. Lines end as in the buffer: at `\r\n`, `\r`
/// or `\n`.
fn advance(start: Point, text: &str) -> Point {
    let mut point = start;
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' => {
                bytes.next_if_eq(&b'\n');
                point = Point::new(point.row + 1, 0);
            }
            b'\n' => point = Point::new(point.row + 1, 0),
            _ => point.column += 1,
        }
    }
    point
}
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p syntax`
Expect: 11 pass.

Then the "done when":

```powershell
cargo run --release -p syntax --example typing
```

Expect: one line per language, then `keeps up`. If it prints `FALLS BEHIND`, stop and report the numbers.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.lock crates/syntax
git commit -m "feat(syntax): tree-sitter trees and highlights for Rust, TypeScript, JavaScript and JSON"
```

---

### Task 3: The editor keeps the tree up to date

**Files:**
- Create: `crates/editor/src/highlighting.rs`
- Modify: `Cargo.toml`, `crates/editor/Cargo.toml`, `crates/editor/src/edit.rs`, `crates/editor/src/editor.rs`, `crates/editor/src/lib.rs`
- Test: `crates/editor/tests/highlighting.rs` (new)

**Interfaces:**
- Consumes: `Syntax`, `ParseJob`, `Parsed`, `Span`, `Language` (Task 2); `view_lines::can_wrap`, the test of text too large to wrap (P12).
- Produces, on `Editor`: `set_language(&mut self, Option<Language>)`, `language(&self) -> Option<Language>`, `parse_job(&mut self) -> Option<ParseJob>`, `parsed(&mut self, Parsed)`, `is_parsed(&self) -> bool` and `syntax_highlights(&self, lines: Range<usize>) -> Vec<Vec<Span>>`.

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/highlighting.rs` (new):

```rust
//! The editor keeps the syntax tree up to date through typing, undo and line ending changes.

mod common;

use buffer::{Eol, TextBuffer};
use common::{cur, open};
use editor::{Editor, EditorOptions};
use syntax::{Highlight, Language};

fn parse(editor: &mut Editor) {
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    assert!(editor.is_parsed());
}

/// The highlights of every line, as a fresh parse of the same text gives them.
#[track_caller]
fn assert_up_to_date(editor: &Editor) {
    let mut fresh = Editor::new(editor.buffer().clone(), EditorOptions::default());
    fresh.set_language(editor.language());
    parse(&mut fresh);
    let all = 1..editor.buffer().line_count() + 1;
    assert_eq!(
        editor.syntax_highlights(all.clone()),
        fresh.syntax_highlights(all)
    );
}

fn first_highlight(editor: &Editor, line: usize) -> Option<Highlight> {
    let spans = editor.syntax_highlights(line..line + 1);
    spans[0].first().map(|span| span.highlight)
}

#[test]
fn typing_and_undo_keep_the_colors_right() {
    let mut editor = open(&["fn a() {", "    1", "}"]);
    editor.set_language(Some(Language::Rust));
    parse(&mut editor);
    editor.set_selections(&[cur(2, 5)]);
    editor.type_text("// note\n    let s = \"x\";\n    ");
    parse(&mut editor);
    assert_eq!(first_highlight(&editor, 2), Some(Highlight::Comment));
    assert_up_to_date(&editor);
    editor.undo();
    parse(&mut editor);
    assert_up_to_date(&editor);
    editor.redo();
    parse(&mut editor);
    assert_up_to_date(&editor);
}

#[test]
fn a_change_of_line_endings_parses_again() {
    let mut editor = open(&["fn a() {}", "// b"]);
    editor.set_language(Some(Language::Rust));
    parse(&mut editor);
    editor.set_eol(Eol::CrLf);
    assert!(!editor.is_parsed());
    parse(&mut editor);
    assert_eq!(first_highlight(&editor, 2), Some(Highlight::Comment));
    assert_up_to_date(&editor);
    editor.undo();
    parse(&mut editor);
    assert_up_to_date(&editor);
}

#[test]
fn without_a_language_nothing_is_colored() {
    let mut editor = open(&["fn a() {}"]);
    assert_eq!(editor.parse_job().map(|_| ()), None);
    assert_eq!(editor.syntax_highlights(1..2), vec![Vec::new()]);
}

#[test]
fn text_too_large_to_color_is_not_colored_as_in_vs_code() {
    let text = "x\n".repeat(300_001);
    let mut editor = Editor::new(TextBuffer::new(&text, Eol::Lf), EditorOptions::default());
    editor.set_language(Some(Language::Rust));
    assert_eq!(editor.language(), None);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test highlighting`
Expect: build errors, `unresolved import syntax` (the editor does not depend on it yet).

- [ ] **Step 3: Implement**

`Cargo.toml`:

```diff
diff --git a/Cargo.toml b/Cargo.toml
index 43b5838..0a1efcf 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -22,6 +22,7 @@ encoding = { path = "crates/encoding" }
 settings = { path = "crates/settings" }
 ui = { path = "crates/ui" }
 state = { path = "crates/state" }
+syntax = { path = "crates/syntax" }
 
 # GPUI's Windows backend, patched: idle windows get no vsync ticks (P05). What changed, and when
 # to drop it: vendor/gpui_platform_windows/PATCHES.md.
```

`crates/editor/Cargo.toml`:

```diff
diff --git a/crates/editor/Cargo.toml b/crates/editor/Cargo.toml
index b976745..a22e9b7 100644
--- a/crates/editor/Cargo.toml
+++ b/crates/editor/Cargo.toml
@@ -10,6 +10,7 @@ workspace = true
 
 [dependencies]
 buffer.workspace = true
+syntax.workspace = true
 # JavaScript's regular expressions, as VS Code's find uses them.
 regress = "0.12.0"
 unicode-segmentation = "1.14.0"
```

`crates/editor/src/edit.rs`:

```diff
diff --git a/crates/editor/src/edit.rs b/crates/editor/src/edit.rs
index 4786050..24fc91a 100644
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -191,6 +191,7 @@ impl Editor {
             self.auto_whitespace.clear();
             self.set_cursors_after_edit(after);
             self.view.text_changed(self.model.buffer(), &pushed.edits);
+            self.syntax_edited(&pushed.edits);
             self.find_text_changed(&old, &pushed.edits);
         }
     }
@@ -241,6 +242,7 @@ impl Editor {
     pub fn set_eol(&mut self, eol: Eol) {
         let old = self.buffer().clone();
         if self.model.push_eol(eol) {
+            self.syntax_reset();
             self.find_text_changed(&old, &[]);
         }
     }
@@ -269,8 +271,10 @@ impl Editor {
         if outcome.eol_changed {
             // The step's edits may count other line endings than the text has now.
             self.view.rebuild(self.model.buffer());
+            self.syntax_reset();
         } else {
             self.view.text_changed(self.model.buffer(), &outcome.edits);
+            self.syntax_edited(&outcome.edits);
             self.find_text_changed(old, &outcome.edits);
         }
     }
```

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index 6f95ce0..c8b1417 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -2,6 +2,7 @@
 //! `src/vs/editor/contrib/cursorUndo/browser/cursorUndo.ts`. The other modules add the commands.
 
 use buffer::{Position, Selection, TextBuffer, TextModel};
+use syntax::Syntax;
 
 use crate::EditorOptions;
 use crate::column_select::ColumnSelect;
@@ -48,6 +49,8 @@ pub struct Editor {
     word_wrap_override: Option<WordWrap>,
     /// Over this many characters, a change of the search waits. Smaller in tests.
     pub(crate) large_text: usize,
+    /// The syntax tree, for the colors.
+    pub(crate) syntax: Option<Syntax>,
 }
 
 impl Editor {
@@ -69,6 +72,7 @@ impl Editor {
             view: ViewLines::default(),
             word_wrap_override: None,
             large_text: crate::find::LARGE_TEXT,
+            syntax: None,
         }
     }
 
```

`crates/editor/src/highlighting.rs` (new):

```rust
//! The syntax tree of the text, for its colors. The editor keeps the tree up to date with every
//! edit; parsing runs where the caller wants it, on a [`ParseJob`].

use std::ops::Range;

use buffer::AppliedEdit;
use syntax::{Language, ParseJob, Parsed, Span, Syntax};

use crate::Editor;

impl Editor {
    /// Colors the text as `language`, or not at all. Not for text too large to color, as in VS
    /// Code (`isTooLargeForTokenization`).
    pub fn set_language(&mut self, language: Option<Language>) {
        let colored = language.filter(|_| crate::view_lines::can_wrap(self.buffer()));
        self.syntax = colored.map(Syntax::new);
    }

    /// The language the text is colored as.
    pub fn language(&self) -> Option<Language> {
        self.syntax.as_ref().map(Syntax::language)
    }

    /// A parse of the text as it is now, if the tree needs one and none is running. Hand the
    /// result to [`Editor::parsed`].
    pub fn parse_job(&mut self) -> Option<ParseJob> {
        let buffer = self.model.buffer();
        self.syntax.as_mut()?.parse_job(buffer)
    }

    /// Takes the tree of a finished parse.
    pub fn parsed(&mut self, parsed: Parsed) {
        if let Some(syntax) = &mut self.syntax {
            syntax.parsed(parsed);
        }
    }

    /// Whether the tree matches the text.
    pub fn is_parsed(&self) -> bool {
        self.syntax.as_ref().is_some_and(Syntax::is_parsed)
    }

    /// The colors of `lines` (from 1, the end not included), one list per line. Empty without a
    /// language, and before the first parse.
    pub fn syntax_highlights(&self, lines: Range<usize>) -> Vec<Vec<Span>> {
        match &self.syntax {
            Some(syntax) => syntax.highlights(self.buffer(), lines),
            None => vec![Vec::new(); lines.len()],
        }
    }

    /// The text changed by `edits`.
    pub(crate) fn syntax_edited(&mut self, edits: &[AppliedEdit]) {
        if let Some(syntax) = &mut self.syntax {
            let changes: Vec<_> = edits.iter().map(|edit| edit.change.clone()).collect();
            syntax.edited(self.model.buffer(), &changes);
        }
    }

    /// The text changed everywhere: its line endings.
    pub(crate) fn syntax_reset(&mut self) {
        if let Some(syntax) = &mut self.syntax {
            syntax.reset();
        }
    }
}
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 7aff8b9..c48f2de 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -11,6 +11,7 @@ mod edit;
 mod editor;
 mod find;
 mod guess;
+mod highlighting;
 mod indent;
 mod layout;
 mod motion;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor`
Expect: all pass, among them the 4 of `highlighting.rs`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml Cargo.lock crates/editor
git commit -m "feat(editor): keep the syntax tree up to date while editing"
```

---

### Task 4: Color the text, parsing in the background

**Files:**
- Create: `crates/ui/src/editor_syntax.rs`
- Modify: `crates/ui/Cargo.toml`, `crates/ui/src/editor_view.rs`, `crates/ui/src/editor_mouse.rs`, `crates/ui/src/files.rs`, `crates/ui/src/lib.rs`
- Test: `crates/ui/src/editor_syntax/tests.rs` (new)

**Interfaces:**
- Consumes: the `Editor` methods of Task 3; `Highlight`, `Language`, `Span` (Task 2); `colors::SYNTAX_*`.
- Produces: `EditorView::set_language(&mut self, Option<Language>, cx)` and `EditorView::parse(&mut self, cx)` (crate-private, called from `render`); `EditorView::shape_row(&self, row, spans: &[Span], window)`; `editor_syntax::color(Highlight) -> u32`, `editor_syntax::colored(row, text, display_len, spans, tab_size) -> Vec<(usize, u32)>` and `editor_syntax::runs(…, font) -> Vec<TextRun>`.

- [ ] **Step 1: Write the failing tests**

`crates/ui/src/editor_syntax/tests.rs` (new):

```rust
use std::fs;
use std::sync::Arc;

use backend::LocalBackend;
use editor::ViewRow;
use gpui::TestAppContext;
use syntax::{Highlight, Language, Span};
use tempfile::tempdir;

use super::colored;
use crate::colors::{EDITOR_FG, SYNTAX_COMMENT, SYNTAX_KEYWORD};
use crate::shell::Shell;

fn row(start_column: usize, end_column: usize, indent: usize) -> ViewRow {
    ViewRow {
        line: 1,
        index: usize::from(start_column > 1),
        start_column,
        end_column,
        indent,
        start_visible: start_column - 1,
    }
}

fn keyword(chars: std::ops::Range<usize>) -> Span {
    Span {
        chars,
        highlight: Highlight::Keyword,
    }
}

#[test]
fn a_row_gets_the_colors_of_its_parts() {
    let spans = [keyword(0..3)];
    assert_eq!(
        colored(&row(1, 6, 0), "let x", 5, &spans, 4),
        [(3, SYNTAX_KEYWORD), (2, EDITOR_FG)]
    );
}

#[test]
fn tabs_are_drawn_as_spaces_in_the_color_of_their_part() {
    let spans = [keyword(1..3)];
    assert_eq!(
        colored(&row(1, 4, 0), "\tfn", 6, &spans, 4),
        [(4, EDITOR_FG), (2, SYNTAX_KEYWORD)]
    );
}

#[test]
fn a_wrapped_row_gets_the_colors_of_its_part_of_the_line() {
    // "abcd efgh" wraps after "abcd ", the second row indented by two.
    let spans = [keyword(0..7)];
    assert_eq!(
        colored(&row(6, 10, 2), "  efgh", 6, &spans, 4),
        [(2, EDITOR_FG), (2, SYNTAX_KEYWORD), (2, EDITOR_FG)]
    );
}

#[gpui::test]
fn a_rust_file_is_colored_and_stays_colored_while_typing(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("main.rs");
    fs::write(&path, "fn main() {\n}\n").unwrap();
    cx.update(crate::keymap::install);
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.open(path, window, cx);
        shell
    });
    cx.run_until_parked();
    let first = |cx: &mut gpui::VisualTestContext, line: usize| {
        shell.read_with(cx, |shell, cx| {
            let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
            assert_eq!(editor.language(), Some(Language::Rust));
            assert!(editor.is_parsed());
            let spans = editor.syntax_highlights(line..line + 1);
            spans[0].first().map(|span| span.highlight)
        })
    };
    assert_eq!(first(cx, 1), Some(Highlight::Keyword));
    cx.simulate_keystrokes("down");
    cx.simulate_input("// a note\n");
    cx.run_until_parked();
    assert_eq!(first(cx, 2), Some(Highlight::Comment));
    assert_eq!(super::color(Highlight::Comment), SYNTAX_COMMENT);
}

#[gpui::test]
fn a_text_file_is_not_colored(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("notes.txt");
    fs::write(&path, "fn main() {}").unwrap();
    cx.update(crate::keymap::install);
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.open(path, window, cx);
        shell
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, cx| {
        let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
        assert_eq!(editor.language(), None);
    });
}
```

The tests are a module of `editor_syntax.rs`, which does not exist yet. Create it with only these two lines:

```rust
#[cfg(test)]
mod tests;
```

Then add the line `mod editor_syntax;` after `mod editor_shapes;` in the crate root, `lib.rs`.

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui editor_syntax`
Expect: build errors: `unresolved import syntax`, and `colored` and `color` not found in `super`.

- [ ] **Step 3: Implement**

Replace the two lines of `editor_syntax.rs` with the whole file below.

`crates/ui/Cargo.toml`:

```diff
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index 4ef8088..e9e8036 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -17,6 +17,7 @@ gpui.workspace = true
 gpui_platform.workspace = true
 settings.workspace = true
 state.workspace = true
+syntax.workspace = true
 raw-window-handle = "0.6.2"
 windows-sys = { version = "0.101.0", features = [
     "Win32_Foundation",
```

`crates/ui/src/editor_mouse.rs`:

```diff
diff --git a/crates/ui/src/editor_mouse.rs b/crates/ui/src/editor_mouse.rs
index b5065cf..34d54a6 100644
--- a/crates/ui/src/editor_mouse.rs
+++ b/crates/ui/src/editor_mouse.rs
@@ -79,7 +79,7 @@ impl EditorView {
     /// The view column nearest to a distance from the start of a row.
     fn column_at(&self, row: &ViewRow, x: Pixels, window: &Window) -> usize {
         let tab_size = self.editor.options().tab_size;
-        let Some((text, shaped)) = self.shape_row(row, window) else {
+        let Some((text, shaped)) = self.shape_row(row, &[], window) else {
             return row.min_column();
         };
         if x <= px(0.0) {
```

`crates/ui/src/editor_syntax.rs` (new):

```rust
//! The colors of the text: the syntax tree is parsed again on a background thread after each
//! change, and the rows in view get the colors of their parts.

use editor::{ViewRow, display_offset_from};
use gpui::{Context, TextRun, prelude::*};
use syntax::{Highlight, Language, Span};

use crate::colors;
use crate::editor_font::EditorFont;
use crate::editor_view::EditorView;

#[cfg(test)]
mod tests;

impl EditorView {
    /// Colors the text as `language`, or not at all.
    pub fn set_language(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        self.editor.set_language(language);
        self.parsing = None;
        self.parse(cx);
    }

    /// Parses the text in the background if its tree is not up to date, and draws again when the
    /// tree is. Until then the old tree, moved by the edits, colors the text.
    pub(crate) fn parse(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.editor.parse_job() else {
            return;
        };
        self.parsing = Some(cx.spawn(async move |view, cx| {
            let parsed = cx.background_spawn(async move { job.run() }).await;
            // Fails only when the editor is gone.
            let _ = view.update(cx, |view, cx| {
                view.editor.parsed(parsed);
                view.parsing = None;
                // Drawing parses again if the text changed meanwhile.
                cx.notify();
            });
        }));
    }
}

/// The color of a part of the text.
pub fn color(highlight: Highlight) -> u32 {
    match highlight {
        Highlight::Keyword => colors::SYNTAX_KEYWORD,
        Highlight::String => colors::SYNTAX_STRING,
        Highlight::Escape => colors::SYNTAX_ESCAPE,
        Highlight::Comment => colors::SYNTAX_COMMENT,
        Highlight::Number => colors::SYNTAX_NUMBER,
        Highlight::Constant | Highlight::Label => colors::SYNTAX_CONSTANT,
        Highlight::Type => colors::SYNTAX_TYPE,
        Highlight::Function => colors::SYNTAX_FUNCTION,
        Highlight::Macro => colors::SYNTAX_MACRO,
        Highlight::Variable => colors::SYNTAX_VARIABLE,
        Highlight::Parameter => colors::SYNTAX_PARAMETER,
        Highlight::Property => colors::SYNTAX_PROPERTY,
        Highlight::Attribute => colors::SYNTAX_ATTRIBUTE,
        Highlight::Namespace => colors::SYNTAX_NAMESPACE,
        Highlight::Tag => colors::SYNTAX_TAG,
        Highlight::Operator => colors::SYNTAX_OPERATOR,
        Highlight::Punctuation => colors::SYNTAX_PUNCTUATION,
    }
}

/// The text runs of a row: `text` is the row's text, `display_len` the length of what is drawn
/// for it, and `spans` the colors of its line.
pub fn runs(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
    font: &EditorFont,
) -> Vec<TextRun> {
    colored(row, text, display_len, spans, tab_size)
        .into_iter()
        .map(|(len, color)| font.run(len, color))
        .collect()
}

/// The colors of a row as (bytes of the drawn text, color), in order.
pub fn colored(
    row: &ViewRow,
    text: &str,
    display_len: usize,
    spans: &[Span],
    tab_size: usize,
) -> Vec<(usize, u32)> {
    // A column of the line as a byte of the drawn row. Its first column is the row's start, after
    // the indentation of a wrapped row.
    let byte = |char: usize| {
        let column = (char + 1).max(row.start_column) - (row.start_column - 1) + row.indent;
        display_offset_from(text, tab_size, row.start_visible, column).min(display_len)
    };
    let mut runs = Vec::new();
    let mut at = 0;
    for span in spans {
        let (start, end) = (byte(span.chars.start), byte(span.chars.end));
        if end <= start || end <= at {
            continue;
        }
        let start = start.max(at);
        if start > at {
            runs.push((start - at, colors::EDITOR_FG));
        }
        runs.push((end - start, color(span.highlight)));
        at = end;
    }
    if at < display_len {
        runs.push((display_len - at, colors::EDITOR_FG));
    }
    runs
}
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 66f927b..7d09eb6 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -14,15 +14,17 @@ use gpui::{
     App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
     ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement,
     KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
-    ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign, Window, canvas, div, fill,
-    point, prelude::*, px, rgb, rgba, size,
+    ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign, TextRun, Window, canvas,
+    div, fill, point, prelude::*, px, rgb, rgba, size,
 };
+use syntax::Span;
 
 use crate::colors;
 use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_mouse::Selecting;
 use crate::editor_shapes::{Strip, selection_quads};
+use crate::editor_syntax;
 use crate::find_widget::{self, FindFields};
 use crate::keymap::RunCommand;
 
@@ -113,6 +115,8 @@ pub struct EditorView {
     pub find_fields: FindFields,
     /// The selections before a find command, to see whether it moved them.
     pub find_selections: Option<Vec<Selection>>,
+    /// The parse of the text that runs in the background.
+    pub(crate) parsing: Option<Task<()>>,
 }
 
 /// Everything one frame paints.
@@ -156,6 +160,7 @@ impl EditorView {
             blink: None,
             find_fields: FindFields::new(cx),
             find_selections: None,
+            parsing: None,
         }
     }
 
@@ -249,6 +254,7 @@ impl EditorView {
         };
         // The matches change with the text; search again before they are drawn.
         self.editor.refresh_find();
+        let colored = self.editor.syntax_highlights(lines_in_view.clone());
         // A range from the row it starts in to the row it ends in.
         let to_rows = |range: &Range| {
             let start = self.editor.to_view(range.start, Affinity::Right);
@@ -302,7 +308,10 @@ impl EditorView {
                 frame.numbers.push((origin, number));
             }
             // Without a font there is no row, but the font is there by now.
-            let Some((text, shaped)) = self.shape_row(&view_row, window) else {
+            let spans = colored
+                .get(line.wrapping_sub(lines_in_view.start))
+                .map_or(&[][..], Vec::as_slice);
+            let Some((text, shaped)) = self.shape_row(&view_row, spans, window) else {
                 continue;
             };
             width = width.max(f64::from(shaped.width().as_f32()));
@@ -437,20 +446,28 @@ impl EditorView {
     }
 
     /// A row as it is drawn, and the part of its text that is: the indentation of a wrapped row
-    /// as spaces, and the part of the line in the row.
-    pub fn shape_row(&self, row: &ViewRow, window: &Window) -> Option<(String, ShapedLine)> {
+    /// as spaces, and the part of the line in the row. `spans` color the line; the colors do not
+    /// change where things are.
+    pub fn shape_row(
+        &self,
+        row: &ViewRow,
+        spans: &[Span],
+        window: &Window,
+    ) -> Option<(String, ShapedLine)> {
         let font = self.font.as_ref()?;
         // One more than is drawn, so the cut shows.
         let text = self.editor.view_row_text(row, MAX_LINE_CHARS + 1);
-        let display = display_text_from(&text, self.editor.options().tab_size, row.start_visible);
-        let shaped = shape(display, font, colors::EDITOR_FG, window);
+        let tab_size = self.editor.options().tab_size;
+        let display = display_text_from(&text, tab_size, row.start_visible);
+        let runs = editor_syntax::runs(row, &text, display.len(), spans, tab_size, font);
+        let shaped = shape_runs(display, font, &runs, window);
         Some((text, shaped))
     }
 
     /// How far a place in the rows is from the start of its row, and the width of that row.
     fn x_at(&self, at: ViewPosition, window: &Window) -> (f64, f64) {
         let row = self.editor.view_row(at.row);
-        let Some((text, shaped)) = self.shape_row(&row, window) else {
+        let Some((text, shaped)) = self.shape_row(&row, &[], window) else {
             return (0.0, 0.0);
         };
         let tab_size = self.editor.options().tab_size;
@@ -769,11 +786,14 @@ fn cursor_bounds(
 
 /// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
 fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
-    let text = SharedString::from(text);
     let run = font.run(text.len(), color);
+    shape_runs(text, font, &[run], window)
+}
+
+fn shape_runs(text: String, font: &EditorFont, runs: &[TextRun], window: &Window) -> ShapedLine {
     window
         .text_system()
-        .shape_line(text, font.size, &[run], None)
+        .shape_line(SharedString::from(text), font.size, runs, None)
 }
 
 fn paint(
@@ -971,6 +991,7 @@ impl Render for EditorView {
             self.selecting = None;
             self.restart_blink(cx);
         }
+        self.parse(cx);
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
```

`crates/ui/src/files.rs`:

```diff
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index eb7540a..e2c5ea5 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -17,6 +17,7 @@ use gpui::{
     Subscription, Task, WeakEntity, Window, prelude::*,
 };
 use state::Resource;
+use syntax::Language;
 
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
@@ -234,7 +235,12 @@ impl Shell {
         cx: &mut Context<Self>,
     ) -> Entity<EditorView> {
         let options = self.settings.editor.clone();
-        let view = cx.new(|cx| EditorView::new(loaded.buffer, options, cx));
+        let language = path.as_deref().and_then(Language::for_path);
+        let view = cx.new(|cx| {
+            let mut view = EditorView::new(loaded.buffer, options, cx);
+            view.set_language(language, cx);
+            view
+        });
         let focus = view.focus_handle(cx);
         window.focus(&focus, cx);
         let version = view.read(cx).editor.alternative_version();
```


- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass, among them the 5 of `editor_syntax::tests`.

Then look at it: `cargo run -p app -- crates/syntax/src/syntax.rs`. Comments, types, attributes and keywords have their colors; typing a `"` colors the rest of the file as a string at once, and closing it puts the colors back.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.lock crates/ui
git commit -m "feat(ui): color the text, parsing in the background"
```

---

### Task 5: Review, measure, update the documents, open and merge the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, this plan ("Changes made while building")

**Interfaces:**
- Consumes: the app from Task 4; `crates/syntax/examples/typing.rs` (Task 2); the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07; `D:\bench\p12.json`.
- Produces: the measured P14 row, and the merged PR.

- [ ] **Step 1: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test that fails first, and record it under "Changes made while building". Check a finding against tree-sitter's and VS Code's behaviour before acting on it.

- [ ] **Step 2: The "done when", and scrolling**

Run `cargo run --release -p syntax --example typing` three times. Expect `keeps up` every time; note the worst numbers of each language.

Run `cargo run --release -p ui --example scroll` three times. Expect `smooth` every time.

- [ ] **Step 3: Measure startup and idle use**

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p14.jsonl
& $bench idle --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p14.jsonl
& $bench report D:\bench\results\p14.jsonl
```

The scenario opens a Rust file, so it is now colored. Expect: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P13 had 567 ms, 68 MiB and 0.50 %. The idle runs take about 21 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P13" row, with the measured values:

```markdown
| Our app, P14 (tree-sitter, a colored Rust file) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the design document's "Syntax and looks" section, after the "Highlighting" bullet, add:

```markdown
- **Highlighting, as built in P14:** the grammar crates' own highlight queries, the last matching pattern winning as in `tree-sitter-highlight`; only the lines in view are highlighted, when drawn. Typing into 5,000 lines costs the UI thread under 2 ms a keystroke; a parse takes under 40 ms, so the colors are at most one keystroke behind.
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Syntax colors for Rust, TypeScript, JavaScript and JSON, from tree-sitter, parsed in the background while you type
```

- Replace "**Next:** syntax highlighting with tree-sitter." with "**Next:** VS Code color themes."
- In the performance table, put the new startup, memory and CPU.
- In the roadmap, set M2 to "In progress: 1 of 6 phases done".

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1; pwsh -NoProfile -File scripts/check-hot-exit.ps1`.

- [ ] **Step 6: Commit, push, open the PR, merge**

```powershell
git add README.md docs
git commit -m "docs: record the P14 tree-sitter decisions and measurements"
git push -u origin feat/p14-tree-sitter
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the decisions above, and the measurements. Wait for CI (fmt, linux, windows, deny, advisories). When it passes, squash-merge with the title "P14: tree-sitter (#<number>)", delete the branch, and pull `main`.

---

## Done when

- Rust, TypeScript, JavaScript and JSON files are colored from tree-sitter, and other files are not.
- After every edit, undo and change of line endings the colors match a fresh parse of the text (the tests of Tasks 2 and 3).
- `crates/syntax/examples/typing.rs` prints `keeps up`: typing into 5,000 lines takes the UI thread less than a frame a keystroke, and each parse is done before the next keystroke.
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **P15 (color themes):** VS Code themes, and the mapping of captures to TextMate scopes, which replaces the palette's syntax colors.
- **P16, P17, P18:** folding, brackets and sticky scroll, from the same tree.
- **Language mode:** choosing the language of a file by hand, `files.associations`, and the language in the status bar (P20).
- **More languages**, and languages inside others (`injections.scm`: regular expressions in JavaScript, Rust macros): later, as grammars are added.
- **Semantic tokens** from language servers (M5).

## Changes made while building

- Builds ran in the Visual Studio dev shell (`msvcrt.lib` and the C compiler for the grammars).
- Task 4 Step 1 said the module lines went into `lib.rs`; it now says they make `editor_syntax.rs`, and `lib.rs` gets only `mod editor_syntax;`.
- The review found that a minified file, one very long line, stalled every frame. Both causes are fixed with a test that failed first:
  - `Syntax::highlights` queried whole lines and walked every capture for every line: 2 s for one line of 600,000 numbers in a debug build. It now queries each line only up to its 20,000th char and paints a capture only on its own lines: 0.13 s in debug, 15 ms in release. It also keeps the highlights of the last lines asked for until the tree changes, as a view draws the same lines many times.
  - The color runs of a row worked out the display text of each span's prefix again, which is quadratic in the length of the row. `display_offsets_from` (in `editor`) now works out all offsets of a row in one pass.
- The design document's highlighting bullet gives the worst numbers of all runs: under 4 ms and under 50 ms, not the 2 ms and 40 ms written while planning. It also names the 20,000-char cut.

## Self-review (2026-12-18)

1. **Spec coverage.** "Incremental parsing on a background thread": Tasks 2 (edits move the tree, a job parses from it) and 4 (the job runs on the background executor). "TypeScript, Rust, JSON": Task 2, plus JavaScript. "Highlighting keeps up while typing in a 5k-line file": `crates/syntax/examples/typing.rs` (Task 2), run again in Task 5.
2. **Placeholders.** Only the `<…>` values in Task 5 Step 4, which are measured in Step 3.
3. **Names.** The code blocks were generated from the four task commits, each of which was built and linted; the last was tested (762 tests, clippy clean) and run in the app, so the names in them match. The Interfaces blocks were checked against them.
4. **Order.** Each task needs only the ones before it: 2 uses 1's byte methods, 3 uses 2's `Syntax`, 4 uses 3's `Editor` methods.
