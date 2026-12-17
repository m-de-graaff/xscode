# P11 Find and Replace Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Ctrl+F and Ctrl+H find and replace in the open file as VS Code does, with regular expressions, match case, whole word, preserve case and Find in Selection, and the results are the same as VS Code's on a recorded corpus.

**Architecture:** The `editor` crate gets three ports of VS Code: `search.rs` finds matches in a `TextBuffer` (`textModelSearch.ts`), `replace.rs` builds the replace text (`replacePattern.ts`), and `find.rs` holds the find state, the matches and the commands (`findState.ts`, `findModel.ts`, `findController.ts`). In `ui`, `text_field.rs` is a one-line text box whose text is an `Editor`, and `find_widget.rs` draws the widget at the top right of the editor and runs the find commands. A recorder in `scripts/find-corpus` runs 368 searches through VS Code itself, and a test runs the same through `editor` and compares.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer`, `editor` and `settings` crates. New dependency, reviewed in `docs/reference/crates.md`: `regress` 0.12.0. `serde_json` 1.0.157 is already in `Cargo.lock`; `editor` takes it for its tests only. The corpus is recorded with VS Code 1.150.0 in `D:\bench\vscode-1.150.0`.

**Design source:** `docs/design/XSCode design document.md`: P11 row ("In-file find and replace, regex, case, whole word, in selection" / "Matches VS Code on a test corpus"), Features ("find/replace (regex, case, whole word, in selection)"), Tech stack ("Regex").

## Decisions made while planning

From the design document, VS Code's source and the recorded corpus. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **Which regular expressions** | `regress`, which implements JavaScript's. VS Code searches with JavaScript's `RegExp` and the flags `g`, `i`, `m` and `u`, so `regress` gives the same matches, groups and errors, also for lookbehind and `\p{…}`. The design document names `regex` and `fancy-regex`; both differ from JavaScript in syntax and in what `^`, `$`, `\b` and `\w` mean. `fancy-regex` is no longer needed. |
| Columns | Count characters (code points), as everywhere in `editor`. VS Code counts UTF-16 units. The recorder converts VS Code's columns, so `😀` is one column in both. |
| When matches are found again after an edit | Before the editor is drawn next, and at the start of every find command. VS Code waits 100 ms after an edit. The result is the same; only the moment differs. |
| Find in Selection after an edit | The scope moves and grows with the text, as VS Code's decoration does. |
| The cursors after Replace | The primary cursor as in VS Code. Other cursors move with their text; VS Code leaves their numbers as they were. |
| Replace All with 19 999 matches or more | Done as with fewer. VS Code then replaces in the whole text at once and ignores whole word; that path is not ported. |
| Ctrl+Shift+L with the find widget | Ported (#5400, left from P08): with the keyboard in the widget and a regular expression in it, Ctrl+Shift+L selects its matches. Ctrl+D does not use the widget's search; that needs VS Code's `editor.selectedTextMatchMode`, which is new and not in this phase. |
| The text box | Its own small view, `text_field.rs`, with an `Editor` as its text: the keys of the editor move, select, delete, undo and use the clipboard in it. Up and Down do nothing (VS Code goes through the history of searches). A pasted line break stays and shows as `⏎`; typing one is not possible. |
| Which keys work in the widget | The editor's text keys (`textInputFocus`), and the find keys with VS Code's when-clauses. `editorFocus` is true in the widget, `editorTextFocus` only in the text. Tab goes from the find input to the replace input, and Shift+Tab back. |
| Ctrl+F and Ctrl+H elsewhere in the window | Work on the open editor, through `editorIsOpen`, as in VS Code. |
| Settings | `editor.find.cursorMoveOnType`, `findOnType`, `seedSearchStringFromSelection`, `autoFindInSelection`, `loop` and `closeOnResult`, also as one `"editor.find": {…}` object. |
| What is kept between runs | Nothing. VS Code keeps match case, whole word, regex and preserve case per workspace; workspaces come in P21. |
| Look | VS Code's sizes (419 px wide, rows of 33 px, inputs of 221 px, the count at least 69 px). Colours from `colors.rs`: matches in `EDITOR_SEARCH_MATCH`, the current one in `EDITOR_SEARCH_MATCH_ACTIVE`, the scope of Find in Selection in `EDITOR_SELECTION_INACTIVE`. Lucide's icons, as the caption buttons have. |
| The corpus | 368 cases: 50 searches (21 plain, 29 regular expressions, with case, whole word and preserve case) on 7 texts, among them CRLF, emoji, `ß`, `İ`, `Σ` and combining accents; 12 with Find in Selection, 6 from a selection. For each: the matches Alt+Enter selects, four times F3 and four times Shift+F3, and the text after Replace All. VS Code's results are committed, so the test needs no VS Code. |

## VS Code tests not ported

- `findController.test.ts`: the two tests of the macOS find clipboard, and `matchCase`, `wholeWord` and "toggling options is saved", which test the options kept per workspace.
- `multicursor.test.ts`: the suites "Selected text occurrence matching", "Selected text occurrence matching highlights" and "Find state disassociation", for `editor.selectedTextMatchMode`. #26393 needs word wrap (P12).
- Two controller tests are adapted, and say why: #41027 (VS Code's test relies on storage that an earlier test filled) and "listens to model content changes" (VS Code clears the matches and finds them 100 ms later).
- `findModel.test.ts` runs each test twice in VS Code, once more with a piece tree split in chunks. There is one text buffer here, so once.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `buffer`, `editor` and `settings` stay UI-free and build on Linux.
- The UI thread never waits for a file.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- Many files have their tests at the bottom. Such a file is made in two steps: first the tests, and then the code that goes above them, with one empty line between the two.
- Cargo updates `Cargo.lock` on the first build after a `Cargo.toml` change. Commit it with the task.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `fe1a384`. |
| `crates/editor` | Ctrl+D and Ctrl+Shift+L search line by line for the exact text (`multi_cursor.rs`). No find. `Editor::set_cursors` and `Editor::push` are the places where cursors and text change. |
| `crates/ui` | `commands.rs` has the table of commands; `editor_view.rs` adds `editorFocus`, `editorTextFocus`, `inputFocus` and `textInputFocus` always. `colors.rs` has `EDITOR_SEARCH_MATCH` and `EDITOR_SEARCH_MATCH_ACTIVE`. `icons/LICENSE-LUCIDE` is there. |
| `regress` | Not in `Cargo.lock`. `cargo deny` accepts it without a change to `deny.toml`. |
| VS Code | Source at `.opensrc/vscode`, tag 1.150.0. The release zip in `D:\bench\vscode-1.150.0` runs the recorder. |
| Code in this plan | Built and run outside the repo, then split into the five task commits: at each task, the tests alone fail as the plan says, and with the code the workspace tests pass and clippy is clean. The code blocks were then taken out of this document and applied to `main` in order, with the recorded corpus: the result was the same as the tested code, and its 652 tests passed and clippy was clean. `cargo fmt --check`, `cargo deny` and the boundary check passed too. The recorder ran twice and gave the same 368 results, without errors. Not tried: the widget in the app with real key presses and an input method, the tests on Linux, and the benchmarks. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/editor/src/search.rs` | Create | Matches in a text buffer: plain, whole word, regular expressions over lines or across them |
| `crates/editor/src/replace.rs` | Create | The replace text: `$1`, `$&`, `\n`, `\u`, `\U`, `\l`, `\L`, preserve case |
| `crates/editor/src/options.rs`, `crates/settings/src/values.rs` | Modify | The `editor.find.*` settings |
| `crates/editor/src/find.rs` | Create | Find state, matches, next and previous, replace, select all, Find in Selection, the find commands |
| `crates/editor/src/editor.rs`, `edit.rs`, `multi_cursor.rs`, `lib.rs` | Modify | Tell find about edits and cursor moves; replace edits; Ctrl+Shift+L with the widget's regex |
| `scripts/find-corpus/` | Create | Runs the corpus through VS Code |
| `crates/editor/tests/corpus/` | Create (recorded) | The cases, and what VS Code did |
| `crates/ui/src/text_field.rs` | Create | A one-line text box |
| `crates/ui/src/find_widget.rs` | Create | The widget, and the find commands for keys |
| `crates/ui/src/editor_view.rs`, `commands.rs`, `shell.rs`, `lib.rs` | Modify | Matches drawn, context keys, Ctrl+F from anywhere |
| `crates/settings/src/default_keybindings.json` | Modify | VS Code's find keys |
| `crates/editor/tests/search.rs`, `replace.rs`, `find_model.rs`, `find_controller.rs`, `find.rs`, `find_corpus.rs` | Create | Tests |
| `docs/reference/crates.md`, `scripts/crate-review.ps1`, `README.md`, `docs/design/XSCode design document.md` | Modify | Results and decisions |

---

### Task 1: Search and replace patterns

**Files:**
- Create: `crates/editor/src/search.rs`, `crates/editor/src/replace.rs`
- Modify: `crates/editor/Cargo.toml`, `crates/editor/src/lib.rs`, `docs/reference/crates.md`, `scripts/crate-review.ps1`
- Test: `crates/editor/tests/search.rs`, `crates/editor/tests/replace.rs` (new)

**Interfaces:**
- Consumes: `buffer::{TextBuffer, Position, Range}` as they are on `main`.
- Produces:
  - `SearchParams { search_string: String, is_regex: bool, match_case: bool, word_separators: Option<String> }`, `SearchParams::new(search_string: impl Into<String>, is_regex: bool, match_case: bool, word_separators: Option<&str>)`, `SearchParams::parse(&self) -> Option<SearchData>` (`None` for an empty or invalid search)
  - `FindMatch { range: Range, matches: Option<Vec<String>> }`
  - `find_matches(buffer: &TextBuffer, params: &SearchParams, ranges: &[Range], capture: bool, limit: usize) -> Vec<FindMatch>` (no ranges: the whole text)
  - `find_next_match(buffer: &TextBuffer, params: &SearchParams, start: Position, capture: bool) -> Option<FindMatch>` and `find_previous_match` with the same arguments; both wrap around
  - `escape_regex(text: &str) -> String`, `is_multiline_regex_source(search: &str) -> bool`, `is_valid_match(separators: &str, text: &str, start: usize, end: usize) -> bool`
  - `ReplacePattern::parse(replace: &str) -> ReplacePattern`, `ReplacePattern::from_static(value: &str)`, `ReplacePattern::build(&self, matches: Option<&[String]>, preserve_case: bool) -> String`, `ReplacePattern::has_replacement_patterns(&self) -> bool`, `ReplacePiece::{Static(String), Match { index: usize, case_ops: Vec<char> }}`, `with_case_preserved(matches: Option<&[String]>, pattern: &str) -> String`

`search.rs` follows `textModelSearch.ts`: a search that can match a line break runs over the lines joined with `\n`, the others line by line. Whole word checks the characters around a match against `editor.wordSeparators`, as VS Code's `isValidMatch` does. An empty match moves on by one character, and never splits a surrogate pair in VS Code; here a character is one column, so the same.

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p11-find-and-replace
git add docs/plans/2026-12-18-p11-find-and-replace.md
git commit -m "docs: plan P11 find and replace"
```

- [ ] **Step 2: Write the failing tests**

In `crates/editor/Cargo.toml`:

```diff
--- a/crates/editor/Cargo.toml
+++ b/crates/editor/Cargo.toml
@@ -10,6 +10,8 @@ workspace = true
 
 [dependencies]
 buffer.workspace = true
+# JavaScript's regular expressions, as VS Code's find uses them.
+regress = "0.12.0"
 unicode-segmentation = "1.14.0"
 
 [dev-dependencies]
```

Create `crates/editor/tests/replace.rs`:

```rust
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
```

Create `crates/editor/tests/search.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model/textModelSearch.test.ts` and the
//! "chunk based search" suite of `pieceTreeTextBuffer.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation). Columns count chars, so the tests around emoji have other columns than upstream.

use buffer::{Edit, Eol, Position, Range, TextBuffer};
use editor::{
    EditorOptions, FindMatch, SearchParams, find_matches, find_next_match, find_previous_match,
    is_multiline_regex_source,
};

fn separators() -> String {
    EditorOptions::default().word_separators
}

fn found(range: [usize; 4]) -> FindMatch {
    FindMatch {
        range: Range::new(range[0], range[1], range[2], range[3]),
        matches: None,
    }
}

fn captured(range: [usize; 4], matches: &[&str]) -> FindMatch {
    FindMatch {
        range: Range::new(range[0], range[1], range[2], range[3]),
        matches: Some(matches.iter().map(|m| m.to_string()).collect()),
    }
}

fn whole(buffer: &TextBuffer) -> Range {
    let last = buffer.line_count();
    Range::new(1, 1, last, buffer.line_max_column(last))
}

#[track_caller]
fn check_buffer(buffer: &TextBuffer, params: &SearchParams, expected: &[FindMatch]) {
    let actual = find_matches(buffer, params, &[whole(buffer)], false, 1000);
    assert_eq!(actual, expected, "find_matches");

    let first = find_next_match(buffer, params, Position::new(1, 1), false);
    assert_eq!(first.as_ref(), expected.first(), "find_next_match from 1,1");
    for expected in expected {
        let start = expected.range.start;
        let actual = find_next_match(buffer, params, start, false);
        assert_eq!(
            actual.as_ref(),
            Some(expected),
            "find_next_match from {start:?}"
        );
    }

    let end = whole(buffer).end;
    let last = find_previous_match(buffer, params, end, false);
    assert_eq!(
        last.as_ref(),
        expected.last(),
        "find_previous_match from the end"
    );
    for expected in expected {
        let start = expected.range.end;
        let actual = find_previous_match(buffer, params, start, false);
        assert_eq!(
            actual.as_ref(),
            Some(expected),
            "find_previous_match from {start:?}"
        );
    }
}

/// The same with `\n` and with `\r\n` between the lines.
#[track_caller]
fn check(
    text: &str,
    search: &str,
    is_regex: bool,
    match_case: bool,
    separators: Option<&str>,
    expected: &[[usize; 4]],
) {
    let expected: Vec<FindMatch> = expected.iter().copied().map(found).collect();
    let params = SearchParams::new(search, is_regex, match_case, separators);
    let mut buffer = TextBuffer::new(text, Eol::Lf);
    check_buffer(&buffer, &params, &expected);
    buffer.set_eol(Eol::CrLf);
    check_buffer(&buffer, &params, &expected);
}

const REGULAR_TEXT: &str =
    "This is some foo - bar text which contains foo and bar - as in Barcelona.
Now it begins a word fooBar and now it is caps Foo-isn't this great?
And here's a dull line with nothing interesting in it
It is also interesting if it's part of a word like amazingFooBar
Again nothing interesting here";

#[test]
fn simple_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        false,
        None,
        &[
            [1, 14, 1, 17],
            [1, 44, 1, 47],
            [2, 22, 2, 25],
            [2, 48, 2, 51],
            [4, 59, 4, 62],
        ],
    );
}

#[test]
fn case_sensitive_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        true,
        None,
        &[[1, 14, 1, 17], [1, 44, 1, 47], [2, 22, 2, 25]],
    );
}

#[test]
fn whole_words_find() {
    check(
        REGULAR_TEXT,
        "foo",
        false,
        false,
        Some(&separators()),
        &[[1, 14, 1, 17], [1, 44, 1, 47], [2, 48, 2, 51]],
    );
}

#[test]
fn line_start_find() {
    check(
        REGULAR_TEXT,
        "^",
        true,
        false,
        None,
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
        ],
    );
}

#[test]
fn line_end_find() {
    check(
        REGULAR_TEXT,
        "$",
        true,
        false,
        None,
        &[
            [1, 74, 1, 74],
            [2, 69, 2, 69],
            [3, 54, 3, 54],
            [4, 65, 4, 65],
            [5, 31, 5, 31],
        ],
    );
}

#[test]
fn any_find() {
    check(
        REGULAR_TEXT,
        ".*",
        true,
        false,
        None,
        &[
            [1, 1, 1, 74],
            [2, 1, 2, 69],
            [3, 1, 3, 54],
            [4, 1, 4, 65],
            [5, 1, 5, 31],
        ],
    );
}

#[test]
fn empty_line_find() {
    check(
        "This is some foo - bar text which contains foo and bar - as in Barcelona.\n\nAnd here's a dull line with nothing interesting in it\n\nAgain nothing interesting here",
        "^$",
        true,
        false,
        None,
        &[[2, 1, 2, 1], [4, 1, 4, 1]],
    );
}

const JUST_SOME_TEXT: &str =
    "Just some text text\nJust some text text\nsome text again\nagain some text";

#[test]
fn multiline_find_1() {
    check(
        JUST_SOME_TEXT,
        r"text\n",
        true,
        false,
        None,
        &[[1, 16, 2, 1], [2, 16, 3, 1]],
    );
}

#[test]
fn multiline_find_2() {
    check(
        JUST_SOME_TEXT,
        r"text\nJust",
        true,
        false,
        None,
        &[[1, 16, 2, 5]],
    );
}

#[test]
fn multiline_find_3() {
    check(
        JUST_SOME_TEXT,
        r"\nagain",
        true,
        false,
        None,
        &[[3, 16, 4, 6]],
    );
}

#[test]
fn multiline_find_4() {
    check(
        JUST_SOME_TEXT,
        r".*\nJust.*\n",
        true,
        false,
        None,
        &[[1, 1, 3, 1]],
    );
}

#[test]
fn multiline_find_with_line_beginning_regex() {
    check(
        "if\nelse\n\nif\nelse",
        r"^if\nelse",
        true,
        false,
        None,
        &[[1, 1, 2, 5], [4, 1, 5, 5]],
    );
}

#[test]
fn matching_empty_lines_using_boundary_expression() {
    check(
        "if\n\nelse\n  \nif\n \nelse",
        r"^\s*$\n",
        true,
        false,
        None,
        &[[2, 1, 3, 1], [4, 1, 5, 1], [6, 1, 7, 1]],
    );
}

#[test]
fn matching_lines_starting_with_a_and_ending_with_b() {
    check(
        "a if b\na\nab\neb",
        "^a.*b$",
        true,
        false,
        None,
        &[[1, 1, 1, 7], [3, 1, 3, 3]],
    );
}

#[test]
fn multiline_find_with_line_ending_regex() {
    check(
        "if\nelse\n\nif\nelseif\nelse",
        r"if\nelse$",
        true,
        false,
        None,
        &[[1, 1, 2, 5], [5, 5, 6, 5]],
    );
}

#[test]
fn issue_4836_whole_lines() {
    check(
        "Just some text text\n\nsome text again\n\nagain some text",
        "^.*$",
        true,
        false,
        None,
        &[
            [1, 1, 1, 20],
            [2, 1, 2, 1],
            [3, 1, 3, 16],
            [4, 1, 4, 1],
            [5, 1, 5, 16],
        ],
    );
}

#[test]
fn multiline_find_for_non_regex_string() {
    check(
        "Just some text text\nsome text text\nsome text again\nagain some text\nbut not some",
        "text\nsome",
        false,
        false,
        None,
        &[[1, 16, 2, 5], [2, 11, 3, 5]],
    );
}

#[test]
fn issue_3623_whole_words_of_non_latin_characters() {
    check(
        "я\nкомпилятор\nобфускация\n:я-я",
        "я",
        false,
        false,
        Some(&separators()),
        &[[1, 1, 1, 2], [4, 2, 4, 3], [4, 4, 4, 5]],
    );
}

#[test]
fn issue_27459_whole_words_regression() {
    check(
        "this._register(this._textAreaInput.onKeyDown((e: IKeyboardEvent) => {\n\tthis._viewController.emitKeyDown(e);\n}));",
        "((e: ",
        false,
        false,
        Some(&separators()),
        &[[1, 45, 1, 50]],
    );
}

#[test]
fn issue_27594_search_results_disappear() {
    check(
        "this.server.listen(0);",
        "listen(",
        false,
        false,
        Some(&separators()),
        &[[1, 13, 1, 20]],
    );
}

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text, Eol::Lf)
}

#[track_caller]
fn next(
    buffer: &TextBuffer,
    params: &SearchParams,
    from: Position,
    expected: [usize; 4],
) -> Position {
    let actual = find_next_match(buffer, params, from, false).unwrap();
    assert_eq!(actual, found(expected));
    actual.range.end
}

#[test]
fn find_next_match_without_regex() {
    let buffer = buffer("line line one\nline two\nthree");
    let params = SearchParams::new("line", false, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [1, 6, 1, 10]);
    let end = next(&buffer, &params, Position::new(1, 3), [1, 6, 1, 10]);
    let end = next(&buffer, &params, end, [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_regex() {
    let buffer = buffer("line one\nline two\nthree");
    let params = SearchParams::new("^line", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [2, 1, 2, 5]);
    let end = next(&buffer, &params, Position::new(1, 3), [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_regex_and_repeated_beginnings() {
    let buffer = buffer("line line one\nline two\nthree");
    let params = SearchParams::new("^line", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 1, 5]);
    next(&buffer, &params, end, [2, 1, 2, 5]);
    let end = next(&buffer, &params, Position::new(1, 3), [2, 1, 2, 5]);
    next(&buffer, &params, end, [1, 1, 1, 5]);
}

#[test]
fn find_next_match_with_beginning_boundary_multiline_regex_and_repeated_beginnings() {
    let buffer = buffer("line line one\nline two\nline three\nline four");
    let params = SearchParams::new(r"^line.*\nline", true, false, None);
    let end = next(&buffer, &params, Position::new(1, 1), [1, 1, 2, 5]);
    next(&buffer, &params, end, [3, 1, 4, 5]);
    next(&buffer, &params, Position::new(2, 1), [2, 1, 3, 5]);
}

#[test]
fn find_next_match_with_ending_boundary_regex() {
    let buffer = buffer("one line line\ntwo line\nthree");
    let params = SearchParams::new("line$", true, false, None);
    next(&buffer, &params, Position::new(1, 1), [1, 10, 1, 14]);
    let end = next(&buffer, &params, Position::new(1, 4), [1, 10, 1, 14]);
    let end = next(&buffer, &params, end, [2, 5, 2, 9]);
    next(&buffer, &params, end, [1, 10, 1, 14]);
}

const LINES: &str = "one line line\ntwo line\nthree";

#[test]
fn find_matches_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    let groups = ["line", "line", "in"];
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 5, 1, 9], &groups),
            captured([1, 10, 1, 14], &groups),
            captured([2, 5, 2, 9], &groups),
        ]
    );
}

#[test]
fn find_matches_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    let groups = ["line\n", "line", "in"];
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 10, 2, 1], &groups),
            captured([2, 5, 3, 1], &groups),
        ]
    );
}

#[test]
fn find_next_match_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([1, 5, 1, 9], &["line", "line", "in"]))
    );
}

#[test]
fn find_next_match_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([1, 10, 2, 1], &["line\n", "line", "in"]))
    );
}

#[test]
fn find_previous_match_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new("(l(in)e)", true, false, None);
    assert_eq!(
        find_previous_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([2, 5, 2, 9], &["line", "line", "in"]))
    );
}

#[test]
fn find_previous_match_multiline_with_capturing_matches() {
    let buffer = buffer(LINES);
    let params = SearchParams::new(r"(l(in)e)\n", true, false, None);
    assert_eq!(
        find_previous_match(&buffer, &params, Position::new(1, 1), true),
        Some(captured([2, 5, 3, 1], &["line\n", "line", "in"]))
    );
}

const CRLF_TEXT: &str = "a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni";

#[test]
fn a_line_feed_matches_crlf() {
    let buffer = buffer(CRLF_TEXT);
    assert_eq!(buffer.eol(), Eol::CrLf);
    let first = |search: &str| {
        let params = SearchParams::new(search, true, false, None);
        find_matches(&buffer, &params, &[whole(&buffer)], true, 1000).remove(0)
    };
    assert_eq!(first(r"h\n"), captured([8, 1, 9, 1], &["h\n"]));
    assert_eq!(first(r"g\nh\n"), captured([7, 1, 9, 1], &["g\nh\n"]));
    assert_eq!(first(r"\ni"), captured([8, 2, 9, 2], &["\ni"]));
}

#[test]
fn a_carriage_return_can_never_be_found() {
    let buffer = buffer(CRLF_TEXT);
    let params = SearchParams::new(r"\r\n", true, false, None);
    assert_eq!(
        find_next_match(&buffer, &params, Position::new(1, 1), true),
        None
    );
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 1000),
        []
    );
}

/// The pattern, the flags, whether there are word separators and the plain search.
#[track_caller]
fn check_parse(
    search: &str,
    is_regex: bool,
    match_case: bool,
    separators: Option<&str>,
    expected: Option<(&str, &str, Option<&str>)>,
) {
    let actual = SearchParams::new(search, is_regex, match_case, separators).parse();
    let Some((source, flags, simple)) = expected else {
        assert!(actual.is_none());
        return;
    };
    let actual = actual.unwrap();
    assert_eq!(actual.source, source);
    assert_eq!(actual.flags, flags);
    assert_eq!(actual.simple_search.as_deref(), simple);
    assert_eq!(actual.word_separators.is_some(), separators.is_some());
}

#[test]
fn parse_invalid() {
    check_parse("", true, true, Some(&separators()), None);
    check_parse("(", true, false, None, None);
}

#[test]
fn parse_non_regex() {
    let words = Some(separators());
    let words = words.as_deref();
    check_parse("foo", false, false, None, Some(("foo", "giu", None)));
    check_parse("foo", false, false, words, Some(("foo", "giu", None)));
    check_parse("foo", false, true, None, Some(("foo", "gu", Some("foo"))));
    check_parse("foo", false, true, words, Some(("foo", "gu", Some("foo"))));
    check_parse(r"foo\n", false, false, None, Some((r"foo\\n", "giu", None)));
    check_parse(
        r"foo\\n",
        false,
        false,
        None,
        Some((r"foo\\\\n", "giu", None)),
    );
    check_parse(r"foo\r", false, false, None, Some((r"foo\\r", "giu", None)));
    check_parse(
        r"foo\\r",
        false,
        false,
        None,
        Some((r"foo\\\\r", "giu", None)),
    );
}

#[test]
fn parse_regex() {
    let words = Some(separators());
    let words = words.as_deref();
    check_parse("foo", true, false, None, Some(("foo", "giu", None)));
    check_parse("foo", true, false, words, Some(("foo", "giu", None)));
    check_parse("foo", true, true, None, Some(("foo", "gu", None)));
    check_parse("foo", true, true, words, Some(("foo", "gu", None)));
    check_parse(r"foo\n", true, false, None, Some((r"foo\n", "gimu", None)));
    check_parse(r"foo\\n", true, false, None, Some((r"foo\\n", "giu", None)));
    check_parse(r"foo\r", true, false, None, Some((r"foo\r", "gimu", None)));
    check_parse(r"foo\\r", true, false, None, Some((r"foo\\r", "giu", None)));
}

#[test]
fn issue_53415_non_word_matches_a_line_break() {
    check(
        "text\n180702-\n180703-180704",
        r"\d{6}-\W",
        true,
        false,
        None,
        &[[2, 1, 3, 1]],
    );
    let expected = [[1, 5, 1, 6], [1, 10, 1, 11], [1, 15, 2, 1], [2, 1, 3, 1]];
    check(
        "Just some text\n\nJust",
        r"\W",
        true,
        false,
        None,
        &expected,
    );
    // The line break does not matter: a search always runs over lines joined with \n.
    check(
        "Just some text\r\n\r\nJust",
        r"\W",
        true,
        false,
        None,
        &expected,
    );
    check(
        "Just some text\n\tJust\nJust",
        r"\W",
        true,
        false,
        None,
        &[
            [1, 5, 1, 6],
            [1, 10, 1, 11],
            [1, 15, 2, 1],
            [2, 1, 2, 2],
            [2, 6, 3, 1],
        ],
    );
    // A line break is one character that is not part of a word, even \r\n.
    let expected = [[1, 5, 1, 7], [1, 16, 3, 1]];
    check(
        "Just  some text\n\nJust",
        r"\W{2}",
        true,
        false,
        None,
        &expected,
    );
    check(
        "Just  some text\r\n\r\nJust",
        r"\W{2}",
        true,
        false,
        None,
        &expected,
    );
}

#[test]
fn simple_find_using_unicode_escape_sequences() {
    check(
        REGULAR_TEXT,
        r"\u{0066}\u006f\u006F",
        true,
        false,
        None,
        &[
            [1, 14, 1, 17],
            [1, 44, 1, 47],
            [2, 22, 2, 25],
            [2, 48, 2, 51],
            [4, 59, 4, 62],
        ],
    );
}

#[test]
fn multiline_regex_sources() {
    assert!(!is_multiline_regex_source("foo"));
    assert!(!is_multiline_regex_source(""));
    assert!(!is_multiline_regex_source(r"foo\sbar"));
    assert!(!is_multiline_regex_source(r"\\notnewline"));

    assert!(is_multiline_regex_source(r"foo\nbar"));
    assert!(is_multiline_regex_source(r"foo\nbar\s"));
    assert!(is_multiline_regex_source(r"foo\r\n"));
    assert!(is_multiline_regex_source(r"\n"));
    assert!(is_multiline_regex_source(r"foo\W"));
    assert!(is_multiline_regex_source("foo\n"));
    assert!(is_multiline_regex_source("foo\r\n"));
}

#[test]
fn multiline_regex_sources_of_real_patterns() {
    for pattern in [r"MARK:\s*(?<label>.*)$", "^// Header$", r"\s*[-=]+\s*"] {
        assert!(!is_multiline_regex_source(pattern), "{pattern}");
    }
    for pattern in [
        r"^// =+\n^// (?<label>[^\n]+?)\n^// =+$",
        r"header\r\nfooter",
        r"start\r|\nend",
        "top\nmiddle\r\nbottom",
    ] {
        assert!(is_multiline_regex_source(pattern), "{pattern}");
    }
}

#[test]
fn issue_74715_empty_digits_do_not_stop_the_search() {
    let buffer = buffer("10.243.30.10");
    let params = SearchParams::new(r"\d*", true, false, None);
    assert_eq!(
        find_matches(&buffer, &params, &[whole(&buffer)], true, 100),
        [
            captured([1, 1, 1, 3], &["10"]),
            captured([1, 3, 1, 3], &[""]),
            captured([1, 4, 1, 7], &["243"]),
            captured([1, 7, 1, 7], &[""]),
            captured([1, 8, 1, 10], &["30"]),
            captured([1, 10, 1, 10], &[""]),
            captured([1, 11, 1, 13], &["10"]),
        ]
    );
}

#[test]
fn issue_100134_empty_matches_step_over_whole_characters() {
    // 1, a laptop, 1: no match inside the laptop. Upstream's columns count UTF-16 units: 4 and 5.
    check(
        "1\u{1F4BB}1",
        "()",
        true,
        false,
        None,
        &[[1, 1, 1, 1], [1, 2, 1, 2], [1, 3, 1, 3], [1, 4, 1, 4]],
    );
    // A hacker cat: a cat face, a zero width joiner and a laptop. Matches between them.
    check(
        "1\u{1F431}\u{200D}\u{1F4BB}1",
        "()",
        true,
        false,
        None,
        &[
            [1, 1, 1, 1],
            [1, 2, 1, 2],
            [1, 3, 1, 3],
            [1, 4, 1, 4],
            [1, 5, 1, 5],
            [1, 6, 1, 6],
        ],
    );
}

// "chunk based search" of pieceTreeTextBuffer.test.ts. VS Code searches the pieces of its piece
// table there; here the same searches run on a buffer after the same edits.

/// Replaces `length` chars at a char offset.
fn splice(buffer: &mut TextBuffer, offset: usize, length: usize, text: &str) {
    let range = Range::between(
        buffer.position_at(offset),
        buffer.position_at(offset + length),
    );
    buffer.apply_edits(&[Edit::new(range, text)]).unwrap();
}

fn search_in(
    buffer: &TextBuffer,
    search: &str,
    separators: Option<&str>,
    range: [usize; 4],
) -> Vec<Range> {
    let params = SearchParams::new(search, false, false, separators);
    let range = Range::new(range[0], range[1], range[2], range[3]);
    let found = find_matches(buffer, &params, &[range], true, 1000);
    found.into_iter().map(|found| found.range).collect()
}

#[test]
fn issue_45892_an_empty_buffer_is_searched() {
    let mut buffer = buffer("");
    splice(&mut buffer, 0, 1, "");
    assert_eq!(search_in(&buffer, "abc", Some(",./"), [1, 1, 1, 1]), []);
}

#[test]
fn issue_45770_matches_stay_in_their_line() {
    let mut buffer = buffer(
        "balabalababalabalababalabalaba\nbalabalababalabalababalabalaba\n\n* [ ] task1\n* [x] task2 balabalaba\n* [ ] task 3",
    );
    splice(&mut buffer, 0, 62, "");
    splice(&mut buffer, 16, 1, "");
    splice(&mut buffer, 16, 0, " ");
    assert_eq!(
        search_in(&buffer, "[", Some(",./"), [1, 1, 4, 13]),
        [
            Range::new(2, 3, 2, 4),
            Range::new(3, 3, 3, 4),
            Range::new(4, 3, 4, 4)
        ]
    );
}

#[test]
fn searching_from_the_middle() {
    let mut buffer = buffer("def\ndbcabc");
    splice(&mut buffer, 4, 1, "");
    assert_eq!(
        search_in(&buffer, "a", None, [2, 3, 2, 6]),
        [Range::new(2, 3, 2, 4)]
    );
    splice(&mut buffer, 4, 1, "");
    assert_eq!(
        search_in(&buffer, "a", None, [2, 2, 2, 5]),
        [Range::new(2, 2, 2, 3)]
    );
}

#[test]
fn issue_348942_nothing_past_the_end_of_the_range_is_read() {
    let mut buffer = buffer("");
    splice(&mut buffer, 0, 0, "abc foo");
    assert_eq!(search_in(&buffer, "foo", None, [1, 1, 1, 7]), []);
    splice(&mut buffer, 6, 1, "");
    assert_eq!(search_in(&buffer, "foo", None, [1, 1, 1, 7]), []);
}
```

- [ ] **Step 3: Run them, and see them fail**

Run: `cargo test -p editor --test search --test replace`
Expect: it does not compile: ``unresolved imports `editor::FindMatch`, `editor::SearchParams`, …`` and ``unresolved imports `editor::ReplacePattern`, …``.

- [ ] **Step 4: Write the code**

In `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -16,8 +16,10 @@ mod motion;
 mod multi_cursor;
 mod options;
 mod pointer;
+mod replace;
 mod scroll;
 mod scrollbar;
+mod search;
 mod typing;
 mod words;
 
@@ -28,8 +30,13 @@ pub use editor::Editor;
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
 pub use options::{EditorOptions, FontOptions, LineNumbers};
+pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
     Scroll, ScrollSize, drag_scroll_speed, reveal, visible_lines, wheel_pixels, wheel_scroll,
 };
 pub use scrollbar::Scrollbar;
+pub use search::{
+    FindMatch, SearchData, SearchParams, escape_regex, find_matches, find_next_match,
+    find_previous_match, is_multiline_regex_source, is_valid_match,
+};
 pub use words::WordStop;
```

Create `crates/editor/src/replace.rs`:

```rust
//! What a match is replaced with. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/find/browser/replacePattern.ts` and
//! `buildReplaceStringWithCasePreserved` in `src/vs/base/common/search.ts`.

/// A replace string, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacePattern {
    pieces: Vec<ReplacePiece>,
    /// Only a text: nothing depends on the match.
    is_static: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplacePiece {
    Static(String),
    /// Group `index` of the match, 0 for the whole match, with `\u`, `\U`, `\l` and `\L` before it.
    Match {
        index: usize,
        case_ops: Vec<char>,
    },
}

impl ReplacePattern {
    /// The replace string as it is, for a search that is not a regular expression.
    pub fn from_static(value: &str) -> Self {
        Self::new(vec![ReplacePiece::Static(value.to_owned())])
    }

    pub fn new(pieces: Vec<ReplacePiece>) -> Self {
        let is_static = match &*pieces {
            [] => return Self::from_static(""),
            [ReplacePiece::Static(_)] => true,
            _ => false,
        };
        Self { pieces, is_static }
    }

    /// `parseReplaceString`, for a regular expression:
    ///
    /// - `\n`, `\t` and `\\` are a line feed, a tab and a backslash
    /// - `\u` and `\l` change the case of the next character of the group behind them, `\U` and
    ///   `\L` of all of it
    /// - `$$` is a `$`, `$&` and `$0` the whole match, `$1` to `$99` a group
    ///
    /// Everything else stays as it is.
    pub fn parse(replace: &str) -> Self {
        let chars: Vec<char> = replace.chars().collect();
        let mut builder = Builder::default();
        let mut case_ops = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '\\' => {
                    i += 1;
                    let Some(&next) = chars.get(i) else { break };
                    match next {
                        '\\' | 'n' | 't' => {
                            builder.unchanged(&chars, i - 1);
                            let value = match next {
                                'n' => "\n",
                                't' => "\t",
                                _ => "\\",
                            };
                            builder.static_value(value, i + 1);
                        }
                        'u' | 'U' | 'l' | 'L' => {
                            builder.unchanged(&chars, i - 1);
                            builder.static_value("", i + 1);
                            case_ops.push(next);
                        }
                        _ => {}
                    }
                }
                '$' => {
                    i += 1;
                    let Some(&next) = chars.get(i) else { break };
                    match next {
                        '$' => {
                            builder.unchanged(&chars, i - 1);
                            builder.static_value("$", i + 1);
                        }
                        '0' | '&' => {
                            builder.unchanged(&chars, i - 1);
                            builder.match_index(0, i + 1, std::mem::take(&mut case_ops));
                        }
                        '1'..='9' => {
                            let mut index = next as usize - '0' as usize;
                            if let Some(digit) = chars.get(i + 1).and_then(|c| c.to_digit(10)) {
                                i += 1;
                                index = index * 10 + digit as usize;
                                builder.unchanged(&chars, i - 2);
                            } else {
                                builder.unchanged(&chars, i - 1);
                            }
                            builder.match_index(index, i + 1, std::mem::take(&mut case_ops));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            i += 1;
        }
        builder.finish(&chars)
    }

    /// The parts, as `parse` found them.
    pub fn pieces(&self) -> &[ReplacePiece] {
        &self.pieces
    }

    /// Whether the replace string uses the match: then the search has to capture its groups.
    pub fn has_replacement_patterns(&self) -> bool {
        !self.is_static
    }

    /// The text for a match. `matches` holds the whole match and its groups, `None` when they
    /// were not captured.
    pub fn build(&self, matches: Option<&[String]>, preserve_case: bool) -> String {
        if self.is_static {
            let [ReplacePiece::Static(value)] = &*self.pieces else {
                unreachable!("a static pattern has one piece");
            };
            return if preserve_case {
                with_case_preserved(matches, value)
            } else {
                value.clone()
            };
        }
        let mut result = String::new();
        for piece in &self.pieces {
            match piece {
                ReplacePiece::Static(value) => result.push_str(value),
                ReplacePiece::Match { index, case_ops } => {
                    let value = substitute(*index, matches);
                    result.push_str(&apply_case_ops(&value, case_ops));
                }
            }
        }
        result
    }
}

/// Group `index`, or as many of its digits as name a group with the rest behind it. `$` and the
/// digits when no group fits, as JavaScript does.
fn substitute(mut index: usize, matches: Option<&[String]>) -> String {
    let Some(matches) = matches else {
        return String::new();
    };
    if index == 0 {
        return matches[0].clone();
    }
    let mut remainder = String::new();
    while index > 0 {
        if index < matches.len() {
            return format!("{}{remainder}", matches[index]);
        }
        remainder.insert(0, char::from_digit((index % 10) as u32, 10).unwrap_or('0'));
        index /= 10;
    }
    format!("${remainder}")
}

fn apply_case_ops(value: &str, case_ops: &[char]) -> String {
    if case_ops.is_empty() {
        return value.to_owned();
    }
    let mut result = String::new();
    let mut op = 0;
    for (byte, c) in value.char_indices() {
        let Some(&kind) = case_ops.get(op) else {
            result.push_str(&value[byte..]);
            break;
        };
        match kind {
            'U' => result.extend(c.to_uppercase()),
            'u' => {
                result.extend(c.to_uppercase());
                op += 1;
            }
            'L' => result.extend(c.to_lowercase()),
            'l' => {
                result.extend(c.to_lowercase());
                op += 1;
            }
            _ => result.push(c),
        }
    }
    result
}

/// `ReplacePieceBuilder`
#[derive(Default)]
struct Builder {
    last: usize,
    pieces: Vec<ReplacePiece>,
    current: String,
}

impl Builder {
    /// The text since the last piece, up to char `to`, stays as it is.
    fn unchanged(&mut self, chars: &[char], to: usize) {
        self.current.extend(&chars[self.last..to]);
        self.last = to;
    }

    fn static_value(&mut self, value: &str, to: usize) {
        self.current.push_str(value);
        self.last = to;
    }

    fn match_index(&mut self, index: usize, to: usize, case_ops: Vec<char>) {
        if !self.current.is_empty() {
            let value = std::mem::take(&mut self.current);
            self.pieces.push(ReplacePiece::Static(value));
        }
        self.pieces.push(ReplacePiece::Match { index, case_ops });
        self.last = to;
    }

    fn finish(mut self, chars: &[char]) -> ReplacePattern {
        self.unchanged(chars, chars.len());
        if !self.current.is_empty() {
            self.pieces.push(ReplacePiece::Static(self.current));
        }
        ReplacePattern::new(self.pieces)
    }
}

/// `buildReplaceStringWithCasePreserved`: `pattern` in the case of the match: all capitals, all
/// small letters or a capital first. Parts between `-` or `_` each keep their own case.
pub fn with_case_preserved(matches: Option<&[String]>, pattern: &str) -> String {
    let Some(found) = matches.and_then(|matches| matches.first()) else {
        return pattern.to_owned();
    };
    if found.is_empty() {
        return pattern.to_owned();
    }
    let hyphens = same_parts(found, pattern, '-');
    let underscores = same_parts(found, pattern, '_');
    if hyphens && !underscores {
        return by_parts(found, pattern, '-');
    }
    if !hyphens && underscores {
        return by_parts(found, pattern, '_');
    }
    let first = found.chars().next().unwrap_or_default();
    if found.to_uppercase() == *found {
        pattern.to_uppercase()
    } else if found.to_lowercase() == *found {
        pattern.to_lowercase()
    } else if first.to_lowercase().ne(std::iter::once(first)) && !pattern.is_empty() {
        with_first(pattern, |c| c.to_uppercase().collect())
    } else if first.to_uppercase().ne(std::iter::once(first)) && !pattern.is_empty() {
        with_first(pattern, |c| c.to_lowercase().collect())
    } else {
        pattern.to_owned()
    }
}

fn with_first(text: &str, change: impl Fn(char) -> String) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(change).unwrap_or_default();
    first + chars.as_str()
}

/// Both have the separator, as often.
fn same_parts(found: &str, pattern: &str, separator: char) -> bool {
    found.contains(separator)
        && pattern.contains(separator)
        && found.split(separator).count() == pattern.split(separator).count()
}

fn by_parts(found: &str, pattern: &str, separator: char) -> String {
    let parts: Vec<String> = pattern
        .split(separator)
        .zip(found.split(separator))
        .map(|(part, found)| with_case_preserved(Some(&[found.to_owned()]), part))
        .collect();
    parts.join(&separator.to_string())
}
```

Create `crates/editor/src/search.rs`:

```rust
//! Finding text in a buffer. Follows VS Code 1.150.0's
//! `src/vs/editor/common/model/textModelSearch.ts`, the `find*` methods of `textModel.ts` and
//! `createRegExp` in `src/vs/base/common/strings.ts`. A regular expression is JavaScript's, with
//! the flags VS Code gives it, through `regress`. Columns count chars, so the offsets of a
//! JavaScript match, in UTF-16 units, become columns here.

use buffer::{Position, Range, TextBuffer};
use regress::Regex;

use crate::columns::{byte_at, column_at};

/// How many matches `find_previous_match` looks at in a search over several lines, times ten.
const LIMIT_FIND_COUNT: usize = 999;

/// What to search for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchParams {
    pub search_string: String,
    pub is_regex: bool,
    pub match_case: bool,
    /// `editor.wordSeparators` to find whole words only, `None` to find any text.
    pub word_separators: Option<String>,
}

/// A search ready to run, made by [`SearchParams::parse`].
#[derive(Debug)]
pub struct SearchData {
    regex: Regex,
    /// The pattern as JavaScript gets it: the search string, escaped unless it is a regular
    /// expression.
    pub source: String,
    /// JavaScript's flags for it, such as `giu`.
    pub flags: String,
    /// The pattern can match a line break, so it runs over the lines joined with `\n`.
    pub multiline: bool,
    pub word_separators: Option<String>,
    /// The text itself, when a plain search finds the same as the pattern.
    pub simple_search: Option<String>,
}

/// One match, and with `capture` the text of the match and of each group. A group that did not
/// take part is empty, as VS Code's replace treats it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    pub range: Range,
    pub matches: Option<Vec<String>>,
}

impl FindMatch {
    fn new(range: Range) -> Self {
        Self {
            range,
            matches: None,
        }
    }
}

impl SearchParams {
    pub fn new(
        search_string: impl Into<String>,
        is_regex: bool,
        match_case: bool,
        word_separators: Option<&str>,
    ) -> Self {
        Self {
            search_string: search_string.into(),
            is_regex,
            match_case,
            word_separators: word_separators.map(str::to_owned),
        }
    }

    /// The search, or `None` when there is nothing to search for or the regular expression is
    /// not valid.
    pub fn parse(&self) -> Option<SearchData> {
        if self.search_string.is_empty() {
            return None;
        }
        let multiline = if self.is_regex {
            is_multiline_regex_source(&self.search_string)
        } else {
            self.search_string.contains('\n')
        };
        let source = if self.is_regex {
            self.search_string.clone()
        } else {
            escape_regex(&self.search_string)
        };
        let mut flags = String::from("g");
        if !self.match_case {
            flags.push('i');
        }
        if multiline {
            flags.push('m');
        }
        flags.push('u');
        // `regress` has no `g`: a search always goes on from a place, as JavaScript's `lastIndex`.
        let regex = Regex::with_flags(&source, flags.replace('g', "").as_str()).ok()?;

        let simple = !self.is_regex
            && !multiline
            && (self.match_case
                || self.search_string.to_lowercase() == self.search_string.to_uppercase());
        Some(SearchData {
            regex,
            source,
            flags,
            multiline,
            word_separators: self.word_separators.clone(),
            simple_search: simple.then(|| self.search_string.clone()),
        })
    }
}

/// Whether a regular expression can match a line break: it has one, or `\n`, `\r` or `\W`.
pub fn is_multiline_regex_source(search: &str) -> bool {
    let mut chars = search.chars();
    while let Some(c) = chars.next() {
        match c {
            '\n' => return true,
            '\\' => match chars.next() {
                Some('n' | 'r' | 'W') => return true,
                Some(_) => {}
                None => break,
            },
            _ => {}
        }
    }
    false
}

/// `escapeRegExpCharacters`
pub fn escape_regex(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\{}*+?|^$.[]()".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// `TextModel.findMatches`: the matches in each range, at most `limit` per range. Ranges that
/// overlap are searched as one.
pub fn find_matches(
    buffer: &TextBuffer,
    params: &SearchParams,
    ranges: &[Range],
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let Some(data) = params.parse() else {
        return Vec::new();
    };
    let mut ranges: Vec<Range> = if ranges.is_empty() {
        vec![full_range(buffer)]
    } else {
        ranges
            .iter()
            .map(|range| buffer.clamp_range(*range))
            .collect()
    };
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    let mut found = Vec::new();
    for range in merged {
        if data.multiline {
            found.extend(matches_multiline(buffer, &data, range, capture, limit));
        } else {
            found.extend(matches_line_by_line(buffer, &data, range, capture, limit));
        }
    }
    found
}

/// `TextModel.findNextMatch`: the first match at or after `start`, from the top again after the
/// end of the text.
pub fn find_next_match(
    buffer: &TextBuffer,
    params: &SearchParams,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let data = params.parse()?;
    let start = buffer.clamp_position(start);
    if !params.is_regex && !params.search_string.contains('\n') {
        let last = buffer.line_count();
        let end = Position::new(last, buffer.line_max_column(last));
        let found = matches_line_by_line(buffer, &data, Range::between(start, end), capture, 1);
        if let Some(found) = found.into_iter().next() {
            return Some(found);
        }
        let end = Position::new(start.line, buffer.line_max_column(start.line));
        let range = Range::between(Position::new(1, 1), end);
        return matches_line_by_line(buffer, &data, range, capture, 1)
            .into_iter()
            .next();
    }
    let mut searcher = Searcher::new(&data);
    if data.multiline {
        next_multiline(buffer, &mut searcher, start, capture)
    } else {
        next_line_by_line(buffer, &mut searcher, start, capture)
    }
}

/// `TextModel.findPreviousMatch`: the last match that ends at or before `start`, from the bottom
/// again before the start of the text.
pub fn find_previous_match(
    buffer: &TextBuffer,
    params: &SearchParams,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let data = params.parse()?;
    let start = buffer.clamp_position(start);
    let mut searcher = Searcher::new(&data);
    if data.multiline {
        previous_multiline(buffer, &data, start, capture)
    } else {
        previous_line_by_line(buffer, &mut searcher, start, capture)
    }
}

fn full_range(buffer: &TextBuffer) -> Range {
    let last = buffer.line_count();
    Range::new(1, 1, last, buffer.line_max_column(last))
}

/// The text of a range with `\n` between its lines, and where each line starts in it.
struct Joined {
    text: String,
    /// Byte offsets.
    starts: Vec<usize>,
    first: Position,
}

impl Joined {
    fn new(buffer: &TextBuffer, range: Range) -> Self {
        let mut text = String::new();
        let mut starts = Vec::new();
        for line in range.start.line..=range.end.line {
            if line > range.start.line {
                text.push('\n');
            }
            starts.push(text.len());
            let content = buffer.line(line);
            let to = if line == range.end.line {
                byte_at(&content, range.end.column)
            } else {
                content.len()
            };
            let from = if line == range.start.line {
                byte_at(&content, range.start.column).min(to)
            } else {
                0
            };
            text.push_str(&content[from..to]);
        }
        Self {
            text,
            starts,
            first: range.start,
        }
    }

    fn position(&self, byte: usize) -> Position {
        let index = self.starts.partition_point(|start| *start <= byte) - 1;
        let start = self.starts[index];
        let columns = self.text[start..byte].chars().count();
        if index == 0 {
            Position::new(self.first.line, self.first.column + columns)
        } else {
            Position::new(self.first.line + index, 1 + columns)
        }
    }

    fn range(&self, found: &regress::Match) -> Range {
        Range::between(
            self.position(found.range.start),
            self.position(found.range.end),
        )
    }
}

fn matches_multiline(
    buffer: &TextBuffer,
    data: &SearchData,
    range: Range,
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let joined = Joined::new(buffer, range);
    let mut searcher = Searcher::new(data);
    let mut found = Vec::new();
    while let Some(m) = searcher.next(&joined.text) {
        found.push(make_match(joined.range(&m), &joined.text, &m, capture));
        if found.len() >= limit {
            break;
        }
    }
    found
}

fn matches_line_by_line(
    buffer: &TextBuffer,
    data: &SearchData,
    range: Range,
    capture: bool,
    limit: usize,
) -> Vec<FindMatch> {
    let mut found = Vec::new();
    for line in range.start.line..=range.end.line {
        if found.len() >= limit {
            break;
        }
        let content = buffer.line(line);
        let to = if line == range.end.line {
            byte_at(&content, range.end.column)
        } else {
            content.len()
        };
        let from = if line == range.start.line {
            byte_at(&content, range.start.column).min(to)
        } else {
            0
        };
        let delta = column_at(&content, from) - 1;
        in_line(
            data,
            &content[from..to],
            line,
            delta,
            capture,
            limit,
            &mut found,
        );
    }
    found
}

/// `_findMatchesInLine`: the matches in `text`, which starts `delta` columns into the line.
fn in_line(
    data: &SearchData,
    text: &str,
    line: usize,
    delta: usize,
    capture: bool,
    limit: usize,
    found: &mut Vec<FindMatch>,
) {
    let separators = data.word_separators.as_deref();
    if let Some(needle) = data.simple_search.as_deref().filter(|_| !capture) {
        let length = needle.chars().count();
        let mut from = 0;
        while let Some(at) = text[from..].find(needle).map(|at| at + from) {
            let end = at + needle.len();
            if separators.is_none_or(|separators| is_valid_match(separators, text, at, end)) {
                let column = column_at(text, at) + delta;
                found.push(FindMatch::new(Range::new(
                    line,
                    column,
                    line,
                    column + length,
                )));
                if found.len() >= limit {
                    return;
                }
            }
            from = end;
        }
        return;
    }
    let mut searcher = Searcher::new(data);
    while let Some(m) = searcher.next(text) {
        let start = column_at(text, m.range.start) + delta;
        let end = column_at(text, m.range.end) + delta;
        found.push(make_match(
            Range::new(line, start, line, end),
            text,
            &m,
            capture,
        ));
        if found.len() >= limit {
            return;
        }
    }
}

fn make_match(range: Range, text: &str, m: &regress::Match, capture: bool) -> FindMatch {
    let matches = capture.then(|| {
        std::iter::once(Some(m.range.clone()))
            .chain(m.captures.iter().cloned())
            .map(|group| group.map_or(String::new(), |range| text[range].to_owned()))
            .collect()
    });
    FindMatch { range, matches }
}

fn next_multiline(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let last = buffer.line_count();
    let range = Range::new(start.line, 1, last, buffer.line_max_column(last));
    let joined = Joined::new(buffer, range);
    let first_line = buffer.line(start.line);
    searcher.reset(byte_at(&first_line, start.column));
    if let Some(m) = searcher.next(&joined.text) {
        return Some(make_match(joined.range(&m), &joined.text, &m, capture));
    }
    if start != Position::new(1, 1) {
        return next_multiline(buffer, searcher, Position::new(1, 1), capture);
    }
    None
}

fn next_line_by_line(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let count = buffer.line_count();
    let first = buffer.line(start.line);
    if let Some(found) = first_in_line(searcher, &first, start.line, start.column, capture) {
        return Some(found);
    }
    (1..=count).find_map(|passed| {
        let line = (start.line + passed - 1) % count + 1;
        first_in_line(searcher, &buffer.line(line), line, 1, capture)
    })
}

fn first_in_line(
    searcher: &mut Searcher,
    text: &str,
    line: usize,
    from: usize,
    capture: bool,
) -> Option<FindMatch> {
    searcher.reset(byte_at(text, from));
    let m = searcher.next(text)?;
    let range = Range::new(
        line,
        column_at(text, m.range.start),
        line,
        column_at(text, m.range.end),
    );
    Some(make_match(range, text, &m, capture))
}

fn previous_multiline(
    buffer: &TextBuffer,
    data: &SearchData,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let range = Range::between(Position::new(1, 1), start);
    let found = matches_multiline(buffer, data, range, capture, 10 * LIMIT_FIND_COUNT);
    if let Some(last) = found.into_iter().last() {
        return Some(last);
    }
    let end = full_range(buffer).end;
    if start != end {
        return previous_multiline(buffer, data, end, capture);
    }
    None
}

fn previous_line_by_line(
    buffer: &TextBuffer,
    searcher: &mut Searcher,
    start: Position,
    capture: bool,
) -> Option<FindMatch> {
    let count = buffer.line_count();
    let first = buffer.line(start.line);
    let before = &first[..byte_at(&first, start.column)];
    if let Some(found) = last_in_line(searcher, before, start.line, capture) {
        return Some(found);
    }
    (1..=count).find_map(|passed| {
        let line = (count + start.line - passed - 1) % count + 1;
        last_in_line(searcher, &buffer.line(line), line, capture)
    })
}

fn last_in_line(
    searcher: &mut Searcher,
    text: &str,
    line: usize,
    capture: bool,
) -> Option<FindMatch> {
    searcher.reset(0);
    let mut last = None;
    while let Some(m) = searcher.next(text) {
        last = Some(m);
    }
    let m = last?;
    let range = Range::new(
        line,
        column_at(text, m.range.start),
        line,
        column_at(text, m.range.end),
    );
    Some(make_match(range, text, &m, capture))
}

/// The class of a char for whole words, as `WordCharacterClassifier` gives it.
fn is_regular(separators: &str, c: char) -> bool {
    c != ' ' && c != '\t' && !separators.contains(c)
}

/// `isValidMatch`: the match, from byte `start` to byte `end` of `text`, is a whole word. A line
/// break, whitespace or a separator around it, or at its own edges, makes it one.
pub fn is_valid_match(separators: &str, text: &str, start: usize, end: usize) -> bool {
    let boundary = |c: Option<char>| match c {
        None => true,
        Some('\r' | '\n') => true,
        Some(c) => !is_regular(separators, c),
    };
    let inner = &text[start..end];
    let left = start == 0
        || boundary(text[..start].chars().next_back())
        || (!inner.is_empty() && boundary(inner.chars().next()));
    let right = end == text.len()
        || boundary(text[end..].chars().next())
        || (!inner.is_empty() && boundary(inner.chars().next_back()));
    left && right
}

/// Runs a regular expression again and again over one text, as VS Code's `Searcher` does: an
/// empty match moves on by one character, and a match that is not a whole word is skipped.
struct Searcher<'a> {
    data: &'a SearchData,
    /// Where the next search starts, in bytes: JavaScript's `lastIndex`.
    last_index: usize,
    previous: Option<(usize, usize)>,
}

impl<'a> Searcher<'a> {
    fn new(data: &'a SearchData) -> Self {
        Self {
            data,
            last_index: 0,
            previous: None,
        }
    }

    fn reset(&mut self, last_index: usize) {
        self.last_index = last_index;
        self.previous = None;
    }

    fn next(&mut self, text: &str) -> Option<regress::Match> {
        loop {
            if self.previous.is_some_and(|(_, end)| end == text.len()) {
                return None;
            }
            if self.last_index > text.len() {
                return None;
            }
            let m = self.data.regex.find_from(text, self.last_index).next()?;
            let (start, end) = (m.range.start, m.range.end);
            self.last_index = end;
            if self.previous == Some((start, end)) {
                if start != end {
                    return None;
                }
                // An empty match does not move on by itself.
                self.last_index += text[end..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            self.previous = Some((start, end));
            let separators = self.data.word_separators.as_deref();
            if separators.is_none_or(|separators| is_valid_match(separators, text, start, end)) {
                return Some(m);
            }
        }
    }
}
```

In `docs/reference/crates.md`:

```diff
--- a/docs/reference/crates.md
+++ b/docs/reference/crates.md
@@ -42,7 +42,8 @@ crates we choose directly.
 | `onig` | 6.5.3 | 2026-04-27 | MIT | 32856261 |  | keep |
 | `nucleo` | 0.5.0 | 2024-04-02 | MPL-2.0 | 677695 | no release in 12 months | keep |
 | `regex` | 1.13.2 | 2026-11-18 | MIT OR Apache-2.0 | 399215660 |  | keep |
-| `fancy-regex` | 0.21.0 | 2026-12-03 | MIT | 138255195 |  | keep |
+| `fancy-regex` | 0.21.0 | 2026-12-03 | MIT | 138255195 |  | not needed (P11) |
+| `regress` | 0.12.0 | 2026-08-23 | MIT OR Apache-2.0 | 18793377 |  | keep |
 | `notify` | 9.0.0 | 2026-11-21 | CC0-1.0 | 72959770 |  | keep |
 | `ignore` | 0.4.35 | 2026-11-22 | Unlicense OR MIT | 66288470 |  | keep |
 | `grep-searcher` | 0.1.18 | 2026-11-22 | Unlicense OR MIT | 14347804 |  | keep |
```

In `scripts/crate-review.ps1`:

```diff
--- a/scripts/crate-review.ps1
+++ b/scripts/crate-review.ps1
@@ -20,7 +20,7 @@ param(
         'tracing', 'tracing-subscriber', 'tracing-appender', 'serde', 'serde_json',
         'jsonc-parser', 'rmp-serde', 'redb', 'dunce', 'directories',
         'ropey', 'unicode-segmentation', 'unicode-width', 'encoding_rs', 'chardetng',
-        'tree-sitter', 'onig', 'nucleo', 'regex', 'fancy-regex',
+        'tree-sitter', 'onig', 'nucleo', 'regex', 'fancy-regex', 'regress',
         'notify', 'ignore', 'grep-searcher', 'grep-regex', 'trash', 'gix', 'imara-diff',
         'lsp-types', 'async-lsp', 'alacritty_terminal', 'portable-pty',
         'deno_core', 'zip', 'reqwest', 'semver',
```

- [ ] **Step 5: Run the tests, and see them pass**

Run: `cargo test -p editor --test search --test replace`
Expect: 46 and 8 tests pass. Then `cargo deny check bans licenses sources`: `bans ok, licenses ok, sources ok`.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy -p editor --all-targets -- -D warnings
git add Cargo.lock crates/editor docs/reference/crates.md scripts/crate-review.ps1
git commit -m "feat(editor): search and replace patterns as VS Code's find has them"
```

---

### Task 2: The `editor.find` settings

**Files:**
- Modify: `crates/editor/src/options.rs`, `crates/editor/src/lib.rs`, `crates/settings/src/values.rs`
- Test: `crates/settings/src/values.rs` (tests at the bottom)

**Interfaces:**
- Consumes: `EditorOptions` and `Settings::parse` as they are on `main`.
- Produces:
  - `EditorOptions::find: FindOptions`
  - `FindOptions { cursor_move_on_type: bool, find_on_type: bool, seed_search_string_from_selection: SeedSearchString, auto_find_in_selection: AutoFindInSelection, loop_search: bool, close_on_result: bool }`, with VS Code's defaults `true, true, Always, Never, true, false`
  - `SeedSearchString::{Never, Always, Selection}`, `AutoFindInSelection::{Never, Always, Multiline}`

VS Code reads `seedSearchStringFromSelection` and `autoFindInSelection` also as `true` and `false`, from older versions; so does this.

- [ ] **Step 1: Write the failing tests**

In `crates/settings/src/values.rs`:

```diff
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -139,7 +139,7 @@ fn ligatures(value: &Value) -> Option<bool> {
 
 #[cfg(test)]
 mod tests {
-    use editor::FontOptions;
+    use editor::{FindOptions, FontOptions};
 
     use super::*;
 
@@ -163,6 +163,12 @@ mod tests {
             "editor.emptySelectionClipboard": false,
             "editor.multiCursorPaste": "full",
             "editor.scrollBeyondLastLine": false,
+            "editor.find.cursorMoveOnType": false,
+            "editor.find.findOnType": false,
+            "editor.find.seedSearchStringFromSelection": "selection",
+            "editor.find.autoFindInSelection": "multiline",
+            "editor.find.loop": false,
+            "editor.find.closeOnResult": true,
             "files.eol": "\n",
         }"#;
         let expected = Settings {
@@ -185,6 +191,14 @@ mod tests {
                 empty_selection_clipboard: false,
                 spread_paste: false,
                 scroll_beyond_last_line: false,
+                find: FindOptions {
+                    cursor_move_on_type: false,
+                    find_on_type: false,
+                    seed_search_string_from_selection: SeedSearchString::Selection,
+                    auto_find_in_selection: AutoFindInSelection::Multiline,
+                    loop_search: false,
+                    close_on_result: true,
+                },
             },
             eol: Eol::Lf,
         };
@@ -202,6 +216,8 @@ mod tests {
             "editor.indentSize": "tabSize",
             "editor.insertSpaces": null,
             "editor.multiCursorPaste": "some",
+            "editor.find.seedSearchStringFromSelection": "word",
+            "editor.find.loop": 0,
             "files.eol": "auto"
         }"#;
         assert_eq!(Settings::parse(text), Ok(Settings::default()));
@@ -223,4 +239,19 @@ mod tests {
         assert_eq!(editor.font.weight, 600.0);
         assert_eq!(editor.line_numbers, LineNumbers::Off);
     }
+
+    #[test]
+    fn find_settings_can_be_one_object() {
+        let text = r#"{
+            "editor.find": { "loop": false, "seedSearchStringFromSelection": false },
+            "editor.find.autoFindInSelection": true
+        }"#;
+        let find = Settings::parse(text).unwrap().editor.find;
+        assert!(!find.loop_search);
+        assert_eq!(
+            find.seed_search_string_from_selection,
+            SeedSearchString::Never
+        );
+        assert_eq!(find.auto_find_in_selection, AutoFindInSelection::Always);
+    }
 }
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p settings --lib values`
Expect: it does not compile: ``unresolved import `editor::FindOptions` `` and ``struct `editor::EditorOptions` has no field named `find` ``.

- [ ] **Step 3: Write the code**

In `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -29,7 +29,9 @@ pub use display::{MAX_LINE_CHARS, display_columns, display_offset, display_text}
 pub use editor::Editor;
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
-pub use options::{EditorOptions, FontOptions, LineNumbers};
+pub use options::{
+    AutoFindInSelection, EditorOptions, FindOptions, FontOptions, LineNumbers, SeedSearchString,
+};
 pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
     Scroll, ScrollSize, drag_scroll_speed, reveal, visible_lines, wheel_pixels, wheel_scroll,
```

In `crates/editor/src/options.rs`:

```diff
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -58,6 +58,8 @@ pub struct EditorOptions {
     /// `editor.multiCursorPaste` is `spread`: one line per cursor when the numbers match.
     pub spread_paste: bool,
     pub scroll_beyond_last_line: bool,
+    /// `editor.find.*`.
+    pub find: FindOptions,
 }
 
 impl Default for EditorOptions {
@@ -75,6 +77,54 @@ impl Default for EditorOptions {
             empty_selection_clipboard: true,
             spread_paste: true,
             scroll_beyond_last_line: true,
+            find: FindOptions::default(),
+        }
+    }
+}
+
+/// `editor.find.seedSearchStringFromSelection`: what Ctrl+F puts in the find input.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+pub enum SeedSearchString {
+    Never,
+    /// The selection, or the word at the cursor.
+    Always,
+    /// Only a selection.
+    Selection,
+}
+
+/// `editor.find.autoFindInSelection`: when Ctrl+F turns on Find in Selection.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+pub enum AutoFindInSelection {
+    Never,
+    Always,
+    /// When the selection spans lines.
+    Multiline,
+}
+
+/// The `editor.find.*` settings.
+#[derive(Clone, Debug, PartialEq, Eq)]
+pub struct FindOptions {
+    /// `cursorMoveOnType`: typing in the find input selects the next match.
+    pub cursor_move_on_type: bool,
+    /// `findOnType`: typing in the find input searches.
+    pub find_on_type: bool,
+    pub seed_search_string_from_selection: SeedSearchString,
+    pub auto_find_in_selection: AutoFindInSelection,
+    /// `loop`: Find Next goes from the last match to the first.
+    pub loop_search: bool,
+    /// `closeOnResult`: Enter in the find input closes it once it lands on a match.
+    pub close_on_result: bool,
+}
+
+impl Default for FindOptions {
+    fn default() -> Self {
+        Self {
+            cursor_move_on_type: true,
+            find_on_type: true,
+            seed_search_string_from_selection: SeedSearchString::Always,
+            auto_find_in_selection: AutoFindInSelection::Never,
+            loop_search: true,
+            close_on_result: false,
         }
     }
 }
```

In `crates/settings/src/values.rs`:

```diff
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -3,7 +3,7 @@
 //! `src/vs/editor/common/services/modelService.ts`.
 
 use buffer::Eol;
-use editor::{EditorOptions, LineNumbers};
+use editor::{AutoFindInSelection, EditorOptions, LineNumbers, SeedSearchString};
 use serde_json::{Map, Value};
 
 use crate::json;
@@ -41,6 +41,12 @@ impl Settings {
     }
 
     fn set(&mut self, name: &str, value: &Value) {
+        if let ("editor.find", Value::Object(object)) = (name, value) {
+            for (key, value) in object {
+                self.set(&format!("editor.find.{key}"), value);
+            }
+            return;
+        }
         let editor = &mut self.editor;
         match name {
             "files.eol" => match value.as_str() {
@@ -83,6 +89,38 @@ impl Settings {
                 _ => {}
             },
             "editor.scrollBeyondLastLine" => set(&mut editor.scroll_beyond_last_line, flag(value)),
+            "editor.find.cursorMoveOnType" => {
+                set(&mut editor.find.cursor_move_on_type, flag(value))
+            }
+            "editor.find.findOnType" => set(&mut editor.find.find_on_type, flag(value)),
+            "editor.find.seedSearchStringFromSelection" => {
+                let seed = match value {
+                    Value::Bool(true) => Some(SeedSearchString::Always),
+                    Value::Bool(false) => Some(SeedSearchString::Never),
+                    _ => match value.as_str() {
+                        Some("never") => Some(SeedSearchString::Never),
+                        Some("always") => Some(SeedSearchString::Always),
+                        Some("selection") => Some(SeedSearchString::Selection),
+                        _ => None,
+                    },
+                };
+                set(&mut editor.find.seed_search_string_from_selection, seed);
+            }
+            "editor.find.autoFindInSelection" => {
+                let auto = match value {
+                    Value::Bool(true) => Some(AutoFindInSelection::Always),
+                    Value::Bool(false) => Some(AutoFindInSelection::Never),
+                    _ => match value.as_str() {
+                        Some("never") => Some(AutoFindInSelection::Never),
+                        Some("always") => Some(AutoFindInSelection::Always),
+                        Some("multiline") => Some(AutoFindInSelection::Multiline),
+                        _ => None,
+                    },
+                };
+                set(&mut editor.find.auto_find_in_selection, auto);
+            }
+            "editor.find.loop" => set(&mut editor.find.loop_search, flag(value)),
+            "editor.find.closeOnResult" => set(&mut editor.find.close_on_result, flag(value)),
             _ => {}
         }
     }
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p settings --lib values`
Expect: 4 tests pass. Then `cargo test --workspace`: everything passes.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings
git commit -m "feat(settings): read the editor.find settings"
```

---

### Task 3: Find and replace in the editor

**Files:**
- Create: `crates/editor/src/find.rs`
- Modify: `crates/editor/src/editor.rs`, `edit.rs`, `multi_cursor.rs`, `lib.rs`
- Test: `crates/editor/tests/find_model.rs`, `find_controller.rs`, `find.rs` (new)

**Interfaces:**
- Consumes: from Task 1 `SearchParams`, `find_matches`, `find_next_match`, `find_previous_match`, `ReplacePattern`; from Task 2 `FindOptions`, `SeedSearchString`, `AutoFindInSelection`.
- Produces, all on `Editor` unless named otherwise:
  - `FindState { search_string, replace_string: String, is_revealed, is_replace_revealed, is_regex, whole_word, match_case, preserve_case: bool, search_scope: Option<Vec<Range>>, matches_position, matches_count: usize, current_match: Option<Range>, loop_search: bool }` with `can_navigate_back(&self) -> bool` and `can_navigate_forward(&self) -> bool`; `find_state(&self) -> &FindState`
  - `FindChange` with an `Option` of every field of `FindState` that can be set (`search_scope: Option<Option<Vec<Range>>>`); `change_find(&mut self, change: FindChange, move_cursor: bool)`
  - `FindStart { force_reveal_replace: bool, seed: Seed, seed_from_non_empty_selection: bool, update_search_scope: bool, loop_search: bool }`, `Seed::{None, Single, Multiple}`, `start_find(&mut self, start: FindStart, change: FindChange)`
  - `close_find`, `toggle_find(FindToggle::{MatchCase, WholeWord, Regex, PreserveCase})`, `toggle_find_in_selection`, `find_input_focused`, `set_find_search_string(&str)`, `refresh_find`, `find_next`, `find_previous`, `find_go_to_match(usize)`, `replace_one`, `replace_all`, `select_all_matches` (the last six return `bool`), `find_search_params(&self) -> SearchParams`
  - `find_highlights(&self) -> Option<FindHighlights>`, `FindHighlights { matches: Vec<Range>, current: Option<Range>, scopes: Vec<Range>, range_highlight: Option<Range> }` (`Default`)
  - The commands, which return where the keyboard goes, `FindFocus::{Keep, FindInput, ReplaceInput, Editor}`: `start_find_action()`, `start_find_replace_action(find_input_focused: bool)`, `start_find_with_args(FindArgs)`, `start_find_with_selection()`, `find_match_action(next: bool, find_input_focused: bool)`, `selection_match_find_action(next: bool)`
  - `FindArgs { search_string, replace_string: Option<String>, is_regex, match_whole_word, is_case_sensitive, preserve_case, find_in_selection: Option<bool> }` (`Default`)
  - `select_highlights(&mut self, text_focused: bool)`
  - `MATCHES_LIMIT: usize = 19_999`

The find state is the widget's state without the widget: the UI shows it and calls the commands. Every edit of the text goes through `Editor::push`, and every move of the cursors through `Editor::set_cursors`; there the find model learns of both, as VS Code's listens to the model and the cursors. The tests port `findModel.test.ts` and `findController.test.ts` one to one; their helpers turn VS Code's calls into these.

- [ ] **Step 1: Write the failing tests**

Create `crates/editor/tests/find.rs`:

```rust
//! Find and replace where xscode chose its own way: matches are found again before the next
//! frame, Find in Selection moves with edits, and replacing is one undo step.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange};

fn editor(text: &str) -> Editor {
    Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
}

fn search(editor: &mut Editor, search: &str, replace: &str) {
    editor.start_find_action();
    let change = FindChange {
        search_string: Some(search.into()),
        replace_string: Some(replace.into()),
        ..FindChange::default()
    };
    editor.change_find(change, false);
}

fn matches(editor: &mut Editor) -> Vec<Range> {
    editor.refresh_find();
    editor
        .find_highlights()
        .map(|h| h.matches)
        .unwrap_or_default()
}

fn scopes(editor: &Editor) -> Vec<Range> {
    editor
        .find_highlights()
        .map(|h| h.scopes)
        .unwrap_or_default()
}

#[test]
fn matches_are_found_again_after_an_edit() {
    let mut editor = editor("a a\nb");
    search(&mut editor, "a", "");
    assert_eq!(matches(&mut editor).len(), 2);
    editor.edit(&[Edit::new(Range::new(2, 1, 2, 2), "a")]);
    assert_eq!(matches(&mut editor).len(), 3);
    assert_eq!(editor.find_state().matches_count, 3);
}

#[test]
fn find_in_selection_moves_with_edits_and_grows_at_its_edges() {
    let mut editor = editor("x\none a\ntwo a\nthree a");
    editor.set_selections(&[Selection::new(Position::new(2, 1), Position::new(3, 6))]);
    editor.start_find_action();
    editor.toggle_find_in_selection();
    let change = FindChange {
        search_string: Some("a".into()),
        ..FindChange::default()
    };
    editor.change_find(change, false);
    assert_eq!(scopes(&editor), [Range::new(2, 1, 3, 6)]);
    assert_eq!(matches(&mut editor).len(), 2);

    // A line above moves the scope down.
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "new\n")]);
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 6)]);
    // Text typed at the end of the scope becomes part of it.
    editor.edit(&[Edit::new(Range::new(4, 6, 4, 6), " a")]);
    editor.refresh_find();
    assert_eq!(scopes(&editor), [Range::new(3, 1, 4, 8)]);
    assert_eq!(matches(&mut editor).len(), 3);
}

#[test]
fn replace_all_is_one_undo_step() {
    let mut editor = editor("a b a\na");
    search(&mut editor, "a", "c");
    editor.replace_all();
    assert_eq!(editor.buffer().text(), "c b c\nc");
    editor.undo();
    assert_eq!(editor.buffer().text(), "a b a\na");
    editor.refresh_find();
    assert_eq!(editor.find_state().matches_count, 3);
}

#[test]
fn replace_one_is_one_undo_step_each() {
    let mut editor = editor("a a");
    search(&mut editor, "a", "bb");
    editor.find_next();
    editor.replace_one();
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "bb bb");
    editor.undo();
    assert_eq!(editor.buffer().text(), "bb a");
}

#[test]
fn replace_one_puts_the_cursor_behind_the_replacement_then_selects_the_next_match() {
    let mut editor = editor("a a a");
    search(&mut editor, "a", "bb");
    editor.find_next();
    assert_eq!(editor.primary().range(), Range::new(1, 1, 1, 2));
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "bb a a");
    assert_eq!(editor.primary().range(), Range::new(1, 4, 1, 5));
    assert_eq!(editor.find_state().matches_position, 1);
    assert_eq!(editor.find_state().matches_count, 2);
}

#[test]
fn closing_find_takes_the_highlights_away() {
    let mut editor = editor("a");
    search(&mut editor, "a", "");
    assert!(editor.find_highlights().is_some());
    editor.close_find();
    assert_eq!(editor.find_highlights(), None);
    assert!(!editor.find_next(), "Find Next needs the widget");
}

#[test]
fn a_match_is_counted_in_chars() {
    let mut editor = editor("😀 x 😀 x");
    search(&mut editor, "x", "");
    assert_eq!(
        matches(&mut editor),
        [Range::new(1, 3, 1, 4), Range::new(1, 7, 1, 8)]
    );
}
```

Create `crates/editor/tests/find_controller.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/editor/contrib/find/test/browser/find.test.ts`,
//! `findController.test.ts` and one test of
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation). The tests of the macOS
//! find clipboard and of the options kept per workspace are not here: neither exists yet.
//! `TestFindController` says the find input has the keyboard when the last start focused it;
//! here the test passes that to the action.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{
    AutoFindInSelection, Editor, EditorOptions, FindArgs, FindChange, FindFocus, FindStart,
    FindToggle, Seed,
};

fn editor(lines: &[&str]) -> Editor {
    editor_with(lines, EditorOptions::default())
}

fn editor_with(lines: &[&str], options: EditorOptions) -> Editor {
    Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options)
}

fn select(editor: &mut Editor, r: [usize; 4]) {
    editor.set_selections(&[selection(r)]);
}

fn selection(r: [usize; 4]) -> Selection {
    Selection::new(Position::new(r[0], r[1]), Position::new(r[2], r[3]))
}

fn array(r: Range) -> [usize; 4] {
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

fn selections(editor: &Editor) -> Vec<[usize; 4]> {
    editor
        .selections()
        .iter()
        .map(|s| array(s.range()))
        .collect()
}

fn search_string(editor: &Editor) -> &str {
    &editor.find_state().search_string
}

/// `controller.start` with no seed and no focus change.
fn start(editor: &mut Editor, update_search_scope: bool) {
    let start = FindStart {
        force_reveal_replace: false,
        seed: Seed::None,
        seed_from_non_empty_selection: false,
        update_search_scope,
        loop_search: true,
    };
    editor.start_find(start, FindChange::default());
}

// find.test.ts

#[test]
fn search_string_at_position() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    // The cursor is at the very top of the file, at the first ABC.
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    assert_eq!(at(&editor).as_deref(), Some("ABC"));
    // The cursor at the end of ABC.
    select(&mut editor, [1, 3, 1, 3]);
    assert_eq!(at(&editor).as_deref(), Some("ABC"));
    // The cursor in DEF.
    select(&mut editor, [1, 5, 1, 5]);
    assert_eq!(at(&editor).as_deref(), Some("DEF"));
}

#[test]
fn search_string_with_selection() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    select(&mut editor, [1, 1, 1, 2]);
    assert_eq!(at(&editor).as_deref(), Some("A"));
    select(&mut editor, [1, 2, 1, 4]);
    assert_eq!(at(&editor).as_deref(), Some("BC"));
    select(&mut editor, [1, 2, 1, 7]);
    assert_eq!(at(&editor).as_deref(), Some("BC DE"));
}

#[test]
fn search_string_with_multiline_selection() {
    let mut editor = editor(&["ABC DEF", "0123 456"]);
    let at = |editor: &Editor| editor.selection_search_string(Seed::Single, false);
    // The first line and its line break.
    select(&mut editor, [1, 1, 2, 1]);
    assert_eq!(at(&editor), None);
    // The first line and part of the second.
    select(&mut editor, [1, 1, 2, 4]);
    assert_eq!(at(&editor), None);
    // The end of the first line and part of the second.
    select(&mut editor, [1, 7, 2, 4]);
    assert_eq!(at(&editor), None);
}

// findController.test.ts

#[test]
fn issue_151311_find_with_args_respects_search_string() {
    for search in [None, Some(""), Some("explicit")] {
        let mut editor = editor(&["needle"]);
        select(&mut editor, [1, 1, 1, 7]);
        for _ in 0..3 {
            editor.start_find_with_args(FindArgs {
                search_string: search.map(str::to_owned),
                is_regex: Some(true),
                ..FindArgs::default()
            });
            assert_eq!(search_string(&editor), search.unwrap_or("needle"));
        }
    }
}

#[test]
fn issue_1857_f3_find_next_acts_like_find_under_cursor() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC"]);
    // Ctrl+F shows the find widget.
    editor.start_find_action();
    // Typing ABC.
    for typed in ["A", "AB", "ABC"] {
        let typed = FindChange {
            search_string: Some(typed.into()),
            ..FindChange::default()
        };
        editor.change_find(typed, true);
    }
    // The first ABC is selected.
    assert_eq!(selections(&editor), [[1, 1, 1, 4]]);
    // Escape closes the find widget, and the selection stays.
    editor.close_find();
    assert_eq!(selections(&editor), [[1, 1, 1, 4]]);

    // Delete it and type XYZ.
    editor.push_undo_stop();
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 4), "")]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "XYZ")]);
    editor.push_undo_stop();
    assert_eq!(editor.buffer().line(1), "XYZ");
    assert_eq!(selections(&editor), [[1, 4, 1, 4]]);

    // F3 finds the next ABC, not the XYZ under the cursor.
    let focus = editor.find_match_action(true, false);
    assert_eq!(search_string(&editor), "ABC");
    assert_eq!(focus, FindFocus::Keep);
}

#[test]
fn issue_3090_f3_loops_with_two_matches_on_one_line() {
    let mut editor = editor(&["import nls = require('vs/nls');"]);
    select(&mut editor, [1, 9, 1, 9]);
    editor.find_match_action(true, false);
    assert_eq!(selections(&editor), [[1, 26, 1, 29]]);
    editor.find_match_action(true, false);
    assert_eq!(selections(&editor), [[1, 8, 1, 11]]);
}

#[test]
fn issue_6149_selected_text_is_escaped_for_a_regex_search() {
    let mut editor = editor(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3  * 5)"]);
    select(&mut editor, [1, 9, 1, 13]);
    editor.toggle_find(FindToggle::Regex);
    editor.start_find_action();
    editor.find_match_action(true, true);
    assert_eq!(selections(&editor), [[2, 9, 2, 13]]);
    editor.find_match_action(true, true);
    assert_eq!(selections(&editor), [[1, 9, 1, 13]]);
}

#[test]
fn issue_41027_replace_keeps_the_search_string_while_the_find_input_has_focus() {
    let mut editor = editor(&["test"]);
    // Upstream toggles regex here, but its tests share a store of find options in which
    // issue #6149 left regex on: the toggle turns it off, and `tes.` is not escaped.
    editor.set_find_search_string("tes.");
    start(&mut editor, false);
    // The start focused the find input.
    editor.find_match_action(true, true);
    editor.start_find_replace_action(true);
    assert_eq!(search_string(&editor), "tes.");
}

fn close_on_result(close: bool) -> EditorOptions {
    let mut options = EditorOptions::default();
    options.find.close_on_result = close;
    options
}

#[test]
fn close_on_result_closes_the_find_widget_when_navigation_finds_a_match() {
    let mut editor = editor_with(&["ABC", "ABC", "XYZ"], close_on_result(true));
    assert_eq!(editor.start_find_action(), FindFocus::FindInput);
    assert!(editor.find_state().is_revealed);
    let abc = FindChange {
        search_string: Some("ABC".into()),
        ..FindChange::default()
    };
    editor.change_find(abc, true);
    assert_eq!(editor.find_match_action(true, true), FindFocus::Editor);
    assert!(!editor.find_state().is_revealed);
}

#[test]
fn close_on_result_keeps_the_find_widget_open_without_a_match() {
    let mut editor = editor_with(&["ABC", "DEF", "XYZ"], close_on_result(true));
    editor.start_find_action();
    assert!(editor.find_state().is_revealed);
    let none = FindChange {
        search_string: Some("NO_MATCH".into()),
        ..FindChange::default()
    };
    editor.change_find(none, true);
    editor.find_match_action(true, true);
    assert_eq!(editor.find_state().matches_count, 0);
    assert!(editor.find_state().is_revealed);
}

#[test]
fn close_on_result_off_keeps_the_find_widget_open_after_navigation() {
    let mut editor = editor_with(&["ABC", "ABC", "XYZ"], close_on_result(false));
    editor.start_find_action();
    assert!(editor.find_state().is_revealed);
    let abc = FindChange {
        search_string: Some("ABC".into()),
        ..FindChange::default()
    };
    editor.change_find(abc, true);
    editor.find_match_action(true, true);
    assert!(editor.find_state().is_revealed);
}

#[test]
fn issue_9043_closing_the_find_widget_clears_the_search_scope() {
    let mut editor = editor(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"]);
    start(&mut editor, false);
    assert_eq!(editor.find_state().search_scope, None);
    let scope = vec![Range::new(1, 1, 1, 5)];
    editor.change_find(
        FindChange {
            search_scope: Some(Some(scope.clone())),
            ..FindChange::default()
        },
        false,
    );
    assert_eq!(editor.find_state().search_scope, Some(scope));
    editor.close_find();
    assert_eq!(editor.find_state().search_scope, None);
}

#[test]
fn issue_18111_regex_replace_with_a_single_space() {
    let mut editor = editor(&["HRESULT OnAmbientPropertyChange(DISPID   dispid);"]);
    editor.start_find_action();
    let search = FindChange {
        search_string: Some(r"\b\s{3}\b".into()),
        replace_string: Some(" ".into()),
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(search, false);
    editor.find_next();
    assert_eq!(selections(&editor), [[1, 39, 1, 42]]);
    editor.replace_one();
    assert_eq!(
        editor.buffer().text(),
        "HRESULT OnAmbientPropertyChange(DISPID dispid);"
    );
}

#[test]
fn issue_24714_regex_with_caret_in_search_and_replace() {
    let mut editor = editor(&["", "line2", "line3"]);
    editor.start_find_action();
    let search = FindChange {
        search_string: Some("^".into()),
        replace_string: Some("x".into()),
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(search, false);
    editor.find_next();
    assert_eq!(selections(&editor), [[2, 1, 2, 1]]);
    editor.replace_one();
    assert_eq!(editor.buffer().text(), "\nxline2\nline3");
}

#[test]
fn issue_38232_find_next_selection_with_regex() {
    let mut editor = editor(&["([funny]", "", "([funny]"]);
    let regex = FindChange {
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(regex, false);
    select(&mut editor, [1, 1, 1, 9]);
    // Ctrl+F3
    editor.selection_match_find_action(true);
    assert_eq!(selections(&editor), [[3, 1, 3, 9]]);
}

#[test]
fn issue_38232_find_next_selection_with_regex_and_the_find_widget_open() {
    let mut editor = editor(&["([funny]", "", "([funny]"]);
    editor.start_find_action();
    let regex = FindChange {
        is_regex: Some(true),
        ..FindChange::default()
    };
    editor.change_find(regex, false);
    select(&mut editor, [1, 1, 1, 9]);
    editor.selection_match_find_action(true);
    assert_eq!(selections(&editor), [[3, 1, 3, 9]]);
}

#[test]
fn issue_47400_find_with_selection_takes_several_lines() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC", "ABC"]);
    select(&mut editor, [1, 1, 1, 1]);
    editor.start_find_action();
    select(&mut editor, [1, 1, 2, 4]);
    editor.start_find_with_selection();
    let lines: Vec<&str> = search_string(&editor).split('\n').collect();
    assert_eq!(lines, ["ABC", "ABC"]);
    select(&mut editor, [3, 1, 3, 1]);
    editor.start_find_with_selection();
}

#[test]
fn issue_109756_find_with_selection_takes_the_word_at_the_cursor() {
    let mut editor = editor(&["ABC", "ABC", "XYZ", "ABC", "ABC"]);
    select(&mut editor, [1, 2, 1, 2]);
    editor.start_find_with_selection();
    assert_eq!(search_string(&editor), "ABC");
}

fn auto_find_in_selection(auto: AutoFindInSelection) -> EditorOptions {
    let mut options = EditorOptions::default();
    options.find.auto_find_in_selection = auto;
    options
}

const VARS: &[&str] = &["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"];

#[test]
fn issue_27083_the_search_scope_follows_the_selection_when_the_widget_opens() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 1, 2, 1]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 1, 2, 1)])
    );
    editor.close_find();
    editor.set_selections(&[selection([1, 1, 2, 1]), selection([2, 1, 2, 5])]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 1, 2, 1), Range::new(2, 1, 2, 5)])
    );
}

#[test]
fn issue_58604_an_empty_selection_is_no_search_scope() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 2, 1, 2]);
    start(&mut editor, true);
    assert_eq!(editor.find_state().search_scope, None);
}

#[test]
fn issue_58604_a_selection_is_the_search_scope() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Always));
    select(&mut editor, [1, 2, 1, 3]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 2, 1, 3)])
    );
}

#[test]
fn issue_27083_find_in_selection_when_lines_are_selected() {
    let mut editor = editor_with(VARS, auto_find_in_selection(AutoFindInSelection::Multiline));
    select(&mut editor, [1, 6, 2, 1]);
    start(&mut editor, true);
    assert_eq!(
        editor.find_state().search_scope,
        Some(vec![Range::new(1, 6, 2, 1)])
    );
}

// multicursor.test.ts

#[test]
fn issue_5400_select_all_occurrences_uses_the_find_regex() {
    let mut editor = editor(&["something", "someething", "someeething", "nothing"]);
    select(&mut editor, [1, 1, 1, 1]);
    let find = FindChange {
        search_string: Some("some+thing".into()),
        is_regex: Some(true),
        is_revealed: Some(true),
        ..FindChange::default()
    };
    editor.change_find(find, false);
    // The keyboard is in the find widget.
    editor.select_highlights(false);
    assert_eq!(
        selections(&editor),
        [[1, 1, 1, 10], [2, 1, 2, 11], [3, 1, 3, 12]]
    );
    assert_eq!(search_string(&editor), "some+thing");
}
```

Create `crates/editor/tests/find_model.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/editor/contrib/find/test/browser/findModel.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation). Upstream runs each test twice, the second time on
//! a piece tree built from three chunks; a rope has no chunks to get wrong, so they run once.
//! `new FindModelBoundToEditorModel` is `open` here and `findModel.dispose()` is `close_find`.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange, FindStart, Seed};

const TEXT: &[&str] = &[
    "// my cool header",
    "#include \"cool.h\"",
    "#include <iostream>",
    "",
    "int main() {",
    "    cout << \"hello world, Hello!\" << endl;",
    "    cout << \"hello world again\" << endl;",
    "    cout << \"Hello world again\" << endl;",
    "    cout << \"helloworld again\" << endl;",
    "}",
    "// blablablaciao",
    "",
];

fn editor() -> Editor {
    Editor::new(
        TextBuffer::new(&TEXT.join("\n"), Eol::Lf),
        EditorOptions::default(),
    )
}

/// Opens the find model on the find state, as `new FindModelBoundToEditorModel` does.
fn open(editor: &mut Editor) {
    let start = FindStart {
        force_reveal_replace: false,
        seed: Seed::None,
        seed_from_non_empty_selection: false,
        update_search_scope: false,
        loop_search: editor.find_state().loop_search,
    };
    editor.start_find(start, FindChange::default());
}

fn range(r: [usize; 4]) -> Range {
    Range::new(r[0], r[1], r[2], r[3])
}

fn array(r: Range) -> [usize; 4] {
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

#[track_caller]
fn assert_find_state(
    editor: &mut Editor,
    cursor: [usize; 4],
    highlighted: Option<[usize; 4]>,
    decorations: &[[usize; 4]],
) {
    assert_eq!(array(editor.primary().range()), cursor, "cursor");
    let highlights = editor.find_highlights();
    let current = highlights.as_ref().and_then(|h| h.current).map(array);
    let matches: Vec<[usize; 4]> = highlights
        .map(|h| h.matches.into_iter().map(array).collect())
        .unwrap_or_default();
    assert_eq!(
        (current, matches),
        (highlighted, decorations.to_vec()),
        "state"
    );
}

/// A click: `CoreNavigationCommands.MoveTo`.
fn move_to(editor: &mut Editor, line: usize, column: usize) {
    editor.set_selections(&[Selection::cursor(Position::new(line, column))]);
}

fn select(editor: &mut Editor, r: [usize; 4]) {
    let r = range(r);
    editor.set_selections(&[Selection::new(r.start, r.end)]);
}

/// `model.setValue`
fn set_value(editor: &mut Editor, text: &str) {
    let buffer = editor.buffer();
    let last = buffer.line_count();
    let all = Range::new(1, 1, last, buffer.line_max_column(last));
    editor.edit(&[Edit::new(all, text)]);
}

#[track_caller]
fn assert_selections(editor: &Editor, expected: &[[usize; 4]]) {
    let actual: Vec<[usize; 4]> = editor
        .selections()
        .iter()
        .map(|s| array(s.range()))
        .collect();
    assert_eq!(actual, expected);
}

/// incremental find from beginning of file
#[test]
fn incremental_find_from_beginning_of_file() {
    let mut editor = editor();
    move_to(&mut editor, 1, 1);
    open(&mut editor);
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("H".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [1, 12, 1, 13],
        Some([1, 12, 1, 13]),
        &[
            [1, 12, 1, 13],
            [2, 16, 2, 17],
            [6, 14, 6, 15],
            [6, 27, 6, 28],
            [7, 14, 7, 15],
            [8, 14, 8, 15],
            [9, 14, 9, 15],
        ],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("He".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [1, 12, 1, 14],
        Some([1, 12, 1, 14]),
        &[
            [1, 12, 1, 14],
            [6, 14, 6, 16],
            [6, 27, 6, 29],
            [7, 14, 7, 16],
            [8, 14, 8, 16],
            [9, 14, 9, 16],
        ],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("Hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    // simulate toggling on `matchCase`
    editor.change_find(
        FindChange {
            match_case: Some(true),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[[6, 27, 6, 32], [8, 14, 8, 19]],
    );
    // simulate typing the search string
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    // simulate toggling on `wholeWord`
    editor.change_find(
        FindChange {
            whole_word: Some(true),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19]],
    );
    // simulate toggling off `matchCase`
    editor.change_find(
        FindChange {
            match_case: Some(false),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    // simulate toggling off `wholeWord`
    editor.change_find(
        FindChange {
            whole_word: Some(false),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    // simulate adding a search scope
    editor.change_find(
        FindChange {
            search_scope: Some(Some(vec![Range::new(8, 1, 10, 1)])),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19], [9, 14, 9, 19]],
    );
    // simulate removing the search scope
    editor.change_find(
        FindChange {
            search_scope: Some(None),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
}

/// find model removes its decorations
#[test]
fn find_model_removes_its_decorations() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
}

/// find model updates state matchesCount
#[test]
fn find_model_updates_state_matchescount() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.change_find(
        FindChange {
            search_string: Some("helloo".into()),
            ..FindChange::default()
        },
        false,
    );
    assert_eq!(editor.find_state().matches_count, 0);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// find model reacts to position change
#[test]
fn find_model_reacts_to_position_change() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.change_find(
        FindChange {
            search_string: Some("Hello".into()),
            ..FindChange::default()
        },
        true,
    );
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.close_find();
}

/// find model next
#[test]
fn find_model_next() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find model next stays in scope
#[test]
fn find_model_next_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// multi-selection find model next stays in scope (overlap)
#[test]
fn multi_selection_find_model_next_stays_in_scope_overlap() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 8, 2), Range::new(8, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// multi-selection find model next stays in scope
#[test]
fn multi_selection_find_model_next_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            match_case: Some(true),
            whole_word: Some(false),
            search_scope: Some(Some(vec![Range::new(6, 1, 7, 38), Range::new(9, 3, 9, 38)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [9, 14, 9, 19],
        Some([9, 14, 9, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.close_find();
}

/// find model prev
#[test]
fn find_model_prev() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find model prev stays in scope
#[test]
fn find_model_prev_stays_in_scope() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 9, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.close_find();
}

/// find model next/prev with no matches
#[test]
fn find_model_next_prev_with_no_matches() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("helloo".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.find_next();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.find_previous();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// find model next/prev respects cursor position
#[test]
fn find_model_next_prev_respects_cursor_position() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// find ^
#[test]
fn find_caret() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 1, 2, 1],
        Some([2, 1, 2, 1]),
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [3, 1, 3, 1],
        Some([3, 1, 3, 1]),
        &[
            [1, 1, 1, 1],
            [2, 1, 2, 1],
            [3, 1, 3, 1],
            [4, 1, 4, 1],
            [5, 1, 5, 1],
            [6, 1, 6, 1],
            [7, 1, 7, 1],
            [8, 1, 8, 1],
            [9, 1, 9, 1],
            [10, 1, 10, 1],
            [11, 1, 11, 1],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find $
#[test]
fn find_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [1, 18, 1, 18],
        Some([1, 18, 1, 18]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 18, 2, 18],
        Some([2, 18, 2, 18]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [3, 20, 3, 20],
        Some([3, 20, 3, 20]),
        &[
            [1, 18, 1, 18],
            [2, 18, 2, 18],
            [3, 20, 3, 20],
            [4, 1, 4, 1],
            [5, 13, 5, 13],
            [6, 43, 6, 43],
            [7, 41, 7, 41],
            [8, 41, 8, 41],
            [9, 40, 9, 40],
            [10, 2, 10, 2],
            [11, 17, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find next ^$
#[test]
fn find_next_caret_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.close_find();
}

/// find .*
#[test]
fn find_dot_star() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some(".*".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find next ^.*$
#[test]
fn find_next_whole_lines() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^.*$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [1, 1, 1, 18],
        Some([1, 1, 1, 18]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 1, 2, 18],
        Some([2, 1, 2, 18]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find prev ^.*$
#[test]
fn find_prev_whole_lines() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^.*$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [11, 1, 11, 17],
        Some([11, 1, 11, 17]),
        &[
            [1, 1, 1, 18],
            [2, 1, 2, 18],
            [3, 1, 3, 20],
            [4, 1, 4, 1],
            [5, 1, 5, 13],
            [6, 1, 6, 43],
            [7, 1, 7, 41],
            [8, 1, 8, 41],
            [9, 1, 9, 40],
            [10, 1, 10, 2],
            [11, 1, 11, 17],
            [12, 1, 12, 1],
        ],
    );
    editor.close_find();
}

/// find prev ^$
#[test]
fn find_prev_caret_dollar() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("^$".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [4, 1, 4, 1],
        Some([4, 1, 4, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.find_previous();
    assert_find_state(
        &mut editor,
        [12, 1, 12, 1],
        Some([12, 1, 12, 1]),
        &[[4, 1, 4, 1], [12, 1, 12, 1]],
    );
    editor.close_find();
}

/// replace hello
#[test]
fn replace_hello() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 27, 6, 32],
        Some([6, 27, 6, 32]),
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, hi!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[6, 14, 6, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [6, 16, 6, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, hi!\" << endl;"
    );
    editor.close_find();
}

/// replace bla
#[test]
fn replace_bla() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("ciao".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 4, 11, 7],
        Some([11, 4, 11, 7]),
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    assert_eq!(editor.buffer().line(11), "// blablablaciao");
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 8, 11, 11],
        Some([11, 8, 11, 11]),
        &[[11, 8, 11, 11], [11, 11, 11, 14]],
    );
    assert_eq!(editor.buffer().line(11), "// ciaoblablaciao");
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [11, 12, 11, 15],
        Some([11, 12, 11, 15]),
        &[[11, 12, 11, 15]],
    );
    assert_eq!(editor.buffer().line(11), "// ciaociaoblaciao");
    editor.replace_one();
    assert_find_state(&mut editor, [11, 16, 11, 16], None, &[]);
    assert_eq!(editor.buffer().line(11), "// ciaociaociaociao");
    editor.close_find();
}

/// replaceAll hello
#[test]
fn replaceall_hello() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    move_to(&mut editor, 6, 20);
    assert_find_state(
        &mut editor,
        [6, 20, 6, 20],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_all();
    assert_find_state(&mut editor, [6, 17, 6, 17], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, hi!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll two spaces with one space
#[test]
fn replaceall_two_spaces_with_one_space() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("  ".into()),
            replace_string: Some(" ".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 1, 6, 3],
            [6, 3, 6, 5],
            [7, 1, 7, 3],
            [7, 3, 7, 5],
            [8, 1, 8, 3],
            [8, 3, 8, 5],
            [9, 1, 9, 3],
            [9, 3, 9, 5],
        ],
    );
    editor.replace_all();
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 1, 6, 3], [7, 1, 7, 3], [8, 1, 8, 3], [9, 1, 9, 3]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "  cout << \"hello world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "  cout << \"hello world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "  cout << \"Hello world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "  cout << \"helloworld again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll bla
#[test]
fn replaceall_bla() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("ciao".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(11), "// ciaociaociaociao");
    editor.close_find();
}

/// replaceAll bla with \\t\\n
#[test]
fn replaceall_bla_with_t_n() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("bla".into()),
            replace_string: Some("<\\n\\t>".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[11, 4, 11, 7], [11, 7, 11, 10], [11, 10, 11, 13]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(11), "// <");
    assert_eq!(editor.buffer().line(12), "\t><");
    assert_eq!(editor.buffer().line(13), "\t><");
    assert_eq!(editor.buffer().line(14), "\t>ciao");
    editor.close_find();
}

/// issue #3516: "replace all" moves page/cursor/focus/scroll to the place of the last replacement
#[test]
fn issue_3516_replace_all_moves_page_cursor_focus_scroll_to_the_place_of_the_last_replacement() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("include".into()),
            replace_string: Some("bar".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[2, 2, 2, 9], [3, 2, 3, 9]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(editor.buffer().line(2), "#bar \"cool.h\"");
    assert_eq!(editor.buffer().line(3), "#bar <iostream>");
    editor.close_find();
}

/// listens to model content changes
#[test]
fn listens_to_model_content_changes() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    set_value(&mut editor, "hello\nhi");
    // VS Code takes the matches away at once and searches again 100 ms later. Here the view
    // searches again before it draws.
    editor.refresh_find();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[1, 1, 1, 6]]);
    editor.close_find();
}

/// selectAllMatches
#[test]
fn selectallmatches() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.select_all_matches();
    assert_selections(
        &editor,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// issue #14143 selectAllMatches should maintain primary cursor if feasible
#[test]
fn issue_14143_selectallmatches_should_maintain_primary_cursor_if_feasible() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("hi".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    select(&mut editor, [7, 14, 7, 19]);
    editor.select_all_matches();
    assert_selections(
        &editor,
        &[
            [7, 14, 7, 19],
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [8, 14, 8, 19],
        ],
    );
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.close_find();
}

/// issue #1914: NPE when there is only one find match
#[test]
fn issue_1914_npe_when_there_is_only_one_find_match() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("cool.h".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[2, 11, 2, 17]]);
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 11, 2, 17],
        Some([2, 11, 2, 17]),
        &[[2, 11, 2, 17]],
    );
    editor.find_next();
    assert_find_state(
        &mut editor,
        [2, 11, 2, 17],
        Some([2, 11, 2, 17]),
        &[[2, 11, 2, 17]],
    );
    editor.close_find();
}

/// replace when search string has look ahed regex
#[test]
fn replace_when_search_string_has_look_ahed_regex() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [8, 16, 8, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replace when search string has look ahed regex and cursor is at the last find match
#[test]
fn replace_when_search_string_has_look_ahed_regex_and_cursor_is_at_the_last_find_match() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    move_to(&mut editor, 8, 14);
    assert_find_state(
        &mut editor,
        [8, 14, 8, 14],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19]],
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [7, 16, 7, 16], None, &[]);
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll when search string has look ahed regex
#[test]
fn replaceall_when_search_string_has_look_ahed_regex() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(?=\\sworld)".into()),
            replace_string: Some("hi".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hi world again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replace when search string has look ahed regex and replace string has capturing groups
#[test]
fn replace_when_search_string_has_look_ahed_regex_and_replace_string_has_capturing_groups() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hel(lo)(?=\\sworld)".into()),
            replace_string: Some("hi$1".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [6, 14, 6, 19],
        Some([6, 14, 6, 19]),
        &[[6, 14, 6, 19], [7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [7, 14, 7, 19],
        Some([7, 14, 7, 19]),
        &[[7, 14, 7, 19], [8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hilo world, Hello!\" << endl;"
    );
    editor.replace_one();
    assert_find_state(
        &mut editor,
        [8, 14, 8, 19],
        Some([8, 14, 8, 19]),
        &[[8, 14, 8, 19]],
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hilo world again\" << endl;"
    );
    editor.replace_one();
    assert_find_state(&mut editor, [8, 18, 8, 18], None, &[]);
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"hilo world again\" << endl;"
    );
    editor.close_find();
}

/// replaceAll when search string has look ahed regex and replace string has capturing groups
#[test]
fn replaceall_when_search_string_has_look_ahed_regex_and_replace_string_has_capturing_groups() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("wo(rl)d(?=.*;$)".into()),
            replace_string: Some("gi$1".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 20, 6, 25],
            [7, 20, 7, 25],
            [8, 20, 8, 25],
            [9, 19, 9, 24],
        ],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello girl, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hello girl again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello girl again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"hellogirl again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replaceAll when search string is multiline and has look ahed regex and replace string has capturing groups
#[test]
fn replaceall_when_search_string_is_multiline_and_has_look_ahed_regex_and_replace_string_has_capturing_groups()
 {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("wo(rl)d(.*;\\n)(?=.*hello)".into()),
            replace_string: Some("gi$1$2".into()),
            is_regex: Some(true),
            match_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 20, 7, 1], [8, 20, 9, 1]],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hello girl, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Hello girl again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// replaceAll preserving case
#[test]
fn replaceall_preserving_case() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("goodbye".into()),
            is_regex: Some(false),
            match_case: Some(false),
            preserve_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
            [9, 14, 9, 19],
        ],
    );
    editor.replace_all();
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"goodbye world, Goodbye!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"goodbye world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \"Goodbye world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"goodbyeworld again\" << endl;"
    );
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    editor.close_find();
}

/// issue #18711 replaceAll with empty string
#[test]
fn issue_18711_replaceall_with_empty_string() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            replace_string: Some("".into()),
            whole_word: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[
            [6, 14, 6, 19],
            [6, 27, 6, 32],
            [7, 14, 7, 19],
            [8, 14, 8, 19],
        ],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \" world, !\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \" world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(8),
        "    cout << \" world again\" << endl;"
    );
    editor.close_find();
}

/// issue #32522 replaceAll with ^ on more than 1000 matches
#[test]
fn issue_32522_replaceall_with_caret_on_more_than_1000_matches() {
    let mut editor = editor();
    let initial: String = (0..1100).map(|i| format!("line{i}\n")).collect();
    set_value(&mut editor, &initial);
    editor.change_find(
        FindChange {
            search_string: Some("^".into()),
            replace_string: Some("a ".into()),
            is_regex: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    editor.replace_all();
    let expected: String = (0..1100).map(|i| format!("a line{i}\n")).collect();
    assert_eq!(editor.buffer().text(), expected + "a ");
    editor.close_find();
}

/// issue #19740 Find and replace capture group/backreference inserts `undefined` instead of empty string
#[test]
fn issue_19740_find_and_replace_capture_group_backreference_inserts_undefined_instead_of_empty_string()
 {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello(z)?".into()),
            replace_string: Some("hi$1".into()),
            is_regex: Some(true),
            match_case: Some(true),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(
        &mut editor,
        [1, 1, 1, 1],
        None,
        &[[6, 14, 6, 19], [7, 14, 7, 19], [9, 14, 9, 19]],
    );
    editor.replace_all();
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[]);
    assert_eq!(
        editor.buffer().line(6),
        "    cout << \"hi world, Hello!\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(7),
        "    cout << \"hi world again\" << endl;"
    );
    assert_eq!(
        editor.buffer().line(9),
        "    cout << \"hiworld again\" << endl;"
    );
    editor.close_find();
}

/// issue #27083. search scope works even if it is a single line
#[test]
fn issue_27083_search_scope_works_even_if_it_is_a_single_line() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            whole_word: Some(true),
            search_scope: Some(Some(vec![Range::new(7, 1, 8, 1)])),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_find_state(&mut editor, [1, 1, 1, 1], None, &[[7, 14, 7, 19]]);
    editor.close_find();
}

/// issue #3516: Control behavior of "Next" operations (not looping back to beginning)
#[test]
fn issue_3516_control_behavior_of_next_operations_not_looping_back_to_beginning() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            loop_search: Some(false),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    // Test next operations
    assert_eq!(editor.find_state().matches_position, 0);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(!editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    // Test previous operations
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(!editor.find_state().can_navigate_back());
}

/// issue #3516: Control behavior of "Next" operations (looping back to beginning)
#[test]
fn issue_3516_control_behavior_of_next_operations_looping_back_to_beginning() {
    let mut editor = editor();
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 5);
    // Test next operations
    assert_eq!(editor.find_state().matches_position, 0);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_next();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    // Test previous operations
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 5);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 4);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 3);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 2);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
    editor.find_previous();
    assert_eq!(editor.find_state().matches_position, 1);
    assert!(editor.find_state().can_navigate_forward());
    assert!(editor.find_state().can_navigate_back());
}

/// issue #288515: Wrong current index in find widget if matches > 1000
#[test]
fn issue_288515_wrong_current_index_in_find_widget_if_matches_over_1000() {
    let text = vec!["hello"; 1001].join("\n");
    let mut editor = Editor::new(TextBuffer::new(&text, Eol::Lf), EditorOptions::default());
    // The cursor at line 900, selecting `hello`.
    select(&mut editor, [900, 1, 900, 6]);
    editor.change_find(
        FindChange {
            search_string: Some("hello".into()),
            ..FindChange::default()
        },
        false,
    );
    open(&mut editor);
    assert_eq!(editor.find_state().matches_count, 1001);
    assert_eq!(editor.find_state().matches_position, 900);
}
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p editor --test find_model --test find_controller --test find`
Expect: it does not compile: ``no method named `find_state` found for struct `Editor` ``, and the same for `change_find`, `find_next` and others.

- [ ] **Step 3: Write the code**

In `crates/editor/src/edit.rs`:

```diff
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -73,6 +73,15 @@ impl Change {
     }
 }
 
+/// Where find's edits put the primary cursor.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub(crate) enum FindCursor {
+    /// Behind the replacement, as `ReplaceCommand`.
+    EndOfEdit,
+    /// Along with its text, as `ReplaceAllCommand` tracks the selection.
+    Tracked,
+}
+
 /// An edit, and the cursor it belongs to.
 struct Owned {
     cursor: Option<usize>,
@@ -174,39 +183,91 @@ impl Editor {
     }
 
     fn push(&mut self, before: Vec<Selection>, edits: &[Edit], after: &[Selection]) {
+        let old = self.buffer().clone();
         let pushed = self
             .model
             .push_edits(Some(before), edits, |_| Some(after.to_vec()));
-        if pushed.is_ok() {
+        if let Ok(pushed) = pushed {
             self.auto_whitespace.clear();
             self.set_cursors_after_edit(after);
+            self.find_text_changed(&old, &pushed.edits);
+        }
+    }
+
+    /// Changes the text for find and replace, as an undo step of its own. The primary cursor
+    /// goes where `primary` says, the others move with their text.
+    pub(crate) fn replace_for_find(&mut self, mut edits: Vec<Edit>, primary: FindCursor) {
+        edits.retain(|edit| !is_nothing(edit));
+        if edits.is_empty() {
+            return;
         }
+        edits.sort_by_key(|edit| (edit.range.end, edit.range.start));
+        let mut next = self.buffer().clone();
+        let Ok(applied) = next.apply_edits(&edits) else {
+            return;
+        };
+        let moved = Moved::new(self.buffer(), &next, &edits, &applied);
+        let before = self.selections();
+        let after: Vec<Selection> = before
+            .iter()
+            .enumerate()
+            .map(|(index, selection)| match (index, primary) {
+                (0, FindCursor::EndOfEdit) => Selection::cursor(applied[0].new_range.end),
+                (0, FindCursor::Tracked) => {
+                    let range = selection.range();
+                    let (start_stays, end_stays) = if !range.is_empty() {
+                        (false, true)
+                    } else if range.start.column == self.buffer().line_max_column(range.start.line)
+                    {
+                        (true, true)
+                    } else {
+                        (false, false)
+                    };
+                    directed(moved.range(range, start_stays, end_stays), *selection)
+                }
+                _ => moved.keep(*selection, After::Keep),
+            })
+            .collect();
+        self.model.push_undo_stop();
+        self.find_quiet = true;
+        self.push(before, &edits, &after);
+        self.find_quiet = false;
+        self.model.push_undo_stop();
+        self.last_edit = EditKind::Other;
     }
 
     /// Changes the line ending of every line, as a part of the current undo step.
     pub fn set_eol(&mut self, eol: Eol) {
-        self.model.push_eol(eol);
+        let old = self.buffer().clone();
+        if self.model.push_eol(eol) {
+            self.find_text_changed(&old, &[]);
+        }
     }
 
     /// `undo`
     pub fn undo(&mut self) {
+        let old = self.buffer().clone();
         let outcome = self.model.undo();
-        self.after_undo(outcome);
+        self.after_undo(&old, outcome);
     }
 
     /// `redo`
     pub fn redo(&mut self) {
+        let old = self.buffer().clone();
         let outcome = self.model.redo();
-        self.after_undo(outcome);
+        self.after_undo(&old, outcome);
     }
 
-    fn after_undo(&mut self, outcome: Option<buffer::UndoOutcome>) {
+    fn after_undo(&mut self, old: &TextBuffer, outcome: Option<buffer::UndoOutcome>) {
         let Some(outcome) = outcome else { return };
         self.auto_whitespace.clear();
         self.last_edit = EditKind::Other;
         // Only a change of the line endings has no cursors.
         let selections = outcome.selections.unwrap_or_else(|| self.selections());
         self.set_cursors_after_edit(&selections);
+        if !outcome.eol_changed {
+            self.find_text_changed(old, &outcome.edits);
+        }
     }
 
     /// Removes indentation that Enter or Tab added, where nothing was typed after it and all
```

In `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -8,6 +8,7 @@ use crate::column_select::ColumnSelect;
 use crate::cursor::Cursor;
 use crate::cursors::Cursors;
 use crate::edit::EditKind;
+use crate::find::{FindModel, FindState};
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
 
@@ -33,6 +34,11 @@ pub struct Editor {
     /// Lines that got only whitespace from Enter or Tab. The next edit elsewhere removes it.
     pub(crate) auto_whitespace: Vec<usize>,
     pub(crate) occurrences: Option<Occurrences>,
+    pub(crate) find: FindState,
+    /// The matches, while the find widget is open.
+    pub(crate) find_model: Option<FindModel>,
+    /// Find is changing the text or the cursors itself.
+    pub(crate) find_quiet: bool,
 }
 
 impl Editor {
@@ -48,6 +54,9 @@ impl Editor {
             last_edit: EditKind::Other,
             auto_whitespace: Vec::new(),
             occurrences: None,
+            find: FindState::default(),
+            find_model: None,
+            find_quiet: false,
         }
     }
 
@@ -81,6 +90,10 @@ impl Editor {
         } else {
             for_text(&options, self.buffer())
         };
+        if options.find.loop_search != self.settings.find.loop_search {
+            // As the find widget follows `editor.find.loop`.
+            self.find.loop_search = options.find.loop_search;
+        }
         self.settings = options;
     }
 
@@ -155,6 +168,7 @@ impl Editor {
                 self.cursor_history.remove(0);
             }
             self.cursor_history.push(before);
+            self.find_cursors_moved();
         }
     }
 
```

Create `crates/editor/src/find.rs`:

```rust
//! Find and replace in one editor. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/find/browser/findState.ts`, `findModel.ts`, `findDecorations.ts` and
//! the window-free part of `findController.ts`. The find widget is in the `ui` crate.

use std::cmp::Ordering;

use buffer::{AppliedEdit, Edit, Position, Range, Selection, TextBuffer};

use crate::cursor::Cursor;
use crate::edit::FindCursor;
use crate::options::{AutoFindInSelection, SeedSearchString};
use crate::search::{FindMatch, SearchParams, escape_regex, find_matches};
use crate::words::Words;
use crate::{Editor, ReplacePattern};

/// `MATCHES_LIMIT`: more matches than this are not highlighted or counted.
pub const MATCHES_LIMIT: usize = 19_999;

/// A selection this long or longer does not become the search string.
const SEARCH_STRING_MAX_LENGTH: usize = 524_288;

/// `FindReplaceState`: what the find widget shows. It outlives the widget: the next Ctrl+F
/// starts with the same search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindState {
    pub search_string: String,
    pub replace_string: String,
    /// The find widget is open.
    pub is_revealed: bool,
    /// The replace input is open.
    pub is_replace_revealed: bool,
    pub is_regex: bool,
    pub whole_word: bool,
    pub match_case: bool,
    pub preserve_case: bool,
    /// Find in Selection: the ranges to search, `None` for the whole text.
    pub search_scope: Option<Vec<Range>>,
    /// The current match, counted from 1. 0 when the cursor is before the first match.
    pub matches_position: usize,
    pub matches_count: usize,
    pub current_match: Option<Range>,
    /// `editor.find.loop`.
    pub loop_search: bool,
}

impl Default for FindState {
    fn default() -> Self {
        Self {
            search_string: String::new(),
            replace_string: String::new(),
            is_revealed: false,
            is_replace_revealed: false,
            is_regex: false,
            whole_word: false,
            match_case: false,
            preserve_case: false,
            search_scope: None,
            matches_position: 0,
            matches_count: 0,
            current_match: None,
            loop_search: true,
        }
    }
}

/// `INewFindReplaceState`: what to change. `None` leaves a value as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindChange {
    pub search_string: Option<String>,
    pub replace_string: Option<String>,
    pub is_revealed: Option<bool>,
    pub is_replace_revealed: Option<bool>,
    pub is_regex: Option<bool>,
    pub whole_word: Option<bool>,
    pub match_case: Option<bool>,
    pub preserve_case: Option<bool>,
    /// `Some(None)` turns Find in Selection off.
    pub search_scope: Option<Option<Vec<Range>>>,
    pub loop_search: Option<bool>,
}

/// Which values a change changed.
#[derive(Debug, Clone, Copy, Default)]
struct Changed {
    search_string: bool,
    is_revealed: bool,
    is_replace_revealed: bool,
    is_regex: bool,
    whole_word: bool,
    match_case: bool,
    search_scope: bool,
}

impl FindState {
    /// Whether Find Previous can go on from the current match.
    pub fn can_navigate_back(&self) -> bool {
        self.can_navigate_in_loop() || self.matches_position != 1
    }

    /// Whether Find Next can go on from the current match.
    pub fn can_navigate_forward(&self) -> bool {
        self.can_navigate_in_loop() || self.matches_position < self.matches_count
    }

    fn can_navigate_in_loop(&self) -> bool {
        self.loop_search || self.matches_count >= MATCHES_LIMIT
    }

    fn change(&mut self, change: FindChange) -> Changed {
        let mut changed = Changed::default();
        fn set<T: PartialEq>(value: &mut T, new: Option<T>) -> bool {
            match new {
                Some(new) if *value != new => {
                    *value = new;
                    true
                }
                _ => false,
            }
        }
        changed.search_string = set(&mut self.search_string, change.search_string);
        set(&mut self.replace_string, change.replace_string);
        changed.is_revealed = set(&mut self.is_revealed, change.is_revealed);
        changed.is_replace_revealed =
            set(&mut self.is_replace_revealed, change.is_replace_revealed);
        changed.is_regex = set(&mut self.is_regex, change.is_regex);
        changed.whole_word = set(&mut self.whole_word, change.whole_word);
        changed.match_case = set(&mut self.match_case, change.match_case);
        set(&mut self.preserve_case, change.preserve_case);
        if let Some(scope) = change.search_scope {
            // As VS Code compares them: a scope that equals one of the old ones still counts as
            // a change when the old scopes hold another.
            let same = scope.as_ref().is_some_and(|new| {
                new.iter().all(|new| {
                    self.search_scope
                        .as_ref()
                        .is_some_and(|old| old.iter().any(|old| old != new))
                })
            });
            if !same {
                self.search_scope = scope;
                changed.search_scope = true;
            }
        }
        set(&mut self.loop_search, change.loop_search);
        changed
    }

    /// `changeMatchInfo`. `current` is left as it is when `None`.
    fn change_match_info(&mut self, position: usize, count: usize, current: Option<Range>) {
        let position = if count == 0 { 0 } else { position.min(count) };
        self.matches_position = position;
        self.matches_count = count;
        if let Some(current) = current {
            self.current_match = Some(current);
        }
    }
}

/// `FindDecorations` and the search state of `FindModelBoundToEditorModel`. It exists while the
/// find widget is open.
#[derive(Debug, Clone)]
pub(crate) struct FindModel {
    /// The highlighted matches, at most `MATCHES_LIMIT`, in the order of the text.
    matches: Vec<Range>,
    /// Which of them is the current match.
    current: Option<usize>,
    /// Find in Selection, as whole lines when they span lines. They move with edits.
    scopes: Option<Vec<Range>>,
    /// Where typing in the find input searches from: the cursor, before the search moved it.
    start: Position,
    /// The text version the matches belong to.
    version: u64,
}

/// What to draw for find, from [`Editor::find_highlights`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindHighlights {
    pub matches: Vec<Range>,
    pub current: Option<Range>,
    /// Find in Selection. Drawn as whole lines.
    pub scopes: Vec<Range>,
    /// The lines of the current match. Drawn as whole lines.
    pub range_highlight: Option<Range>,
}

/// `seedSearchStringFromSelection` of `IFindStartOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    None,
    /// A selection within one line, or the word at the cursor.
    Single,
    /// Any selection, as Find with Selection takes it.
    Multiple,
}

/// `IFindStartOptions`, without the focus and the animation, which are the widget's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindStart {
    pub force_reveal_replace: bool,
    pub seed: Seed,
    /// With a cursor and no selection, take no word.
    pub seed_from_non_empty_selection: bool,
    pub update_search_scope: bool,
    pub loop_search: bool,
}

/// Where the keyboard goes after a find command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindFocus {
    /// Leave it where it is.
    Keep,
    FindInput,
    ReplaceInput,
    /// Back to the text: the widget closed.
    Editor,
}

/// `IFindStartArguments` of `editor.actions.findWithArgs`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindArgs {
    pub search_string: Option<String>,
    pub replace_string: Option<String>,
    pub is_regex: Option<bool>,
    pub match_whole_word: Option<bool>,
    pub is_case_sensitive: Option<bool>,
    pub preserve_case: Option<bool>,
    pub find_in_selection: Option<bool>,
}

/// An option of the find widget that a key turns on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindToggle {
    MatchCase,
    WholeWord,
    Regex,
    PreserveCase,
}

impl Editor {
    /// What the find widget shows.
    pub fn find_state(&self) -> &FindState {
        &self.find
    }

    /// `FindReplaceState.change`: changes the find state and searches again when that changes
    /// what is found. `move_cursor` selects the next match from where the search started, as
    /// typing in the find input does.
    pub fn change_find(&mut self, change: FindChange, move_cursor: bool) {
        let changed = self.find.change(change);
        if changed.is_revealed && !self.find.is_revealed {
            self.find_model = None;
        }
        if self.find_model.is_none() {
            return;
        }
        if changed.search_string
            || changed.is_replace_revealed
            || changed.is_regex
            || changed.whole_word
            || changed.match_case
            || changed.search_scope
        {
            let scope = changed.search_scope.then(|| self.find.search_scope.clone());
            self.research(move_cursor, scope);
        }
    }

    /// `CommonFindController.start`: opens the find widget, with the search string from the
    /// selection when `start` says so, and searches.
    pub fn start_find(&mut self, start: FindStart, change: FindChange) {
        let mut start = start;
        let selection = self.primary().range();
        start.update_search_scope |= match self.options().find.auto_find_in_selection {
            AutoFindInSelection::Always => true,
            AutoFindInSelection::Never => false,
            AutoFindInSelection::Multiline => selection.start.line != selection.end.line,
        };
        self.find_model = None;

        let mut change = FindChange {
            is_revealed: Some(true),
            ..change
        };
        match start.seed {
            Seed::Single => {
                if let Some(text) =
                    self.selection_search_string(Seed::Single, start.seed_from_non_empty_selection)
                {
                    change.search_string = Some(if self.find.is_regex {
                        escape_regex(&text)
                    } else {
                        text
                    });
                }
            }
            Seed::Multiple if !start.update_search_scope => {
                if let Some(text) = self.selection_search_string(Seed::Multiple, false) {
                    change.search_string = Some(text);
                }
            }
            _ => {}
        }
        if start.force_reveal_replace || change.is_replace_revealed == Some(true) {
            change.is_replace_revealed = Some(true);
        } else if !self.find.is_revealed {
            change.is_replace_revealed = Some(false);
        }
        if start.update_search_scope {
            let selections = self.selections();
            if selections
                .iter()
                .any(|selection| selection.anchor != selection.head)
            {
                change.search_scope = Some(Some(selections.iter().map(Selection::range).collect()));
            }
        }
        change.loop_search = Some(start.loop_search);
        self.change_find(change, false);

        let start = self.primary().head;
        let scope = self.find.search_scope.clone();
        self.find_model = Some(FindModel {
            matches: Vec::new(),
            current: None,
            scopes: None,
            start,
            version: self.version(),
        });
        self.research(false, Some(scope));
    }

    /// `getSelectionSearchString`: the selected text, or the word at the cursor.
    pub fn selection_search_string(&self, seed: Seed, non_empty_only: bool) -> Option<String> {
        let selection = self.primary();
        let range = selection.range();
        if seed == Seed::None || (seed == Seed::Single && range.start.line != range.end.line) {
            return None;
        }
        if range.is_empty() {
            if non_empty_only {
                return None;
            }
            let text = self.buffer().line(range.start.line);
            let (start, end) =
                Words::new(&text, &self.options().word_separators).touching(range.start.column)?;
            let line = range.start.line;
            return Some(
                self.buffer()
                    .text_in_range(Range::new(line, start, line, end)),
            );
        }
        let text = self.buffer().text_in_range(range);
        (text.chars().count() < SEARCH_STRING_MAX_LENGTH).then_some(text)
    }

    /// `closeFindWidget`
    pub fn close_find(&mut self) {
        self.change_find(
            FindChange {
                is_revealed: Some(false),
                search_scope: Some(None),
                ..FindChange::default()
            },
            false,
        );
    }

    /// `toggleCaseSensitive`, `toggleWholeWords`, `toggleRegex` and `togglePreserveCase`.
    pub fn toggle_find(&mut self, toggle: FindToggle) {
        let state = &self.find;
        let change = match toggle {
            FindToggle::MatchCase => FindChange {
                match_case: Some(!state.match_case),
                ..FindChange::default()
            },
            FindToggle::WholeWord => FindChange {
                whole_word: Some(!state.whole_word),
                ..FindChange::default()
            },
            FindToggle::Regex => FindChange {
                is_regex: Some(!state.is_regex),
                ..FindChange::default()
            },
            FindToggle::PreserveCase => FindChange {
                preserve_case: Some(!state.preserve_case),
                ..FindChange::default()
            },
        };
        self.change_find(change, false);
    }

    /// `toggleSearchScope`: Find in Selection on, with the selections, or off.
    pub fn toggle_find_in_selection(&mut self) {
        if self.find.search_scope.is_some() {
            let change = FindChange {
                search_scope: Some(None),
                ..FindChange::default()
            };
            return self.change_find(change, true);
        }
        let buffer = self.buffer();
        let scopes: Vec<Range> = self
            .selections()
            .iter()
            .map(|selection| {
                let mut range = selection.range();
                if range.end.column == 1 && range.end.line > range.start.line {
                    let line = range.end.line - 1;
                    range.end = Position::new(line, buffer.line_max_column(line));
                }
                range
            })
            .filter(|range| !range.is_empty())
            .collect();
        if !scopes.is_empty() {
            let change = FindChange {
                search_scope: Some(Some(scopes)),
                ..FindChange::default()
            };
            self.change_find(change, true);
        }
    }

    /// `_updateSearchScope` of the find widget, when its find or replace input gets the
    /// keyboard: with Find in Selection on, the selections become the scope and the next match
    /// in it is selected. VS Code means to skip empty selections and the current match here, but
    /// drops the filtered list, so all selections count.
    pub fn find_input_focused(&mut self) {
        if self.find.search_scope.is_none() {
            return;
        }
        let scopes = self.selections().iter().map(Selection::range).collect();
        let change = FindChange {
            search_scope: Some(Some(scopes)),
            ..FindChange::default()
        };
        self.change_find(change, true);
    }

    /// `setSearchString`: escaped when the search is a regular expression.
    pub fn set_find_search_string(&mut self, text: &str) {
        let text = if self.find.is_regex {
            escape_regex(text)
        } else {
            text.to_owned()
        };
        let change = FindChange {
            search_string: Some(text),
            ..FindChange::default()
        };
        self.change_find(change, false);
    }

    /// Searches again when the text changed since the last search. VS Code waits 100 ms after
    /// an edit; the view calls this before it draws.
    pub fn refresh_find(&mut self) {
        if self
            .find_model
            .as_ref()
            .is_some_and(|model| model.version != self.version())
        {
            self.research(false, None);
        }
    }

    /// The matches to highlight, while the find widget is open.
    pub fn find_highlights(&self) -> Option<FindHighlights> {
        let model = self.find_model.as_ref()?;
        let current = model.current.map(|index| model.matches[index]);
        let range_highlight = current.map(|range| {
            if range.start.line != range.end.line && range.end.column == 1 {
                let line = range.end.line - 1;
                let end = Position::new(line, self.buffer().line_max_column(line));
                Range::between(range.start, end)
            } else {
                range
            }
        });
        Some(FindHighlights {
            matches: model.matches.clone(),
            current,
            scopes: model.scopes.clone().unwrap_or_default(),
            range_highlight,
        })
    }

    /// `moveToNextMatch`: false when the find widget is not open.
    pub fn find_next(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.refresh_find();
        let after = self.primary().range().end;
        self.move_to_next_match(after);
        true
    }

    /// `moveToPrevMatch`: false when the find widget is not open.
    pub fn find_previous(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.refresh_find();
        let before = self.primary().range().start;
        self.move_to_prev_match(before);
        true
    }

    /// `goToMatch`: selects match `index`, counted from 0.
    pub fn find_go_to_match(&mut self, index: usize) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        if let Some(range) = model.matches.get(index).copied() {
            self.set_current_find_match(range);
        }
        true
    }

    /// `replace`: replaces the selected match and selects the next one, or selects the next
    /// match when none is selected.
    pub fn replace_one(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.refresh_find();
        if self.find.matches_count == 0 {
            return true;
        }
        let pattern = self.replace_pattern();
        let selection = self.primary().range();
        let Some(next) = self.next_match(selection.start, true, false, false) else {
            return true;
        };
        if selection == next.range {
            let text = pattern.build(next.matches.as_deref(), self.find.preserve_case);
            let length = text.chars().count();
            self.replace_for_find(vec![Edit::new(selection, text)], FindCursor::EndOfEdit);
            let start = Position::new(selection.start.line, selection.start.column + length);
            self.set_find_start(start);
            self.research(true, None);
        } else {
            let head = self.primary().head;
            self.set_find_start(head);
            self.set_current_find_match(next.range);
        }
        true
    }

    /// `replaceAll`: replaces every match, also past `MATCHES_LIMIT`.
    pub fn replace_all(&mut self) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        let scopes = model.scopes.clone();
        self.refresh_find();
        if self.find.matches_count == 0 {
            return true;
        }
        let pattern = self.replace_pattern();
        let preserve_case = self.find.preserve_case;
        let capture = pattern.has_replacement_patterns() || preserve_case;
        let matches = self.find_ranges(scopes.as_deref(), capture, usize::MAX);
        let mut edits: Vec<Edit> = Vec::new();
        for found in matches {
            let text = pattern.build(found.matches.as_deref(), preserve_case);
            match edits.last_mut() {
                // Replacements that touch become one, as `ReplaceAllCommand` merges them.
                Some(last) if last.range.end == found.range.start => {
                    last.range.end = found.range.end;
                    last.text.push_str(&text);
                }
                _ => edits.push(Edit::new(found.range, text)),
            }
        }
        self.replace_for_find(edits, FindCursor::Tracked);
        self.research(false, None);
        true
    }

    /// `selectAllMatches`: a cursor on every match. The selected match stays the primary one.
    pub fn select_all_matches(&mut self) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        let scopes = model.scopes.clone();
        self.refresh_find();
        if self.find.matches_count == 0 {
            return true;
        }
        let matches = self.find_ranges(scopes.as_deref(), false, usize::MAX);
        let mut selections: Vec<Selection> = matches
            .iter()
            .map(|found| Selection::new(found.range.start, found.range.end))
            .collect();
        let primary = self.primary();
        if let Some(index) = selections
            .iter()
            .position(|selection| selection.range() == primary.range())
        {
            selections.remove(index);
            selections.insert(0, primary);
        }
        let cursors = selections.into_iter().map(Cursor::from_selection).collect();
        self.set_cursors_for_find(cursors);
        true
    }

    /// The search of the find state, as `SearchParams`.
    pub fn find_search_params(&self) -> SearchParams {
        let separators = self
            .find
            .whole_word
            .then_some(self.options().word_separators.as_str());
        SearchParams::new(
            self.find.search_string.as_str(),
            self.find.is_regex,
            self.find.match_case,
            separators,
        )
    }

    /// Called after every change of the text. Find in Selection moves with its text, and the
    /// next search starts at the cursor, unless find made the change.
    pub(crate) fn find_text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
        let head = self.primary().head;
        let quiet = self.find_quiet;
        let Some(model) = &mut self.find_model else {
            return;
        };
        if let Some(scopes) = &mut model.scopes {
            let new = self.model.buffer();
            for scope in scopes {
                *scope = grow_with_edits(old, new, edits, *scope);
            }
        }
        if !quiet {
            model.start = head;
            model.current = None;
        }
    }

    /// Called when a command moved the cursors.
    pub(crate) fn find_cursors_moved(&mut self) {
        if !self.find_quiet {
            let head = self.primary().head;
            self.set_find_start(head);
        }
    }

    /// `setStartPosition`: also takes away the current match.
    fn set_find_start(&mut self, start: Position) {
        if let Some(model) = &mut self.find_model {
            model.start = start;
            model.current = None;
        }
    }

    /// Selects with cursors that find chose: the next search does not start from them.
    fn set_cursors_for_find(&mut self, cursors: Vec<Cursor>) {
        self.find_quiet = true;
        self.set_cursors(cursors);
        self.find_quiet = false;
    }

    fn replace_pattern(&self) -> ReplacePattern {
        if self.find.is_regex {
            ReplacePattern::parse(&self.find.replace_string)
        } else {
            ReplacePattern::from_static(&self.find.replace_string)
        }
    }

    /// `_findMatches`
    fn find_ranges(&self, scopes: Option<&[Range]>, capture: bool, limit: usize) -> Vec<FindMatch> {
        let params = self.find_search_params();
        find_matches(
            self.buffer(),
            &params,
            scopes.unwrap_or(&[]),
            capture,
            limit,
        )
    }

    /// `research`: finds the matches again. `scope` replaces Find in Selection when given.
    fn research(&mut self, move_cursor: bool, scope: Option<Option<Vec<Range>>>) {
        let Some(model) = &self.find_model else {
            return;
        };
        let scopes = scope.unwrap_or_else(|| model.scopes.clone());
        let buffer = self.buffer();
        let scopes = scopes.filter(|scopes| !scopes.is_empty()).map(|scopes| {
            scopes
                .into_iter()
                .map(|scope| whole_lines(buffer, scope))
                .collect::<Vec<_>>()
        });
        let matches: Vec<Range> = self
            .find_ranges(scopes.as_deref(), false, MATCHES_LIMIT)
            .into_iter()
            .map(|found| found.range)
            .collect();
        let selection = self.primary().range();
        let version = self.version();

        let touches = |range: &Range| range.start <= selection.end && range.end >= selection.start;
        let mut position = matches
            .iter()
            .position(touches)
            .map_or(0, |index| index + 1);
        if position == 0 && !matches.is_empty() {
            position = matches
                .partition_point(|range| compare_using_starts(range, &selection) == Ordering::Less);
        }
        let count = matches.len();
        let Some(model) = &mut self.find_model else {
            return;
        };
        model.matches = matches;
        model.current = None;
        model.scopes = scopes;
        model.version = version;
        let start = model.start;
        self.find.change_match_info(position, count, None);

        if move_cursor && self.options().find.cursor_move_on_type {
            self.move_to_next_match(start);
        }
    }

    /// `_setCurrentFindMatch`
    fn set_current_find_match(&mut self, range: Range) {
        let Some(model) = &mut self.find_model else {
            return;
        };
        model.current = model.matches.iter().position(|found| *found == range);
        let position = model.current.map_or(0, |index| index + 1);
        let count = model.matches.len();
        self.find.change_match_info(position, count, Some(range));
        self.set_cursors_for_find(vec![Cursor::from_selection(Selection::new(
            range.start,
            range.end,
        ))]);
    }

    /// Whether `^` or `$` makes a search stop at every line.
    fn uses_line_stops(&self) -> bool {
        self.find.is_regex
            && (self.find.search_string.contains('^') || self.find.search_string.contains('$'))
    }

    /// `_prevSearchPosition`
    fn prev_search_position(&self, before: Position) -> Position {
        let buffer = self.buffer();
        let Position {
            mut line,
            mut column,
        } = before;
        if self.uses_line_stops() || column == 1 {
            line = if line == 1 {
                buffer.line_count()
            } else {
                line - 1
            };
            column = buffer.line_max_column(line);
        } else {
            column -= 1;
        }
        Position::new(line, column)
    }

    /// `_nextSearchPosition`
    fn next_search_position(&self, after: Position) -> Position {
        let buffer = self.buffer();
        let Position {
            mut line,
            mut column,
        } = after;
        if self.uses_line_stops() || column == buffer.line_max_column(line) {
            line = if line == buffer.line_count() {
                1
            } else {
                line + 1
            };
            column = 1;
        } else {
            column += 1;
        }
        Position::new(line, column)
    }

    /// `_moveToPrevMatch`
    fn move_to_prev_match(&mut self, before: Position) {
        self.move_to_prev_match_from(before, false);
    }

    fn move_to_prev_match_from(&mut self, mut before: Position, recursed: bool) {
        let Some(model) = &self.find_model else {
            return;
        };
        if !self.find.can_navigate_back() {
            // Past the first match: select the first one again.
            if let Some(range) = model.match_after(before) {
                self.set_current_find_match(range);
            }
            return;
        }
        if model.matches.len() < MATCHES_LIMIT {
            let mut previous = model.match_before(before);
            if previous.is_some_and(|range| range.is_empty() && range.start == before) {
                before = self.prev_search_position(before);
                previous = self
                    .find_model
                    .as_ref()
                    .and_then(|m| m.match_before(before));
            }
            if let Some(range) = previous {
                self.set_current_find_match(range);
            }
            return;
        }
        if self.find.matches_count == 0 {
            return;
        }
        let search_range = self.search_range();
        if search_range.end < before || before < search_range.start {
            before = search_range.end;
        }
        let params = self.find_search_params();
        let mut position = before;
        let mut previous =
            crate::search::find_previous_match(self.buffer(), &params, position, false);
        if previous
            .as_ref()
            .is_some_and(|found| found.range.is_empty() && found.range.start == position)
        {
            position = self.prev_search_position(position);
            previous = crate::search::find_previous_match(self.buffer(), &params, position, false);
        }
        let Some(previous) = previous else {
            return;
        };
        if !recursed && !contains_range(&search_range, &previous.range) {
            return self.move_to_prev_match_from(previous.range.start, true);
        }
        self.set_current_find_match(previous.range);
    }

    /// `_moveToNextMatch`
    fn move_to_next_match(&mut self, mut after: Position) {
        let Some(model) = &self.find_model else {
            return;
        };
        if !self.find.can_navigate_forward() {
            // Past the last match: select the last one again.
            if let Some(range) = model.match_before(after) {
                self.set_current_find_match(range);
            }
            return;
        }
        if model.matches.len() < MATCHES_LIMIT {
            let mut next = model.match_after(after);
            if next.is_some_and(|range| range.is_empty() && range.start == after) {
                after = self.next_search_position(after);
                next = self.find_model.as_ref().and_then(|m| m.match_after(after));
            }
            if let Some(range) = next {
                self.set_current_find_match(range);
            }
            return;
        }
        if let Some(next) = self.next_match(after, false, true, false) {
            self.set_current_find_match(next.range);
        }
    }

    /// `_getNextMatch`: the next match within Find in Selection, by searching the text.
    fn next_match(
        &self,
        mut after: Position,
        capture: bool,
        force_move: bool,
        recursed: bool,
    ) -> Option<FindMatch> {
        if self.find.matches_count == 0 {
            return None;
        }
        let search_range = self.search_range();
        if search_range.end < after || after < search_range.start {
            after = search_range.start;
        }
        let params = self.find_search_params();
        let mut position = after;
        let mut next = crate::search::find_next_match(self.buffer(), &params, position, capture);
        if force_move
            && next
                .as_ref()
                .is_some_and(|found| found.range.is_empty() && found.range.start == position)
        {
            position = self.next_search_position(position);
            next = crate::search::find_next_match(self.buffer(), &params, position, capture);
        }
        let next = next?;
        if !recursed && !contains_range(&search_range, &next.range) {
            return self.next_match(next.range.end, capture, force_move, true);
        }
        Some(next)
    }

    /// The first Find in Selection range, or the whole text.
    fn search_range(&self) -> Range {
        let scope = self
            .find_model
            .as_ref()
            .and_then(|model| model.scopes.as_ref())
            .and_then(|scopes| scopes.first().copied());
        scope.unwrap_or_else(|| {
            let buffer = self.buffer();
            let last = buffer.line_count();
            Range::new(1, 1, last, buffer.line_max_column(last))
        })
    }
}

/// The actions of `findController.ts`. Each returns where the keyboard goes.
impl Editor {
    /// The start options most actions use, from the `editor.find.*` settings.
    fn start_options(&self, seed: bool) -> FindStart {
        let options = &self.options().find;
        let seeds = options.seed_search_string_from_selection != SeedSearchString::Never;
        FindStart {
            force_reveal_replace: false,
            seed: if seed && seeds {
                Seed::Single
            } else {
                Seed::None
            },
            seed_from_non_empty_selection: options.seed_search_string_from_selection
                == SeedSearchString::Selection,
            update_search_scope: false,
            loop_search: options.loop_search,
        }
    }

    /// `actions.find` (Ctrl+F).
    pub fn start_find_action(&mut self) -> FindFocus {
        let start = self.start_options(true);
        self.start_find(start, FindChange::default());
        FindFocus::FindInput
    }

    /// `editor.action.startFindReplaceAction` (Ctrl+H). The selection becomes the search string
    /// only when it is within one line and the find input does not have the keyboard.
    pub fn start_find_replace_action(&mut self, find_input_focused: bool) -> FindFocus {
        let selection = self.primary().range();
        let seed = !selection.is_empty()
            && selection.start.line == selection.end.line
            && self.options().find.seed_search_string_from_selection != SeedSearchString::Never
            && !find_input_focused;
        let start = FindStart {
            force_reveal_replace: true,
            ..self.start_options(seed)
        };
        self.start_find(start, FindChange::default());
        if find_input_focused || seed {
            FindFocus::ReplaceInput
        } else {
            FindFocus::FindInput
        }
    }

    /// `editor.actions.findWithArgs`
    pub fn start_find_with_args(&mut self, args: FindArgs) -> FindFocus {
        let seed = args.search_string.is_none() && self.find.search_string.is_empty();
        let start = FindStart {
            update_search_scope: args.find_in_selection.unwrap_or(false),
            ..self.start_options(seed)
        };
        let change = FindChange {
            is_replace_revealed: Some(args.replace_string.is_some()),
            search_string: args.search_string,
            replace_string: args.replace_string,
            is_regex: args.is_regex,
            whole_word: args.match_whole_word,
            match_case: args.is_case_sensitive,
            preserve_case: args.preserve_case,
            ..FindChange::default()
        };
        self.start_find(start, change);
        FindFocus::FindInput
    }

    /// `actions.findWithSelection`: any selection becomes the search string.
    pub fn start_find_with_selection(&mut self) -> FindFocus {
        let start = FindStart {
            seed: Seed::Multiple,
            seed_from_non_empty_selection: false,
            ..self.start_options(false)
        };
        self.start_find(start, FindChange::default());
        FindFocus::Keep
    }

    /// `editor.action.nextMatchFindAction` (F3, Enter) and `previousMatchFindAction`. Opens the
    /// find widget when it is not open.
    pub fn find_match_action(&mut self, next: bool, find_input_focused: bool) -> FindFocus {
        let close_on_result = self.options().find.close_on_result;
        let was_revealed = self.find.is_revealed;
        let run = |editor: &mut Editor| {
            let before = editor.primary();
            let moved = if next {
                editor.find_next()
            } else {
                editor.find_previous()
            };
            if moved && editor.primary() != before {
                editor.push_undo_stop();
                if close_on_result && was_revealed && find_input_focused {
                    editor.close_find();
                    return Some(FindFocus::Editor);
                }
                return Some(FindFocus::Keep);
            }
            None
        };
        if let Some(focus) = run(self) {
            return focus;
        }
        let start = self.start_options(self.find.search_string.is_empty());
        self.start_find(start, FindChange::default());
        run(self).unwrap_or(FindFocus::Keep)
    }

    /// `editor.action.nextSelectionMatchFindAction` (Ctrl+F3) and the previous one: searches for
    /// the selection or the word at the cursor.
    pub fn selection_match_find_action(&mut self, next: bool) -> FindFocus {
        if let Some(text) = self.selection_search_string(Seed::Single, false) {
            self.set_find_search_string(&text);
        }
        let run = |editor: &mut Editor| {
            if next {
                editor.find_next()
            } else {
                editor.find_previous()
            }
        };
        if !run(self) {
            let start = self.start_options(false);
            self.start_find(start, FindChange::default());
            run(self);
        }
        FindFocus::Keep
    }
}

impl FindModel {
    /// `matchBeforePosition`: the last match that ends at or before `position`, or the last
    /// match.
    fn match_before(&self, position: Position) -> Option<Range> {
        let found = self
            .matches
            .iter()
            .rev()
            .find(|range| range.end <= position);
        found.or(self.matches.last()).copied()
    }

    /// `matchAfterPosition`: the first match that starts at or after `position`, or the first
    /// match.
    fn match_after(&self, position: Position) -> Option<Range> {
        let found = self.matches.iter().find(|range| range.start >= position);
        found.or(self.matches.first()).copied()
    }
}

/// `Range.compareRangesUsingStarts`
fn compare_using_starts(a: &Range, b: &Range) -> Ordering {
    (a.start, a.end).cmp(&(b.start, b.end))
}

/// `Range.containsRange`
fn contains_range(outer: &Range, inner: &Range) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// A scope over several lines covers them whole. An end at the start of a line ends the line
/// before.
fn whole_lines(buffer: &TextBuffer, scope: Range) -> Range {
    if scope.start.line == scope.end.line {
        return scope;
    }
    let mut end = scope.end.line;
    if scope.end.column == 1 {
        end -= 1;
    }
    Range::new(scope.start.line, 1, end, buffer.line_max_column(end))
}

/// Moves a range with the edits, which are in the order of the text. Text inserted at its edges
/// becomes part of it, as `AlwaysGrowsWhenTypingAtEdges`.
fn grow_with_edits(
    old: &TextBuffer,
    new: &TextBuffer,
    edits: &[AppliedEdit],
    range: Range,
) -> Range {
    let start = old.offset_at(old.clamp_position(range.start));
    let end = old.offset_at(old.clamp_position(range.end));
    let start = offset_after_edits(start, edits, false);
    let end = offset_after_edits(end, edits, true).max(start);
    Range::between(new.position_at(start), new.position_at(end))
}

/// Where a char offset of the old text is in the new text. With `after_insert`, text inserted
/// at it goes before it.
fn offset_after_edits(offset: usize, edits: &[AppliedEdit], after_insert: bool) -> usize {
    let mut changes: Vec<_> = edits.iter().map(|edit| &edit.change).collect();
    changes.sort_by_key(|change| change.old_position);
    let mut delta: isize = 0;
    for change in changes {
        let (start, end) = (change.old_position, change.old_end());
        let new_end = change.new_position + change.new_text.chars().count();
        if offset < start || (offset == start && !(after_insert && start == end)) {
            break;
        }
        if offset >= end {
            delta = new_end as isize - end as isize;
            continue;
        }
        return if after_insert {
            new_end
        } else {
            change.new_position
        };
    }
    offset.saturating_add_signed(delta)
}
```

In `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -9,6 +9,7 @@ mod cursors;
 mod display;
 mod edit;
 mod editor;
+mod find;
 mod guess;
 mod indent;
 mod layout;
@@ -27,6 +28,10 @@ pub use clipboard::Clip;
 pub use cursor::Unit;
 pub use display::{MAX_LINE_CHARS, display_columns, display_offset, display_text};
 pub use editor::Editor;
+pub use find::{
+    FindArgs, FindChange, FindFocus, FindHighlights, FindStart, FindState, FindToggle,
+    MATCHES_LIMIT, Seed,
+};
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
 pub use options::{
```

In `crates/editor/src/multi_cursor.rs`:

```diff
--- a/crates/editor/src/multi_cursor.rs
+++ b/crates/editor/src/multi_cursor.rs
@@ -128,6 +128,31 @@ impl Editor {
         }
     }
 
+    /// `editor.action.selectHighlights` and `editor.action.changeAll`. With the keyboard in the
+    /// find widget and a regular expression in it, its matches are selected (VS Code #5400).
+    pub fn select_highlights(&mut self, text_focused: bool) {
+        let find = self.find_state();
+        if text_focused || !find.is_revealed || find.search_string.is_empty() || !find.is_regex {
+            return self.select_all_occurrences();
+        }
+        let scopes = find.search_scope.clone().unwrap_or_default();
+        let params = self.find_search_params();
+        let mut found: Vec<Range> =
+            crate::search::find_matches(self.buffer(), &params, &scopes, false, usize::MAX)
+                .into_iter()
+                .map(|found| found.range)
+                .collect();
+        let primary = self.primary().range();
+        let touches = |range: &Range| range.start <= primary.end && primary.start <= range.end;
+        if let Some(index) = found.iter().position(touches) {
+            found.swap(0, index);
+        }
+        let select = |range: Range| Cursor::from_selection(Selection::new(range.start, range.end));
+        if !found.is_empty() {
+            self.move_cursors_to(found.into_iter().map(select).collect());
+        }
+    }
+
     fn separators(&self) -> &str {
         &self.options().word_separators
     }
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p editor --test find_model --test find_controller --test find`
Expect: 44, 23 and 7 tests pass. Then `cargo test --workspace`: everything passes.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor
git commit -m "feat(editor): find and replace, as VS Code's find model and controller"
```

---

### Task 4: The same as VS Code on a corpus

**Files:**
- Create: `scripts/find-corpus/package.json`, `extension.js`, `cases.js`, `run.js`, `record.ps1`
- Create (recorded): `crates/editor/tests/corpus/find-cases.json`, `find-vscode.json`
- Modify: `crates/editor/Cargo.toml`
- Test: `crates/editor/tests/find_corpus.rs` (new)

**Interfaces:**
- Consumes: from Task 3 `Editor::start_find_with_args`, `find_input_focused`, `select_all_matches`, `find_match_action`, `replace_all`, `FindArgs`.
- Produces: the two corpus files, one case on each line, and `scripts/find-corpus/record.ps1 [-Code <path to Code.exe>]`.

`record.ps1` starts VS Code with an empty user data folder and no other extensions, and loads `run.js` as the test runner of an extension. It runs every case through VS Code's own commands, writes both files and closes VS Code. The test runs the same steps through `Editor`. VS Code puts the keyboard in the find input with "Find with Arguments", and the widget then takes the selection as the scope for Find in Selection; the test calls `find_input_focused` there. An untitled file in VS Code on Windows gets CRLF, so the test opens each text with `Eol::CrLf`.

- [ ] **Step 1: Write the failing test**

In `crates/editor/Cargo.toml`:

```diff
--- a/crates/editor/Cargo.toml
+++ b/crates/editor/Cargo.toml
@@ -16,3 +16,4 @@ unicode-segmentation = "1.14.0"
 
 [dev-dependencies]
 proptest = "1.12.0"
+serde_json = "1.0.157"
```

Create `crates/editor/tests/find_corpus.rs`:

```rust
//! Find and replace against VS Code itself. `corpus/find-cases.json` holds texts and searches;
//! `corpus/find-vscode.json` is what VS Code 1.150.0 did with each, recorded by
//! `scripts/find-corpus`: the matches Alt+Enter selects, four times F3 and four times Shift+F3
//! from the start, and the text after Replace All. Columns count chars.

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindArgs};
use serde_json::Value;

type Range4 = [usize; 4];

fn range4(value: &Value) -> Range4 {
    let numbers: Vec<usize> = value
        .as_array()
        .expect("a range")
        .iter()
        .map(|n| n.as_u64().expect("a number") as usize)
        .collect();
    [numbers[0], numbers[1], numbers[2], numbers[3]]
}

fn ranges(value: &Value) -> Vec<Range4> {
    value
        .as_array()
        .expect("ranges")
        .iter()
        .map(range4)
        .collect()
}

fn selection(r: Range4) -> Selection {
    Selection::new(Position::new(r[0], r[1]), Position::new(r[2], r[3]))
}

fn primary(editor: &Editor) -> Range4 {
    let r = editor.primary().range();
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

fn all(editor: &Editor) -> Vec<Range4> {
    editor
        .selections()
        .iter()
        .map(|s| {
            let r = s.range();
            [r.start.line, r.start.column, r.end.line, r.end.column]
        })
        .collect()
}

/// What VS Code got from `editor.actions.findWithArgs` in `run.js`.
fn args(case: &Value) -> FindArgs {
    let flag = |name: &str| Some(case[name].as_bool().unwrap_or(false));
    FindArgs {
        search_string: Some(case["search"].as_str().expect("a search").to_owned()),
        replace_string: Some(case["replace"].as_str().unwrap_or("").to_owned()),
        is_regex: flag("regex"),
        match_whole_word: flag("wholeWord"),
        is_case_sensitive: flag("matchCase"),
        preserve_case: flag("preserveCase"),
        find_in_selection: flag("inSelection"),
    }
}

/// What xscode does with one case, in the shape of the recording.
fn run(text: &str, case: &Value) -> Value {
    // An untitled file in VS Code on Windows: CRLF unless the text says otherwise.
    let buffer = TextBuffer::new(text, Eol::CrLf);
    let mut editor = Editor::new(buffer, EditorOptions::default());
    let start = case
        .get("selection")
        .map_or(selection([1, 1, 1, 1]), |r| selection(range4(r)));
    let args = args(case);
    // Find with Arguments puts the keyboard in the find input. When it was not there yet, the
    // widget reacts to that.
    let restart = |editor: &mut Editor, input_gets_focus: bool| {
        editor.set_selections(&[start]);
        editor.start_find_with_args(args.clone());
        if input_gets_focus {
            editor.find_input_focused();
        }
    };

    restart(&mut editor, true);
    // Select All Matches puts the keyboard back in the text.
    editor.select_all_matches();
    let matches = all(&editor);

    restart(&mut editor, true);
    let next: Vec<Range4> = (0..4)
        .map(|_| {
            editor.find_match_action(true, true);
            primary(&editor)
        })
        .collect();
    restart(&mut editor, false);
    let previous: Vec<Range4> = (0..4)
        .map(|_| {
            editor.find_match_action(false, true);
            primary(&editor)
        })
        .collect();

    restart(&mut editor, false);
    editor.replace_all();
    let eol = match editor.buffer().eol() {
        Eol::CrLf => "crlf",
        Eol::Lf => "lf",
    };
    serde_json::json!({
        "matches": matches,
        "next": next,
        "previous": previous,
        "replaced": editor.buffer().text(),
        "eol": eol,
    })
}

#[test]
fn find_and_replace_do_what_vs_code_does() {
    let cases: Value = serde_json::from_str(include_str!("corpus/find-cases.json")).unwrap();
    let expected: Value = serde_json::from_str(include_str!("corpus/find-vscode.json")).unwrap();
    let texts = &cases["texts"];
    let cases = cases["cases"].as_array().unwrap();
    let expected = expected["cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected.len());

    let mut failures = Vec::new();
    for (index, (case, expected)) in cases.iter().zip(expected).enumerate() {
        let text = texts[case["text"].as_str().unwrap()].as_str().unwrap();
        let actual = run(text, case);
        for key in ["matches", "next", "previous", "replaced", "eol"] {
            if actual[key] != expected[key] {
                let shown = |value: &Value| match key {
                    "matches" | "next" | "previous" => format!("{:?}", ranges(value)),
                    _ => value.to_string(),
                };
                failures.push(format!(
                    "case {index} {case}\n  {key}: expected {}\n  {key}:   actual {}",
                    shown(&expected[key]),
                    shown(&actual[key]),
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
```

- [ ] **Step 2: Run it, and see it fail**

Run: `cargo test -p editor --test find_corpus`
Expect: it does not compile: ``couldn't read `crates\editor\tests\corpus/find-cases.json` `` and the same for `find-vscode.json`.

- [ ] **Step 3: Write the recorder**

Create `scripts/find-corpus/cases.js`:

```js
// The texts of the find corpus, and the searches to run on each.

const code = [
  '// my cool header',
  '#include "cool.h"',
  '#include <iostream>',
  '',
  'int main() {',
  '    cout << "hello world, Hello!" << endl;',
  '    cout << "hello world again" << endl;',
  '    cout << "Hello world again" << endl;',
  '    cout << "helloworld again" << endl;',
  '}',
  '// blablablaciao',
  '',
].join('\n');

const texts = {
  code,
  'code-crlf': code.replace(/\n/g, '\r\n'),
  unicode:
    'Straße STRASSE strasse\nİstanbul istanbul ISTANBUL\nΣίσυφος σίσυφος ΣΊΣΥΦΟΣ\n😀 smile 😀smile😀 a😀b\ncafé CAFÉ cafe\u0301\n\ttab\u00a0nbsp\n',
  words: 'foo foo_bar foo-bar foo.bar Foo FOO\n$foo @foo #foo foo$\nfoofoo foo\tfoo\nfoo',
  blank: '\n\na\n\nb  \n\n',
  case: 'hello Hello HELLO hello-world Hello_World HeLLo\nhello-there Hello-There HELLO_THERE\n',
  'one-line': 'abc abc',
};

const literal = [
  { search: 'o', replace: '0' },
  { search: 'O', replace: '0', matchCase: true },
  { search: 'foo', replace: 'bar', wholeWord: true },
  { search: 'hello', replace: 'bye', wholeWord: true },
  { search: 'hello', replace: 'goodbye', preserveCase: true },
  { search: 'hello-world', replace: 'goodbye-moon', preserveCase: true },
  { search: 'hello_world', replace: 'goodbye_moon', preserveCase: true },
  { search: 'ß', replace: 'ss' },
  { search: 'STRASSE', replace: 'x' },
  { search: 'σ', replace: 's' },
  { search: 'ς', replace: 's' },
  { search: 'İ', replace: 'I' },
  { search: 'i', replace: '1' },
  { search: '😀', replace: ':)' },
  { search: 'é', replace: 'e' },
  { search: 'a\nb', replace: '-' },
  { search: '\n', replace: ' ' },
  { search: '  ', replace: ' ' },
  { search: '$', replace: 'S' },
  { search: 'abc', replace: 'abcabc' },
  { search: 'bla', replace: '$&' },
];

const regex = [
  { search: '^', replace: '> ' },
  { search: '$', replace: ';' },
  { search: '^$', replace: '-' },
  { search: '.*', replace: '[$&]' },
  { search: 'a*', replace: '_' },
  { search: '\\w+', replace: '\\u$&' },
  { search: '\\w+', replace: '\\U$&', matchCase: true },
  { search: '\\b', replace: '|' },
  { search: '(?<=f)o+', replace: '0' },
  { search: '\\p{Lu}', replace: '\\l$&', matchCase: true },
  { search: '[^\\x00-\\x7F]', replace: '?' },
  { search: '\\n', replace: '\\n\\n' },
  { search: '\\s+$', replace: '' },
  { search: 'o\\n', replace: '0\\n' },
  { search: '(\\w)\\1', replace: '$1' },
  { search: '\\r', replace: 'R' },
  { search: '\\r?\\n', replace: '|' },
  { search: '\\W+', replace: ' ' },
  { search: '[a-z]+\\n[a-z]', replace: '$&' },
  { search: '(?<first>\\w+) \\k<first>', replace: '$1' },
  { search: '(hel)(lo)?', replace: '$2$1$10$$' },
  { search: 'h.llo', replace: '\\L$&', wholeWord: true },
  { search: 'o(?=\\w)', replace: '0' },
  { search: '.', replace: 'x', matchCase: true },
  { search: '^.', replace: '\\u$&' },
  { search: '\\d+|ab', replace: '#' },
  { search: '[', replace: 'x' },
  { search: '😀|é', replace: '*' },
  { search: '(?:)', replace: '.' },
];

const cases = [];
for (const text of Object.keys(texts)) {
  for (const c of literal) cases.push({ text, ...c });
  for (const c of regex) cases.push({ text, regex: true, ...c });
}
// Find in Selection.
for (const selection of [[6, 1, 8, 1], [6, 5, 7, 20], [2, 2, 2, 9], [1, 1, 12, 1]]) {
  for (const c of [
    { search: 'hello', replace: 'X' },
    { search: '^', replace: '#', regex: true },
    { search: 'o', replace: '0', wholeWord: false },
  ]) {
    cases.push({ text: 'code', selection, inSelection: true, ...c });
  }
}
// A selection to start from, without Find in Selection.
for (const selection of [[7, 14, 7, 19], [6, 20, 6, 20], [12, 1, 12, 1]]) {
  cases.push({ text: 'code', selection, search: 'hello', replace: 'X' });
  cases.push({ text: 'code', selection, search: '^', replace: '', regex: true });
}

module.exports = { texts, cases };
```

Create `scripts/find-corpus/extension.js`:

```js
exports.activate = function () {};
exports.deactivate = function () {};
```

Create `scripts/find-corpus/package.json`:

```json
{
  "name": "xscode-find-corpus",
  "publisher": "xscode",
  "version": "0.0.1",
  "description": "Records what VS Code's find and replace does on xscode's corpus.",
  "engines": { "vscode": "^1.100.0" },
  "main": "./extension.js",
  "activationEvents": []
}
```

Create `scripts/find-corpus/record.ps1`:

```powershell
# Records what VS Code's find and replace does with the cases in cases.js, into
# crates/editor/tests/corpus. It starts the VS Code given, with its own empty user data and
# extension folders, and without other extensions. The window opens and closes by itself.
param(
    [string]$Code = 'D:\bench\vscode-1.150.0\Code.exe'
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here '..\..\crates\editor\tests\corpus' | Resolve-Path
$scratch = Join-Path ([IO.Path]::GetTempPath()) "xscode-find-corpus-$PID"
New-Item -ItemType Directory -Force "$scratch\user", "$scratch\extensions" | Out-Null
$env:XS_CORPUS = $out
try {
    $arguments = @(
        "--user-data-dir=$scratch\user", "--extensions-dir=$scratch\extensions",
        '--disable-extensions', '--skip-welcome', '--skip-release-notes',
        '--disable-workspace-trust', '--new-window',
        "--extensionDevelopmentPath=$here", "--extensionTestsPath=$here\run.js"
    )
    $process = Start-Process -FilePath $Code -ArgumentList $arguments -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "VS Code exited with $($process.ExitCode)" }
} finally {
    Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
}
$cases = Get-Content "$out\find-vscode.json" | Select-String '^  \{'
$errors = $cases | Select-String '"error"'
"$($cases.Count) cases, $($errors.Count) errors"
```

Create `scripts/find-corpus/run.js`:

```js
// Runs every case of cases.js through VS Code's find and replace, and writes the cases and what
// happened to `XS_CORPUS`. VS Code loads this with --extensionTestsPath and closes when `run`
// returns. `record.ps1` starts it.
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');
const { texts, cases } = require('./cases');

/** A UTF-16 column of `line` as a column in code points, as xscode counts. */
function column(line, utf16) {
  return Array.from(line.slice(0, utf16 - 1)).length + 1;
}

function range(document, selection) {
  const at = (position) => [
    position.line + 1,
    column(document.lineAt(position.line).text, position.character + 1),
  ];
  return [...at(selection.start), ...at(selection.end)];
}

function selections(editor) {
  return editor.selections.map((s) => range(editor.document, s));
}

/** A range in code point columns, as a VS Code selection. */
function toSelection(document, r) {
  const utf16 = (line, col) => {
    const text = document.lineAt(line - 1).text;
    return Array.from(text).slice(0, col - 1).join('').length;
  };
  return new vscode.Selection(r[0] - 1, utf16(r[0], r[1]), r[2] - 1, utf16(r[2], r[3]));
}

async function run(command, args) {
  await vscode.commands.executeCommand(command, args);
}

async function oneCase(text, c) {
  const document = await vscode.workspace.openTextDocument({ content: text, language: 'plaintext' });
  const editor = await vscode.window.showTextDocument(document);
  const start = c.selection ? toSelection(document, c.selection) : new vscode.Selection(0, 0, 0, 0);
  editor.selections = [start];
  const args = {
    searchString: c.search,
    replaceString: c.replace ?? '',
    isRegex: !!c.regex,
    matchWholeWord: !!c.wholeWord,
    isCaseSensitive: !!c.matchCase,
    preserveCase: !!c.preserveCase,
    findInSelection: !!c.inSelection,
  };
  const result = {};
  await run('editor.actions.findWithArgs', args);
  await run('editor.action.selectAllMatches');
  result.matches = selections(editor);

  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  result.next = [];
  for (let i = 0; i < 4; i++) {
    await run('editor.action.nextMatchFindAction');
    result.next.push(selections(editor)[0]);
  }
  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  result.previous = [];
  for (let i = 0; i < 4; i++) {
    await run('editor.action.previousMatchFindAction');
    result.previous.push(selections(editor)[0]);
  }

  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  await run('editor.action.replaceAll');
  result.replaced = document.getText();
  result.eol = document.eol === vscode.EndOfLine.CRLF ? 'crlf' : 'lf';
  await run('closeFindWidget');
  await run('workbench.action.revertAndCloseActiveEditor');
  return result;
}

/** JSON with one case on each line, so that a change shows as a line in a diff. */
function write(file, head, items) {
  const lines = ['{'];
  for (const [key, value] of Object.entries(head)) {
    lines.push(` ${JSON.stringify(key)}: ${JSON.stringify(value)},`);
  }
  lines.push(' "cases": [');
  items.forEach((item, i) => {
    lines.push(`  ${JSON.stringify(item)}${i < items.length - 1 ? ',' : ''}`);
  });
  lines.push(' ]', '}', '');
  fs.writeFileSync(file, lines.join('\n'));
}

exports.run = async function () {
  const dir = process.env.XS_CORPUS;
  const results = [];
  for (const c of cases) {
    try {
      results.push(await oneCase(texts[c.text], c));
    } catch (error) {
      results.push({ error: String(error) });
    }
  }
  write(path.join(dir, 'find-cases.json'), { texts }, cases);
  write(path.join(dir, 'find-vscode.json'), { vscode: vscode.version }, results);
};
```

- [ ] **Step 4: Record what VS Code does**

```powershell
New-Item -ItemType Directory -Force crates/editor/tests/corpus | Out-Null
pwsh -NoProfile -File scripts/find-corpus/record.ps1
```

Expect: a VS Code window opens and closes by itself within a minute, and the script prints `368 cases, 0 errors`. If VS Code is not in `D:\bench\vscode-1.150.0`, pass `-Code`. The first line of `find-vscode.json` after `{` is `"vscode": "1.150.0",`.

- [ ] **Step 5: Run the test, and see it pass**

Run: `cargo test -p editor --test find_corpus`
Expect: 1 test passes. When it fails, it names each case that differs, with what VS Code did and what `editor` did: fix `editor`, not the corpus.

To see that it can fail, change `"replace": "0"` in the first case of `find-cases.json` to `"replace": "1"`, run it again, and see `replaced: expected … actual …` for case 0. Undo the change.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy -p editor --all-targets -- -D warnings
git add Cargo.lock crates/editor scripts/find-corpus
git commit -m "test(editor): compare find and replace with VS Code on a corpus"
```

---

### Task 5: The find widget

**Files:**
- Create: `crates/ui/src/text_field.rs`, `crates/ui/src/find_widget.rs`
- Modify: `crates/ui/src/editor_view.rs`, `commands.rs`, `shell.rs`, `lib.rs`, `crates/settings/src/default_keybindings.json`
- Test: tests at the bottom of `text_field.rs`, `find_widget.rs`, `commands.rs` and `shell.rs`

**Interfaces:**
- Consumes: from Task 3 the find commands of `Editor`, `FindState`, `FindHighlights`, `FindFocus`, `FindArgs`, `select_highlights`, `MATCHES_LIMIT`; from Task 2 `FindOptions::find_on_type`.
- Produces:
  - `TextField::new(placeholder: &str, context: &'static str, cx)`, `text(&self) -> String`, `set_text(&mut self, text: &str, cx)`, `focus_and_select(&mut self, window, cx)`, `is_focused(&self, window) -> bool`, `run(&mut self, id: &str, args: &Value, cx) -> bool`; it emits `FieldEvent::{Changed, Focused}`
  - `FindFields { find: Entity<TextField>, replace: Entity<TextField> }` in `EditorView::find_fields`
  - `FIND_COMMANDS: &[(&str, FindCommand)]`, `EditorView::run_find(&mut self, id, args, window, cx) -> bool`, `find_widget(view, window, cx) -> Option<AnyElement>`, `matches_label(position: usize, count: usize) -> String`
  - `EditorView::run(&mut self, id, args, window, cx)`: it now takes the window, to move the keyboard
  - `EditorView::focused(&self) -> bool`
  - Context keys: `findWidgetVisible`, `findInputFocussed`, `replaceInputFocussed`, `editorIsOpen`; `editorTextFocus` only with the keyboard in the text

The widget is a child of the editor's element, so a key in one of its inputs goes first to the input and then to the editor. The input takes the commands of a text box, and the editor the find commands. The new keys are VS Code's lines for these commands, in VS Code's order. `actions.findWithSelection`, `editor.actions.findWithArgs` and the toggles have no key of their own in VS Code either.

- [ ] **Step 1: Write the failing tests**

In `crates/ui/src/commands.rs`:

```diff
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -285,17 +285,23 @@ mod tests {
     #[test]
     fn every_default_key_has_a_command() {
         for rule in settings::default_rules() {
-            assert!(find(&rule.command).is_some(), "{}", rule.command);
+            let id = rule.command.as_str();
+            let find_command = crate::find_widget::FIND_COMMANDS
+                .iter()
+                .any(|(known, _)| *known == id);
+            assert!(find(id).is_some() || find_command, "{id}");
         }
         assert!(find("cursorNowhere").is_none());
     }
 
     #[test]
     fn every_id_is_there_once() {
-        let mut ids: Vec<&str> = COMMANDS.iter().map(|(id, _)| *id).collect();
+        let find_ids = crate::find_widget::FIND_COMMANDS.iter().map(|(id, _)| *id);
+        let mut ids: Vec<&str> = COMMANDS.iter().map(|(id, _)| *id).chain(find_ids).collect();
+        let count = ids.len();
         ids.sort_unstable();
         ids.dedup();
-        assert_eq!(ids.len(), COMMANDS.len());
+        assert_eq!(ids.len(), count);
     }
 
     fn text(view: &gpui::Entity<EditorView>, cx: &mut gpui::VisualTestContext) -> String {
```

Create `crates/ui/src/find_widget.rs` with the tests:

```rust
#[cfg(test)]
mod tests {
    use buffer::{Position, Selection};
    use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::editor_view::tests::open;

    fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| view.read(cx).editor.buffer().text())
    }

    fn selections(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<[usize; 4]> {
        cx.update(|_, cx| {
            let ranges = view.read(cx).editor.selections();
            ranges
                .iter()
                .map(|s| {
                    let r = s.range();
                    [r.start.line, r.start.column, r.end.line, r.end.column]
                })
                .collect()
        })
    }

    fn fields(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (String, String) {
        cx.update(|_, cx| {
            let FindFields { find, replace, .. } = &view.read(cx).find_fields;
            (find.read(cx).text(), replace.read(cx).text())
        })
    }

    fn label(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.run_until_parked();
        cx.debug_bounds("find-widget")
    }

    #[gpui::test]
    fn ctrl_f_searches_for_the_word_and_enter_goes_on(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\ntwo one\none", cx);
        cx.simulate_keystrokes("ctrl-f");
        assert_eq!(fields(&view, cx).0, "one");
        let widget = label(cx).expect("the widget is open");
        // 852 wide, with a scrollbar of 14 at the right.
        assert_eq!(widget.origin, point(px(852.0 - 14.0 - WIDTH), px(0.0)));
        assert_eq!(widget.size, size(px(WIDTH), px(ROW_HEIGHT + 1.0)));
        // Typing replaces the search, and the cursor goes to the first match after it.
        cx.simulate_input("tw");
        assert_eq!(fields(&view, cx).0, "tw");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 7]]);
        cx.simulate_keystrokes("enter");
        assert_eq!(selections(&view, cx), [[2, 1, 2, 3]]);
        cx.simulate_keystrokes("shift-enter");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 7]]);
        // The text box handles the keys of the text.
        cx.simulate_keystrokes("backspace backspace");
        cx.simulate_input("one");
        cx.simulate_keystrokes("f3 f3");
        assert_eq!(selections(&view, cx), [[3, 1, 3, 4]]);
        assert_eq!(text(&view, cx), "one two\ntwo one\none");
        cx.simulate_keystrokes("escape");
        assert!(label(cx).is_none());
        // The keyboard is back in the text.
        cx.simulate_input("x");
        assert_eq!(text(&view, cx), "one two\ntwo one\nx");
    }

    #[gpui::test]
    fn without_find_on_type_enter_searches(cx: &mut TestAppContext) {
        let (view, cx) = open("a b b", cx);
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                let mut options = view.editor.options().clone();
                options.find.find_on_type = false;
                view.set_options(options, cx);
            })
        });
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("b");
        assert_eq!(selections(&view, cx), [[1, 1, 1, 1]]);
        // Enter searches, which selects the first match, and then goes to the next, as in VS Code.
        cx.simulate_keystrokes("enter");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 6]]);
    }

    #[gpui::test]
    fn ctrl_h_replaces(cx: &mut TestAppContext) {
        let (view, cx) = open("a-b a-b\nA-B", cx);
        cx.simulate_keystrokes("ctrl-h");
        cx.simulate_input("a-b");
        cx.simulate_keystrokes("tab");
        cx.simulate_input("c");
        assert_eq!(fields(&view, cx), ("a-b".into(), "c".into()));
        let widget = label(cx).unwrap();
        assert_eq!(widget.size.height, px(2.0 * ROW_HEIGHT + 1.0));
        // Enter in the replace input replaces the current match and goes to the next.
        cx.simulate_keystrokes("enter");
        assert_eq!(text(&view, cx), "c a-b\nA-B");
        cx.simulate_keystrokes("ctrl-alt-enter");
        assert_eq!(text(&view, cx), "c c\nc");
        // In the input, Ctrl+Z is for the input.
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(fields(&view, cx), ("a-b".into(), "".into()));
        assert_eq!(text(&view, cx), "c c\nc");
        cx.simulate_keystrokes("escape ctrl-z");
        assert_eq!(text(&view, cx), "c a-b\nA-B");
        // Alt+C: only the same case.
        cx.simulate_keystrokes("ctrl-h");
        cx.simulate_input("c");
        cx.simulate_keystrokes("alt-c ctrl-alt-enter");
        assert_eq!(text(&view, cx), "c c\nA-B");
    }

    #[gpui::test]
    fn alt_enter_selects_every_match_for_typing(cx: &mut TestAppContext) {
        let (view, cx) = open("ab\nab\nab", cx);
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("b");
        cx.simulate_keystrokes("alt-enter");
        assert_eq!(
            selections(&view, cx),
            [[1, 2, 1, 3], [2, 2, 2, 3], [3, 2, 3, 3]]
        );
        cx.simulate_input("x");
        assert_eq!(text(&view, cx), "ax\nax\nax");
    }

    #[gpui::test]
    fn a_regex_in_the_widget_selects_with_ctrl_shift_l(cx: &mut TestAppContext) {
        let (view, cx) = open("something\nsomeething\nnothing", cx);
        cx.simulate_keystrokes("ctrl-f alt-r");
        cx.simulate_input("some+thing");
        cx.simulate_keystrokes("ctrl-shift-l");
        assert_eq!(selections(&view, cx), [[1, 1, 1, 10], [2, 1, 2, 11]]);
    }

    #[gpui::test]
    fn the_buttons_run_their_commands(cx: &mut TestAppContext) {
        let (view, cx) = open("a x x", cx);
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("x");
        assert_eq!(selections(&view, cx), [[1, 3, 1, 4]]);
        let click = |cx: &mut VisualTestContext, name: &'static str| {
            let bounds = cx.debug_bounds(name).expect(name);
            cx.simulate_click(bounds.center(), Modifiers::default());
        };
        click(cx, "find-next");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 6]]);
        click(cx, "find-whole-word");
        assert!(cx.update(|_, cx| view.read(cx).editor.find_state().whole_word));
        click(cx, "find-close");
        assert!(label(cx).is_none());
    }

    #[gpui::test]
    fn clicks_in_the_widget_do_not_reach_the_text(cx: &mut TestAppContext) {
        let (view, cx) = open(&"word ".repeat(100).repeat(3), cx);
        cx.simulate_keystrokes("ctrl-home ctrl-right ctrl-f");
        let widget = label(cx).unwrap();
        cx.simulate_click(
            widget.origin + point(px(300.0), px(30.0)),
            Modifiers::default(),
        );
        assert_eq!(selections(&view, cx), [[1, 5, 1, 5]]);
    }

    #[gpui::test]
    fn matches_and_the_scope_are_painted(cx: &mut TestAppContext) {
        let (view, cx) = open("a\nb a\nc", cx);
        cx.update(|_, cx| {
            view.update(cx, |view, _| {
                let selection = Selection::new(Position::new(1, 1), Position::new(2, 4));
                view.editor.set_selections(&[selection]);
            })
        });
        cx.simulate_keystrokes("ctrl-f alt-l");
        cx.simulate_input("a");
        let state = cx.update(|_, cx| view.read(cx).editor.find_state().clone());
        assert_eq!((state.matches_position, state.matches_count), (1, 2));
        let label = cx.debug_bounds("find-matches").unwrap();
        assert!(label.size.width >= px(MATCHES_WIDTH));
    }

    #[test]
    fn the_count_says_where_the_match_is() {
        assert_eq!(matches_label(0, 0), "No results");
        assert_eq!(matches_label(0, 3), "? of 3");
        assert_eq!(matches_label(2, 3), "2 of 3");
        assert_eq!(matches_label(1, MATCHES_LIMIT), "1 of 19999+");
    }
}
```

In `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -8,10 +8,12 @@ mod editor_mouse;
 mod editor_shapes;
 mod editor_view;
 mod files;
+mod find_widget;
 mod keymap;
 mod layout;
 mod scroll_test;
 mod shell;
+mod text_field;
 mod title_bar;
 mod user_files;
 mod window_icon;
```

In `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -247,4 +247,22 @@ mod tests {
 
         assert_eq!(bounds(cx, "editor"), bounds(cx, "editor-area"));
     }
+
+    #[gpui::test]
+    fn ctrl_f_finds_in_the_open_editor_from_anywhere(cx: &mut TestAppContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            let mut shell = empty(window, cx);
+            shell.show_text("hello", window, cx);
+            // The keyboard is somewhere else in the window.
+            window.focus(&shell.focus, cx);
+            shell
+        });
+        cx.simulate_keystrokes("ctrl-f");
+        let revealed = cx.update(|_, cx| {
+            let view = &shell.read(cx).document.as_ref().unwrap().view;
+            view.read(cx).editor.find_state().is_revealed
+        });
+        assert!(revealed);
+    }
 }
```

Create `crates/ui/src/text_field.rs` with the tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_shows_as_one() {
        assert_eq!(display("a\tb\nc🐶"), "a b⏎c🐶");
        assert_eq!(display("a\tb\nc🐶").chars().count(), 6);
    }

    #[test]
    fn offsets_count_utf16_units() {
        let text = "a🐶b";
        assert_eq!(
            [0, 1, 3, 4].map(|units| utf16_to_chars(text, units)),
            [0, 1, 2, 3]
        );
        assert_eq!(
            [0, 1, 2, 3].map(|chars| chars_to_utf16(text, chars)),
            [0, 1, 3, 4]
        );
    }
}
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p ui`
Expect: it does not compile: ``cannot find value `FIND_COMMANDS` in module `crate::find_widget` ``, ``cannot find function `matches_label` in this scope``, ``cannot find function `display` in this scope``, and more of the same.

- [ ] **Step 3: Write the code**

In `crates/settings/src/default_keybindings.json`:

```diff
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -52,6 +52,7 @@
     { "key": "ctrl+z", "command": "undo" },
     { "key": "shift+escape", "command": "removeSecondaryCursors", "when": "editorHasMultipleSelections && textInputFocus" },
     { "key": "escape", "command": "removeSecondaryCursors", "when": "editorHasMultipleSelections && textInputFocus" },
+    { "key": "ctrl+f", "command": "actions.find", "when": "editorFocus || editorIsOpen" },
     { "key": "ctrl+u", "command": "cursorUndo", "when": "textInputFocus" },
     { "key": "ctrl+right", "command": "cursorWordEndRight", "when": "textInputFocus && !accessibilityModeEnabled" },
     { "key": "ctrl+shift+right", "command": "cursorWordEndRightSelect", "when": "textInputFocus && !accessibilityModeEnabled" },
@@ -72,8 +73,26 @@
     { "key": "shift+alt+i", "command": "editor.action.insertCursorAtEndOfEachLineSelected", "when": "editorTextFocus" },
     { "key": "ctrl+alt+down", "command": "editor.action.insertCursorBelow", "when": "editorTextFocus" },
     { "key": "ctrl+k ctrl+d", "command": "editor.action.moveSelectionToNextFindMatch", "when": "editorFocus" },
+    { "key": "f3", "command": "editor.action.nextMatchFindAction", "when": "editorFocus" },
+    { "key": "enter", "command": "editor.action.nextMatchFindAction", "when": "editorFocus && findInputFocussed" },
+    { "key": "ctrl+f3", "command": "editor.action.nextSelectionMatchFindAction", "when": "editorFocus" },
     { "key": "ctrl+[", "command": "editor.action.outdentLines", "when": "editorTextFocus && !editorReadonly" },
+    { "key": "shift+f3", "command": "editor.action.previousMatchFindAction", "when": "editorFocus" },
+    { "key": "shift+enter", "command": "editor.action.previousMatchFindAction", "when": "editorFocus && findInputFocussed" },
+    { "key": "ctrl+shift+f3", "command": "editor.action.previousSelectionMatchFindAction", "when": "editorFocus" },
     { "key": "ctrl+shift+l", "command": "editor.action.selectHighlights", "when": "editorFocus" },
+    { "key": "ctrl+h", "command": "editor.action.startFindReplaceAction", "when": "editorFocus || editorIsOpen" },
+    { "key": "shift+escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
+    { "key": "escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
+    { "key": "ctrl+alt+enter", "command": "editor.action.replaceAll", "when": "editorFocus && findWidgetVisible" },
+    { "key": "ctrl+shift+1", "command": "editor.action.replaceOne", "when": "editorFocus && findWidgetVisible" },
+    { "key": "enter", "command": "editor.action.replaceOne", "when": "editorFocus && findWidgetVisible && replaceInputFocussed" },
+    { "key": "alt+enter", "command": "editor.action.selectAllMatches", "when": "editorFocus && findWidgetVisible" },
+    { "key": "alt+c", "command": "toggleFindCaseSensitive", "when": "editorFocus" },
+    { "key": "alt+l", "command": "toggleFindInSelection", "when": "editorFocus" },
+    { "key": "alt+r", "command": "toggleFindRegex", "when": "editorFocus" },
+    { "key": "alt+w", "command": "toggleFindWholeWord", "when": "editorFocus" },
+    { "key": "alt+p", "command": "togglePreserveCase", "when": "editorFocus" },
     { "key": "ctrl+shift+w", "command": "workbench.action.closeWindow" },
     { "key": "alt+f4", "command": "workbench.action.closeWindow" },
     { "key": "ctrl+n", "command": "workbench.action.files.newUntitledFile" },
```

In `crates/ui/src/commands.rs`:

```diff
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -146,14 +146,8 @@ const COMMANDS: &[(&str, Command)] = &[
             Reveal::LastInCenter,
         ),
     ),
-    (
-        "editor.action.selectHighlights",
-        Edit(Editor::select_all_occurrences, Reveal::Nothing),
-    ),
-    (
-        "editor.action.changeAll",
-        Edit(Editor::select_all_occurrences, Reveal::Nothing),
-    ),
+    ("editor.action.selectHighlights", View(select_highlights)),
+    ("editor.action.changeAll", View(select_highlights)),
     (
         "workbench.action.files.newUntitledFile",
         Command::Window(Shell::new_file),
@@ -193,7 +187,7 @@ const COMMANDS: &[(&str, Command)] = &[
     ),
 ];
 
-/// The command with this id.
+/// The command with this id. The find commands are in `find_widget.rs`.
 pub fn find(id: &str) -> Option<&'static Command> {
     COMMANDS
         .iter()
@@ -203,11 +197,20 @@ pub fn find(id: &str) -> Option<&'static Command> {
 
 impl EditorView {
     /// Runs a command. Returns false when it is not one for an editor.
-    pub fn run(&mut self, id: &str, args: &Value, cx: &mut Context<Self>) -> bool {
+    pub fn run(
+        &mut self,
+        id: &str,
+        args: &Value,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> bool {
         if self.composing.is_some() {
             // Alt+F4 has to work always, as in every window.
             return id != "workbench.action.closeWindow";
         }
+        if self.run_find(id, args, window, cx) {
+            return true;
+        }
         match find(id) {
             Some(Move(motion, select)) => {
                 self.editor.move_cursors(*motion, *select);
@@ -247,6 +250,14 @@ fn type_text(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>)
     }
 }
 
+/// `editor.action.selectHighlights`: with the keyboard in the find widget, its regular
+/// expression decides.
+fn select_highlights(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
+    let text_focused = view.focused();
+    view.editor.select_highlights(text_focused);
+    view.changed(Reveal::Nothing, cx);
+}
+
 fn copy(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
     if let Some(clip) = view.editor.copy() {
         write_clip(clip, cx);
```

In `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -4,7 +4,7 @@
 
 use std::time::Duration;
 
-use buffer::{Position, Selection, TextBuffer};
+use buffer::{Position, Range, Selection, TextBuffer};
 use editor::{
     Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll,
     ScrollSize, Scrollbar, display_offset, display_text, visible_lines, wheel_pixels, wheel_scroll,
@@ -22,6 +22,7 @@ use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_mouse::Selecting;
 use crate::editor_shapes::{Strip, selection_quads};
+use crate::find_widget::{self, FindFields};
 use crate::keymap::RunCommand;
 
 pub const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
@@ -105,6 +106,10 @@ pub struct EditorView {
     focused: bool,
     cursor_visible: bool,
     blink: Option<Task<()>>,
+    /// The find and replace inputs.
+    pub find_fields: FindFields,
+    /// The selections before a find command, to see whether it moved them.
+    pub find_selections: Option<Vec<Selection>>,
 }
 
 /// Everything one frame paints.
@@ -117,6 +122,10 @@ struct Frame {
     current_lines: Vec<Bounds<Pixels>>,
     selections: Vec<(Bounds<Pixels>, Corners<Pixels>)>,
     cursors: Vec<Bounds<Pixels>>,
+    /// Whole lines: the scope of Find in Selection, and the lines of the current match.
+    find_lines: Vec<(Bounds<Pixels>, u32)>,
+    /// The matches of the find widget, and the current one.
+    find_matches: Vec<(Bounds<Pixels>, u32)>,
     /// The line under text that an input method is composing.
     composing: Option<Bounds<Pixels>>,
     editor: Hitbox,
@@ -141,6 +150,8 @@ impl EditorView {
             focused: false,
             cursor_visible: true,
             blink: None,
+            find_fields: FindFields::new(cx),
+            find_selections: None,
         }
     }
 
@@ -201,6 +212,8 @@ impl EditorView {
             current_lines: Vec::new(),
             selections: Vec::new(),
             cursors: Vec::new(),
+            find_lines: Vec::new(),
+            find_matches: Vec::new(),
             composing: None,
             // Order matters: later hitboxes lie on top.
             editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
@@ -216,6 +229,33 @@ impl EditorView {
         };
         let mut strips = vec![Vec::new(); selections.len()];
         let visible = visible_lines(&self.scroll, line_height, buffer.line_count());
+        // The matches change with the text; search again before they are drawn.
+        self.editor.refresh_find();
+        let highlights = self.editor.find_highlights().unwrap_or_default();
+        let in_view =
+            |range: &&Range| range.end.line >= visible.start && range.start.line < visible.end;
+        let mut find_ranges: Vec<(Range, u32)> = highlights
+            .matches
+            .iter()
+            .filter(in_view)
+            .map(|range| (*range, colors::EDITOR_SEARCH_MATCH))
+            .collect();
+        find_ranges.extend(
+            highlights
+                .current
+                .map(|range| (range, colors::EDITOR_SEARCH_MATCH_ACTIVE)),
+        );
+        let mut find_lines: Vec<(Range, u32)> = highlights
+            .scopes
+            .iter()
+            .filter(in_view)
+            .map(|range| (*range, colors::EDITOR_SELECTION_INACTIVE))
+            .collect();
+        find_lines.extend(
+            highlights
+                .range_highlight
+                .map(|range| (range, colors::EDITOR_CURRENT_LINE)),
+        );
         let mut width = 0.0_f64;
         for line in visible.clone() {
             // Subtract as f64: both numbers can be too large for f32, the result is not.
@@ -270,6 +310,37 @@ impl EditorView {
                 let top = origin.y;
                 strips[index].push(Strip { top, left, right });
             }
+            let row = |color| {
+                let row = point(content.left(), origin.y);
+                (
+                    Bounds::new(row, size(content.size.width, frame.line_height)),
+                    color,
+                )
+            };
+            for (range, color) in &find_lines {
+                if (range.start.line..=range.end.line).contains(&line) {
+                    frame.find_lines.push(row(*color));
+                }
+            }
+            for (range, color) in &find_ranges {
+                if !(range.start.line..=range.end.line).contains(&line) {
+                    continue;
+                }
+                let left = if line == range.start.line {
+                    x(range.start.column)
+                } else {
+                    origin.x
+                };
+                let right = if line == range.end.line {
+                    x(range.end.column)
+                } else {
+                    origin.x + shaped.width() + px(font.char_width)
+                };
+                // An empty match, such as one of `^`, shows as a thin line.
+                let width = (right - left).max(px(2.0));
+                let bounds = Bounds::new(point(left, origin.y), size(width, frame.line_height));
+                frame.find_matches.push((bounds, *color));
+            }
             if let Some(Composing { before, after }) = self.composing
                 && line == primary
             {
@@ -330,6 +401,11 @@ impl EditorView {
         Some((origin, px(font.line_height)))
     }
 
+    /// Whether keys go to the text of this editor.
+    pub fn focused(&self) -> bool {
+        self.focused
+    }
+
     /// Draws again after a command, with the cursor visible.
     pub fn changed(&mut self, reveal: Reveal, cx: &mut Context<Self>) {
         self.composing = None;
@@ -339,16 +415,18 @@ impl EditorView {
     }
 
     /// What is true for the when-clauses of keybindings, as in VS Code's `editorContextKeys.ts`.
-    fn key_context(&self) -> KeyContext {
+    /// The editor has the focus also when its find widget has it; its text only when it has.
+    fn key_context(&self, window: &Window) -> KeyContext {
         let mut context = KeyContext::default();
-        for key in [
-            "editorFocus",
-            "editorTextFocus",
-            "inputFocus",
-            "textInputFocus",
-        ] {
+        for key in ["editorFocus", "inputFocus", "textInputFocus"] {
             context.add(key);
         }
+        if self.focus.is_focused(window) {
+            context.add("editorTextFocus");
+        }
+        if self.editor.find_state().is_revealed {
+            context.add("findWidgetVisible");
+        }
         let selections = self.editor.selections();
         if selections.len() > 1 {
             context.add("editorHasMultipleSelections");
@@ -646,6 +724,9 @@ fn paint(
             for line in &frame.current_lines {
                 window.paint_quad(fill(*line, rgba(colors::EDITOR_CURRENT_LINE)));
             }
+            for (bounds, color) in frame.find_lines.iter().chain(&frame.find_matches) {
+                window.paint_quad(fill(*bounds, rgba(*color)));
+            }
             let color = if focused {
                 colors::EDITOR_SELECTION
             } else {
@@ -805,11 +886,12 @@ impl Render for EditorView {
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
-            .key_context(self.key_context())
+            .key_context(self.key_context(window))
             // This also takes the focus when the mouse goes down here.
             .track_focus(&self.focus)
-            .on_action(cx.listener(|view, command: &RunCommand, _, cx| {
-                if !view.run(&command.id, &command.args, cx) {
+            .on_key_down(find_widget::on_key_down(cx))
+            .on_action(cx.listener(|view, command: &RunCommand, window, cx| {
+                if !view.run(&command.id, &command.args, window, cx) {
                     // Perhaps one for the window.
                     cx.propagate();
                 }
@@ -824,6 +906,7 @@ impl Render for EditorView {
                 )
                 .size_full(),
             )
+            .children(find_widget::find_widget(self, window, cx))
     }
 }
 
```

Put this above the tests in `crates/ui/src/find_widget.rs`:

```rust
//! The find widget at the top right of an editor, and the commands of find and replace. Follows
//! VS Code 1.150.0's `src/vs/editor/contrib/find/browser/findWidget.ts`, `findWidget.css` and
//! `findController.ts`; the work itself is `editor::find`.

use editor::{FindArgs, FindFocus, FindToggle, MATCHES_LIMIT};
use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable, KeyDownEvent, MouseButton, SharedString,
    Subscription, Window, div, prelude::*, px, rgb, rgba, svg,
};
use settings::Value;

use crate::colors;
use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH};
use crate::text_field::{FieldEvent, TextField};

/// `FIND_WIDGET_INITIAL_WIDTH`, and the height of one row (`FIND_INPUT_AREA_HEIGHT`).
const WIDTH: f32 = 419.0;
const ROW_HEIGHT: f32 = 33.0;
/// The find and replace inputs, with their toggles (`FIND_INPUT_AREA_WIDTH`).
const INPUT_WIDTH: f32 = 221.0;
const INPUT_HEIGHT: f32 = 25.0;
/// `MAX_MATCHES_COUNT_WIDTH`
const MATCHES_WIDTH: f32 = 69.0;
const BUTTON_SIZE: f32 = 22.0;
const TOGGLE_SIZE: f32 = 20.0;
const ICON_SIZE: f32 = 16.0;

/// Lucide's icons (`icons/LICENSE-LUCIDE`), as the paths inside their 24 px box.
#[derive(Clone, Copy)]
enum Icon {
    ChevronRight,
    ChevronDown,
    CaseSensitive,
    WholeWord,
    Regex,
    CaseUpper,
    ArrowUp,
    ArrowDown,
    TextSelect,
    X,
    Replace,
    ReplaceAll,
}

impl Icon {
    fn shapes(self) -> &'static str {
        match self {
            Icon::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
            Icon::ChevronDown => r#"<path d="m6 9 6 6 6-6"/>"#,
            Icon::CaseSensitive => {
                r#"<path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/>"#
            }
            Icon::WholeWord => {
                r#"<circle cx="7" cy="12" r="3"/><path d="M10 9v6"/><circle cx="17" cy="12" r="3"/><path d="M14 7v8"/><path d="M22 17v1c0 .5-.5 1-1 1H3c-.5 0-1-.5-1-1v-1"/>"#
            }
            Icon::Regex => {
                r#"<path d="M17 3v10"/><path d="m12.67 5.5 8.66 5"/><path d="m12.67 10.5 8.66-5"/><path d="M9 17a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2z"/>"#
            }
            Icon::CaseUpper => {
                r#"<path d="M15 11h4.5a1 1 0 0 1 0 5h-4a.5.5 0 0 1-.5-.5v-9a.5.5 0 0 1 .5-.5h3a1 1 0 0 1 0 5"/><path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M3.304 13h6.392"/>"#
            }
            Icon::ArrowUp => r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#,
            Icon::ArrowDown => r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#,
            Icon::TextSelect => {
                r#"<path d="M14 21h1"/><path d="M14 3h1"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 14v1"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M3 9v1"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M5 3a2 2 0 0 0-2 2"/><path d="M7 12h10"/><path d="M7 16h6"/><path d="M7 8h8"/><path d="M9 21h1"/><path d="M9 3h1"/>"#
            }
            Icon::X => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
            Icon::Replace => {
                r#"<path d="M14 4a1 1 0 0 1 1-1"/><path d="M15 10a1 1 0 0 1-1-1"/><path d="M21 4a1 1 0 0 0-1-1"/><path d="M21 9a1 1 0 0 1-1 1"/><path d="m3 7 3 3 3-3"/><path d="M6 10V5a2 2 0 0 1 2-2h2"/><rect x="3" y="14" width="7" height="7" rx="1"/>"#
            }
            Icon::ReplaceAll => {
                r#"<path d="M14 14a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1"/><path d="M14 4a1 1 0 0 1 1-1"/><path d="M15 10a1 1 0 0 1-1-1"/><path d="M19 14a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1"/><path d="M21 4a1 1 0 0 0-1-1"/><path d="M21 9a1 1 0 0 1-1 1"/><path d="m3 7 3 3 3-3"/><path d="M6 10V5a2 2 0 0 1 2-2h2"/><rect x="3" y="14" width="7" height="7" rx="1"/>"#
            }
        }
    }

    fn svg(self) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
            self.shapes()
        )
    }
}

/// The two inputs of the widget.
pub struct FindFields {
    pub find: Entity<TextField>,
    pub replace: Entity<TextField>,
    _subscriptions: [Subscription; 2],
}

impl FindFields {
    pub fn new(cx: &mut Context<EditorView>) -> Self {
        let find = cx.new(|cx| TextField::new("Find", "findInputFocussed", cx));
        let replace = cx.new(|cx| TextField::new("Replace", "replaceInputFocussed", cx));
        let subscriptions = [
            cx.subscribe(&find, |view, field, event, cx| match event {
                // The cursor goes to the next match as you type, unless `editor.find.findOnType`
                // is off.
                FieldEvent::Changed if view.editor.options().find.find_on_type => {
                    let text = field.read(cx).text();
                    view.change_find_and_reveal(
                        editor::FindChange {
                            search_string: Some(text),
                            ..editor::FindChange::default()
                        },
                        true,
                        cx,
                    );
                }
                FieldEvent::Changed => {}
                FieldEvent::Focused => view.find_input_focused(cx),
            }),
            cx.subscribe(&replace, |view, field, event, cx| match event {
                FieldEvent::Changed => {
                    let text = field.read(cx).text();
                    view.change_find_and_reveal(
                        editor::FindChange {
                            replace_string: Some(text),
                            ..editor::FindChange::default()
                        },
                        false,
                        cx,
                    );
                }
                FieldEvent::Focused => view.find_input_focused(cx),
            }),
        ];
        Self {
            find,
            replace,
            _subscriptions: subscriptions,
        }
    }
}

/// A find command.
pub type FindCommand = fn(&mut EditorView, &Value, &mut Window, &mut Context<EditorView>);

/// The commands, with VS Code's ids.
pub const FIND_COMMANDS: &[(&str, FindCommand)] = &[
    ("actions.find", |view, _, window, cx| {
        let focus = view.editor.start_find_action();
        view.after_find(focus, window, cx);
    }),
    (
        "editor.action.startFindReplaceAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            let focus = view.editor.start_find_replace_action(in_find);
            view.after_find(focus, window, cx);
        },
    ),
    ("editor.actions.findWithArgs", |view, args, window, cx| {
        let focus = view.editor.start_find_with_args(find_args(args));
        view.after_find(focus, window, cx);
    }),
    ("actions.findWithSelection", |view, _, window, cx| {
        let focus = view.editor.start_find_with_selection();
        view.after_find(focus, window, cx);
    }),
    (
        "editor.action.nextMatchFindAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            if in_find && !view.editor.options().find.find_on_type {
                // Without `editor.find.findOnType`, Enter searches.
                let text = view.find_fields.find.read(cx).text();
                let change = editor::FindChange {
                    search_string: Some(text),
                    ..editor::FindChange::default()
                };
                view.editor.change_find(change, true);
            }
            let focus = view.editor.find_match_action(true, in_find);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.previousMatchFindAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            let focus = view.editor.find_match_action(false, in_find);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.nextSelectionMatchFindAction",
        |view, _, window, cx| {
            let focus = view.editor.selection_match_find_action(true);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.previousSelectionMatchFindAction",
        |view, _, window, cx| {
            let focus = view.editor.selection_match_find_action(false);
            view.after_find(focus, window, cx);
        },
    ),
    ("closeFindWidget", |view, _, window, cx| {
        view.editor.close_find();
        view.after_find(FindFocus::Editor, window, cx);
    }),
    ("toggleFindCaseSensitive", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::MatchCase);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindWholeWord", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::WholeWord);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindRegex", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::Regex);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("togglePreserveCase", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::PreserveCase);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindInSelection", |view, _, window, cx| {
        view.editor.toggle_find_in_selection();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("editor.action.replaceOne", |view, _, window, cx| {
        view.editor.replace_one();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("editor.action.replaceAll", |view, _, window, cx| {
        view.editor.replace_all();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    // VS Code puts the keyboard in the text, for typing at every match.
    ("editor.action.selectAllMatches", |view, _, window, cx| {
        view.editor.select_all_matches();
        view.after_find(FindFocus::Editor, window, cx);
    }),
];

/// The arguments of `editor.actions.findWithArgs`, as VS Code reads them.
fn find_args(args: &Value) -> FindArgs {
    let text = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_owned);
    let flag = |key: &str| args.get(key).and_then(Value::as_bool);
    FindArgs {
        search_string: text("searchString"),
        replace_string: text("replaceString"),
        is_regex: flag("isRegex"),
        match_whole_word: flag("matchWholeWord"),
        is_case_sensitive: flag("isCaseSensitive"),
        preserve_case: flag("preserveCase"),
        find_in_selection: flag("findInSelection"),
    }
}

impl EditorView {
    /// After a find command: the inputs show the find state, the keyboard goes where the
    /// command says, and the match comes into view.
    fn after_find(&mut self, focus: FindFocus, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.editor.find_state();
        let (search, replace) = (state.search_string.clone(), state.replace_string.clone());
        let FindFields {
            find,
            replace: replace_field,
            ..
        } = &self.find_fields;
        find.update(cx, |field, cx| field.set_text(&search, cx));
        replace_field.update(cx, |field, cx| field.set_text(&replace, cx));
        match focus {
            FindFocus::Keep => {}
            FindFocus::FindInput => {
                find.update(cx, |field, cx| field.focus_and_select(window, cx));
                self.find_input_focused(cx);
            }
            FindFocus::ReplaceInput => {
                replace_field.update(cx, |field, cx| field.focus_and_select(window, cx));
                self.find_input_focused(cx);
            }
            FindFocus::Editor => window.focus(&self.focus_handle(cx), cx),
        }
        self.reveal_find(cx);
    }

    /// Scrolls the selection into view when a find command or the find input moved it.
    fn reveal_find(&mut self, cx: &mut Context<Self>) {
        let selections = self.editor.selections();
        if self.find_selections.as_ref() != Some(&selections) {
            self.find_selections = Some(selections);
            self.changed(Reveal::LastInCenter, cx);
        } else {
            cx.notify();
        }
    }

    fn change_find_and_reveal(
        &mut self,
        change: editor::FindChange,
        move_cursor: bool,
        cx: &mut Context<Self>,
    ) {
        self.find_selections = Some(self.editor.selections());
        self.editor.change_find(change, move_cursor);
        self.reveal_find(cx);
    }

    fn find_input_focused(&mut self, cx: &mut Context<Self>) {
        self.find_selections = Some(self.editor.selections());
        self.editor.find_input_focused();
        self.reveal_find(cx);
    }

    /// Runs a find command. Returns false when there is none with this id.
    pub fn run_find(
        &mut self,
        id: &str,
        args: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((_, run)) = FIND_COMMANDS.iter().find(|(known, _)| *known == id) else {
            return false;
        };
        self.find_selections = Some(self.editor.selections());
        run(self, args, window, cx);
        true
    }

    /// Tab goes from the find input to the replace input, and Shift+Tab back.
    fn find_tab(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "tab" || event.keystroke.modifiers.control {
            return;
        }
        let FindFields { find, replace, .. } = &self.find_fields;
        let (in_find, in_replace) = (
            find.read(cx).is_focused(window),
            replace.read(cx).is_focused(window),
        );
        let replace_shown = self.editor.find_state().is_replace_revealed;
        let shift = event.keystroke.modifiers.shift;
        if in_find && !shift && replace_shown {
            replace.update(cx, |field, cx| field.focus_and_select(window, cx));
        } else if in_replace && shift {
            find.update(cx, |field, cx| field.focus_and_select(window, cx));
        } else if !in_find && !in_replace {
            return;
        }
        cx.stop_propagation();
    }
}

/// What the match count says: `_updateMatchesCount`.
pub fn matches_label(position: usize, count: usize) -> String {
    if count == 0 {
        return "No results".into();
    }
    let count = if count >= MATCHES_LIMIT {
        format!("{count}+")
    } else {
        count.to_string()
    };
    let position = if position == 0 {
        "?".to_owned()
    } else {
        position.to_string()
    };
    format!("{position} of {count}")
}

fn icon(icon: Icon, color: u32) -> impl IntoElement {
    svg()
        .data(icon.svg().as_bytes())
        .size(px(ICON_SIZE))
        .flex_none()
        .text_color(rgb(color))
}

/// Runs a command when clicked.
fn on_click(
    id: &'static str,
    cx: &mut Context<EditorView>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.run_find(id, &Value::Null, window, cx);
    })
}

fn button(
    name: &'static str,
    symbol: Icon,
    enabled: bool,
    command: &'static str,
    cx: &mut Context<EditorView>,
) -> impl IntoElement {
    let color = if enabled {
        colors::ICON_DEFAULT
    } else {
        colors::ICON_DISABLED
    };
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(BUTTON_SIZE))
        .ml(px(3.0))
        .rounded(px(5.0))
        .when(enabled, |button| {
            button
                .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
                .on_click(on_click(command, cx))
        })
        .child(icon(symbol, color))
}

fn toggle(
    name: &'static str,
    symbol: Icon,
    checked: bool,
    command: &'static str,
    cx: &mut Context<EditorView>,
) -> impl IntoElement {
    let color = if checked {
        colors::ICON_ACTIVE
    } else {
        colors::ICON_DEFAULT
    };
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TOGGLE_SIZE))
        .ml(px(2.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(rgba(if checked { colors::BORDER_FOCUS } else { 0 }))
        .when(checked, |toggle| toggle.bg(rgb(colors::SURFACE_SELECTED)))
        .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
        .on_click(on_click(command, cx))
        .child(icon(symbol, color))
}

/// An input with its toggles inside, at the right.
fn input(
    field: &Entity<TextField>,
    red: bool,
    toggles: Vec<AnyElement>,
    window: &Window,
    cx: &Context<EditorView>,
) -> impl IntoElement {
    let border = if red {
        colors::ERROR
    } else if field.read(cx).is_focused(window) {
        colors::INPUT_FOCUS_BORDER
    } else {
        colors::INPUT_BORDER
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .w(px(INPUT_WIDTH))
        .h(px(INPUT_HEIGHT))
        .pl(px(4.0))
        .pr(px(2.0))
        .rounded(px(4.0))
        .bg(rgb(colors::INPUT_BG))
        .border_1()
        .border_color(rgb(border))
        .child(field.clone())
        .children(toggles)
}

/// The widget, when it is open.
pub fn find_widget(
    view: &EditorView,
    window: &Window,
    cx: &mut Context<EditorView>,
) -> Option<AnyElement> {
    let state = view.editor.find_state().clone();
    if !state.is_revealed {
        return None;
    }
    let FindFields { find, replace, .. } = &view.find_fields;
    let has_search = !state.search_string.is_empty();
    let no_matches = has_search && state.matches_count == 0;
    let find_toggles = vec![
        toggle(
            "find-match-case",
            Icon::CaseSensitive,
            state.match_case,
            "toggleFindCaseSensitive",
            cx,
        )
        .into_any_element(),
        toggle(
            "find-whole-word",
            Icon::WholeWord,
            state.whole_word,
            "toggleFindWholeWord",
            cx,
        )
        .into_any_element(),
        toggle(
            "find-regex",
            Icon::Regex,
            state.is_regex,
            "toggleFindRegex",
            cx,
        )
        .into_any_element(),
    ];
    let matches = matches_label(state.matches_position, state.matches_count);
    let matches_color = if no_matches {
        colors::ERROR
    } else {
        colors::TEXT_PRIMARY
    };
    let navigate = has_search && state.matches_count > 0;
    let in_selection = state.search_scope.is_some();
    let find_row = div()
        .flex()
        .flex_row()
        .items_center()
        .h(px(ROW_HEIGHT))
        .child(input(find, no_matches, find_toggles, window, cx))
        .child(
            div()
                .debug_selector(|| "find-matches".into())
                .flex_none()
                .min_w(px(MATCHES_WIDTH))
                .ml(px(3.0))
                .pl(px(2.0))
                .text_size(px(12.0))
                .text_color(rgb(matches_color))
                .child(SharedString::from(matches)),
        )
        .child(button(
            "find-previous",
            Icon::ArrowUp,
            navigate && state.can_navigate_back(),
            "editor.action.previousMatchFindAction",
            cx,
        ))
        .child(button(
            "find-next",
            Icon::ArrowDown,
            navigate && state.can_navigate_forward(),
            "editor.action.nextMatchFindAction",
            cx,
        ))
        .child(toggle(
            "find-in-selection",
            Icon::TextSelect,
            in_selection,
            "toggleFindInSelection",
            cx,
        ))
        .child(button("find-close", Icon::X, true, "closeFindWidget", cx));
    let replace_row = state.is_replace_revealed.then(|| {
        let preserve = vec![
            toggle(
                "find-preserve-case",
                Icon::CaseUpper,
                state.preserve_case,
                "togglePreserveCase",
                cx,
            )
            .into_any_element(),
        ];
        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(ROW_HEIGHT))
            .child(input(replace, false, preserve, window, cx))
            .child(button(
                "find-replace-one",
                Icon::Replace,
                has_search,
                "editor.action.replaceOne",
                cx,
            ))
            .child(button(
                "find-replace-all",
                Icon::ReplaceAll,
                has_search,
                "editor.action.replaceAll",
                cx,
            ))
    });
    let height = if state.is_replace_revealed {
        2.0 * ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let replace_icon = if state.is_replace_revealed {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let expand = div()
        .id("find-toggle-replace")
        .debug_selector(|| "find-toggle-replace".into())
        .absolute()
        .top_0()
        .left_0()
        .w(px(18.0))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
            let shown = view.editor.find_state().is_replace_revealed;
            view.editor.change_find(
                editor::FindChange {
                    is_replace_revealed: Some(!shown),
                    ..editor::FindChange::default()
                },
                false,
            );
            let focus = if shown {
                FindFocus::Keep
            } else {
                FindFocus::ReplaceInput
            };
            view.after_find(focus, window, cx);
        }))
        .child(icon(replace_icon, colors::ICON_DEFAULT));
    let widget = div()
        .id("find-widget")
        .debug_selector(|| "find-widget".into())
        // Clicks and the wheel stay here, and do not reach the text below.
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .absolute()
        .top_0()
        .right(px(VERTICAL_SCROLLBAR_WIDTH as f32))
        .w(px(WIDTH))
        .h(px(height + 1.0))
        .pl(px(9.0 + 17.0))
        .pr(px(4.0))
        .flex()
        .flex_col()
        .bg(rgb(colors::POPOVER_BG))
        .border_1()
        .border_t_0()
        .border_color(rgb(colors::BORDER_DEFAULT))
        .rounded_b(px(6.0))
        .text_color(rgb(colors::TEXT_PRIMARY))
        .child(expand)
        .child(find_row)
        .children(replace_row);
    Some(widget.into_any_element())
}

/// The key handler for Tab in the inputs.
pub fn on_key_down(
    cx: &mut Context<EditorView>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(|view, event: &KeyDownEvent, window, cx| view.find_tab(event, window, cx))
}
```

In `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -139,10 +139,23 @@ impl Render for Shell {
             .border_t_1()
             .border_color(rgb(colors::BORDER));
 
+        let mut context = gpui::KeyContext::default();
+        if self.document.is_some() {
+            context.add("editorIsOpen");
+        }
         div()
+            .key_context(context)
             .track_focus(&self.focus)
             .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
-                shell.run(&command.id, window, cx);
+                if shell.run(&command.id, window, cx) {
+                    return;
+                }
+                // Keys such as Ctrl+F work in the open editor from anywhere in the window.
+                if let Some(doc) = &shell.document {
+                    let (id, args) = (&command.id, &command.args);
+                    doc.view
+                        .update(cx, |view, cx| view.run(id, args, window, cx));
+                }
             }))
             .size_full()
             .flex()
```

Put this above the tests in `crates/ui/src/text_field.rs`:

```rust
//! A one-line text box, as the find widget's inputs. Its text is an `Editor`, so the keys move,
//! select, delete, undo and use the clipboard as in the editor. Line breaks show as ⏎ and tabs
//! as spaces, one character each, so a place in the text is a place on the screen.

use std::ops::Range;

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Clip, Editor, EditorOptions, Motion};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Render, ShapedLine, SharedString, TextRun, UTF16Selection, Window, canvas, div,
    fill, point, prelude::*, px, rgb, rgba, size,
};
use settings::Value;

use crate::colors;
use crate::commands::{self, Command};
use crate::keymap::RunCommand;

/// The size of the text in VS Code's find widget.
const FONT_SIZE: Pixels = px(13.0);
const CURSOR_WIDTH: Pixels = px(1.0);

/// The commands that work in a text box, besides the cursor moves. The others go to the editor
/// around it.
const EDITS: [&str; 11] = [
    "editor.action.selectAll",
    "deleteLeft",
    "deleteRight",
    "deleteWordLeft",
    "deleteWordRight",
    "undo",
    "redo",
    "type",
    "editor.action.clipboardCopyAction",
    "editor.action.clipboardCutAction",
    "editor.action.clipboardPasteAction",
];

pub enum FieldEvent {
    /// The keyboard, the mouse or an input method changed the text.
    Changed,
    /// A click put the keyboard here.
    Focused,
}

pub struct TextField {
    pub editor: Editor,
    placeholder: SharedString,
    /// The key that is true while this box has the focus, such as `findInputFocussed`.
    context: &'static str,
    focus: FocusHandle,
    /// Text that an input method is still composing, as characters before and after the cursor.
    composing: Option<(usize, usize)>,
    /// How far the text is scrolled to the left.
    scroll: Pixels,
    /// The text as last drawn, and where.
    drawn: Option<(Point<Pixels>, ShapedLine)>,
    /// The mouse button is down in the box.
    selecting: bool,
}

impl EventEmitter<FieldEvent> for TextField {}

fn field_editor(text: &str) -> Editor {
    Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
}

/// The text as it shows.
fn display(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\n' => '⏎',
            '\t' => ' ',
            c => c,
        })
        .collect()
}

fn byte_offset(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(i, _)| i)
}

fn utf16_to_chars(text: &str, units: usize) -> usize {
    let mut seen = 0;
    text.chars()
        .take_while(|c| {
            seen += c.len_utf16();
            seen <= units
        })
        .count()
}

fn chars_to_utf16(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}

impl TextField {
    pub fn new(placeholder: &str, context: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            editor: field_editor(""),
            placeholder: placeholder.to_owned().into(),
            context,
            focus: cx.focus_handle(),
            composing: None,
            scroll: px(0.0),
            drawn: None,
            selecting: false,
        }
    }

    pub fn text(&self) -> String {
        self.editor.buffer().text()
    }

    /// Replaces the text without telling: the find state already has it. Undo starts over.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text() != text {
            self.editor = field_editor(text);
            self.composing = None;
            cx.notify();
        }
    }

    /// Takes the focus and selects all, as VS Code does when Ctrl+F lands in the box.
    pub fn focus_and_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.select_all();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    fn offset(&self, at: Position) -> usize {
        self.editor.buffer().offset_at(at)
    }

    fn position(&self, offset: usize) -> Position {
        self.editor.buffer().position_at(offset)
    }

    /// The selection as character offsets: anchor and cursor.
    fn selected(&self) -> (usize, usize) {
        let Selection { anchor, head } = self.editor.primary();
        (self.offset(anchor), self.offset(head))
    }

    fn select(&mut self, anchor: usize, head: usize) {
        let selection = Selection::new(self.position(anchor), self.position(head));
        self.editor.set_selections(&[selection]);
    }

    fn after_change(&mut self, before: &str, cx: &mut Context<Self>) {
        if self.text() != before {
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    /// Runs a command on the box. Returns false when it is not one for a text box.
    pub fn run(&mut self, id: &str, args: &Value, cx: &mut Context<Self>) -> bool {
        let before = self.text();
        match commands::find(id) {
            // The editor goes through the history of searches with these. That is not here.
            Some(Command::Move(
                Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown,
                _,
            ))
            | Some(Command::ColumnSelect(_)) => return true,
            Some(Command::Move(motion, select)) => self.editor.move_cursors(*motion, *select),
            _ if !EDITS.contains(&id) => return false,
            _ if self.composing.is_some() => return true,
            _ => match id {
                "type" => {
                    // Enter searches; line breaks come with the clipboard only.
                    let text = args.get("text").and_then(Value::as_str).unwrap_or("");
                    if text != "\n" {
                        self.editor.type_text(text);
                    }
                }
                "editor.action.clipboardCopyAction" | "editor.action.clipboardCutAction" => {
                    let (anchor, head) = self.selected();
                    if anchor != head {
                        let range = anchor.min(head)..anchor.max(head);
                        let text: String =
                            before.chars().skip(range.start).take(range.len()).collect();
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        if id == "editor.action.clipboardCutAction" {
                            self.editor.type_text("");
                        }
                    }
                }
                "editor.action.clipboardPasteAction" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        self.editor.paste(&Clip::from_clipboard(text, None));
                    }
                }
                _ => {
                    if let Some(Command::Edit(edit, _)) = commands::find(id) {
                        edit(&mut self.editor);
                    }
                }
            },
        }
        self.after_change(&before, cx);
        true
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        for key in ["inputFocus", "textInputFocus", self.context] {
            context.add(key);
        }
        context
    }

    /// The character offset at a point in the window.
    fn offset_at_point(&self, point: Point<Pixels>) -> Option<usize> {
        let (origin, shaped) = self.drawn.as_ref()?;
        let byte = shaped.closest_index_for_x(point.x - origin.x);
        Some(shaped.text[..byte].chars().count())
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
            cx.emit(FieldEvent::Focused);
        }
        if self.composing.is_some() {
            return;
        }
        let Some(at) = self.offset_at_point(event.position) else {
            return;
        };
        let anchor = if event.modifiers.shift {
            self.selected().0
        } else {
            at
        };
        if event.click_count >= 2 {
            self.select(0, self.editor.buffer().len_chars());
        } else {
            self.select(anchor, at);
        }
        self.selecting = true;
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        if let Some(at) = self.offset_at_point(event.position) {
            let anchor = self.selected().0;
            self.select(anchor, at);
            cx.notify();
        }
    }

    /// Shapes the text and scrolls so that the cursor is in view.
    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
        let text = self.text();
        let style = window.text_style();
        let (shown, color) = if text.is_empty() {
            (self.placeholder.to_string(), colors::INPUT_PLACEHOLDER)
        } else {
            (display(&text), colors::INPUT_FG)
        };
        let run = TextRun {
            len: shown.len(),
            font: style.font(),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(shown.into(), FONT_SIZE, &[run], None);
        let line_height = window.line_height().min(bounds.size.height);
        let (anchor, head) = if text.is_empty() {
            (0, 0)
        } else {
            self.selected()
        };
        let x = |chars: usize| shaped.x_for_index(byte_offset(&shaped.text, chars));
        let cursor_x = x(head);
        let width = bounds.size.width - CURSOR_WIDTH;
        if cursor_x - self.scroll > width {
            self.scroll = cursor_x - width;
        } else if cursor_x < self.scroll {
            self.scroll = cursor_x;
        }
        self.scroll = self.scroll.min((shaped.width() - width).max(px(0.0)));
        let top = bounds.top() + (bounds.size.height - line_height) / 2.0;
        let origin = point(bounds.left() - self.scroll, top);
        let selection = (anchor != head).then(|| {
            let (from, to) = (x(anchor.min(head)), x(anchor.max(head)));
            Bounds::new(point(origin.x + from, top), size(to - from, line_height))
        });
        let cursor = Bounds::new(
            point(origin.x + cursor_x, top),
            size(CURSOR_WIDTH, line_height),
        );
        let composing = self.composing.map(|(before, after)| {
            let (from, to) = (x(head.saturating_sub(before)), x(head + after));
            let y = top + line_height - px(1.0);
            Bounds::new(point(origin.x + from, y), size(to - from, px(1.0)))
        });
        self.drawn = Some((origin, shaped.clone()));
        Frame {
            origin,
            line_height,
            shaped,
            selection,
            cursor,
            composing,
        }
    }
}

struct Frame {
    origin: Point<Pixels>,
    line_height: Pixels,
    shaped: ShapedLine,
    selection: Option<Bounds<Pixels>>,
    cursor: Bounds<Pixels>,
    composing: Option<Bounds<Pixels>>,
}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (prepainted, painted) = (cx.entity(), cx.entity());
        div()
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .on_action(cx.listener(|field, command: &RunCommand, _, cx| {
                if !field.run(&command.id, &command.args, cx) {
                    cx.propagate();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|field, event, window, cx| {
                    cx.stop_propagation();
                    field.press(event, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|field, event, _, cx| field.drag(event, cx)))
            .cursor(CursorStyle::IBeam)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .text_size(FONT_SIZE)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        prepainted.update(cx, |field, _| field.prepaint(bounds, window))
                    },
                    move |bounds, frame, window, cx| {
                        let focus = painted.read(cx).focus.clone();
                        let focused = focus.is_focused(window);
                        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                            if let Some(selection) = frame.selection {
                                let color = if focused {
                                    colors::EDITOR_SELECTION
                                } else {
                                    colors::EDITOR_SELECTION_INACTIVE
                                };
                                window.paint_quad(fill(selection, rgba(color)));
                            }
                            let _ = frame.shaped.paint(
                                frame.origin,
                                frame.line_height,
                                gpui::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                            if let Some(underline) = frame.composing {
                                window.paint_quad(fill(underline, rgb(colors::INPUT_FG)));
                            }
                            if focused {
                                window.paint_quad(fill(frame.cursor, rgb(colors::EDITOR_CURSOR)));
                            }
                        });
                        window.handle_input(&focus, ElementInputHandler::new(bounds, painted), cx);
                    },
                )
                .size_full(),
            )
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.text();
        let start = utf16_to_chars(&text, range.start);
        let end = utf16_to_chars(&text, range.end);
        Some(text.chars().skip(start).take(end - start).collect())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let text = self.text();
        let (anchor, head) = self.selected();
        let (from, to) = (chars_to_utf16(&text, anchor), chars_to_utf16(&text, head));
        Some(UTF16Selection {
            range: from.min(to)..from.max(to),
            reversed: to < from,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let (before, after) = self.composing?;
        let text = self.text();
        let head = self.selected().1;
        let start = chars_to_utf16(&text, head.saturating_sub(before));
        Some(start..chars_to_utf16(&text, head + after))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.composing = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.text();
        if let Some(replace) = self.composing.take() {
            self.editor.compose(text, replace, 0);
        } else if text.is_empty() && range.is_none() {
            return;
        } else {
            if let Some(range) = range {
                let (start, end) = (
                    utf16_to_chars(&before, range.start),
                    utf16_to_chars(&before, range.end),
                );
                self.select(start, end);
            }
            // Windows sends Enter and Tab here too.
            let text = text.replace(['\r', '\n', '\t'], "");
            self.editor.type_text(&text);
        }
        self.after_change(&before, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.text();
        if text.is_empty() && range.is_none() && self.composing.is_none() {
            return;
        }
        if let Some(range) = range
            && self.composing.is_none()
        {
            let (start, end) = (
                utf16_to_chars(&before, range.start),
                utf16_to_chars(&before, range.end),
            );
            self.select(start, end);
        }
        let caret = selected.map_or(text.chars().count(), |range| {
            utf16_to_chars(text, range.end)
        });
        let after = text.chars().count() - caret;
        let replace = self.composing.take().unwrap_or((0, 0));
        self.editor.compose(text, replace, after);
        self.composing = (!text.is_empty()).then_some((caret, after));
        self.after_change(&before, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (origin, shaped) = self.drawn.as_ref()?;
        let chars = utf16_to_chars(&self.text(), range.start);
        let x = shaped.x_for_index(byte_offset(&shaped.text, chars));
        Some(Bounds::new(
            point(origin.x + x, origin.y),
            size(px(1.0), FONT_SIZE * 1.4),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p ui`
Expect: all pass, among them 9 in `find_widget` and 2 in `text_field`. Then `cargo test --workspace`: everything passes.

- [ ] **Step 5: Try it in the app**

Run: `cargo run -p app -- crates/editor/src/find.rs`

Check, with real key presses:
- Ctrl+F with the cursor in a word: the widget opens at the top right with the word selected in it, and every match is marked. Typing selects the first match after the cursor; Enter and Shift+Enter go on and back, and the count says where you are, such as `3 of 17`.
- Alt+C, Alt+W and Alt+R turn the toggles on and off; with Alt+R, `fn \w+` finds the functions. `[` gives `No results` in red.
- Ctrl+H, a replace text, Enter: one match is replaced. Ctrl+Alt+Enter replaces the rest; Escape and Ctrl+Z bring them back in one step.
- Select some lines, Ctrl+F, Alt+L: the lines are marked and only matches in them count.
- Alt+Enter, then typing: the text goes to every match.
- With an input method (Windows' Japanese IME), type in the find input: the text is composed in place.
- Click into the side bar, then Ctrl+F: the widget opens on the editor.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/ui crates/settings
git commit -m "feat(ui): the find widget, with VS Code's keys"
```

---

### Task 6: Measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`

**Interfaces:**
- Consumes: the app from Task 5; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07.
- Produces: the measured P11 row, and an open PR.

- [ ] **Step 1: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time. If it prints `NOT SMOOTH`, do not loosen the limit: use `systematic-debugging`.

- [ ] **Step 2: Measure startup and idle use**

The config of P09 is still right.

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p11.jsonl
& $bench idle --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p11.jsonl
& $bench report D:\bench\results\p11.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P10 had 68 MiB, 0.39 % and 522 ms. The idle runs take about 20 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 3: Update the documents**

In the design document, below the "Our app, P10" row, with the measured values:

```markdown
| Our app, P11 (find and replace) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the Tech stack, replace the row of Regex with:

```markdown
| Regex | `regress` | JavaScript's regular expressions, as VS Code's find uses them: the same syntax, groups and errors |
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Find and replace in the file with VS Code's widget and keys (Ctrl+F, Ctrl+H), with regular expressions, case, whole word and Find in Selection
```

- Replace "**Next:** find and replace." with "**Next:** word wrap and large files."
- In the performance table, put the new startup, memory and CPU.
- Replace "Today the app only has the window, the editor view, the text buffer, local files and settings." with "Today the app only has the window, the editor view, the text buffer, local files, settings and find."
- In the table of crates, change the row of `editor` to:

```markdown
| [`editor`](crates/editor) | Cursors, typing, clipboard, find and replace, settings, layout and scrolling rules; later word wrap | Working |
```

- In the roadmap, change "6 of 9 phases done" to "7 of 9 phases done".

- [ ] **Step 4: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 5: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P11 find decisions and measurements"
git push -u origin feat/p11-find-and-replace
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill. Name the differences from VS Code under "Decisions made while planning", the corpus, and the measurements. Wait for CI (fmt, linux, windows, deny). Do not merge: ask the user.

---

## Done when

- Ctrl+F, Ctrl+H, F3, Shift+F3, Ctrl+F3, Alt+Enter, Ctrl+Alt+Enter, Escape and the toggles work with VS Code's keys, in the widget and in the text.
- All 368 cases of the corpus give what VS Code 1.150.0 gave: the same matches, the same steps of F3 and Shift+F3, and the same text after Replace All.
- VS Code's find tests pass, apart from "VS Code tests not ported".
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **No phase has these yet:** the history of searches (Up and Down in the inputs), Ctrl+Enter for a line break in an input, resizing the widget, `editor.find.addExtraSpaceOnTop` (the widget covers the first lines), marks of the matches in the scrollbar, Ctrl+D with the widget's search and `editor.selectedTextMatchMode`, and "Go to Match" (`editor.action.goToMatchFindAction`, which needs a quick input). The design document has to name a phase for them.
- Keeping match case, whole word, regex and preserve case per folder (P21)
- Search in files, Ctrl+Shift+F (P24)
- Marks in the minimap: the minimap is out of scope in the design document
- The macOS find clipboard: Windows and WSL only, as the design document says
- Word wrap with several cursors (#26393, P12)

## Changes made while building

- Builds ran in the Visual Studio dev shell (`msvcrt.lib` and `excpt.h` otherwise).
- Task 4 Step 5: the corpus writes `"replace":"0"`, without a space.
- A code review of Tasks 1 to 5 found four bugs, fixed in one commit with a test each:
  - The shell passed every command it did not run to the open editor, so Ctrl+V, Ctrl+X, Ctrl+Z and Ctrl+A changed the text with the keyboard elsewhere. It now passes only `actions.find` and `editor.action.startFindReplaceAction`, whose keys have `editorIsOpen`.
  - `start_find` made a new find model each time, so Ctrl+F with the widget open put Find in Selection back on its first lines. As VS Code (`if (!this._model)`), an open widget keeps its model.
  - Changing the line endings moved Find in Selection by one character per line above it. A change without edits now leaves the scopes alone.
  - With `editor.find.findOnType` off, every find command wrote the state's search string into the input, so Shift+Enter or a toggle threw away what was typed. As VS Code, the inputs are set only when their string in the state changed.
- Three findings of the review were kept as they are, because VS Code 1.150.0 does the same: Enter and F3 start find again when the selection does not move (`matchFindAction`), Find with Selection keeps `\r\n` in a multi-line search string (`getSelectionSearchString`), and Find Next with whole word searches a slice of the line from the cursor (`TextModel.findNextMatch`).

## Self-review (2026-12-18)

1. **Spec coverage.** "In-file find and replace": Tasks 3 and 5. "Regex": Task 1 with `regress`, tested in `search.rs`, `replace.rs` and the corpus. "Case, whole word": Tasks 1 and 3, and the toggles in Task 5. "In selection": Task 3 (`toggle_find_in_selection`, scopes that follow edits) and Alt+L in Task 5. "Matches VS Code on a test corpus": Task 4. P08 left #5400 to this phase: Task 3 (`select_highlights`) and Task 5 (Ctrl+Shift+L). P06 left the chunk search tests to this phase: Task 1. The benchmark re-run: Task 6.
2. **Placeholders.** Only the `<…>` values in Task 6 Step 3, which are measured in Step 2.
3. **Names.** The code blocks were generated from the five task commits that were built and tested, and applying them to `main` gave the same code, so the names in them match. The Interfaces blocks were checked against them.
4. **Order.** Task 2 comes before Task 3 because `EditorOptions` gets its `find` field there, which the settings test needs. Task 4 needs Task 3's commands, and Task 5 needs all of them.
