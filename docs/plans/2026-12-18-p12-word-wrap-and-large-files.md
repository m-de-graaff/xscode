# P12 Word Wrap and Large Files Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Long lines wrap as in VS Code (`editor.wordWrap`, `wordWrapColumn`, `wrappingIndent`, Alt+Z), cursors move through wrapped rows as in VS Code, and a 100 MB file opens, scrolls and searches without stalling.

**Architecture:** The `editor` crate gets two ports of VS Code: `wrap.rs` finds where a line breaks (`monospaceLineBreaksComputer.ts`), and `view_lines.rs` keeps the rows of all lines and maps places in the text to places in the rows (`viewModelLines.ts`, `modelLineProjectionData.ts`). Up, Down, Page Up, Page Down, Home and End move in rows; everything else still works on the text. In `ui`, the editor view draws, selects and hit-tests rows instead of lines, and computes the wrapping column from its width as VS Code's `computeLayout` does. For large files, `TextBuffer::lines_from` reads lines in a row by scanning the rope once, which makes find about seven times faster on 100 MB, and in a text over 50 M characters a change of the search waits 240 ms, as VS Code's `RESEARCH_DELAY`.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer`, `editor`, `settings` and `ui` crates. No new dependency, unless the measurement in Task 7 adopts `mimalloc`.

**Design source:** `docs/design/XSCode design document.md`: P12 row ("Word wrap; lazy work for huge files" / "A 100 MB file opens without stalling"), Features ("word wrap"), the M1 goal ("Done when it opens a 100 MB file without stalling"), and Tech stack ("Allocator": decide on `mimalloc` once the editor holds real files, P12).

## Decisions made while planning

From the design document, VS Code's source and measurements on a 100 MB file. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **How lines break** | VS Code's `createLineBreaks` from `monospaceLineBreaksComputer.ts`, with its default break characters, Kinsoku Shori for Chinese, Japanese and Korean, and `wrappingIndent`. The DOM measuring of `editor.wrappingStrategy: "advanced"` is not ported. Offsets count characters; VS Code counts UTF-16 units, and a character outside the BMP is two columns wide in both and never breaks inside. |
| Where lines wrap | `editor.wordWrap` `off`, `on`, `wordWrapColumn` and `bounded`, with VS Code's formula: `(text width − 14 − 2) / width of n`, without the word wrap indicator (off by default in VS Code). Full-width characters count as wide as `ｍ` is, measured with the fallback fonts, over the width of `n`. |
| Large files | Lines do not wrap in a text over 20 MB or 300 000 lines, as VS Code (`isTooLargeForTokenization` picks the identity lines). |
| Wrapping again | All lines when the width or a setting changes; only the changed lines after an edit. VS Code reuses the earlier breaks on a resize; that path is not ported. The line at the top of the view stays there. |
| Moving in rows | Up, Down, Page Up and Page Down go by rows and keep the visible column, as `MoveOperations.up` and `down`. Home and End go to the start and end of the row first, as `_moveToLineStart` and `_moveToLineEnd`. Left, Right, words, typing and Insert Cursor Above and Below (`useLogicalLine`) go by the text, as in VS Code. |
| A cursor at a break | Shows at the start of the next row, unless End, Up, Down or a click put it at the end of the row before. VS Code keeps a view position per cursor for this; here each cursor has a flag. |
| Rectangle selection | Stays by lines and the visible columns of whole lines, also in wrapped lines. VS Code's column select goes by rows. |
| Alt+Z | `editor.action.toggleWordWrap`, as VS Code: on when the setting is off, off otherwise, and back to the setting the second time. It belongs to the editor; VS Code keeps it per file until the file closes, which is the same while there is one editor per file. |
| Drawing | Line numbers on the first row of a line only. The current line is all rows of the cursor's line when wrapping at the view, and only the cursor's row otherwise, as VS Code. Wrapping at the view leaves nothing to scroll sideways (`_computeContentWidth`). |
| Find in large files | `TextBuffer::lines_from` reads lines in a row; searching line by line used `TextBuffer::line` for each line, which looks every line up from the root of the rope. A search without matches over 100 MB went from about 2 s to 0.28 s. In a text over 50 M characters, a change of the search waits 240 ms (`isTooLargeForSyncing`, `RESEARCH_DELAY`), so typing in the find input searches once; VS Code counts UTF-16 units there. A find command runs the waiting search first. |
| Opening a large file | Unchanged: loading has run in the background since P09, and the 100 MB file shows in about 0.8 s. |
| `mimalloc` | Measured in Task 7 with the 100 MB file and the usual file, and adopted only if it wins. |
| Settings | `editor.wordWrap` (also `true` and `false`, which VS Code migrates), `editor.wordWrapColumn` (at least 1, default 80) and `editor.wrappingIndent` (default `same`). Not as settings: the break characters (VS Code's defaults), `editor.wrappingStrategy`, `editor.wordBreak` and `editor.wordWrapOverride1`/`2`. The code has `keep_all` and `two_cells` for the ported tests. |

## VS Code tests not ported

- `monospaceLineBreaksComputer.test.ts`: the tests with injected text and `wrapOnEscapedLineFeeds`, and the halves of the "incremental" tests that start from earlier breaks. The direct halves are ported.
- `cursor.test.ts`: #140195, which needs injected text.
- `modelLineProjection.test.ts` and `viewModelImpl.test.ts`: they test VS Code's view model through its own API (`getViewLineCount`, `getViewLinesData`, decorations). The same rows are tested through `Editor` in `word_wrap.rs`.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `buffer`, `editor` and `settings` stay UI-free and build on Linux.
- The UI thread never waits for a file.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- A step that adds tests to a file which already has some, at its bottom, gives the test hunks alone; the code step then gives the rest of the file's change.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs, results and the 100 MB file stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- The user allowed opening and merging the PR once CI passes (2026-12-18).

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `63e0182`. |
| `crates/buffer` | `TextBuffer::line` copies one line; `lines_at` of `ropey` is not used. `ropey` breaks lines at `\n`, `\r` and `\r\n` only (`cr_lines` without `unicode_lines`). |
| `crates/editor` | One row per line everywhere. `Editor::push` and `after_undo` are where the text changes; `find_text_changed` follows edits. `motion.rs` has `vertical` for Up and Down by lines. `search.rs` reads each line with `TextBuffer::line`. |
| `crates/ui` | `editor_view.rs` draws `visible_lines` of the text, and `editor_mouse.rs` hit-tests lines. `EditorFont` measures `n` and the digits. |
| The 100 MB file | `D:\bench\large\100mb.rs`: the repo's Rust files repeated, 100 214 496 bytes in 2 852 334 lines. `D:\bench\p12.json` has the scenarios `xscode-app` and `xscode-100mb`. |
| Code in this plan | Built and tested on a branch from `main` (700 tests pass, clippy is clean), then split into the six task commits that the code blocks were generated from; the last of them has the same tree as the tested code. That each task's tests fail first and pass with its code is checked when the plan is executed. Tried in the app: wrapping at the view with `wrappingIndent` `indent` on a file of long lines, from a screenshot; the 100 MB file opened in 0.81–0.99 s and idled at 178 MiB. Not tried: input methods in wrapped rows, the tests on Linux. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/buffer/src/text_buffer.rs` | Modify | `lines_from`: the lines from one on, by scanning the rope once |
| `crates/editor/src/search.rs` | Modify | Search line by line with `lines_from` |
| `crates/editor/examples/large_file_ops.rs` | Create | Times editor commands on a large file |
| `crates/editor/src/find.rs`, `crates/ui/src/find_widget.rs` | Modify | The search that waits in a very large text |
| `crates/editor/src/wrap.rs` | Create | Where a line breaks |
| `crates/editor/src/view_lines.rs` | Create | The rows of all lines, and places in the text and in the rows |
| `crates/editor/src/editor.rs`, `cursor.rs`, `motion.rs`, `edit.rs`, `options.rs`, `lib.rs` | Modify | Rows in the editor, moves in rows, `WordWrap`, Alt+Z |
| `crates/settings/src/values.rs`, `default_keybindings.json`, `crates/ui/src/commands.rs`, `shell.rs` | Modify | The settings and Alt+Z |
| `crates/ui/src/editor_view.rs`, `editor_mouse.rs`, `editor_font.rs` | Modify | Draw and hit-test rows; the width of full-width characters |
| `crates/buffer/tests/lines.rs`, `crates/editor/tests/line_breaks.rs`, `word_wrap.rs`, `find.rs` | Create / modify | Tests |
| `README.md`, `docs/design/XSCode design document.md` | Modify | Results and decisions |

---

### Task 1: Read many lines in a row

**Files:**
- Modify: `crates/buffer/src/text_buffer.rs`, `crates/editor/src/search.rs`
- Create: `crates/editor/examples/large_file_ops.rs`
- Test: `crates/buffer/tests/lines.rs` (new)

**Interfaces:**
- Consumes: `TextBuffer` as it is on `main`.
- Produces: `TextBuffer::lines_from(&self, line: usize) -> impl Iterator<Item = Cow<'_, str>>`: the lines from `line` (from 1) to the end, without their line breaks; panics when there is no such line.

- [ ] **Step 1: Write the failing tests**

`crates/buffer/tests/lines.rs` (new):

```rust
//! `TextBuffer::lines_from` gives the same lines as `TextBuffer::line`, also where a line or a
//! `\r\n` spans two pieces of the rope.

use buffer::{Eol, TextBuffer};

fn assert_same_lines(text: &str) {
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let count = buffer.line_count();
    for first in [1, 2, count / 2, count.saturating_sub(1), count] {
        if first == 0 || first > count {
            continue;
        }
        let expected: Vec<String> = (first..=count).map(|n| buffer.line(n).into()).collect();
        let actual: Vec<String> = buffer.lines_from(first).map(String::from).collect();
        assert_eq!(actual, expected, "from line {first}");
    }
}

#[test]
fn short_texts() {
    for text in [
        "",
        "a",
        "\n",
        "a\n",
        "a\nb",
        "\r\n",
        "a\r\nb\r\n",
        "a\rb\rc",
        "\r",
        "\r\r\n\n",
        "é\n漢\n😀",
    ] {
        assert_same_lines(text);
    }
}

#[test]
fn only_cr_and_lf_break_lines() {
    let text = "a\u{2028}b\u{85}c\u{b}d\u{c}e";
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let lines: Vec<String> = buffer.lines_from(1).map(String::from).collect();
    assert_eq!(lines, [text]);
}

#[test]
fn lines_across_the_pieces_of_the_rope() {
    // Lines of every length up to past the size of a piece, with every kind of line break.
    let mut text = String::new();
    for n in 0..3_000 {
        text.push_str(&"x".repeat(n % 1_500));
        text.push_str(["\n", "\r\n", "\r"][n % 3]);
    }
    assert_same_lines(&text);
    text.push_str("end");
    assert_same_lines(&text);
}

#[test]
fn crlf_split_by_a_piece_boundary() {
    // Shift the text one byte at a time, so that some `\r\n` falls on the edge of a piece.
    for shift in 0..64 {
        let mut text = "y".repeat(shift);
        for _ in 0..400 {
            text.push_str(&"z".repeat(37));
            text.push_str("\r\n");
        }
        assert_same_lines(&text);
    }
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p buffer --test lines`
Expect: a build error, `no method named lines_from found for struct TextBuffer`.

- [ ] **Step 3: Implement**

`crates/buffer/src/text_buffer.rs`:

```diff
diff --git a/crates/buffer/src/text_buffer.rs b/crates/buffer/src/text_buffer.rs
index 99a2a7a..714a1b5 100644
--- a/crates/buffer/src/text_buffer.rs
+++ b/crates/buffer/src/text_buffer.rs
@@ -134,6 +134,26 @@ impl TextBuffer {
         self.rope.slice(start..start + self.line_len(line)).into()
     }
 
+    /// The lines from `line` on, in order and without their line breaks. Much faster than
+    /// [`TextBuffer::line`] for each of many lines in a row.
+    ///
+    /// # Panics
+    /// When there is no such line. Lines start at 1.
+    pub fn lines_from(&self, line: usize) -> impl Iterator<Item = Cow<'_, str>> {
+        assert!(line >= 1 && line <= self.line_count(), "no line {line}");
+        let (chunks, byte, _, _) = self.rope.chunks_at_line_break(line - 1);
+        // `chunks_at_line_break` starts at the chunk that holds the line start.
+        let first = self.rope.line_to_byte(line - 1) - byte;
+        Lines {
+            chunks,
+            current: "",
+            skip: first,
+            pending: None,
+            after_cr: false,
+            done: false,
+        }
+    }
+
     /// The first `max_chars` chars of a line without its line break, or the whole line when it is
     /// shorter. For a very long line this copies only what is asked for.
     ///
@@ -239,5 +259,77 @@ impl TextBuffer {
     }
 }
 
+/// The lines of a rope from one on, found by scanning its chunks once.
+struct Lines<'a> {
+    chunks: ropey::iter::Chunks<'a>,
+    /// What is left of the chunk being scanned.
+    current: &'a str,
+    /// Bytes of the first chunk before the first line.
+    skip: usize,
+    /// The start of a line that began in an earlier chunk.
+    pending: Option<String>,
+    /// The last chunk ended in `\r`: a `\n` at the start of the next one belongs to it.
+    after_cr: bool,
+    done: bool,
+}
+
+impl<'a> Iterator for Lines<'a> {
+    type Item = Cow<'a, str>;
+
+    fn next(&mut self) -> Option<Cow<'a, str>> {
+        if self.done {
+            return None;
+        }
+        loop {
+            if self.current.is_empty() {
+                match self.chunks.next() {
+                    Some(chunk) => {
+                        let skip = std::mem::take(&mut self.skip);
+                        self.current = &chunk[skip..];
+                        if self.after_cr {
+                            self.after_cr = false;
+                            if let Some(rest) = self.current.strip_prefix('\n') {
+                                self.current = rest;
+                            }
+                        }
+                        continue;
+                    }
+                    None => {
+                        self.done = true;
+                        return Some(self.pending.take().map_or(Cow::Borrowed(""), Cow::Owned));
+                    }
+                }
+            }
+            let text = self.current;
+            match text.find(['\n', '\r']) {
+                Some(at) => {
+                    let line = &text[..at];
+                    let is_cr = text.as_bytes()[at] == b'\r';
+                    let mut rest = &text[at + 1..];
+                    if is_cr {
+                        if let Some(after) = rest.strip_prefix('\n') {
+                            rest = after;
+                        } else if rest.is_empty() {
+                            self.after_cr = true;
+                        }
+                    }
+                    self.current = rest;
+                    return Some(match self.pending.take() {
+                        Some(mut start) => {
+                            start.push_str(line);
+                            Cow::Owned(start)
+                        }
+                        None => Cow::Borrowed(line),
+                    });
+                }
+                None => {
+                    self.pending.get_or_insert_with(String::new).push_str(text);
+                    self.current = "";
+                }
+            }
+        }
+    }
+}
+
 #[cfg(test)]
 mod piece_tree_tests;
```

`crates/editor/examples/large_file_ops.rs` (new):

```rust
//! Times editor commands on a large file: `cargo run --release -p editor --example large_file_ops -- <file>`.

use std::time::Instant;

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindChange, Motion};

fn time<R>(name: &str, f: impl FnOnce() -> R) -> R {
    let start = Instant::now();
    let r = f();
    println!(
        "{name:<32} {:>8.1} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    r
}

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let text = std::fs::read_to_string(path).expect("text");
    let buffer = time("TextBuffer::exact", || TextBuffer::exact(&text, Eol::Lf));
    let mut editor = time("Editor::new", || {
        Editor::new(buffer, EditorOptions::default())
    });
    time("type at start", || editor.type_text("x"));
    time("type again", || editor.type_text("y"));
    time("ctrl+end", || editor.move_cursors(Motion::Bottom, false));
    time("type at end", || editor.type_text("z"));
    time("undo", || editor.undo());
    time("redo", || editor.redo());
    time("select all", || editor.select_all());
    time("copy all", || editor.copy());
    editor.set_selections(&[Selection::cursor(Position::new(1, 1))]);
    time("find start", || editor.start_find_action());
    time("find 'zz_no_match'", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_no_match".into()),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find 'fn'", || {
        editor.change_find(
            FindChange {
                search_string: Some("fn".into()),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find 'zz_no_match' match case", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_no_match".into()),
                match_case: Some(true),
                ..FindChange::default()
            },
            true,
        )
    });
    time("find regex 'zz_\\w+'", || {
        editor.change_find(
            FindChange {
                search_string: Some("zz_\\w+".into()),
                is_regex: Some(true),
                ..FindChange::default()
            },
            true,
        )
    });
    time("type with find open", || editor.type_text("q"));
    time("refresh find", || editor.refresh_find());
}
```

`crates/editor/src/search.rs`:

```diff
diff --git a/crates/editor/src/search.rs b/crates/editor/src/search.rs
index 971636b..a43f3c2 100644
--- a/crates/editor/src/search.rs
+++ b/crates/editor/src/search.rs
@@ -317,11 +317,11 @@ fn matches_line_by_line(
     limit: usize,
 ) -> Vec<FindMatch> {
     let mut found = Vec::new();
-    for line in range.start.line..=range.end.line {
+    let lines = buffer.lines_from(range.start.line);
+    for (line, content) in (range.start.line..=range.end.line).zip(lines) {
         if found.len() >= limit {
             break;
         }
-        let content = buffer.line(line);
         let to = if line == range.end.line {
             byte_at(&content, range.end.column)
         } else {
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test -p buffer -p editor`
Expect: all pass, also the find corpus.

Then, with the 100 MB file: `cargo run --release -p editor --example large_file_ops -- D:\bench\large\100mb.rs`
Expect: `find 'zz_no_match'` and the other searches without matches well under 0.5 s (about 2 s on `main`).

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/buffer crates/editor
git commit -m "perf(buffer): read many lines in a row by scanning the rope once"
```

---

### Task 2: Wait before searching a very large text again

**Files:**
- Modify: `crates/editor/src/find.rs`, `crates/editor/src/editor.rs`, `crates/editor/src/lib.rs`, `crates/ui/src/find_widget.rs`
- Test: the tests at the bottom of `crates/editor/src/find.rs` (new): they set the limit of 50 M characters to 7 instead of building a text that large.

**Interfaces:**
- Consumes: `Editor::change_find`, `Editor::find_next` and `Editor::refresh_find` from P11.
- Produces: `editor::RESEARCH_DELAY: Duration` (240 ms), `Editor::find_search_pending(&self) -> bool`, `Editor::run_pending_find(&mut self)`, and the field `Editor::large_text: usize` (crate-private, 50 × 1024 × 1024). Find commands run the waiting search first.

- [ ] **Step 1: Write the failing tests**

`crates/editor/src/find.rs`:

```diff
diff --git a/crates/editor/src/find.rs b/crates/editor/src/find.rs
index 597d20d..bf497c7 100644
--- a/crates/editor/src/find.rs
+++ b/crates/editor/src/find.rs
@@ -1141,3 +1187,62 @@ fn offset_after_edits(offset: usize, edits: &[AppliedEdit], after_insert: bool)
     }
     offset.saturating_add_signed(delta)
 }
+
+#[cfg(test)]
+mod tests {
+    use buffer::{Eol, Selection, TextBuffer};
+
+    use super::*;
+    use crate::EditorOptions;
+
+    fn editor(text: &str, large_text: usize) -> Editor {
+        let buffer = TextBuffer::new(text, Eol::Lf);
+        let mut editor = Editor::new(buffer, EditorOptions::default());
+        editor.large_text = large_text;
+        editor.start_find_action();
+        editor
+    }
+
+    fn search_for(editor: &mut Editor, search: &str) {
+        let change = FindChange {
+            search_string: Some(search.into()),
+            ..FindChange::default()
+        };
+        editor.change_find(change, false);
+    }
+
+    fn matches(editor: &mut Editor) -> Vec<Range> {
+        editor.refresh_find();
+        editor
+            .find_highlights()
+            .map(|h| h.matches)
+            .unwrap_or_default()
+    }
+
+    #[test]
+    fn in_a_very_large_text_a_new_search_waits_until_asked_for() {
+        // 8 characters, over a limit of 7. No word at the cursor to search for.
+        let mut editor = editor(" xxx\nab\n", 7);
+        search_for(&mut editor, "a");
+        assert!(editor.find_search_pending());
+        assert!(matches(&mut editor).is_empty());
+        editor.run_pending_find();
+        assert!(!editor.find_search_pending());
+        assert_eq!(matches(&mut editor), [Range::new(2, 1, 2, 2)]);
+        // A find command searches first.
+        search_for(&mut editor, "b");
+        assert!(editor.find_search_pending());
+        assert!(editor.find_next());
+        assert!(!editor.find_search_pending());
+        let found = Selection::new(Position::new(2, 2), Position::new(2, 3));
+        assert_eq!(editor.primary(), found);
+    }
+
+    #[test]
+    fn in_a_smaller_text_a_new_search_is_at_once() {
+        let mut editor = editor(" xxx\nab\n", 8);
+        search_for(&mut editor, "a");
+        assert!(!editor.find_search_pending());
+        assert_eq!(matches(&mut editor), [Range::new(2, 1, 2, 2)]);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --lib find::tests`
Expect: a build error: `Editor` has no field `large_text` and no method `find_search_pending` yet.

- [ ] **Step 3: Implement**

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index 0e08f6a..38c7b33 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -39,6 +39,8 @@ pub struct Editor {
     pub(crate) find_model: Option<FindModel>,
     /// Find is changing the text or the cursors itself.
     pub(crate) find_quiet: bool,
+    /// Over this many characters, a change of the search waits. Smaller in tests.
+    pub(crate) large_text: usize,
 }
 
 impl Editor {
@@ -57,6 +59,7 @@ impl Editor {
             find: FindState::default(),
             find_model: None,
             find_quiet: false,
+            large_text: crate::find::LARGE_TEXT,
         }
     }
 
```

`crates/editor/src/find.rs`:

```diff
diff --git a/crates/editor/src/find.rs b/crates/editor/src/find.rs
index 597d20d..bf497c7 100644
--- a/crates/editor/src/find.rs
+++ b/crates/editor/src/find.rs
@@ -15,6 +15,11 @@ use crate::{Editor, ReplacePattern};
 
 /// `MATCHES_LIMIT`: more matches than this are not highlighted or counted.
 pub const MATCHES_LIMIT: usize = 19_999;
+/// `_MODEL_SYNC_LIMIT` in VS Code's `textModel.ts`: in a text with more characters, a change of
+/// the search waits [`RESEARCH_DELAY`] before it searches.
+pub(crate) const LARGE_TEXT: usize = 50 * 1024 * 1024;
+/// `RESEARCH_DELAY` in VS Code's `findModel.ts`.
+pub const RESEARCH_DELAY: std::time::Duration = std::time::Duration::from_millis(240);
 
 /// A selection this long or longer does not become the search string.
 const SEARCH_STRING_MAX_LENGTH: usize = 524_288;
@@ -170,6 +175,15 @@ pub(crate) struct FindModel {
     start: Position,
     /// The text version the matches belong to.
     version: u64,
+    /// A search that waits for [`RESEARCH_DELAY`], in a very large text.
+    pending: Option<PendingSearch>,
+}
+
+/// The arguments of `research`, for later.
+#[derive(Debug, Clone)]
+struct PendingSearch {
+    move_cursor: bool,
+    scope: Option<Option<Vec<Range>>>,
 }
 
 /// What to draw for find, from [`Editor::find_highlights`].
@@ -261,10 +275,41 @@ impl Editor {
             || changed.search_scope
         {
             let scope = changed.search_scope.then(|| self.find.search_scope.clone());
+            if self.buffer().len_chars() > self.large_text {
+                if let Some(model) = &mut self.find_model {
+                    model.pending = Some(PendingSearch { move_cursor, scope });
+                }
+            } else {
+                self.research(move_cursor, scope);
+            }
+        }
+    }
+
+    /// Whether a search waits: the view runs it with [`Editor::run_pending_find`] after
+    /// [`RESEARCH_DELAY`] without another change.
+    pub fn find_search_pending(&self) -> bool {
+        self.find_model
+            .as_ref()
+            .is_some_and(|model| model.pending.is_some())
+    }
+
+    /// Runs the search that waits, if one does.
+    pub fn run_pending_find(&mut self) {
+        let pending = self
+            .find_model
+            .as_mut()
+            .and_then(|model| model.pending.take());
+        if let Some(PendingSearch { move_cursor, scope }) = pending {
             self.research(move_cursor, scope);
         }
     }
 
+    /// Before a find command: the search that waits, and the matches of the current text.
+    fn find_now(&mut self) {
+        self.run_pending_find();
+        self.refresh_find();
+    }
+
     /// `CommonFindController.start`: opens the find widget, with the search string from the
     /// selection when `start` says so, and searches.
     pub fn start_find(&mut self, start: FindStart, change: FindChange) {
@@ -329,6 +374,7 @@ impl Editor {
             scopes: None,
             start,
             version: self.version(),
+            pending: None,
         });
         self.research(false, Some(scope));
     }
@@ -493,7 +539,7 @@ impl Editor {
         if self.find_model.is_none() {
             return false;
         }
-        self.refresh_find();
+        self.find_now();
         let after = self.primary().range().end;
         self.move_to_next_match(after);
         true
@@ -504,7 +550,7 @@ impl Editor {
         if self.find_model.is_none() {
             return false;
         }
-        self.refresh_find();
+        self.find_now();
         let before = self.primary().range().start;
         self.move_to_prev_match(before);
         true
@@ -527,7 +573,7 @@ impl Editor {
         if self.find_model.is_none() {
             return false;
         }
-        self.refresh_find();
+        self.find_now();
         if self.find.matches_count == 0 {
             return true;
         }
@@ -557,7 +603,7 @@ impl Editor {
             return false;
         };
         let scopes = model.scopes.clone();
-        self.refresh_find();
+        self.find_now();
         if self.find.matches_count == 0 {
             return true;
         }
@@ -588,7 +634,7 @@ impl Editor {
             return false;
         };
         let scopes = model.scopes.clone();
-        self.refresh_find();
+        self.find_now();
         if self.find.matches_count == 0 {
             return true;
         }
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 01b552f..63ee4e3 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -30,7 +30,7 @@ pub use display::{MAX_LINE_CHARS, display_columns, display_offset, display_text}
 pub use editor::Editor;
 pub use find::{
     FindArgs, FindChange, FindFocus, FindHighlights, FindStart, FindState, FindToggle,
-    MATCHES_LIMIT, Seed,
+    MATCHES_LIMIT, RESEARCH_DELAY, Seed,
 };
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
```

`crates/ui/src/find_widget.rs`:

```diff
diff --git a/crates/ui/src/find_widget.rs b/crates/ui/src/find_widget.rs
index a468d5d..77c25a2 100644
--- a/crates/ui/src/find_widget.rs
+++ b/crates/ui/src/find_widget.rs
@@ -2,10 +2,10 @@
 //! VS Code 1.150.0's `src/vs/editor/contrib/find/browser/findWidget.ts`, `findWidget.css` and
 //! `findController.ts`; the work itself is `editor::find`.
 
-use editor::{FindArgs, FindFocus, FindToggle, MATCHES_LIMIT};
+use editor::{FindArgs, FindFocus, FindToggle, MATCHES_LIMIT, RESEARCH_DELAY};
 use gpui::{
     AnyElement, ClickEvent, Context, Entity, Focusable, KeyDownEvent, MouseButton, SharedString,
-    Subscription, Window, div, prelude::*, px, rgb, rgba, svg,
+    Subscription, Task, Window, div, prelude::*, px, rgb, rgba, svg,
 };
 use settings::Value;
 
@@ -90,6 +90,8 @@ pub struct FindFields {
     /// in VS Code, a field is set again only when its string in the state changed: with
     /// `editor.find.findOnType` off, what is typed stays until Enter searches for it.
     shown: (String, String),
+    /// Runs the search that waits in a very large text.
+    waiting: Option<Task<()>>,
     _subscriptions: [Subscription; 2],
 }
 
@@ -134,6 +136,7 @@ impl FindFields {
             find,
             replace,
             shown: (String::new(), String::new()),
+            waiting: None,
             _subscriptions: subscriptions,
         }
     }
@@ -261,6 +264,7 @@ impl EditorView {
     /// After a find command: the inputs show the find state, the keyboard goes where the
     /// command says, and the match comes into view.
     fn after_find(&mut self, focus: FindFocus, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_later(cx);
         let state = self.editor.find_state();
         let (search, replace) = (state.search_string.clone(), state.replace_string.clone());
         let FindFields {
@@ -311,9 +315,25 @@ impl EditorView {
     ) {
         self.find_selections = Some(self.editor.selections());
         self.editor.change_find(change, move_cursor);
+        self.search_later(cx);
         self.reveal_find(cx);
     }
 
+    /// In a very large text a new search waits, as in VS Code: it runs after `RESEARCH_DELAY`
+    /// without another change. A newer search replaces the waiting one.
+    fn search_later(&mut self, cx: &mut Context<Self>) {
+        if !self.editor.find_search_pending() {
+            return;
+        }
+        self.find_fields.waiting = Some(cx.spawn(async move |view, cx| {
+            cx.background_executor().timer(RESEARCH_DELAY).await;
+            let _ = view.update(cx, |view, cx| {
+                view.editor.run_pending_find();
+                view.reveal_find(cx);
+            });
+        }));
+    }
+
     fn find_input_focused(&mut self, cx: &mut Context<Self>) {
         self.find_selections = Some(self.editor.selections());
         self.editor.find_input_focused();
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test -p editor; cargo test -p ui`
Expect: all pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/ui
git commit -m "perf(editor): wait before searching a very large text again, as VS Code"
```

---

### Task 3: Where long lines break

**Files:**
- Create: `crates/editor/src/wrap.rs`
- Modify: `crates/editor/src/lib.rs`
- Test: `crates/editor/tests/line_breaks.rs` (new)

**Interfaces:**
- Consumes: `columns::is_full_width` (VS Code's `isFullWidthCharacter`), in `editor` since P08.
- Produces:
  - `WrappingIndent { None, Same (default), Indent, DeepIndent }`
  - `WrapOptions { column: usize, tab_size: usize, full_width_columns: f64, two_cells: bool, indent: WrappingIndent, keep_all: bool, break_before: String, break_after: String }`, `WrapOptions::new(column: usize) -> WrapOptions` with VS Code's defaults
  - `LineBreaks { offsets: Vec<usize>, visible_columns: Vec<f64>, indent: usize }`: where each row ends, in characters; the last is the length of the line
  - `line_breaks(line: &str, options: &WrapOptions) -> Option<LineBreaks>`: `None` when the line fits
  - `BREAK_BEFORE`, `BREAK_AFTER`: VS Code's default break characters

- [ ] **Step 1: Write the failing tests**

`crates/editor/tests/line_breaks.rs` (new):

```rust
//! Ported from VS Code 1.150.0,
//! `src/vs/editor/test/common/viewModel/monospaceLineBreaksComputer.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation). Not ported: the tests of injected text and of `wrapOnEscapedLineFeeds`,
//! and the halves of "incremental" tests that start from earlier breaks, which only VS Code's
//! faster path for a resize needs. `|` marks where a row ends.

use editor::{BREAK_AFTER, BREAK_BEFORE, LineBreaks, WrapOptions, WrappingIndent, line_breaks};

struct Factory {
    before: &'static str,
    after: &'static str,
}

const DEFAULT: Factory = Factory {
    before: BREAK_BEFORE,
    after: BREAK_AFTER,
};

fn factory(before: &'static str, after: &'static str) -> Factory {
    Factory { before, after }
}

#[allow(clippy::too_many_arguments)]
fn breaks(
    factory: &Factory,
    tab_size: usize,
    column: isize,
    full_width_columns: f64,
    indent: WrappingIndent,
    keep_all: bool,
    two_cells: bool,
    text: &str,
) -> Option<LineBreaks> {
    // VS Code's -1 is "no wrapping".
    let column = usize::try_from(column).ok()?;
    let options = WrapOptions {
        column,
        tab_size,
        full_width_columns,
        two_cells,
        indent,
        keep_all,
        break_before: factory.before.into(),
        break_after: factory.after.into(),
    };
    line_breaks(text, &options)
}

fn annotated(text: &str, breaks: Option<&LineBreaks>) -> String {
    let Some(breaks) = breaks else {
        return text.to_owned();
    };
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i > 0 && breaks.offsets[..breaks.offsets.len() - 1].contains(&i) {
            out.push('|');
        }
        out.push(c);
    }
    out
}

fn plain(annotated: &str) -> String {
    annotated.replace('|', "")
}

#[track_caller]
fn assert_breaks(
    factory: &Factory,
    tab_size: usize,
    column: isize,
    expected: &str,
    indent: WrappingIndent,
    keep_all: bool,
) -> Option<LineBreaks> {
    let text = plain(expected);
    let found = breaks(
        factory, tab_size, column, 2.0, indent, keep_all, false, &text,
    );
    assert_eq!(annotated(&text, found.as_ref()), expected);
    found
}

#[track_caller]
fn assert_simple(factory: &Factory, column: isize, expected: &str) {
    assert_breaks(factory, 4, column, expected, WrappingIndent::None, false);
}

/// The direct halves of `assertIncrementalLineBreaks`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
fn assert_both(
    factory: &Factory,
    text: &str,
    tab_size: usize,
    column_1: isize,
    expected_1: &str,
    column_2: isize,
    expected_2: &str,
    indent: WrappingIndent,
    full_width_columns: f64,
    two_cells: bool,
) {
    assert_eq!(plain(expected_1), text);
    assert_eq!(plain(expected_2), text);
    for (column, expected) in [(column_1, expected_1), (column_2, expected_2)] {
        let found = breaks(
            factory,
            tab_size,
            column,
            full_width_columns,
            indent,
            false,
            two_cells,
            text,
        );
        assert_eq!(annotated(text, found.as_ref()), expected, "column {column}");
    }
}

#[test]
fn monospace_line_breaks_computer() {
    let factory = factory("(", "\t).");
    // Empty string
    assert_simple(&factory, 5, "");
    // No wrapping if not necessary
    assert_simple(&factory, 5, "aaa");
    assert_simple(&factory, 5, "aaaaa");
    assert_simple(&factory, -1, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    // Acts like hard wrapping if no char found
    assert_simple(&factory, 5, "aaaaa|a");
    // Honors wrapping character
    assert_simple(&factory, 5, "aaaaa|.");
    assert_simple(&factory, 5, "aaaaa|a.|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a..|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a...|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a....|aaa.|aa");
    // Honors tabs when computing wrapping position
    assert_simple(&factory, 5, "\t");
    assert_simple(&factory, 5, "\t|aaa");
    assert_simple(&factory, 5, "\t|a\t|aa");
    assert_simple(&factory, 5, "aa\ta");
    assert_simple(&factory, 5, "aa\t|aa");
    // Honors wrapping before characters (& gives it priority)
    assert_simple(&factory, 5, "aaa.|aa");
    assert_simple(&factory, 5, "aaa(.|aa");
    // Honors wrapping after characters (& gives it priority)
    assert_simple(&factory, 5, "aaa))|).aaa");
    assert_simple(&factory, 5, "aaa))|).|aaaa");
    assert_simple(&factory, 5, "aaa)|().|aaa");
    assert_simple(&factory, 5, "aaa|(().|aaa");
    assert_simple(&factory, 5, "aa.|(().|aaa");
    assert_simple(&factory, 5, "aa.|(.).|aaa");
}

#[test]
fn monospace_line_breaks_computer_incremental_1() {
    let none = WrappingIndent::None;
    let same = WrappingIndent::Same;
    assert_both(
        &DEFAULT,
        "just some text and more",
        4,
        10,
        "just some |text and |more",
        15,
        "just some text |and more",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "Cu scripserit suscipiantur eos, in affert pericula contentiones sed, cetero sanctus et pro. Ius vidit magna regione te, sit ei elaboraret liberavisse. Mundi verear eu mea, eam vero scriptorem in, vix in menandri assueverit. Natum definiebas cu vim. Vim doming vocibus efficiantur id. In indoctum deseruisse voluptatum vim, ad debitis verterem sed.",
        4,
        47,
        "Cu scripserit suscipiantur eos, in affert |pericula contentiones sed, cetero sanctus et |pro. Ius vidit magna regione te, sit ei |elaboraret liberavisse. Mundi verear eu mea, |eam vero scriptorem in, vix in menandri |assueverit. Natum definiebas cu vim. Vim |doming vocibus efficiantur id. In indoctum |deseruisse voluptatum vim, ad debitis verterem |sed.",
        142,
        "Cu scripserit suscipiantur eos, in affert pericula contentiones sed, cetero sanctus et pro. Ius vidit magna regione te, sit ei elaboraret |liberavisse. Mundi verear eu mea, eam vero scriptorem in, vix in menandri assueverit. Natum definiebas cu vim. Vim doming vocibus efficiantur |id. In indoctum deseruisse voluptatum vim, ad debitis verterem sed.",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "An his legere persecuti, oblique delicata efficiantur ex vix, vel at graecis officiis maluisset. Et per impedit voluptua, usu discere maiorum at. Ut assum ornatus temporibus vis, an sea melius pericula. Ea dicunt oblique phaedrum nam, eu duo movet nobis. His melius facilis eu, vim malorum temporibus ne. Nec no sale regione, meliore civibus placerat id eam. Mea alii fabulas definitionem te, agam volutpat ad vis, et per bonorum nonumes repudiandae.",
        4,
        57,
        "An his legere persecuti, oblique delicata efficiantur ex |vix, vel at graecis officiis maluisset. Et per impedit |voluptua, usu discere maiorum at. Ut assum ornatus |temporibus vis, an sea melius pericula. Ea dicunt |oblique phaedrum nam, eu duo movet nobis. His melius |facilis eu, vim malorum temporibus ne. Nec no sale |regione, meliore civibus placerat id eam. Mea alii |fabulas definitionem te, agam volutpat ad vis, et per |bonorum nonumes repudiandae.",
        58,
        "An his legere persecuti, oblique delicata efficiantur ex |vix, vel at graecis officiis maluisset. Et per impedit |voluptua, usu discere maiorum at. Ut assum ornatus |temporibus vis, an sea melius pericula. Ea dicunt oblique |phaedrum nam, eu duo movet nobis. His melius facilis eu, |vim malorum temporibus ne. Nec no sale regione, meliore |civibus placerat id eam. Mea alii fabulas definitionem |te, agam volutpat ad vis, et per bonorum nonumes |repudiandae.",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "\t\t\"owner\": \"vscode\",",
        4,
        14,
        "\t\t\"owner|\": |\"vscod|e\",",
        16,
        "\t\t\"owner\":| |\"vscode\"|,",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇&👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        4,
        51,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇&|👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        50,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇|&|👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "🐇👬&🌞🌖",
        4,
        5,
        "🐇👬&|🌞🌖",
        4,
        "🐇👬|&|🌞🌖",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "\t\tfunc('🌞🏇🍼🌞🏇🍼🐇&👬🌖🌞👬🌖🌞🏇🍼🐇👬', WrappingIndent.Same);",
        4,
        26,
        "\t\tfunc|('🌞🏇🍼🌞🏇🍼🐇&|👬🌖🌞👬🌖🌞🏇🍼🐇|👬', |WrappingIndent.|Same);",
        27,
        "\t\tfunc|('🌞🏇🍼🌞🏇🍼🐇&|👬🌖🌞👬🌖🌞🏇🍼🐇|👬', |WrappingIndent.|Same);",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "factory, \"xtxtfunc(x\"🌞🏇🍼🌞🏇🍼🐇&👬🌖🌞👬🌖🌞🏇🍼🐇👬x\"",
        4,
        16,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼|🐇&|👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        17,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼🐇|&👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        same,
        2.0,
        false,
    );
}

#[test]
fn issue_95686_loop_forever() {
    let text = "\t\t\t\t\t\t<tr dmx-class:table-danger=\"(alt <= 50)\" dmx-class:table-warning=\"(alt <= 200)\" dmx-class:table-primary=\"(alt <= 400)\" dmx-class:table-info=\"(alt <= 800)\" dmx-class:table-success=\"(alt >= 400)\">";
    let every_char: String = text.chars().map(String::from).collect::<Vec<_>>().join("|");
    assert_both(
        &DEFAULT,
        text,
        4,
        179,
        "\t\t\t\t\t\t<tr dmx-class:table-danger=\"(alt <= 50)\" dmx-class:table-warning=\"(alt <= 200)\" dmx-class:table-primary=\"(alt <= 400)\" dmx-class:table-info=\"(alt <= 800)\" |dmx-class:table-success=\"(alt >= 400)\">",
        1,
        &every_char,
        WrappingIndent::Same,
        2.0,
        false,
    );
}

#[test]
fn issue_110392_crash_on_resize() {
    for two_cells in [false, true] {
        assert_both(
            &DEFAULT,
            "你好 **hello** **hello** **hello-world** hey there!",
            4,
            15,
            "你好 **hello** |**hello** |**hello-world**| hey there!",
            1,
            "你|好| |*|*|h|e|l|l|o|*|*| |*|*|h|e|l|l|o|*|*| |*|*|h|e|l|l|o|-|w|o|r|l|d|*|*| |h|e|y| |t|h|e|r|e|!",
            WrappingIndent::Same,
            1.6605405405405405,
            two_cells,
        );
    }
}

#[test]
fn cjk_and_kinsoku_shori() {
    let factory = factory("(", "\t)");
    assert_simple(&factory, 5, "aa \u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "\u{3042} \u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "\u{3042}\u{3042}|\u{5b89}\u{5b89}");
    assert_simple(&factory, 5, "aa |\u{5b89})\u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "aa \u{3042}|\u{5b89}\u{3042})|\u{5b89}");
    assert_simple(&factory, 5, "aa |(\u{5b89}aa|\u{5b89}");
}

fn wrap_with(
    text: &str,
    column: isize,
    full_width_columns: f64,
    two_cells: bool,
) -> (String, Option<LineBreaks>) {
    let factory = factory("(", "\t)");
    let found = breaks(
        &factory,
        4,
        column,
        full_width_columns,
        WrappingIndent::None,
        false,
        two_cells,
        text,
    );
    (annotated(text, found.as_ref()), found)
}

#[test]
fn two_cell_full_width_character_width() {
    let text = "\u{3042}\u{3042}\u{3042}\u{3042}";
    assert_eq!(
        wrap_with(text, 5, 3.0, false).0,
        "\u{3042}|\u{3042}|\u{3042}|\u{3042}"
    );
    assert_eq!(
        wrap_with(text, 5, 3.0, true).0,
        "\u{3042}\u{3042}|\u{3042}\u{3042}"
    );
    assert_eq!(
        wrap_with(text, 5, 2.0, false).0,
        "\u{3042}\u{3042}|\u{3042}\u{3042}"
    );
}

#[test]
fn two_cell_width_determines_whether_continuation_indentation_fits() {
    let factory = factory("(", "\t)");
    let text = "    \u{3042}\u{3042}\u{3042}";
    let indent = |column, full_width_columns, two_cells| {
        breaks(
            &factory,
            4,
            column,
            full_width_columns,
            WrappingIndent::Same,
            false,
            two_cells,
            text,
        )
        .map(|found| found.indent)
    };
    assert_eq!(indent(6, 3.0, false), Some(0));
    assert_eq!(indent(6, 3.0, true), Some(4));
    assert_eq!(indent(5, 1.0, false), Some(4));
    assert_eq!(indent(5, 1.0, true), Some(0));
}

#[test]
fn two_cell_width_uses_shared_full_width_classification() {
    let ascii = "\u{ff21}".repeat(4);
    let vai = "\u{a500}".repeat(4);
    assert_eq!(
        wrap_with(&ascii, 5, 3.0, false).0,
        "\u{ff21}|\u{ff21}|\u{ff21}|\u{ff21}"
    );
    assert_eq!(
        wrap_with(&ascii, 5, 3.0, true).0,
        "\u{ff21}\u{ff21}|\u{ff21}\u{ff21}"
    );
    assert_eq!(
        wrap_with(&vai, 5, 3.0, false).0,
        "\u{a500}|\u{a500}|\u{a500}|\u{a500}"
    );
    assert_eq!(
        wrap_with(&vai, 5, 3.0, true).0,
        "\u{a500}\u{a500}|\u{a500}\u{a500}"
    );
}

#[test]
fn two_cell_width_preserves_natural_control_character_metrics() {
    for two_cells in [false, true] {
        assert_eq!(wrap_with("\u{1}\u{1}", 4, 3.0, two_cells).0, "\u{1}|\u{1}");
        let found = wrap_with("\u{1}\t", 3, 3.0, two_cells).1.unwrap();
        assert_eq!(found.visible_columns, [3.0, 4.0]);
    }
}

#[test]
fn two_cell_width_treats_combining_marks_independently() {
    for two_cells in [false, true] {
        assert_eq!(
            wrap_with("\u{3042}\u{301}aa", 4, 3.0, two_cells).0,
            "\u{3042}|\u{301}aa"
        );
    }
}

#[test]
fn two_cell_width_supports_incremental_line_breaks() {
    assert_both(
        &DEFAULT,
        "ああああああ",
        4,
        5,
        "ああ|ああ|ああ",
        7,
        "あああ|あああ",
        WrappingIndent::None,
        3.0,
        true,
    );
    assert_both(
        &DEFAULT,
        "    ああああ",
        4,
        8,
        "    ああ|ああ",
        10,
        "    あああ|あ",
        WrappingIndent::Same,
        3.0,
        true,
    );
}

#[test]
fn wrapping_indent_same() {
    let factory = factory("", "\t ");
    assert_breaks(
        &factory,
        4,
        38,
        " *123456789012345678901234567890123456|7890",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_16332_scroll_bar_overlaying_on_top_of_text() {
    let factory = factory("", "\t ");
    assert_breaks(
        &factory,
        4,
        24,
        "a/ very/long/line/of/tex|t/that/expands/beyon|d/your/typical/line/|of/code/",
        WrappingIndent::Indent,
        false,
    );
}

#[test]
fn issue_35162_wrapping_indent_not_consistently_working() {
    let factory = factory("", "\t ");
    let found = assert_breaks(
        &factory,
        4,
        24,
        "                t h i s |i s |a l |o n |g l |i n |e",
        WrappingIndent::Indent,
        false,
    );
    assert_eq!(found.unwrap().indent, 20);
}

#[test]
fn issue_75494_surrogate_pairs() {
    let factory = factory("\t", " ");
    assert_breaks(
        &factory,
        4,
        49,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼|🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼|🐇👬",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_75494_surrogate_pairs_overrun_1() {
    assert_breaks(&DEFAULT, 4, 4, "🐇👬|&|🌞🌖", WrappingIndent::Same, false);
}

#[test]
fn issue_75494_surrogate_pairs_overrun_2() {
    assert_breaks(
        &DEFAULT,
        4,
        17,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼🐇|&👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn wrapping_indent_deep_indent() {
    let factory = factory("", "\t ");
    let found = assert_breaks(
        &factory,
        4,
        26,
        "        W e A r e T e s t |i n g D e |e p I n d |e n t a t |i o n",
        WrappingIndent::DeepIndent,
        false,
    );
    assert_eq!(found.unwrap().indent, 16);
}

#[test]
fn issue_33366_word_wrap_around_punctuation() {
    assert_breaks(
        &DEFAULT,
        4,
        23,
        "this is a line of |text, text that sits |on a line",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_152773_bracket_followed_by_comma() {
    assert_breaks(
        &DEFAULT,
        4,
        24,
        "this is a line of |(text), text that sits |on a line",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_112382_control_characters() {
    assert_breaks(
        &DEFAULT,
        4,
        6,
        "\u{6}\u{6}\u{6}|\u{6}\u{6}\u{6}",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn cjk_word_break_normal() {
    assert_breaks(&DEFAULT, 4, 5, "你好|1111", WrappingIndent::Same, false);
}

#[test]
fn cjk_word_break_keep_all() {
    assert_breaks(&DEFAULT, 4, 8, "你好1111", WrappingIndent::Same, true);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test line_breaks`
Expect: a build error, `unresolved imports editor::BREAK_AFTER …`.

- [ ] **Step 3: Implement**

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 63ee4e3..f51e4ae 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -23,6 +23,7 @@ mod scrollbar;
 mod search;
 mod typing;
 mod words;
+mod wrap;
 
 pub use clipboard::Clip;
 pub use cursor::Unit;
@@ -47,3 +48,4 @@ pub use search::{
     find_previous_match, is_multiline_regex_source, is_valid_match,
 };
 pub use words::WordStop;
+pub use wrap::{BREAK_AFTER, BREAK_BEFORE, LineBreaks, WrapOptions, WrappingIndent, line_breaks};
```

`crates/editor/src/wrap.rs` (new):

```rust
//! Where a long line breaks when word wrap is on. Follows `createLineBreaks` in VS Code 1.150.0's
//! `src/vs/editor/common/viewModel/monospaceLineBreaksComputer.ts`, without injected text and
//! `wrapOnEscapedLineFeeds`. Offsets count chars, where VS Code counts UTF-16 units; a char that
//! takes two units is two columns wide in both.

use crate::columns::is_full_width;

/// `editor.wordWrapBreakBeforeCharacters`.
pub const BREAK_BEFORE: &str = "([{‘“〈《「『【〔（［｛｢£¥＄￡￥+＋";
/// `editor.wordWrapBreakAfterCharacters`.
pub const BREAK_AFTER: &str = " \t})]?|/&.,;¢°′″‰℃、。｡､￠，．：；？！％・･ゝゞヽヾーァィゥェォッャュョヮヵヶぁぃぅぇぉっゃゅょゎゕゖㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ々〻ｧｨｩｪｫｬｭｮｯｰ”〉》」』】〕）］｝｣";

/// `editor.wrappingIndent`: how far the rest of a wrapped line is indented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrappingIndent {
    /// From the left edge.
    None,
    /// As far as the line itself.
    #[default]
    Same,
    /// One tab stop more.
    Indent,
    /// Two tab stops more.
    DeepIndent,
}

/// How lines are wrapped.
#[derive(Debug, Clone, PartialEq)]
pub struct WrapOptions {
    /// The column that a row may reach. At least 1.
    pub column: usize,
    pub tab_size: usize,
    /// How many columns a full-width character takes: its width over that of `x` in the font.
    pub full_width_columns: f64,
    /// Count full-width characters as two columns whatever the font says.
    pub two_cells: bool,
    pub indent: WrappingIndent,
    /// `editor.wordBreak` `keepAll`: no breaks within Chinese, Japanese and Korean text.
    pub keep_all: bool,
    pub break_before: String,
    pub break_after: String,
}

impl WrapOptions {
    /// VS Code's defaults, wrapping at `column`.
    pub fn new(column: usize) -> Self {
        Self {
            column: column.max(1),
            tab_size: 4,
            full_width_columns: 2.0,
            two_cells: false,
            indent: WrappingIndent::Same,
            keep_all: false,
            break_before: BREAK_BEFORE.into(),
            break_after: BREAK_AFTER.into(),
        }
    }
}

/// `ModelLineProjectionData`: where the rows of one line end.
#[derive(Debug, Clone, PartialEq)]
pub struct LineBreaks {
    /// The char offset where each row ends. The last is the length of the line.
    pub offsets: Vec<usize>,
    /// The visible column where each row ends.
    pub visible_columns: Vec<f64>,
    /// How many columns the rows after the first are indented.
    pub indent: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    None,
    BreakBefore,
    BreakAfter,
    /// Han and Kana.
    Ideographic,
}

fn class(c: char, options: &WrapOptions) -> Class {
    // As VS Code's `WrappingCharacterClassifier`: after the lists for the first 256 code points,
    // the ideographic ranges first.
    if (c as u32) >= 256
        && matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
    {
        return Class::Ideographic;
    }
    if options.break_after.contains(c) {
        Class::BreakAfter
    } else if options.break_before.contains(c) {
        Class::BreakBefore
    } else {
        Class::None
    }
}

/// Kinsoku Shori: no break after a leading character, such as an opening bracket, nor before a
/// trailing one, such as a period.
fn can_break(prev_class: Class, c: char, class: Class, keep_all: bool) -> bool {
    c != ' '
        && ((prev_class == Class::BreakAfter && class != Class::BreakAfter)
            || (prev_class != Class::BreakBefore && class == Class::BreakBefore)
            || (!keep_all && prev_class == Class::Ideographic && class != Class::BreakAfter)
            || (!keep_all && class == Class::Ideographic && prev_class != Class::BreakBefore))
}

fn full_width(options: &WrapOptions) -> f64 {
    if options.two_cells {
        2.0
    } else {
        options.full_width_columns
    }
}

fn tab_width(visible: f64, tab_size: usize) -> f64 {
    let tab_size = tab_size as f64;
    tab_size - visible % tab_size
}

/// `computeCharWidth`, for a char that takes one UTF-16 unit.
fn char_width(c: char, visible: f64, options: &WrapOptions) -> f64 {
    if c == '\t' {
        tab_width(visible, options.tab_size)
    } else if is_full_width(c) {
        full_width(options)
    } else if (c as u32) < 32 {
        // Control characters are drawn as wide pictures.
        options.full_width_columns
    } else {
        1.0
    }
}

/// `computeWrappedTextIndentLength`
fn wrapped_indent(line: &str, options: &WrapOptions) -> usize {
    if options.indent == WrappingIndent::None {
        return 0;
    }
    let Some(text_start) = line.find(|c| c != ' ' && c != '\t') else {
        return 0;
    };
    let mut indent = 0.0;
    for c in line[..text_start].chars() {
        indent += if c == '\t' {
            tab_width(indent, options.tab_size)
        } else {
            1.0
        };
    }
    let extra = match options.indent {
        WrappingIndent::DeepIndent => 2,
        WrappingIndent::Indent => 1,
        _ => 0,
    };
    for _ in 0..extra {
        indent += tab_width(indent, options.tab_size);
    }
    // When only the indentation would fit, rows start at the left edge.
    if indent + full_width(options) > options.column as f64 {
        return 0;
    }
    indent as usize
}

/// `createLineBreaks`: where `line` breaks into rows of at most `options.column` columns, or
/// `None` when it fits in one.
pub fn line_breaks(line: &str, options: &WrapOptions) -> Option<LineBreaks> {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= 1 {
        return None;
    }
    let keep_all = options.keep_all;
    let indent = wrapped_indent(line, options);
    let wrapped_width = (options.column - indent) as f64;
    // A char outside the Basic Multilingual Plane is two columns wide and never breaks.
    let width_of = |c: char, visible: f64| {
        if c.len_utf16() == 2 {
            2.0
        } else {
            char_width(c, visible, options)
        }
    };
    let class_of = |c: char| {
        if c.len_utf16() == 2 {
            Class::None
        } else {
            class(c, options)
        }
    };

    let mut offsets = Vec::new();
    let mut visible_columns = Vec::new();
    let (mut break_offset, mut break_visible) = (0, 0.0);
    let mut breaking_width = options.column as f64;

    let mut prev_class = class_of(chars[0]);
    let mut visible = width_of(chars[0], 0.0);
    for (i, &c) in chars.iter().enumerate().skip(1) {
        let class = class_of(c);
        let width = width_of(c, visible);
        if can_break(prev_class, c, class, keep_all) {
            break_offset = i;
            break_visible = visible;
        }
        visible += width;
        if visible > breaking_width {
            // The row has to end before `c` at the latest.
            if break_offset == 0 || visible - break_visible > wrapped_width {
                break_offset = i;
                break_visible = visible - width;
            }
            let row_start = offsets.last().copied().unwrap_or(0);
            if break_offset > row_start {
                offsets.push(break_offset);
                visible_columns.push(break_visible);
                breaking_width = break_visible + wrapped_width;
                break_offset = 0;
            }
        }
        prev_class = class;
    }
    if offsets.is_empty() {
        return None;
    }
    offsets.push(chars.len());
    visible_columns.push(visible);
    Some(LineBreaks {
        offsets,
        visible_columns,
        indent,
    })
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test -p editor --test line_breaks`
Expect: 23 passed.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor
git commit -m "feat(editor): where long lines break, as VS Code's monospace line breaks"
```

---

### Task 4: Wrapped rows, and cursors that move in them

**Files:**
- Create: `crates/editor/src/view_lines.rs`
- Modify: `crates/editor/src/editor.rs`, `cursor.rs`, `motion.rs`, `edit.rs`, `options.rs`, `lib.rs`; `crates/settings/src/values.rs` (only its test, which builds a whole `EditorOptions`)
- Test: `crates/editor/tests/word_wrap.rs` (new), the tests of `options.rs`

**Interfaces:**
- Consumes: `WrapOptions`, `WrappingIndent`, `line_breaks` from Task 3; `TextBuffer::lines_from` from Task 1; `AppliedEdit` from `buffer`.
- Produces:
  - `ViewPosition { row: usize, column: usize }` (from 1; the column counts the indentation of a wrapped row), `Affinity { Left, Right }`
  - `ViewRow { line, index, start_column, end_column, indent }` with `view_column(column) -> usize`, `column(view_column) -> usize`, `min_column()`, `max_column()`
  - `WordWrap { Off, On, WordWrapColumn, Bounded }` with `at_viewport(self) -> bool` and `column(self, word_wrap_column: usize, content_width: f64, scrollbar_width: f64, char_width: f64) -> Option<usize>`
  - `EditorOptions::{word_wrap: WordWrap, word_wrap_column: usize, wrapping_indent: WrappingIndent}`, defaults `Off`, 80, `Same`
  - On `Editor`: `set_wrap(&mut self, Option<WrapOptions>) -> bool`, `wrapping()`, `can_wrap()`, `word_wrap() -> WordWrap`, `toggle_word_wrap(&mut self)`, `wrap_options(&self, column: usize, full_width_columns: f64) -> WrapOptions`, `view_row_count()`, `view_row(row) -> ViewRow`, `first_view_row(line)`, `view_row_text(&ViewRow, max_chars) -> String`, `to_view(Position, Affinity) -> ViewPosition`, `to_model(ViewPosition) -> Position`, `view_heads() -> Vec<ViewPosition>`, `keep_at_row_end(&mut self, Position)`

- [ ] **Step 1: Write the failing tests**

`crates/editor/src/options.rs`:

```diff
diff --git a/crates/editor/src/options.rs b/crates/editor/src/options.rs
index 5badef4..7490642 100644
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -268,4 +319,17 @@ mod tests {
         let interval = [None, Some(9), Some(10), None, Some(12)];
         assert_eq!(numbers(LineNumbers::Interval), interval);
     }
+
+    #[test]
+    fn lines_wrap_at_the_view_or_the_column() {
+        // 7 pixels per character, 14 for the scrollbar, 2 for the cursor: 100 columns.
+        let width = 7.0 * 100.0 + 16.0;
+        let column = |wrap: WordWrap, at| wrap.column(at, width, 14.0, 7.0);
+        assert_eq!(column(WordWrap::Off, 80), None);
+        assert_eq!(column(WordWrap::On, 80), Some(100));
+        assert_eq!(column(WordWrap::WordWrapColumn, 120), Some(120));
+        assert_eq!(column(WordWrap::Bounded, 80), Some(80));
+        assert_eq!(column(WordWrap::Bounded, 120), Some(100));
+        assert_eq!(WordWrap::On.column(80, 0.0, 14.0, 7.0), Some(1));
+    }
 }
```

`crates/editor/tests/word_wrap.rs` (new):

```rust
//! Moving cursors in wrapped lines. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft
//! Corporation): `src/vs/editor/test/browser/controller/cursor.test.ts`, and #26393 of
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts`. Not ported: #140195,
//! which needs injected text.

mod common;

use buffer::{Edit, Position, Range};
use common::{assert_selections, cur, open, sel};
use editor::{Editor, Motion, ViewPosition, WrapOptions, WrappingIndent};

fn wrapped(lines: &[&str], column: usize, indent: WrappingIndent) -> Editor {
    let mut editor = open(lines);
    let options = WrapOptions {
        indent,
        ..WrapOptions::new(column)
    };
    assert!(editor.set_wrap(Some(options)));
    editor
}

fn view_head(editor: &Editor) -> (usize, usize) {
    let ViewPosition { row, column } = editor.view_heads()[0];
    (row, column)
}

#[test]
fn issue_144041_cursor_up_down_works() {
    let mut editor = wrapped(
        &["Word1 Word2 Word3 Word4", "Word5 Word6 Word7 Word8"],
        20,
        WrappingIndent::Indent,
    );
    editor.set_selections(&[cur(1, 1)]);
    let mut positions = vec![view_head(&editor)];
    for motion in [Motion::Down; 4].into_iter().chain([Motion::Up; 4]) {
        editor.move_cursors(motion, false);
        positions.push(view_head(&editor));
    }
    assert_eq!(
        positions,
        [
            (1, 1),
            (2, 5),
            (3, 1),
            (4, 5),
            (4, 10),
            (3, 1),
            (2, 5),
            (1, 1),
            (1, 1)
        ]
    );
}

#[test]
fn issue_36740_no_extra_step_at_the_wrapping_point() {
    let mut editor = wrapped(
        &["Lorem ipsum dolor sit amet consectetur adipiscing elit"],
        16,
        WrappingIndent::Same,
    );
    editor.set_selections(&[cur(1, 7)]);
    for column in 8..=14 {
        editor.move_cursors(Motion::Right, false);
        assert_selections(&editor, &[cur(1, column)]);
    }
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 13)]);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 12)]);
}

#[test]
fn issue_110376_multiple_selections_with_wordwrap() {
    let mut editor = wrapped(
        &["just a sentence. just a sentence. just a sentence."],
        25,
        WrappingIndent::Same,
    );
    let selections = [sel(1, 1, 1, 16), sel(1, 18, 1, 33), sel(1, 35, 1, 50)];
    editor.set_selections(&selections);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 1), cur(1, 18), cur(1, 35)]);
    editor.set_selections(&selections);
    editor.move_cursors(Motion::Right, false);
    assert_selections(&editor, &[cur(1, 16), cur(1, 33), cur(1, 50)]);
}

#[test]
fn issue_98320_multi_cursor_select_right_stays_in_sync() {
    let mut editor = wrapped(
        &[
            "lorem_ipsum-1993x11x13",
            "dolor_sit_amet-1998x04x27",
            "consectetur-2007x10x08",
            "adipiscing-2012x07x27",
            "elit-2015x02x27",
        ],
        16,
        WrappingIndent::Same,
    );
    let starts = [(1, 13), (2, 16), (3, 13), (4, 12), (5, 6)];
    let cursors: Vec<_> = starts
        .iter()
        .map(|&(line, column)| cur(line, column))
        .collect();
    editor.set_selections(&cursors);
    for step in 1..=4 {
        editor.move_cursors(Motion::Right, true);
        let expected: Vec<_> = starts
            .iter()
            .map(|&(line, column)| sel(line, column, line, column + step))
            .collect();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_41573_delete_across_multiple_lines_shrinks_the_selection() {
    let mut editor = wrapped(
        &[
            "Authorization: 'Bearer pHKRfCTFSnGxs6akKlb9ddIXcca0sIUSZJutPHYqz7vEeHdMTMh0SGN0IGU3a0n59DXjTLRsj5EJ2u33qLNIFi9fk5XF8pK39PndLYUZhPt4QvHGLScgSkK0L4gwzkzMloTQPpKhqiikiIOvyNNSpd2o8j29NnOmdTUOKi9DVt74PD2ohKxyOrWZ6oZprTkb3eKajcpnS0LABKfaw2rmv4',",
        ],
        100,
        WrappingIndent::Same,
    );
    editor.set_selections(&[sel(1, 43, 1, 147)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 43), "")]);
    assert_selections(&editor, &[sel(1, 1, 1, 105)]);
}

#[test]
fn issue_112301_sticky_tab_stops_and_word_wrap() {
    let mut editor = wrapped(
        &[
            "function hello() {",
            "        console.log(`this is a long console message`)",
            "}",
        ],
        32,
        WrappingIndent::Same,
    );
    editor.set_selections(&[cur(2, 31)]);
    for column in [32, 33, 34] {
        editor.move_cursors(Motion::Right, false);
        assert_selections(&editor, &[cur(2, column)]);
    }
    for column in [33, 32, 31] {
        editor.move_cursors(Motion::Left, false);
        assert_selections(&editor, &[cur(2, column)]);
    }
}

// The tests below are this editor's own.

#[test]
fn end_goes_to_the_end_of_the_row_then_of_the_line() {
    let mut editor = wrapped(&["aaaa bbbb cccc dddd"], 10, WrappingIndent::None);
    // Rows: "aaaa bbbb " | "cccc dddd".
    editor.set_selections(&[cur(1, 2)]);
    editor.move_cursors(Motion::LineEnd, false);
    assert_selections(&editor, &[cur(1, 11)]);
    assert_eq!(view_head(&editor), (1, 11));
    editor.move_cursors(Motion::LineEnd, false);
    assert_selections(&editor, &[cur(1, 20)]);
    assert_eq!(view_head(&editor), (2, 10));
}

#[test]
fn home_goes_to_the_start_of_the_row_then_of_the_line() {
    let mut editor = wrapped(&["  aaaa bbbb cccc dddd"], 12, WrappingIndent::Same);
    // Rows: "  aaaa bbbb " | "  cccc dddd", the second indented by 2.
    editor.set_selections(&[cur(1, 18)]);
    assert_eq!(view_head(&editor), (2, 8));
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 13)]);
    assert_eq!(view_head(&editor), (2, 3));
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 3)]);
    editor.move_cursors(Motion::LineStart, false);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn down_from_a_row_end_stays_at_row_ends() {
    let mut editor = wrapped(&["aaaa bbbb cccc dddd eeee ffff"], 10, WrappingIndent::None);
    editor.set_selections(&[cur(1, 1)]);
    editor.move_cursors(Motion::LineEnd, false);
    assert_eq!(view_head(&editor), (1, 11));
    editor.move_cursors(Motion::Down, false);
    assert_eq!(view_head(&editor), (2, 11));
    assert_selections(&editor, &[cur(1, 21)]);
    editor.move_cursors(Motion::Down, false);
    assert_eq!(view_head(&editor), (3, 10));
}

#[test]
fn edits_wrap_the_changed_lines_again() {
    let mut editor = wrapped(
        &["short", "aaaa bbbb cccc", "end"],
        10,
        WrappingIndent::None,
    );
    assert_eq!(editor.view_row_count(), 4);
    editor.edit(&[Edit::new(Range::new(1, 6, 1, 6), " and now long enough")]);
    // "short and " | "now long " | "enough".
    assert_eq!(editor.view_row_count(), 6);
    editor.push_undo_stop();
    editor.edit(&[Edit::new(Range::new(1, 1, 2, 15), "x")]);
    assert_eq!(editor.view_row_count(), 2);
    editor.undo();
    assert_eq!(editor.view_row_count(), 6);
    assert_eq!(editor.first_view_row(3), 6);
    assert_eq!(
        editor.to_model(ViewPosition { row: 6, column: 1 }),
        Position::new(3, 1)
    );
}

#[test]
fn without_wrap_rows_are_lines() {
    let mut editor = open(&["a very long line that would wrap", "b"]);
    assert!(!editor.wrapping());
    assert_eq!(editor.view_row_count(), 2);
    assert!(!editor.set_wrap(None));
    assert!(editor.set_wrap(Some(WrapOptions::new(5))));
    assert!(editor.view_row_count() > 2);
    assert!(editor.set_wrap(None));
    assert_eq!(editor.view_row_count(), 2);
}

/// Cursors are added a line above or below, not a row.
#[test]
fn issue_26393_multiple_cursors_and_word_wrap() {
    let mut editor = wrapped(
        &[&"a".repeat(20), &"a".repeat(20)],
        10,
        WrappingIndent::Same,
    );
    editor.add_cursors(true);
    let rows: Vec<usize> = editor.view_heads().iter().map(|head| head.row).collect();
    assert_eq!(rows, [1, 3]);
    // VS Code's (4, 1) is past the end of the text: the end of line 2.
    editor.set_selections(&[cur(4, 1)]);
    editor.add_cursors(false);
    let rows: Vec<usize> = editor.view_heads().iter().map(|head| head.row).collect();
    assert_eq!(rows, [4, 2]);
}
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 9664389..73623aa 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -177,7 +177,7 @@ fn ligatures(value: &Value) -> Option<bool> {
 
 #[cfg(test)]
 mod tests {
-    use editor::{FindOptions, FontOptions};
+    use editor::{FindOptions, FontOptions, WordWrap, WrappingIndent};
 
     use super::*;
 
@@ -229,6 +229,9 @@ mod tests {
                 empty_selection_clipboard: false,
                 spread_paste: false,
                 scroll_beyond_last_line: false,
+                word_wrap: WordWrap::Off,
+                word_wrap_column: 80,
+                wrapping_indent: WrappingIndent::Same,
                 find: FindOptions {
                     cursor_move_on_type: false,
                     find_on_type: false,
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test word_wrap`
Expect: a build error, `unresolved imports editor::ViewPosition …`.

- [ ] **Step 3: Implement**

`crates/editor/src/cursor.rs`:

```diff
diff --git a/crates/editor/src/cursor.rs b/crates/editor/src/cursor.rs
index 1133040..b7a8a3e 100644
--- a/crates/editor/src/cursor.rs
+++ b/crates/editor/src/cursor.rs
@@ -25,6 +25,9 @@ pub(crate) struct Cursor {
     pub(crate) leftover: isize,
     /// The same for `start`, when a cursor is added above or below.
     pub(crate) start_leftover: isize,
+    /// Where a wrapped line breaks at `head`, the cursor shows at the end of the row before
+    /// instead of the start of the next.
+    pub(crate) row_end: bool,
 }
 
 impl Cursor {
@@ -39,6 +42,7 @@ impl Cursor {
             head: selection.head,
             leftover: 0,
             start_leftover: 0,
+            row_end: false,
         }
     }
 
@@ -63,6 +67,7 @@ impl Cursor {
             return Self {
                 head,
                 leftover,
+                row_end: false,
                 ..self
             };
         }
```

`crates/editor/src/edit.rs`:

```diff
diff --git a/crates/editor/src/edit.rs b/crates/editor/src/edit.rs
index b71b3a4..842799c 100644
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -190,6 +190,7 @@ impl Editor {
         if let Ok(pushed) = pushed {
             self.auto_whitespace.clear();
             self.set_cursors_after_edit(after);
+            self.view.text_changed(self.model.buffer(), &pushed.edits);
             self.find_text_changed(&old, &pushed.edits);
         }
     }
@@ -266,6 +267,7 @@ impl Editor {
         let selections = outcome.selections.unwrap_or_else(|| self.selections());
         self.set_cursors_after_edit(&selections);
         if !outcome.eol_changed {
+            self.view.text_changed(self.model.buffer(), &outcome.edits);
             self.find_text_changed(old, &outcome.edits);
         }
     }
```

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index 38c7b33..6f95ce0 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -11,6 +11,9 @@ use crate::edit::EditKind;
 use crate::find::{FindModel, FindState};
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
+use crate::options::WordWrap;
+use crate::view_lines::{Affinity, ViewLines, ViewPosition, ViewRow};
+use crate::wrap::WrapOptions;
 
 /// How many cursor positions [`Editor::cursor_undo`] remembers.
 const CURSOR_UNDO_LIMIT: usize = 50;
@@ -39,6 +42,10 @@ pub struct Editor {
     pub(crate) find_model: Option<FindModel>,
     /// Find is changing the text or the cursors itself.
     pub(crate) find_quiet: bool,
+    /// The rows the lines are drawn in.
+    pub(crate) view: ViewLines,
+    /// Word wrap as Alt+Z set it for this editor, over `editor.wordWrap`.
+    word_wrap_override: Option<WordWrap>,
     /// Over this many characters, a change of the search waits. Smaller in tests.
     pub(crate) large_text: usize,
 }
@@ -59,6 +66,8 @@ impl Editor {
             find: FindState::default(),
             find_model: None,
             find_quiet: false,
+            view: ViewLines::default(),
+            word_wrap_override: None,
             large_text: crate::find::LARGE_TEXT,
         }
     }
@@ -214,6 +223,99 @@ impl Editor {
     }
 
     /// `editor.action.selectAll`.
+    /// `editor.wordWrap`, or what Alt+Z made of it.
+    pub fn word_wrap(&self) -> WordWrap {
+        self.word_wrap_override.unwrap_or(self.options.word_wrap)
+    }
+
+    /// `editor.action.toggleWordWrap`: wraps lines that did not, and the other way round. Again,
+    /// it goes back to the setting. Follows VS Code's `toggleWordWrap.ts`.
+    pub fn toggle_word_wrap(&mut self) {
+        self.word_wrap_override = match self.word_wrap_override {
+            Some(_) => None,
+            None if self.options.word_wrap == WordWrap::Off => Some(WordWrap::On),
+            None => Some(WordWrap::Off),
+        };
+    }
+
+    /// The options to wrap at `column` with, in a font where full-width characters are this many
+    /// times as wide as `n`.
+    pub fn wrap_options(&self, column: usize, full_width_columns: f64) -> WrapOptions {
+        WrapOptions {
+            tab_size: self.tab_size(),
+            full_width_columns,
+            indent: self.options.wrapping_indent,
+            ..WrapOptions::new(column)
+        }
+    }
+
+    /// Wraps long lines with these options, or stops wrapping with `None`. Very large texts do not
+    /// wrap, as in VS Code. Returns whether the rows changed.
+    pub fn set_wrap(&mut self, options: Option<WrapOptions>) -> bool {
+        self.view.set_options(self.model.buffer(), options)
+    }
+
+    /// Whether long lines wrap.
+    pub fn wrapping(&self) -> bool {
+        self.view.options().is_some()
+    }
+
+    /// Whether this text is small enough to wrap.
+    pub fn can_wrap(&self) -> bool {
+        crate::view_lines::can_wrap(self.buffer())
+    }
+
+    /// How many rows the lines take.
+    pub fn view_row_count(&self) -> usize {
+        self.view.row_count(self.buffer())
+    }
+
+    /// A row, from 1.
+    pub fn view_row(&self, row: usize) -> ViewRow {
+        self.view.row(self.buffer(), row)
+    }
+
+    /// The first row of a line.
+    pub fn first_view_row(&self, line: usize) -> usize {
+        self.view.first_row(line)
+    }
+
+    /// The text drawn in a row: its indentation as spaces, then at most `max_chars` of the line.
+    pub fn view_row_text(&self, row: &ViewRow, max_chars: usize) -> String {
+        self.view.row_text(self.buffer(), row, max_chars)
+    }
+
+    /// Where a place of the text is drawn. At a break, `affinity` picks the row.
+    pub fn to_view(&self, at: Position, affinity: Affinity) -> ViewPosition {
+        self.view.to_view(self.buffer(), at, affinity)
+    }
+
+    /// The place of the text at a place in the rows.
+    pub fn to_model(&self, at: ViewPosition) -> Position {
+        self.view.to_model(self.buffer(), at)
+    }
+
+    /// Where each cursor is drawn, the primary first.
+    pub fn view_heads(&self) -> Vec<ViewPosition> {
+        self.cursors
+            .all()
+            .iter()
+            .map(|cursor| self.to_view(cursor.head, head_affinity(cursor)))
+            .collect()
+    }
+
+    /// Shows cursors at `at` at the end of the row before, where a line breaks there: a click
+    /// after the end of a row.
+    pub fn keep_at_row_end(&mut self, at: Position) {
+        let mut cursors = self.cursors.all().to_vec();
+        for cursor in &mut cursors {
+            if cursor.head == at {
+                cursor.row_end = true;
+            }
+        }
+        self.cursors.set(cursors);
+    }
+
     pub fn select_all(&mut self) {
         let buffer = self.model.buffer();
         let last = buffer.line_count();
@@ -260,3 +362,12 @@ pub(crate) fn line_end_or_next(buffer: &TextBuffer, line: usize) -> Position {
         Position::new(line, buffer.line_max_column(line))
     }
 }
+
+/// The row a cursor shows in, where its line breaks at the cursor.
+pub(crate) fn head_affinity(cursor: &Cursor) -> Affinity {
+    if cursor.row_end {
+        Affinity::Left
+    } else {
+        Affinity::Right
+    }
+}
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index f51e4ae..94a45ac 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -22,6 +22,7 @@ mod scroll;
 mod scrollbar;
 mod search;
 mod typing;
+mod view_lines;
 mod words;
 mod wrap;
 
@@ -37,6 +38,7 @@ pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
 pub use options::{
     AutoFindInSelection, EditorOptions, FindOptions, FontOptions, LineNumbers, SeedSearchString,
+    WordWrap,
 };
 pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
@@ -47,5 +49,6 @@ pub use search::{
     FindMatch, SearchData, SearchParams, escape_regex, find_matches, find_next_match,
     find_previous_match, is_multiline_regex_source, is_valid_match,
 };
+pub use view_lines::{Affinity, ViewPosition, ViewRow};
 pub use words::WordStop;
 pub use wrap::{BREAK_AFTER, BREAK_BEFORE, LineBreaks, WrapOptions, WrappingIndent, line_breaks};
```

`crates/editor/src/motion.rs`:

```diff
diff --git a/crates/editor/src/motion.rs b/crates/editor/src/motion.rs
index 98f16a8..c9554d6 100644
--- a/crates/editor/src/motion.rs
+++ b/crates/editor/src/motion.rs
@@ -6,6 +6,8 @@ use buffer::{Position, TextBuffer};
 use crate::Editor;
 use crate::columns::{column_at_visible, next_grapheme, previous_grapheme, visible_column};
 use crate::cursor::Cursor;
+use crate::editor::head_affinity;
+use crate::view_lines::{Affinity, ViewRow};
 use crate::words::{word_end_left, word_end_right, word_start_left, word_start_right};
 
 /// Where the cursors go. The VS Code command is in the comment; with `select` it is that name plus
@@ -67,16 +69,13 @@ impl Editor {
                 (true, false) => range.start,
                 (true, true) => range.end,
             };
-            let (to, leftover) = vertical(
-                buffer,
-                self.tab_size(),
-                from,
-                cursor.leftover,
-                down,
-                count,
-                true,
-            );
-            cursor.moved(select, to, leftover)
+            let row_end = cursor.row_end && from == head;
+            let (to, leftover, row_end) =
+                self.vertical_rows(from, row_end, cursor.leftover, down, count, true);
+            Cursor {
+                row_end,
+                ..cursor.moved(select, to, leftover)
+            }
         };
         let separators = &self.options().word_separators;
         let to = match motion {
@@ -88,6 +87,7 @@ impl Editor {
             Motion::Down => return vertical_move(true, 1),
             Motion::PageUp => return vertical_move(false, self.page_lines),
             Motion::PageDown => return vertical_move(true, self.page_lines),
+            Motion::LineStart if let Some(to) = self.row_start(&cursor) => to,
             Motion::LineStart => {
                 let text_start = buffer.first_non_whitespace_column(head.line).unwrap_or(1);
                 let column = if head.column == text_start {
@@ -97,6 +97,12 @@ impl Editor {
                 };
                 Position::new(head.line, column)
             }
+            Motion::LineEnd if let Some(to) = self.row_end(&cursor) => {
+                return Cursor {
+                    row_end: true,
+                    ..cursor.moved(select, to, 0)
+                };
+            }
             Motion::LineEnd => Position::new(head.line, buffer.line_max_column(head.line)),
             Motion::Top => Position::new(1, 1),
             Motion::Bottom => {
@@ -117,6 +123,101 @@ impl Editor {
     }
 }
 
+impl Editor {
+    /// `count` rows up or down, as [`vertical`] does for lines, and whether the cursor shows at
+    /// the end of its row. Follows `MoveOperations.up` and `down`, which move in rows.
+    pub(crate) fn vertical_rows(
+        &self,
+        from: Position,
+        row_end: bool,
+        leftover: isize,
+        down: bool,
+        count: usize,
+        to_edge: bool,
+    ) -> (Position, isize, bool) {
+        let (buffer, tab_size) = (self.buffer(), self.tab_size());
+        if !self.wrapping() {
+            let (to, leftover) = vertical(buffer, tab_size, from, leftover, down, count, to_edge);
+            return (to, leftover, false);
+        }
+        let text = |row: &ViewRow| self.view_row_text(row, usize::MAX);
+        let visible =
+            |row: &ViewRow, column| visible_column(&text(row), row.view_column(column), tab_size);
+        let affinity = if row_end {
+            Affinity::Left
+        } else {
+            Affinity::Right
+        };
+        let here = self.to_view(from, affinity);
+        let wanted = visible(&self.view_row(here.row), from.column).saturating_add_signed(leftover);
+        let rows = self.view_row_count();
+        let target = if down {
+            Some(here.row + count).filter(|row| *row <= rows)
+        } else {
+            here.row.checked_sub(count).filter(|row| *row >= 1)
+        };
+        let last = buffer.line_count();
+        let edge = if down {
+            Position::new(last, buffer.line_max_column(last))
+        } else {
+            Position::new(1, 1)
+        };
+        let (to, row) = match target {
+            Some(target) => {
+                let row = self.view_row(target);
+                let column = column_at_visible(&text(&row), wanted, tab_size);
+                let column = column.clamp(row.min_column(), row.max_column());
+                (Position::new(row.line, row.column(column)), row)
+            }
+            None if to_edge => (edge, self.view.row_at(buffer, edge, Affinity::Right)),
+            None => {
+                let row = self.view_row(if down { rows } else { 1 });
+                let column = here.column.clamp(row.min_column(), row.max_column());
+                (Position::new(row.line, row.column(column)), row)
+            }
+        };
+        let at_row_end = to.column == row.end_column && row.index + 1 < self.view.rows_of(row.line);
+        if from == edge {
+            return (to, 0, at_row_end);
+        }
+        (
+            to,
+            wanted as isize - visible(&row, to.column) as isize,
+            at_row_end,
+        )
+    }
+
+    /// Home in a wrapped row after the first: the start of its text, or of the row from there.
+    /// Follows `_moveToLineStart`; `None` is Home in the whole line.
+    fn row_start(&self, cursor: &Cursor) -> Option<Position> {
+        let row = self
+            .view
+            .row_at(self.buffer(), cursor.head, head_affinity(cursor));
+        if !self.wrapping() || row.index == 0 {
+            return None;
+        }
+        let text = self.view_row_text(&row, usize::MAX);
+        let text_start = text.chars().position(|c| c != ' ' && c != '\t');
+        let column = row.view_column(cursor.head.column);
+        if text_start.map(|index| index + 1) == Some(column) {
+            return None;
+        }
+        let text_start = text_start.map_or(row.min_column(), |index| index + 1);
+        Some(Position::new(row.line, row.column(text_start)))
+    }
+
+    /// End in a wrapped row before the last: the end of the row. Follows `_moveToLineEnd`;
+    /// `None` is End in the whole line.
+    fn row_end(&self, cursor: &Cursor) -> Option<Position> {
+        let row = self
+            .view
+            .row_at(self.buffer(), cursor.head, head_affinity(cursor));
+        let last_row = row.index + 1 == self.view.rows_of(row.line);
+        let at_end = row.view_column(cursor.head.column) == row.max_column();
+        (self.wrapping() && !last_row && !at_end).then(|| Position::new(row.line, row.end_column))
+    }
+}
+
 /// One grapheme back, or the end of the line above.
 pub(crate) fn left(buffer: &TextBuffer, at: Position) -> Position {
     if at.column > 1 {
```

`crates/editor/src/options.rs`:

```diff
diff --git a/crates/editor/src/options.rs b/crates/editor/src/options.rs
index 5badef4..7490642 100644
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -2,6 +2,8 @@
 //! `src/vs/editor/common/config/fontInfo.ts` and `editorOptions.ts`. The `settings` crate
 //! reads them from `settings.json`.
 
+use crate::wrap::WrappingIndent;
+
 const DEFAULT_FAMILIES: [&str; 2] = ["Consolas", "Courier New"];
 const DEFAULT_FONT_SIZE: f32 = 14.0;
 const GOLDEN_LINE_HEIGHT_RATIO: f32 = 1.35;
@@ -58,6 +60,12 @@ pub struct EditorOptions {
     /// `editor.multiCursorPaste` is `spread`: one line per cursor when the numbers match.
     pub spread_paste: bool,
     pub scroll_beyond_last_line: bool,
+    /// `editor.wordWrap`.
+    pub word_wrap: WordWrap,
+    /// `editor.wordWrapColumn`: where lines wrap with `wordWrapColumn` and `bounded`.
+    pub word_wrap_column: usize,
+    /// `editor.wrappingIndent`.
+    pub wrapping_indent: WrappingIndent,
     /// `editor.find.*`.
     pub find: FindOptions,
 }
@@ -77,11 +85,54 @@ impl Default for EditorOptions {
             empty_selection_clipboard: true,
             spread_paste: true,
             scroll_beyond_last_line: true,
+            word_wrap: WordWrap::Off,
+            word_wrap_column: 80,
+            wrapping_indent: WrappingIndent::Same,
             find: FindOptions::default(),
         }
     }
 }
 
+/// `editor.wordWrap`: where long lines wrap.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum WordWrap {
+    /// They do not.
+    Off,
+    /// At the edge of the view.
+    On,
+    /// At `editor.wordWrapColumn`.
+    WordWrapColumn,
+    /// At the edge of the view or `editor.wordWrapColumn`, whichever comes first.
+    Bounded,
+}
+
+impl WordWrap {
+    /// Whether lines wrap at the edge of the view: `isViewportWrapping`.
+    pub fn at_viewport(self) -> bool {
+        matches!(self, Self::On | Self::Bounded)
+    }
+
+    /// The column lines wrap at, in a view this many pixels wide, or `None` when they do not.
+    /// Follows `computeLayout` in VS Code's `editorOptions.ts`, without the minimap and the word
+    /// wrap indicator: two pixels stay free for the cursor.
+    pub fn column(
+        self,
+        word_wrap_column: usize,
+        content_width: f64,
+        scrollbar_width: f64,
+        char_width: f64,
+    ) -> Option<usize> {
+        let viewport = ((content_width - scrollbar_width - 2.0) / char_width).floor();
+        let viewport = viewport.max(1.0) as usize;
+        match self {
+            Self::Off => None,
+            Self::On => Some(viewport),
+            Self::WordWrapColumn => Some(word_wrap_column),
+            Self::Bounded => Some(viewport.min(word_wrap_column)),
+        }
+    }
+}
+
 /// `editor.find.seedSearchStringFromSelection`: what Ctrl+F puts in the find input.
 #[derive(Clone, Copy, Debug, PartialEq, Eq)]
 pub enum SeedSearchString {
```

`crates/editor/src/view_lines.rs` (new):

```rust
//! The rows that lines are drawn in. Follows `ViewModelLinesFromProjectedModel` in VS Code
//! 1.150.0's `src/vs/editor/common/viewModel/viewModelLines.ts` and `ModelLineProjectionData` in
//! `src/vs/editor/common/modelLineProjectionData.ts`. Without word wrap a line is one row.

use buffer::{AppliedEdit, Position, Range, TextBuffer};

use crate::wrap::{LineBreaks, WrapOptions, line_breaks};

/// `LARGE_FILE_SIZE_THRESHOLD` and `LARGE_FILE_LINE_COUNT_THRESHOLD` in VS Code's `textModel.ts`:
/// over these, VS Code does not wrap (`isTooLargeForTokenization` picks the identity lines).
const LARGE_FILE_SIZE: usize = 20 * 1024 * 1024;
const LARGE_FILE_LINES: usize = 300 * 1000;

/// A place in the rows. Columns count from 1 and include the indentation of a wrapped row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewPosition {
    pub row: usize,
    pub column: usize,
}

/// Which row a place at a break goes to: the end of the row before, or the start of the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affinity {
    Left,
    Right,
}

/// One row: a part of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRow {
    pub line: usize,
    /// Which part of its line, from 0.
    pub index: usize,
    /// The columns of the line where the row starts and ends. The end is where the next starts.
    pub start_column: usize,
    pub end_column: usize,
    /// How many columns of space come before the text.
    pub indent: usize,
}

impl ViewRow {
    /// The view column of a column of the line.
    pub fn view_column(&self, column: usize) -> usize {
        column.clamp(self.start_column, self.end_column) - self.start_column + 1 + self.indent
    }

    /// The column of the line at a view column. The indentation is the start of the row.
    pub fn column(&self, view_column: usize) -> usize {
        let past_indent = view_column.saturating_sub(self.indent + 1);
        (self.start_column + past_indent).min(self.end_column)
    }

    /// The first and last view column.
    pub fn min_column(&self) -> usize {
        self.indent + 1
    }

    pub fn max_column(&self) -> usize {
        self.view_column(self.end_column)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ViewLines {
    options: Option<WrapOptions>,
    /// Per line, where it breaks. Empty without wrapping.
    breaks: Vec<Option<LineBreaks>>,
    /// The rows before each line, and the number of rows at the end. Empty without wrapping.
    starts: Vec<usize>,
}

/// Whether VS Code would wrap this text at all.
pub(crate) fn can_wrap(buffer: &TextBuffer) -> bool {
    buffer.len_chars() <= LARGE_FILE_SIZE && buffer.line_count() <= LARGE_FILE_LINES
}

fn breaks_of(line: &str, options: &WrapOptions) -> Option<LineBreaks> {
    // Most lines are short ASCII without tabs: no row can be too long.
    let plain = line.len() <= options.column && line.bytes().all(|b| (b' '..=b'~').contains(&b));
    if plain {
        None
    } else {
        line_breaks(line, options)
    }
}

impl ViewLines {
    pub(crate) fn options(&self) -> Option<&WrapOptions> {
        self.options.as_ref()
    }

    /// Wraps every line again, or stops wrapping. Returns whether anything changed.
    pub(crate) fn set_options(
        &mut self,
        buffer: &TextBuffer,
        options: Option<WrapOptions>,
    ) -> bool {
        let options = options.filter(|_| can_wrap(buffer));
        if options == self.options {
            return false;
        }
        self.options = options;
        self.rebuild(buffer);
        true
    }

    fn rebuild(&mut self, buffer: &TextBuffer) {
        self.breaks.clear();
        if let Some(options) = &self.options {
            self.breaks = buffer
                .lines_from(1)
                .map(|line| breaks_of(&line, options))
                .collect();
        }
        self.count();
    }

    fn count(&mut self) {
        self.starts.clear();
        if self.options.is_none() {
            return;
        }
        self.starts.reserve(self.breaks.len() + 1);
        let mut rows = 0;
        for breaks in &self.breaks {
            self.starts.push(rows);
            rows += breaks.as_ref().map_or(1, |breaks| breaks.offsets.len());
        }
        self.starts.push(rows);
    }

    /// Follows edits: wraps the lines they changed again.
    pub(crate) fn text_changed(&mut self, buffer: &TextBuffer, edits: &[AppliedEdit]) {
        let Some(options) = self.options.clone() else {
            return;
        };
        if !can_wrap(buffer) {
            self.options = None;
            self.rebuild(buffer);
            return;
        }
        // Groups of edits that touch the same lines, as old and new line spans.
        let mut edits: Vec<&AppliedEdit> = edits.iter().collect();
        edits.sort_by_key(|edit| edit.old_range.start);
        let mut groups: Vec<(Range, Range)> = Vec::new();
        for edit in edits {
            match groups.last_mut() {
                Some((old, new)) if edit.old_range.start.line <= old.end.line => {
                    old.end = old.end.max(edit.old_range.end);
                    new.end = new.end.max(edit.new_range.end);
                }
                _ => groups.push((edit.old_range, edit.new_range)),
            }
        }
        for (old, new) in groups.into_iter().rev() {
            let lines =
                (new.start.line..=new.end.line).map(|line| breaks_of(&buffer.line(line), &options));
            self.breaks
                .splice(old.start.line - 1..old.end.line, lines.collect::<Vec<_>>());
        }
        self.count();
    }

    pub(crate) fn row_count(&self, buffer: &TextBuffer) -> usize {
        self.starts.last().copied().unwrap_or(buffer.line_count())
    }

    fn breaks(&self, line: usize) -> Option<&LineBreaks> {
        self.breaks.get(line - 1).and_then(Option::as_ref)
    }

    /// The first row of a line.
    pub(crate) fn first_row(&self, line: usize) -> usize {
        self.starts.get(line - 1).map_or(line, |rows| rows + 1)
    }

    /// The rows of a line.
    pub(crate) fn rows_of(&self, line: usize) -> usize {
        self.breaks(line).map_or(1, |breaks| breaks.offsets.len())
    }

    pub(crate) fn row(&self, buffer: &TextBuffer, row: usize) -> ViewRow {
        let row = row.clamp(1, self.row_count(buffer));
        let line = if self.starts.is_empty() {
            row
        } else {
            self.starts.partition_point(|&before| before < row)
        };
        self.row_of_line(buffer, line, row - self.first_row(line))
    }

    pub(crate) fn row_of_line(&self, buffer: &TextBuffer, line: usize, index: usize) -> ViewRow {
        let Some(breaks) = self.breaks(line) else {
            return ViewRow {
                line,
                index: 0,
                start_column: 1,
                end_column: buffer.line_max_column(line),
                indent: 0,
            };
        };
        let index = index.min(breaks.offsets.len() - 1);
        let start = if index == 0 {
            0
        } else {
            breaks.offsets[index - 1]
        };
        ViewRow {
            line,
            index,
            start_column: start + 1,
            end_column: breaks.offsets[index] + 1,
            indent: if index == 0 { 0 } else { breaks.indent },
        }
    }

    /// The row a place of the text is in. At a break, `affinity` picks the row.
    pub(crate) fn to_view(
        &self,
        buffer: &TextBuffer,
        at: Position,
        affinity: Affinity,
    ) -> ViewPosition {
        let row = self.row_at(buffer, at, affinity);
        ViewPosition {
            row: self.first_row(at.line) + row.index,
            column: row.view_column(at.column),
        }
    }

    pub(crate) fn row_at(&self, buffer: &TextBuffer, at: Position, affinity: Affinity) -> ViewRow {
        let index = self.breaks(at.line).map_or(0, |breaks| {
            let offset = at.column - 1;
            let last = breaks.offsets.len() - 1;
            let index = breaks
                .offsets
                .partition_point(|&stop| stop <= offset)
                .min(last);
            let at_break = index > 0 && breaks.offsets[index - 1] == offset;
            if at_break && affinity == Affinity::Left {
                index - 1
            } else {
                index
            }
        });
        self.row_of_line(buffer, at.line, index)
    }

    /// The place of the text at a place in the rows.
    pub(crate) fn to_model(&self, buffer: &TextBuffer, at: ViewPosition) -> Position {
        let row = self.row(buffer, at.row);
        Position::new(row.line, row.column(at.column))
    }

    /// The text drawn in a row, with the spaces of its indentation, at most `max_chars` of the
    /// line.
    pub(crate) fn row_text(&self, buffer: &TextBuffer, row: &ViewRow, max_chars: usize) -> String {
        if row.start_column == 1
            && row.indent == 0
            && row.end_column == buffer.line_max_column(row.line)
        {
            return buffer.line_prefix(row.line, max_chars).into();
        }
        let end = row
            .end_column
            .min(row.start_column.saturating_add(max_chars));
        let text = buffer.text_in_range(Range::new(row.line, row.start_column, row.line, end));
        " ".repeat(row.indent) + &text
    }
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass, among them the 12 of `word_wrap.rs` and `lines_wrap_at_the_view_or_the_column`. The test of `settings` needs the three new fields, so run the whole workspace and not only `editor`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings
git commit -m "feat(editor): wrapped rows, and cursors that move in them"
```

---

### Task 5: The settings, and Alt+Z

**Files:**
- Modify: `crates/settings/src/values.rs`, `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs`, `crates/ui/src/shell.rs`
- Test: the tests of `values.rs`

**Interfaces:**
- Consumes: `WordWrap`, `WrappingIndent`, `EditorOptions` and `Editor::toggle_word_wrap` from Task 4.
- Produces: `editor.wordWrap`, `editor.wordWrapColumn` and `editor.wrappingIndent` in `settings.json`; the command `editor.action.toggleWordWrap` on Alt+Z, also with the keyboard elsewhere in the window.

- [ ] **Step 1: Write the failing test**

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 73623aa..ef3ed6d 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -201,6 +231,9 @@ mod tests {
             "editor.emptySelectionClipboard": false,
             "editor.multiCursorPaste": "full",
             "editor.scrollBeyondLastLine": false,
+            "editor.wordWrap": "bounded",
+            "editor.wordWrapColumn": 100,
+            "editor.wrappingIndent": "deepIndent",
             "editor.find.cursorMoveOnType": false,
             "editor.find.findOnType": false,
             "editor.find.seedSearchStringFromSelection": "selection",
@@ -229,9 +262,9 @@ mod tests {
                 empty_selection_clipboard: false,
                 spread_paste: false,
                 scroll_beyond_last_line: false,
-                word_wrap: WordWrap::Off,
-                word_wrap_column: 80,
-                wrapping_indent: WrappingIndent::Same,
+                word_wrap: WordWrap::Bounded,
+                word_wrap_column: 100,
+                wrapping_indent: WrappingIndent::DeepIndent,
                 find: FindOptions {
                     cursor_move_on_type: false,
                     find_on_type: false,
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p settings every_setting_is_read`
Expect: FAIL, the parsed settings keep `word_wrap: Off`, `word_wrap_column: 80` and `wrapping_indent: Same`.

- [ ] **Step 3: Implement**

`crates/settings/src/default_keybindings.json`:

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index b2c0810..3ff06c4 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -82,6 +82,7 @@
     { "key": "ctrl+shift+f3", "command": "editor.action.previousSelectionMatchFindAction", "when": "editorFocus" },
     { "key": "ctrl+shift+l", "command": "editor.action.selectHighlights", "when": "editorFocus" },
     { "key": "ctrl+h", "command": "editor.action.startFindReplaceAction", "when": "editorFocus || editorIsOpen" },
+    { "key": "alt+z", "command": "editor.action.toggleWordWrap" },
     { "key": "shift+escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "ctrl+alt+enter", "command": "editor.action.replaceAll", "when": "editorFocus && findWidgetVisible" },
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 73623aa..ef3ed6d 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -3,7 +3,9 @@
 //! `src/vs/editor/common/services/modelService.ts`.
 
 use buffer::Eol;
-use editor::{AutoFindInSelection, EditorOptions, LineNumbers, SeedSearchString};
+use editor::{
+    AutoFindInSelection, EditorOptions, LineNumbers, SeedSearchString, WordWrap, WrappingIndent,
+};
 use serde_json::{Map, Value};
 
 use crate::json;
@@ -89,6 +91,34 @@ impl Settings {
                 _ => {}
             },
             "editor.scrollBeyondLastLine" => set(&mut editor.scroll_beyond_last_line, flag(value)),
+            "editor.wordWrap" => {
+                let wrap = match value {
+                    Value::Bool(true) => Some(WordWrap::On),
+                    Value::Bool(false) => Some(WordWrap::Off),
+                    _ => match value.as_str() {
+                        Some("off") => Some(WordWrap::Off),
+                        Some("on") => Some(WordWrap::On),
+                        Some("wordWrapColumn") => Some(WordWrap::WordWrapColumn),
+                        Some("bounded") => Some(WordWrap::Bounded),
+                        _ => None,
+                    },
+                };
+                set(&mut editor.word_wrap, wrap);
+            }
+            "editor.wordWrapColumn" => set(
+                &mut editor.word_wrap_column,
+                number(value).map(|column| column.clamp(1.0, 1e9) as usize),
+            ),
+            "editor.wrappingIndent" => {
+                let indent = match value.as_str() {
+                    Some("none") => Some(WrappingIndent::None),
+                    Some("same") => Some(WrappingIndent::Same),
+                    Some("indent") => Some(WrappingIndent::Indent),
+                    Some("deepIndent") => Some(WrappingIndent::DeepIndent),
+                    _ => None,
+                };
+                set(&mut editor.wrapping_indent, indent);
+            }
             "editor.find.cursorMoveOnType" => {
                 set(&mut editor.find.cursor_move_on_type, flag(value))
             }
@@ -177,7 +207,7 @@ fn ligatures(value: &Value) -> Option<bool> {
 
 #[cfg(test)]
 mod tests {
-    use editor::{FindOptions, FontOptions, WordWrap, WrappingIndent};
+    use editor::{FindOptions, FontOptions};
 
     use super::*;
 
```

`crates/ui/src/commands.rs`:

```diff
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index fe14720..49640b3 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -147,6 +147,10 @@ const COMMANDS: &[(&str, Command)] = &[
         ),
     ),
     ("editor.action.selectHighlights", View(select_highlights)),
+    (
+        "editor.action.toggleWordWrap",
+        Edit(Editor::toggle_word_wrap, Reveal::Nothing),
+    ),
     ("editor.action.changeAll", View(select_highlights)),
     (
         "workbench.action.files.newUntitledFile",
```

`crates/ui/src/shell.rs`:

```diff
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 130669b..43ae38e 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -21,7 +21,11 @@ use crate::{WINDOW_TITLE, window_state};
 
 /// The commands that work in the open editor with the keyboard anywhere in the window: the ones
 /// whose keys have `editorIsOpen` in their when-clause.
-const OPEN_EDITOR_COMMANDS: &[&str] = &["actions.find", "editor.action.startFindReplaceAction"];
+const OPEN_EDITOR_COMMANDS: &[&str] = &[
+    "actions.find",
+    "editor.action.startFindReplaceAction",
+    "editor.action.toggleWordWrap",
+];
 
 pub struct Shell {
     pub backend: Arc<dyn Backend>,
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test -p settings; cargo test -p ui`
Expect: all pass; the test of the default keybindings accepts `alt+z`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings crates/ui
git commit -m "feat(settings): editor.wordWrap, wordWrapColumn and wrappingIndent, and Alt+Z"
```

---

### Task 6: Draw wrapped rows

**Files:**
- Modify: `crates/ui/src/editor_view.rs`, `crates/ui/src/editor_mouse.rs`, `crates/ui/src/editor_font.rs`
- Test: the tests of `editor_view.rs` and `editor_mouse.rs`

**Interfaces:**
- Consumes: everything on `Editor` from Task 4; `VERTICAL_SCROLLBAR_WIDTH` (14 px).
- Produces: `EditorFont::full_width_char_width: f32`; `EditorView::shape_row(&self, &ViewRow, &Window) -> Option<(String, ShapedLine)>` in place of `shape_line`. The view wraps before it draws, keeps the line at the top in place, and scrolls, reveals and hit-tests rows.

- [ ] **Step 1: Write the failing tests**

`crates/ui/src/editor_mouse.rs`:

```diff
diff --git a/crates/ui/src/editor_mouse.rs b/crates/ui/src/editor_mouse.rs
index a246b16..e2167ea 100644
--- a/crates/ui/src/editor_mouse.rs
+++ b/crates/ui/src/editor_mouse.rs
@@ -345,6 +360,22 @@ mod tests {
         }
     }
 
+    #[gpui::test]
+    fn clicks_in_wrapped_rows_go_to_their_part_of_the_line(cx: &mut TestAppContext) {
+        let (view, cx) = open(&"x".repeat(200), cx);
+        cx.simulate_keystrokes("alt-z");
+        // Rows of 91 columns: the second row starts at column 92.
+        down(cx, at(2, 3), 1, NONE);
+        up(cx, at(2, 3));
+        assert_selected(&view, cx, &[sel(1, 94, 1, 94)]);
+        // After the end of the first row, at 70 + 91 x 8.4 = 834 px, the cursor stays in it.
+        down(cx, point(px(836.0), px(9.0)), 1, NONE);
+        up(cx, point(px(836.0), px(9.0)));
+        assert_selected(&view, cx, &[sel(1, 92, 1, 92)]);
+        let row = cx.update(|_, cx| view.read(cx).editor.view_heads()[0].row);
+        assert_eq!(row, 1);
+    }
+
     #[gpui::test]
     fn clicks_select_a_word_a_line_and_everything(cx: &mut TestAppContext) {
         let (view, cx) = open("one two\nthree", cx);
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 01f88c8..27c4621 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -1022,6 +1106,30 @@ pub mod tests {
         assert_eq!(scroll(&view, cx).top(), 9_999.0 * 19.0);
     }
 
+    #[gpui::test]
+    fn alt_z_wraps_long_lines_at_the_edge_of_the_view(cx: &mut TestAppContext) {
+        let (view, cx) = open(&"x".repeat(200), cx);
+        cx.simulate_keystrokes("alt-z");
+        // 852 - 19 - numbers 3 x 8.4 = 25 - 26 = 782 px of text, (782 - 14 - 2) / 8.4: 91
+        // columns, so rows of 91, 91 and 18.
+        let rows = cx.update(|_, cx| view.read(cx).editor.view_row_count());
+        assert_eq!(rows, 3);
+        let size = scroll(&view, cx).size();
+        assert_eq!(size.content_height, 3.0 * 19.0 + 477.0 - 19.0);
+        wheel(cx, -3.0, 0.0, Modifiers::default());
+        assert_eq!(scroll(&view, cx).left(), 0.0);
+        // End goes to the end of the row, and the cursor stays in it.
+        cx.simulate_keystrokes("end");
+        let (head, row) = cx.update(|_, cx| {
+            let editor = &view.read(cx).editor;
+            (editor.primary().head, editor.view_heads()[0].row)
+        });
+        assert_eq!((head, row), (Position::new(1, 92), 1));
+        cx.simulate_keystrokes("alt-z");
+        let rows = cx.update(|_, cx| view.read(cx).editor.view_row_count());
+        assert_eq!(rows, 1);
+    }
+
     #[gpui::test]
     fn long_lines_scroll_sideways(cx: &mut TestAppContext) {
         let (view, cx) = open(&"x".repeat(200), cx);
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui wrap`
Expect: FAIL, `alt_z_wraps_long_lines_at_the_edge_of_the_view` finds 1 row where it wants 3, and in `clicks_in_wrapped_rows_go_to_their_part_of_the_line` the click on the second row lands at the end of the text.

- [ ] **Step 3: Implement**

`crates/ui/src/editor_font.rs`:

```diff
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index 7d296cc..ee76cdf 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -5,7 +5,8 @@ use std::sync::Arc;
 
 use editor::FontOptions;
 use gpui::{
-    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, TextRun, Window, px, rgb,
+    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, SharedString, TextRun,
+    Window, px, rgb,
 };
 
 #[derive(Clone)]
@@ -17,6 +18,8 @@ pub struct EditorFont {
     pub digit_width: f32,
     /// The width of a typical character.
     pub char_width: f32,
+    /// The width of a typical full-width character, from whichever font has it.
+    pub full_width_char_width: f32,
 }
 
 impl EditorFont {
@@ -37,9 +40,29 @@ impl EditorFont {
         let size = px(options.size_px());
         let id = text_system.resolve_font(&font);
         let width = |c| text_system.layout_width(id, size, c).as_f32();
+        let (digit_width, char_width) = (('0'..='9').map(width).fold(0.0, f32::max), width('n'));
+        // VS Code measures a full-width `m` with the fallbacks too.
+        let full_width = SharedString::new_static("\u{ff4d}");
+        let run = TextRun {
+            len: full_width.len(),
+            font: font.clone(),
+            color: rgb(0).into(),
+            background_color: None,
+            underline: None,
+            strikethrough: None,
+        };
+        let full_width_char_width = text_system
+            .shape_line(full_width, size, &[run], None)
+            .width()
+            .as_f32();
         Self {
-            digit_width: ('0'..='9').map(width).fold(0.0, f32::max),
-            char_width: width('n'),
+            digit_width,
+            char_width,
+            full_width_char_width: if full_width_char_width > 2.0 {
+                full_width_char_width
+            } else {
+                char_width * 2.0
+            },
             line_height: options.line_height_px(),
             font,
             size,
```

`crates/ui/src/editor_mouse.rs`:

```diff
diff --git a/crates/ui/src/editor_mouse.rs b/crates/ui/src/editor_mouse.rs
index a246b16..e2167ea 100644
--- a/crates/ui/src/editor_mouse.rs
+++ b/crates/ui/src/editor_mouse.rs
@@ -5,7 +5,7 @@
 use std::time::Duration;
 
 use buffer::Position;
-use editor::{Unit, display_columns, display_offset, drag_scroll_speed};
+use editor::{Unit, ViewRow, display_columns, display_offset, drag_scroll_speed};
 use gpui::{
     Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Task, Window,
     px,
@@ -19,6 +19,8 @@ const DRAG_SCROLL_INTERVAL: Duration = Duration::from_millis(16);
 /// A place in the text under the mouse.
 pub struct Place {
     pub at: Position,
+    /// At a break of a wrapped line, the place is the end of the row above.
+    row_end: bool,
     /// The line, and how many cells lie to the left. Can lie outside the text.
     cell: (usize, usize),
 }
@@ -41,40 +43,47 @@ impl EditorView {
     /// or end of a line out of view.
     pub fn place_at(&self, pointer: Point<Pixels>, window: &Window) -> Option<Place> {
         let (area, font) = (self.text_area?, self.font.as_ref()?);
-        let buffer = self.editor.buffer();
         let x = f64::from((pointer.x - area.left()).as_f32()) + self.scroll.left();
         let y = f64::from((pointer.y - area.top()).as_f32()) + self.scroll.top();
         let wanted = (y.max(0.0) / f64::from(font.line_height)) as usize + 1;
-        let line = wanted.min(buffer.line_count());
-        let end = buffer.line_max_column(line);
-        let on_line = pointer.y >= area.top() && pointer.y < area.bottom() && wanted == line;
-        let column = if on_line {
-            self.column_at(line, px(x as f32), window)
+        let row_number = wanted.min(self.editor.view_row_count());
+        let row = self.editor.view_row(row_number);
+        let line = row.line;
+        let on_row = pointer.y >= area.top() && pointer.y < area.bottom() && wanted == row_number;
+        let view_column = if on_row {
+            self.column_at(&row, px(x as f32), window)
         } else if pointer.y < area.top() {
-            1
+            row.min_column()
         } else {
-            end
+            row.max_column()
         };
-        // Characters are not always drawn as wide as they count.
-        let cells = if on_line && column < end {
+        let column = row.column(view_column);
+        let row_end =
+            view_column == row.max_column() && column < self.editor.buffer().line_max_column(line);
+        // Characters are not always drawn as wide as they count. Rectangles go by the columns of
+        // whole lines, also where lines wrap.
+        let cells = if on_row && column < row.end_column {
             self.editor.visible_column(line, column)
-        } else {
+        } else if row.start_column == 1 && row.indent == 0 {
             (x.max(0.0) / f64::from(font.char_width)).round() as usize
+        } else {
+            self.editor.visible_column(line, row.end_column)
         };
         Some(Place {
             at: Position::new(line, column),
+            row_end,
             cell: (line, cells),
         })
     }
 
-    /// The column nearest to a distance from the start of a line.
-    fn column_at(&self, line: usize, x: Pixels, window: &Window) -> usize {
+    /// The view column nearest to a distance from the start of a row.
+    fn column_at(&self, row: &ViewRow, x: Pixels, window: &Window) -> usize {
         let tab_size = self.editor.options().tab_size;
-        let Some((text, shaped)) = self.shape_line(line, window) else {
-            return 1;
+        let Some((text, shaped)) = self.shape_row(row, window) else {
+            return row.min_column();
         };
         if x <= px(0.0) {
-            return 1;
+            return row.min_column();
         }
         let offset = shaped.index_for_x(x).unwrap_or(shaped.len());
         let (before, after) = display_columns(&text, tab_size, offset);
@@ -94,7 +103,7 @@ impl EditorView {
         if self.composing.is_some() {
             return;
         }
-        let Some(Place { at, cell }) = self.place_at(event.position, window) else {
+        let Some(Place { at, row_end, cell }) = self.place_at(event.position, window) else {
             return;
         };
         let Modifiers { alt, shift, .. } = event.modifiers;
@@ -120,6 +129,9 @@ impl EditorView {
         } else {
             self.editor.select_at_last(at, unit, shift);
         }
+        if row_end && !columns {
+            self.editor.keep_at_row_end(at);
+        }
         self.selecting = Some(Selecting {
             button: event.button,
             unit,
@@ -194,7 +206,7 @@ impl EditorView {
         else {
             return;
         };
-        let Some(Place { at, cell }) = self.place_at(pointer, window) else {
+        let Some(Place { at, row_end, cell }) = self.place_at(pointer, window) else {
             return;
         };
         let before = self.editor.selections();
@@ -205,6 +217,9 @@ impl EditorView {
         } else {
             self.editor.select_at(at, unit, true);
         }
+        if row_end && !columns {
+            self.editor.keep_at_row_end(at);
+        }
         if self.editor.selections() != before {
             // The mouse is there already, or the text is scrolling towards it.
             self.changed(Reveal::Nothing, cx);
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 01f88c8..27c4621 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -6,8 +6,9 @@ use std::time::Duration;
 
 use buffer::{Position, Range, Selection, TextBuffer};
 use editor::{
-    Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll,
-    ScrollSize, Scrollbar, display_offset, display_text, visible_lines, wheel_pixels, wheel_scroll,
+    Affinity, Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS,
+    Scroll, ScrollSize, Scrollbar, ViewPosition, ViewRow, display_offset, display_text,
+    visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
     App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
@@ -101,6 +102,8 @@ pub struct EditorView {
     pub composing: Option<Composing>,
     /// Scrolls when the text is drawn next: only then are its size and font known.
     reveal: Option<Reveal>,
+    /// Where to scroll after the lines wrapped again, to keep the line at the top.
+    keep_top: Option<f64>,
     focus: FocusHandle,
     /// Whether keys go to this editor: it has the focus, and its window is the active one.
     focused: bool,
@@ -146,6 +149,7 @@ impl EditorView {
             selecting: None,
             composing: None,
             reveal: None,
+            keep_top: None,
             focus: cx.focus_handle(),
             focused: false,
             cursor_visible: true,
@@ -169,13 +173,11 @@ impl EditorView {
             .font
             .get_or_insert_with(|| EditorFont::resolve(&options.font, window))
             .clone();
-        // Cheap: a clone shares the text.
-        let buffer = self.editor.buffer().clone();
         let layout = EditorLayout::compute(LayoutInput {
             width: bounds.size.width.as_f32(),
             glyph_margin_width: font.line_height,
             line_numbers: options.line_numbers != LineNumbers::Off,
-            line_count: buffer.line_count(),
+            line_count: self.editor.buffer().line_count(),
             min_digits: EditorLayout::MIN_DIGITS,
             digit_width: font.digit_width,
             decorations_width: EditorLayout::DECORATIONS_WIDTH,
@@ -188,21 +190,31 @@ impl EditorView {
         self.text_area = Some(content);
         let view_height = f64::from(bounds.size.height.as_f32());
         let line_height = f64::from(font.line_height);
+        self.wrap(&layout, &font);
+        // Cheap: a clone shares the text.
+        let buffer = self.editor.buffer().clone();
+        let row_count = self.editor.view_row_count();
         self.editor
             .set_view_lines((view_height / line_height) as usize);
-        self.resize(&layout, view_height, &font, buffer.line_count());
+        self.resize(&layout, view_height, &font, row_count);
+        if let Some(top) = self.keep_top.take() {
+            self.scroll.scroll_to(self.scroll.left(), top);
+        }
         if let Some(reveal) = self.reveal.take() {
             let width = self.reveal(reveal, window);
             self.max_line_width = self.max_line_width.max(width);
-            self.resize(&layout, view_height, &font, buffer.line_count());
+            self.resize(&layout, view_height, &font, row_count);
             self.scroll_to_reveal(reveal, window);
         }
 
         let text_left = content.left() - px(self.scroll.left() as f32);
         let numbers_left = bounds.left() + px(layout.line_numbers_left);
         let selections = self.editor.selections();
+        let heads = self.editor.view_heads();
         let primary = selections[0].head.line;
         let only_cursors = selections.iter().all(|s| s.range().is_empty());
+        // With wrapping at the edge of the view, all rows of the cursor's line are current.
+        let whole_lines = self.editor.wrapping() && self.editor.word_wrap().at_viewport();
         let mut frame = Frame {
             line_height: px(font.line_height),
             content,
@@ -228,22 +240,38 @@ impl EditorView {
             bars: Vec::new(),
         };
         let mut strips = vec![Vec::new(); selections.len()];
-        let visible = visible_lines(&self.scroll, line_height, buffer.line_count());
+        let visible = visible_lines(&self.scroll, line_height, row_count);
+        let lines_in_view = if visible.is_empty() {
+            1..1
+        } else {
+            let first = self.editor.view_row(visible.start).line;
+            first..self.editor.view_row(visible.end - 1).line + 1
+        };
         // The matches change with the text; search again before they are drawn.
         self.editor.refresh_find();
+        // A range from the row it starts in to the row it ends in.
+        let to_rows = |range: &Range| {
+            let start = self.editor.to_view(range.start, Affinity::Right);
+            (
+                start,
+                self.editor.to_view(range.end, Affinity::Left).max(start),
+            )
+        };
+        let selection_rows: Vec<_> = selections.iter().map(|s| to_rows(&s.range())).collect();
         let highlights = self.editor.find_highlights().unwrap_or_default();
-        let in_view =
-            |range: &&Range| range.end.line >= visible.start && range.start.line < visible.end;
-        let mut find_ranges: Vec<(Range, u32)> = highlights
+        let in_view = |range: &&Range| {
+            range.end.line >= lines_in_view.start && range.start.line < lines_in_view.end
+        };
+        let mut find_ranges: Vec<((ViewPosition, ViewPosition), u32)> = highlights
             .matches
             .iter()
             .filter(in_view)
-            .map(|range| (*range, colors::EDITOR_SEARCH_MATCH))
+            .map(|range| (to_rows(range), colors::EDITOR_SEARCH_MATCH))
             .collect();
         find_ranges.extend(
             highlights
                 .current
-                .map(|range| (range, colors::EDITOR_SEARCH_MATCH_ACTIVE)),
+                .map(|range| (to_rows(&range), colors::EDITOR_SEARCH_MATCH_ACTIVE)),
         );
         let mut find_lines: Vec<(Range, u32)> = highlights
             .scopes
@@ -257,10 +285,13 @@ impl EditorView {
                 .map(|range| (range, colors::EDITOR_CURRENT_LINE)),
         );
         let mut width = 0.0_f64;
-        for line in visible.clone() {
+        for row in visible.clone() {
+            let view_row = self.editor.view_row(row);
+            let line = view_row.line;
             // Subtract as f64: both numbers can be too large for f32, the result is not.
-            let y = bounds.top() + px(((line - 1) as f64 * line_height - self.scroll.top()) as f32);
-            if let Some(number) = line_numbers.at(line, primary, buffer.line_count()) {
+            let y = bounds.top() + px(((row - 1) as f64 * line_height - self.scroll.top()) as f32);
+            let number = line_numbers.at(line, primary, buffer.line_count());
+            if let Some(number) = number.filter(|_| view_row.index == 0) {
                 let color = if line == primary {
                     colors::EDITOR_LINE_NUMBER_ACTIVE
                 } else {
@@ -270,71 +301,71 @@ impl EditorView {
                 let origin = window.pixel_snap_point(point(numbers_left, y));
                 frame.numbers.push((origin, number));
             }
-            // Without a font there is no line, but the font is there by now.
-            let Some((text, shaped)) = self.shape_line(line, window) else {
+            // Without a font there is no row, but the font is there by now.
+            let Some((text, shaped)) = self.shape_row(&view_row, window) else {
                 continue;
             };
             width = width.max(f64::from(shaped.width().as_f32()));
             let origin = window.pixel_snap_point(point(text_left, y));
             let x = |column| origin.x + shaped.x_for_index(display_offset(&text, tab_size, column));
+            // The line break counts as one character, after the last row of a line.
+            let row_end = if view_row.end_column == buffer.line_max_column(line) {
+                origin.x + shaped.width() + px(font.char_width)
+            } else {
+                origin.x + shaped.width()
+            };
+            let current_row = || {
+                let row = point(content.left(), origin.y);
+                Bounds::new(row, size(content.size.width, frame.line_height))
+            };
             for (index, selection) in selections.iter().enumerate() {
-                let range = selection.range();
-                if selection.head.line == line {
-                    let cursor = cursor_bounds(x(selection.head.column), origin.y, content, &font);
+                let current = if whole_lines {
+                    selection.head.line == line
+                } else {
+                    heads[index].row == row
+                };
+                if only_cursors && current {
+                    frame.current_lines.push(current_row());
+                }
+                if heads[index].row == row {
+                    let cursor = cursor_bounds(x(heads[index].column), origin.y, content, &font);
                     frame.cursors.push(cursor);
-                    if only_cursors {
-                        let row = point(content.left(), origin.y);
-                        let row = Bounds::new(row, size(content.size.width, frame.line_height));
-                        frame.current_lines.push(row);
-                    }
                 }
-                if range.is_empty() || !(range.start.line..=range.end.line).contains(&line) {
+                let (start, end) = selection_rows[index];
+                if selection.range().is_empty() || !(start.row..=end.row).contains(&row) {
                     continue;
                 }
-                let starts_here = line == range.start.line;
-                let ends_here = line == range.end.line;
-                if ends_here && range.end.column == 1 {
+                let (starts_here, ends_here) = (row == start.row, row == end.row);
+                if ends_here && end.column == 1 {
                     continue;
                 }
                 let left = if starts_here {
-                    x(range.start.column)
+                    x(start.column)
                 } else {
                     origin.x
                 };
-                let right = if ends_here {
-                    x(range.end.column)
-                } else {
-                    // The line break counts as one character.
-                    origin.x + shaped.width() + px(font.char_width)
-                };
+                let right = if ends_here { x(end.column) } else { row_end };
                 let top = origin.y;
                 strips[index].push(Strip { top, left, right });
             }
-            let row = |color| {
-                let row = point(content.left(), origin.y);
-                (
-                    Bounds::new(row, size(content.size.width, frame.line_height)),
-                    color,
-                )
-            };
             for (range, color) in &find_lines {
                 if (range.start.line..=range.end.line).contains(&line) {
-                    frame.find_lines.push(row(*color));
+                    frame.find_lines.push((current_row(), *color));
                 }
             }
-            for (range, color) in &find_ranges {
-                if !(range.start.line..=range.end.line).contains(&line) {
+            for ((start, end), color) in &find_ranges {
+                if !(start.row..=end.row).contains(&row) {
                     continue;
                 }
-                let left = if line == range.start.line {
-                    x(range.start.column)
+                let left = if row == start.row {
+                    x(start.column)
                 } else {
                     origin.x
                 };
-                let right = if line == range.end.line {
-                    x(range.end.column)
+                let right = if row == end.row {
+                    x(end.column)
                 } else {
-                    origin.x + shaped.width() + px(font.char_width)
+                    row_end
                 };
                 // An empty match, such as one of `^`, shows as a thin line.
                 let width = (right - left).max(px(2.0));
@@ -342,10 +373,14 @@ impl EditorView {
                 frame.find_matches.push((bounds, *color));
             }
             if let Some(Composing { before, after }) = self.composing
-                && line == primary
+                && heads[0].row == row
             {
                 let column = selections[0].head.column;
-                let (left, right) = (x(column.saturating_sub(before).max(1)), x(column + after));
+                let view_column = |column| view_row.view_column(column);
+                let (left, right) = (
+                    x(view_column(column.saturating_sub(before).max(1))),
+                    x(view_column(column + after)),
+                );
                 let top = origin.y + frame.line_height - px(1.0);
                 let underline = Bounds::new(point(left, top), size(right - left, px(1.0)));
                 frame.composing = Some(underline);
@@ -361,30 +396,58 @@ impl EditorView {
             frame.selections.extend(quads);
         }
         // With the whole text in view, its width is known again.
-        self.max_line_width = if visible == (1..buffer.line_count() + 1) {
+        self.max_line_width = if visible == (1..row_count + 1) {
             width
         } else {
             self.max_line_width.max(width)
         };
         // Again, now that the width of these lines is known.
-        self.resize(&layout, view_height, &font, buffer.line_count());
+        self.resize(&layout, view_height, &font, row_count);
         frame.bars = self.bars(content, window);
         frame
     }
 
-    /// A line as it is drawn, and the part of its text that is.
-    pub fn shape_line(&self, line: usize, window: &Window) -> Option<(String, ShapedLine)> {
+    /// Wraps the lines for the width of the view, as `editor.wordWrap` says. The line at the top
+    /// stays there.
+    fn wrap(&mut self, layout: &EditorLayout, font: &EditorFont) {
+        let char_width = f64::from(font.char_width);
+        let column = self.editor.word_wrap().column(
+            self.editor.options().word_wrap_column,
+            f64::from(layout.content_width),
+            VERTICAL_SCROLLBAR_WIDTH,
+            char_width,
+        );
+        let full_width = f64::from(font.full_width_char_width) / char_width;
+        let options = column.map(|column| self.editor.wrap_options(column, full_width));
+        let line_height = f64::from(font.line_height);
+        let top_row = (self.scroll.top() / line_height) as usize + 1;
+        let top = self.editor.to_model(ViewPosition {
+            row: top_row,
+            column: 1,
+        });
+        let below_top = self.scroll.top() - (top_row - 1) as f64 * line_height;
+        if self.editor.set_wrap(options) {
+            self.max_line_width = 0.0;
+            let row = self.editor.to_view(top, Affinity::Right).row;
+            self.keep_top = Some((row - 1) as f64 * line_height + below_top);
+        }
+    }
+
+    /// A row as it is drawn, and the part of its text that is: the indentation of a wrapped row
+    /// as spaces, and the part of the line in the row.
+    pub fn shape_row(&self, row: &ViewRow, window: &Window) -> Option<(String, ShapedLine)> {
         let font = self.font.as_ref()?;
         // One more than is drawn, so the cut shows.
-        let text = self.editor.buffer().line_prefix(line, MAX_LINE_CHARS + 1);
+        let text = self.editor.view_row_text(row, MAX_LINE_CHARS + 1);
         let display = display_text(&text, self.editor.options().tab_size);
         let shaped = shape(display, font, colors::EDITOR_FG, window);
-        Some((text.into(), shaped))
+        Some((text, shaped))
     }
 
-    /// How far a place is from the start of its line, and the width of that line.
-    fn x_at(&self, at: Position, window: &Window) -> (f64, f64) {
-        let Some((text, shaped)) = self.shape_line(at.line, window) else {
+    /// How far a place in the rows is from the start of its row, and the width of that row.
+    fn x_at(&self, at: ViewPosition, window: &Window) -> (f64, f64) {
+        let row = self.editor.view_row(at.row);
+        let Some((text, shaped)) = self.shape_row(&row, window) else {
             return (0.0, 0.0);
         };
         let offset = display_offset(&text, self.editor.options().tab_size, at.column);
@@ -395,8 +458,14 @@ impl EditorView {
     /// The top left corner of a place in the window, and the line height.
     pub fn point_at(&self, at: Position, window: &Window) -> Option<(Point<Pixels>, Pixels)> {
         let (area, font) = (self.text_area?, self.font.as_ref()?);
+        // The primary cursor can show at the end of the row before.
+        let at = if at == self.editor.primary().head {
+            self.editor.view_heads()[0]
+        } else {
+            self.editor.to_view(at, Affinity::Right)
+        };
         let x = self.x_at(at, window).0 - self.scroll.left();
-        let y = (at.line - 1) as f64 * f64::from(font.line_height) - self.scroll.top();
+        let y = (at.row - 1) as f64 * f64::from(font.line_height) - self.scroll.top();
         let origin = area.origin + point(px(x as f32), px(y as f32));
         Some((origin, px(font.line_height)))
     }
@@ -455,23 +524,27 @@ impl EditorView {
         });
     }
 
-    /// The places that must come into view: from the first to the last.
-    fn revealed(&self, reveal: Reveal) -> Option<(Position, Position)> {
+    /// The places that must come into view, in rows: from the first to the last.
+    fn revealed(&self, reveal: Reveal) -> Option<(ViewPosition, ViewPosition)> {
         let selections = self.editor.selections();
         let ends = |selection: &Selection| {
             let range = selection.range();
-            (range.start, range.end)
+            let start = self.editor.to_view(range.start, Affinity::Right);
+            (
+                start,
+                self.editor.to_view(range.end, Affinity::Left).max(start),
+            )
         };
         match reveal {
             Reveal::Nothing => None,
             Reveal::All | Reveal::Minimal | Reveal::MinimalVertical if selections.len() == 1 => {
-                let head = selections[0].head;
+                let head = self.editor.view_heads()[0];
                 Some((head, head))
             }
             Reveal::All | Reveal::Minimal | Reveal::MinimalVertical => {
-                let starts = selections.iter().map(|selection| ends(selection).0);
-                let last = selections.iter().map(|selection| ends(selection).1);
-                starts.min().zip(last.max())
+                let all: Vec<_> = selections.iter().map(ends).collect();
+                let first = all.iter().map(|(start, _)| *start).min();
+                first.zip(all.iter().map(|(_, end)| *end).max())
             }
             Reveal::Top => selections.iter().map(ends).min(),
             Reveal::Bottom => selections.iter().map(ends).max(),
@@ -479,12 +552,17 @@ impl EditorView {
         }
     }
 
-    /// The width of the line that must come into view, so that there is room to scroll there.
+    /// The width of the row that must come into view, so that there is room to scroll there.
     fn reveal(&self, reveal: Reveal, window: &Window) -> f64 {
         let last = self.revealed(reveal).map(|(_, last)| last);
         last.map_or(0.0, |last| self.x_at(last, window).1)
     }
 
+    /// Whether lines wrap at the edge of the view, so that nothing scrolls sideways.
+    fn wraps_at_viewport(&self) -> bool {
+        self.editor.wrapping() && self.editor.word_wrap().at_viewport()
+    }
+
     /// Scrolls as little as needed. Follows `_computeScrollTopToRevealRange` and
     /// `_computeScrollLeftToReveal` in VS Code's `viewLines.ts`.
     fn scroll_to_reveal(&mut self, reveal: Reveal, window: &Window) {
@@ -498,8 +576,8 @@ impl EditorView {
             Reveal::Minimal | Reveal::MinimalVertical => 0,
             _ => 1,
         };
-        let start = (first.line - 1) as f64 * line_height;
-        let end = (last.line + below) as f64 * line_height;
+        let start = (first.row - 1) as f64 * line_height;
+        let end = (last.row + below) as f64 * line_height;
         let (mut left, mut top) = (self.scroll.left(), self.scroll.top());
         let in_view = start >= top && end <= top + size.view_height;
         if reveal == Reveal::LastInCenter && !in_view {
@@ -507,7 +585,8 @@ impl EditorView {
         } else if first == last || end - start <= size.view_height {
             top = editor::reveal(top, size.view_height, start..end);
         }
-        if first.line == last.line && reveal != Reveal::MinimalVertical {
+        let sideways = reveal != Reveal::MinimalVertical && !self.wraps_at_viewport();
+        if first.row == last.row && sideways {
             let view = size.view_width - VERTICAL_SCROLLBAR_WIDTH;
             let start = (self.x_at(first, window).0 - REVEAL_LEFT).max(0.0);
             let end = self.x_at(last, window).0 + REVEAL_RIGHT;
@@ -642,13 +721,18 @@ impl EditorView {
         layout: &EditorLayout,
         view_height: f64,
         font: &EditorFont,
-        line_count: usize,
+        row_count: usize,
     ) {
         let line_height = f64::from(font.line_height);
         let view_width = f64::from(layout.content_width);
-        let content_width = self.max_line_width
-            + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
-            + VERTICAL_SCROLLBAR_WIDTH;
+        // `_computeContentWidth` in VS Code's `viewLayout.ts`.
+        let content_width = if self.wraps_at_viewport() {
+            self.max_line_width
+        } else {
+            self.max_line_width
+                + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
+                + VERTICAL_SCROLLBAR_WIDTH
+        };
         let below_last_line = if self.editor.options().scroll_beyond_last_line {
             (view_height - line_height).max(0.0)
         } else if content_width > view_width {
@@ -660,7 +744,7 @@ impl EditorView {
             view_width,
             view_height,
             content_width,
-            content_height: line_count as f64 * line_height + below_last_line,
+            content_height: row_count as f64 * line_height + below_last_line,
         });
     }
 }
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass.

- [ ] **Step 5: Look at it**

`cargo run --release -p app -- <file with long lines>`, with `"editor.wordWrap": "on"` and `"editor.wrappingIndent": "indent"` in the user's `settings.json`. Expect: long lines wrap at the edge of the text with one indent more, line numbers only on the first row, no horizontal scrollbar; Alt+Z unwraps them and wraps them again; End stays in the row, a second End goes to the end of the line; a click after the end of a row puts the cursor there.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/ui
git commit -m "feat(ui): draw wrapped rows"
```

---

### Task 7: Measure, decide on mimalloc, update the documents, open and merge the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`
- Maybe: `crates/app/Cargo.toml`, `crates/app/src/main.rs`, `docs/reference/crates.md` (only if `mimalloc` is adopted)

**Interfaces:**
- Consumes: the app from Task 6; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07; `D:\bench\p12.json`.
- Produces: the measured P12 rows, the allocator decision, and the merged PR.

- [ ] **Step 1: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time. If it prints `NOT SMOOTH`, do not loosen the limit: use `systematic-debugging`.

- [ ] **Step 2: Measure startup and idle use, with the usual file and with 100 MB**

If `D:\bench\large\100mb.rs` is missing, make it:

```powershell
New-Item -ItemType Directory -Force D:\bench\large | Out-Null
$text = (Get-ChildItem D:\repos\xscode\crates -Recurse -Filter *.rs | Get-Content -Raw) -join "`n"
$out = [IO.File]::CreateText('D:\bench\large\100mb.rs')
while ($out.BaseStream.Length -lt 100MB) { $out.Write($text) }
$out.Close()
```

Then:

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
foreach ($scenario in 'xscode-app', 'xscode-100mb') {
    & $bench startup --config D:\bench\p12.json --scenario $scenario --out D:\bench\results\p12.jsonl
    & $bench idle --config D:\bench\p12.json --scenario $scenario --out D:\bench\results\p12.jsonl
}
& $bench report D:\bench\results\p12.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms with the usual file. P11 had 68 MiB, 0.21 % and 520 ms. With 100 MB: the window shows its text in about a second, and the memory is about the size of the text plus the usual. The idle runs take about 40 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 3: Try `mimalloc`**

On a scratch branch, add `mimalloc` to `crates/app` (`cargo add -p app mimalloc`), and in `crates/app/src/main.rs`:

```rust
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
```

Measure both scenarios as in Step 2, into `D:\bench\results\p12-mimalloc.jsonl`, and run `large_file_ops` from Task 1 with and without it (`cargo add -p editor --dev mimalloc` and the same two lines in the example). Adopt it only if it is clearly better, more than the spread between runs, in startup, memory or the timed commands, and not worse in any. Otherwise drop the branch and write the numbers into the design document. If it is adopted: review it in `docs/reference/crates.md` and `scripts/crate-review.ps1` as P11 did with `regress`, run `cargo deny check`, and commit it as `perf(app): use mimalloc` on the feature branch.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P11" row, with the measured values:

```markdown
| Our app, P12 (word wrap) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
| Our app, P12, 100 MB file | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the Tech stack, replace the row of the allocator with what Step 3 decided, with its numbers.

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Word wrap as in VS Code (`editor.wordWrap`, `wordWrapColumn`, `wrappingIndent`, Alt+Z), and files of 100 MB that open, scroll and search without stalling
```

- Replace "**Next:** word wrap and large files." with "**Next:** auto-save and backups."
- In the performance table, put the new startup, memory and CPU.
- In the table of crates, change the row of `editor` to:

```markdown
| [`editor`](crates/editor) | Cursors, typing, clipboard, find and replace, word wrap, settings, layout and scrolling rules | Working |
```

- In the roadmap, change "7 of 9 phases done" to "8 of 9 phases done".

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 6: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test, in one commit, and record it under "Changes made while building".

- [ ] **Step 7: Commit, push, open the PR, merge**

```powershell
git add README.md docs
git commit -m "docs: record the P12 word wrap decisions and measurements"
git push -u origin feat/p12-word-wrap-and-large-files
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the differences from VS Code under "Decisions made while planning", and the measurements. Wait for CI (fmt, linux, windows, deny, advisories). When it passes, squash-merge with the title "P12: word wrap and large files (#<number>)", delete the branch, and pull `main`.

---

## Done when

- `editor.wordWrap` `on`, `wordWrapColumn` and `bounded` wrap lines where VS Code does, with `wrappingIndent`; Alt+Z turns it on and off.
- Up, Down, Page Up, Page Down, Home and End move in rows as VS Code; clicks, selections, find matches and the cursor are drawn in their rows.
- VS Code's line break and wrapped cursor tests pass, apart from "VS Code tests not ported".
- The 100 MB file opens in about a second, and a search over it without matches takes well under half a second.
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **P16, with folding, which also changes rows:** `editor.wrappingStrategy: "advanced"`, `editor.wordBreak`, rectangle selection by rows, and the break characters as settings. The design document names them there.
- **No phase:** the word wrap indicator (off by default in VS Code) and wrapping in the find widget's inputs.
- Folding and sticky scroll, which also change rows (P16, P18)
- Syntax highlighting turned off for large files, as VS Code does over 20 MB (P14)
- Opening files over the memory of the machine; files are read whole, as in VS Code

## Changes made while building

- Builds ran in the Visual Studio dev shell (`msvcrt.lib` and `excpt.h` otherwise).
- Task 4: the commit first left the test of `settings` without the three new fields of `EditorOptions`, so the workspace did not build its tests. The fix, defaults in that test with the imports in its module, went into the same commit, and this plan now has it in Task 4; Task 5's test then changes those defaults.
- Task 7, Step 6, `/code-review` found five things. Three held up, each fixed with a test that failed first: an undo or redo that also changed the line endings left the rows of the old text (now the rows are built again); tabs in a wrapped row were drawn from column 0, where VS Code starts at the visible column of the break (`ViewRow::start_visible`, and `display_text_from`, `display_offset_from` and `display_columns_from` in `display.rs`); and an edit while a search waited searched at once on the next paint (now the old matches are dropped until the waiting search runs). Two did not: keeping only the last of two quick find changes is what VS Code's `_startSearchingTimer` does too, and Alt+Z with `wordWrapColumn` turns wrapping off in VS Code as well (`wrappingColumn === -1 ? 'on' : 'off'`).
- Task 7, Step 6 came before Steps 2 and 3, so the measurements are of the reviewed code. The `mimalloc` build had one idle run per scenario instead of three.
- Task 7, Steps 2 and 3: P12 measured 652 ms (601–727), 68 MiB and 0.36 % with the usual file, and 794 ms (762–894), 177 MiB and 0.36 % with 100 MB; all within the targets. Startup with the usual file is above P11's 520 ms, but inside P11's own spread (487–653). `mimalloc` used 14 MiB more memory in both scenarios and showed no clear gain in startup or the timed commands, so it was not adopted.
- Task 6, Step 5: looked at on the tested code before it was split into tasks (same tree), from a screenshot: long lines wrap with one indent more, line numbers only on first rows.

## Self-review (2026-12-18)

1. **Spec coverage.** "Word wrap": Tasks 3 to 6, with VS Code's settings and Alt+Z. "Lazy work for huge files": Task 1 (lines read in a row), Task 2 (the search that waits), and Task 4 (no wrapping over 20 MB or 300 000 lines). "A 100 MB file opens without stalling": measured in Task 7 Step 2. The allocator decision that the design document left to P12: Task 7 Step 3. #26393, which P11 left to this phase: Task 4.
2. **Placeholders.** Only the `<…>` values in Task 7 Step 4, which are measured in Step 2, and the allocator row, which Step 3 decides.
3. **Names.** The code blocks were generated from the six task commits, whose last state was built and tested, so the names in them match. The Interfaces blocks were checked against them.
4. **Order.** Task 3 comes before Task 4 because the rows need the breaks; Task 5 needs `WordWrap` from Task 4; Task 6 needs all of them. Tasks 1 and 2 stand alone.
