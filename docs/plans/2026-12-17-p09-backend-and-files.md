# P09 Backend and Files Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** You can open, edit and save files in the window, and a file that you open and save keeps every byte you did not edit.

**Architecture:** A new UI-free crate `encoding` turns the bytes of a file into text and back. The `backend` crate gets the `Backend` trait with `read` and `write`, and `LocalBackend` for files on this machine. In `ui`, `files.rs` ties them together: it reads and writes in the background, one operation at a time, and asks the questions about unsaved, changed and read-only files.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer` and `editor` crates from P06 and P08. New dependencies, both reviewed in `docs/reference/crates.md`: `encoding_rs` 0.8.44 and `chardetng` 1.0.0.

**Design source:** `docs/design/XSCode design document.md`: P09 row ("`Backend` trait, `LocalBackend`, open and save, encodings, line endings, dirty state" / "Files round-trip byte-for-byte"), Backend abstraction, Editor core, Tech stack ("Encodings"), and the open question about mixed line endings.

## Decisions made while planning

From the design document, VS Code's source and GPUI's source. None was put to the user separately, so change them in review. The first one answers an open question of the design document.

| Question | Answer |
| --- | --- |
| **Mixed line endings** | Kept. The buffer holds the text exactly as it is in the file, and new lines get the ending that most lines have. VS Code makes them all the same on loading, so there one edit can change every line of the file. |
| What the trait covers | `read` and `write`. The other calls in the design document come with the phase that uses them. |
| How calls are async | They return a boxed future. `LocalBackend` does the work on the thread that polls it, which is one of GPUI's background threads. No tokio until there is a remote backend. A local read that has started cannot be stopped. |
| Detecting the encoding | Byte order mark, then zero bytes (UTF-16 without a mark, or binary), then valid UTF-8, then a guess. VS Code only guesses when a setting says so, and otherwise shows `�` for a Windows 1252 file. Here a guess only counts if it gives the same bytes back, with Windows 1252 as the last resort: it has a character for every byte. |
| Byte order marks | A file keeps the mark it had, or had not. VS Code adds one to UTF-16 files that had none. |
| Bytes that are not valid | Only possible behind a byte order mark. They show as `�`, and the first save asks before it loses them. |
| Characters the encoding lacks | The save fails and offers to save as UTF-8, so nothing is replaced without asking. |
| Binary files | Not shown, with a message. |
| Changed by another program | VS Code's rule: a later time and another size, unless the content is already what is being saved. Then the save asks. So a change that keeps the size is overwritten, as in VS Code. Watching files comes in P21. |
| How a file is written | In place, as in VS Code. That keeps permissions, links and alternate streams. A crash during the write can leave half a file. |
| Read-only files | The save asks, and then makes the file writable. |
| A file that does not exist | From the command line it opens as a new file with that name, and saving creates it, with its folder. |
| Unsaved changes | The file is changed when its text differs from the last save, so undoing back to it counts as unchanged. The title then has a `●` in front. |
| Closing | Asks when there are unsaved changes, and waits for a running save. When Windows itself shuts down, changes are still lost (P13). |
| One file at a time | Opening a file replaces the one that is shown. Tabs come in P22. |
| Keys | Ctrl+N, Ctrl+O, Ctrl+S and Ctrl+Shift+S, with VS Code's command ids, in the table from P08. They also work without an open file. |
| Undo after a save | A save ends the undo step, so undo stops at the saved text. |
| Left out | Opening or saving with another encoding, changing the line ending from the window, comparing with the version on disk, saving as administrator, and dragging a file into the window. |

## VS Code tests not ported

- Choosing an encoding, the list of candidate encodings, and encodings from settings: P10 and P20.
- Reading in pieces (`toDecodeStream`) and the large GBK and PDF files: P12.
- Saving in parallel, reverting, backups and save participants of `textFileEditorModel.test.ts`: P13 and later.
- The whole-text replacement and read-only editor tests that P08 left for P09 (#44805): opening a file makes a new `Editor`, so nothing replaces the whole text yet, and a read-only file can be edited.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `buffer`, `editor`, `encoding` and `backend` stay UI-free and build on Linux.
- The UI thread never waits for a file: every `Backend` call runs inside `background_spawn`.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Source files are LF. Use the Write tool, not `Set-Content`. Never open and save the fixtures of `encoding`: their exact bytes are the test.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- Cargo updates `Cargo.lock` on the first build after a `Cargo.toml` change. Commit it with the task.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-17)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `a62a55f`. |
| `crates/buffer` | `TextBuffer::new` makes all line endings the same. `TextModel` has an `alternative_version` that undo brings back. |
| `crates/backend` | Empty, apart from a comment. |
| `crates/ui` | Shows text that `app` read as UTF-8 before the window opened. Closing loses edits without a question. |
| `encoding_rs`, `chardetng` | Not in `Cargo.lock` yet. `cargo deny` accepts them without a change to `deny.toml`. |
| VS Code source | `.opensrc/vscode` at tag 1.150.0, with the encoding fixtures. |
| Code in this plan | Built and run outside the repo, task by task. After every task the tests pass and clippy is clean on Windows. Clippy also passes for the four UI-free crates on `x86_64-unknown-linux-musl`. In a release build, a Windows 1252 file with mixed line endings was opened, changed, and saved from the question at closing, and only the typed byte was added. One run of the scroll example was smooth, and `check-window-restore.ps1` passed. Not tried: the real file dialogs, the questions other than the one at closing, the tests on Linux, and the benchmarks. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/buffer/src/text_buffer.rs`, `text_buffer/edits.rs` | Modify | `TextBuffer::exact`; edits that never join two line breaks |
| `crates/buffer/src/undo.rs`, `model.rs`, `eol.rs`, `lib.rs` | Modify | Undoing a change of mixed line endings; `normalize` for other crates |
| `crates/editor/src/editor.rs`, `clipboard.rs`, `multi_cursor.rs` | Modify | Version and undo stop for saving; copying and finding text with mixed line endings |
| `crates/encoding/` | Create | Bytes to text and back; finding the encoding |
| `crates/backend/src/lib.rs` | Modify | The `Backend` trait and its types |
| `crates/backend/src/local.rs` | Create | Files on this machine |
| `crates/ui/src/files.rs` | Create | Opening, saving, the title, and the questions |
| `crates/ui/src/shell.rs` | Modify | Holds the backend and the open file; keys without an editor; closing |
| `crates/ui/src/lib.rs`, `title_bar.rs`, `editor_view.rs`, `editor_keys.rs`, `window_state.rs` | Modify | Options, title, keys, saving the placement |
| `crates/ui/examples/scroll.rs`, `crates/app/src/main.rs` | Modify | Pass a backend, and a path in place of text |
| `crates/*/tests/`, `crates/ui/src/files/tests.rs` | Create, modify | Tests |
| `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md` | Modify | Results and decisions |

---

### Task 1: Keep mixed line endings

**Files:**
- Modify: `crates/buffer/src/eol.rs`, `lib.rs`, `model.rs`, `text_buffer.rs`, `text_buffer/edits.rs`, `undo.rs`
- Modify: `crates/editor/Cargo.toml`, `crates/editor/src/clipboard.rs`, `editor.rs`, `multi_cursor.rs`, `Cargo.lock`
- Test: `crates/buffer/tests/edits.rs`, `tests/undo.rs`, `crates/editor/tests/clipboard.rs`, `tests/line_endings.rs`

**Interfaces:**
- Consumes: `TextBuffer`, `TextModel` and `Editor` as they are on `main`.
- Produces:
  - `TextBuffer::exact(text: &str, default_eol: Eol) -> TextBuffer`: keeps mixed line endings and a U+FEFF at the start. `eol()` is the ending of new lines.
  - `buffer::normalize(text: &str, eol: Eol) -> Cow<str>`
  - `Editor::alternative_version(&self) -> u64` and `Editor::push_undo_stop(&mut self)`

A lone `\r` needs care: when an edit brings a `\n` behind it, two line breaks would become one. The property tests compare every edit and command with the same text with equal line endings.

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p09-backend-and-files
git add docs/plans/2026-12-17-p09-backend-and-files.md
git commit -m "docs: plan P09 backend and files"
```

- [ ] **Step 2: Write the failing tests**

Change `crates/buffer/tests/edits.rs`:

```diff
--- a/crates/buffer/tests/edits.rs
+++ b/crates/buffer/tests/edits.rs
@@ -4,6 +4,7 @@
 //! other columns than upstream.
 
 use buffer::{Edit, EditError, Eol, Range, TextBuffer};
+use proptest::prelude::*;
 
 const LINES: [&str; 5] = [
     "My First Line",
@@ -398,3 +399,62 @@ fn a_buffer_made_by_edits_equals_one_made_at_once() {
     edited.apply_edits(&[insert(1, 2, "bc")]).unwrap();
     assert_eq!(edited, buffer("abcde"));
 }
+
+#[test]
+fn an_edit_leaves_other_line_endings_alone() {
+    let mut buffer = TextBuffer::exact("a\r\nb\nc\rd\r\n", Eol::Lf);
+    assert_eq!(buffer.eol(), Eol::CrLf);
+    let edit = Edit::new(Range::new(2, 2, 2, 2), "\nx");
+    buffer.apply_edits(&[edit]).unwrap();
+    assert_eq!(buffer.text(), "a\r\nb\r\nx\nc\rd\r\n");
+}
+
+#[test]
+fn two_line_breaks_never_become_one() {
+    // Enter behind a lone \r, and deleting the text between a lone \r and a \n.
+    for (text, range, new) in [
+        ("a\rb\nc\n", Range::new(2, 1, 2, 1), "\n"),
+        ("a\rb\nc\n", Range::new(2, 1, 2, 2), ""),
+    ] {
+        let mut exact = TextBuffer::exact(text, Eol::Lf);
+        let mut same = TextBuffer::new(text, Eol::Lf);
+        exact.apply_edits(&[Edit::new(range, new)]).unwrap();
+        same.apply_edits(&[Edit::new(range, new)]).unwrap();
+        assert_eq!(lines(&exact), lines(&same));
+    }
+}
+
+#[test]
+fn two_line_breaks_never_become_one_in_a_batch() {
+    // The first edit takes the \n of line 2, so the \r of line 1 comes before the \n of line 3.
+    let mut buffer = TextBuffer::exact("a\rb\n\nc", Eol::Lf);
+    let edits = [
+        Edit::new(Range::new(2, 1, 2, 2), ""),
+        Edit::new(Range::new(2, 2, 3, 1), ""),
+    ];
+    buffer.apply_edits(&edits).unwrap();
+    assert_eq!(lines(&buffer), ["a", "", "c"]);
+}
+
+proptest! {
+    /// Whatever the line endings are, an edit gives the same lines and the same places.
+    #[test]
+    fn edits_do_not_depend_on_the_line_endings(
+        text in "[ab\r\n]{0,20}",
+        edits in prop::collection::vec(
+            (0..8usize, 0..6usize, 0..8usize, 0..6usize, "[xy\n]{0,4}"),
+            0..10,
+        ),
+    ) {
+        let mut exact = TextBuffer::exact(&text, Eol::Lf);
+        let mut same = TextBuffer::new(&text, Eol::Lf);
+        for (a, b, c, d, text) in edits {
+            let edit = Edit::new(Range::new(a, b, c, d), text);
+            let one = exact.apply_edits(std::slice::from_ref(&edit)).unwrap();
+            let other = same.apply_edits(&[edit]).unwrap();
+            prop_assert_eq!(lines(&exact), lines(&same));
+            prop_assert_eq!(one[0].old_range, other[0].old_range);
+            prop_assert_eq!(one[0].new_range, other[0].new_range);
+        }
+    }
+}
```

Change `crates/buffer/tests/undo.rs`:

```diff
--- a/crates/buffer/tests/undo.rs
+++ b/crates/buffer/tests/undo.rs
@@ -228,6 +228,18 @@ fn edits_below_the_first_line_survive_a_line_ending_change() {
     assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd\r\ne");
 }
 
+#[test]
+fn mixed_line_endings_come_back() {
+    let mut model = TextModel::new(TextBuffer::exact("a\r\nb\nc\rd", Eol::Lf));
+    push(&mut model, &[insert(1, 2, "x")]);
+    assert!(model.push_eol(Eol::Lf));
+    assert_eq!(model.buffer().text(), "ax\nb\nc\nd");
+    model.undo();
+    assert_eq!(model.buffer().text(), "a\r\nb\nc\rd");
+    model.redo();
+    assert_eq!(model.buffer().text(), "ax\nb\nc\nd");
+}
+
 #[derive(Debug, Clone)]
 enum Action {
     /// Two lines and columns, and the new text.
@@ -252,9 +264,14 @@ proptest! {
     #[test]
     fn undo_all_and_redo_all(
         text in "[ab\r\n]{0,20}",
+        exact in any::<bool>(),
         actions in prop::collection::vec(action(), 0..25),
     ) {
-        let mut model = model(&text);
+        let mut model = if exact {
+            TextModel::new(TextBuffer::exact(&text, Eol::Lf))
+        } else {
+            model(&text)
+        };
         let mut seen = std::collections::HashMap::new();
         seen.insert(model.alternative_version(), model.buffer().clone());
         for action in actions {
```

Change `crates/editor/Cargo.toml`:

```diff
--- a/crates/editor/Cargo.toml
+++ b/crates/editor/Cargo.toml
@@ -11,3 +11,6 @@ workspace = true
 [dependencies]
 buffer.workspace = true
 unicode-segmentation = "1.14.0"
+
+[dev-dependencies]
+proptest = "1.12.0"
```

Change `crates/editor/tests/clipboard.rs`:

```diff
--- a/crates/editor/tests/clipboard.rs
+++ b/crates/editor/tests/clipboard.rs
@@ -4,9 +4,9 @@
 
 mod common;
 
-use buffer::Selection;
+use buffer::{Eol, Selection, TextBuffer};
 use common::{assert_lines, assert_selections, cur, open, open_with, sel};
-use editor::{Clip, EditorOptions};
+use editor::{Clip, Editor, EditorOptions};
 
 fn line(text: &str) -> Clip {
     Clip {
@@ -175,3 +175,13 @@ fn issue_256039_full_paste_still_gives_each_cursor_its_piece() {
     editor.paste(&text("a\nb", &[]));
     assert_lines(&editor, &["a", "bline1", "a", "bline2", "line3"]);
 }
+
+#[test]
+fn a_copy_has_the_same_line_ending_everywhere() {
+    let buffer = TextBuffer::exact("a\rb\r\nc\nd", Eol::Lf);
+    let mut editor = Editor::new(buffer, EditorOptions::default());
+    editor.select_all();
+    let clip = editor.copy().unwrap();
+    let eol = if cfg!(windows) { "\r\n" } else { "\n" };
+    assert_eq!(clip.text, ["a", "b", "c", "d"].join(eol));
+}
```

Create `crates/editor/tests/line_endings.rs`:

```rust
//! A file keeps its mixed line endings. Every command has to do the same with them as without.

mod common;

use buffer::{Eol, Selection, TextBuffer};
use common::sel;
use editor::{Editor, EditorOptions, Motion, WordStop};
use proptest::prelude::*;

fn lines(editor: &Editor) -> Vec<String> {
    let buffer = editor.buffer();
    (1..=buffer.line_count())
        .map(|line| buffer.line(line).into_owned())
        .collect()
}

fn run(editor: &mut Editor, command: usize, at: &[Selection]) {
    match command {
        0 => editor.type_text("x"),
        1 => editor.type_text("\n"),
        2 => editor.delete_left(),
        3 => editor.delete_right(),
        4 => editor.tab(),
        5 => editor.outdent(),
        6 => editor.undo(),
        7 => editor.redo(),
        8 => editor.move_cursors(Motion::Left, false),
        9 => editor.move_cursors(Motion::Down, true),
        10 => editor.move_cursors(Motion::WordRight, true),
        11 => editor.add_cursors(true),
        12 => editor.select_next_occurrence(false),
        13 => editor.select_all_occurrences(),
        14 => editor.cursors_at_line_ends(),
        15 => editor.delete_word_left(WordStop::Start),
        16 => {
            if let Some(clip) = editor.cut() {
                editor.paste(&clip);
                editor.paste(&clip);
            }
        }
        _ => editor.set_selections(at),
    }
}

proptest! {
    #[test]
    fn commands_do_not_depend_on_the_line_endings(
        text in "[ab \\r\\n]{0,24}",
        steps in prop::collection::vec(
            (0..24usize, prop::collection::vec((1..8usize, 1..6usize, 1..8usize, 1..6usize), 1..3)),
            0..25,
        ),
    ) {
        let open = |buffer| Editor::new(buffer, EditorOptions::default());
        let mut exact = open(TextBuffer::exact(&text, Eol::Lf));
        let mut same = open(TextBuffer::new(&text, Eol::Lf));
        for (command, at) in steps {
            let at: Vec<_> = at.into_iter().map(|(a, b, c, d)| sel(a, b, c, d)).collect();
            run(&mut exact, command, &at);
            run(&mut same, command, &at);
            prop_assert_eq!(lines(&exact), lines(&same), "command {}", command);
            prop_assert_eq!(exact.selections(), same.selections(), "command {}", command);
        }
        while exact.alternative_version() != 1 {
            let before = exact.alternative_version();
            exact.undo();
            prop_assert_ne!(exact.alternative_version(), before);
        }
        prop_assert_eq!(exact.buffer().text(), text);
    }
}
```

- [ ] **Step 3: Run them, confirm they fail**

Run: `cargo test -p buffer`, `cargo test -p editor`
Expect: neither compiles, with "no associated function or constant named `exact` found for struct `TextBuffer`" and "no method named `alternative_version` found for struct `Editor`".

- [ ] **Step 4: Implement**

Change `crates/buffer/src/eol.rs`:

```diff
--- a/crates/buffer/src/eol.rs
+++ b/crates/buffer/src/eol.rs
@@ -58,7 +58,7 @@ impl EolCounts {
         }
     }
 
-    fn are_all(&self, eol: Eol) -> bool {
+    pub(crate) fn are_all(&self, eol: Eol) -> bool {
         self.cr == 0
             && match eol {
                 Eol::Lf => self.crlf == 0,
@@ -68,7 +68,7 @@ impl EolCounts {
 }
 
 /// `text` with every \r\n, \r and \n replaced by `eol`.
-pub(crate) fn normalize(text: &str, eol: Eol) -> Cow<'_, str> {
+pub fn normalize(text: &str, eol: Eol) -> Cow<'_, str> {
     if EolCounts::of(text).are_all(eol) {
         return Cow::Borrowed(text);
     }
```

Change `crates/buffer/src/lib.rs`:

```diff
--- a/crates/buffer/src/lib.rs
+++ b/crates/buffer/src/lib.rs
@@ -14,7 +14,7 @@ mod text_buffer;
 mod text_change;
 mod undo;
 
-pub use eol::Eol;
+pub use eol::{Eol, normalize};
 pub use model::{PushOutcome, TextModel, UndoOutcome};
 pub use position::{Position, Range, Selection};
 pub use text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
```

Change `crates/buffer/src/model.rs`:

```diff
--- a/crates/buffer/src/model.rs
+++ b/crates/buffer/src/model.rs
@@ -6,7 +6,7 @@ use crate::position::Selection;
 use crate::text_buffer::edits::Op;
 use crate::text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
 use crate::text_change::TextChange;
-use crate::undo::{UndoStack, UndoStep};
+use crate::undo::{EolChange, UndoStack, UndoStep};
 
 /// What [`TextModel::push_edits`] did.
 #[derive(Debug, Clone, PartialEq, Eq)]
@@ -81,8 +81,7 @@ impl TextModel {
         changes.sort_by_key(|change| change.old_position);
         self.undo.push(UndoStep {
             changes,
-            before_eol: self.buffer.eol(),
-            after_eol: self.buffer.eol(),
+            eol: None,
             before_version,
             after_version: self.alternative_version,
             before_selections: before,
@@ -93,17 +92,20 @@ impl TextModel {
     }
 
     /// Changes the line ending of every line, undoable as one step with the edits since the last
-    /// undo stop. Returns false when the buffer already used `eol`.
+    /// undo stop. Returns false when every line already used `eol`.
     pub fn push_eol(&mut self, eol: Eol) -> bool {
-        let before_eol = self.buffer.eol();
+        let before = self.buffer.clone();
         let before_version = self.alternative_version;
         if !self.change_eol(eol) {
             return false;
         }
         self.undo.push(UndoStep {
             changes: Vec::new(),
-            before_eol,
-            after_eol: eol,
+            eol: Some(EolChange {
+                before: before.eol(),
+                after: eol,
+                mixed: before.has_mixed_eol().then_some(before),
+            }),
             before_version,
             after_version: self.alternative_version,
             before_selections: None,
@@ -139,11 +141,20 @@ impl TextModel {
             text: change.old_text.clone(),
         };
         let ops = step.changes.iter().enumerate().map(op).collect();
-        let (eol, version) = (step.before_eol, step.before_version);
+        let version = step.before_version;
+        let eol = step.eol.as_ref().map(|eol| (eol.before, eol.mixed.clone()));
         let selections = step.before_selections.clone();
 
         // The step's offsets count the line ending from before it, so that comes back first.
-        let eol_changed = self.change_eol(eol);
+        let eol_changed = match eol {
+            Some((_, Some(mixed))) => {
+                self.buffer = mixed;
+                self.note_change();
+                true
+            }
+            Some((eol, None)) => self.change_eol(eol),
+            None => false,
+        };
         let edits = self.buffer.apply_ops(ops);
         self.note_edits(&edits);
         self.alternative_version = version;
@@ -164,12 +175,12 @@ impl TextModel {
             text: change.new_text.clone(),
         };
         let ops = step.changes.iter().enumerate().map(op).collect();
-        let (eol, version) = (step.after_eol, step.after_version);
+        let (eol, version) = (step.eol.as_ref().map(|eol| eol.after), step.after_version);
         let selections = step.after_selections.clone();
 
         let edits = self.buffer.apply_ops(ops);
         self.note_edits(&edits);
-        let eol_changed = self.change_eol(eol);
+        let eol_changed = eol.is_some_and(|eol| self.change_eol(eol));
         self.alternative_version = version;
         Some(UndoOutcome {
             edits,
```

Change `crates/buffer/src/text_buffer.rs`:

```diff
--- a/crates/buffer/src/text_buffer.rs
+++ b/crates/buffer/src/text_buffer.rs
@@ -1,6 +1,7 @@
 //! The text of one file: a rope, its line ending and its byte order mark. Follows VS Code's
 //! `src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.ts`, on a rope instead of
-//! a piece tree, and the range checks in `src/vs/editor/common/model/textModel.ts`.
+//! a piece tree, and the range checks in `src/vs/editor/common/model/textModel.ts`. Unlike there,
+//! a text can keep mixed line endings, so that saving a file changes only the edited lines.
 
 use std::borrow::Cow;
 
@@ -16,8 +17,8 @@ pub use edits::{AppliedEdit, Edit, EditError};
 
 const BOM: char = '\u{FEFF}';
 
-/// Text in memory. Every line ends in the same [`Eol`]. Cloning is cheap and shares the text, so
-/// a clone is a snapshot that another thread can read while this one is edited.
+/// Text in memory. New lines end in its [`Eol`]. Cloning is cheap and shares the text, so a clone
+/// is a snapshot that another thread can read while this one is edited.
 #[derive(Debug, Clone)]
 pub struct TextBuffer {
     rope: Rope,
@@ -49,7 +50,12 @@ impl TextBuffer {
         }
     }
 
-    /// A buffer with exactly `text`, whatever its line endings are.
+    /// A buffer with exactly `text`: mixed line endings and a byte order mark stay in it. New
+    /// lines get the ending that most lines have, or `default_eol` when there are no line breaks.
+    pub fn exact(text: &str, default_eol: Eol) -> Self {
+        Self::from_raw(text, EolCounts::of(text).dominant(default_eol))
+    }
+
     fn from_raw(text: &str, eol: Eol) -> Self {
         let non_basic_ascii = flags::has_non_basic_ascii(text);
         Self {
@@ -61,21 +67,29 @@ impl TextBuffer {
         }
     }
 
+    /// The line ending of new lines, and of all lines unless the text has mixed ones.
     pub fn eol(&self) -> Eol {
         self.eol
     }
 
     /// Changes the line ending of every line. Lines and columns stay the same, char offsets do
-    /// not. Returns false when the buffer already used `eol`.
+    /// not. Returns false when every line already used `eol`.
     pub fn set_eol(&mut self, eol: Eol) -> bool {
-        if self.eol == eol {
-            return false;
-        }
-        self.rope = Rope::from_str(&eol::normalize(&self.text(), eol));
+        let text = self.text();
+        let Cow::Owned(changed) = eol::normalize(&text, eol) else {
+            // Without line breaks only the ending of new lines changes.
+            return std::mem::replace(&mut self.eol, eol) != eol;
+        };
+        self.rope = Rope::from_str(&changed);
         self.eol = eol;
         true
     }
 
+    /// Not every line ends in `eol()`.
+    pub(crate) fn has_mixed_eol(&self) -> bool {
+        !EolCounts::of(&self.text()).are_all(self.eol)
+    }
+
     /// The file started with a byte order mark.
     pub fn has_bom(&self) -> bool {
         self.has_bom
@@ -213,7 +227,7 @@ impl TextBuffer {
         Position::new(line, column.min(self.line_max_column(line)))
     }
 
-    /// The text in a range, with the buffer's line ending. The range is clamped first.
+    /// The text in a range, with its line endings. The range is clamped first.
     pub fn text_in_range(&self, range: Range) -> String {
         let range = self.clamp_range(range);
         let (start, end) = (self.offset_at(range.start), self.offset_at(range.end));
```

Change `crates/buffer/src/text_buffer/edits.rs`:

```diff
--- a/crates/buffer/src/text_buffer/edits.rs
+++ b/crates/buffer/src/text_buffer/edits.rs
@@ -79,6 +79,7 @@ impl TextBuffer {
         if ops.windows(2).any(|pair| pair[1].start < pair[0].end) {
             return Err(EditError::Overlapping);
         }
+        self.keep_line_breaks_apart(&mut ops);
         Ok(self.apply_ops(ops))
     }
 
@@ -101,6 +102,30 @@ impl TextBuffer {
         }
     }
 
+    /// Text with mixed line endings can have a lone \r. A \n that comes to stand behind it would
+    /// make one line break of two, so a \r goes in between.
+    fn keep_line_breaks_apart(&self, ops: &mut [Op]) {
+        // The char in front of the op, in the new text.
+        let mut before = None;
+        let mut end = 0;
+        for index in 0..ops.len() {
+            let next_start = ops.get(index + 1).map(|next| next.start);
+            let op = &mut ops[index];
+            if op.start > end {
+                before = Some(self.rope.char(op.start - 1));
+            }
+            end = op.end;
+            let mut after = op.text.chars().next();
+            if after.is_none() && next_start != Some(end) {
+                after = self.rope.get_char(end);
+            }
+            if before == Some('\r') && after == Some('\n') {
+                op.text.insert(0, '\r');
+            }
+            before = op.text.chars().next_back().or(before);
+        }
+    }
+
     /// Applies ops that are in text order and do not overlap.
     pub(crate) fn apply_ops(&mut self, ops: Vec<Op>) -> Vec<AppliedEdit> {
         let touching = ops.windows(2).any(|pair| pair[1].start == pair[0].end);
```

Change `crates/buffer/src/undo.rs`:

```diff
--- a/crates/buffer/src/undo.rs
+++ b/crates/buffer/src/undo.rs
@@ -4,15 +4,24 @@
 use crate::compress::compress;
 use crate::eol::Eol;
 use crate::position::Selection;
+use crate::text_buffer::TextBuffer;
 use crate::text_change::TextChange;
 
+/// A change of the line ending of every line.
+#[derive(Debug)]
+pub(crate) struct EolChange {
+    pub(crate) before: Eol,
+    pub(crate) after: Eol,
+    /// The text before it, if its line endings were mixed: they cannot be worked out again.
+    pub(crate) mixed: Option<TextBuffer>,
+}
+
 /// Everything one undo takes back: one or more edits, and possibly a change of line ending.
 #[derive(Debug)]
 pub(crate) struct UndoStep {
-    /// The edits merged into one, in text order. Offsets and text are in `before_eol`.
+    /// The edits merged into one, in text order. They come before `eol`.
     pub(crate) changes: Vec<TextChange>,
-    pub(crate) before_eol: Eol,
-    pub(crate) after_eol: Eol,
+    pub(crate) eol: Option<EolChange>,
     pub(crate) before_version: u64,
     pub(crate) after_version: u64,
     pub(crate) before_selections: Option<Vec<Selection>>,
@@ -35,7 +44,7 @@ impl UndoStack {
         match self.past.last_mut() {
             Some(last) if last.open => {
                 last.changes = compress(std::mem::take(&mut last.changes), step.changes);
-                last.after_eol = step.after_eol;
+                last.eol = step.eol;
                 last.after_version = step.after_version;
                 last.after_selections = step.after_selections;
                 last.open = step.open;
```

Change `crates/editor/src/clipboard.rs`:

```diff
--- a/crates/editor/src/clipboard.rs
+++ b/crates/editor/src/clipboard.rs
@@ -3,7 +3,7 @@
 //! `src/vs/editor/common/cursor/cursorDeleteOperations.ts` and `PasteOperation` in
 //! `src/vs/editor/common/cursor/cursorTypeEditOperations.ts`.
 
-use buffer::{Edit, Position, Range, Selection};
+use buffer::{Edit, Eol, Position, Range, Selection, normalize};
 
 use crate::Editor;
 use crate::edit::{After, Change, EditKind};
@@ -65,9 +65,9 @@ impl Editor {
     pub fn copy(&self) -> Option<Clip> {
         // Other Windows programs expect Windows line endings, whatever the file has.
         let eol = if cfg!(windows) {
-            "\r\n"
+            Eol::CrLf
         } else {
-            self.buffer().eol().as_str()
+            self.buffer().eol()
         };
         let whole_lines = self.options().empty_selection_clipboard;
         let mut ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
@@ -79,9 +79,9 @@ impl Editor {
             let line = range.start.line;
             if !range.is_empty() {
                 let text = self.buffer().text_in_range(*range);
-                pieces.push(text.replace("\r\n", "\n").replace('\n', eol));
+                pieces.push(normalize(&text, eol).into_owned());
             } else if whole_lines && line != last_line {
-                pieces.push(self.buffer().line(line).into_owned() + eol);
+                pieces.push(self.buffer().line(line).into_owned() + eol.as_str());
             }
             last_line = line;
         }
@@ -89,7 +89,7 @@ impl Editor {
             return None;
         }
         Some(Clip {
-            text: pieces.join(eol),
+            text: pieces.join(eol.as_str()),
             whole_line: ranges.len() == 1 && ranges[0].is_empty(),
             pieces: if pieces.len() > 1 { pieces } else { Vec::new() },
         })
```

Change `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -59,6 +59,17 @@ impl Editor {
         self.model.version()
     }
 
+    /// Like `version`, but undo and redo bring back the number the text had. The file has unsaved
+    /// changes when this differs from its value at the last save.
+    pub fn alternative_version(&self) -> u64 {
+        self.model.alternative_version()
+    }
+
+    /// Undo stops here: edits before and after it are undone separately.
+    pub fn push_undo_stop(&mut self) {
+        self.model.push_undo_stop();
+    }
+
     /// At least 1. A visible column can not be divided into stops of 0.
     pub(crate) fn tab_size(&self) -> usize {
         self.options.tab_size.max(1)
```

Change `crates/editor/src/multi_cursor.rs`:

```diff
--- a/crates/editor/src/multi_cursor.rs
+++ b/crates/editor/src/multi_cursor.rs
@@ -1,7 +1,7 @@
 //! Adding cursors: above and below, at line ends and at other occurrences of the selected text.
 //! Follows VS Code 1.150.0's `src/vs/editor/contrib/multicursor/browser/multicursor.ts`.
 
-use buffer::{Position, Range, Selection, TextBuffer};
+use buffer::{Eol, Position, Range, Selection, TextBuffer, normalize};
 
 use crate::Editor;
 use crate::columns::byte_at;
@@ -149,7 +149,7 @@ impl Editor {
             None
         };
         let range = word.unwrap_or(primary).range();
-        let text = self.buffer().text_in_range(range).replace("\r\n", "\n");
+        let text = self.text_with_lf(range);
         Some(Occurrences {
             needle: Needle {
                 lines: text.split('\n').map(str::to_owned).collect(),
@@ -161,6 +161,11 @@ impl Editor {
         })
     }
 
+    /// The same text is the same here, whatever its line endings are.
+    fn text_with_lf(&self, range: Range) -> String {
+        normalize(&self.buffer().text_in_range(range), Eol::Lf).into_owned()
+    }
+
     /// The word at a cursor without a selection.
     fn word_at(&self, selection: Selection) -> Option<Selection> {
         let Position { line, column } = selection.head;
@@ -178,7 +183,7 @@ impl Editor {
     /// Whether there is one cursor, or all have selected the same text.
     fn selects_one_text(&self) -> bool {
         let ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
-        let text = |range: &Range| self.buffer().text_in_range(*range).to_lowercase();
+        let text = |range: &Range| self.text_with_lf(*range).to_lowercase();
         let first = text(&ranges[0]);
         let same = |range: &Range| !range.is_empty() && text(range) == first;
         ranges[1..].iter().all(same)
```

- [ ] **Step 5: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p buffer -p editor`
Expect: all pass, with 16 tests in `crates/buffer/tests/edits.rs` and 1 in `crates/editor/tests/line_endings.rs`.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.lock crates/buffer crates/editor
git commit -m "feat(buffer): keep mixed line endings"
```

---

### Task 2: Encodings

**Files:**
- Create: `crates/encoding/Cargo.toml`, `crates/encoding/src/lib.rs`, `crates/encoding/tests/fixtures/`
- Modify: `Cargo.lock`
- Test: `crates/encoding/tests/encoding.rs`

**Interfaces:**
- Consumes in the tests only: `TextBuffer::{exact, chunks, apply_edits}` from Task 1.
- Produces:
  - `encoding::decode(bytes: Vec<u8>) -> Option<Decoded>`, `None` for a binary file
  - `Decoded { text: String, encoding: Encoding, exact: bool }`
  - `Encoding`: `Copy`, `Display` (its name), `Encoding::UTF8`, `has_bom(self) -> bool`, `encode<'a>(self, impl IntoIterator<Item = &'a str>) -> Result<Vec<u8>, Unmappable>`
  - `Unmappable { character: char, encoding: Encoding }`, an error

- [ ] **Step 1: Copy VS Code's fixtures**

```powershell
$from = '.opensrc\vscode\src\vs\workbench\services\textfile\test\node\encoding\fixtures'
$to = 'crates\encoding\tests\fixtures'
New-Item -ItemType Directory -Force $to, crates\encoding\src | Out-Null
'empty.txt', 'some.cp1252.txt', 'some.css.qwoff', 'some.json.png',
'some.png.txt', 'some.shiftjis.1.txt', 'some.shiftjis.txt', 'some.xml.png',
'some_ansi.css', 'some_file.css', 'some_utf16be.css', 'some_utf16le.css',
'some_utf8.css', 'utf16_be_nobom.txt', 'utf16_le_nobom.txt' |
    ForEach-Object { Copy-Item (Join-Path $from $_) $to }
```

Create `crates/encoding/tests/fixtures/.gitattributes`:

```text
# Byte for byte as in VS Code: Git must not change their line endings.
* -text
```

- [ ] **Step 2: Write the failing tests**

Create `crates/encoding/Cargo.toml`:

```toml
[package]
name = "encoding"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
chardetng = "1.0.0"
encoding_rs = "0.8.44"
thiserror = "2.0.21"

[dev-dependencies]
buffer.workspace = true
proptest = "1.12.0"
```

Create `crates/encoding/tests/encoding.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/workbench/services/textfile/test` (MIT, Copyright (c)
//! Microsoft Corporation): `node/encoding/encoding.test.ts` and the encodings of
//! `common/textFileService.io.test.ts`. The files in `fixtures` come from there too.

use buffer::{Edit, Eol, Range, TextBuffer};
use encoding::{Decoded, Encoding, decode};
use proptest::prelude::*;

fn fixture(name: &str) -> Vec<u8> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read(format!("{dir}{name}")).unwrap()
}

/// What opening and saving a file gives, without an edit.
fn saved(decoded: &Decoded) -> Vec<u8> {
    let buffer = TextBuffer::exact(&decoded.text, Eol::CrLf);
    decoded.encoding.encode(buffer.chunks()).unwrap()
}

#[test]
fn the_encoding_is_found_and_the_file_stays_the_same() {
    for (name, encoding, bom) in [
        ("empty.txt", "UTF-8", false),
        ("some_ansi.css", "UTF-8", false),
        ("some_file.css", "UTF-8", false),
        ("some.json.png", "UTF-8", false),
        ("some.xml.png", "UTF-8", false),
        ("some.css.qwoff", "UTF-8", true),
        ("some_utf8.css", "UTF-8", false),
        ("some_utf16le.css", "UTF-16 LE", true),
        ("some_utf16be.css", "UTF-16 BE", true),
        ("utf16_le_nobom.txt", "UTF-16 LE", false),
        ("utf16_be_nobom.txt", "UTF-16 BE", false),
        ("some.cp1252.txt", "windows-1252", false),
        ("some.shiftjis.txt", "Shift_JIS", false),
        // VS Code guesses Windows 1252 unless a setting names the candidates.
        ("some.shiftjis.1.txt", "Shift_JIS", false),
    ] {
        let bytes = fixture(name);
        let decoded = decode(bytes.clone()).unwrap_or_else(|| panic!("{name} is text"));
        assert_eq!(decoded.encoding.to_string(), encoding, "{name}");
        assert_eq!(decoded.encoding.has_bom(), bom, "{name}");
        assert!(decoded.exact, "{name}");
        assert!(!decoded.text.starts_with('\u{FEFF}'), "{name}");
        assert_eq!(saved(&decoded), bytes, "{name}");
    }
}

#[test]
fn binary_files_are_not_text() {
    assert_eq!(decode(fixture("some.png.txt")), None);
    assert_eq!(decode(b"\0\0\0Hello World\0".to_vec()), None);
    // An odd number of bytes is not UTF-16.
    assert_eq!(decode(b"a\0b\0c".to_vec()), None);
}

#[test]
fn legacy_text_is_read() {
    let text = |bytes: &[u8]| decode(bytes.to_vec()).unwrap().text;
    assert!(
        decode(fixture("some.cp1252.txt"))
            .unwrap()
            .text
            .contains('ö')
    );
    assert_eq!(
        text(b"Private = \"Pers\xF6nliche Information\""),
        "Private = \"Persönliche Information\""
    );
}

#[test]
fn a_byte_order_mark_stays_in_an_empty_file() {
    for bom in [&b"\xEF\xBB\xBF"[..], b"\xFF\xFE", b"\xFE\xFF"] {
        let decoded = decode(bom.to_vec()).unwrap();
        assert_eq!(decoded.text, "");
        assert_eq!(saved(&decoded), bom);
    }
}

#[test]
fn bytes_that_are_not_valid_are_reported() {
    // Half a surrogate pair, half a character, and UTF-8 with a mark that is not UTF-8.
    for bytes in [
        &b"\xFF\xFEa\0\x00\xD8"[..],
        b"\xFF\xFEa\0b",
        b"\xEF\xBB\xBF\xFF",
    ] {
        let decoded = decode(bytes.to_vec()).unwrap();
        assert!(!decoded.exact);
        assert!(decoded.text.ends_with('\u{FFFD}'));
    }
}

#[test]
fn a_character_the_encoding_lacks_is_an_error() {
    let western = decode(b"caf\xE9 cr\xE8me br\xFBl\xE9e".to_vec())
        .unwrap()
        .encoding;
    assert_eq!(western.encode(["€ é"]).unwrap(), b"\x80 \xE9");
    let error = western.encode(["ab", "c🐶d"]).unwrap_err();
    assert_eq!(error.character, '🐶');
    assert_eq!(
        error.to_string(),
        "windows-1252 cannot store the character '🐶'"
    );
    assert_eq!(Encoding::UTF8.encode(["🐶"]).unwrap(), "🐶".as_bytes());
}

#[test]
fn an_edit_changes_only_its_own_line() {
    let decoded = decode(b"\xEF\xBB\xBFone\r\ntwo\nthree\rfour\r\n".to_vec()).unwrap();
    let mut buffer = TextBuffer::exact(&decoded.text, Eol::CrLf);
    buffer
        .apply_edits(&[Edit::new(Range::new(2, 4, 2, 4), "!")])
        .unwrap();
    let bytes = decoded.encoding.encode(buffer.chunks()).unwrap();
    assert_eq!(bytes, b"\xEF\xBB\xBFone\r\ntwo!\nthree\rfour\r\n");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// The promise of P09: what is opened as text and saved has the same bytes.
    #[test]
    fn files_round_trip_byte_for_byte(
        bom in prop::sample::select(vec![&b""[..], b"\xEF\xBB\xBF", b"\xFF\xFE", b"\xFE\xFF"]),
        body in prop_oneof![
            prop::collection::vec(any::<u8>(), 0..200),
            prop::collection::vec(1..=255u8, 0..200),
            prop::collection::vec(prop::sample::select(b"a\r\n\x81\xE9\x40\xA4\xFE".to_vec()), 0..60),
            "\\PC{0,60}".prop_map(String::into_bytes),
            "[a\r\n\u{FEFF}é📚]{0,60}".prop_map(String::into_bytes),
            "[a\r\n\u{FEFF}é📚]{0,60}"
                .prop_map(|text| text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        ],
    ) {
        let bytes = [bom, &body].concat();
        if let Some(decoded) = decode(bytes.clone()) {
            prop_assert!(decoded.exact || !bom.is_empty(), "only a wrong mark can lose bytes");
            if decoded.exact {
                prop_assert_eq!(saved(&decoded), bytes);
            }
        }
    }
}
```

- [ ] **Step 3: Run them, confirm they fail**

Run: `New-Item crates\encoding\src\lib.rs; cargo test -p encoding`
Expect: it does not compile, with "unresolved imports `encoding::Decoded`, `encoding::Encoding`, `encoding::decode`".

- [ ] **Step 4: Implement**

Create `crates/encoding/src/lib.rs`:

```rust
//! The bytes of a text file to text, and back to the same bytes. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/encoding.ts` for byte order marks, binary files and
//! UTF-16 without a mark. Unlike there, a file that is not valid UTF-8 is not shown as UTF-8 with
//! replacement characters: its encoding is guessed, and the guess has to give the same bytes back.

use std::fmt;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{EncoderResult, WINDOWS_1252};

/// How many bytes decide whether a file is binary.
const ZERO_BYTE_SAMPLE: usize = 512;
/// How many bytes a guess looks at.
const GUESS_SAMPLE: usize = 64 * 1024;

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: &[u8] = &[0xFF, 0xFE];
const UTF16_BE_BOM: &[u8] = &[0xFE, 0xFF];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Utf8,
    Utf16Le,
    Utf16Be,
    Legacy(&'static encoding_rs::Encoding),
}

/// How a file stores its text, and whether it starts with a byte order mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoding {
    charset: Charset,
    bom: bool,
}

/// The text of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Without the byte order mark.
    pub text: String,
    pub encoding: Encoding,
    /// False when some bytes were not valid and became U+FFFD. Saving loses them.
    pub exact: bool,
}

/// The encoding has no way to write this character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{encoding} cannot store the character '{character}'")]
pub struct Unmappable {
    pub character: char,
    pub encoding: Encoding,
}

impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.charset {
            Charset::Utf8 => "UTF-8",
            Charset::Utf16Le => "UTF-16 LE",
            Charset::Utf16Be => "UTF-16 BE",
            Charset::Legacy(encoding) => encoding.name(),
        })
    }
}

impl Encoding {
    /// UTF-8 without a byte order mark, for new files.
    pub const UTF8: Self = Self {
        charset: Charset::Utf8,
        bom: false,
    };

    pub fn has_bom(self) -> bool {
        self.bom
    }

    /// The bytes of a file with this text, which comes in pieces.
    pub fn encode<'a>(
        self,
        text: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<u8>, Unmappable> {
        let mut bytes = Vec::new();
        if self.bom {
            bytes.extend(match self.charset {
                Charset::Utf8 => UTF8_BOM,
                Charset::Utf16Le => UTF16_LE_BOM,
                Charset::Utf16Be => UTF16_BE_BOM,
                Charset::Legacy(_) => &[],
            });
        }
        for piece in text {
            match self.charset {
                Charset::Utf8 => bytes.extend(piece.as_bytes()),
                Charset::Utf16Le => bytes.extend(piece.encode_utf16().flat_map(u16::to_le_bytes)),
                Charset::Utf16Be => bytes.extend(piece.encode_utf16().flat_map(u16::to_be_bytes)),
                Charset::Legacy(legacy) => {
                    encode_legacy(legacy, piece, &mut bytes).map_err(|character| Unmappable {
                        character,
                        encoding: self,
                    })?;
                }
            }
        }
        Ok(bytes)
    }
}

/// Adds `text` to `bytes`, or returns the first character that does not exist in the encoding.
/// None of the encodings that get here keep a state between characters.
fn encode_legacy(
    encoding: &'static encoding_rs::Encoding,
    mut text: &str,
    bytes: &mut Vec<u8>,
) -> Result<(), char> {
    let mut encoder = encoding.new_encoder();
    loop {
        // `None` only when the size does not fit in a usize.
        let space = encoder.max_buffer_length_from_utf8_without_replacement(text.len());
        bytes.reserve(space.unwrap_or(text.len()));
        let (result, read) = encoder.encode_from_utf8_to_vec_without_replacement(text, bytes, true);
        match result {
            EncoderResult::InputEmpty => return Ok(()),
            EncoderResult::OutputFull => text = &text[read..],
            EncoderResult::Unmappable(character) => return Err(character),
        }
    }
}

/// The text in the bytes of a file, or `None` when the file seems to be binary.
pub fn decode(bytes: Vec<u8>) -> Option<Decoded> {
    for (bom, charset) in [
        (UTF8_BOM, Charset::Utf8),
        (UTF16_LE_BOM, Charset::Utf16Le),
        (UTF16_BE_BOM, Charset::Utf16Be),
    ] {
        if let Some(body) = bytes.strip_prefix(bom) {
            let (text, exact) = match charset {
                Charset::Utf8 => decode_utf8(body),
                _ => decode_utf16(body, charset),
            };
            let encoding = Encoding { charset, bom: true };
            return Some(Decoded {
                text,
                encoding,
                exact,
            });
        }
    }

    let (text, charset) = match utf16_or_binary(&bytes) {
        Zeros::None => match String::from_utf8(bytes) {
            Ok(text) => (text, Charset::Utf8),
            Err(err) => guess(err.as_bytes()),
        },
        Zeros::Utf16(charset) => {
            let (text, exact) = decode_utf16(&bytes, charset);
            // With bytes that are not valid, it only looked like UTF-16.
            if !exact {
                return None;
            }
            (text, charset)
        }
        Zeros::Binary => return None,
    };
    Some(Decoded {
        text,
        encoding: Encoding {
            charset,
            bom: false,
        },
        exact: true,
    })
}

fn decode_utf8(bytes: &[u8]) -> (String, bool) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_owned(), true),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), false),
    }
}

fn decode_utf16(bytes: &[u8], charset: Charset) -> (String, bool) {
    let (pairs, rest) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|pair| match charset {
        Charset::Utf16Be => u16::from_be_bytes(*pair),
        _ => u16::from_le_bytes(*pair),
    });
    let mut exact = rest.is_empty();
    let mut text = String::with_capacity(bytes.len() / 2);
    for unit in char::decode_utf16(units) {
        exact &= unit.is_ok();
        text.push(unit.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    if !rest.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    (text, exact)
}

enum Zeros {
    None,
    Utf16(Charset),
    Binary,
}

/// Text has no zero bytes, except UTF-16, where for most characters one of the two bytes is zero.
fn utf16_or_binary(bytes: &[u8]) -> Zeros {
    let sample = &bytes[..bytes.len().min(ZERO_BYTE_SAMPLE)];
    if !sample.contains(&0) {
        return Zeros::None;
    }
    let zeros_at = |odd: usize| {
        let mut sample = sample.iter().enumerate();
        sample.all(|(index, byte)| (*byte == 0) == (index % 2 == odd))
    };
    if zeros_at(1) {
        Zeros::Utf16(Charset::Utf16Le)
    } else if zeros_at(0) {
        Zeros::Utf16(Charset::Utf16Be)
    } else {
        Zeros::Binary
    }
}

/// For text that is not UTF-8.
fn guess(bytes: &[u8]) -> (String, Charset) {
    // The ASCII before the first other character says nothing, but the start of its line helps.
    let first = bytes.iter().position(|byte| !byte.is_ascii()).unwrap_or(0);
    let start = bytes[..first].iter().rposition(|byte| *byte == b'\n');
    let sample = &bytes[start
        .map_or(0, |at| at + 1)
        .max(first.saturating_sub(GUESS_SAMPLE / 2))..];
    let cut = sample.len() > GUESS_SAMPLE;
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(&sample[..sample.len().min(GUESS_SAMPLE)], !cut);
    let guessed = detector.guess(None, Utf8Detection::Deny);

    let exact = guessed
        .decode_without_bom_handling_and_without_replacement(bytes)
        .filter(|text| {
            let mut again = Vec::with_capacity(bytes.len());
            encode_legacy(guessed, text, &mut again).is_ok() && again == bytes
        });
    match exact {
        Some(text) => (text.into_owned(), Charset::Legacy(guessed)),
        // Every byte is a character in Windows 1252, so this always gives the same bytes back.
        None => (
            WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
            Charset::Legacy(WINDOWS_1252),
        ),
    }
}
```

- [ ] **Step 5: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p encoding`, `cargo deny check bans licenses sources`
Expect: 8 tests pass. `files_round_trip_byte_for_byte` is the "done when" of this phase.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.lock crates/encoding
git commit -m "feat(encoding): read and write text files byte for byte"
```

Then run `git ls-files --eol crates/encoding/tests/fixtures`. Every file must show `attr/-text`, so that Git leaves its bytes alone.

---

### Task 3: The backend

**Files:**
- Modify: `crates/backend/Cargo.toml`, `crates/backend/src/lib.rs`, `Cargo.lock`
- Create: `crates/backend/src/local.rs`
- Test: `crates/backend/tests/local.rs`

**Interfaces:**
- Consumes: nothing from other tasks.
- Produces:
  - `type Reply<T> = Pin<Box<dyn Future<Output = Result<T, FileError>> + Send>>`
  - `trait Backend: Send + Sync` with `read(&self, &Path) -> Reply<FileContent>` and `write(&self, &Path, Vec<u8>, WriteOptions) -> Reply<FileStat>`
  - `FileStat { modified: SystemTime, size: u64 }` (`Copy`), `FileContent { bytes: Vec<u8>, stat: FileStat }`
  - `WriteOptions { expected: Option<FileStat>, unlock: bool }` (`Copy`, `Default`)
  - `FileError::{NotFound, IsFolder, ReadOnly, Changed, Other(String)}`; its text is a sentence for the user
  - `LocalBackend`, a unit struct

- [ ] **Step 1: Write the failing tests**

Change `crates/backend/Cargo.toml`:

```diff
--- a/crates/backend/Cargo.toml
+++ b/crates/backend/Cargo.toml
@@ -9,3 +9,7 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+thiserror = "2.0.21"
+
+[dev-dependencies]
+tempfile = "3.27.0"
```

Create `crates/backend/tests/local.rs`:

```rust
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use backend::{Backend, FileError, FileStat, LocalBackend, Reply, WriteOptions};
use tempfile::{TempDir, tempdir};

fn file(content: &[u8]) -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, content).unwrap();
    (dir, path)
}

/// The local backend does its work when it is first polled.
fn now<T>(mut reply: Reply<T>) -> Result<T, FileError> {
    match reply.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("it waits for something"),
    }
}

fn save(path: &Path, bytes: &[u8], options: WriteOptions) -> Result<FileStat, FileError> {
    now(LocalBackend.write(path, bytes.to_vec(), options))
}

/// Another program writes the file, two seconds later.
fn change(path: &Path, content: &[u8]) {
    let before = fs::metadata(path).unwrap().modified().unwrap();
    let mut file = File::create(path).unwrap();
    file.write_all(content).unwrap();
    file.set_modified(before + Duration::from_secs(2)).unwrap();
}

#[test]
fn what_is_written_is_read() {
    let (_dir, path) = file(b"a longer text than the new one");
    let stat = save(&path, b"\xFFnew\r\n", WriteOptions::default()).unwrap();
    let content = now(LocalBackend.read(&path)).unwrap();
    assert_eq!(content.bytes, b"\xFFnew\r\n");
    assert_eq!(content.stat, stat);
    assert_eq!(stat.size, 6);
}

#[test]
fn a_new_file_gets_its_folder() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("new/folder/a.txt");
    assert_eq!(now(LocalBackend.read(&path)), Err(FileError::NotFound));
    save(&path, b"x", WriteOptions::default()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"x");
}

#[test]
fn a_folder_is_not_a_file() {
    let dir = tempdir().unwrap();
    let read = now(LocalBackend.read(dir.path()));
    assert_eq!(read, Err(FileError::IsFolder));
    let written = save(dir.path(), b"x", WriteOptions::default());
    assert_eq!(written, Err(FileError::IsFolder));
}

#[test]
fn a_change_by_another_program_is_not_overwritten() {
    let (_dir, path) = file(b"one");
    let expected = Some(now(LocalBackend.read(&path)).unwrap().stat);
    let options = WriteOptions {
        expected,
        unlock: false,
    };
    change(&path, b"theirs");
    assert_eq!(save(&path, b"mine", options), Err(FileError::Changed));
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    // Both made the same change.
    assert!(save(&path, b"theirs", options).is_ok());
    assert!(save(&path, b"mine", WriteOptions::default()).is_ok());
}

#[test]
fn a_deleted_file_is_written_again() {
    let (_dir, path) = file(b"one");
    let expected = Some(now(LocalBackend.read(&path)).unwrap().stat);
    fs::remove_file(&path).unwrap();
    let options = WriteOptions {
        expected,
        unlock: false,
    };
    assert!(save(&path, b"two", options).is_ok());
    assert_eq!(fs::read(&path).unwrap(), b"two");
}

#[test]
fn a_read_only_file_needs_unlocking() {
    let (_dir, path) = file(b"one");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let locked = save(&path, b"two", WriteOptions::default());
    assert_eq!(locked, Err(FileError::ReadOnly));
    let options = WriteOptions {
        expected: None,
        unlock: true,
    };
    assert!(save(&path, b"two", options).is_ok());
    assert_eq!(fs::read(&path).unwrap(), b"two");
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p backend`
Expect: it does not compile, with "unresolved imports `backend::Backend`, `backend::FileError`, …".

- [ ] **Step 3: Implement**

Change `crates/backend/src/lib.rs`:

```diff
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -1 +1,59 @@
-//! The `Backend` trait, its protocol, and the local and remote implementations.
+//! Everything that touches the workspace goes through the [`Backend`] trait, so the app works the
+//! same for local and remote folders. So far it reads and writes files, on this machine. Each
+//! later phase adds its own calls.
+
+mod local;
+
+use std::path::Path;
+use std::pin::Pin;
+use std::time::SystemTime;
+
+pub use local::LocalBackend;
+
+/// The answer to a call. Dropping it before it is polled cancels the call.
+pub type Reply<T> = Pin<Box<dyn Future<Output = Result<T, FileError>> + Send>>;
+
+/// Where the files are. Never wait for a [`Reply`] on the UI thread: run it in the background.
+pub trait Backend: Send + Sync {
+    fn read(&self, path: &Path) -> Reply<FileContent>;
+
+    /// Replaces the content of a file, or creates it, with its folder if needed.
+    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat>;
+}
+
+/// Tells two versions of a file apart.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct FileStat {
+    pub modified: SystemTime,
+    pub size: u64,
+}
+
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FileContent {
+    pub bytes: Vec<u8>,
+    pub stat: FileStat,
+}
+
+#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
+pub struct WriteOptions {
+    /// The file as it was last read or written. If it has changed since, the write fails with
+    /// [`FileError::Changed`]. `None` overwrites it.
+    pub expected: Option<FileStat>,
+    /// Make a read-only file writable.
+    pub unlock: bool,
+}
+
+#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
+pub enum FileError {
+    #[error("The file does not exist.")]
+    NotFound,
+    #[error("It is a folder.")]
+    IsFolder,
+    #[error("The file is read-only.")]
+    ReadOnly,
+    #[error("Another program has changed the file.")]
+    Changed,
+    /// Anything else, in the words of the system.
+    #[error("{0}")]
+    Other(String),
+}
```

Create `crates/backend/src/local.rs`:

```rust
//! Files on this machine. Follows VS Code 1.150.0's
//! `src/vs/platform/files/node/diskFileSystemProvider.ts`, and the check for changes in
//! `src/vs/platform/files/common/fileService.ts`.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::{Backend, FileContent, FileError, FileStat, Reply, WriteOptions};

/// Does the work on the thread that polls the [`Reply`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalBackend;

impl Backend for LocalBackend {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        let path = path.to_owned();
        Box::pin(async move { read(&path) })
    }

    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
        let path: PathBuf = path.to_owned();
        Box::pin(async move { write(&path, &bytes, options) })
    }
}

impl From<io::Error> for FileError {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            ErrorKind::NotFound => FileError::NotFound,
            ErrorKind::IsADirectory => FileError::IsFolder,
            _ => FileError::Other(err.to_string()),
        }
    }
}

fn stat(metadata: &Metadata) -> io::Result<FileStat> {
    Ok(FileStat {
        modified: metadata.modified()?,
        size: metadata.len(),
    })
}

fn read(path: &Path) -> Result<FileContent, FileError> {
    // Opening a folder fails on Windows, with an error that does not say so.
    if fs::metadata(path)?.is_dir() {
        return Err(FileError::IsFolder);
    }
    let mut file = File::open(path)?;
    // Before reading: a change in the meantime then counts as a change after it.
    let stat = stat(&file.metadata()?)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(FileContent { bytes, stat })
}

fn write(path: &Path, bytes: &[u8], options: WriteOptions) -> Result<FileStat, FileError> {
    match fs::metadata(path) {
        Ok(metadata) => {
            if metadata.is_dir() {
                return Err(FileError::IsFolder);
            }
            if let Some(expected) = options.expected
                && has_changed(path, bytes, expected, stat(&metadata)?)
            {
                return Err(FileError::Changed);
            }
            if metadata.permissions().readonly() {
                if !options.unlock {
                    return Err(FileError::ReadOnly);
                }
                make_writable(path, &metadata)?;
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
        }
        Err(err) => return Err(err.into()),
    }

    // In place, not through a new file: that keeps permissions, links, the hidden flag and other
    // streams of the file. For the same reason it is emptied after opening it.
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.set_len(0)?;
    file.write_all(bytes)?;
    file.sync_data()?;
    // Windows can set the time of the change when the file closes.
    drop(file);
    Ok(stat(&fs::metadata(path)?)?)
}

/// A later time alone is not enough: some file systems change it without a reason. So the size
/// has to differ too, and the content from what is about to be written.
fn has_changed(path: &Path, bytes: &[u8], expected: FileStat, now: FileStat) -> bool {
    if now.modified <= expected.modified || now.size == expected.size {
        return false;
    }
    now.size != bytes.len() as u64 || fs::read(path).map_or(true, |content| content != bytes)
}

fn make_writable(path: &Path, metadata: &Metadata) -> io::Result<()> {
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() | 0o200);
    }
    // The lint is about Unix, where this would let everybody write.
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions)
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p backend`
Expect: 6 tests pass.

- [ ] **Step 5: Commit**

```powershell
git add Cargo.lock crates/backend
git commit -m "feat(backend): read and write local files"
```

---

### Task 4: Open the file in the window

The window opens first. The file is read and decoded in the background, and then shown with its name in the title.

**Files:**
- Create: `crates/ui/src/files.rs`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/app/Cargo.toml`, `crates/app/src/main.rs`, `crates/ui/Cargo.toml`, `crates/ui/examples/scroll.rs`, `crates/ui/src/lib.rs`, `shell.rs`, `title_bar.rs`
- Test: `crates/ui/src/files/tests.rs`, `crates/ui/src/shell.rs`

**Interfaces:**
- Consumes: `TextBuffer::exact`, `Editor::alternative_version` (Task 1); `encoding::decode` (Task 2); `Backend`, `LocalBackend`, `FileError` (Task 3); `EditorView::new(TextBuffer, EditorOptions, cx)` with its public field `editor`.
- Produces:
  - `ui::run(backend: Arc<dyn Backend>, options: RunOptions)`; `RunOptions { file: Option<PathBuf>, scroll_test: Option<(String, Duration)>, .. }`, without `text`
  - `Shell::new(backend, options: EditorOptions, window, cx)`, `Shell::{open(PathBuf, window, cx), show_text(&str, window, cx) -> Entity<EditorView>}`, fields `document: Option<Document>` and `title: SharedString`
  - Inside `files.rs`: `Document { view, path, saved_version, .. }` with `is_dirty(&App)` and `name()`; `Shell::{start, show, update_title}`; `ask(cx, message, detail, buttons) -> usize`; `open` and `load`
  - For tests: `open(cx, Option<&[u8]>) -> (TempDir, PathBuf, Entity<Shell>, &mut VisualTestContext)` and `shows(&shell, cx, title, text)`

- [ ] **Step 1: Write the failing tests**

Change `Cargo.toml`:

```diff
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -15,8 +15,10 @@ publish = false
 gpui = "0.3.0"
 gpui_platform = "0.3.0"
 # Workspace crates. Add one here when another crate first depends on it.
+backend = { path = "crates/backend" }
 buffer = { path = "crates/buffer" }
 editor = { path = "crates/editor" }
+encoding = { path = "crates/encoding" }
 ui = { path = "crates/ui" }
 state = { path = "crates/state" }
 
```

Change `crates/app/Cargo.toml`:

```diff
--- a/crates/app/Cargo.toml
+++ b/crates/app/Cargo.toml
@@ -6,6 +6,7 @@ rust-version.workspace = true
 publish.workspace = true
 
 [dependencies]
+backend.workspace = true
 ui.workspace = true
 
 [build-dependencies]
```

Change `crates/ui/Cargo.toml`:

```diff
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -9,8 +9,10 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+backend.workspace = true
 buffer.workspace = true
 editor.workspace = true
+encoding.workspace = true
 gpui.workspace = true
 gpui_platform.workspace = true
 state.workspace = true
@@ -24,3 +26,4 @@ windows-sys = { version = "0.101.0", features = [
 
 [dev-dependencies]
 gpui = { workspace = true, features = ["test-support"] }
+tempfile = "3.27.0"
```

Create `crates/ui/src/files/tests.rs`:

```rust
use std::fs;
use std::sync::Arc;

use backend::LocalBackend;
use gpui::{TestAppContext, VisualTestContext};
use tempfile::{TempDir, tempdir};

use super::*;

/// A window that shows a file with these bytes. `None` is a file that does not exist.
fn open<'a>(
    cx: &'a mut TestAppContext,
    bytes: Option<&[u8]>,
) -> (TempDir, PathBuf, Entity<Shell>, &'a mut VisualTestContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.txt");
    if let Some(bytes) = bytes {
        fs::write(&path, bytes).unwrap();
    }
    cx.update(crate::editor_keys::bind);
    let file = path.clone();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let options = Default::default();
        let mut shell = Shell::new(Arc::new(LocalBackend), options, window, cx);
        shell.open(file, window, cx);
        shell
    });
    cx.run_until_parked();
    (dir, path, shell, cx)
}

#[track_caller]
fn shows(shell: &Entity<Shell>, cx: &VisualTestContext, title: &str, text: &str) {
    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.title, format!("{title} - xscode"));
        let doc = shell.document.as_ref().unwrap();
        assert_eq!(doc.view.read(cx).editor.buffer().text(), text);
    });
}

#[gpui::test]
fn the_title_shows_the_file_and_unsaved_changes(cx: &mut TestAppContext) {
    let (_dir, _, shell, cx) = open(cx, Some(b"caf\xE9 cr\xE8me\r\ntwo\n"));
    shows(&shell, cx, "a.txt", "café crème\r\ntwo\n");
    cx.simulate_input("x");
    shows(&shell, cx, "\u{25cf} a.txt", "xcafé crème\r\ntwo\n");
    cx.simulate_keystrokes("ctrl-z");
    shows(&shell, cx, "a.txt", "café crème\r\ntwo\n");
}

#[gpui::test]
fn a_missing_file_is_a_new_one(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, None);
    shows(&shell, cx, "a.txt", "");
    assert!(!path.exists());
}

#[gpui::test]
fn a_binary_file_is_not_shown(cx: &mut TestAppContext) {
    let (_dir, _, shell, cx) = open(cx, Some(b"\0\0\x01"));
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not open 'a.txt'.");
    assert!(detail.starts_with("It is a binary file"));
    cx.simulate_prompt_answer("OK");
    shell.read_with(cx, |shell, _| assert!(shell.document.is_none()));
}
```

- [ ] **Step 2: Run them, confirm they fail**

Create `crates/ui/src/files.rs` with only these lines, and add `mod files;` below `mod editor_view;` in `crates/ui/src/lib.rs`:

```rust
#[cfg(test)]
mod tests;
```

Run: `cargo test -p ui`
Expect: it does not compile, with "cannot find type `Shell` in this scope". Then take `mod files;` out of `lib.rs` again, so that the patch below applies. The next step replaces `files.rs`.

- [ ] **Step 3: Implement**

Change `crates/app/src/main.rs`:

```diff
--- a/crates/app/src/main.rs
+++ b/crates/app/src/main.rs
@@ -2,7 +2,8 @@
 #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
 
 use std::ffi::OsString;
-use std::path::{Path, PathBuf};
+use std::path::PathBuf;
+use std::sync::Arc;
 
 #[derive(Debug, Default, PartialEq)]
 struct Args {
@@ -12,11 +13,13 @@ struct Args {
 
 fn main() {
     let args = parse_args(std::env::args_os().skip(1));
-    ui::run(ui::RunOptions {
+    let options = ui::RunOptions {
         user_data_dir: args.user_data_dir,
-        text: args.file.as_deref().and_then(read_text),
+        // Only an empty path has no absolute one.
+        file: args.file.and_then(|file| std::path::absolute(file).ok()),
         ..Default::default()
-    });
+    };
+    ui::run(Arc::new(backend::LocalBackend), options);
 }
 
 /// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
@@ -34,18 +37,6 @@ fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
     parsed
 }
 
-/// Stand-in until P09 opens files through the `Backend` trait: UTF-8 only, read before the window
-/// opens.
-fn read_text(path: &Path) -> Option<String> {
-    match std::fs::read_to_string(path) {
-        Ok(text) => Some(text),
-        Err(err) => {
-            eprintln!("could not read {}: {err}", path.display());
-            None
-        }
-    }
-}
-
 #[cfg(test)]
 mod tests {
     use super::*;
@@ -82,9 +73,4 @@ mod tests {
             Some(PathBuf::from("main.rs"))
         );
     }
-
-    #[test]
-    fn a_missing_file_gives_no_text() {
-        assert_eq!(read_text(std::path::Path::new("no-such-file.txt")), None);
-    }
 }
```

Change `crates/ui/examples/scroll.rs`:

```diff
--- a/crates/ui/examples/scroll.rs
+++ b/crates/ui/examples/scroll.rs
@@ -1,6 +1,7 @@
 //! Scrolls 10,000 lines for 10 seconds and prints how even the frames were. Keep the window in
 //! view: `cargo run --release -p ui --example scroll`.
 
+use std::sync::Arc;
 use std::time::Duration;
 
 fn main() {
@@ -16,11 +17,13 @@ fn main() {
             }
         })
         .collect();
-    ui::run(ui::RunOptions {
-        // Not the real one: a test must not move the app's window.
-        user_data_dir: Some(std::env::temp_dir().join("xscode-scroll-test")),
-        text: Some(lines.join("\n")),
-        scroll_test: Some(Duration::from_secs(10)),
-        ..Default::default()
-    });
+    ui::run(
+        Arc::new(backend::LocalBackend),
+        ui::RunOptions {
+            // Not the real one: a test must not move the app's window.
+            user_data_dir: Some(std::env::temp_dir().join("xscode-scroll-test")),
+            scroll_test: Some((lines.join("\n"), Duration::from_secs(10))),
+            ..Default::default()
+        },
+    );
 }
```

Create `crates/ui/src/files.rs`:

```rust
//! Opening files. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use backend::FileError;
use buffer::{Eol, TextBuffer};
use gpui::{
    App, AsyncWindowContext, Context, Entity, Focusable, PromptLevel, Subscription, WeakEntity,
    Window, prelude::*,
};

use crate::WINDOW_TITLE;
use crate::editor_view::EditorView;
use crate::shell::Shell;

/// VS Code's name for a file that was never saved.
const UNTITLED: &str = "Untitled-1";

/// The file in the editor area.
pub struct Document {
    pub view: Entity<EditorView>,
    /// `None` for a new file without a name.
    pub path: Option<PathBuf>,
    /// `Editor::alternative_version` when the text was the same as the file.
    saved_version: u64,
    _changes: Subscription,
}

/// As in VS Code on Windows, text without line breaks gets CRLF.
fn new_buffer(text: &str) -> TextBuffer {
    TextBuffer::exact(text, Eol::CrLf)
}

impl Document {
    pub fn is_dirty(&self, cx: &App) -> bool {
        self.view.read(cx).editor.alternative_version() != self.saved_version
    }

    fn name(&self) -> String {
        self.path.as_deref().map_or(UNTITLED.into(), name)
    }
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Asks a question. Returns the button, or the last one when the question was closed.
async fn ask(
    cx: &mut AsyncWindowContext,
    message: &str,
    detail: Option<&str>,
    buttons: &[&str],
) -> usize {
    cx.prompt(PromptLevel::Warning, message, detail, buttons)
        .await
        .unwrap_or(buttons.len() - 1)
}

impl Shell {
    /// Shows the file from the command line. It can be one that does not exist yet.
    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            open(&shell, path, true, cx).await;
        });
    }

    /// Shows text that is in no file.
    pub fn show_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        self.show(None, new_buffer(text), window, cx)
    }

    /// Starts something that takes a while, after everything that was started before it.
    fn start(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncWindowContext) + 'static,
    ) {
        let before = self.last_work.take();
        self.last_work = Some(cx.spawn_in(window, async move |shell, cx| {
            if let Some(before) = before {
                before.await;
            }
            work(shell, cx).await;
        }));
    }

    fn show(
        &mut self,
        path: Option<PathBuf>,
        buffer: TextBuffer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        let options = self.options.clone();
        let view = cx.new(|cx| EditorView::new(buffer, options, cx));
        window.focus(&view.focus_handle(cx), cx);
        self.document = Some(Document {
            path,
            saved_version: view.read(cx).editor.alternative_version(),
            _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
                shell.update_title(window, cx);
            }),
            view: view.clone(),
        });
        self.update_title(window, cx);
        cx.notify();
        view
    }

    /// The editor calls this for every change, and for every blink of the cursor.
    fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = match &self.document {
            Some(doc) => {
                let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
                format!("{dirty}{} - {WINDOW_TITLE}", doc.name())
            }
            None => WINDOW_TITLE.into(),
        };
        if self.title != title {
            window.set_window_title(&title);
            self.title = title.into();
            cx.notify();
        }
    }
}

/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
/// one with this name.
async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut AsyncWindowContext) {
    match load(shell, &path, create, cx).await {
        Ok(buffer) => {
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| {
                shell.show(Some(path), buffer, window, cx);
            });
        }
        Err(err) => {
            let message = format!("Could not open '{}'.", name(&path));
            ask(cx, &message, Some(&err), &["OK"]).await;
        }
    }
}

/// Reads and decodes a file in the background. The error is for the user.
async fn load(
    shell: &WeakEntity<Shell>,
    path: &Path,
    create: bool,
    cx: &AsyncWindowContext,
) -> Result<TextBuffer, String> {
    let read = shell.read_with(cx, |shell, _| shell.backend.read(path));
    let read = read.map_err(|err| err.to_string())?;
    cx.background_spawn(async move {
        let content = match read.await {
            Err(FileError::NotFound) if create => return Ok(new_buffer("")),
            content => content.map_err(|err| err.to_string())?,
        };
        let decoded = encoding::decode(content.bytes)
            .ok_or("It is a binary file, or its encoding is not supported.")?;
        Ok(new_buffer(&decoded.text))
    })
    .await
}
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -7,6 +7,7 @@ mod editor_keys;
 mod editor_mouse;
 mod editor_shapes;
 mod editor_view;
+mod files;
 mod layout;
 mod scroll_test;
 mod shell;
@@ -16,37 +17,39 @@ mod window_state;
 
 use std::path::PathBuf;
 use std::rc::Rc;
+use std::sync::Arc;
 use std::time::Duration;
 
-use buffer::{Eol, TextBuffer};
+use backend::Backend;
 pub use editor::{EditorOptions, FontOptions, LineNumbers};
-use gpui::{App, Focusable, TitlebarOptions, WindowOptions, prelude::*, px, size};
+use gpui::{App, TitlebarOptions, WindowOptions, prelude::*, px, size};
 use gpui_platform::application;
 use state::StateStore;
 
-use crate::editor_view::EditorView;
 use crate::shell::Shell;
 
-/// The window title. The app's name is not chosen yet; the benchmark harness (crates/bench) finds
-/// the window by this title.
+/// The window title without a file, and the end of it with one. The app's name is not chosen yet;
+/// the benchmark harness (crates/bench) finds the window by it.
 const WINDOW_TITLE: &str = "xscode";
 
 #[derive(Clone, Debug, Default, PartialEq)]
 pub struct RunOptions {
     /// Where state is kept. `None` means `state::default_user_data_dir()`.
     pub user_data_dir: Option<PathBuf>,
-    /// The text to show. `None` leaves the editor area empty.
-    pub text: Option<String>,
+    /// The file to show. `None` leaves the editor area empty. Needs an absolute path: a file dialog
+    /// can change the current folder.
+    pub file: Option<PathBuf>,
     pub editor: EditorOptions,
-    /// Scroll the text for this long, print how even the frames were, and quit.
-    pub scroll_test: Option<Duration>,
+    /// Scroll this text for a while, print how even the frames were, and quit.
+    pub scroll_test: Option<(String, Duration)>,
 }
 
-/// Opens the main window and runs the event loop. Returns when the app quits.
-pub fn run(options: RunOptions) {
+/// Opens the main window on the files of `backend` and runs the event loop. Returns when the app
+/// quits.
+pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
     let RunOptions {
         user_data_dir,
-        text,
+        file,
         editor,
         scroll_test,
     } = options;
@@ -76,18 +79,16 @@ pub fn run(options: RunOptions) {
                 if let Some(store) = store {
                     window_state::save_on_close(window, cx, store);
                 }
-                let editor = text.map(|text| {
-                    // As in VS Code on Windows, text without line breaks gets CRLF.
-                    let buffer = TextBuffer::new(&text, Eol::CrLf);
-                    cx.new(|cx| EditorView::new(buffer, editor, cx))
-                });
-                if let Some(editor) = &editor {
-                    window.focus(&editor.focus_handle(cx), cx);
-                }
-                if let (Some(duration), Some(editor)) = (scroll_test, &editor) {
-                    scroll_test::start(editor.clone(), duration, window);
-                }
-                cx.new(|cx| Shell::new(editor, window, cx))
+                cx.new(|cx| {
+                    let mut shell = Shell::new(backend, editor, window, cx);
+                    if let Some((text, duration)) = scroll_test {
+                        let view = shell.show_text(&text, window, cx);
+                        scroll_test::start(view, duration, window);
+                    } else if let Some(file) = file {
+                        shell.open(file, window, cx);
+                    }
+                    shell
+                })
             },
         );
         // No logger is installed yet, so a failed window must not be swallowed: say why and
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -1,19 +1,32 @@
 //! The main window's root view: the workbench regions. Only the editor area has content so far.
+//! `files.rs` opens what is in it.
 
-use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px, rgb};
+use std::sync::Arc;
 
+use backend::Backend;
+use editor::EditorOptions;
+use gpui::{Context, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rgb};
+
+use crate::WINDOW_TITLE;
 use crate::colors;
-use crate::editor_view::EditorView;
+use crate::files::Document;
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
 
 pub struct Shell {
+    pub backend: Arc<dyn Backend>,
+    /// For every editor that opens.
+    pub options: EditorOptions,
     /// `None` when no file is open.
-    editor: Option<Entity<EditorView>>,
+    pub document: Option<Document>,
+    pub title: SharedString,
+    /// The work that was started last. It waits for what was started before it.
+    pub last_work: Option<Task<()>>,
 }
 
 impl Shell {
     pub fn new(
-        editor: Option<Entity<EditorView>>,
+        backend: Arc<dyn Backend>,
+        options: EditorOptions,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Self {
@@ -23,7 +36,13 @@ impl Shell {
             .detach();
         cx.observe_window_bounds(window, |_, _, cx| cx.notify())
             .detach();
-        Self { editor }
+        Self {
+            backend,
+            options,
+            document: None,
+            title: WINDOW_TITLE.into(),
+            last_work: None,
+        }
     }
 }
 
@@ -32,7 +51,7 @@ impl Render for Shell {
         let viewport = window.viewport_size();
         let sizes = Sizes::for_window(viewport.width.as_f32(), viewport.height.as_f32());
 
-        let title_bar = crate::title_bar::title_bar(window);
+        let title_bar = crate::title_bar::title_bar(self.title.clone(), window);
         let activity_bar = div()
             .debug_selector(|| "activity-bar".into())
             .flex_none()
@@ -55,7 +74,7 @@ impl Render for Shell {
             .min_h(px(0.0))
             .w_full()
             .bg(rgb(colors::EDITOR_BG))
-            .children(self.editor.clone());
+            .children(self.document.as_ref().map(|doc| doc.view.clone()));
         let panel = div()
             .debug_selector(|| "panel".into())
             .flex_none()
@@ -108,6 +127,11 @@ mod tests {
 
     use super::*;
 
+    fn empty(window: &mut Window, cx: &mut Context<Shell>) -> Shell {
+        let backend = Arc::new(backend::LocalBackend);
+        Shell::new(backend, EditorOptions::default(), window, cx)
+    }
+
     fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
         cx.debug_bounds(name)
             .unwrap_or_else(|| panic!("no element {name}"))
@@ -119,7 +143,7 @@ mod tests {
 
     #[gpui::test]
     fn regions_have_vs_code_default_sizes(cx: &mut TestAppContext) {
-        let (_shell, cx) = cx.add_window_view(|window, cx| Shell::new(None, window, cx));
+        let (_shell, cx) = cx.add_window_view(empty);
         cx.simulate_resize(size(px(1200.0), px(800.0)));
         cx.run_until_parked();
 
@@ -134,7 +158,7 @@ mod tests {
 
     #[gpui::test]
     fn side_bar_and_panel_follow_the_window_size(cx: &mut TestAppContext) {
-        let (_shell, cx) = cx.add_window_view(|window, cx| Shell::new(None, window, cx));
+        let (_shell, cx) = cx.add_window_view(empty);
         cx.simulate_resize(size(px(1000.0), px(600.0)));
         cx.run_until_parked();
 
@@ -144,7 +168,7 @@ mod tests {
 
     #[gpui::test]
     fn caption_buttons_sit_at_the_right_of_the_title_bar(cx: &mut TestAppContext) {
-        let (_shell, cx) = cx.add_window_view(|window, cx| Shell::new(None, window, cx));
+        let (_shell, cx) = cx.add_window_view(empty);
         cx.simulate_resize(size(px(1200.0), px(800.0)));
         cx.run_until_parked();
 
@@ -163,9 +187,9 @@ mod tests {
     #[gpui::test]
     fn the_editor_fills_the_editor_area(cx: &mut TestAppContext) {
         let (_shell, cx) = cx.add_window_view(|window, cx| {
-            let buffer = buffer::TextBuffer::new("hello", buffer::Eol::Lf);
-            let editor = cx.new(|cx| EditorView::new(buffer, Default::default(), cx));
-            Shell::new(Some(editor), window, cx)
+            let mut shell = empty(window, cx);
+            shell.show_text("hello", window, cx);
+            shell
         });
         cx.simulate_resize(size(px(1200.0), px(800.0)));
         cx.run_until_parked();
```

Change `crates/ui/src/title_bar.rs`:

```diff
--- a/crates/ui/src/title_bar.rs
+++ b/crates/ui/src/title_bar.rs
@@ -7,7 +7,7 @@
 //! `WindowControlArea`, which also gives the drag area double-click to maximize and the maximize
 //! button Windows 11's snap layouts.
 
-use gpui::{Window, WindowControlArea, div, prelude::*, px, rgb, rgba, svg};
+use gpui::{SharedString, Window, WindowControlArea, div, prelude::*, px, rgb, rgba, svg};
 
 use crate::colors;
 use crate::layout::TITLE_BAR_HEIGHT;
@@ -68,7 +68,7 @@ impl Icon {
     }
 }
 
-pub fn title_bar(window: &Window) -> impl IntoElement {
+pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
     let (bg, fg) = if window.is_window_active() {
         (colors::TITLE_BAR_BG, colors::TITLE_BAR_FG)
     } else {
@@ -105,7 +105,7 @@ pub fn title_bar(window: &Window) -> impl IntoElement {
                 .text_size(px(12.0))
                 // Not `window.window_title()`: GPUI 0.3.0's Windows backend does not implement
                 // `get_title` and returns "".
-                .child(crate::WINDOW_TITLE),
+                .child(title),
         )
         .child(caption_button(
             "caption-min",
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p ui -p app`
Expect: 55 tests pass in `ui` and 4 in `app`.

- [ ] **Step 5: Look at it**

Run: `cargo run -p app -- README.md`, then `cargo run -p app -- crates/app/icons`
Check: the first shows `README.md - xscode` in the title, with a `●` after typing and without it after Ctrl+Z. The second says that it could not open `icons`, because it is a folder.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.toml Cargo.lock crates/app crates/ui
git commit -m "feat(ui): open a file in the background"
```

---

### Task 5: Save

**Files:**
- Modify: `crates/ui/src/files.rs`, `shell.rs`, `editor_keys.rs`, `editor_view.rs`
- Test: `crates/ui/src/files/tests.rs`

**Interfaces:**
- Consumes: `Encoding`, `Unmappable` (Task 2); `WriteOptions`, `FileStat`, `FileError` (Task 3); `Shell::start`, `ask`, `Document` (Task 4); `RunCommand(&'static str)` and `EditorView::run(id, cx) -> bool` from P08.
- Produces:
  - `Shell::run(&mut self, id: &str, window, cx) -> bool` for `workbench.action.files.save` and `workbench.action.files.saveAs`
  - Inside `files.rs`: `save(&WeakEntity<Shell>, save_as: bool, cx) -> bool`, true when everything is saved; `Loaded { buffer, encoding, exact, stat }` with `Loaded::empty()`; `Document` gains `encoding`, `exact` and `stat`
  - `editor_keys::WINDOW_KEYS`, bound in the key context `Shell`. `EditorView` passes on commands it does not know.

- [ ] **Step 1: Write the failing tests**

Change `crates/ui/src/files/tests.rs`:

```diff
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -1,5 +1,6 @@
 use std::fs;
 use std::sync::Arc;
+use std::time::Duration;
 
 use backend::LocalBackend;
 use gpui::{TestAppContext, VisualTestContext};
@@ -38,6 +39,15 @@ fn shows(shell: &Entity<Shell>, cx: &VisualTestContext, title: &str, text: &str)
     });
 }
 
+/// Another program writes the file, later than the app did.
+fn change(path: &Path, bytes: &[u8]) {
+    let modified = fs::metadata(path).unwrap().modified().unwrap();
+    fs::write(path, bytes).unwrap();
+    let file = fs::File::options().write(true).open(path).unwrap();
+    file.set_modified(modified + Duration::from_secs(2))
+        .unwrap();
+}
+
 #[gpui::test]
 fn the_title_shows_the_file_and_unsaved_changes(cx: &mut TestAppContext) {
     let (_dir, _, shell, cx) = open(cx, Some(b"caf\xE9 cr\xE8me\r\ntwo\n"));
@@ -49,10 +59,114 @@ fn the_title_shows_the_file_and_unsaved_changes(cx: &mut TestAppContext) {
 }
 
 #[gpui::test]
-fn a_missing_file_is_a_new_one(cx: &mut TestAppContext) {
+fn an_edit_is_saved_and_undone(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"\xEF\xBB\xBFone\r\ntwo\n"));
+    shows(&shell, cx, "a.txt", "one\r\ntwo\n");
+    cx.simulate_input("x");
+    shows(&shell, cx, "\u{25cf} a.txt", "xone\r\ntwo\n");
+    cx.simulate_keystrokes("ctrl-s");
+    shows(&shell, cx, "a.txt", "xone\r\ntwo\n");
+    assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBFxone\r\ntwo\n");
+    // Typing after a save is undone on its own, back to the saved text.
+    cx.simulate_input("y");
+    cx.simulate_keystrokes("ctrl-z");
+    shows(&shell, cx, "a.txt", "xone\r\ntwo\n");
+    cx.simulate_keystrokes("ctrl-z");
+    shows(&shell, cx, "\u{25cf} a.txt", "one\r\ntwo\n");
+}
+
+#[gpui::test]
+fn saving_without_a_change_does_not_write(cx: &mut TestAppContext) {
+    let (_dir, path, _, cx) = open(cx, Some(b"one"));
+    change(&path, b"theirs");
+    cx.simulate_keystrokes("ctrl-s");
+    assert!(!cx.has_pending_prompt());
+    assert_eq!(fs::read(&path).unwrap(), b"theirs");
+}
+
+#[gpui::test]
+fn a_missing_file_is_created_by_saving(cx: &mut TestAppContext) {
     let (_dir, path, shell, cx) = open(cx, None);
     shows(&shell, cx, "a.txt", "");
     assert!(!path.exists());
+    cx.simulate_keystrokes("ctrl-s");
+    assert_eq!(fs::read(&path).unwrap(), b"");
+}
+
+#[gpui::test]
+fn saving_under_another_name_leaves_the_first_file(cx: &mut TestAppContext) {
+    let (dir, path, shell, cx) = open(cx, Some(b"one"));
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-shift-s");
+    let other = dir.path().join("b.txt");
+    cx.simulate_new_path_selection(|folder| {
+        assert_eq!(folder, dir.path());
+        Some(other.clone())
+    });
+    cx.run_until_parked();
+    shows(&shell, cx, "b.txt", "xone");
+    assert_eq!(fs::read(&path).unwrap(), b"one");
+    assert_eq!(fs::read(&other).unwrap(), b"xone");
+}
+
+#[gpui::test]
+fn a_changed_file_is_overwritten_only_after_a_question(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    cx.simulate_input("x");
+    change(&path, b"theirs");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.simulate_prompt_answer("Cancel");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), b"theirs");
+    shows(&shell, cx, "\u{25cf} a.txt", "xone");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.simulate_prompt_answer("Overwrite");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
+    shows(&shell, cx, "a.txt", "xone");
+}
+
+#[gpui::test]
+fn a_read_only_file_is_overwritten_after_a_question(cx: &mut TestAppContext) {
+    let (_dir, path, _, cx) = open(cx, Some(b"one"));
+    let mut permissions = fs::metadata(&path).unwrap().permissions();
+    permissions.set_readonly(true);
+    fs::set_permissions(&path, permissions).unwrap();
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-s");
+    assert_eq!(fs::read(&path).unwrap(), b"one");
+    cx.simulate_prompt_answer("Overwrite");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
+}
+
+#[gpui::test]
+fn a_character_the_encoding_lacks_is_never_replaced(cx: &mut TestAppContext) {
+    let (_dir, path, _, cx) = open(cx, Some(b"caf\xE9 cr\xE8me"));
+    cx.simulate_input("\u{20AC}");
+    cx.simulate_keystrokes("ctrl-s");
+    assert_eq!(fs::read(&path).unwrap(), b"\x80caf\xE9 cr\xE8me");
+    cx.simulate_input("🐶");
+    cx.simulate_keystrokes("ctrl-s");
+    assert_eq!(fs::read(&path).unwrap(), b"\x80caf\xE9 cr\xE8me");
+    cx.simulate_prompt_answer("Save as UTF-8");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), "€🐶café crème".as_bytes());
+}
+
+#[gpui::test]
+fn bytes_that_are_not_text_are_lost_only_after_a_question(cx: &mut TestAppContext) {
+    let bytes = b"\xEF\xBB\xBFa\xFF";
+    let (_dir, path, _, cx) = open(cx, Some(bytes));
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.simulate_prompt_answer("Cancel");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), bytes);
+    cx.simulate_keystrokes("ctrl-s");
+    cx.simulate_prompt_answer("Save Anyway");
+    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), "\u{FEFF}xa\u{FFFD}".as_bytes());
 }
 
 #[gpui::test]
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: 7 tests fail. The keys do nothing yet, so files keep their old bytes and no question comes up. `saving_without_a_change_does_not_write` already passes; it guards the code of the next step.

- [ ] **Step 3: Implement**

Change `crates/ui/src/editor_keys.rs`:

```diff
--- a/crates/ui/src/editor_keys.rs
+++ b/crates/ui/src/editor_keys.rs
@@ -6,12 +6,12 @@ use gpui::{Action, App, ClipboardItem, Context, KeyBinding};
 
 use crate::editor_view::{EditorView, Reveal};
 
-/// Runs the command with this id in the editor that has the focus.
+/// Runs the command with this id, in the editor that has the focus or in the window.
 #[derive(Debug, Clone, PartialEq, Action)]
 #[action(namespace = editor, no_json)]
 pub struct RunCommand(pub &'static str);
 
-/// Keys, and the id of the command.
+/// Keys, and the id of the command. They work while an editor has the focus.
 const KEYS: &[(&str, &str)] = &[
     ("left", "cursorLeft"),
     ("shift-left", "cursorLeftSelect"),
@@ -81,10 +81,18 @@ const KEYS: &[(&str, &str)] = &[
     ("ctrl-f2", "editor.action.changeAll"),
 ];
 
-/// Binds the keys. They work while an editor has the focus.
+/// Keys that also work without an editor. `files.rs` has their commands.
+const WINDOW_KEYS: &[(&str, &str)] = &[
+    ("ctrl-s", "workbench.action.files.save"),
+    ("ctrl-shift-s", "workbench.action.files.saveAs"),
+];
+
+/// Binds the keys.
 pub fn bind(cx: &mut App) {
-    let bind = |&(keys, id)| KeyBinding::new(keys, RunCommand(id), Some("Editor"));
-    cx.bind_keys(KEYS.iter().map(bind));
+    for (keys, context) in [(KEYS, "Editor"), (WINDOW_KEYS, "Shell")] {
+        let bind = |&(keys, id)| KeyBinding::new(keys, RunCommand(id), Some(context));
+        cx.bind_keys(keys.iter().map(bind));
+    }
 }
 
 /// The motion in the id of a command such as `cursorLeft`.
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -772,7 +772,10 @@ impl Render for EditorView {
             // This also takes the focus when the mouse goes down here.
             .track_focus(&self.focus)
             .on_action(cx.listener(|view, RunCommand(id), _, cx| {
-                view.run(id, cx);
+                if !view.run(id, cx) {
+                    // Perhaps one for the window.
+                    cx.propagate();
+                }
             }))
             .size_full()
             .child(
```

Change `crates/ui/src/files.rs`:

```diff
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -1,13 +1,15 @@
-//! Opening files. Follows VS Code 1.150.0's
-//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`.
+//! Opening and saving files. Follows VS Code 1.150.0's
+//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`, and the messages of
+//! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts`.
 
 #[cfg(test)]
 mod tests;
 
 use std::path::{Path, PathBuf};
 
-use backend::FileError;
+use backend::{FileError, FileStat, WriteOptions};
 use buffer::{Eol, TextBuffer};
+use encoding::{Encoding, Unmappable};
 use gpui::{
     App, AsyncWindowContext, Context, Entity, Focusable, PromptLevel, Subscription, WeakEntity,
     Window, prelude::*,
@@ -25,16 +27,46 @@ pub struct Document {
     pub view: Entity<EditorView>,
     /// `None` for a new file without a name.
     pub path: Option<PathBuf>,
+    encoding: Encoding,
+    /// Saving keeps every byte that was not edited. False when some were not valid text.
+    exact: bool,
+    /// The file as last read or written. `None` when it does not exist yet.
+    stat: Option<FileStat>,
     /// `Editor::alternative_version` when the text was the same as the file.
     saved_version: u64,
     _changes: Subscription,
 }
 
+/// The text of a file, ready to show.
+struct Loaded {
+    buffer: TextBuffer,
+    encoding: Encoding,
+    exact: bool,
+    stat: Option<FileStat>,
+}
+
+impl Loaded {
+    fn empty() -> Self {
+        Self {
+            buffer: new_buffer(""),
+            encoding: Encoding::UTF8,
+            exact: true,
+            stat: None,
+        }
+    }
+}
+
 /// As in VS Code on Windows, text without line breaks gets CRLF.
 fn new_buffer(text: &str) -> TextBuffer {
     TextBuffer::exact(text, Eol::CrLf)
 }
 
+/// Why a file was not saved.
+enum SaveError {
+    File(FileError),
+    Encoding(Unmappable),
+}
+
 impl Document {
     pub fn is_dirty(&self, cx: &App) -> bool {
         self.view.read(cx).editor.alternative_version() != self.saved_version
@@ -63,6 +95,20 @@ async fn ask(
 }
 
 impl Shell {
+    /// Runs a command about files. Returns false when there is none with this id.
+    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        match id {
+            "workbench.action.files.save" => self.start(window, cx, async |shell, cx| {
+                save(&shell, false, cx).await;
+            }),
+            "workbench.action.files.saveAs" => self.start(window, cx, async |shell, cx| {
+                save(&shell, true, cx).await;
+            }),
+            _ => return false,
+        }
+        true
+    }
+
     /// Shows the file from the command line. It can be one that does not exist yet.
     pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
         self.start(window, cx, async |shell, cx| {
@@ -77,10 +123,15 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Entity<EditorView> {
-        self.show(None, new_buffer(text), window, cx)
+        let loaded = Loaded {
+            buffer: new_buffer(text),
+            ..Loaded::empty()
+        };
+        self.show(None, loaded, window, cx)
     }
 
-    /// Starts something that takes a while, after everything that was started before it.
+    /// Starts something that takes a while, after everything that was started before it. So two
+    /// saves never write at the same time.
     fn start(
         &mut self,
         window: &Window,
@@ -99,15 +150,18 @@ impl Shell {
     fn show(
         &mut self,
         path: Option<PathBuf>,
-        buffer: TextBuffer,
+        loaded: Loaded,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Entity<EditorView> {
         let options = self.options.clone();
-        let view = cx.new(|cx| EditorView::new(buffer, options, cx));
+        let view = cx.new(|cx| EditorView::new(loaded.buffer, options, cx));
         window.focus(&view.focus_handle(cx), cx);
         self.document = Some(Document {
             path,
+            encoding: loaded.encoding,
+            exact: loaded.exact,
+            stat: loaded.stat,
             saved_version: view.read(cx).editor.alternative_version(),
             _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
                 shell.update_title(window, cx);
@@ -140,10 +194,10 @@ impl Shell {
 /// one with this name.
 async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut AsyncWindowContext) {
     match load(shell, &path, create, cx).await {
-        Ok(buffer) => {
+        Ok(loaded) => {
             // Fails only when the window is gone.
             let _ = shell.update_in(cx, |shell, window, cx| {
-                shell.show(Some(path), buffer, window, cx);
+                shell.show(Some(path), loaded, window, cx);
             });
         }
         Err(err) => {
@@ -159,17 +213,169 @@ async fn load(
     path: &Path,
     create: bool,
     cx: &AsyncWindowContext,
-) -> Result<TextBuffer, String> {
+) -> Result<Loaded, String> {
     let read = shell.read_with(cx, |shell, _| shell.backend.read(path));
     let read = read.map_err(|err| err.to_string())?;
     cx.background_spawn(async move {
         let content = match read.await {
-            Err(FileError::NotFound) if create => return Ok(new_buffer("")),
+            Err(FileError::NotFound) if create => return Ok(Loaded::empty()),
             content => content.map_err(|err| err.to_string())?,
         };
         let decoded = encoding::decode(content.bytes)
             .ok_or("It is a binary file, or its encoding is not supported.")?;
-        Ok(new_buffer(&decoded.text))
+        Ok(Loaded {
+            buffer: new_buffer(&decoded.text),
+            encoding: decoded.encoding,
+            exact: decoded.exact,
+            stat: Some(content.stat),
+        })
     })
     .await
 }
+
+/// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
+/// after a cancelled question, and when the text changed during the save.
+async fn save(shell: &WeakEntity<Shell>, save_as: bool, cx: &mut AsyncWindowContext) -> bool {
+    let start = shell.read_with(cx, |shell, cx| {
+        let doc = shell.document.as_ref()?;
+        let needed = save_as || doc.stat.is_none() || doc.is_dirty(cx);
+        needed.then(|| {
+            (
+                doc.path.clone(),
+                doc.stat,
+                doc.encoding,
+                doc.exact,
+                doc.name(),
+            )
+        })
+    });
+    let Ok(Some((own_path, stat, mut encoding, exact, own_name))) = start else {
+        return true;
+    };
+    if !exact {
+        let message = format!("Some bytes in '{own_name}' are not valid text.");
+        let detail = "They are shown as \u{FFFD}. Saving replaces them with that character.";
+        let buttons = ["Save Anyway", "Cancel"];
+        if ask(cx, &message, Some(detail), &buttons).await != 0 {
+            return false;
+        }
+    }
+
+    let mut target = own_path.clone().filter(|_| !save_as);
+    let mut options = WriteOptions {
+        expected: stat,
+        unlock: false,
+    };
+    loop {
+        let path = match target.take() {
+            Some(path) => path,
+            None => {
+                // The dialog asks before it replaces a file.
+                options.expected = None;
+                match choose_path(own_path.as_deref(), &own_name, cx).await {
+                    Some(path) => path,
+                    None => return false,
+                }
+            }
+        };
+        let error = match write(shell, &path, encoding, options, cx).await {
+            Some(Ok(saved)) => return saved,
+            Some(Err(error)) => error,
+            None => return false,
+        };
+
+        let message = format!("Failed to save '{}'.", name(&path));
+        match error {
+            SaveError::Encoding(error) => {
+                let detail = format!("{error}.");
+                let buttons = ["Save as UTF-8", "Cancel"];
+                if ask(cx, &message, Some(&detail), &buttons).await != 0 {
+                    return false;
+                }
+                encoding = Encoding::UTF8;
+                target = Some(path);
+            }
+            SaveError::File(error) => {
+                let mut next = options;
+                let first = match error {
+                    FileError::Changed => {
+                        next.expected = None;
+                        "Overwrite"
+                    }
+                    FileError::ReadOnly => {
+                        next.unlock = true;
+                        "Overwrite"
+                    }
+                    _ => "Retry",
+                };
+                let buttons = [first, "Save As...", "Cancel"];
+                match ask(cx, &message, Some(&error.to_string()), &buttons).await {
+                    0 => {
+                        options = next;
+                        target = Some(path);
+                    }
+                    1 => {}
+                    _ => return false,
+                }
+            }
+        }
+    }
+}
+
+async fn choose_path(
+    current: Option<&Path>,
+    name: &str,
+    cx: &mut AsyncWindowContext,
+) -> Option<PathBuf> {
+    // Without a folder, Windows takes the one that was used last.
+    let folder = current.and_then(Path::parent).unwrap_or(Path::new(""));
+    let chosen = cx.update(|_, cx| cx.prompt_for_new_path(folder, Some(name)));
+    chosen.ok()?.await.ok()?.ok()?
+}
+
+/// Writes the text as it is now. `Ok` says whether it is still the text in the editor afterwards.
+/// `None` when the window is gone.
+async fn write(
+    shell: &WeakEntity<Shell>,
+    path: &Path,
+    encoding: Encoding,
+    options: WriteOptions,
+    cx: &mut AsyncWindowContext,
+) -> Option<Result<bool, SaveError>> {
+    let snapshot = shell.update(cx, |shell, cx| {
+        let doc = shell.document.as_ref()?;
+        let (buffer, version) = doc.view.update(cx, |view, _| {
+            // Undo can go back to the saved text.
+            view.editor.push_undo_stop();
+            let editor = &view.editor;
+            (editor.buffer().clone(), editor.alternative_version())
+        });
+        Some((shell.backend.clone(), buffer, version))
+    });
+    let (backend, buffer, version) = snapshot.ok()??;
+    let target = path.to_owned();
+    let written = cx
+        .background_spawn(async move {
+            let bytes = encoding.encode(buffer.chunks());
+            let bytes = bytes.map_err(SaveError::Encoding)?;
+            let written = backend.write(&target, bytes, options).await;
+            written.map_err(SaveError::File)
+        })
+        .await;
+    let stat = match written {
+        Ok(stat) => stat,
+        Err(error) => return Some(Err(error)),
+    };
+    let saved = shell.update_in(cx, |shell, window, cx| {
+        let doc = shell.document.as_mut()?;
+        doc.path = Some(path.to_owned());
+        doc.encoding = encoding;
+        doc.stat = Some(stat);
+        doc.exact = true;
+        doc.saved_version = version;
+        let saved = !doc.is_dirty(cx);
+        shell.update_title(window, cx);
+        Some(saved)
+    });
+    saved.ok()?.map(Ok)
+}
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -1,14 +1,17 @@
 //! The main window's root view: the workbench regions. Only the editor area has content so far.
-//! `files.rs` opens what is in it.
+//! `files.rs` opens and saves what is in it.
 
 use std::sync::Arc;
 
 use backend::Backend;
 use editor::EditorOptions;
-use gpui::{Context, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rgb};
+use gpui::{
+    Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rgb,
+};
 
 use crate::WINDOW_TITLE;
 use crate::colors;
+use crate::editor_keys::RunCommand;
 use crate::files::Document;
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
 
@@ -21,6 +24,8 @@ pub struct Shell {
     pub title: SharedString,
     /// The work that was started last. It waits for what was started before it.
     pub last_work: Option<Task<()>>,
+    /// Has the focus when no editor is open, so that keys work.
+    focus: FocusHandle,
 }
 
 impl Shell {
@@ -36,18 +41,21 @@ impl Shell {
             .detach();
         cx.observe_window_bounds(window, |_, _, cx| cx.notify())
             .detach();
+        let focus = cx.focus_handle();
+        window.focus(&focus, cx);
         Self {
             backend,
             options,
             document: None,
             title: WINDOW_TITLE.into(),
             last_work: None,
+            focus,
         }
     }
 }
 
 impl Render for Shell {
-    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let viewport = window.viewport_size();
         let sizes = Sizes::for_window(viewport.width.as_f32(), viewport.height.as_f32());
 
@@ -93,6 +101,11 @@ impl Render for Shell {
             .border_color(rgb(colors::BORDER));
 
         div()
+            .key_context("Shell")
+            .track_focus(&self.focus)
+            .on_action(cx.listener(|shell, RunCommand(id), window, cx| {
+                shell.run(id, window, cx);
+            }))
             .size_full()
             .flex()
             .flex_col()
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p ui`
Expect: 62 tests pass.

- [ ] **Step 5: Try the real dialogs**

Use a copy, not a file of the repo: `Copy-Item README.md $env:TEMP\p09.md; cargo run -p app -- $env:TEMP\p09.md`
Check: Ctrl+S after typing removes the `●`. Ctrl+Shift+S opens in the folder of the file, with its name filled in, and the window then shows the new name. After `Add-Content $env:TEMP\p09.md 'other'`, typing and Ctrl+S asks before it overwrites. After `Set-ItemProperty $env:TEMP\p09.md IsReadOnly $true`, it asks again.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): save files"
```

---

### Task 6: New, open, and the question about unsaved changes

**Files:**
- Modify: `crates/ui/src/files.rs`, `shell.rs`, `editor_keys.rs`, `lib.rs`, `window_state.rs`
- Test: `crates/ui/src/files/tests.rs`, `crates/ui/src/shell.rs`

**Interfaces:**
- Consumes: `save`, `load`, `Loaded`, `Shell::{start, show, run}` (Tasks 4 and 5); `StateStore` from P05.
- Produces:
  - `Shell::new(backend, options, store: Option<Rc<StateStore>>, window, cx)`, which also handles closing the window
  - `Shell::run` also for `workbench.action.files.newUntitledFile` and `workbench.action.files.openFile`
  - `Shell::may_close(&mut self, window, cx) -> bool`; inside `files.rs`, `may_discard(&WeakEntity<Shell>, cx) -> bool`
  - `window_state::{save(&Window, &App, &StateStore), save_on_quit(&Window, &App, Rc<StateStore>)}` in place of `save_on_close`: a window has room for only one close callback, and `Shell` needs it now

- [ ] **Step 1: Write the failing tests**

Change `crates/ui/src/files/tests.rs`:

```diff
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -22,7 +22,7 @@ fn open<'a>(
     let file = path.clone();
     let (shell, cx) = cx.add_window_view(|window, cx| {
         let options = Default::default();
-        let mut shell = Shell::new(Arc::new(LocalBackend), options, window, cx);
+        let mut shell = Shell::new(Arc::new(LocalBackend), options, None, window, cx);
         shell.open(file, window, cx);
         shell
     });
@@ -93,6 +93,20 @@ fn a_missing_file_is_created_by_saving(cx: &mut TestAppContext) {
     assert_eq!(fs::read(&path).unwrap(), b"");
 }
 
+#[gpui::test]
+fn a_new_file_asks_for_a_name(cx: &mut TestAppContext) {
+    let (dir, _, shell, cx) = open(cx, Some(b"one"));
+    cx.simulate_keystrokes("ctrl-n");
+    cx.simulate_input("x");
+    shows(&shell, cx, "\u{25cf} Untitled-1", "x");
+    cx.simulate_keystrokes("ctrl-s");
+    let path = dir.path().join("b.txt");
+    cx.simulate_new_path_selection(|_| Some(path.clone()));
+    cx.run_until_parked();
+    shows(&shell, cx, "b.txt", "x");
+    assert_eq!(fs::read(&path).unwrap(), b"x");
+}
+
 #[gpui::test]
 fn saving_under_another_name_leaves_the_first_file(cx: &mut TestAppContext) {
     let (dir, path, shell, cx) = open(cx, Some(b"one"));
@@ -177,4 +191,70 @@ fn a_binary_file_is_not_shown(cx: &mut TestAppContext) {
     assert!(detail.starts_with("It is a binary file"));
     cx.simulate_prompt_answer("OK");
     shell.read_with(cx, |shell, _| assert!(shell.document.is_none()));
+    // The keys still work.
+    cx.simulate_keystrokes("ctrl-n");
+    shows(&shell, cx, "Untitled-1", "");
+}
+
+#[gpui::test]
+fn opening_another_file_asks_about_changes(cx: &mut TestAppContext) {
+    let (dir, path, shell, cx) = open(cx, Some(b"one"));
+    let other = dir.path().join("b.txt");
+    fs::write(&other, "two").unwrap();
+    cx.simulate_input("x");
+    for (answer, title, text) in [
+        ("Cancel", "\u{25cf} a.txt", "xone"),
+        ("Save", "b.txt", "two"),
+    ] {
+        cx.simulate_keystrokes("ctrl-o");
+        cx.simulate_path_prompt_response(|_| Some(vec![other.clone()]));
+        cx.run_until_parked();
+        cx.simulate_prompt_answer(answer);
+        cx.run_until_parked();
+        shows(&shell, cx, title, text);
+    }
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
+}
+
+#[gpui::test]
+fn opening_the_same_file_shows_what_was_just_saved(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-o");
+    cx.simulate_path_prompt_response(|_| Some(vec![path]));
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Save");
+    cx.run_until_parked();
+    shows(&shell, cx, "a.txt", "xone");
+}
+
+#[gpui::test]
+fn the_window_closes_after_the_question(cx: &mut TestAppContext) {
+    let (_dir, path, _, cx) = open(cx, Some(b"one"));
+    cx.simulate_input("x");
+    assert!(!cx.simulate_close());
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Cancel");
+    cx.run_until_parked();
+    assert_eq!(cx.windows().len(), 1);
+    assert!(!cx.simulate_close());
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Save");
+    cx.run_until_parked();
+    assert_eq!(cx.windows().len(), 0);
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
+}
+
+#[gpui::test]
+fn the_window_waits_for_a_running_save(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    cx.simulate_input("x");
+    shell.update_in(cx, |shell, window, cx| {
+        shell.run("workbench.action.files.save", window, cx);
+        assert!(!shell.may_close(window, cx));
+    });
+    cx.run_until_parked();
+    assert!(!cx.has_pending_prompt());
+    assert_eq!(cx.windows().len(), 0);
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
 }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: it does not compile, with "no method named `may_close` found" and "this function takes 4 arguments but 5 arguments were supplied".

- [ ] **Step 3: Implement**

Change `crates/ui/src/editor_keys.rs`:

```diff
--- a/crates/ui/src/editor_keys.rs
+++ b/crates/ui/src/editor_keys.rs
@@ -83,6 +83,8 @@ const KEYS: &[(&str, &str)] = &[
 
 /// Keys that also work without an editor. `files.rs` has their commands.
 const WINDOW_KEYS: &[(&str, &str)] = &[
+    ("ctrl-n", "workbench.action.files.newUntitledFile"),
+    ("ctrl-o", "workbench.action.files.openFile"),
     ("ctrl-s", "workbench.action.files.save"),
     ("ctrl-shift-s", "workbench.action.files.saveAs"),
 ];
```

Change `crates/ui/src/files.rs`:

```diff
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -1,6 +1,7 @@
-//! Opening and saving files. Follows VS Code 1.150.0's
-//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`, and the messages of
-//! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts`.
+//! Opening and saving files, and the questions about them. Follows VS Code 1.150.0's
+//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`, the messages of
+//! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts` and
+//! `src/vs/workbench/services/dialogs/browser/abstractFileDialogService.ts`.
 
 #[cfg(test)]
 mod tests;
@@ -11,13 +12,14 @@ use backend::{FileError, FileStat, WriteOptions};
 use buffer::{Eol, TextBuffer};
 use encoding::{Encoding, Unmappable};
 use gpui::{
-    App, AsyncWindowContext, Context, Entity, Focusable, PromptLevel, Subscription, WeakEntity,
-    Window, prelude::*,
+    App, AsyncWindowContext, Context, Entity, Focusable, PathPromptOptions, PromptLevel,
+    Subscription, WeakEntity, Window, prelude::*,
 };
 
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
 use crate::shell::Shell;
+use crate::window_state;
 
 /// VS Code's name for a file that was never saved.
 const UNTITLED: &str = "Untitled-1";
@@ -98,6 +100,28 @@ impl Shell {
     /// Runs a command about files. Returns false when there is none with this id.
     pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
         match id {
+            "workbench.action.files.newUntitledFile" => {
+                self.start(window, cx, async |shell, cx| {
+                    if may_discard(&shell, cx).await {
+                        show(&shell, None, Loaded::empty(), cx);
+                    }
+                });
+            }
+            "workbench.action.files.openFile" => {
+                let chosen = cx.prompt_for_paths(PathPromptOptions {
+                    files: true,
+                    directories: false,
+                    multiple: false,
+                    prompt: None,
+                });
+                self.start(window, cx, async |shell, cx| {
+                    if let Ok(Ok(Some(paths))) = chosen.await
+                        && let Some(path) = paths.into_iter().next()
+                    {
+                        open(&shell, path, false, cx).await;
+                    }
+                });
+            }
             "workbench.action.files.save" => self.start(window, cx, async |shell, cx| {
                 save(&shell, false, cx).await;
             }),
@@ -130,8 +154,33 @@ impl Shell {
         self.show(None, loaded, window, cx)
     }
 
+    /// Whether the window may close now. If not, it closes later, when the running saves are done
+    /// and the question about unsaved changes is answered.
+    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        let dirty = self.document.as_ref().is_some_and(|doc| doc.is_dirty(cx));
+        if !dirty && self.running == 0 {
+            return true;
+        }
+        if !self.closing {
+            self.closing = true;
+            self.start(window, cx, async |shell, cx| {
+                let close = may_discard(&shell, cx).await;
+                let _ = shell.update_in(cx, |shell, window, cx| {
+                    shell.closing = false;
+                    if close {
+                        if let Some(store) = &shell.store {
+                            window_state::save(window, cx, store);
+                        }
+                        window.remove_window();
+                    }
+                });
+            });
+        }
+        false
+    }
+
     /// Starts something that takes a while, after everything that was started before it. So two
-    /// saves never write at the same time.
+    /// saves never write at the same time, and a window that closes waits for both.
     fn start(
         &mut self,
         window: &Window,
@@ -139,11 +188,13 @@ impl Shell {
         work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncWindowContext) + 'static,
     ) {
         let before = self.last_work.take();
+        self.running += 1;
         self.last_work = Some(cx.spawn_in(window, async move |shell, cx| {
             if let Some(before) = before {
                 before.await;
             }
-            work(shell, cx).await;
+            work(shell.clone(), cx).await;
+            let _ = shell.update(cx, |shell, _| shell.running -= 1);
         }));
     }
 
@@ -190,23 +241,45 @@ impl Shell {
     }
 }
 
+fn show(
+    shell: &WeakEntity<Shell>,
+    path: Option<PathBuf>,
+    loaded: Loaded,
+    cx: &mut AsyncWindowContext,
+) {
+    // Fails only when the window is gone.
+    let _ = shell.update_in(cx, |shell, window, cx| shell.show(path, loaded, window, cx));
+}
+
 /// Shows a file in place of the current one. With `create`, a file that does not exist is a new
 /// one with this name.
 async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut AsyncWindowContext) {
-    match load(shell, &path, create, cx).await {
-        Ok(loaded) => {
-            // Fails only when the window is gone.
-            let _ = shell.update_in(cx, |shell, window, cx| {
-                shell.show(Some(path), loaded, window, cx);
-            });
+    // Again when the text changed while the file was read.
+    loop {
+        if !may_discard(shell, cx).await {
+            return;
         }
-        Err(err) => {
-            let message = format!("Could not open '{}'.", name(&path));
-            ask(cx, &message, Some(&err), &["OK"]).await;
+        let version = version(shell, cx);
+        match load(shell, &path, create, cx).await {
+            Ok(_) if version != self::version(shell, cx) => {}
+            Ok(loaded) => return show(shell, Some(path), loaded, cx),
+            Err(err) => {
+                let message = format!("Could not open '{}'.", name(&path));
+                ask(cx, &message, Some(&err), &["OK"]).await;
+                return;
+            }
         }
     }
 }
 
+fn version(shell: &WeakEntity<Shell>, cx: &AsyncWindowContext) -> Option<u64> {
+    let version = shell.read_with(cx, |shell, cx| {
+        let doc = shell.document.as_ref()?;
+        Some(doc.view.read(cx).editor.alternative_version())
+    });
+    version.ok().flatten()
+}
+
 /// Reads and decodes a file in the background. The error is for the user.
 async fn load(
     shell: &WeakEntity<Shell>,
@@ -233,6 +306,23 @@ async fn load(
     .await
 }
 
+/// Asks what to do with unsaved changes. False when they have to stay.
+async fn may_discard(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> bool {
+    let dirty = shell.read_with(cx, |shell, cx| {
+        let doc = shell.document.as_ref()?;
+        doc.is_dirty(cx).then(|| doc.name())
+    });
+    let Ok(Some(name)) = dirty else { return true };
+    let message = format!("Do you want to save the changes you made to {name}?");
+    let detail = "Your changes will be lost if you don't save them.";
+    let buttons = ["Save", "Don't Save", "Cancel"];
+    match ask(cx, &message, Some(detail), &buttons).await {
+        0 => save(shell, false, cx).await,
+        1 => true,
+        _ => false,
+    }
+}
+
 /// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
 /// after a cancelled question, and when the text changed during the save.
 async fn save(shell: &WeakEntity<Shell>, save_as: bool, cx: &mut AsyncWindowContext) -> bool {
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -76,11 +76,11 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
             },
             move |window, cx| {
                 window_icon::follow_theme(window, cx);
-                if let Some(store) = store {
-                    window_state::save_on_close(window, cx, store);
+                if let Some(store) = &store {
+                    window_state::save_on_quit(window, cx, store.clone());
                 }
                 cx.new(|cx| {
-                    let mut shell = Shell::new(backend, editor, window, cx);
+                    let mut shell = Shell::new(backend, editor, store, window, cx);
                     if let Some((text, duration)) = scroll_test {
                         let view = shell.show_text(&text, window, cx);
                         scroll_test::start(view, duration, window);
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -1,6 +1,7 @@
 //! The main window's root view: the workbench regions. Only the editor area has content so far.
 //! `files.rs` opens and saves what is in it.
 
+use std::rc::Rc;
 use std::sync::Arc;
 
 use backend::Backend;
@@ -8,22 +9,29 @@ use editor::EditorOptions;
 use gpui::{
     Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rgb,
 };
+use state::StateStore;
 
-use crate::WINDOW_TITLE;
 use crate::colors;
 use crate::editor_keys::RunCommand;
 use crate::files::Document;
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
+use crate::{WINDOW_TITLE, window_state};
 
 pub struct Shell {
     pub backend: Arc<dyn Backend>,
     /// For every editor that opens.
     pub options: EditorOptions,
+    /// Where the placement of the window is kept.
+    pub store: Option<Rc<StateStore>>,
     /// `None` when no file is open.
     pub document: Option<Document>,
     pub title: SharedString,
     /// The work that was started last. It waits for what was started before it.
     pub last_work: Option<Task<()>>,
+    /// How much work has not finished.
+    pub running: usize,
+    /// The question whether the window may close was asked, or waits for other work.
+    pub closing: bool,
     /// Has the focus when no editor is open, so that keys work.
     focus: FocusHandle,
 }
@@ -32,6 +40,7 @@ impl Shell {
     pub fn new(
         backend: Arc<dyn Backend>,
         options: EditorOptions,
+        store: Option<Rc<StateStore>>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Self {
@@ -41,14 +50,28 @@ impl Shell {
             .detach();
         cx.observe_window_bounds(window, |_, _, cx| cx.notify())
             .detach();
+        let shell = cx.weak_entity();
+        window.on_window_should_close(cx, move |window, cx| {
+            let close = shell.update(cx, |shell, cx| {
+                let close = shell.may_close(window, cx);
+                if close && let Some(store) = &shell.store {
+                    window_state::save(window, cx, store);
+                }
+                close
+            });
+            close.unwrap_or(true)
+        });
         let focus = cx.focus_handle();
         window.focus(&focus, cx);
         Self {
             backend,
             options,
+            store,
             document: None,
             title: WINDOW_TITLE.into(),
             last_work: None,
+            running: 0,
+            closing: false,
             focus,
         }
     }
@@ -142,7 +165,7 @@ mod tests {
 
     fn empty(window: &mut Window, cx: &mut Context<Shell>) -> Shell {
         let backend = Arc::new(backend::LocalBackend);
-        Shell::new(backend, EditorOptions::default(), window, cx)
+        Shell::new(backend, EditorOptions::default(), None, window, cx)
     }
 
     fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
```

Change `crates/ui/src/window_state.rs`:

```diff
--- a/crates/ui/src/window_state.rs
+++ b/crates/ui/src/window_state.rs
@@ -82,14 +82,9 @@ pub fn initial(store: Option<&StateStore>, cx: &App) -> (Option<WindowBounds>, O
     (Some(to_window_bounds(&state)), display_id)
 }
 
-/// Saves the placement when the window closes, and when Windows ends the session with the window
-/// still open (that path runs the app's quit callbacks, not the window's close callback).
-pub fn save_on_close(window: &mut Window, cx: &mut App, store: Rc<StateStore>) {
-    let on_close = store.clone();
-    window.on_window_should_close(cx, move |window, cx| {
-        save(window, cx, &on_close);
-        true
-    });
+/// Saves the placement when Windows ends the session with the window still open. That runs the
+/// app's quit callbacks, not the window's close callback.
+pub fn save_on_quit(window: &Window, cx: &App, store: Rc<StateStore>) {
     let handle = window.window_handle();
     cx.on_app_quit(move |cx| {
         // Fails when the window closed first, which already saved it.
@@ -99,7 +94,8 @@ pub fn save_on_close(window: &mut Window, cx: &mut App, store: Rc<StateStore>) {
     .detach();
 }
 
-fn save(window: &Window, cx: &App, store: &StateStore) {
+/// Saves the placement. Call it before the window closes.
+pub fn save(window: &Window, cx: &App, store: &StateStore) {
     let display = window
         .display(cx)
         .and_then(|display| display.uuid().ok())
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p ui -p app`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`
Expect: 67 tests pass in `ui` and 4 in `app`, and the script prints PASS twice.

- [ ] **Step 5: Try it next to VS Code**

Run: `cargo run -p app`
Check, with files in `$env:TEMP`: Ctrl+O and Ctrl+N work in the empty window. After typing, each of Ctrl+O, Ctrl+N, the close button and Alt+F4 asks the question. Cancel keeps the text, Don't Save drops it, and Save on a new file asks for a name and then goes on. Escape in the question is Cancel.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): ask before unsaved changes are lost"
```

---

### Task 7: Measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md`

**Interfaces:**
- Consumes: the app from Task 6; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07.
- Produces: the measured P09 row, and an open PR.

- [ ] **Step 1: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time. If it prints `NOT SMOOTH`, do not loosen the limit: use `systematic-debugging`.

- [ ] **Step 2: Measure startup and idle use**

The window now opens before the file is there, so startup has to be measured until the title names the file. Copy the config, and in the `xscode-app` scenario of the copy change `"title": "xscode"` to `"title": "lib.rs - xscode"`.

```powershell
Copy-Item D:\bench\p08.json D:\bench\p09.json
# change the title in D:\bench\p09.json, then:
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p09.jsonl
& $bench idle --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p09.jsonl
& $bench report D:\bench\results\p09.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. The idle runs take about 20 minutes; leave the machine alone. P08 did not measure idle use, so this is also the first number with the blinking cursor. If one is over its target, stop and report.

- [ ] **Step 3: Update the documents**

In the design document, below the "Our app, P08" row, with the measured medians:

```markdown
| Our app, P09 (opening and saving; startup until the file shows) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the table under "### Crates", below the `buffer` / `editor` row:

```markdown
| `encoding` | Bytes of a file to text and back | `encoding_rs`, `chardetng` | App |
```

Under "## Backend abstraction", at the end of "### Rules":

```markdown
- Calls are added to the trait in the phase that first uses them. P09 has `read` and `write` for whole files. They return boxed futures, so the trait needs no async runtime; `LocalBackend` does its work on the thread that polls them.
```

In "### Editor core", replace "Mixed line endings are made the same on loading, as in VS Code." with "Mixed line endings are kept, unlike in VS Code, so saving changes only the edited lines. New lines get the ending that most lines have." Then add after **Cursors**:

```markdown
- **Files:** a file keeps its encoding, byte order mark and line endings. The encoding is guessed when the bytes are not UTF-8, and a guess only counts if it gives the same bytes back. Saving never replaces a character without asking.
```

Under "### Open questions", replace the line about mixed line endings with:

```markdown
- [x] How a file with mixed line endings is saved: they are kept, decided in P09. A file that is opened and saved has the same bytes
```

In `docs/reference/benchmarks.md`, change "(since P07; now `D:\bench\p08.json`)" to "(since P07; now `D:\bench\p09.json`, which waits until the title names the file)".

In `README.md`:

- Replace "You can edit a file in XSCode, but not save it yet. There are no releases." with "XSCode edits one file at a time, without tabs or folders. There are no releases."
- Under **Works today**, replace "One UTF-8 file, given on the command line, drawn with line numbers" with "Opening and saving a file, in the encoding and with the line endings it had"
- Replace "**Next:** opening and saving files." with "**Next:** settings and keybindings."
- In the table of arguments, change "Shows this file" to "Opens this file, or a new one with this name"
- In the performance table, put the new startup, memory and CPU.
- Replace "Today the app only has the window, the editor view and the text buffer." with "Today the app only has the window, the editor view, the text buffer and local files."
- In the table of crates, take `backend` out of the last row, and add above the row of `state`:

```markdown
| [`encoding`](crates/encoding) | Bytes of a file to text and back, and guessing the encoding | Working |
| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Local files |
```

- In the roadmap, change "4 of 9 phases done" to "5 of 9 phases done".

- [ ] **Step 4: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 5: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P09 file decisions and measurements"
git push -u origin feat/p09-backend-and-files
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill. Name the differences from VS Code under "Decisions made while planning", first of all the mixed line endings, and the measurements. Wait for CI (fmt, linux, windows, deny). Do not merge: ask the user.

---

## Done when

- A file that is opened and saved has the same bytes, for every encoding in the fixtures and for random bytes, and an edit changes only its own lines. The exception is a file with a byte order mark and bytes that do not fit it: there the save asks first.
- Opening, saving, new files and closing do the same as in VS Code, apart from "Decisions made while planning".
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- `settings.json`, the command registry and changing keys (P10)
- Files of 100 MB, read in pieces (P12)
- Auto-save, and unsaved changes that survive a restart (P13)
- The encoding and line ending in the status bar, and changing them (P20)
- Folders, and noticing changes by other programs (P21); tabs (P22)
- The remote backend (P27 and later)

## Changes made while building

A review after Task 6 found ways to lose text that the code above allows. The code blocks of the tasks are left as they were; this is what differs now.

| Problem | Change |
| --- | --- |
| A new file with a name replaced a file that another program had created in the meantime, without a question | `WriteOptions::expected` is an `Expected`: `Anything`, `Missing` or `Same(FileStat)`. With `Missing`, the write fails with `FileError::Exists`, and the save asks. |
| A save emptied the file before it wrote. If another program had locked it, or the disk was full, the content was gone. | The text is written over the old one, and then the file gets its new length. A locked file keeps its content. |
| After such a failed save, undoing to the first text counted as saved, so the window closed without a question | `FileError::Incomplete`: the file counts as changed until a save succeeds. |
| Shift_JIS and EUC-JP stored `¥`, `‾` and `−` as `\`, `~` and `－` without an error | `encode` reads its own bytes back, and a character that comes back as another one is `Unmappable`. |

Known, and not changed: a UTF-16 file without a byte order mark that gets a character from U+0100 up in its first 512 bytes is written correctly, but looks like a binary file the next time. VS Code adds a mark to such files.

## Self-review (2026-12-17)

1. **Spec coverage.** "`Backend` trait" and "`LocalBackend`": Task 3. "Open and save": Tasks 4, 5 and 6. "Encodings": Task 2, and the questions about them in Task 5. "Line endings": Task 1. "Dirty state": Task 4 for the title, Task 6 for the question. "Files round-trip byte-for-byte": the property test in Task 2, and the window tests in Task 5. The open question about mixed line endings: Tasks 1 and 7. The benchmark re-run that every phase with files needs: Task 7.
2. **Placeholders.** Only the `<…>` values in Task 7 Step 3, which are measured in Step 2.
3. **Names.** The code blocks were taken out of this document and applied to `main` task by task. Each result was the same as the code that was built and tested.
4. **Order.** Tasks 1, 2 and 3 do not need each other, except that the tests of 2 use `TextBuffer::exact` from 1. Task 4 needs all three. Tasks 5, 6 and 7 each need the one before.
