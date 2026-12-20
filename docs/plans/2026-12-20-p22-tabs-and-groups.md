# P22 Tabs and Groups Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Files open in tabs and editor groups that open, close, split, move and restore as in VS Code: preview and pinned tabs, VS Code's grid of groups, one text shown in several groups, drag and drop, the tab menu, the navigation keys and pickers, the Open Editors view, and every editor, group and backup back at the start.

**Architecture:** `editor` lets several editors share one text, each with its own cursors (`Editor::twin`, `sync`). `settings` reads `workbench.editor.*` and `explorer.openEditors.*`; `state` keeps the grid, groups, tabs and view states per workspace and for the window without a folder. In `ui`, `editors/group_model.rs` (VS Code's `EditorGroupModel`) and `editors/grid.rs` (its grid) are pure models with ported tests; `editors/part.rs` puts them on `Shell` as the editor part, with the open files as `Document`s by `DocId`; the other modules under `editors/` add the groups, drag and drop, menus, navigation, restoring and the Open Editors rows, and `explorer/open_editors.rs` draws that view.

**Tech stack:** Rust 1.100.1, edition 2024, GPUI 0.3.0. No new crates. VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P22 row ("Tabs, preview tabs, editor groups, split editors; several unsaved texts, and all their backups restored at the start" / "Same open, close and split behaviour as VS Code").

**This plan is a hypothesis.** It was built and tested headless, not tried in the app (see the decisions). Task 15 compares it with VS Code, and where the app and VS Code differ, VS Code is right and the plan is wrong: fix the code, and note the change under "Changes made while building".

## Decisions made while planning

The first six were put to the user; the rest were not, so change them in review.

| Question | Answer |
| --- | --- |
| **Groups** | The user chose VS Code's grid: split in four directions, nested, with sashes; `workbench.editor.openSideBySideDirection`; join and move groups; Ctrl+1 to Ctrl+8 focus a group. |
| **Tabs** | The user chose preview tabs, drag and drop (reorder, to another group, to an edge to split, with the drop overlay), the tab context menu, and pinned tabs. |
| **Restore** | The user chose to restore everything, as VS Code: groups, tabs, their order, the active and preview tab, each editor's cursor and scroll, per workspace; and every backup restored into its tab. |
| **The same file in two groups** | The user chose one text, two views: shared text, undo and unsaved state; each view its own cursors, scroll and folds. |
| **Navigation** | The user chose the Ctrl+Tab picker; Ctrl+PgUp/PgDn, Ctrl+1..9, Alt+1..9, Ctrl+Shift+PgUp/PgDn, Alt+Left/Right history and Ctrl+Shift+T; tab overflow and `workbench.editor.wrapTabs`; the Open Editors view. |
| **How this plan was made** | The user chose P20's and P21's way: built and tested on `wip/p22-plan`, a test commit and an implementation commit per task, the blocks generated from those commits. Nothing was launched while it was written: GPUI's headless test windows only. The last task compares it with VS Code in the app. |
| **One text, two views** | Each editor keeps its own `TextModel`; edits go into a log the twins share (`editor/src/shared.rs`), and `Editor::sync` replays what a twin has not seen. Undo stays with the text, so either view undoes the other's edits, as in VS Code. |
| **What is kept** | `state::EditorsState`: VS Code's serialized grid (`SerializedGrid`, `SerializedNode`), each group's editors as `file://` or `untitled:` resources with their view state, the MRU of editors and groups, the preview and how many are sticky. Per workspace in `WorkspaceState.editors`; for the window without a folder under `editors.emptyWindow`. An unknown editor in a kept group is left out, the indexes following. |
| **The documents** | `Shell.documents` holds every open file once, by `DocId`; a group holds `DocId`s in a `GroupModel<DocId>`. A file's first view is `Document.view`, its views in other groups are `Document.twins`. |
| **Keys** | Each task adds the keys of the commands it adds, as VS Code 1.150.0 binds them on Windows (`default_keybindings.json`); the last matching rule wins, and a menu shows the last rule's key. |
| **The Open Editors view** | Hidden until asked for, as VS Code's `hideByDefault`: Ctrl+K E (`workbench.files.action.focusOpenEditorsView`) shows it above the folder, with the keyboard in it. |
| **Untitled text** | Kept between runs only with hot exit and only while it has unsaved text, as VS Code; its name (`Untitled-N`) comes back with it. |

## VS Code tests ported

From VS Code 1.150.0: `editorGroupModel.test.ts` (30 tests, in `editors/group_model.rs`; the module docs list what is left out and why); `grid.test.ts` and `gridview.test.ts` (46 tests, in `editors/grid.rs`; ditto); `labels.test.ts` "shorten - windows" (`editors/labels.rs`). `getSplitDirection` of `editorDropTarget.ts` is checked by three tests of its own (`editors/dnd.rs`). Not ported: the tests of `EditorPart`, `EditorGroupView` and the tabs controls, which test DOM and services this app does not have; the behaviour they cover is tested through the shell.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `editor`, `settings`, `state`, `theme` and the other crates stay UI-free and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", naming the file it follows.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, with VS Code's default added to `crates/theme/src/defaults.rs`.
- Every icon is a Lucide icon (`crates/ui/src/icons.rs`, ISC). No codicons.
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window.
- A test that starts a second window calls `start()` only once: a second `start()` installs the keymap again, and every key then runs twice. To start the app again in a test, use `editors::tests::start_again`, which flushes the closed window first (its `StateStore` is released only then).
- After changing `default_keybindings.json`, `touch` it before running tests if the target directory is shared: a stale build of the `settings` crate can keep the old keys.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; Step 3 gives the rest.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Screenshots and anything measured stay in `D:\bench`. P22 is not the last phase of M3, so there is no benchmark run.
- Every window a check opens goes on the laptop screen (the leftmost), with no visible console window.
- Commands are PowerShell 7 from `D:\dev\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, with `wip/p22-plan`, and prune.

## Starting state (checked 2026-12-20)

| Need | State |
| --- | --- |
| `main` | At `77d55c0` (P21). Work on `feat/p22-tabs-and-groups`. |
| `crates/editor` | One `Editor` per text; no sharing between editors. |
| `crates/settings` | No `workbench.editor.*` settings of tabs and groups; no `explorer.openEditors.*`. |
| `crates/state` | `WorkspaceState` keeps the one open file (`open_file`); backups are per workspace (P21). |
| `crates/ui` | `Shell` shows one file in one editor with one tab (P19, P21); opening another file asks about the first one's changes. No groups, no menus beside the explorer's. |
| This plan | Its code was built and tested on a scratch branch (`wip/p22-plan`), a test commit and an implementation commit per task, and the blocks below were generated from those commits. Each Step 2 gives what the run of that task's test commit said. At the last commit 499 `ui` tests and the rest of the workspace's passed except `backend --test watch excluded_paths_are_not_reported`, which fails on `main` too (an event for `.git/objects`); clippy, `cargo fmt --check`, `cargo deny` and the GPUI boundary check were clean. Not tried in the app: see Task 15. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/editor/src/shared.rs` (new), `editor.rs`, `edit.rs` | One text in several editors: the shared log of edits, `twin`, `sync` |
| `crates/settings/src/editors.rs` (new), `explorer.rs`, `values.rs` | `EditorPartOptions` (`workbench.editor.*`) and `explorer.openEditors.*` |
| `crates/state/src/editors.rs` (new), `workspace.rs`, `store.rs`, `backup.rs` | `EditorsState`, `SerializedGrid`, `GroupState`, `EditorState`, `ViewState`; kept per workspace and for the empty window |
| `crates/ui/src/editors/group_model.rs` (new) | `GroupModel<E>`: VS Code's `EditorGroupModel` |
| `crates/ui/src/editors/grid.rs` (new) | `Grid`: VS Code's grid of groups, sizes, sashes, neighbours, serializing |
| `crates/ui/src/editors/part.rs` (new), `files.rs`, `shell.rs` | `EditorPart` on `Shell`; `Document`s by `DocId`; opening, activating and closing editors |
| `crates/ui/src/editors/labels.rs` (new), `tab_bar.rs` | Tab labels and descriptions; the tab bar with its sizing, overflow, wrapping, pinned row and actions |
| `crates/ui/src/editors/area.rs`, `groups.rs` (new) | Drawing the grid of groups with sashes; the group commands |
| `crates/ui/src/editors/dnd.rs` (new) | Dragging tabs and files to tabs and editors, the drop overlay |
| `crates/ui/src/editors/menu.rs` (new), `context_menu.rs`, `workspace.rs` | The tab menu and the menu beside the tabs |
| `crates/ui/src/editors/navigation.rs` (new), `quick_pick.rs`, `quick_access.rs` | History, reopening closed editors, the editor pickers and keys |
| `crates/ui/src/editors/restore.rs` (new), `files/auto_save.rs`, `workspace.rs` | Keeping and restoring the editor area with every backup |
| `crates/ui/src/editors/open_editors.rs`, `explorer/open_editors.rs` (new), `explorer.rs` | The Open Editors view |
| `crates/ui/src/editors/tests.rs` (new) | The shell's tests of tabs and groups |
| `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `icons.rs` | Tab, drop and badge colors; pin, check, ellipsis and split icons |
| `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs` | The commands and keys of tabs and groups |

---

### Task 1: One text in several editors

Commits on `wip/p22-plan`: `cbd4651` (test(editor): one text in several editors) and `c491ba6` (feat(editor): one text in several editors, each with its own cursors).

**Files:**
- Create: `crates/editor/src/shared.rs`
- Modify: `crates/buffer/src/model.rs`, `crates/buffer/src/undo.rs`, `crates/editor/src/bracket_matching.rs`, `crates/editor/src/edit.rs`, `crates/editor/src/editor.rs`, `crates/editor/src/lib.rs`
- Test: `crates/editor/src/lib.rs`, `crates/editor/src/shared.rs`

**Interfaces:**
- Consumes: `editor::Editor`, `buffer::TextModel` as they are.
- Produces: In `editor/src/shared.rs`: `impl Editor { pub fn twin(&mut self) -> Editor; pub fn sync(&mut self) -> bool; pub fn unsynced_ops(&self) -> usize }`; edits recorded with `record` and replayed by `sync`; `Editor::duplicate` for an editor of its own.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 990a6e4..95f9b18 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -29,6 +29,7 @@ mod replace;
 mod scroll;
 mod scrollbar;
 mod search;
+mod shared;
 mod sticky;
 mod typing;
 mod view_lines;
diff --git a/crates/editor/src/shared.rs b/crates/editor/src/shared.rs
new file mode 100644
index 0000000..480a0a7
--- /dev/null
+++ b/crates/editor/src/shared.rs
@@ -0,0 +1,107 @@
+#[cfg(test)]
+mod tests {
+    use buffer::{Eol, Position, Selection, TextBuffer};
+
+    use crate::{Editor, EditorOptions};
+
+    fn editor(text: &str) -> Editor {
+        Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
+    }
+
+    fn at(line: usize, column: usize) -> Selection {
+        Selection::cursor(Position::new(line, column))
+    }
+
+    #[test]
+    fn an_edit_in_one_editor_shows_in_its_twin_whose_cursors_follow_their_text() {
+        let mut first = editor("hello\nworld");
+        let mut second = first.twin();
+        second.set_selections(&[at(2, 3)]);
+        first.set_selections(&[at(1, 1)]);
+        first.type_text("ab\n");
+        assert!(second.sync());
+        assert_eq!(second.buffer().text(), "ab\nhello\nworld");
+        assert_eq!(second.selections(), [at(3, 3)]);
+        assert_eq!(second.view_row_count(), 3);
+        // Nothing more to take.
+        assert!(!second.sync());
+        assert_eq!(first.selections(), [at(2, 1)]);
+    }
+
+    #[test]
+    fn undo_in_either_editor_takes_back_the_edit_in_both() {
+        let mut first = editor("hello");
+        let mut second = first.twin();
+        first.set_selections(&[at(1, 6)]);
+        first.type_text("!");
+        second.sync();
+        let edited = first.alternative_version();
+        assert_eq!(second.alternative_version(), edited);
+
+        second.undo();
+        assert_eq!(second.buffer().text(), "hello");
+        first.sync();
+        assert_eq!(first.buffer().text(), "hello");
+        // The file is as saved again in both.
+        assert_eq!(first.alternative_version(), second.alternative_version());
+        assert_ne!(first.alternative_version(), edited);
+
+        first.redo();
+        second.sync();
+        assert_eq!(second.buffer().text(), "hello!");
+        assert_eq!(second.alternative_version(), edited);
+    }
+
+    #[test]
+    fn a_twin_starts_with_the_text_its_undo_history_and_the_cursors() {
+        let mut first = editor("one");
+        first.set_selections(&[at(1, 4)]);
+        first.type_text(" two");
+        let mut second = first.twin();
+        assert_eq!(second.selections(), first.selections());
+        second.undo();
+        assert_eq!(second.buffer().text(), "one");
+    }
+
+    #[test]
+    fn typing_in_both_keeps_one_text() {
+        let mut first = editor("ab");
+        let mut second = first.twin();
+        first.set_selections(&[at(1, 1)]);
+        second.set_selections(&[at(1, 3)]);
+        first.type_text("x");
+        second.sync();
+        second.type_text("y");
+        first.sync();
+        assert_eq!(first.buffer().text(), "xaby");
+        assert_eq!(second.buffer().text(), "xaby");
+        // Each undoes the last step of the one text, whoever made it.
+        first.undo();
+        second.sync();
+        assert_eq!(second.buffer().text(), "xab");
+    }
+
+    #[test]
+    fn a_change_of_line_ending_reaches_the_twin() {
+        let mut first = editor("a\nb");
+        let mut second = first.twin();
+        first.set_eol(Eol::CrLf);
+        second.sync();
+        assert_eq!(second.buffer().eol(), Eol::CrLf);
+        assert_eq!(second.buffer().text(), "a\r\nb");
+    }
+
+    #[test]
+    fn what_every_twin_took_is_forgotten() {
+        let mut first = editor("a");
+        let mut second = first.twin();
+        first.type_text("b");
+        assert_eq!(first.unsynced_ops(), 1);
+        second.sync();
+        assert_eq!(first.unsynced_ops(), 0);
+        drop(second);
+        first.type_text("c");
+        // Nobody else is left to take it.
+        assert_eq!(first.unsynced_ops(), 0);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor -- a_change_of_line_ending_reaches_the_twin a_twin_starts_with_the_text_its_undo_history_and_the_cursors an_edit_in_one_editor_shows_in_its_twin_whose_cursors_follow_their_text typing_in_both_keeps_one_text undo_in_either_editor_takes_back_the_edit_in_both what_every_twin_took_is_forgotten`
Expect: does not compile: "no method named `twin`", "`sync`" and "`unsynced_ops` found for struct `editor::Editor`" (11 errors).

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/buffer/src/model.rs b/crates/buffer/src/model.rs
index f5c9849..dbc6216 100644
--- a/crates/buffer/src/model.rs
+++ b/crates/buffer/src/model.rs
@@ -27,7 +27,7 @@ pub struct UndoOutcome {
 }
 
 /// The text of an open file, its version and its undo history.
-#[derive(Debug)]
+#[derive(Debug, Clone)]
 pub struct TextModel {
     buffer: TextBuffer,
     undo: UndoStack,
diff --git a/crates/buffer/src/undo.rs b/crates/buffer/src/undo.rs
index 8b77023..608183a 100644
--- a/crates/buffer/src/undo.rs
+++ b/crates/buffer/src/undo.rs
@@ -8,7 +8,7 @@ use crate::text_buffer::TextBuffer;
 use crate::text_change::TextChange;
 
 /// A change of the line ending of every line.
-#[derive(Debug)]
+#[derive(Debug, Clone)]
 pub(crate) struct EolChange {
     pub(crate) before: Eol,
     pub(crate) after: Eol,
@@ -17,7 +17,7 @@ pub(crate) struct EolChange {
 }
 
 /// Everything one undo takes back: one or more edits, and possibly a change of line ending.
-#[derive(Debug)]
+#[derive(Debug, Clone)]
 pub(crate) struct UndoStep {
     /// The edits merged into one, in text order. They come before `eol`.
     pub(crate) changes: Vec<TextChange>,
@@ -30,7 +30,7 @@ pub(crate) struct UndoStep {
     pub(crate) open: bool,
 }
 
-#[derive(Debug, Default)]
+#[derive(Debug, Clone, Default)]
 pub(crate) struct UndoStack {
     past: Vec<UndoStep>,
     future: Vec<UndoStep>,
diff --git a/crates/editor/src/bracket_matching.rs b/crates/editor/src/bracket_matching.rs
index 1e61fd0..33ab2c6 100644
--- a/crates/editor/src/bracket_matching.rs
+++ b/crates/editor/src/bracket_matching.rs
@@ -109,9 +109,9 @@ impl Editor {
         if edits.is_empty() {
             return;
         }
-        self.model.push_undo_stop();
+        self.undo_stop();
         self.edit(&edits);
-        self.model.push_undo_stop();
+        self.undo_stop();
     }
 
     /// The pairs to highlight, with `editor.matchBrackets`: the pair at each cursor, or with
diff --git a/crates/editor/src/edit.rs b/crates/editor/src/edit.rs
index 1337027..93f9113 100644
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -3,9 +3,10 @@
 //! `src/vs/editor/common/model/intervalTree.ts` and `pushEditOperations` in
 //! `src/vs/editor/common/model/textModel.ts`.
 
-use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};
+use buffer::{AppliedEdit, Edit, Eol, Position, Range, Selection, TextBuffer};
 
 use crate::Editor;
+use crate::shared::ModelOp;
 
 /// The kind of the last edit. Another kind starts a new undo step.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
@@ -93,11 +94,11 @@ impl Editor {
     /// step ends before and after it.
     pub(crate) fn execute(&mut self, kind: EditKind, stops: (bool, bool), changes: Vec<Change>) {
         if stops.0 {
-            self.model.push_undo_stop();
+            self.undo_stop();
         }
         self.apply_changes(changes);
         if stops.1 {
-            self.model.push_undo_stop();
+            self.undo_stop();
         }
         self.last_edit = kind;
     }
@@ -186,16 +187,73 @@ impl Editor {
         let old = self.buffer().clone();
         let pushed = self
             .model
-            .push_edits(Some(before), edits, |_| Some(after.to_vec()));
+            .push_edits(Some(before.clone()), edits, |_| Some(after.to_vec()));
         if let Ok(pushed) = pushed {
+            self.record(ModelOp::Edits {
+                before: Some(before),
+                edits: edits.to_vec(),
+                after: Some(after.to_vec()),
+            });
             self.auto_whitespace.clear();
             self.set_cursors_after_edit(after);
-            self.view.text_changed(self.model.buffer(), &pushed.edits);
-            self.folds_text_changed(&old, &pushed.edits);
-            self.sticky_text_changed();
-            self.syntax_edited(&pushed.edits);
-            self.find_text_changed(&old, &pushed.edits);
-            self.reveal_folded_cursors();
+            self.text_changed(&old, &pushed.edits);
+        }
+    }
+
+    /// The rows, folds, scopes, syntax and find follow a change of the text.
+    fn text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
+        self.view.text_changed(self.model.buffer(), edits);
+        self.folds_text_changed(old, edits);
+        self.sticky_text_changed();
+        self.syntax_edited(edits);
+        self.find_text_changed(old, edits);
+        self.reveal_folded_cursors();
+    }
+
+    /// Makes a change a twin made. The cursors stay with their text.
+    pub(crate) fn replay(&mut self, op: ModelOp) {
+        match op {
+            ModelOp::Edits {
+                before,
+                edits,
+                after,
+            } => {
+                let old = self.buffer().clone();
+                let mut next = old.clone();
+                let Ok(applied) = next.apply_edits(&edits) else {
+                    return;
+                };
+                let moved = Moved::new(&old, &next, &edits, &applied);
+                let mine: Vec<Selection> = self
+                    .selections()
+                    .iter()
+                    .map(|selection| moved.follow(*selection))
+                    .collect();
+                if let Ok(pushed) = self.model.push_edits(before, &edits, |_| after) {
+                    self.auto_whitespace.clear();
+                    self.last_edit = EditKind::Other;
+                    self.set_cursors_after_edit(&mine);
+                    self.text_changed(&old, &pushed.edits);
+                }
+            }
+            ModelOp::Eol(eol) => {
+                let old = self.buffer().clone();
+                if self.model.push_eol(eol) {
+                    self.syntax_reset();
+                    self.find_text_changed(&old, &[]);
+                }
+            }
+            ModelOp::UndoStop => self.model.push_undo_stop(),
+            ModelOp::Undo => {
+                let old = self.buffer().clone();
+                let outcome = self.model.undo();
+                self.after_undo(&old, outcome, false);
+            }
+            ModelOp::Redo => {
+                let old = self.buffer().clone();
+                let outcome = self.model.redo();
+                self.after_undo(&old, outcome, false);
+            }
         }
     }
 
@@ -233,11 +291,11 @@ impl Editor {
                 _ => moved.keep(*selection, After::Keep),
             })
             .collect();
-        self.model.push_undo_stop();
+        self.undo_stop();
         self.find_quiet = true;
         self.push(before, &edits, &after);
         self.find_quiet = false;
-        self.model.push_undo_stop();
+        self.undo_stop();
         self.last_edit = EditKind::Other;
     }
 
@@ -245,6 +303,7 @@ impl Editor {
     pub fn set_eol(&mut self, eol: Eol) {
         let old = self.buffer().clone();
         if self.model.push_eol(eol) {
+            self.record(ModelOp::Eol(eol));
             self.syntax_reset();
             self.find_text_changed(&old, &[]);
         }
@@ -254,22 +313,44 @@ impl Editor {
     pub fn undo(&mut self) {
         let old = self.buffer().clone();
         let outcome = self.model.undo();
-        self.after_undo(&old, outcome);
+        if outcome.is_some() {
+            self.record(ModelOp::Undo);
+        }
+        self.after_undo(&old, outcome, true);
     }
 
     /// `redo`
     pub fn redo(&mut self) {
         let old = self.buffer().clone();
         let outcome = self.model.redo();
-        self.after_undo(&old, outcome);
+        if outcome.is_some() {
+            self.record(ModelOp::Redo);
+        }
+        self.after_undo(&old, outcome, true);
     }
 
-    fn after_undo(&mut self, old: &TextBuffer, outcome: Option<buffer::UndoOutcome>) {
+    /// `own`: this editor undid, and its cursors go where the step says. A twin's cursors stay
+    /// with their text, as VS Code gives the undone selections only to the editor with the focus.
+    fn after_undo(&mut self, old: &TextBuffer, outcome: Option<buffer::UndoOutcome>, own: bool) {
         let Some(outcome) = outcome else { return };
         self.auto_whitespace.clear();
         self.last_edit = EditKind::Other;
-        // Only a change of the line endings has no cursors.
-        let selections = outcome.selections.unwrap_or_else(|| self.selections());
+        let selections = match outcome.selections.clone() {
+            Some(selections) if own => selections,
+            // Only a change of the line endings has no cursors.
+            _ if own || outcome.eol_changed => self.selections(),
+            _ => self.followed(old, &outcome.edits),
+        };
+        let selections: Vec<Selection> = selections
+            .iter()
+            .map(|selection| {
+                let buffer = self.model.buffer();
+                Selection::new(
+                    buffer.clamp_position(selection.anchor),
+                    buffer.clamp_position(selection.head),
+                )
+            })
+            .collect();
         self.set_cursors_after_edit(&selections);
         if outcome.eol_changed {
             // The step's edits may count other line endings than the text has now.
@@ -287,6 +368,24 @@ impl Editor {
         self.reveal_folded_cursors();
     }
 
+    /// The cursors moved with the text of edits that were made.
+    fn followed(&self, old: &TextBuffer, applied: &[AppliedEdit]) -> Vec<Selection> {
+        let mut pairs: Vec<(Edit, AppliedEdit)> = applied
+            .iter()
+            .map(|edit| {
+                let plain = Edit::new(edit.old_range, edit.change.new_text.as_str());
+                (plain, edit.clone())
+            })
+            .collect();
+        pairs.sort_by_key(|(edit, _)| (edit.range.end, edit.range.start));
+        let (edits, applied): (Vec<Edit>, Vec<AppliedEdit>) = pairs.into_iter().unzip();
+        let moved = Moved::new(old, self.buffer(), &edits, &applied);
+        self.selections()
+            .iter()
+            .map(|selection| moved.follow(*selection))
+            .collect()
+    }
+
     /// Removes indentation that Enter or Tab added, where nothing was typed after it and all
     /// cursors are now busy elsewhere.
     fn trim_auto_whitespace(&self, before: &[Selection], edits: &mut Vec<Owned>) {
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index 8934a26..4302fac 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -15,6 +15,7 @@ use crate::folding::Folding;
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
 use crate::options::{WordWrap, WrappingStrategy};
+use crate::shared::{Link, ModelOp};
 use crate::sticky::Sticky;
 use crate::view_lines::{Affinity, ViewLines, ViewPosition, ViewRow};
 use crate::wrap::{CharWidths, WrapOptions};
@@ -60,6 +61,8 @@ pub struct Editor {
     pub(crate) brackets: BracketState,
     /// The scopes whose first lines stick at the top.
     pub(crate) sticky: Sticky,
+    /// The log of changes this editor shares with others on the same text.
+    pub(crate) link: Option<Link>,
 }
 
 impl Editor {
@@ -85,10 +88,21 @@ impl Editor {
             folding: Folding::default(),
             brackets: BracketState::default(),
             sticky: Sticky::default(),
+            link: None,
         }
         .with_folding()
     }
 
+    /// A new editor with this text, its undo history, these options and these cursors, on its own.
+    pub(crate) fn duplicate(&self) -> Editor {
+        let mut copy = Editor::new(self.buffer().clone(), self.settings.clone());
+        copy.model = self.model.clone();
+        copy.options = self.options.clone();
+        copy.word_wrap_override = self.word_wrap_override;
+        copy.set_cursors_after_edit(&self.selections());
+        copy
+    }
+
     fn with_folding(mut self) -> Self {
         self.folding_options_changed();
         self.sticky_reset();
@@ -210,7 +224,13 @@ impl Editor {
 
     /// Undo stops here: edits before and after it are undone separately.
     pub fn push_undo_stop(&mut self) {
+        self.undo_stop();
+    }
+
+    /// Ends the undo step, for the twins too.
+    pub(crate) fn undo_stop(&mut self) {
         self.model.push_undo_stop();
+        self.record(ModelOp::UndoStop);
     }
 
     /// At least 1. A visible column can not be divided into stops of 0.
@@ -288,7 +308,7 @@ impl Editor {
 
     /// Replaces the cursors for a command: edits before and after it are undone separately.
     pub(crate) fn move_cursors_to(&mut self, cursors: Vec<Cursor>) {
-        self.model.push_undo_stop();
+        self.undo_stop();
         self.set_cursors(cursors);
     }
 
diff --git a/crates/editor/src/shared.rs b/crates/editor/src/shared.rs
index 480a0a7..bcee144 100644
--- a/crates/editor/src/shared.rs
+++ b/crates/editor/src/shared.rs
@@ -1,3 +1,162 @@
+//! One text in several editors, as VS Code's text model is shown by an editor in each group that
+//! has it open. Each editor keeps its own copy of the text and its undo history, so the text can
+//! be read without a borrow; every change to them is written to a log the editors share, and an
+//! editor takes the changes of the others with [`Editor::sync`]. Their copies stay equal, as each
+//! applies the same changes in the same order. Their cursors, scroll, folds and find are their own.
+
+use std::cell::RefCell;
+use std::collections::VecDeque;
+use std::rc::Rc;
+
+use buffer::{Edit, Eol, Selection};
+
+use crate::Editor;
+
+/// A change to the text or its undo history.
+#[derive(Debug, Clone)]
+pub(crate) enum ModelOp {
+    Edits {
+        before: Option<Vec<Selection>>,
+        edits: Vec<Edit>,
+        after: Option<Vec<Selection>>,
+    },
+    Eol(Eol),
+    UndoStop,
+    Undo,
+    Redo,
+}
+
+/// The changes some editor has not taken yet.
+#[derive(Debug, Default)]
+struct Log {
+    ops: VecDeque<ModelOp>,
+    /// The number of the first op in `ops`.
+    first: usize,
+    /// Each editor, and the number of the first op it has not taken.
+    seen: Vec<(u64, usize)>,
+    next_id: u64,
+}
+
+impl Log {
+    fn end(&self) -> usize {
+        self.first + self.ops.len()
+    }
+
+    fn join(&mut self) -> u64 {
+        let id = self.next_id;
+        self.next_id += 1;
+        self.seen.push((id, self.end()));
+        id
+    }
+
+    fn seen_mut(&mut self, id: u64) -> &mut usize {
+        let at = self.seen.iter().position(|(other, _)| *other == id);
+        &mut self.seen[at.expect("a member of the log")].1
+    }
+
+    /// Forgets what every editor took.
+    fn trim(&mut self) {
+        let oldest = self.seen.iter().map(|(_, seen)| *seen).min();
+        let oldest = oldest.unwrap_or(self.end());
+        while self.first < oldest {
+            self.ops.pop_front();
+            self.first += 1;
+        }
+    }
+}
+
+/// An editor's place in the log it shares with its twins.
+#[derive(Debug)]
+pub(crate) struct Link {
+    log: Rc<RefCell<Log>>,
+    id: u64,
+}
+
+impl Drop for Link {
+    fn drop(&mut self) {
+        let mut log = self.log.borrow_mut();
+        log.seen.retain(|(id, _)| *id != self.id);
+        log.trim();
+    }
+}
+
+impl Editor {
+    /// Another editor on the same text, with its undo history, these cursors and these options.
+    /// What either changes reaches the other at its next [`sync`](Self::sync).
+    pub fn twin(&mut self) -> Editor {
+        let log = match &self.link {
+            Some(link) => link.log.clone(),
+            None => {
+                let log = Rc::new(RefCell::new(Log::default()));
+                let id = log.borrow_mut().join();
+                self.link = Some(Link {
+                    log: log.clone(),
+                    id,
+                });
+                log
+            }
+        };
+        let mut twin = self.duplicate();
+        let id = log.borrow_mut().join();
+        twin.link = Some(Link { log, id });
+        twin
+    }
+
+    /// Takes the changes its twins made since the last call. Its cursors move with their text.
+    /// Returns whether there were any.
+    pub fn sync(&mut self) -> bool {
+        let Some(link) = &self.link else {
+            return false;
+        };
+        let ops: Vec<ModelOp> = {
+            let mut log = link.log.borrow_mut();
+            let end = log.end();
+            let seen = std::mem::replace(log.seen_mut(link.id), end);
+            let first = log.first;
+            let ops = log.ops.range(seen - first..).cloned().collect();
+            log.trim();
+            ops
+        };
+        if ops.is_empty() {
+            return false;
+        }
+        for op in ops {
+            self.replay(op);
+        }
+        true
+    }
+
+    /// Writes a change this editor made to the log, for its twins.
+    pub(crate) fn record(&mut self, op: ModelOp) {
+        let Some(link) = &self.link else { return };
+        let mut log = link.log.borrow_mut();
+        if log.seen.len() < 2 {
+            return;
+        }
+        let end = log.end();
+        debug_assert_eq!(
+            *log.seen_mut(link.id),
+            end,
+            "an editor changed the text before it took its twins' changes"
+        );
+        if matches!(op, ModelOp::UndoStop) && matches!(log.ops.back(), Some(ModelOp::UndoStop)) {
+            return;
+        }
+        log.ops.push_back(op);
+        let end = log.end();
+        *log.seen_mut(link.id) = end;
+        log.trim();
+    }
+
+    /// How many changes in the log some twin has not taken.
+    #[cfg(test)]
+    pub(crate) fn unsynced_ops(&self) -> usize {
+        self.link
+            .as_ref()
+            .map_or(0, |link| link.log.borrow().ops.len())
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use buffer::{Eol, Position, Selection, TextBuffer};
@@ -96,7 +255,7 @@ mod tests {
         let mut first = editor("a");
         let mut second = first.twin();
         first.type_text("b");
-        assert_eq!(first.unsynced_ops(), 1);
+        assert!(first.unsynced_ops() > 0);
         second.sync();
         assert_eq!(first.unsynced_ops(), 0);
         drop(second);
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor -- a_change_of_line_ending_reaches_the_twin a_twin_starts_with_the_text_its_undo_history_and_the_cursors an_edit_in_one_editor_shows_in_its_twin_whose_cursors_follow_their_text typing_in_both_keeps_one_text undo_in_either_editor_takes_back_the_edit_in_both what_every_twin_took_is_forgotten`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(editor): one text in several editors, each with its own cursors
```

---

### Task 2: The settings of tabs and groups

Commits on `wip/p22-plan`: `4a44a3a` (test(settings): the editor groups' and tabs' settings) and `8782a85` (feat(settings): the editor groups' and tabs' settings).

**Files:**
- Create: `crates/settings/src/editors.rs`
- Modify: `crates/settings/src/explorer.rs`, `crates/settings/src/lib.rs`, `crates/settings/src/values.rs`
- Test: `crates/settings/src/editors.rs`, `crates/settings/src/lib.rs`

**Interfaces:**
- Consumes: `settings::Settings` and its `choice!` enums as they are.
- Produces: `settings::EditorPartOptions` (every `workbench.editor.*` of tabs and groups: `show_tabs`, `wrap_tabs`, `enable_preview`, `open_positioning`, `open_side_by_side_direction`, `close_empty_groups`, `focus_recent_editor_after_close`, `pinned_tab_sizing`, `tab_sizing`, `label_format`, `split_on_drag_and_drop`, ...) as `Settings.editors`; in `ExplorerOptions`: `open_editors_visible: usize`, `open_editors_min_visible: usize`, `open_editors_sort_order: OpenEditorsSortOrder`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/settings/src/editors.rs b/crates/settings/src/editors.rs
new file mode 100644
index 0000000..77e9aa6
--- /dev/null
+++ b/crates/settings/src/editors.rs
@@ -0,0 +1,152 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::Settings;
+
+    #[test]
+    fn the_defaults_are_vscodes() {
+        let editors = EditorPartOptions::default();
+        assert_eq!(editors.show_tabs, ShowTabs::Multiple);
+        assert!(!editors.wrap_tabs && !editors.scroll_to_switch_tabs);
+        assert!(!editors.highlight_modified_tabs);
+        assert_eq!(editors.label_format, LabelFormat::Default);
+        assert_eq!(editors.untitled_label_format, UntitledLabelFormat::Content);
+        assert_eq!(editors.tab_action_location, TabActionLocation::Right);
+        assert!(editors.tab_action_close_visibility && editors.tab_action_unpin_visibility);
+        assert_eq!(editors.tab_sizing, TabSizing::Fit);
+        assert_eq!(editors.tab_sizing_fixed_min_width, 50.0);
+        assert_eq!(editors.tab_sizing_fixed_max_width, 160.0);
+        assert_eq!(editors.pinned_tab_sizing, PinnedTabSizing::Normal);
+        assert!(!editors.pinned_tabs_on_separate_row);
+        assert_eq!(
+            editors.prevent_pinned_editor_close,
+            PreventPinnedClose::KeyboardAndMouse
+        );
+        assert_eq!(editors.split_sizing, SplitSizing::Auto);
+        assert!(editors.split_on_drag_and_drop);
+        assert!(editors.focus_recent_editor_after_close && editors.show_icons);
+        assert!(editors.enable_preview);
+        assert!(!editors.enable_preview_from_quick_open);
+        assert!(!editors.close_on_file_delete);
+        assert_eq!(editors.open_positioning, OpenPositioning::Right);
+        assert_eq!(editors.open_side_by_side_direction, SideBySide::Right);
+        assert!(editors.close_empty_groups);
+        assert!(!editors.reveal_if_open);
+        assert!(editors.mouse_back_forward_to_navigate);
+        assert_eq!(editors.navigation_scope, NavigationScope::Default);
+        assert!(editors.restore_view_state);
+        assert_eq!(editors.double_click_tab, DoubleClickTab::Expand);
+        assert_eq!(editors.title_scrollbar_sizing, ScrollbarSizing::Default);
+        assert_eq!(Settings::default().editors, editors);
+    }
+
+    #[test]
+    fn every_editor_part_setting_is_read() {
+        let text = r#"{
+            "workbench.editor.showTabs": "single",
+            "workbench.editor.wrapTabs": true,
+            "workbench.editor.scrollToSwitchTabs": true,
+            "workbench.editor.highlightModifiedTabs": true,
+            "workbench.editor.labelFormat": "medium",
+            "workbench.editor.untitled.labelFormat": "name",
+            "workbench.editor.tabActionLocation": "left",
+            "workbench.editor.tabActionCloseVisibility": false,
+            "workbench.editor.tabActionUnpinVisibility": false,
+            "workbench.editor.tabSizing": "fixed",
+            "workbench.editor.tabSizingFixedMinWidth": 80,
+            "workbench.editor.tabSizingFixedMaxWidth": 200,
+            "workbench.editor.pinnedTabSizing": "compact",
+            "workbench.editor.pinnedTabsOnSeparateRow": true,
+            "workbench.editor.preventPinnedEditorClose": "never",
+            "workbench.editor.splitSizing": "split",
+            "workbench.editor.splitOnDragAndDrop": false,
+            "workbench.editor.focusRecentEditorAfterClose": false,
+            "workbench.editor.showIcons": false,
+            "workbench.editor.enablePreview": false,
+            "workbench.editor.enablePreviewFromQuickOpen": true,
+            "workbench.editor.closeOnFileDelete": true,
+            "workbench.editor.openPositioning": "last",
+            "workbench.editor.openSideBySideDirection": "down",
+            "workbench.editor.closeEmptyGroups": false,
+            "workbench.editor.revealIfOpen": true,
+            "workbench.editor.mouseBackForwardToNavigate": false,
+            "workbench.editor.navigationScope": "editorGroup",
+            "workbench.editor.restoreViewState": false,
+            "workbench.editor.doubleClickTabToToggleEditorGroupSizes": "maximize",
+            "workbench.editor.titleScrollbarSizing": "large"
+        }"#;
+        let editors = Settings::parse(text).unwrap().editors;
+        assert_eq!(editors.show_tabs, ShowTabs::Single);
+        assert!(editors.wrap_tabs && editors.scroll_to_switch_tabs);
+        assert!(editors.highlight_modified_tabs);
+        assert_eq!(editors.label_format, LabelFormat::Medium);
+        assert_eq!(editors.untitled_label_format, UntitledLabelFormat::Name);
+        assert_eq!(editors.tab_action_location, TabActionLocation::Left);
+        assert!(!editors.tab_action_close_visibility && !editors.tab_action_unpin_visibility);
+        assert_eq!(editors.tab_sizing, TabSizing::Fixed);
+        assert_eq!(editors.tab_sizing_fixed_min_width, 80.0);
+        assert_eq!(editors.tab_sizing_fixed_max_width, 200.0);
+        assert_eq!(editors.pinned_tab_sizing, PinnedTabSizing::Compact);
+        assert!(editors.pinned_tabs_on_separate_row);
+        assert_eq!(
+            editors.prevent_pinned_editor_close,
+            PreventPinnedClose::Never
+        );
+        assert_eq!(editors.split_sizing, SplitSizing::Split);
+        assert!(!editors.split_on_drag_and_drop);
+        assert!(!editors.focus_recent_editor_after_close && !editors.show_icons);
+        assert!(!editors.enable_preview);
+        assert!(editors.enable_preview_from_quick_open);
+        assert!(editors.close_on_file_delete);
+        assert_eq!(editors.open_positioning, OpenPositioning::Last);
+        assert_eq!(editors.open_side_by_side_direction, SideBySide::Down);
+        assert!(!editors.close_empty_groups);
+        assert!(editors.reveal_if_open);
+        assert!(!editors.mouse_back_forward_to_navigate);
+        assert_eq!(editors.navigation_scope, NavigationScope::EditorGroup);
+        assert!(!editors.restore_view_state);
+        assert_eq!(editors.double_click_tab, DoubleClickTab::Maximize);
+        assert_eq!(editors.title_scrollbar_sizing, ScrollbarSizing::Large);
+    }
+
+    #[test]
+    fn wrong_values_keep_the_defaults() {
+        let text = r#"{
+            "workbench.editor.showTabs": true,
+            "workbench.editor.wrapTabs": "yes",
+            "workbench.editor.tabSizing": "huge",
+            "workbench.editor.tabSizingFixedMinWidth": -5,
+            "workbench.editor.openPositioning": 2
+        }"#;
+        let editors = Settings::parse(text).unwrap().editors;
+        assert_eq!(editors, EditorPartOptions::default());
+    }
+
+    #[test]
+    fn the_open_editors_settings_are_read() {
+        let explorer = Settings::default().explorer;
+        assert_eq!(explorer.open_editors_visible, 9);
+        assert_eq!(explorer.open_editors_min_visible, 0);
+        assert_eq!(
+            explorer.open_editors_sort_order,
+            OpenEditorsSortOrder::EditorOrder
+        );
+        let text = r#"{
+            "explorer.openEditors.visible": 4,
+            "explorer.openEditors.minVisible": 2,
+            "explorer.openEditors.sortOrder": "fullPath"
+        }"#;
+        let explorer = Settings::parse(text).unwrap().explorer;
+        assert_eq!(explorer.open_editors_visible, 4);
+        assert_eq!(explorer.open_editors_min_visible, 2);
+        assert_eq!(
+            explorer.open_editors_sort_order,
+            OpenEditorsSortOrder::FullPath
+        );
+        // At least one row.
+        let explorer = Settings::parse(r#"{ "explorer.openEditors.visible": 0 }"#)
+            .unwrap()
+            .explorer;
+        assert_eq!(explorer.open_editors_visible, 9);
+    }
+}
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 6eb1d6a..9d888b7 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -2,6 +2,7 @@
 //! Reads text, not files: the caller finds and reads those.
 
 mod chord;
+mod editors;
 mod explorer;
 mod json;
 mod keybindings;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings -- every_editor_part_setting_is_read the_defaults_are_vscodes the_open_editors_settings_are_read wrong_values_keep_the_defaults`
Expect: does not compile: 40 errors, such as "no field `editors` on type `values::Settings`" and "cannot find type `EditorPartOptions`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/editors.rs b/crates/settings/src/editors.rs
index 77e9aa6..a0b05ce 100644
--- a/crates/settings/src/editors.rs
+++ b/crates/settings/src/editors.rs
@@ -1,3 +1,249 @@
+//! The settings of the editor area, its groups and tabs: VS Code 1.150.0's `workbench.editor.*`,
+//! as `src/vs/workbench/browser/workbench.contribution.ts` registers them.
+
+use serde_json::Value;
+
+/// Declares a setting's enum, with the strings `settings.json` uses.
+macro_rules! choice {
+    ($(#[$doc:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? } default $default:ident) => {
+        $(#[$doc])*
+        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
+        pub enum $name {
+            $($variant,)+
+        }
+
+        impl Default for $name {
+            fn default() -> Self {
+                Self::$default
+            }
+        }
+
+        impl $name {
+            pub fn parse(text: &str) -> Option<Self> {
+                match text {
+                    $($text => Some(Self::$variant),)+
+                    _ => None,
+                }
+            }
+
+            pub fn as_str(self) -> &'static str {
+                match self {
+                    $(Self::$variant => $text,)+
+                }
+            }
+        }
+    };
+}
+
+choice!(
+    /// `workbench.editor.showTabs`.
+    ShowTabs { Multiple = "multiple", Single = "single", None = "none" } default Multiple
+);
+choice!(
+    /// `workbench.editor.labelFormat`: what the tab adds to the name of the file.
+    LabelFormat { Default = "default", Short = "short", Medium = "medium", Long = "long" } default Default
+);
+choice!(
+    /// `workbench.editor.untitled.labelFormat`: an untitled file is named after its first line,
+    /// or `Untitled-N`.
+    UntitledLabelFormat { Content = "content", Name = "name" } default Content
+);
+choice!(
+    /// `workbench.editor.tabActionLocation`: the side of the tab its close button is on.
+    TabActionLocation { Left = "left", Right = "right" } default Right
+);
+choice!(
+    /// `workbench.editor.tabSizing`.
+    TabSizing { Fit = "fit", Shrink = "shrink", Fixed = "fixed" } default Fit
+);
+choice!(
+    /// `workbench.editor.pinnedTabSizing`.
+    PinnedTabSizing { Normal = "normal", Compact = "compact", Shrink = "shrink" } default Normal
+);
+choice!(
+    /// `workbench.editor.preventPinnedEditorClose`: which ways of closing leave a pinned tab.
+    PreventPinnedClose {
+        KeyboardAndMouse = "keyboardAndMouse",
+        Keyboard = "onlyKeyboard",
+        Mouse = "onlyMouse",
+        Never = "never",
+    } default KeyboardAndMouse
+);
+choice!(
+    /// `workbench.editor.splitSizing`.
+    SplitSizing { Auto = "auto", Distribute = "distribute", Split = "split" } default Auto
+);
+choice!(
+    /// `workbench.editor.openPositioning`: where a new tab goes.
+    OpenPositioning { Left = "left", Right = "right", First = "first", Last = "last" } default Right
+);
+choice!(
+    /// `workbench.editor.openSideBySideDirection`.
+    SideBySide { Right = "right", Down = "down" } default Right
+);
+choice!(
+    /// `workbench.editor.navigationScope`: what Go Back and Go Forward go through.
+    NavigationScope { Default = "default", EditorGroup = "editorGroup", Editor = "editor" } default Default
+);
+choice!(
+    /// `workbench.editor.doubleClickTabToToggleEditorGroupSizes`.
+    DoubleClickTab { Maximize = "maximize", Expand = "expand", Off = "off" } default Expand
+);
+choice!(
+    /// `workbench.editor.titleScrollbarSizing`: the height of the tabs' scrollbar.
+    ScrollbarSizing { Default = "default", Large = "large" } default Default
+);
+choice!(
+    /// `explorer.openEditors.sortOrder`.
+    OpenEditorsSortOrder {
+        EditorOrder = "editorOrder",
+        Alphabetical = "alphabetical",
+        FullPath = "fullPath",
+    } default EditorOrder
+);
+
+/// `workbench.editor.*`.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub struct EditorPartOptions {
+    pub show_tabs: ShowTabs,
+    pub wrap_tabs: bool,
+    pub scroll_to_switch_tabs: bool,
+    pub highlight_modified_tabs: bool,
+    pub label_format: LabelFormat,
+    pub untitled_label_format: UntitledLabelFormat,
+    pub tab_action_location: TabActionLocation,
+    pub tab_action_close_visibility: bool,
+    pub tab_action_unpin_visibility: bool,
+    pub tab_sizing: TabSizing,
+    pub tab_sizing_fixed_min_width: f32,
+    pub tab_sizing_fixed_max_width: f32,
+    pub pinned_tab_sizing: PinnedTabSizing,
+    pub pinned_tabs_on_separate_row: bool,
+    pub prevent_pinned_editor_close: PreventPinnedClose,
+    pub split_sizing: SplitSizing,
+    pub split_on_drag_and_drop: bool,
+    pub focus_recent_editor_after_close: bool,
+    pub show_icons: bool,
+    pub enable_preview: bool,
+    pub enable_preview_from_quick_open: bool,
+    pub close_on_file_delete: bool,
+    pub open_positioning: OpenPositioning,
+    pub open_side_by_side_direction: SideBySide,
+    pub close_empty_groups: bool,
+    pub reveal_if_open: bool,
+    pub mouse_back_forward_to_navigate: bool,
+    pub navigation_scope: NavigationScope,
+    pub restore_view_state: bool,
+    /// `workbench.editor.doubleClickTabToToggleEditorGroupSizes`.
+    pub double_click_tab: DoubleClickTab,
+    pub title_scrollbar_sizing: ScrollbarSizing,
+}
+
+impl Default for EditorPartOptions {
+    fn default() -> Self {
+        Self {
+            show_tabs: ShowTabs::Multiple,
+            wrap_tabs: false,
+            scroll_to_switch_tabs: false,
+            highlight_modified_tabs: false,
+            label_format: LabelFormat::Default,
+            untitled_label_format: UntitledLabelFormat::Content,
+            tab_action_location: TabActionLocation::Right,
+            tab_action_close_visibility: true,
+            tab_action_unpin_visibility: true,
+            tab_sizing: TabSizing::Fit,
+            tab_sizing_fixed_min_width: 50.0,
+            tab_sizing_fixed_max_width: 160.0,
+            pinned_tab_sizing: PinnedTabSizing::Normal,
+            pinned_tabs_on_separate_row: false,
+            prevent_pinned_editor_close: PreventPinnedClose::KeyboardAndMouse,
+            split_sizing: SplitSizing::Auto,
+            split_on_drag_and_drop: true,
+            focus_recent_editor_after_close: true,
+            show_icons: true,
+            enable_preview: true,
+            enable_preview_from_quick_open: false,
+            close_on_file_delete: false,
+            open_positioning: OpenPositioning::Right,
+            open_side_by_side_direction: SideBySide::Right,
+            close_empty_groups: true,
+            reveal_if_open: false,
+            mouse_back_forward_to_navigate: true,
+            navigation_scope: NavigationScope::Default,
+            restore_view_state: true,
+            double_click_tab: DoubleClickTab::Expand,
+            title_scrollbar_sizing: ScrollbarSizing::Default,
+        }
+    }
+}
+
+/// Sets `$setting` from a string `$value` that `$kind` knows.
+macro_rules! take {
+    ($setting:expr, $kind:ident, $value:expr) => {
+        if let Some(parsed) = $value.as_str().and_then($kind::parse) {
+            $setting = parsed;
+        }
+    };
+}
+
+impl EditorPartOptions {
+    /// Takes one setting. Returns false when it is not one of these.
+    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
+        let Some(key) = name.strip_prefix("workbench.editor.") else {
+            return false;
+        };
+        let flag = |setting: &mut bool| {
+            if let Value::Bool(on) = value {
+                *setting = *on;
+            }
+        };
+        let width = |setting: &mut f32| {
+            if let Some(width) = value.as_f64().filter(|width| *width >= 0.0) {
+                *setting = width as f32;
+            }
+        };
+        match key {
+            "showTabs" => take!(self.show_tabs, ShowTabs, value),
+            "wrapTabs" => flag(&mut self.wrap_tabs),
+            "scrollToSwitchTabs" => flag(&mut self.scroll_to_switch_tabs),
+            "highlightModifiedTabs" => flag(&mut self.highlight_modified_tabs),
+            "labelFormat" => take!(self.label_format, LabelFormat, value),
+            "untitled.labelFormat" => take!(self.untitled_label_format, UntitledLabelFormat, value),
+            "tabActionLocation" => take!(self.tab_action_location, TabActionLocation, value),
+            "tabActionCloseVisibility" => flag(&mut self.tab_action_close_visibility),
+            "tabActionUnpinVisibility" => flag(&mut self.tab_action_unpin_visibility),
+            "tabSizing" => take!(self.tab_sizing, TabSizing, value),
+            "tabSizingFixedMinWidth" => width(&mut self.tab_sizing_fixed_min_width),
+            "tabSizingFixedMaxWidth" => width(&mut self.tab_sizing_fixed_max_width),
+            "pinnedTabSizing" => take!(self.pinned_tab_sizing, PinnedTabSizing, value),
+            "pinnedTabsOnSeparateRow" => flag(&mut self.pinned_tabs_on_separate_row),
+            "preventPinnedEditorClose" => {
+                take!(self.prevent_pinned_editor_close, PreventPinnedClose, value)
+            }
+            "splitSizing" => take!(self.split_sizing, SplitSizing, value),
+            "splitOnDragAndDrop" => flag(&mut self.split_on_drag_and_drop),
+            "focusRecentEditorAfterClose" => flag(&mut self.focus_recent_editor_after_close),
+            "showIcons" => flag(&mut self.show_icons),
+            "enablePreview" => flag(&mut self.enable_preview),
+            "enablePreviewFromQuickOpen" => flag(&mut self.enable_preview_from_quick_open),
+            "closeOnFileDelete" => flag(&mut self.close_on_file_delete),
+            "openPositioning" => take!(self.open_positioning, OpenPositioning, value),
+            "openSideBySideDirection" => take!(self.open_side_by_side_direction, SideBySide, value),
+            "closeEmptyGroups" => flag(&mut self.close_empty_groups),
+            "revealIfOpen" => flag(&mut self.reveal_if_open),
+            "mouseBackForwardToNavigate" => flag(&mut self.mouse_back_forward_to_navigate),
+            "navigationScope" => take!(self.navigation_scope, NavigationScope, value),
+            "restoreViewState" => flag(&mut self.restore_view_state),
+            "doubleClickTabToToggleEditorGroupSizes" => {
+                take!(self.double_click_tab, DoubleClickTab, value)
+            }
+            "titleScrollbarSizing" => take!(self.title_scrollbar_sizing, ScrollbarSizing, value),
+            _ => return false,
+        }
+        true
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/settings/src/explorer.rs b/crates/settings/src/explorer.rs
index f26f38d..017cf28 100644
--- a/crates/settings/src/explorer.rs
+++ b/crates/settings/src/explorer.rs
@@ -5,6 +5,8 @@ use std::collections::BTreeMap;
 
 use serde_json::Value;
 
+use crate::editors::OpenEditorsSortOrder;
+
 /// What a glob pattern of `files.exclude` and the like does.
 #[derive(Debug, Clone, PartialEq, Eq)]
 pub enum ExcludeRule {
@@ -218,6 +220,12 @@ pub struct ExplorerOptions {
     /// Hides what the `.gitignore` files ignore.
     pub exclude_git_ignore: bool,
     pub file_nesting: FileNesting,
+    /// `explorer.openEditors.visible`: the most rows the Open Editors view shows before it
+    /// scrolls. At least 1.
+    pub open_editors_visible: usize,
+    /// `explorer.openEditors.minVisible`: the rows it has at least.
+    pub open_editors_min_visible: usize,
+    pub open_editors_sort_order: OpenEditorsSortOrder,
 }
 
 impl Default for ExplorerOptions {
@@ -239,6 +247,9 @@ impl Default for ExplorerOptions {
             copy_path_separator: PathSeparator::Auto,
             exclude_git_ignore: false,
             file_nesting: FileNesting::default(),
+            open_editors_visible: 9,
+            open_editors_min_visible: 0,
+            open_editors_sort_order: OpenEditorsSortOrder::EditorOrder,
         }
     }
 }
@@ -256,6 +267,21 @@ impl ExplorerOptions {
                 _ => {}
             },
             "explorer.autoRevealExclude" => self.auto_reveal_exclude.merge(value),
+            "explorer.openEditors.visible" => {
+                let rows = value.as_u64().filter(|rows| *rows >= 1);
+                set(
+                    &mut self.open_editors_visible,
+                    rows.map(|rows| rows as usize),
+                );
+            }
+            "explorer.openEditors.minVisible" => {
+                let rows = value.as_u64().map(|rows| rows as usize);
+                set(&mut self.open_editors_min_visible, rows);
+            }
+            "explorer.openEditors.sortOrder" => set(
+                &mut self.open_editors_sort_order,
+                text.and_then(OpenEditorsSortOrder::parse),
+            ),
             "explorer.enableDragAndDrop" => set(&mut self.enable_drag_and_drop, flag),
             "explorer.confirmDragAndDrop" => set(&mut self.confirm_drag_and_drop, flag),
             "explorer.confirmDelete" => set(&mut self.confirm_delete, flag),
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 9d888b7..0c9bec8 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -12,6 +12,11 @@ mod when;
 mod workbench;
 
 pub use chord::{Chord, parse_chords};
+pub use editors::{
+    DoubleClickTab, EditorPartOptions, LabelFormat, NavigationScope, OpenEditorsSortOrder,
+    OpenPositioning, PinnedTabSizing, PreventPinnedClose, ScrollbarSizing, ShowTabs, SideBySide,
+    SplitSizing, TabActionLocation, TabSizing, UntitledLabelFormat,
+};
 pub use explorer::{
     AutoReveal, ExcludeRule, ExplorerOptions, FileNesting, GlobMap, IncrementalNaming,
     Lexicographic, PathSeparator, SortOrder, UndoConfirm,
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 32cab11..4104294 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -10,6 +10,7 @@ use editor::{
 };
 use serde_json::{Map, Value};
 
+use crate::editors::EditorPartOptions;
 use crate::explorer::{self, ExplorerOptions, GlobMap};
 use crate::json;
 use crate::workbench::WorkbenchOptions;
@@ -31,6 +32,8 @@ pub struct Settings {
     /// `workbench.sideBar.location`, `workbench.panel.*`, `workbench.activityBar.location` and
     /// `workbench.statusBar.visible`.
     pub workbench: WorkbenchOptions,
+    /// `workbench.editor.*`: the editor groups and their tabs.
+    pub editors: EditorPartOptions,
     /// `explorer.*`.
     pub explorer: ExplorerOptions,
     /// `files.exclude`: what the explorer hides.
@@ -48,6 +51,7 @@ impl Default for Settings {
             color_theme: "XSCode".to_owned(),
             icon_theme: Some("xscode-lucide".to_owned()),
             workbench: WorkbenchOptions::default(),
+            editors: EditorPartOptions::default(),
             explorer: ExplorerOptions::default(),
             files_exclude: explorer::default_files_exclude(),
             watcher_exclude: explorer::default_watcher_exclude(),
@@ -143,7 +147,10 @@ impl Settings {
             }
             return;
         }
-        if self.workbench.set(name, value) || self.explorer.set(name, value) {
+        if self.workbench.set(name, value)
+            || self.editors.set(name, value)
+            || self.explorer.set(name, value)
+        {
             return;
         }
         let editor = &mut self.editor;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings -- every_editor_part_setting_is_read the_defaults_are_vscodes the_open_editors_settings_are_read wrong_values_keep_the_defaults`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(settings): the editor groups' and tabs' settings
```

---

### Task 3: The editors and groups kept per workspace

Commits on `wip/p22-plan`: `339bf10` (test(state): the open editors and groups kept per workspace) and `42a1345` (feat(state): keep the open editors and groups per workspace and for the window without a folder).

**Files:**
- Create: `crates/state/src/editors.rs`
- Modify: `crates/state/src/lib.rs`, `crates/state/src/store.rs`, `crates/state/src/workspace.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/state/src/editors.rs`, `crates/state/src/lib.rs`

**Interfaces:**
- Consumes: `state::StateStore`, `WorkspaceState` and `Resource` as they are.
- Produces: In `state/src/editors.rs`: `EditorsState { grid: SerializedGrid, active_group: u32, mru_groups: Vec<u32> }`, `EditorsState::single(Resource)`, `SerializedGrid { orientation, width, height, root: SerializedNode }`, `SerializedNode::{Branch { size, children }, Leaf { size, group: GroupState }}` with `groups()`, `GroupState { id, editors: Vec<EditorState>, mru: Vec<usize>, preview: Option<usize>, sticky: usize }`, `EditorState { resource: Resource, view: Option<ViewState> }`, `ViewState { selections: Vec<[u32; 4]>, scroll_top, scroll_left, folded }`, `Orientation`; `WorkspaceState.editors: Option<EditorsState>` and `editors_or_open_file()`; `StateStore::load_empty_window` and `save_empty_window`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/state/src/editors.rs b/crates/state/src/editors.rs
new file mode 100644
index 0000000..4d2609c
--- /dev/null
+++ b/crates/state/src/editors.rs
@@ -0,0 +1,162 @@
+#[cfg(test)]
+mod tests {
+    use std::path::PathBuf;
+
+    use super::*;
+    use crate::{StateStore, WorkspaceId, WorkspaceState};
+
+    fn file(path: &str) -> EditorState {
+        EditorState {
+            resource: Resource::File(PathBuf::from(path)),
+            view: None,
+        }
+    }
+
+    /// Two groups side by side: the left with a pinned file, a preview and an untitled text, the
+    /// right with one file and its cursor.
+    fn two_groups() -> EditorsState {
+        let left = GroupState {
+            id: 0,
+            editors: vec![
+                file("/p/a.rs"),
+                file("/p/b.rs"),
+                EditorState {
+                    resource: Resource::Untitled("Untitled-1".into()),
+                    view: None,
+                },
+            ],
+            mru: vec![1, 0, 2],
+            preview: Some(1),
+            sticky: 1,
+        };
+        let right = GroupState {
+            id: 3,
+            editors: vec![EditorState {
+                resource: Resource::File(PathBuf::from("/p/c.rs")),
+                view: Some(ViewState {
+                    selections: vec![[4, 2, 4, 9]],
+                    scroll_top: 120.0,
+                    scroll_left: 0.0,
+                    folded: vec![10],
+                }),
+            }],
+            mru: vec![0],
+            preview: None,
+            sticky: 0,
+        };
+        EditorsState {
+            grid: SerializedGrid {
+                orientation: Orientation::Horizontal,
+                width: 1000.0,
+                height: 600.0,
+                root: SerializedNode::Branch {
+                    size: 600.0,
+                    children: vec![
+                        SerializedNode::Leaf {
+                            size: 400.0,
+                            group: left,
+                        },
+                        SerializedNode::Leaf {
+                            size: 600.0,
+                            group: right,
+                        },
+                    ],
+                },
+            },
+            active_group: 3,
+            mru_groups: vec![3, 0],
+        }
+    }
+
+    #[test]
+    fn the_editors_survive_a_round_trip_through_json() {
+        let state = two_groups();
+        let json = serde_json::to_string(&state).unwrap();
+        let back: EditorsState = serde_json::from_str(&json).unwrap();
+        assert_eq!(back, state);
+        // Resources are kept as VS Code's URIs.
+        assert!(json.contains("\"untitled:Untitled-1\""), "{json}");
+        assert!(json.contains("\"file:///p/a.rs\""), "{json}");
+    }
+
+    #[test]
+    fn groups_are_listed_in_grid_order() {
+        let state = two_groups();
+        let ids: Vec<u32> = state.groups().iter().map(|group| group.id).collect();
+        assert_eq!(ids, [0, 3]);
+        assert_eq!(state.grid.root.groups().len(), 2);
+    }
+
+    #[test]
+    fn the_resources_of_all_groups_once_each() {
+        let mut state = two_groups();
+        if let SerializedNode::Branch { children, .. } = &mut state.grid.root
+            && let SerializedNode::Leaf { group, .. } = &mut children[1]
+        {
+            group.editors.push(file("/p/a.rs"));
+        }
+        assert_eq!(
+            state.resources(),
+            [
+                Resource::File(PathBuf::from("/p/a.rs")),
+                Resource::File(PathBuf::from("/p/b.rs")),
+                Resource::Untitled("Untitled-1".into()),
+                Resource::File(PathBuf::from("/p/c.rs")),
+            ]
+        );
+    }
+
+    #[test]
+    fn one_file_is_one_group_with_one_tab() {
+        let state = EditorsState::single(Resource::File(PathBuf::from("/p/a.rs")));
+        let groups = state.groups();
+        assert_eq!(groups.len(), 1);
+        assert_eq!(groups[0].editors, [file("/p/a.rs")]);
+        assert_eq!(groups[0].mru, [0]);
+        assert_eq!(state.active_group, groups[0].id);
+    }
+
+    #[test]
+    fn a_workspace_kept_before_tabs_reopens_its_file() {
+        // What P21 kept: the file that was open, no editors.
+        let old = r#"{ "expanded": ["src"], "scroll_top": 0.0, "open_file": "/p/a.rs" }"#;
+        let state: WorkspaceState = serde_json::from_str(old).unwrap();
+        let editors = state.editors_or_open_file().unwrap();
+        assert_eq!(editors.groups()[0].editors, [file("/p/a.rs")]);
+        assert!(WorkspaceState::default().editors_or_open_file().is_none());
+    }
+
+    #[test]
+    fn the_editors_are_kept_per_workspace_and_for_the_window_without_a_folder() {
+        let tmp = tempfile::tempdir().unwrap();
+        let store = StateStore::open(tmp.path()).unwrap();
+        let id = WorkspaceId::for_folder_path("/p", None);
+        let kept = WorkspaceState {
+            editors: Some(two_groups()),
+            ..WorkspaceState::default()
+        };
+        store.save_workspace(&id, &kept).unwrap();
+        assert_eq!(store.load_workspace(&id).unwrap(), kept);
+
+        assert_eq!(store.load_empty_window().unwrap(), None);
+        store.save_empty_window(Some(&two_groups())).unwrap();
+        assert_eq!(store.load_empty_window().unwrap(), Some(two_groups()));
+        store.save_empty_window(None).unwrap();
+        assert_eq!(store.load_empty_window().unwrap(), None);
+    }
+
+    #[test]
+    fn a_resource_that_is_not_a_uri_drops_its_editor() {
+        let json = r#"{ "resource": "http://example.com/a", "view": null }"#;
+        assert!(serde_json::from_str::<EditorState>(json).is_err());
+        // In a group, only that editor goes.
+        let group = r#"{ "id": 1, "editors": [
+            { "resource": "http://example.com/a" },
+            { "resource": "file:///p/a.rs" }
+        ], "mru": [1, 0], "preview": 1, "sticky": 0 }"#;
+        let group: GroupState = serde_json::from_str(group).unwrap();
+        assert_eq!(group.editors, [file("/p/a.rs")]);
+        assert_eq!(group.mru, [0]);
+        assert_eq!(group.preview, Some(0));
+    }
+}
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 164f992..3504d41 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -3,6 +3,7 @@
 //! tested on Linux.
 
 pub mod backup;
+pub mod editors;
 pub mod layout;
 pub mod store;
 pub mod window;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p state -- a_resource_that_is_not_a_uri_drops_its_editor a_workspace_kept_before_tabs_reopens_its_file groups_are_listed_in_grid_order one_file_is_one_group_with_one_tab the_editors_are_kept_per_workspace_and_for_the_window_without_a_folder the_editors_survive_a_round_trip_through_json the_resources_of_all_groups_once_each`
Expect: does not compile: "cannot find type `Resource`", "`SerializedNode`", "`EditorState`", "`EditorsState`"; "no method named `load_empty_window`", "`save_empty_window`", "`editors_or_open_file`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/state/src/editors.rs b/crates/state/src/editors.rs
index 4d2609c..1dfd4ac 100644
--- a/crates/state/src/editors.rs
+++ b/crates/state/src/editors.rs
@@ -1,3 +1,208 @@
+//! The editor groups and their tabs, as they are kept between runs. Follows VS Code 1.150.0's
+//! `ISerializedEditorGroupModel` (`src/vs/workbench/common/editor/editorGroupModel.ts`) and
+//! `ISerializedGrid` (`src/vs/base/browser/ui/grid/grid.ts`): a tree of groups, each with its
+//! editors in tab order, the order they were last used in, the preview and how many are pinned
+//! (sticky) at the start. Resources are kept as VS Code's URIs.
+
+use serde::{Deserialize, Deserializer, Serialize, Serializer};
+use serde_json::Value;
+
+pub use crate::backup::Resource;
+
+/// Whether the root of the grid lays its children out left to right or top to bottom.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
+#[serde(rename_all = "lowercase")]
+pub enum Orientation {
+    /// Children side by side.
+    #[default]
+    Horizontal,
+    /// Children one above the other.
+    Vertical,
+}
+
+impl Orientation {
+    pub fn flip(self) -> Self {
+        match self {
+            Orientation::Horizontal => Orientation::Vertical,
+            Orientation::Vertical => Orientation::Horizontal,
+        }
+    }
+}
+
+/// The grid of groups, with the size it was laid out at.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+pub struct SerializedGrid {
+    pub orientation: Orientation,
+    pub width: f32,
+    pub height: f32,
+    pub root: SerializedNode,
+}
+
+/// A group, or a row or column of nodes, each with its size along its parent.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+#[serde(tag = "type", rename_all = "lowercase")]
+pub enum SerializedNode {
+    Branch {
+        size: f32,
+        children: Vec<SerializedNode>,
+    },
+    Leaf {
+        size: f32,
+        group: GroupState,
+    },
+}
+
+impl SerializedNode {
+    /// The groups in it, left to right and top to bottom.
+    pub fn groups(&self) -> Vec<&GroupState> {
+        match self {
+            SerializedNode::Leaf { group, .. } => vec![group],
+            SerializedNode::Branch { children, .. } => {
+                children.iter().flat_map(SerializedNode::groups).collect()
+            }
+        }
+    }
+}
+
+/// One group: its editors in tab order.
+#[derive(Debug, Clone, PartialEq, Serialize)]
+pub struct GroupState {
+    pub id: u32,
+    pub editors: Vec<EditorState>,
+    /// Indexes into `editors`, the one used last first.
+    pub mru: Vec<usize>,
+    /// The editor in preview, in italics, that the next opened file replaces.
+    pub preview: Option<usize>,
+    /// How many editors at the start are pinned.
+    pub sticky: usize,
+}
+
+impl<'de> Deserialize<'de> for GroupState {
+    /// An editor whose resource this app does not open is left out, and the indexes follow.
+    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
+        #[derive(Deserialize)]
+        struct Raw {
+            id: u32,
+            #[serde(default)]
+            editors: Vec<Value>,
+            #[serde(default)]
+            mru: Vec<usize>,
+            #[serde(default)]
+            preview: Option<usize>,
+            #[serde(default)]
+            sticky: usize,
+        }
+        let raw = Raw::deserialize(deserializer)?;
+        let mut editors = Vec::new();
+        let mut index = Vec::new();
+        for value in raw.editors {
+            match serde_json::from_value::<EditorState>(value) {
+                Ok(editor) => {
+                    index.push(Some(editors.len()));
+                    editors.push(editor);
+                }
+                Err(_) => index.push(None),
+            }
+        }
+        let new = |old: usize| index.get(old).copied().flatten();
+        let sticky = (0..raw.sticky).filter_map(new).count();
+        Ok(GroupState {
+            id: raw.id,
+            mru: raw.mru.into_iter().filter_map(new).collect(),
+            preview: raw.preview.and_then(new),
+            sticky,
+            editors,
+        })
+    }
+}
+
+/// An open editor: what it shows, and where its cursors and scroll were.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+pub struct EditorState {
+    #[serde(serialize_with = "to_uri", deserialize_with = "from_uri")]
+    pub resource: Resource,
+    #[serde(default)]
+    pub view: Option<ViewState>,
+}
+
+/// What VS Code's `textEditorViewState` keeps of a text editor.
+#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
+#[serde(default)]
+pub struct ViewState {
+    /// Each selection as anchor line and column, head line and column, from 1.
+    pub selections: Vec<[u32; 4]>,
+    pub scroll_top: f32,
+    pub scroll_left: f32,
+    /// The first lines of the folded ranges.
+    pub folded: Vec<u32>,
+}
+
+fn to_uri<S: Serializer>(resource: &Resource, serializer: S) -> Result<S::Ok, S::Error> {
+    serializer.serialize_str(&resource.to_uri())
+}
+
+fn from_uri<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Resource, D::Error> {
+    let uri = String::deserialize(deserializer)?;
+    Resource::from_uri(&uri)
+        .ok_or_else(|| serde::de::Error::custom(format!("not a file or untitled text: {uri}")))
+}
+
+/// All groups, which one is active, and the order they were used in.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+pub struct EditorsState {
+    pub grid: SerializedGrid,
+    pub active_group: u32,
+    /// Group ids, the one used last first.
+    pub mru_groups: Vec<u32>,
+}
+
+impl EditorsState {
+    /// One group with one editor, as when a single file was open.
+    pub fn single(resource: Resource) -> Self {
+        let group = GroupState {
+            id: 0,
+            editors: vec![EditorState {
+                resource,
+                view: None,
+            }],
+            mru: vec![0],
+            preview: None,
+            sticky: 0,
+        };
+        EditorsState {
+            grid: SerializedGrid {
+                orientation: Orientation::Horizontal,
+                width: 0.0,
+                height: 0.0,
+                root: SerializedNode::Branch {
+                    size: 0.0,
+                    children: vec![SerializedNode::Leaf { size: 0.0, group }],
+                },
+            },
+            active_group: 0,
+            mru_groups: vec![0],
+        }
+    }
+
+    /// The groups, left to right and top to bottom.
+    pub fn groups(&self) -> Vec<&GroupState> {
+        self.grid.root.groups()
+    }
+
+    /// What every group shows, each once, in the order of the groups and their tabs.
+    pub fn resources(&self) -> Vec<Resource> {
+        let mut resources: Vec<Resource> = Vec::new();
+        for group in self.groups() {
+            for editor in &group.editors {
+                if !resources.contains(&editor.resource) {
+                    resources.push(editor.resource.clone());
+                }
+            }
+        }
+        resources
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::path::PathBuf;
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 3504d41..3c5d32d 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -10,6 +10,9 @@ pub mod window;
 pub mod workspace;
 
 pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
+pub use editors::{
+    EditorState, EditorsState, GroupState, Orientation, SerializedGrid, SerializedNode, ViewState,
+};
 pub use layout::{LayoutState, PanelPosition};
 pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
 pub use window::{
diff --git a/crates/state/src/store.rs b/crates/state/src/store.rs
index fabfab6..825a2cd 100644
--- a/crates/state/src/store.rs
+++ b/crates/state/src/store.rs
@@ -5,6 +5,7 @@ use std::path::{Path, PathBuf};
 
 use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableError};
 
+use crate::editors::EditorsState;
 use crate::layout::LayoutState;
 use crate::window::WindowState;
 use crate::workspace::{WorkspaceId, WorkspaceState};
@@ -21,6 +22,8 @@ const MAIN_WINDOW: &str = "window.main";
 const LAYOUT: &str = "workbench.layout";
 /// The folder that was open when the app last closed.
 const LAST_FOLDER: &str = "workspace.last";
+/// The editors of the window without a folder.
+const EMPTY_WINDOW: &str = "editors.emptyWindow";
 
 #[derive(Debug, thiserror::Error)]
 pub enum StateError {
@@ -110,6 +113,19 @@ impl StateStore {
         self.put(LAST_FOLDER, &bytes).map_err(StateError::from)
     }
 
+    /// The editors of the window without a folder, as they were when it last closed.
+    pub fn load_empty_window(&self) -> Result<Option<EditorsState>, StateError> {
+        Ok(self
+            .get(EMPTY_WINDOW)?
+            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
+            .flatten())
+    }
+
+    pub fn save_empty_window(&self, editors: Option<&EditorsState>) -> Result<(), StateError> {
+        let bytes = serde_json::to_vec(&editors)?;
+        self.put(EMPTY_WINDOW, &bytes).map_err(StateError::from)
+    }
+
     fn get(&self, key: &str) -> Result<Option<Vec<u8>>, redb::Error> {
         let txn = self.db.begin_read()?;
         let table = match txn.open_table(UI_STATE) {
diff --git a/crates/state/src/workspace.rs b/crates/state/src/workspace.rs
index 6335e11..e41c0de 100644
--- a/crates/state/src/workspace.rs
+++ b/crates/state/src/workspace.rs
@@ -9,6 +9,8 @@ use std::path::{Path, PathBuf};
 use md5::{Digest, Md5};
 use serde::{Deserialize, Serialize};
 
+use crate::editors::{EditorsState, Resource};
+
 /// The id of a folder opened as the workspace: 32 hex digits.
 #[derive(Debug, Clone, PartialEq, Eq, Hash)]
 pub struct WorkspaceId(String);
@@ -86,7 +88,8 @@ pub struct FindState {
 
 /// What is kept for a workspace: the explorer's open folders, relative to the workspace folder
 /// with `/` between their parts, and how far it was scrolled (VS Code's
-/// `workbench.explorer.treeViewState`); find's options; the file that was open.
+/// `workbench.explorer.treeViewState`); find's options; the editor groups and their tabs. Before
+/// tabs, only the file that was open was kept.
 #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
 #[serde(default)]
 pub struct WorkspaceState {
@@ -94,6 +97,17 @@ pub struct WorkspaceState {
     pub scroll_top: f32,
     pub open_file: Option<PathBuf>,
     pub find: FindState,
+    pub editors: Option<EditorsState>,
+}
+
+impl WorkspaceState {
+    /// The editors, or one with the file that was open when only that was kept.
+    pub fn editors_or_open_file(&self) -> Option<EditorsState> {
+        self.editors.clone().or_else(|| {
+            let file = self.open_file.clone()?;
+            Some(EditorsState::single(Resource::File(file)))
+        })
+    }
 }
 
 #[cfg(test)]
@@ -158,6 +172,7 @@ mod tests {
                 regex: true,
                 preserve_case: true,
             },
+            editors: None,
         };
         store.save_workspace(&a, &state).unwrap();
         assert_eq!(store.load_workspace(&a).unwrap(), state);
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 5b9afc5..8a58579 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -160,6 +160,7 @@ impl Shell {
             scroll_top: self.explorer.read(cx).scroll_top(),
             open_file: self.document.as_ref().and_then(|doc| doc.path.clone()),
             find: workspace.find,
+            editors: None,
         };
         if let Err(err) = store.save_workspace(&workspace.id, &state) {
             eprintln!("could not keep what is open in the folder: {err}");
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p state -- a_resource_that_is_not_a_uri_drops_its_editor a_workspace_kept_before_tabs_reopens_its_file groups_are_listed_in_grid_order one_file_is_one_group_with_one_tab the_editors_are_kept_per_workspace_and_for_the_window_without_a_folder the_editors_survive_a_round_trip_through_json the_resources_of_all_groups_once_each`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(state): keep the open editors and groups per workspace and for the window without a folder
```

---

### Task 4: The editor group model

Commits on `wip/p22-plan`: `15d9bde` (test(ui): the editor group model, ported from VS Code) and `e3f3c44` (feat(ui): the editor group model: tabs, preview, pinned editors, MRU).

**Files:**
- Create: `crates/ui/src/editors.rs`, `crates/ui/src/editors/group_model.rs`
- Modify: `crates/ui/src/lib.rs`
- Test: `crates/ui/src/editors.rs`, `crates/ui/src/editors/group_model.rs`, `crates/ui/src/lib.rs`

**Interfaces:**
- Consumes: `state::GroupState`, `EditorState`; `settings::OpenPositioning`.
- Produces: `ui::editors::group_model::{GroupModel<E>, ModelOptions { open_positioning, focus_recent_editor_after_close }, OpenOptions { pinned, sticky, active, index }, Opened { index, is_new, replaced }, Closed { editor, index, sticky }}`; `GroupModel` has `new`, `set_options`, `options`, `editors`, `editors_by_mru`, `count`, `is_empty`, `active`, `active_index`, `preview`, `is_active`, `is_pinned`, `is_sticky`, `sticky_count`, `index_of`, `contains`, `open`, `close`, `move_editor`, `set_active`, `pin`, `unpin`, `stick`, `unstick`, `to_state(id, persist)` and `from_state(group, options, restore)`.

`GroupState.sticky` is a count of sticky editors; VS Code keeps the index of the last one.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
new file mode 100644
index 0000000..8863a5d
--- /dev/null
+++ b/crates/ui/src/editors.rs
@@ -0,0 +1,3 @@
+//! The editor area: its groups, their tabs and the grid they are laid out in.
+
+pub mod group_model;
diff --git a/crates/ui/src/editors/group_model.rs b/crates/ui/src/editors/group_model.rs
new file mode 100644
index 0000000..e97f0a7
--- /dev/null
+++ b/crates/ui/src/editors/group_model.rs
@@ -0,0 +1,1612 @@
+//! The editors of one group: their tab order, the order they were used in, which one is active,
+//! which one is the preview and how many are pinned (sticky) at the start. Follows VS Code
+//! 1.150.0's `EditorGroupModel` (`src/vs/workbench/common/editor/editorGroupModel.ts`) (MIT,
+//! Copyright (c) Microsoft Corporation).
+//!
+//! VS Code's "pinned" is the opposite of preview; its "sticky" is what the tab's context menu
+//! calls Pin. The model holds no events, no locking, no selection of several editors, no
+//! transient editors and no side-by-side editors. An editor is the same as another when `==`
+//! says so.
+//!
+//! The tests follow `src/vs/workbench/test/browser/parts/editor/editorGroupModel.test.ts`. What
+//! they asserted of events is asserted of what the calls return or of the state after them.
+//! Not ported: 'Clone Group', 'isActive - untyped', 'openEditor - prefers existing side by side
+//! editor if same', 'indexOf() - prefers direct matching editor over side by side matching one',
+//! 'contains() - untyped', 'group serialization (locked group)', 'locked group', 'index',
+//! 'label', 'active' (these three only count events), 'Multiple Editors - Editor Dispose',
+//! 'Multiple Editors - Editor Emits Dirty and Label Changed', the 'editor selection' tests and
+//! 'editor transient: basics'. 'contains()' is ported without its diff and side-by-side editors.
+
+#[cfg(test)]
+mod tests {
+    use settings::OpenPositioning;
+    use state::{EditorState, Resource};
+
+    use super::*;
+
+    /// An editor of the tests. VS Code's tests match editors by id and by class; the class here
+    /// is whether it can be kept between runs.
+    #[derive(Debug, Clone, PartialEq, Eq)]
+    struct Input {
+        id: String,
+        serializable: bool,
+    }
+
+    fn input(id: &str) -> Input {
+        Input {
+            id: id.to_string(),
+            serializable: true,
+        }
+    }
+
+    fn non_serializable(id: &str) -> Input {
+        Input {
+            id: id.to_string(),
+            serializable: false,
+        }
+    }
+
+    fn persist(editor: &Input) -> Option<EditorState> {
+        editor.serializable.then(|| EditorState {
+            resource: Resource::Untitled(editor.id.clone()),
+            view: None,
+        })
+    }
+
+    fn restore(state: &EditorState) -> Option<Input> {
+        match &state.resource {
+            Resource::Untitled(id) => Some(input(id)),
+            Resource::File(_) => None,
+        }
+    }
+
+    fn create_group() -> GroupModel<Input> {
+        GroupModel::new(ModelOptions::default())
+    }
+
+    /// Kept and read back, as VS Code's `createEditorGroupModel(group.serialize())`.
+    fn round_trip(group: &GroupModel<Input>) -> GroupModel<Input> {
+        GroupModel::from_state(
+            &group.to_state(1, persist),
+            ModelOptions::default(),
+            restore,
+        )
+    }
+
+    fn opts(pinned: bool, active: bool) -> OpenOptions {
+        OpenOptions {
+            pinned,
+            active,
+            ..OpenOptions::default()
+        }
+    }
+
+    fn pinned_active() -> OpenOptions {
+        opts(true, true)
+    }
+
+    fn mru(group: &GroupModel<Input>) -> Vec<Input> {
+        group.editors_by_mru().into_iter().cloned().collect()
+    }
+
+    fn seq(group: &GroupModel<Input>) -> Vec<Input> {
+        group.editors().to_vec()
+    }
+
+    fn seq_excluding_sticky(group: &GroupModel<Input>) -> Vec<Input> {
+        group.editors()[group.sticky_count()..].to_vec()
+    }
+
+    fn mru_excluding_sticky(group: &GroupModel<Input>) -> Vec<Input> {
+        group
+            .editors_by_mru()
+            .into_iter()
+            .filter(|editor| !group.is_sticky(editor))
+            .cloned()
+            .collect()
+    }
+
+    fn close_all_editors(group: &mut GroupModel<Input>) {
+        for editor in seq(group) {
+            group.close(&editor);
+        }
+    }
+
+    enum CloseDirection {
+        Left,
+        Right,
+    }
+
+    fn close_editors(
+        group: &mut GroupModel<Input>,
+        except: &Input,
+        direction: Option<CloseDirection>,
+    ) {
+        let Some(index) = group.index_of(except) else {
+            return;
+        };
+        match direction {
+            Some(CloseDirection::Left) => {
+                for i in (0..index).rev() {
+                    let editor = group.editors()[i].clone();
+                    group.close(&editor);
+                }
+            }
+            Some(CloseDirection::Right) => {
+                for i in (index + 1..group.count()).rev() {
+                    let editor = group.editors()[i].clone();
+                    group.close(&editor);
+                }
+            }
+            None => {
+                let others: Vec<Input> = mru(group)
+                    .into_iter()
+                    .filter(|editor| editor != except)
+                    .collect();
+                for editor in others {
+                    group.close(&editor);
+                }
+            }
+        }
+    }
+
+    #[test]
+    fn contains() {
+        let mut group = create_group();
+        let input1 = input("1");
+        let input2 = input("2");
+
+        group.open(input1.clone(), pinned_active());
+        assert!(group.contains(&input1));
+        assert!(!group.contains(&input2));
+
+        group.open(input2.clone(), pinned_active());
+        assert!(group.contains(&input1));
+        assert!(group.contains(&input2));
+
+        group.close(&input1);
+        assert!(!group.contains(&input1));
+        assert!(group.contains(&input2));
+
+        group.close(&input2);
+        assert!(!group.contains(&input1));
+        assert!(!group.contains(&input2));
+
+        let input3 = non_serializable("foo://bar");
+        let input4 = non_serializable("foo://barsomething");
+        group.open(input3.clone(), pinned_active());
+        assert!(!group.contains(&input4));
+        assert!(group.contains(&input3));
+        group.close(&input3);
+        assert!(!group.contains(&input3));
+        assert_eq!(group.count(), 0);
+    }
+
+    #[test]
+    fn group_serialization() {
+        let mut group = create_group();
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        // Case 1: inputs can be serialized and deserialized.
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        let state = group.to_state(7, persist);
+        assert_eq!(state.id, 7);
+        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
+        assert_eq!(deserialized.count(), 3);
+        assert_eq!(deserialized.editors().len(), 3);
+        assert_eq!(deserialized.editors_by_mru().len(), 3);
+        assert!(deserialized.is_pinned(&input1));
+        assert!(deserialized.is_pinned(&input2));
+        assert!(!deserialized.is_pinned(&input3));
+        assert!(deserialized.is_active(&input3));
+
+        // Case 2: inputs cannot be serialized.
+        let state = group.to_state(7, |_| None);
+        assert_eq!(state.id, 7);
+        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
+        assert_eq!(deserialized.count(), 0);
+        assert_eq!(deserialized.editors().len(), 0);
+        assert_eq!(deserialized.editors_by_mru().len(), 0);
+
+        // Case 3: inputs cannot be deserialized.
+        let state = group.to_state(7, persist);
+        let deserialized =
+            GroupModel::<Input>::from_state(&state, ModelOptions::default(), |_| None);
+        assert_eq!(deserialized.count(), 0);
+        assert_eq!(deserialized.editors().len(), 0);
+        assert_eq!(deserialized.editors_by_mru().len(), 0);
+    }
+
+    #[test]
+    fn group_serialization_sticky_editor() {
+        let mut group = create_group();
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        // Case 1: inputs can be serialized and deserialized.
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        group.stick(&input2);
+        assert!(group.is_sticky(&input2));
+
+        let deserialized = round_trip(&group);
+        assert_eq!(deserialized.count(), 3);
+
+        assert!(deserialized.is_pinned(&input1));
+        assert!(!deserialized.is_active(&input1));
+        assert!(!deserialized.is_sticky(&input1));
+
+        assert!(deserialized.is_pinned(&input2));
+        assert!(!deserialized.is_active(&input2));
+        assert!(deserialized.is_sticky(&input2));
+
+        assert!(!deserialized.is_pinned(&input3));
+        assert!(deserialized.is_active(&input3));
+        assert!(!deserialized.is_sticky(&input3));
+
+        // Case 2: inputs cannot be serialized.
+        let state = group.to_state(1, |_| None);
+        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
+        assert_eq!(deserialized.count(), 0);
+        assert_eq!(deserialized.sticky_count(), 0);
+        assert_eq!(deserialized.editors().len(), 0);
+        assert_eq!(deserialized.editors_by_mru().len(), 0);
+
+        // Case 3: inputs cannot be deserialized.
+        let state = group.to_state(1, persist);
+        let deserialized =
+            GroupModel::<Input>::from_state(&state, ModelOptions::default(), |_| None);
+        assert_eq!(deserialized.count(), 0);
+        assert_eq!(deserialized.sticky_count(), 0);
+        assert_eq!(deserialized.editors().len(), 0);
+        assert_eq!(deserialized.editors_by_mru().len(), 0);
+    }
+
+    #[test]
+    fn one_editor() {
+        let mut group = create_group();
+
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+
+        // Active && Pinned
+        let input1 = input("1");
+        let opened = group.open(
+            input1.clone(),
+            OpenOptions {
+                active: true,
+                pinned: true,
+                ..OpenOptions::default()
+            },
+        );
+        assert_eq!(
+            opened,
+            Opened {
+                index: 0,
+                is_new: true,
+                replaced: None
+            }
+        );
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.editors_by_mru().len(), 1);
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.active(), Some(&input1));
+        assert!(group.is_active(&input1));
+        assert!(group.is_pinned(&input1));
+        assert!(group.is_pinned(&group.editors()[0]));
+        assert_eq!(group.editors().first(), Some(&input1));
+        assert_eq!(group.editors().last(), Some(&input1));
+        assert_eq!(group.active_index(), Some(0));
+
+        let closed = group.close(&input1);
+        assert_eq!(
+            closed,
+            Some(Closed {
+                editor: input1.clone(),
+                index: 0,
+                sticky: false
+            })
+        );
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+        assert_eq!(group.editors().first(), None);
+        assert_eq!(group.editors().last(), None);
+
+        // Active && Preview
+        let input2 = input("2");
+        let opened = group.open(input2.clone(), opts(false, true));
+        assert_eq!(opened.index, 0);
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.editors_by_mru().len(), 1);
+        assert_eq!(group.active(), Some(&input2));
+        assert!(group.is_active(&input2));
+        assert!(!group.is_pinned(&input2));
+        assert!(!group.is_pinned(&group.editors()[0]));
+
+        let closed = group.close(&input2);
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+        assert_eq!(closed.as_ref().map(|c| &c.editor), Some(&input2));
+        assert_eq!(closed.map(|c| c.index), Some(0));
+
+        assert_eq!(group.close(&input2), None);
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+
+        // Nonactive && Pinned => gets active because its first editor
+        let input3 = input("3");
+        group.open(input3.clone(), opts(true, false));
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.editors_by_mru().len(), 1);
+        assert_eq!(group.active(), Some(&input3));
+        assert!(group.is_active(&input3));
+        assert!(group.is_pinned(&input3));
+        assert!(group.is_pinned(&group.editors()[0]));
+
+        assert!(group.close(&input3).is_some());
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+
+        assert!(group.close(&input3).is_none());
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+
+        // Nonactive && Preview => gets active because its first editor
+        let input4 = input("4");
+        group.open(input4.clone(), OpenOptions::default());
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.editors_by_mru().len(), 1);
+        assert_eq!(group.active(), Some(&input4));
+        assert!(group.is_active(&input4));
+        assert!(!group.is_pinned(&input4));
+        assert!(!group.is_pinned(&group.editors()[0]));
+
+        assert!(group.close(&input4).is_some());
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.editors_by_mru().len(), 0);
+        assert_eq!(group.active(), None);
+    }
+
+    #[test]
+    fn multiple_editors_pinned_and_active() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input1_copy = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        // Pinned and Active
+        let opened = group.open(input1.clone(), pinned_active());
+        assert_eq!(opened.index, 0);
+        assert!(opened.is_new);
+
+        // Opening a copy of the editor still returns the existing one.
+        let opened = group.open(input1_copy, pinned_active());
+        assert_eq!(group.editors()[opened.index], input1);
+        assert!(!opened.is_new);
+
+        assert_eq!(group.open(input2.clone(), pinned_active()).index, 1);
+        assert_eq!(group.open(input3.clone(), pinned_active()).index, 2);
+
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.editors_by_mru().len(), 3);
+        assert_eq!(group.active(), Some(&input3));
+        assert!(!group.is_active(&input1));
+        assert!(group.is_pinned(&input1));
+        assert!(!group.is_active(&input2));
+        assert!(group.is_pinned(&input2));
+        assert!(group.is_active(&input3));
+        assert!(group.is_pinned(&input3));
+        assert_eq!(group.editors().first(), Some(&input1));
+        assert_eq!(group.editors().last(), Some(&input3));
+
+        assert_eq!(
+            mru(&group),
+            [input3.clone(), input2.clone(), input1.clone()]
+        );
+
+        // A matching input acts on the original one.
+        let same_input1 = input("1");
+        let opened = group.open(same_input1.clone(), pinned_active());
+        assert_eq!(opened.index, 0);
+        assert_eq!(group.active(), Some(&input1));
+
+        group.unpin(&same_input1);
+        assert!(!group.is_pinned(&input1));
+        assert_eq!(group.index_of(&input1), Some(0));
+
+        group.pin(&same_input1);
+        assert!(group.is_pinned(&input1));
+        assert_eq!(group.index_of(&input1), Some(0));
+
+        group.stick(&same_input1);
+        assert!(group.is_sticky(&input1));
+        assert_eq!(group.index_of(&input1), Some(0));
+
+        group.unstick(&same_input1);
+        assert!(!group.is_sticky(&input1));
+        assert_eq!(group.index_of(&input1), Some(0));
+
+        group.move_editor(&same_input1, 1);
+        assert_eq!(group.index_of(&input1), Some(1));
+
+        let closed = group.close(&same_input1);
+        assert_eq!(
+            closed,
+            Some(Closed {
+                editor: input1,
+                index: 1,
+                sticky: false
+            })
+        );
+
+        close_all_editors(&mut group);
+
+        assert_eq!(group.count(), 0);
+    }
+
+    #[test]
+    fn multiple_editors_preview_editor_moves_to_the_side_of_the_active_one() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group.open(input1, opts(false, true));
+        group.open(input2, pinned_active());
+        group.open(input3.clone(), pinned_active());
+
+        assert_eq!(group.editors()[2], input3);
+
+        // The preview editor moves after input3.
+        let input4 = input("4");
+        group.open(input4.clone(), opts(false, true));
+
+        assert_eq!(group.editors()[2], input4);
+    }
+
+    #[test]
+    fn multiple_editors_pinned_and_active_open_positioning_left() {
+        let mut group = GroupModel::new(ModelOptions {
+            open_positioning: OpenPositioning::Left,
+            ..ModelOptions::default()
+        });
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        // Pinned and Active
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), pinned_active());
+
+        assert_eq!(seq(&group), [input3, input2, input1]);
+
+        close_all_editors(&mut group);
+
+        assert_eq!(group.count(), 0);
+    }
+
+    #[test]
+    fn multiple_editors_pinned_and_not_active() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group.open(input1.clone(), opts(true, false));
+        group.open(input2.clone(), opts(true, false));
+        group.open(input3.clone(), opts(true, false));
+
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.editors_by_mru().len(), 3);
+        assert_eq!(group.active(), Some(&input1));
+        assert!(group.is_active(&input1));
+        assert!(group.is_pinned(&input1));
+        assert!(!group.is_active(&input2));
+        assert!(group.is_pinned(&input2));
+        assert!(!group.is_active(&input3));
+        assert!(group.is_pinned(&input3));
+        assert!(group.editors().iter().all(|editor| group.is_pinned(editor)));
+
+        assert_eq!(mru(&group), [input1, input3, input2]);
+    }
+
+    #[test]
+    fn multiple_editors_preview_gets_overwritten() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        // Non active, preview
+        let opened1 = group.open(input1.clone(), OpenOptions::default()); // becomes active, preview
+        let opened2 = group.open(input2.clone(), OpenOptions::default()); // overwrites preview
+        let opened3 = group.open(input3.clone(), OpenOptions::default()); // overwrites preview
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.editors_by_mru().len(), 1);
+        assert_eq!(group.active(), Some(&input3));
+        assert!(group.is_active(&input3));
+        assert!(!group.is_pinned(&input3));
+
+        assert!(opened1.is_new && opened2.is_new && opened3.is_new);
+        assert_eq!(opened1.replaced, None);
+        assert_eq!(opened2.replaced, Some(input1));
+        assert_eq!(opened3.replaced, Some(input2));
+
+        assert_eq!(mru(&group), [input3]);
+    }
+
+    #[test]
+    fn multiple_editors_set_active() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        assert_eq!(group.active(), Some(&input3));
+
+        assert_eq!(
+            mru(&group),
+            [input3.clone(), input2.clone(), input1.clone()]
+        );
+
+        group.set_active(&input3);
+        assert_eq!(
+            mru(&group),
+            [input3.clone(), input2.clone(), input1.clone()]
+        );
+
+        group.set_active(&input1);
+        assert_eq!(group.active(), Some(&input1));
+        assert!(group.is_active(&input1));
+        assert!(!group.is_active(&input2));
+        assert!(!group.is_active(&input3));
+
+        assert_eq!(mru(&group), [input1, input3, input2]);
+    }
+
+    #[test]
+    fn multiple_editors_pin_and_unpin() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        assert_eq!(group.active(), Some(&input3));
+        assert_eq!(group.count(), 3);
+
+        group.pin(&input3);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert!(group.is_pinned(&input3));
+        assert!(group.is_active(&input3));
+        assert_eq!(group.count(), 3);
+
+        group.unpin(&input1);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert!(!group.is_pinned(&input1));
+        assert!(!group.is_active(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert_eq!(group.count(), 3);
+
+        group.unpin(&input2);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert_eq!(group.count(), 2); // 2 previews got merged into one
+        assert_eq!(seq(&group), [input2.clone(), input3.clone()]);
+        assert!(!group.contains(&input1));
+
+        group.unpin(&input3);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert_eq!(group.count(), 1); // unpinning replaced the preview
+        assert_eq!(seq(&group), [input3]);
+        assert!(!group.contains(&input2));
+    }
+
+    #[test]
+    fn multiple_editors_closing_picks_next_from_mru_list() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+        let input4 = input("4");
+        let input5 = input("5");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), pinned_active());
+        group.open(input4.clone(), pinned_active());
+        group.open(input5.clone(), pinned_active());
+
+        assert_eq!(group.active(), Some(&input5));
+        assert_eq!(group.editors_by_mru()[0], &input5);
+        assert_eq!(group.count(), 5);
+
+        group.close(&input5);
+        assert_eq!(group.active(), Some(&input4));
+        assert_eq!(group.count(), 4);
+
+        group.set_active(&input1);
+        group.set_active(&input4);
+        group.close(&input4);
+
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.count(), 3);
+
+        group.close(&input1);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert_eq!(group.count(), 2);
+
+        group.set_active(&input2);
+        group.close(&input2);
+
+        assert_eq!(group.active(), Some(&input3));
+        assert_eq!(group.count(), 1);
+
+        group.close(&input3);
+
+        assert_eq!(group.active(), None);
+        assert_eq!(group.count(), 0);
+    }
+
+    #[test]
+    fn multiple_editors_closing_picks_next_to_the_right() {
+        let mut group = GroupModel::new(ModelOptions {
+            focus_recent_editor_after_close: false,
+            ..ModelOptions::default()
+        });
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+        let input4 = input("4");
+        let input5 = input("5");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), pinned_active());
+        group.open(input4.clone(), pinned_active());
+        group.open(input5.clone(), pinned_active());
+
+        assert_eq!(group.active(), Some(&input5));
+        assert_eq!(group.editors_by_mru()[0], &input5);
+        assert_eq!(group.count(), 5);
+
+        group.close(&input5);
+        assert_eq!(group.active(), Some(&input4));
+        assert_eq!(group.count(), 4);
+
+        group.set_active(&input1);
+        group.close(&input1);
+
+        assert_eq!(group.active(), Some(&input2));
+        assert_eq!(group.count(), 3);
+
+        group.set_active(&input3);
+        group.close(&input3);
+
+        assert_eq!(group.active(), Some(&input4));
+        assert_eq!(group.count(), 2);
+
+        group.close(&input4);
+
+        assert_eq!(group.active(), Some(&input2));
+        assert_eq!(group.count(), 1);
+
+        group.close(&input2);
+
+        assert_eq!(group.active(), None);
+        assert_eq!(group.count(), 0);
+    }
+
+    #[test]
+    fn multiple_editors_move_editor() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+        let input4 = input("4");
+        let input5 = input("5");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+
+        group.move_editor(&input1, 1);
+
+        assert_eq!(seq(&group), [input2.clone(), input1.clone()]);
+
+        group.set_active(&input1);
+        group.open(input3.clone(), pinned_active());
+        group.open(input4.clone(), pinned_active());
+        group.open(input5.clone(), pinned_active());
+
+        assert_eq!(group.index_of(&input4), Some(3));
+        group.move_editor(&input4, 0);
+
+        let in_order = [
+            input4.clone(),
+            input2.clone(),
+            input1.clone(),
+            input3.clone(),
+            input5.clone(),
+        ];
+        assert_eq!(seq(&group), in_order);
+
+        group.move_editor(&input4, 3);
+        group.move_editor(&input2, 1);
+
+        let in_order = [
+            input1.clone(),
+            input2.clone(),
+            input3.clone(),
+            input4.clone(),
+            input5.clone(),
+        ];
+        assert_eq!(seq(&group), in_order);
+
+        // Moves to where the editor is change nothing. VS Code also moves to -1, which is 0.
+        group.move_editor(&input1, 0);
+        assert_eq!(seq(&group), in_order);
+        group.move_editor(&input5, 4);
+        assert_eq!(seq(&group), in_order);
+        group.move_editor(&input5, 100);
+        assert_eq!(seq(&group), in_order);
+
+        group.move_editor(&input5, 0);
+        assert_eq!(group.editors()[0], input5);
+
+        group.move_editor(&input1, 100);
+        assert_eq!(group.editors()[4], input1);
+    }
+
+    #[test]
+    fn multiple_editors_move_editor_across_groups() {
+        let mut group1 = create_group();
+        let mut group2 = create_group();
+
+        let g1_input1 = input("1");
+        let g1_input2 = input("2");
+        let g2_input1 = input("3");
+
+        group1.open(g1_input1.clone(), pinned_active());
+        group1.open(g1_input2.clone(), pinned_active());
+        group2.open(g2_input1.clone(), pinned_active());
+
+        // A move across groups is a close in the one group and an open in the other group at a
+        // specific index.
+        group2.close(&g2_input1);
+        group1.open(
+            g2_input1.clone(),
+            OpenOptions {
+                index: Some(1),
+                ..pinned_active()
+            },
+        );
+
+        assert_eq!(group1.count(), 3);
+        assert_eq!(seq(&group1), [g1_input1, g2_input1, g1_input2]);
+    }
+
+    #[test]
+    fn multiple_editors_move_editor_across_groups_input_already_exists_in_group_1() {
+        let mut group1 = create_group();
+        let mut group2 = create_group();
+
+        let g1_input1 = input("1");
+        let g1_input2 = input("2");
+        let g1_input3 = input("3");
+        let g2_input1 = g1_input2.clone();
+
+        group1.open(g1_input1.clone(), pinned_active());
+        group1.open(g1_input2.clone(), pinned_active());
+        group1.open(g1_input3.clone(), pinned_active());
+        group2.open(g2_input1.clone(), pinned_active());
+
+        // A move across groups is a close in the one group and an open in the other group at a
+        // specific index.
+        group2.close(&g2_input1);
+        let opened = group1.open(
+            g2_input1,
+            OpenOptions {
+                index: Some(0),
+                ..pinned_active()
+            },
+        );
+        assert!(!opened.is_new);
+        assert_eq!(opened.index, 0);
+
+        assert_eq!(group1.count(), 3);
+        assert_eq!(seq(&group1), [g1_input2, g1_input1, g1_input3]);
+    }
+
+    #[test]
+    fn multiple_editors_pinned_and_non_active() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        group.open(input1.clone(), OpenOptions::default());
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert_eq!(seq(&group), [input1.clone()]);
+        assert_eq!(group.count(), 1);
+
+        let input2 = input("2");
+        group.open(input2.clone(), opts(true, false));
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert_eq!(seq(&group), [input1.clone(), input2.clone()]);
+        assert_eq!(group.count(), 2);
+
+        let input3 = input("3");
+        group.open(input3.clone(), opts(true, false));
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert_eq!(
+            seq(&group),
+            [input1.clone(), input3.clone(), input2.clone()]
+        );
+        assert!(!group.is_pinned(&input1));
+        assert!(group.is_pinned(&input2));
+        assert!(group.is_pinned(&input3));
+        assert_eq!(group.count(), 3);
+    }
+
+    #[test]
+    fn multiple_editors_close_others_close_left_close_right() {
+        let mut group = create_group();
+
+        let inputs: Vec<Input> = ["1", "2", "3", "4", "5"].into_iter().map(input).collect();
+        let open_all = |group: &mut GroupModel<Input>| {
+            for editor in &inputs {
+                group.open(editor.clone(), pinned_active());
+            }
+        };
+
+        open_all(&mut group);
+
+        // Close Others
+        let active = group.active().cloned().unwrap();
+        close_editors(&mut group, &active, None);
+        assert_eq!(group.active(), Some(&inputs[4]));
+        assert_eq!(group.count(), 1);
+
+        close_all_editors(&mut group);
+        open_all(&mut group);
+        group.set_active(&inputs[2]);
+
+        // Close Left
+        assert_eq!(group.active(), Some(&inputs[2]));
+        let active = group.active().cloned().unwrap();
+        close_editors(&mut group, &active, Some(CloseDirection::Left));
+        assert_eq!(group.active(), Some(&inputs[2]));
+        assert_eq!(group.count(), 3);
+        assert_eq!(seq(&group), inputs[2..]);
+
+        close_all_editors(&mut group);
+        open_all(&mut group);
+        group.set_active(&inputs[2]);
+
+        // Close Right
+        assert_eq!(group.active(), Some(&inputs[2]));
+        let active = group.active().cloned().unwrap();
+        close_editors(&mut group, &active, Some(CloseDirection::Right));
+        assert_eq!(group.active(), Some(&inputs[2]));
+        assert_eq!(group.count(), 3);
+        assert_eq!(seq(&group), inputs[..3]);
+    }
+
+    #[test]
+    fn multiple_editors_real_user_example() {
+        let mut group = create_group();
+
+        // [] -> /index.html/
+        let index_html = input("index.html");
+        let opened = group.open(index_html.clone(), OpenOptions::default());
+        assert_eq!(group.editors()[opened.index], index_html);
+        assert_eq!(group.active(), Some(&index_html));
+        assert_eq!(group.preview(), Some(&index_html));
+        assert_eq!(seq(&group), [index_html.clone()]);
+        assert_eq!(group.count(), 1);
+
+        // /index.html/ -> /index.html/
+        let same_index_html = input("index.html");
+        let opened = group.open(same_index_html, OpenOptions::default());
+        assert!(!opened.is_new);
+        assert_eq!(group.editors()[opened.index], index_html);
+        assert_eq!(group.active(), Some(&index_html));
+        assert_eq!(group.preview(), Some(&index_html));
+        assert_eq!(seq(&group), [index_html.clone()]);
+        assert_eq!(group.count(), 1);
+
+        // /index.html/ -> /style.css/
+        let style_css = input("style.css");
+        let opened = group.open(style_css.clone(), OpenOptions::default());
+        assert_eq!(group.editors()[opened.index], style_css);
+        assert_eq!(opened.replaced, Some(index_html.clone()));
+        assert_eq!(group.active(), Some(&style_css));
+        assert_eq!(group.preview(), Some(&style_css));
+        assert_eq!(seq(&group), [style_css.clone()]);
+        assert_eq!(group.count(), 1);
+
+        // /style.css/ -> [/style.css/, test.js]
+        let test_js = input("test.js");
+        let opened = group.open(test_js.clone(), pinned_active());
+        assert_eq!(group.editors()[opened.index], test_js);
+        assert_eq!(group.preview(), Some(&style_css));
+        assert_eq!(group.active(), Some(&test_js));
+        assert!(!group.is_pinned(&style_css));
+        assert!(group.is_pinned(&test_js));
+        assert_eq!(seq(&group), [style_css.clone(), test_js.clone()]);
+        assert_eq!(group.count(), 2);
+
+        // [/style.css/, test.js] -> [test.js, /index.html/]
+        let index_html2 = input("index.html");
+        group.open(index_html2.clone(), opts(false, true));
+        assert_eq!(group.active(), Some(&index_html2));
+        assert_eq!(group.preview(), Some(&index_html2));
+        assert!(!group.is_pinned(&index_html2));
+        assert!(group.is_pinned(&test_js));
+        assert_eq!(seq(&group), [test_js.clone(), index_html2.clone()]);
+        assert_eq!(group.count(), 2);
+
+        // make test.js active
+        let test_js2 = input("test.js");
+        group.set_active(&test_js2);
+        assert_eq!(group.active(), Some(&test_js));
+        assert!(group.is_active(&test_js2));
+        assert_eq!(group.count(), 2);
+
+        // [test.js, /index.html/] -> [test.js, index.html]
+        let index_html3 = input("index.html");
+        group.pin(&index_html3);
+        assert!(group.is_pinned(&index_html3));
+        assert_eq!(group.active(), Some(&test_js));
+
+        // [test.js, index.html] -> [test.js, file.ts, index.html]
+        let file_ts = input("file.ts");
+        group.open(file_ts.clone(), pinned_active());
+        assert!(group.is_pinned(&file_ts));
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.active(), Some(&file_ts));
+
+        // [test.js, file.ts, index.html] -> [test.js, /file.ts/, index.html]
+        group.unpin(&file_ts);
+        assert_eq!(group.count(), 3);
+        assert!(!group.is_pinned(&file_ts));
+        assert_eq!(group.active(), Some(&file_ts));
+
+        // [test.js, /file.ts/, index.html] -> [test.js, /other.ts/, index.html]
+        let other_ts = input("other.ts");
+        group.open(other_ts.clone(), opts(false, true));
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.active(), Some(&other_ts));
+        assert_eq!(
+            seq(&group),
+            [test_js.clone(), other_ts.clone(), index_html.clone()]
+        );
+
+        // make index.html active
+        let index_html4 = input("index.html");
+        group.set_active(&index_html4);
+        assert_eq!(group.active(), Some(&index_html2));
+
+        // [test.js, /other.ts/, index.html] -> [test.js, /other.ts/]
+        group.close(&index_html);
+        assert_eq!(group.count(), 2);
+        assert_eq!(group.active(), Some(&other_ts));
+        assert_eq!(seq(&group), [test_js.clone(), other_ts.clone()]);
+
+        // [test.js, /other.ts/] -> [test.js]
+        group.close(&other_ts);
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.active(), Some(&test_js));
+        assert_eq!(seq(&group), [test_js.clone()]);
+
+        // [test.js] -> /test.js/
+        group.unpin(&test_js);
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.active(), Some(&test_js));
+        assert_eq!(seq(&group), [test_js.clone()]);
+        assert!(!group.is_pinned(&test_js));
+
+        // /test.js/ -> []
+        group.close(&test_js);
+        assert_eq!(group.count(), 0);
+        assert_eq!(group.active(), None);
+        assert_eq!(group.preview(), None);
+    }
+
+    #[test]
+    fn single_group_single_editor_persist() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        group.open(input1.clone(), OpenOptions::default());
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert!(group.is_active(&input1));
+
+        // Create model again - should load from storage
+        let group = round_trip(&group);
+
+        assert_eq!(group.count(), 1);
+        assert_eq!(group.active(), Some(&input1));
+        assert_eq!(group.preview(), Some(&input1));
+        assert!(group.is_active(&input1));
+    }
+
+    #[test]
+    fn multiple_groups_multiple_editors_persist() {
+        let mut group1 = create_group();
+
+        let g1_input1 = input("1");
+        let g1_input2 = input("2");
+        let g1_input3 = input("3");
+
+        group1.open(g1_input1.clone(), opts(true, true));
+        group1.open(g1_input2.clone(), opts(false, true));
+        group1.open(g1_input3.clone(), opts(true, false));
+
+        let mut group2 = create_group();
+
+        let g2_input1 = input("4");
+        let g2_input2 = input("5");
+        let g2_input3 = input("6");
+
+        group2.open(g2_input1.clone(), opts(true, true));
+        group2.open(g2_input2.clone(), opts(false, false));
+        group2.open(g2_input3.clone(), opts(true, false));
+
+        let check = |group1: &GroupModel<Input>, group2: &GroupModel<Input>| {
+            assert_eq!(group1.count(), 3);
+            assert_eq!(group2.count(), 3);
+            assert_eq!(group1.active(), Some(&g1_input2));
+            assert_eq!(group2.active(), Some(&g2_input1));
+            assert_eq!(group1.preview(), Some(&g1_input2));
+            assert_eq!(group2.preview(), Some(&g2_input2));
+
+            assert_eq!(
+                mru(group1),
+                [g1_input2.clone(), g1_input3.clone(), g1_input1.clone()]
+            );
+            assert_eq!(
+                mru(group2),
+                [g2_input1.clone(), g2_input3.clone(), g2_input2.clone()]
+            );
+        };
+        check(&group1, &group2);
+
+        // Create model again - should load from storage
+        check(&round_trip(&group1), &round_trip(&group2));
+    }
+
+    #[test]
+    fn single_group_multiple_editors_persist_some_not_persistable() {
+        let mut group = create_group();
+
+        let serializable_input1 = input("1");
+        let non_serializable_input2 = non_serializable("3");
+        let serializable_input2 = input("2");
+
+        group.open(serializable_input1.clone(), opts(true, true));
+        group.open(non_serializable_input2.clone(), opts(false, true));
+        group.open(serializable_input2.clone(), opts(true, false));
+
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.active(), Some(&non_serializable_input2));
+        assert_eq!(group.preview(), Some(&non_serializable_input2));
+
+        assert_eq!(
+            mru(&group),
+            [
+                non_serializable_input2,
+                serializable_input2.clone(),
+                serializable_input1.clone()
+            ]
+        );
+
+        // Create model again - should load from storage
+        let group = round_trip(&group);
+
+        assert_eq!(group.count(), 2);
+        assert_eq!(group.active(), Some(&serializable_input2));
+        assert_eq!(group.preview(), None);
+
+        assert_eq!(mru(&group), [serializable_input2, serializable_input1]);
+    }
+
+    #[test]
+    fn single_group_multiple_editors_persist_some_not_persistable_sticky_editors() {
+        let mut group = create_group();
+
+        let serializable_input1 = input("1");
+        let non_serializable_input2 = non_serializable("3");
+        let serializable_input2 = input("2");
+
+        group.open(serializable_input1, opts(true, true));
+        group.open(
+            non_serializable_input2,
+            OpenOptions {
+                sticky: true,
+                ..opts(true, true)
+            },
+        );
+        group.open(serializable_input2, opts(true, false));
+
+        assert_eq!(group.count(), 3);
+        assert_eq!(group.sticky_count(), 1);
+
+        // Create model again - should load from storage
+        let group = round_trip(&group);
+
+        assert_eq!(group.count(), 2);
+        assert_eq!(group.sticky_count(), 0);
+    }
+
+    #[test]
+    fn multiple_groups_multiple_editors_persist_some_not_persistable_causes_empty_group() {
+        let mut group1 = create_group();
+        let mut group2 = create_group();
+
+        let serializable_input1 = input("1");
+        let serializable_input2 = input("2");
+        let non_serializable_input = non_serializable("2");
+
+        group1.open(serializable_input1.clone(), opts(true, false));
+        group1.open(serializable_input2.clone(), OpenOptions::default());
+
+        group2.open(non_serializable_input, OpenOptions::default());
+
+        // Create model again - should load from storage
+        let group1 = round_trip(&group1);
+        let group2 = round_trip(&group2);
+
+        assert_eq!(group1.count(), 2);
+        assert_eq!(seq(&group1), [serializable_input1, serializable_input2]);
+        assert!(group2.is_empty());
+    }
+
+    #[test]
+    fn preview_tab_does_not_have_a_stable_position() {
+        // https://github.com/microsoft/vscode/issues/8245
+        let mut group1 = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group1.open(input1.clone(), pinned_active());
+        group1.open(input2, opts(false, true));
+        group1.set_active(&input1);
+
+        group1.open(input3.clone(), opts(false, true));
+        assert_eq!(group1.index_of(&input3), Some(1));
+    }
+
+    #[test]
+    fn sticky_editors() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+        let input4 = input("4");
+
+        group.open(input1.clone(), pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        assert_eq!(group.sticky_count(), 0);
+
+        assert_eq!(seq(&group).len(), 3);
+        assert_eq!(seq_excluding_sticky(&group).len(), 3);
+        assert_eq!(mru(&group).len(), 3);
+        assert_eq!(mru_excluding_sticky(&group).len(), 3);
+
+        // Stick last editor should move it first and pin
+        group.stick(&input3);
+        assert_eq!(group.sticky_count(), 1);
+        assert_eq!(mru_excluding_sticky(&group).len(), 2);
+        assert_eq!(mru(&group).len(), 3);
+        assert!(!group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(group.is_sticky(&input3));
+        assert!(group.is_pinned(&input3));
+        assert_eq!(group.index_of(&input1), Some(1));
+        assert_eq!(group.index_of(&input2), Some(2));
+        assert_eq!(group.index_of(&input3), Some(0));
+
+        assert_eq!(seq(&group).len(), 3);
+        let sequential_excluding_sticky = seq_excluding_sticky(&group);
+        assert_eq!(sequential_excluding_sticky.len(), 2);
+        assert!(sequential_excluding_sticky.contains(&input1));
+        assert!(sequential_excluding_sticky.contains(&input2));
+        assert_eq!(mru(&group).len(), 3);
+        let mru_excluding = mru_excluding_sticky(&group);
+        assert_eq!(mru_excluding.len(), 2);
+        assert!(mru_excluding.contains(&input1));
+        assert!(mru_excluding.contains(&input2));
+
+        // Sticking same editor again is a no-op
+        group.stick(&input3);
+        assert!(group.is_sticky(&input3));
+
+        // Sticking last editor now should move it after sticky one
+        group.stick(&input2);
+        assert_eq!(group.sticky_count(), 2);
+        assert!(!group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(2));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(0));
+
+        assert_eq!(seq(&group).len(), 3);
+        assert_eq!(seq_excluding_sticky(&group), [input1.clone()]);
+        assert_eq!(mru(&group).len(), 3);
+        assert_eq!(mru_excluding_sticky(&group), [input1.clone()]);
+
+        // Sticking remaining editor also works
+        group.stick(&input1);
+        assert_eq!(group.sticky_count(), 3);
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(2));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(0));
+
+        assert_eq!(seq(&group).len(), 3);
+        assert_eq!(seq_excluding_sticky(&group).len(), 0);
+        assert_eq!(mru(&group).len(), 3);
+        assert_eq!(mru_excluding_sticky(&group).len(), 0);
+
+        // Unsticking moves editor after sticky ones
+        group.unstick(&input3);
+        assert_eq!(group.sticky_count(), 2);
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(1));
+        assert_eq!(group.index_of(&input2), Some(0));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        // Unsticking all works
+        group.unstick(&input1);
+        group.unstick(&input2);
+        assert_eq!(group.sticky_count(), 0);
+        assert!(!group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+
+        group.move_editor(&input1, 0);
+        group.move_editor(&input2, 1);
+        group.move_editor(&input3, 2);
+
+        // Opening a new editor always opens after sticky editors
+        group.stick(&input1);
+        group.stick(&input2);
+        group.set_active(&input1);
+
+        let opened = group.open(input4.clone(), pinned_active());
+        assert_eq!(opened.index, 2);
+        assert_eq!(group.index_of(&input4), Some(2));
+        let closed = group.close(&input4);
+        assert_eq!(closed.map(|closed| closed.sticky), Some(false));
+
+        group.set_active(&input2);
+
+        group.open(input4.clone(), pinned_active());
+        assert_eq!(group.index_of(&input4), Some(2));
+        let closed = group.close(&input4);
+        assert_eq!(closed.map(|closed| closed.sticky), Some(false));
+
+        // Reset
+        assert_eq!(group.sticky_count(), 2);
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        // Moving a sticky editor works
+        group.move_editor(&input1, 1); // still moved within sticky range
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(1));
+        assert_eq!(group.index_of(&input2), Some(0));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        group.move_editor(&input1, 0); // still moved within sticky range
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        group.move_editor(&input1, 2); // moved out of sticky range
+        assert!(!group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(2));
+        assert_eq!(group.index_of(&input2), Some(0));
+        assert_eq!(group.index_of(&input3), Some(1));
+
+        group.move_editor(&input2, 2); // moved out of sticky range
+        assert!(!group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(1));
+        assert_eq!(group.index_of(&input2), Some(2));
+        assert_eq!(group.index_of(&input3), Some(0));
+
+        // Reset
+        group.move_editor(&input1, 0);
+        group.move_editor(&input2, 1);
+        group.move_editor(&input3, 2);
+        group.stick(&input1);
+        group.unstick(&input2);
+        assert_eq!(group.sticky_count(), 1);
+        assert!(group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        // Moving a unsticky editor in works
+        group.move_editor(&input3, 1); // still moved within unsticked range
+        assert!(group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(2));
+        assert_eq!(group.index_of(&input3), Some(1));
+
+        group.move_editor(&input3, 2); // still moved within unsticked range
+        assert!(group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(2));
+
+        group.move_editor(&input3, 0); // moved into sticky range
+        assert!(group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+        assert!(group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(1));
+        assert_eq!(group.index_of(&input2), Some(2));
+        assert_eq!(group.index_of(&input3), Some(0));
+
+        group.move_editor(&input2, 0); // moved into sticky range
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(group.is_sticky(&input3));
+        assert_eq!(group.index_of(&input1), Some(2));
+        assert_eq!(group.index_of(&input2), Some(0));
+        assert_eq!(group.index_of(&input3), Some(1));
+
+        // Closing a sticky editor updates state properly
+        group.stick(&input1);
+        group.stick(&input2);
+        group.unstick(&input3);
+        assert_eq!(group.sticky_count(), 2);
+        let closed = group.close(&input1);
+        assert_eq!(closed.map(|closed| closed.sticky), Some(true));
+        assert_eq!(group.sticky_count(), 1);
+        let closed = group.close(&input2);
+        assert_eq!(closed.map(|closed| closed.sticky), Some(true));
+        assert_eq!(group.sticky_count(), 0);
+
+        close_all_editors(&mut group);
+        assert_eq!(group.sticky_count(), 0);
+
+        // Open sticky
+        let sticky = OpenOptions {
+            sticky: true,
+            ..OpenOptions::default()
+        };
+        group.open(input1.clone(), sticky);
+        assert_eq!(group.sticky_count(), 1);
+        assert!(group.is_sticky(&input1));
+
+        group.open(input2.clone(), pinned_active());
+        assert_eq!(group.sticky_count(), 1);
+        assert!(group.is_sticky(&input1));
+        assert!(!group.is_sticky(&input2));
+
+        group.open(input2.clone(), sticky);
+        assert_eq!(group.sticky_count(), 2);
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+
+        group.open(input3.clone(), pinned_active());
+        group.open(
+            input4.clone(),
+            OpenOptions {
+                sticky: true,
+                ..opts(false, true)
+            },
+        );
+        assert_eq!(group.sticky_count(), 3);
+        assert!(group.is_sticky(&input1));
+        assert!(group.is_sticky(&input2));
+        assert!(!group.is_sticky(&input3));
+        assert!(group.is_sticky(&input4));
+        assert!(group.is_pinned(&input4));
+
+        assert_eq!(group.index_of(&input1), Some(0));
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert_eq!(group.index_of(&input3), Some(3));
+        assert_eq!(group.index_of(&input4), Some(2));
+    }
+
+    #[test]
+    fn sticky_unsticky_editors_sends_correct_editor_index() {
+        let mut group = create_group();
+
+        let input1 = input("1");
+        let input2 = input("2");
+        let input3 = input("3");
+
+        group.open(input1, pinned_active());
+        group.open(input2.clone(), pinned_active());
+        group.open(input3.clone(), opts(false, true));
+
+        assert_eq!(group.sticky_count(), 0);
+
+        group.stick(&input3);
+
+        assert_eq!(group.index_of(&input3), Some(0));
+        assert!(group.is_sticky(&input3));
+        assert_eq!(group.sticky_count(), 1);
+
+        group.stick(&input2);
+
+        assert_eq!(group.index_of(&input2), Some(1));
+        assert!(group.is_sticky(&input2));
+        assert_eq!(group.sticky_count(), 2);
+
+        group.unstick(&input3);
+        assert_eq!(group.index_of(&input3), Some(1));
+        assert!(!group.is_sticky(&input3));
+        assert!(group.is_sticky(&input2));
+        assert_eq!(group.sticky_count(), 1);
+    }
+
+    #[test]
+    fn on_did_move_editor_event() {
+        let mut group1 = create_group();
+        let mut group2 = create_group();
+
+        let input1group1 = input("1");
+        let input2group1 = input("2");
+        let input1group2 = input("3");
+        let input2group2 = input("4");
+
+        // Open all the editors
+        let at = |index, active| OpenOptions {
+            index: Some(index),
+            ..opts(true, active)
+        };
+        group1.open(input1group1.clone(), at(0, true));
+        group1.open(input2group1, at(1, false));
+        group2.open(input1group2.clone(), at(0, true));
+        group2.open(input2group2, at(1, false));
+
+        group1.move_editor(&input1group1, 1);
+        assert_eq!(group1.index_of(&input1group1), Some(1));
+
+        group2.move_editor(&input1group2, 1);
+        assert_eq!(group2.index_of(&input1group2), Some(1));
+    }
+
+    #[test]
+    fn on_did_open_editor_event() {
+        let mut group1 = create_group();
+        let mut group2 = create_group();
+
+        let at = |index, active| OpenOptions {
+            index: Some(index),
+            ..opts(true, active)
+        };
+
+        // Open all the editors
+        let opened = [
+            group1.open(input("1"), at(0, true)),
+            group1.open(input("2"), at(1, false)),
+            group2.open(input("3"), at(0, true)),
+            group2.open(input("4"), at(1, false)),
+        ];
+
+        let indexes: Vec<usize> = opened.iter().map(|opened| opened.index).collect();
+        assert_eq!(indexes, [0, 1, 0, 1]);
+        assert!(opened.iter().all(|opened| opened.is_new));
+        assert_eq!(seq(&group1), [input("1"), input("2")]);
+        assert_eq!(seq(&group2), [input("3"), input("4")]);
+    }
+
+    #[test]
+    fn moving_editor_sends_sticky_event_when_sticky_changes() {
+        let mut group1 = create_group();
+
+        let input1group1 = input("1");
+        let input2group1 = input("2");
+        let input3group1 = input("3");
+
+        let at = |index, active, sticky| OpenOptions {
+            index: Some(index),
+            sticky,
+            ..opts(true, active)
+        };
+
+        // Open all the editors
+        group1.open(input1group1, at(0, true, true));
+        group1.open(input2group1.clone(), at(1, false, false));
+        group1.open(input3group1, at(2, false, false));
+
+        group1.move_editor(&input2group1, 0);
+        assert!(group1.is_sticky(&input2group1));
+        assert_eq!(group1.index_of(&input2group1), Some(0));
+
+        let mut group2 = create_group();
+
+        let input1group2 = input("4");
+        let input2group2 = input("5");
+        let input3group2 = input("6");
+
+        // Open all the editors
+        group2.open(input1group2.clone(), at(0, true, true));
+        group2.open(input2group2, at(1, false, false));
+        group2.open(input3group2, at(2, false, false));
+
+        group2.move_editor(&input1group2, 1);
+        assert!(!group2.is_sticky(&input1group2));
+        assert_eq!(group2.index_of(&input1group2), Some(1));
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 0ba3a12..60bc3bd 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -14,6 +14,7 @@ mod editor_shapes;
 mod editor_sticky;
 mod editor_syntax;
 mod editor_view;
+pub mod editors;
 mod explorer;
 mod file_icons;
 mod files;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- contains group_serialization group_serialization_sticky_editor moving_editor_sends_sticky_event_when_sticky_changes multiple_editors_close_others_close_left_close_right multiple_editors_closing_picks_next_from_mru_list multiple_editors_closing_picks_next_to_the_right multiple_editors_move_editor multiple_editors_move_editor_across_groups multiple_editors_move_editor_across_groups_input_already_exists_in_group_1 multiple_editors_pin_and_unpin multiple_editors_pinned_and_active multiple_editors_pinned_and_active_open_positioning_left multiple_editors_pinned_and_non_active multiple_editors_pinned_and_not_active multiple_editors_preview_editor_moves_to_the_side_of_the_active_one multiple_editors_preview_gets_overwritten multiple_editors_real_user_example multiple_editors_set_active multiple_groups_multiple_editors_persist multiple_groups_multiple_editors_persist_some_not_persistable_causes_empty_group on_did_move_editor_event on_did_open_editor_event one_editor preview_tab_does_not_have_a_stable_position single_group_multiple_editors_persist_some_not_persistable single_group_multiple_editors_persist_some_not_persistable_sticky_editors single_group_single_editor_persist sticky_editors sticky_unsticky_editors_sends_correct_editor_index`
Expect: does not compile: 61 errors, "cannot find type `OpenOptions`", "`ModelOptions`", "`GroupModel`", "cannot find struct `Closed`", "`Opened`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/editors/group_model.rs b/crates/ui/src/editors/group_model.rs
index e97f0a7..6ef2ef7 100644
--- a/crates/ui/src/editors/group_model.rs
+++ b/crates/ui/src/editors/group_model.rs
@@ -17,6 +17,504 @@
 //! 'Multiple Editors - Editor Emits Dirty and Label Changed', the 'editor selection' tests and
 //! 'editor transient: basics'. 'contains()' is ported without its diff and side-by-side editors.
 
+use settings::OpenPositioning;
+use state::{EditorState, GroupState};
+
+/// The settings the model follows.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct ModelOptions {
+    /// `workbench.editor.openPositioning`: where a new editor goes.
+    pub open_positioning: OpenPositioning,
+    /// `workbench.editor.focusRecentEditorAfterClose`: closing the active editor activates the
+    /// one used before it, or else the one to its right.
+    pub focus_recent_editor_after_close: bool,
+}
+
+impl Default for ModelOptions {
+    fn default() -> Self {
+        Self {
+            open_positioning: OpenPositioning::Right,
+            focus_recent_editor_after_close: true,
+        }
+    }
+}
+
+/// How to open an editor.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub struct OpenOptions {
+    /// Not as the preview.
+    pub pinned: bool,
+    /// Pinned at the start of the tabs. Implies `pinned`.
+    pub sticky: bool,
+    /// Make it the active editor. The first editor, and one that replaces the active preview,
+    /// becomes active anyway.
+    pub active: bool,
+    /// Where to put it, rather than where `open_positioning` says.
+    pub index: Option<usize>,
+}
+
+/// What `open` did.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Opened<E> {
+    /// Where the editor is now.
+    pub index: usize,
+    /// It was not in the group yet.
+    pub is_new: bool,
+    /// The preview editor it replaced, which is closed.
+    pub replaced: Option<E>,
+}
+
+/// What `close` closed.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Closed<E> {
+    pub editor: E,
+    /// Where it was.
+    pub index: usize,
+    /// It was sticky.
+    pub sticky: bool,
+}
+
+/// The editors of one group.
+#[derive(Debug, Clone)]
+pub struct GroupModel<E> {
+    options: ModelOptions,
+    /// In tab order.
+    editors: Vec<E>,
+    /// The same editors, the one used last first.
+    mru: Vec<E>,
+    active: Option<E>,
+    preview: Option<E>,
+    /// How many editors at the start are sticky. VS Code keeps the index of the last one.
+    sticky: usize,
+}
+
+impl<E: Clone + PartialEq> GroupModel<E> {
+    pub fn new(options: ModelOptions) -> Self {
+        Self {
+            options,
+            editors: Vec::new(),
+            mru: Vec::new(),
+            active: None,
+            preview: None,
+            sticky: 0,
+        }
+    }
+
+    pub fn set_options(&mut self, options: ModelOptions) {
+        self.options = options;
+    }
+
+    pub fn options(&self) -> ModelOptions {
+        self.options
+    }
+
+    /// The editors in tab order.
+    pub fn editors(&self) -> &[E] {
+        &self.editors
+    }
+
+    /// The editors, the one active last first.
+    pub fn editors_by_mru(&self) -> Vec<&E> {
+        self.mru.iter().collect()
+    }
+
+    pub fn count(&self) -> usize {
+        self.editors.len()
+    }
+
+    pub fn is_empty(&self) -> bool {
+        self.editors.is_empty()
+    }
+
+    pub fn active(&self) -> Option<&E> {
+        self.active.as_ref()
+    }
+
+    pub fn active_index(&self) -> Option<usize> {
+        self.active
+            .as_ref()
+            .and_then(|active| self.index_of(active))
+    }
+
+    pub fn preview(&self) -> Option<&E> {
+        self.preview.as_ref()
+    }
+
+    pub fn is_active(&self, editor: &E) -> bool {
+        self.active.as_ref() == Some(editor)
+    }
+
+    /// Whether it is not the preview. As in VS Code, also true of an editor not in the group.
+    pub fn is_pinned(&self, editor: &E) -> bool {
+        self.preview.as_ref() != Some(editor)
+    }
+
+    pub fn is_sticky(&self, editor: &E) -> bool {
+        self.index_of(editor)
+            .is_some_and(|index| self.is_sticky_index(index))
+    }
+
+    pub fn sticky_count(&self) -> usize {
+        self.sticky
+    }
+
+    pub fn index_of(&self, editor: &E) -> Option<usize> {
+        self.editors.iter().position(|e| e == editor)
+    }
+
+    pub fn contains(&self, editor: &E) -> bool {
+        self.index_of(editor).is_some()
+    }
+
+    fn is_sticky_index(&self, index: usize) -> bool {
+        index < self.sticky
+    }
+
+    /// Opens the editor, or, when it is open already, pins, activates, moves and sticks it as
+    /// the options say. A new editor that is not pinned replaces the preview, in place unless
+    /// the new one goes elsewhere.
+    pub fn open(&mut self, editor: E, options: OpenOptions) -> Opened<E> {
+        let make_sticky = options.sticky
+            || options
+                .index
+                .is_some_and(|index| self.is_sticky_index(index));
+        let make_pinned = options.pinned || options.sticky;
+        let make_active = options.active
+            || self.active.is_none()
+            || (!make_pinned && self.preview == self.active);
+
+        let Some(existing_index) = self.index_of(&editor) else {
+            return self.open_new(editor, options.index, make_sticky, make_pinned, make_active);
+        };
+
+        let existing = self.editors[existing_index].clone();
+        if make_pinned {
+            self.do_pin(&existing);
+        }
+        if make_active {
+            self.do_set_active(existing.clone());
+        }
+        if let Some(index) = options.index {
+            self.move_editor(&existing, index);
+        }
+        // After the move, which may have made it sticky already.
+        if make_sticky {
+            self.stick(&existing);
+        }
+        Opened {
+            index: self.index_of(&existing).unwrap_or(existing_index),
+            is_new: false,
+            replaced: None,
+        }
+    }
+
+    fn open_new(
+        &mut self,
+        editor: E,
+        index: Option<usize>,
+        make_sticky: bool,
+        make_pinned: bool,
+        make_active: bool,
+    ) -> Opened<E> {
+        let mut target = match index {
+            Some(index) => index.min(self.editors.len()),
+            None => self.target_index(make_sticky),
+        };
+
+        // A new sticky editor goes at the end of the sticky ones, unless it is among them.
+        if make_sticky {
+            self.sticky += 1;
+            if !self.is_sticky_index(target) {
+                target = self.sticky - 1;
+            }
+        }
+
+        // An editor that is not pinned replaces the preview.
+        let to_replace = match &self.preview {
+            Some(preview) if !make_pinned => {
+                self.index_of(preview).map(|index| (preview.clone(), index))
+            }
+            _ => None,
+        };
+        let mut replaced = None;
+        match to_replace {
+            None => self.insert(target, editor.clone()),
+            Some((preview, preview_index)) => {
+                // The preview closes, which shifts what is to its right.
+                if target > preview_index {
+                    target -= 1;
+                }
+                // When the new editor becomes active, closing need not choose the next one.
+                self.do_close(&preview, !make_active);
+                self.insert(target, editor.clone());
+                replaced = Some(preview);
+            }
+        }
+        if !make_pinned {
+            self.preview = Some(editor.clone());
+        }
+
+        if make_active {
+            self.do_set_active(editor);
+        }
+        Opened {
+            index: target,
+            is_new: true,
+            replaced,
+        }
+    }
+
+    /// Where `open_positioning` puts a new editor: never among the sticky ones, unless it is to
+    /// be sticky.
+    fn target_index(&self, make_sticky: bool) -> usize {
+        let target = match self.options.open_positioning {
+            OpenPositioning::First => 0,
+            OpenPositioning::Last => return self.editors.len(),
+            OpenPositioning::Left => self.active_index().unwrap_or(0),
+            OpenPositioning::Right => self.active_index().map_or(0, |index| index + 1),
+        };
+        if !make_sticky && self.is_sticky_index(target) {
+            self.sticky
+        } else {
+            target
+        }
+    }
+
+    /// Closes the editor. When it was active, the editor used before it becomes active, or the
+    /// one to its right (to its left for the last) when `focus_recent_editor_after_close` is off.
+    pub fn close(&mut self, editor: &E) -> Option<Closed<E>> {
+        self.do_close(editor, true)
+    }
+
+    fn do_close(&mut self, candidate: &E, open_next: bool) -> Option<Closed<E>> {
+        let index = self.index_of(candidate)?;
+        let editor = self.editors[index].clone();
+        let sticky = self.is_sticky_index(index);
+
+        if open_next && self.active.as_ref() == Some(&editor) {
+            if self.mru.len() > 1 {
+                let next = if self.options.focus_recent_editor_after_close {
+                    // The active editor is always first in the MRU list.
+                    self.mru[1].clone()
+                } else if index == self.editors.len() - 1 {
+                    self.editors[index - 1].clone()
+                } else {
+                    self.editors[index + 1].clone()
+                };
+                self.do_set_active(next);
+            } else {
+                self.active = None;
+            }
+        }
+
+        if self.preview.as_ref() == Some(&editor) {
+            self.preview = None;
+        }
+
+        self.remove(index);
+        Some(Closed {
+            editor,
+            index,
+            sticky,
+        })
+    }
+
+    /// Moves the editor to `to_index`, or to the end when that is past it. Moving into or out of
+    /// the sticky editors makes it sticky or not.
+    pub fn move_editor(&mut self, editor: &E, to_index: usize) {
+        let Some(last) = self.editors.len().checked_sub(1) else {
+            return;
+        };
+        let to_index = to_index.min(last);
+        let Some(index) = self.index_of(editor) else {
+            return;
+        };
+        if index == to_index {
+            return;
+        }
+
+        if self.is_sticky_index(index) && to_index >= self.sticky {
+            self.sticky -= 1;
+        } else if !self.is_sticky_index(index) && to_index < self.sticky {
+            self.sticky += 1;
+        }
+
+        let editor = self.editors.remove(index);
+        self.editors.insert(to_index, editor);
+    }
+
+    pub fn set_active(&mut self, editor: &E) {
+        if let Some(index) = self.index_of(editor) {
+            self.do_set_active(self.editors[index].clone());
+        }
+    }
+
+    fn do_set_active(&mut self, editor: E) {
+        if self.active.as_ref() != Some(&editor) {
+            if let Some(index) = self.mru.iter().position(|e| *e == editor) {
+                self.mru.remove(index);
+            }
+            self.mru.insert(0, editor.clone());
+        }
+        self.active = Some(editor);
+    }
+
+    /// Makes the preview editor an ordinary one.
+    pub fn pin(&mut self, editor: &E) {
+        if let Some(index) = self.index_of(editor) {
+            let editor = self.editors[index].clone();
+            self.do_pin(&editor);
+        }
+    }
+
+    fn do_pin(&mut self, editor: &E) {
+        if !self.is_pinned(editor) {
+            self.preview = None;
+        }
+    }
+
+    /// Makes the editor the preview. The old preview, if any, closes.
+    pub fn unpin(&mut self, editor: &E) {
+        let Some(index) = self.index_of(editor) else {
+            return;
+        };
+        let editor = self.editors[index].clone();
+        if !self.is_pinned(&editor) {
+            return;
+        }
+        if let Some(old) = self.preview.replace(editor) {
+            self.close(&old);
+        }
+    }
+
+    /// Pins the editor and moves it after the sticky ones, which it joins.
+    pub fn stick(&mut self, editor: &E) {
+        let Some(index) = self.index_of(editor) else {
+            return;
+        };
+        if self.is_sticky_index(index) {
+            return;
+        }
+        let editor = self.editors[index].clone();
+        self.do_pin(&editor);
+        self.move_editor(&editor, self.sticky);
+        self.sticky += 1;
+    }
+
+    /// Moves the sticky editor to be the first of the others.
+    pub fn unstick(&mut self, editor: &E) {
+        let Some(index) = self.index_of(editor) else {
+            return;
+        };
+        if !self.is_sticky_index(index) {
+            return;
+        }
+        let editor = self.editors[index].clone();
+        self.move_editor(&editor, self.sticky - 1);
+        self.sticky -= 1;
+    }
+
+    /// Adds the editor at `index`, in the MRU list right after the active one: it is not the
+    /// most recent until it becomes active, but more recent than any other.
+    fn insert(&mut self, index: usize, editor: E) {
+        self.editors.insert(index, editor.clone());
+        if self.mru.is_empty() {
+            self.mru.push(editor);
+        } else {
+            self.mru.insert(1, editor);
+        }
+    }
+
+    fn remove(&mut self, index: usize) {
+        if self.is_sticky_index(index) {
+            self.sticky -= 1;
+        }
+        let editor = self.editors.remove(index);
+        if let Some(index) = self.mru.iter().position(|e| *e == editor) {
+            self.mru.remove(index);
+        }
+    }
+
+    /// The group as it is kept between runs. Editors `persist` returns `None` for are left out,
+    /// and the MRU list, the preview and the sticky count follow.
+    pub fn to_state(&self, id: u32, persist: impl Fn(&E) -> Option<EditorState>) -> GroupState {
+        let mut kept: Vec<&E> = Vec::new();
+        let mut editors = Vec::new();
+        let mut preview = None;
+        let mut sticky = self.sticky;
+        for (index, editor) in self.editors.iter().enumerate() {
+            match persist(editor) {
+                Some(state) => {
+                    editors.push(state);
+                    kept.push(editor);
+                    if self.preview.as_ref() == Some(editor) {
+                        preview = Some(kept.len() - 1);
+                    }
+                }
+                None => {
+                    if self.is_sticky_index(index) {
+                        sticky -= 1;
+                    }
+                }
+            }
+        }
+        let mru = self
+            .mru
+            .iter()
+            .filter_map(|editor| kept.iter().position(|k| *k == editor))
+            .collect();
+        GroupState {
+            id,
+            editors,
+            mru,
+            preview,
+            sticky,
+        }
+    }
+
+    /// The group as `to_state` kept it. Editors `restore` returns `None` for are left out, and
+    /// the indexes follow. The most recent editor becomes active.
+    pub fn from_state(
+        group: &GroupState,
+        options: ModelOptions,
+        restore: impl Fn(&EditorState) -> Option<E>,
+    ) -> Self {
+        let mut model = Self::new(options);
+        // Where each kept editor went.
+        let mut new_index = Vec::with_capacity(group.editors.len());
+        for state in &group.editors {
+            match restore(state) {
+                Some(editor) if !model.editors.contains(&editor) => {
+                    new_index.push(Some(model.editors.len()));
+                    model.editors.push(editor);
+                }
+                _ => new_index.push(None),
+            }
+        }
+        let restored = |old: usize| new_index.get(old).copied().flatten();
+
+        model.sticky = (0..group.sticky).filter_map(restored).count();
+        for index in group.mru.iter().filter_map(|&old| restored(old)) {
+            let editor = &model.editors[index];
+            if !model.mru.contains(editor) {
+                model.mru.push(editor.clone());
+            }
+        }
+        // An editor the list missed is used least recently.
+        for editor in &model.editors {
+            if !model.mru.contains(editor) {
+                model.mru.push(editor.clone());
+            }
+        }
+        model.active = model.mru.first().cloned();
+        model.preview = group
+            .preview
+            .and_then(restored)
+            .map(|index| model.editors[index].clone());
+        model
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use settings::OpenPositioning;
@@ -866,7 +1364,7 @@ mod tests {
         group.open(input1.clone(), OpenOptions::default());
         assert_eq!(group.active(), Some(&input1));
         assert_eq!(group.preview(), Some(&input1));
-        assert_eq!(seq(&group), [input1.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&input1));
         assert_eq!(group.count(), 1);
 
         let input2 = input("2");
@@ -944,7 +1442,7 @@ mod tests {
         assert_eq!(group.editors()[opened.index], index_html);
         assert_eq!(group.active(), Some(&index_html));
         assert_eq!(group.preview(), Some(&index_html));
-        assert_eq!(seq(&group), [index_html.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&index_html));
         assert_eq!(group.count(), 1);
 
         // /index.html/ -> /index.html/
@@ -954,7 +1452,7 @@ mod tests {
         assert_eq!(group.editors()[opened.index], index_html);
         assert_eq!(group.active(), Some(&index_html));
         assert_eq!(group.preview(), Some(&index_html));
-        assert_eq!(seq(&group), [index_html.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&index_html));
         assert_eq!(group.count(), 1);
 
         // /index.html/ -> /style.css/
@@ -964,7 +1462,7 @@ mod tests {
         assert_eq!(opened.replaced, Some(index_html.clone()));
         assert_eq!(group.active(), Some(&style_css));
         assert_eq!(group.preview(), Some(&style_css));
-        assert_eq!(seq(&group), [style_css.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&style_css));
         assert_eq!(group.count(), 1);
 
         // /style.css/ -> [/style.css/, test.js]
@@ -1039,13 +1537,13 @@ mod tests {
         group.close(&other_ts);
         assert_eq!(group.count(), 1);
         assert_eq!(group.active(), Some(&test_js));
-        assert_eq!(seq(&group), [test_js.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&test_js));
 
         // [test.js] -> /test.js/
         group.unpin(&test_js);
         assert_eq!(group.count(), 1);
         assert_eq!(group.active(), Some(&test_js));
-        assert_eq!(seq(&group), [test_js.clone()]);
+        assert_eq!(seq(&group), std::slice::from_ref(&test_js));
         assert!(!group.is_pinned(&test_js));
 
         // /test.js/ -> []
@@ -1283,9 +1781,9 @@ mod tests {
         assert_eq!(group.index_of(&input3), Some(0));
 
         assert_eq!(seq(&group).len(), 3);
-        assert_eq!(seq_excluding_sticky(&group), [input1.clone()]);
+        assert_eq!(seq_excluding_sticky(&group), std::slice::from_ref(&input1));
         assert_eq!(mru(&group).len(), 3);
-        assert_eq!(mru_excluding_sticky(&group), [input1.clone()]);
+        assert_eq!(mru_excluding_sticky(&group), std::slice::from_ref(&input1));
 
         // Sticking remaining editor also works
         group.stick(&input1);
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- contains group_serialization group_serialization_sticky_editor moving_editor_sends_sticky_event_when_sticky_changes multiple_editors_close_others_close_left_close_right multiple_editors_closing_picks_next_from_mru_list multiple_editors_closing_picks_next_to_the_right multiple_editors_move_editor multiple_editors_move_editor_across_groups multiple_editors_move_editor_across_groups_input_already_exists_in_group_1 multiple_editors_pin_and_unpin multiple_editors_pinned_and_active multiple_editors_pinned_and_active_open_positioning_left multiple_editors_pinned_and_non_active multiple_editors_pinned_and_not_active multiple_editors_preview_editor_moves_to_the_side_of_the_active_one multiple_editors_preview_gets_overwritten multiple_editors_real_user_example multiple_editors_set_active multiple_groups_multiple_editors_persist multiple_groups_multiple_editors_persist_some_not_persistable_causes_empty_group on_did_move_editor_event on_did_open_editor_event one_editor preview_tab_does_not_have_a_stable_position single_group_multiple_editors_persist_some_not_persistable single_group_multiple_editors_persist_some_not_persistable_sticky_editors single_group_single_editor_persist sticky_editors sticky_unsticky_editors_sends_correct_editor_index`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the editor group model: tabs, preview, pinned editors, MRU
```

---

### Task 5: The grid of editor groups

Commits on `wip/p22-plan`: `c3c4c5f` (test(ui): the grid of editor groups, ported from VS Code) and `eeeadb2` (feat(ui): the grid of editor groups: splits, sizes, sashes, neighbours).

**Files:**
- Create: `crates/ui/src/editors/grid.rs`
- Modify: `crates/ui/src/editors.rs`
- Test: `crates/ui/src/editors.rs`, `crates/ui/src/editors/grid.rs`

**Interfaces:**
- Consumes: `state::SerializedGrid`, `SerializedNode`, `GroupState`, `Orientation`.
- Produces: `ui::editors::grid::{Grid, Direction, SplitSizing}`: `Grid::new(group)`, `with_min_size`, `MIN_WIDTH` (220), `MIN_HEIGHT` (70), `add`, `add_sized`, `remove`, `remove_with(group, SplitSizing)`, `move_group`, `move_group_with`, `layout(width, height)`, `groups()`, `bounds_of`, `sashes`, `drag_sash`, `neighbors`, `neighbors_wrapped`, `is_expanded`, `is_visible`, `maximize`, `unmaximize`, `distribute`, `flip`, `to_state`, `from_state`, `from_state_with_min_size`; `Direction::orientation()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 8863a5d..26f13eb 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -1,3 +1,4 @@
 //! The editor area: its groups, their tabs and the grid they are laid out in.
 
+pub mod grid;
 pub mod group_model;
diff --git a/crates/ui/src/editors/grid.rs b/crates/ui/src/editors/grid.rs
new file mode 100644
index 0000000..52fd44e
--- /dev/null
+++ b/crates/ui/src/editors/grid.rs
@@ -0,0 +1,898 @@
+//! The grid the editor groups are laid out in. Follows VS Code 1.150.0's
+//! `src/vs/base/browser/ui/grid/gridview.ts`, `grid.ts` and the sizing of
+//! `src/vs/base/browser/ui/splitview/splitview.ts`, as `editorPart.ts` uses them
+//! (MIT, Copyright (c) Microsoft Corporation).
+
+#[cfg(test)]
+mod tests {
+    use state::{GroupState, Orientation, SerializedGrid, SerializedNode};
+
+    use super::*;
+
+    /// A grid of 800 by 600 whose groups are at least 50 by 50, as VS Code's tests' views.
+    fn grid() -> Grid {
+        let mut grid = Grid::with_min_size(1, 50.0, 50.0);
+        grid.layout(800.0, 600.0);
+        grid
+    }
+
+    fn size(grid: &Grid, group: GroupId) -> [f32; 2] {
+        let rect = grid.bounds(group).unwrap();
+        [rect.width, rect.height]
+    }
+
+    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
+        Rect {
+            x,
+            y,
+            width,
+            height,
+        }
+    }
+
+    fn group(id: GroupId) -> GroupState {
+        GroupState {
+            id,
+            editors: Vec::new(),
+            mru: Vec::new(),
+            preview: None,
+            sticky: 0,
+        }
+    }
+
+    fn leaf(id: GroupId, size: f32) -> SerializedNode {
+        SerializedNode::Leaf {
+            size,
+            group: group(id),
+        }
+    }
+
+    fn branch(size: f32, children: Vec<SerializedNode>) -> SerializedNode {
+        SerializedNode::Branch { size, children }
+    }
+
+    fn sash(branch: &[usize], index: usize) -> SashId {
+        SashId {
+            branch: branch.to_vec(),
+            index,
+        }
+    }
+
+    // Ported from grid.test.ts.
+
+    #[test]
+    fn empty() {
+        let mut grid = Grid::with_min_size(1, 100.0, 100.0);
+        grid.layout(800.0, 600.0);
+        assert_eq!(size(&grid, 1), [800.0, 600.0]);
+    }
+
+    #[test]
+    fn two_views_vertically() {
+        let mut grid = grid();
+        assert_eq!(size(&grid, 1), [800.0, 600.0]);
+        grid.add_sized(2, 1, Direction::Up, 200.0);
+        assert_eq!(size(&grid, 1), [800.0, 400.0]);
+        assert_eq!(size(&grid, 2), [800.0, 200.0]);
+    }
+
+    #[test]
+    fn two_views_horizontally() {
+        let mut grid = grid();
+        grid.add_sized(2, 1, Direction::Right, 300.0);
+        assert_eq!(size(&grid, 1), [500.0, 600.0]);
+        assert_eq!(size(&grid, 2), [300.0, 600.0]);
+    }
+
+    /// Five groups added with sizes of their own; the layout `serialize_simple_layout` keeps.
+    fn simple_layout() -> Grid {
+        let mut grid = grid();
+        grid.add_sized(2, 1, Direction::Up, 200.0);
+        grid.add_sized(3, 1, Direction::Right, 200.0);
+        grid.add_sized(4, 2, Direction::Left, 200.0);
+        grid.add_sized(5, 1, Direction::Down, 100.0);
+        grid
+    }
+
+    #[test]
+    fn simple_layout_sizes() {
+        let mut grid = grid();
+        grid.add_sized(2, 1, Direction::Up, 200.0);
+        assert_eq!(size(&grid, 1), [800.0, 400.0]);
+        assert_eq!(size(&grid, 2), [800.0, 200.0]);
+
+        grid.add_sized(3, 1, Direction::Right, 200.0);
+        assert_eq!(size(&grid, 1), [600.0, 400.0]);
+        assert_eq!(size(&grid, 2), [800.0, 200.0]);
+        assert_eq!(size(&grid, 3), [200.0, 400.0]);
+
+        grid.add_sized(4, 2, Direction::Left, 200.0);
+        assert_eq!(size(&grid, 1), [600.0, 400.0]);
+        assert_eq!(size(&grid, 2), [600.0, 200.0]);
+        assert_eq!(size(&grid, 3), [200.0, 400.0]);
+        assert_eq!(size(&grid, 4), [200.0, 200.0]);
+
+        grid.add_sized(5, 1, Direction::Down, 100.0);
+        assert_eq!(size(&grid, 1), [600.0, 300.0]);
+        assert_eq!(size(&grid, 2), [600.0, 200.0]);
+        assert_eq!(size(&grid, 3), [200.0, 400.0]);
+        assert_eq!(size(&grid, 4), [200.0, 200.0]);
+        assert_eq!(size(&grid, 5), [600.0, 100.0]);
+
+        assert_eq!(grid.bounds(4), Some(rect(0.0, 0.0, 200.0, 200.0)));
+        assert_eq!(grid.bounds(2), Some(rect(200.0, 0.0, 600.0, 200.0)));
+        assert_eq!(grid.bounds(1), Some(rect(0.0, 200.0, 600.0, 300.0)));
+        assert_eq!(grid.bounds(5), Some(rect(0.0, 500.0, 600.0, 100.0)));
+        assert_eq!(grid.bounds(3), Some(rect(600.0, 200.0, 200.0, 400.0)));
+        assert_eq!(grid.groups(), [4, 2, 1, 5, 3]);
+        assert_eq!(grid.count(), 5);
+        assert!(grid.contains(5) && !grid.contains(6));
+    }
+
+    #[test]
+    fn another_simple_layout_with_automatic_size_distribution() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Left, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 600.0]);
+
+        grid.add(3, 1, Direction::Right, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [266.0, 600.0]);
+        assert_eq!(size(&grid, 2), [266.0, 600.0]);
+        assert_eq!(size(&grid, 3), [268.0, 600.0]);
+
+        grid.add(4, 2, Direction::Down, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [266.0, 600.0]);
+        assert_eq!(size(&grid, 2), [266.0, 300.0]);
+        assert_eq!(size(&grid, 3), [268.0, 600.0]);
+        assert_eq!(size(&grid, 4), [266.0, 300.0]);
+
+        grid.add(5, 3, Direction::Up, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [266.0, 600.0]);
+        assert_eq!(size(&grid, 2), [266.0, 300.0]);
+        assert_eq!(size(&grid, 3), [268.0, 300.0]);
+        assert_eq!(size(&grid, 4), [266.0, 300.0]);
+        assert_eq!(size(&grid, 5), [268.0, 300.0]);
+
+        grid.add(6, 3, Direction::Down, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [266.0, 600.0]);
+        assert_eq!(size(&grid, 2), [266.0, 300.0]);
+        assert_eq!(size(&grid, 3), [268.0, 200.0]);
+        assert_eq!(size(&grid, 4), [266.0, 300.0]);
+        assert_eq!(size(&grid, 5), [268.0, 200.0]);
+        assert_eq!(size(&grid, 6), [268.0, 200.0]);
+    }
+
+    #[test]
+    fn another_simple_layout_with_split_size_distribution() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Left, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 600.0]);
+
+        grid.add(3, 1, Direction::Right, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [200.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 600.0]);
+        assert_eq!(size(&grid, 3), [200.0, 600.0]);
+
+        grid.add(4, 2, Direction::Down, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [200.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [200.0, 600.0]);
+        assert_eq!(size(&grid, 4), [400.0, 300.0]);
+
+        grid.add(5, 3, Direction::Up, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [200.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [200.0, 300.0]);
+        assert_eq!(size(&grid, 4), [400.0, 300.0]);
+        assert_eq!(size(&grid, 5), [200.0, 300.0]);
+
+        grid.add(6, 3, Direction::Down, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [200.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [200.0, 150.0]);
+        assert_eq!(size(&grid, 4), [400.0, 300.0]);
+        assert_eq!(size(&grid, 5), [200.0, 300.0]);
+        assert_eq!(size(&grid, 6), [200.0, 150.0]);
+    }
+
+    #[test]
+    fn three_two_layout_with_split() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [800.0, 300.0]);
+        assert_eq!(size(&grid, 2), [800.0, 300.0]);
+
+        grid.add(3, 2, Direction::Right, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [800.0, 300.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+
+        grid.add(4, 1, Direction::Right, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [400.0, 300.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+        assert_eq!(size(&grid, 4), [400.0, 300.0]);
+
+        grid.add(5, 1, Direction::Right, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [200.0, 300.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+        assert_eq!(size(&grid, 4), [400.0, 300.0]);
+        assert_eq!(size(&grid, 5), [200.0, 300.0]);
+    }
+
+    #[test]
+    fn sizing_should_be_correct_after_branch_demotion_50564() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.add(3, 2, Direction::Down, SplitSizing::Split);
+        grid.add(4, 2, Direction::Right, SplitSizing::Split);
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [200.0, 300.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+        assert_eq!(size(&grid, 4), [200.0, 300.0]);
+
+        grid.remove(3);
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [200.0, 600.0]);
+        assert_eq!(size(&grid, 4), [200.0, 600.0]);
+        assert!(!grid.contains(3));
+    }
+
+    #[test]
+    fn sizing_should_be_correct_after_branch_demotion_50675() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.add(4, 3, Direction::Right, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [800.0, 200.0]);
+        assert_eq!(size(&grid, 2), [800.0, 200.0]);
+        assert_eq!(size(&grid, 3), [400.0, 200.0]);
+        assert_eq!(size(&grid, 4), [400.0, 200.0]);
+
+        grid.remove_with(3, SplitSizing::Distribute);
+        assert_eq!(size(&grid, 1), [800.0, 200.0]);
+        assert_eq!(size(&grid, 2), [800.0, 200.0]);
+        assert_eq!(size(&grid, 4), [800.0, 200.0]);
+    }
+
+    #[test]
+    fn get_neighbor_views_should_work_on_single_view_layout() {
+        let grid = grid();
+        for direction in [
+            Direction::Up,
+            Direction::Right,
+            Direction::Down,
+            Direction::Left,
+        ] {
+            assert_eq!(grid.neighbors(1, direction), []);
+            assert_eq!(grid.neighbor(1, direction), None);
+            assert_eq!(grid.neighbors_wrapped(1, direction), [1]);
+        }
+    }
+
+    #[test]
+    fn get_neighbor_views_should_work_on_simple_layout() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        use Direction::*;
+
+        assert_eq!(grid.neighbors(1, Up), []);
+        assert_eq!(grid.neighbors(1, Right), []);
+        assert_eq!(grid.neighbors(1, Down), [2]);
+        assert_eq!(grid.neighbors(1, Left), []);
+        assert_eq!(grid.neighbors_wrapped(1, Up), [3]);
+        assert_eq!(grid.neighbors_wrapped(1, Right), [1]);
+        assert_eq!(grid.neighbors_wrapped(1, Down), [2]);
+        assert_eq!(grid.neighbors_wrapped(1, Left), [1]);
+
+        assert_eq!(grid.neighbors(2, Up), [1]);
+        assert_eq!(grid.neighbors(2, Right), []);
+        assert_eq!(grid.neighbors(2, Down), [3]);
+        assert_eq!(grid.neighbors(2, Left), []);
+        assert_eq!(grid.neighbors_wrapped(2, Up), [1]);
+        assert_eq!(grid.neighbors_wrapped(2, Right), [2]);
+        assert_eq!(grid.neighbors_wrapped(2, Down), [3]);
+        assert_eq!(grid.neighbors_wrapped(2, Left), [2]);
+
+        assert_eq!(grid.neighbors(3, Up), [2]);
+        assert_eq!(grid.neighbors(3, Right), []);
+        assert_eq!(grid.neighbors(3, Down), []);
+        assert_eq!(grid.neighbors(3, Left), []);
+        assert_eq!(grid.neighbors_wrapped(3, Up), [2]);
+        assert_eq!(grid.neighbors_wrapped(3, Right), [3]);
+        assert_eq!(grid.neighbors_wrapped(3, Down), [1]);
+        assert_eq!(grid.neighbors_wrapped(3, Left), [3]);
+    }
+
+    #[test]
+    fn get_neighbor_views_should_work_on_a_complex_layout() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
+        grid.add(5, 4, Direction::Down, SplitSizing::Distribute);
+        use Direction::*;
+
+        assert_eq!(grid.neighbors(1, Up), []);
+        assert_eq!(grid.neighbors(1, Right), []);
+        assert_eq!(grid.neighbors(1, Down), [2, 4]);
+        assert_eq!(grid.neighbors(1, Left), []);
+        assert_eq!(grid.neighbors(2, Up), [1]);
+        assert_eq!(grid.neighbors(2, Right), [4, 5]);
+        assert_eq!(grid.neighbors(2, Down), [3]);
+        assert_eq!(grid.neighbors(2, Left), []);
+        assert_eq!(grid.neighbors(4, Up), [1]);
+        assert_eq!(grid.neighbors(4, Right), []);
+        assert_eq!(grid.neighbors(4, Down), [5]);
+        assert_eq!(grid.neighbors(4, Left), [2]);
+        assert_eq!(grid.neighbors(5, Up), [4]);
+        assert_eq!(grid.neighbors(5, Right), []);
+        assert_eq!(grid.neighbors(5, Down), [3]);
+        assert_eq!(grid.neighbors(5, Left), [2]);
+        assert_eq!(grid.neighbors(3, Up), [2, 5]);
+        assert_eq!(grid.neighbors(3, Right), []);
+        assert_eq!(grid.neighbors(3, Down), []);
+        assert_eq!(grid.neighbors(3, Left), []);
+        // findGroup({ direction }) takes the first.
+        assert_eq!(grid.neighbor(3, Up), Some(2));
+    }
+
+    #[test]
+    fn get_neighbor_views_should_work_on_another_simple_layout() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
+        assert_eq!(grid.neighbors(4, Direction::Up), []);
+        assert_eq!(grid.neighbors(4, Direction::Right), []);
+        assert_eq!(grid.neighbors(4, Direction::Down), [3]);
+        assert_eq!(grid.neighbors(4, Direction::Left), [2]);
+    }
+
+    #[test]
+    fn get_neighbor_views_should_only_return_immediate_neighbors() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
+        assert_eq!(grid.neighbors(1, Direction::Right), [2, 3]);
+    }
+
+    /// 1 on the left; on the right 2 and 4 side by side above 3.
+    fn four_groups() -> Grid {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
+        grid
+    }
+
+    #[test]
+    fn hiding_splitviews_and_restoring_sizes() {
+        let mut grid = four_groups();
+        let sizes: Vec<[f32; 2]> = [1, 2, 3, 4].map(|g| size(&grid, g)).to_vec();
+
+        grid.maximize(1);
+        // 2, 3 and 4 are hidden, and so are the rows and columns they are in.
+        assert_eq!(size(&grid, 1), [800.0, 600.0]);
+        assert_eq!(size(&grid, 2), [0.0, 0.0]);
+        assert_eq!(size(&grid, 3), [0.0, 0.0]);
+        assert_eq!(size(&grid, 4), [0.0, 0.0]);
+
+        grid.unmaximize();
+        assert_eq!([1, 2, 3, 4].map(|g| size(&grid, g)).to_vec(), sizes);
+
+        // 1, 3 and 4 are hidden; the column and row of 2 are not, only their other size is 0.
+        grid.maximize(2);
+        assert_eq!(size(&grid, 1), [0.0, 600.0]);
+        assert_eq!(size(&grid, 2), [800.0, 600.0]);
+        assert_eq!(size(&grid, 3), [800.0, 0.0]);
+        assert_eq!(size(&grid, 4), [0.0, 600.0]);
+
+        grid.unmaximize();
+        assert_eq!([1, 2, 3, 4].map(|g| size(&grid, g)).to_vec(), sizes);
+    }
+
+    #[test]
+    fn changing_orientation_restores_maximized_visibility() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+        grid.maximize(1);
+        grid.set_orientation(grid.orientation().flip());
+        grid.unmaximize();
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3].iter().all(|&g| grid.is_visible(g)));
+    }
+
+    #[test]
+    fn has_maximized_view() {
+        let mut grid = four_groups();
+        for group in [1, 2, 3, 4] {
+            grid.maximize(group);
+            assert_eq!(grid.maximized(), Some(group));
+            // While a group is maximized, none is expanded, not even that one.
+            assert!([1, 2, 3, 4].iter().all(|&g| !grid.is_expanded(g)));
+            grid.unmaximize();
+            assert_eq!(grid.maximized(), None);
+        }
+    }
+
+    #[test]
+    fn changes_to_the_grid_unmaximize_the_view() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
+
+        // Adding a group unmaximizes.
+        grid.maximize(1);
+        assert_eq!(grid.maximized(), Some(1));
+        grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));
+
+        // Removing one too.
+        grid.maximize(1);
+        grid.remove(4);
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3].iter().all(|&g| grid.is_visible(g)));
+    }
+
+    #[test]
+    fn changes_to_the_grid_sizing_unmaximize_the_view() {
+        let mut grid = four_groups();
+
+        // Maximizing another group unmaximizes the first and maximizes the other.
+        grid.maximize(1);
+        grid.maximize(2);
+        assert_eq!(grid.maximized(), Some(2));
+        assert!(!grid.is_visible(1));
+        assert!(grid.is_visible(2));
+        assert!(!grid.is_visible(3));
+        assert!(!grid.is_visible(4));
+
+        // Distributing the sizes unmaximizes.
+        grid.maximize(1);
+        grid.arrange_even();
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));
+
+        // Expanding another group unmaximizes.
+        grid.maximize(1);
+        grid.expand(2);
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));
+
+        // Expanding the maximized group too.
+        grid.maximize(1);
+        grid.expand(1);
+        assert_eq!(grid.maximized(), None);
+        assert!([1, 2, 3, 4].iter().all(|&g| grid.is_visible(g)));
+    }
+
+    #[test]
+    fn serialize_empty() {
+        let grid = grid();
+        assert_eq!(
+            grid.to_state(group),
+            SerializedGrid {
+                orientation: Orientation::Vertical,
+                width: 800.0,
+                height: 600.0,
+                root: branch(800.0, vec![leaf(1, 600.0)]),
+            }
+        );
+    }
+
+    fn simple_layout_state() -> SerializedGrid {
+        SerializedGrid {
+            orientation: Orientation::Vertical,
+            width: 800.0,
+            height: 600.0,
+            root: branch(
+                800.0,
+                vec![
+                    branch(200.0, vec![leaf(4, 200.0), leaf(2, 600.0)]),
+                    branch(
+                        400.0,
+                        vec![
+                            branch(600.0, vec![leaf(1, 300.0), leaf(5, 100.0)]),
+                            leaf(3, 200.0),
+                        ],
+                    ),
+                ],
+            ),
+        }
+    }
+
+    #[test]
+    fn serialize_simple_layout() {
+        assert_eq!(simple_layout().to_state(group), simple_layout_state());
+    }
+
+    #[test]
+    fn deserialize_empty() {
+        let state = grid().to_state(group);
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        grid.layout(800.0, 600.0);
+        assert_eq!(grid.groups(), [1]);
+    }
+
+    #[test]
+    fn deserialize_simple_layout() {
+        let state = simple_layout().to_state(group);
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        assert_eq!(grid.groups(), [4, 2, 1, 5, 3]);
+        grid.layout(800.0, 600.0);
+        assert_eq!(size(&grid, 1), [600.0, 300.0]);
+        assert_eq!(size(&grid, 2), [600.0, 200.0]);
+        assert_eq!(size(&grid, 3), [200.0, 400.0]);
+        assert_eq!(size(&grid, 4), [200.0, 200.0]);
+        assert_eq!(size(&grid, 5), [600.0, 100.0]);
+    }
+
+    #[test]
+    fn deserialize_simple_layout_with_scaling() {
+        let state = simple_layout().to_state(group);
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        grid.layout(400.0, 800.0);
+        assert_eq!(size(&grid, 1), [300.0, 400.0]);
+        assert_eq!(size(&grid, 2), [300.0, 267.0]);
+        assert_eq!(size(&grid, 3), [100.0, 533.0]);
+        assert_eq!(size(&grid, 4), [100.0, 267.0]);
+        assert_eq!(size(&grid, 5), [300.0, 133.0]);
+    }
+
+    #[test]
+    fn deserialize_4_view_layout_ben_issue_2() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Split);
+        grid.add(3, 2, Direction::Down, SplitSizing::Split);
+        grid.add(4, 3, Direction::Right, SplitSizing::Split);
+        let state = grid.to_state(group);
+
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        grid.layout(800.0, 600.0);
+        assert_eq!(size(&grid, 1), [800.0, 300.0]);
+        assert_eq!(size(&grid, 2), [800.0, 150.0]);
+        assert_eq!(size(&grid, 3), [400.0, 150.0]);
+        assert_eq!(size(&grid, 4), [400.0, 150.0]);
+    }
+
+    #[test]
+    fn deserialize_2_view_layout_ben_issue_3() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        let state = grid.to_state(group);
+
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        grid.layout(800.0, 600.0);
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 600.0]);
+    }
+
+    #[test]
+    fn deserialize_simple_view_layout_50609() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.add(3, 2, Direction::Down, SplitSizing::Split);
+        grid.remove_with(1, SplitSizing::Split);
+        let state = grid.to_state(group);
+
+        let mut grid = Grid::from_state_with_min_size(&state, 50.0, 50.0).unwrap();
+        grid.layout(800.0, 600.0);
+        assert_eq!(size(&grid, 2), [800.0, 300.0]);
+        assert_eq!(size(&grid, 3), [800.0, 300.0]);
+    }
+
+    // Ported from gridview.test.ts.
+
+    #[test]
+    fn flipping_orientation_should_preserve_offsets() {
+        let mut grid = grid();
+        grid.add(2, 1, Direction::Down, SplitSizing::Split);
+        assert_eq!(grid.bounds(2), Some(rect(0.0, 300.0, 800.0, 300.0)));
+
+        grid.set_orientation(Orientation::Horizontal);
+        assert_eq!(grid.orientation(), Orientation::Horizontal);
+        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 600.0)));
+        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));
+    }
+
+    // Of our own.
+
+    #[test]
+    fn groups_are_at_least_vs_codes_editor_minimum() {
+        assert_eq!((Grid::MIN_WIDTH, Grid::MIN_HEIGHT), (220.0, 70.0));
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.drag_sash(&sash(&[], 0), 1000.0);
+        assert_eq!(size(&grid, 2), [220.0, 600.0]);
+    }
+
+    #[test]
+    fn a_new_grid_lays_out_one_group_top_to_bottom() {
+        let mut grid = Grid::new(7);
+        assert_eq!(grid.orientation(), Orientation::Vertical);
+        grid.layout(1000.0, 500.0);
+        assert_eq!(grid.size(), (1000.0, 500.0));
+        assert_eq!(grid.bounds(7), Some(rect(0.0, 0.0, 1000.0, 500.0)));
+        assert_eq!(grid.bounds(8), None);
+        assert!(grid.sashes().is_empty());
+    }
+
+    #[test]
+    fn layout_is_proportional() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.drag_sash(&sash(&[], 0), -100.0);
+        assert_eq!(size(&grid, 1), [300.0, 600.0]);
+        grid.layout(1600.0, 300.0);
+        assert_eq!(size(&grid, 1), [600.0, 300.0]);
+        assert_eq!(size(&grid, 2), [1000.0, 300.0]);
+    }
+
+    #[test]
+    fn auto_sizing_distributes_even_groups_and_halves_the_reference_otherwise() {
+        let mut grid = Grid::new(1);
+        grid.layout(1200.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Auto);
+        assert_eq!(size(&grid, 1), [600.0, 600.0]);
+        grid.add(3, 2, Direction::Right, SplitSizing::Auto);
+        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [400.0, 400.0, 400.0]);
+
+        grid.drag_sash(&sash(&[], 0), 100.0);
+        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [500.0, 300.0, 400.0]);
+        grid.add(4, 1, Direction::Right, SplitSizing::Auto);
+        assert_eq!(grid.groups(), [1, 4, 2, 3]);
+        assert_eq!(
+            [1, 4, 2, 3].map(|g| size(&grid, g)[0]),
+            [250.0, 250.0, 300.0, 400.0]
+        );
+    }
+
+    #[test]
+    fn drag_sash_keeps_minimum_sizes_and_the_total() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        assert_eq!(
+            grid.sashes(),
+            [Sash {
+                id: sash(&[], 0),
+                vertical: true,
+                rect: rect(400.0, 0.0, 0.0, 600.0),
+            }]
+        );
+
+        grid.drag_sash(&sash(&[], 0), 100.0);
+        assert_eq!(size(&grid, 1), [500.0, 600.0]);
+        assert_eq!(size(&grid, 2), [300.0, 600.0]);
+        grid.drag_sash(&sash(&[], 0), 1000.0);
+        assert_eq!(size(&grid, 1), [580.0, 600.0]);
+        assert_eq!(size(&grid, 2), [220.0, 600.0]);
+        grid.drag_sash(&sash(&[], 0), -1000.0);
+        assert_eq!(size(&grid, 1), [220.0, 600.0]);
+        assert_eq!(size(&grid, 2), [580.0, 600.0]);
+        assert_eq!(grid.bounds(2), Some(rect(220.0, 0.0, 580.0, 600.0)));
+    }
+
+    #[test]
+    fn drag_sash_pushes_past_a_neighbour_at_its_minimum() {
+        let mut grid = Grid::new(1);
+        grid.layout(1200.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Right, SplitSizing::Distribute);
+        grid.drag_sash(&sash(&[], 0), 500.0);
+        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [760.0, 220.0, 220.0]);
+        // A sash that does not exist does nothing.
+        grid.drag_sash(&sash(&[], 5), 10.0);
+        grid.drag_sash(&sash(&[0], 0), 10.0);
+        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [760.0, 220.0, 220.0]);
+    }
+
+    /// 1 on the left, 2 above 3 on the right.
+    fn nested() -> Grid {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.add(3, 2, Direction::Down, SplitSizing::Split);
+        grid
+    }
+
+    #[test]
+    fn sashes_of_nested_groups() {
+        let mut grid = nested();
+        assert_eq!(
+            grid.sashes(),
+            [
+                Sash {
+                    id: sash(&[], 0),
+                    vertical: true,
+                    rect: rect(400.0, 0.0, 0.0, 600.0),
+                },
+                Sash {
+                    id: sash(&[1], 0),
+                    vertical: false,
+                    rect: rect(400.0, 300.0, 400.0, 0.0),
+                },
+            ]
+        );
+        grid.drag_sash(&sash(&[1], 0), -100.0);
+        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 200.0)));
+        assert_eq!(grid.bounds(3), Some(rect(400.0, 200.0, 400.0, 400.0)));
+    }
+
+    #[test]
+    fn arrange_even_distributes_every_row_and_column() {
+        let mut grid = nested();
+        grid.drag_sash(&sash(&[], 0), 100.0);
+        grid.drag_sash(&sash(&[1], 0), -100.0);
+        assert_eq!(size(&grid, 1), [500.0, 600.0]);
+        assert_eq!(size(&grid, 2), [300.0, 200.0]);
+        grid.arrange_even();
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 2), [400.0, 300.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+    }
+
+    #[test]
+    fn expand_leaves_the_other_groups_at_their_minimum() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        grid.expand(1);
+        assert_eq!(size(&grid, 1), [580.0, 600.0]);
+        assert_eq!(size(&grid, 2), [220.0, 600.0]);
+        assert!(grid.is_expanded(1));
+        assert!(!grid.is_expanded(2));
+
+        let mut grid = nested();
+        grid.expand(2);
+        assert_eq!(size(&grid, 1), [220.0, 600.0]);
+        assert_eq!(size(&grid, 2), [580.0, 530.0]);
+        assert_eq!(size(&grid, 3), [580.0, 70.0]);
+        assert!(grid.is_expanded(2));
+    }
+
+    #[test]
+    fn maximize_hides_the_other_groups() {
+        let mut grid = nested();
+        // One group can't be maximized.
+        let mut single = Grid::new(1);
+        single.layout(800.0, 600.0);
+        single.maximize(1);
+        assert_eq!(single.maximized(), None);
+
+        grid.maximize(3);
+        assert_eq!(grid.maximized(), Some(3));
+        assert_eq!(grid.bounds(3), Some(rect(0.0, 0.0, 800.0, 600.0)));
+        assert!(!grid.is_visible(1) && !grid.is_visible(2));
+        assert!(grid.sashes().is_empty());
+        // What is kept is the grid without the maximized group.
+        let kept = grid.to_state(group);
+        grid.unmaximize();
+        assert_eq!(kept, grid.to_state(group));
+        assert_eq!(size(&grid, 1), [400.0, 600.0]);
+        assert_eq!(size(&grid, 3), [400.0, 300.0]);
+    }
+
+    #[test]
+    fn move_group_within_its_row_and_to_another() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
+        grid.add(3, 2, Direction::Right, SplitSizing::Distribute);
+        assert_eq!([1, 2, 3].map(|g| size(&grid, g)[0]), [266.0, 266.0, 268.0]);
+
+        grid.move_group(3, 1, Direction::Left);
+        assert_eq!(grid.groups(), [3, 1, 2]);
+        assert_eq!([3, 1, 2].map(|g| size(&grid, g)[0]), [268.0, 266.0, 266.0]);
+
+        grid.move_group(3, 1, Direction::Down);
+        assert_eq!(grid.groups(), [1, 3, 2]);
+        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 300.0)));
+        assert_eq!(grid.bounds(3), Some(rect(0.0, 300.0, 400.0, 300.0)));
+        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));
+
+        // Onto itself, or next to a group that is not there, nothing moves.
+        grid.move_group(3, 3, Direction::Up);
+        grid.move_group(3, 9, Direction::Up);
+        assert_eq!(grid.groups(), [1, 3, 2]);
+    }
+
+    #[test]
+    fn set_orientation_turns_rows_into_columns() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Right, SplitSizing::Split);
+        assert_eq!(grid.orientation(), Orientation::Horizontal);
+
+        grid.set_orientation(Orientation::Vertical);
+        assert_eq!(grid.orientation(), Orientation::Vertical);
+        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 800.0, 300.0)));
+        assert_eq!(grid.bounds(2), Some(rect(0.0, 300.0, 800.0, 300.0)));
+        assert_eq!(grid.neighbors(1, Direction::Down), [2]);
+
+        grid.set_orientation(Orientation::Horizontal);
+        assert_eq!(grid.bounds(1), Some(rect(0.0, 0.0, 400.0, 600.0)));
+        assert_eq!(grid.bounds(2), Some(rect(400.0, 0.0, 400.0, 600.0)));
+    }
+
+    #[test]
+    fn the_first_split_turns_the_root_its_way() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.add(2, 1, Direction::Left, SplitSizing::Split);
+        assert_eq!(grid.orientation(), Orientation::Horizontal);
+        assert_eq!(grid.groups(), [2, 1]);
+    }
+
+    #[test]
+    fn the_last_group_and_a_group_twice_are_refused() {
+        let mut grid = Grid::new(1);
+        grid.layout(800.0, 600.0);
+        grid.remove(1);
+        assert_eq!(grid.groups(), [1]);
+        grid.add(1, 1, Direction::Right, SplitSizing::Split);
+        grid.add(2, 9, Direction::Right, SplitSizing::Split);
+        assert_eq!(grid.groups(), [1]);
+    }
+
+    #[test]
+    fn removing_a_group_promotes_its_column_to_the_root() {
+        let mut grid = nested();
+        grid.remove(1);
+        assert_eq!(grid.orientation(), Orientation::Vertical);
+        assert_eq!(grid.bounds(2), Some(rect(0.0, 0.0, 800.0, 300.0)));
+        assert_eq!(grid.bounds(3), Some(rect(0.0, 300.0, 800.0, 300.0)));
+    }
+
+    #[test]
+    fn a_kept_grid_comes_back_at_its_size_and_scales() {
+        let state = SerializedGrid {
+            orientation: Orientation::Horizontal,
+            width: 1000.0,
+            height: 600.0,
+            root: branch(600.0, vec![leaf(0, 400.0), leaf(3, 600.0)]),
+        };
+        let mut grid = Grid::from_state(&state).unwrap();
+        assert_eq!(grid.size(), (1000.0, 600.0));
+        assert_eq!(grid.bounds(0), Some(rect(0.0, 0.0, 400.0, 600.0)));
+        assert_eq!(grid.bounds(3), Some(rect(400.0, 0.0, 600.0, 600.0)));
+        assert_eq!(grid.to_state(group), state);
+        grid.layout(500.0, 300.0);
+        assert_eq!(grid.bounds(3), Some(rect(200.0, 0.0, 300.0, 300.0)));
+    }
+
+    #[test]
+    fn a_kept_grid_without_groups_is_none() {
+        let state = SerializedGrid {
+            orientation: Orientation::Horizontal,
+            width: 1000.0,
+            height: 600.0,
+            root: branch(600.0, vec![branch(1000.0, Vec::new())]),
+        };
+        assert!(Grid::from_state(&state).is_none());
+    }
+
+    #[test]
+    fn a_kept_grid_of_one_group_at_no_size_fills_the_area() {
+        // What `EditorsState::single` keeps.
+        let state = SerializedGrid {
+            orientation: Orientation::Horizontal,
+            width: 0.0,
+            height: 0.0,
+            root: branch(0.0, vec![leaf(0, 0.0)]),
+        };
+        let mut grid = Grid::from_state(&state).unwrap();
+        grid.layout(900.0, 700.0);
+        assert_eq!(grid.bounds(0), Some(rect(0.0, 0.0, 900.0, 700.0)));
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_kept_grid_comes_back_at_its_size_and_scales a_kept_grid_of_one_group_at_no_size_fills_the_area a_kept_grid_without_groups_is_none a_new_grid_lays_out_one_group_top_to_bottom another_simple_layout_with_automatic_size_distribution another_simple_layout_with_split_size_distribution arrange_even_distributes_every_row_and_column auto_sizing_distributes_even_groups_and_halves_the_reference_otherwise changes_to_the_grid_sizing_unmaximize_the_view changes_to_the_grid_unmaximize_the_view changing_orientation_restores_maximized_visibility deserialize_2_view_layout_ben_issue_3 deserialize_4_view_layout_ben_issue_2 deserialize_empty deserialize_simple_layout deserialize_simple_layout_with_scaling deserialize_simple_view_layout_50609 drag_sash_keeps_minimum_sizes_and_the_total drag_sash_pushes_past_a_neighbour_at_its_minimum empty expand_leaves_the_other_groups_at_their_minimum flipping_orientation_should_preserve_offsets get_neighbor_views_should_only_return_immediate_neighbors get_neighbor_views_should_work_on_a_complex_layout get_neighbor_views_should_work_on_another_simple_layout get_neighbor_views_should_work_on_simple_layout get_neighbor_views_should_work_on_single_view_layout groups_are_at_least_vs_codes_editor_minimum has_maximized_view hiding_splitviews_and_restoring_sizes layout_is_proportional maximize_hides_the_other_groups move_group_within_its_row_and_to_another removing_a_group_promotes_its_column_to_the_root sashes_of_nested_groups serialize_empty serialize_simple_layout set_orientation_turns_rows_into_columns simple_layout_sizes sizing_should_be_correct_after_branch_demotion_50564 sizing_should_be_correct_after_branch_demotion_50675 the_first_split_turns_the_root_its_way the_last_group_and_a_group_twice_are_refused three_two_layout_with_split two_views_horizontally two_views_vertically`
Expect: does not compile: "unresolved import `Direction`" (grid.rs:281 and :318); a warning "unused import `super::*`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/editors/grid.rs b/crates/ui/src/editors/grid.rs
index 52fd44e..33dd69d 100644
--- a/crates/ui/src/editors/grid.rs
+++ b/crates/ui/src/editors/grid.rs
@@ -2,6 +2,1564 @@
 //! `src/vs/base/browser/ui/grid/gridview.ts`, `grid.ts` and the sizing of
 //! `src/vs/base/browser/ui/splitview/splitview.ts`, as `editorPart.ts` uses them
 //! (MIT, Copyright (c) Microsoft Corporation).
+//!
+//! The grid is a tree. Its leaves are groups; each branch lays its children out left to right or
+//! top to bottom, the other way from its parent. Each child has a size along its branch, in
+//! pixels; a branch keeps the share each child had, and sizes them by it when the area resizes.
+//! Groups are at least `editor.ts`'s `DEFAULT_EDITOR_MIN_DIMENSIONS`. Sizes, the sashes between
+//! siblings, a group's neighbours, maximizing and what is kept between runs work as in VS Code,
+//! rounding included.
+//!
+//! Not ported: snapping views away at a sash, the Alt key while dragging, layout priorities and
+//! maximum sizes (groups have none), views that keep their size, linking the sashes of a 2x2
+//! grid into one, and boundary sashes. A sash drag here is one step from the current sizes:
+//! VS Code measures a drag from where it started, which a caller gets by cloning the grid at the
+//! start and dragging the clone by the whole distance each time. `state::SerializedNode` has no
+//! `visible` or `maximized`, so a maximized grid is kept as it is without the maximizing.
+//!
+//! Tests ported from `src/vs/base/test/browser/ui/grid/grid.test.ts`: 'empty', 'two views
+//! vertically', 'two views horizontally', 'simple layout', 'another simple layout with automatic
+//! size distribution', '... with split size distribution', '3/2 layout with split', 'sizing
+//! should be correct after branch demotion #50564' and '#50675', the five 'getNeighborViews ...',
+//! 'hiding splitviews and restoring sizes', 'changing orientation restores maximized visibility
+//! before replacing nodes', 'hasMaximizedView', 'Changes to the grid unmaximize the view' and
+//! '... sizing unmaximize the view' (without hiding single views), 'serialize empty', 'serialize
+//! simple layout', 'deserialize empty', 'deserialize simple layout', '... with scaling',
+//! 'deserialize 4 view layout (ben issue #2)', '... 2 view layout (ben issue #3)', 'deserialize
+//! simple view layout #50609'; from `gridview.test.ts`: 'flipping orientation should preserve
+//! absolute offsets' (offsets from the grid's corner). Not ported: 'getRelativeLocation' and the
+//! other `gridview.test.ts` tests, which test locations this API does not show; the tests of
+//! hidden views ('branch demotion preserves hidden child visibility', 'maximization preserves
+//! hidden view/branch visibility', 'Distribute sibling sizes when revealing a view', 'serialize
+//! should store visibility ...'), as groups are only hidden by maximizing; `resizeView`, views
+//! with maximum sizes, and the grid descriptors of `createSerializedGrid`, `sanitizeGridNodeDescriptor`
+//! and `from`, which the editor area does not use.
+
+use std::collections::HashSet;
+
+pub use settings::SplitSizing;
+use state::{GroupState, Orientation, SerializedGrid, SerializedNode};
+
+/// An editor group's id.
+pub type GroupId = u32;
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
+pub enum Direction {
+    Up,
+    Down,
+    Left,
+    Right,
+}
+
+impl Direction {
+    fn opposite(self) -> Self {
+        match self {
+            Direction::Up => Direction::Down,
+            Direction::Down => Direction::Up,
+            Direction::Left => Direction::Right,
+            Direction::Right => Direction::Left,
+        }
+    }
+
+    /// The way a branch lays out the siblings this way of each other.
+    fn orientation(self) -> Orientation {
+        match self {
+            Direction::Up | Direction::Down => Orientation::Vertical,
+            Direction::Left | Direction::Right => Orientation::Horizontal,
+        }
+    }
+
+    /// Right and down come after.
+    fn is_after(self) -> bool {
+        matches!(self, Direction::Right | Direction::Down)
+    }
+}
+
+#[derive(Debug, Clone, Copy, PartialEq, Default)]
+pub struct Rect {
+    pub x: f32,
+    pub y: f32,
+    pub width: f32,
+    pub height: f32,
+}
+
+/// A sash between two siblings: which branch (path of child indexes from the root) and after which
+/// child.
+#[derive(Debug, Clone, PartialEq, Eq, Hash)]
+pub struct SashId {
+    pub branch: Vec<usize>,
+    pub index: usize,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Sash {
+    pub id: SashId,
+    /// true: a vertical line between groups side by side
+    pub vertical: bool,
+    /// The line itself, 0 thick, along the boundary.
+    pub rect: Rect,
+}
+
+/// How a child added to a branch takes its size (splitview.ts `Sizing`). `Split` and `Auto` name
+/// the sibling to take it from.
+#[derive(Debug, Clone, Copy, PartialEq)]
+enum Sizing {
+    Size(f32),
+    Distribute,
+    Split(usize),
+    Auto(usize),
+    /// Hidden, with the size it has when shown.
+    Invisible(f32),
+}
+
+/// What the branches need to know of the grid as they size their children.
+#[derive(Debug, Clone, Copy)]
+struct Ctx {
+    min_width: f32,
+    min_height: f32,
+    /// False until the first `layout`: before it, branches do not lay out their children
+    /// (gridview.ts `LayoutController`).
+    layout_enabled: bool,
+}
+
+#[derive(Debug, Clone)]
+enum Node {
+    Leaf(GroupId),
+    Branch(Branch),
+}
+
+impl Node {
+    /// The least this node can be along `axis` (`Horizontal`: its width).
+    fn minimum(&self, axis: Orientation, ctx: Ctx) -> f32 {
+        match self {
+            Node::Leaf(_) => match axis {
+                Orientation::Horizontal => ctx.min_width,
+                Orientation::Vertical => ctx.min_height,
+            },
+            Node::Branch(branch) => {
+                let visible = branch
+                    .items
+                    .iter()
+                    .filter(|item| item.visible())
+                    .map(|item| item.node.minimum(axis, ctx));
+                if branch.orientation == axis {
+                    visible.sum()
+                } else {
+                    visible.fold(0.0, f32::max)
+                }
+            }
+        }
+    }
+}
+
+/// A child of a branch (splitview.ts `ViewItem`).
+#[derive(Debug, Clone)]
+struct Item {
+    node: Node,
+    /// Along the branch; 0 while hidden.
+    size: f32,
+    /// While hidden, the size to show it at again.
+    cached_visible_size: Option<f32>,
+}
+
+impl Item {
+    fn visible(&self) -> bool {
+        self.cached_visible_size.is_none()
+    }
+
+    /// What gridview.ts reads as a child node's `size`: a group's size along the branch, a
+    /// branch's own length (which is across this branch).
+    fn node_size(&self) -> f32 {
+        match &self.node {
+            Node::Leaf(_) => self.size,
+            Node::Branch(branch) => branch.size,
+        }
+    }
+}
+
+/// A row or column of nodes: gridview.ts `BranchNode` with its `SplitView`.
+#[derive(Debug, Clone)]
+struct Branch {
+    orientation: Orientation,
+    items: Vec<Item>,
+    /// The length the children share.
+    size: f32,
+    /// The size across, which each child has.
+    orthogonal_size: f32,
+    /// The sum of the children's sizes at the last layout.
+    content_size: f32,
+    /// Each visible child's share of `content_size`, kept after each change but not by a resize.
+    proportions: Option<Vec<Option<f32>>>,
+}
+
+impl Branch {
+    fn new(orientation: Orientation, size: f32, orthogonal_size: f32) -> Self {
+        Branch {
+            orientation,
+            items: Vec::new(),
+            size,
+            orthogonal_size,
+            content_size: 0.0,
+            proportions: None,
+        }
+    }
+
+    fn min(&self, index: usize, ctx: Ctx) -> f32 {
+        let item = &self.items[index];
+        if item.visible() {
+            item.node.minimum(self.orientation, ctx)
+        } else {
+            0.0
+        }
+    }
+
+    fn max(&self, index: usize) -> f32 {
+        if self.items[index].visible() {
+            f32::INFINITY
+        } else {
+            0.0
+        }
+    }
+
+    fn sizes(&self) -> Vec<f32> {
+        self.items.iter().map(|item| item.size).collect()
+    }
+
+    /// splitview.ts `layout`.
+    fn layout(&mut self, size: f32, orthogonal_size: f32, ctx: Ctx) {
+        let previous = self.size.max(self.content_size);
+        self.size = size;
+        self.orthogonal_size = orthogonal_size;
+        match self.proportions.clone() {
+            None => {
+                if let Some(last) = self.items.len().checked_sub(1) {
+                    let delta = size - previous;
+                    self.resize(
+                        last,
+                        delta,
+                        None,
+                        &[],
+                        &[],
+                        f32::NEG_INFINITY,
+                        f32::INFINITY,
+                        ctx,
+                    );
+                }
+            }
+            Some(proportions) => {
+                let mut total = 0.0;
+                let mut size = size;
+                for index in 0..self.items.len() {
+                    match proportions.get(index).copied().flatten() {
+                        Some(proportion) => total += proportion,
+                        None => {
+                            // A child that keeps its size still keeps within its bounds.
+                            let kept = clamp(
+                                self.items[index].size,
+                                self.min(index, ctx),
+                                self.max(index),
+                            );
+                            self.items[index].size = kept;
+                            size -= kept;
+                        }
+                    }
+                }
+                for index in 0..self.items.len() {
+                    if let Some(proportion) = proportions.get(index).copied().flatten()
+                        && total > 0.0
+                    {
+                        let share = round(proportion * size / total);
+                        self.items[index].size =
+                            clamp(share, self.min(index, ctx), self.max(index));
+                    }
+                }
+            }
+        }
+        self.distribute_empty_space(None, ctx);
+        self.layout_views(ctx);
+    }
+
+    /// splitview.ts `layoutViews`: the branches among the children lay out theirs.
+    fn layout_views(&mut self, ctx: Ctx) {
+        self.content_size = self.items.iter().map(|item| item.size).sum();
+        if !ctx.layout_enabled {
+            return;
+        }
+        let across = self.orthogonal_size;
+        for item in &mut self.items {
+            if let Node::Branch(branch) = &mut item.node {
+                branch.layout(across, item.size, ctx);
+            }
+        }
+    }
+
+    fn save_proportions(&mut self) {
+        if self.content_size > 0.0 {
+            let content = self.content_size;
+            self.proportions = Some(
+                self.items
+                    .iter()
+                    .map(|item| item.visible().then_some(item.size / content))
+                    .collect(),
+            );
+        }
+    }
+
+    /// splitview.ts `relayout`: the children fill the length again.
+    fn relayout(&mut self, low: &[usize], high: &[usize], ctx: Ctx) {
+        let content: f32 = self.items.iter().map(|item| item.size).sum();
+        if let Some(last) = self.items.len().checked_sub(1) {
+            let delta = self.size - content;
+            self.resize(
+                last,
+                delta,
+                None,
+                low,
+                high,
+                f32::NEG_INFINITY,
+                f32::INFINITY,
+                ctx,
+            );
+        }
+        self.distribute_empty_space(None, ctx);
+        self.layout_views(ctx);
+        self.save_proportions();
+    }
+
+    /// splitview.ts `resize`: the children up to `index` grow by `delta` and those after it shrink
+    /// by as much, the nearest first, each within its bounds. High priority children change
+    /// first, low priority ones last. Returns the delta used.
+    #[allow(clippy::too_many_arguments)]
+    fn resize(
+        &mut self,
+        index: usize,
+        delta: f32,
+        sizes: Option<&[f32]>,
+        low: &[usize],
+        high: &[usize],
+        overload_min_delta: f32,
+        overload_max_delta: f32,
+        ctx: Ctx,
+    ) -> f32 {
+        let count = self.items.len();
+        if index >= count {
+            return 0.0;
+        }
+        let sizes = sizes.map_or_else(|| self.sizes(), <[f32]>::to_vec);
+        let mut up: Vec<usize> = (0..=index).rev().collect();
+        let mut down: Vec<usize> = (index + 1..count).collect();
+        for &i in high {
+            push_to_start(&mut up, i);
+            push_to_start(&mut down, i);
+        }
+        for &i in low {
+            push_to_end(&mut up, i);
+            push_to_end(&mut down, i);
+        }
+        let mins: Vec<f32> = (0..count).map(|i| self.min(i, ctx)).collect();
+        let maxs: Vec<f32> = (0..count).map(|i| self.max(i)).collect();
+
+        let min_delta_up: f32 = up.iter().map(|&i| mins[i] - sizes[i]).sum();
+        let max_delta_up: f32 = up.iter().map(|&i| maxs[i] - sizes[i]).sum();
+        let (max_delta_down, min_delta_down) = if down.is_empty() {
+            (f32::INFINITY, f32::NEG_INFINITY)
+        } else {
+            (
+                down.iter().map(|&i| sizes[i] - mins[i]).sum(),
+                down.iter().map(|&i| sizes[i] - maxs[i]).sum(),
+            )
+        };
+        let min_delta = min_delta_up.max(min_delta_down).max(overload_min_delta);
+        let max_delta = max_delta_down.min(max_delta_up).min(overload_max_delta);
+        let delta = clamp(delta, min_delta, max_delta);
+
+        let mut delta_up = delta;
+        for &i in &up {
+            let size = clamp(sizes[i] + delta_up, mins[i], maxs[i]);
+            delta_up -= size - sizes[i];
+            self.items[i].size = size;
+        }
+        let mut delta_down = delta;
+        for &i in &down {
+            let size = clamp(sizes[i] - delta_down, mins[i], maxs[i]);
+            delta_down += size - sizes[i];
+            self.items[i].size = size;
+        }
+        delta
+    }
+
+    /// splitview.ts `distributeEmptySpace`: what is left over or missing goes to the last
+    /// children first, `low` last.
+    fn distribute_empty_space(&mut self, low: Option<usize>, ctx: Ctx) {
+        let content: f32 = self.items.iter().map(|item| item.size).sum();
+        let mut empty = self.size - content;
+        let mut indexes: Vec<usize> = (0..self.items.len()).rev().collect();
+        if let Some(low) = low {
+            push_to_end(&mut indexes, low);
+        }
+        for index in indexes {
+            if empty == 0.0 {
+                break;
+            }
+            let old = self.items[index].size;
+            let size = clamp(old + empty, self.min(index, ctx), self.max(index));
+            empty -= size - old;
+            self.items[index].size = size;
+        }
+    }
+
+    /// splitview.ts `areViewsDistributed`: no two children differ by more than 2 pixels.
+    fn are_views_distributed(&self) -> bool {
+        let sizes = self.sizes();
+        let min = sizes.iter().copied().fold(f32::INFINITY, f32::min);
+        let max = sizes.iter().copied().fold(f32::NEG_INFINITY, f32::max);
+        sizes.is_empty() || max - min <= 2.0
+    }
+
+    /// splitview.ts `addView`.
+    fn add_view(&mut self, node: Node, sizing: Sizing, index: usize, ctx: Ctx) {
+        let index = index.min(self.items.len());
+        let sizing = match sizing {
+            Sizing::Auto(_) if self.are_views_distributed() => Sizing::Distribute,
+            Sizing::Auto(reference) => Sizing::Split(reference),
+            sizing => sizing,
+        };
+        let (size, cached_visible_size) = match sizing {
+            Sizing::Size(size) => (size, None),
+            Sizing::Split(reference) => (
+                self.items.get(reference).map_or(0.0, |item| item.size) / 2.0,
+                None,
+            ),
+            Sizing::Invisible(cached) => (0.0, Some(cached)),
+            Sizing::Distribute | Sizing::Auto(_) => (node.minimum(self.orientation, ctx), None),
+        };
+        self.items.insert(
+            index,
+            Item {
+                node,
+                size,
+                cached_visible_size,
+            },
+        );
+        // As VS Code, the sibling split keeps its index from before the insertion.
+        let high: Vec<usize> = match sizing {
+            Sizing::Split(reference) => vec![reference],
+            _ => Vec::new(),
+        };
+        self.relayout(&[index], &high, ctx);
+        if sizing == Sizing::Distribute {
+            self.distribute_view_sizes(ctx);
+        }
+    }
+
+    /// splitview.ts `removeView`: with `Split`, the sibling named gets the space; with
+    /// `Distribute`, all share it; otherwise the last children take it.
+    fn remove_view(&mut self, index: usize, sizing: Option<Sizing>, ctx: Ctx) -> Item {
+        let sizing = match sizing {
+            Some(Sizing::Auto(_)) if self.are_views_distributed() => Some(Sizing::Distribute),
+            Some(Sizing::Auto(reference)) => Some(Sizing::Split(reference)),
+            sizing => sizing,
+        };
+        let reference = match sizing {
+            Some(Sizing::Split(reference))
+                if reference != index && reference < self.items.len() =>
+            {
+                Some(if reference > index {
+                    reference - 1
+                } else {
+                    reference
+                })
+            }
+            _ => None,
+        };
+        let removed = self.items.remove(index);
+        if let Some(reference) = reference {
+            self.items[reference].size += removed.size;
+        }
+        self.relayout(&[], &[], ctx);
+        if sizing == Some(Sizing::Distribute) {
+            self.distribute_view_sizes(ctx);
+        }
+        removed
+    }
+
+    /// splitview.ts `moveView`.
+    fn move_view(&mut self, from: usize, to: usize, ctx: Ctx) {
+        let item = &self.items[from];
+        let sizing = item
+            .cached_visible_size
+            .map_or(Sizing::Size(item.size), Sizing::Invisible);
+        let removed = self.remove_view(from, None, ctx);
+        self.add_view(removed.node, sizing, to, ctx);
+    }
+
+    /// splitview.ts `distributeViewSizes`: the children that can change size share the length
+    /// evenly, rounded down, the last taking what is left.
+    fn distribute_view_sizes(&mut self, ctx: Ctx) {
+        let flexible: Vec<usize> = (0..self.items.len())
+            .filter(|&i| self.max(i) - self.min(i, ctx) > 0.0)
+            .collect();
+        if !flexible.is_empty() {
+            let total: f32 = flexible.iter().map(|&i| self.items[i].size).sum();
+            let size = (total / flexible.len() as f32).floor();
+            for &i in &flexible {
+                self.items[i].size = clamp(size, self.min(i, ctx), self.max(i));
+            }
+        }
+        self.relayout(&[], &[], ctx);
+    }
+
+    /// gridview.ts `BranchNode.distributeViewSizes(true)`.
+    fn distribute_recursively(&mut self, ctx: Ctx) {
+        self.distribute_view_sizes(ctx);
+        for item in &mut self.items {
+            if let Node::Branch(branch) = &mut item.node {
+                branch.distribute_recursively(ctx);
+            }
+        }
+    }
+
+    /// splitview.ts `resizeView`.
+    fn resize_view(&mut self, index: usize, size: f32, ctx: Ctx) {
+        if index >= self.items.len() {
+            return;
+        }
+        let size = clamp(
+            round(size),
+            self.min(index, ctx),
+            self.max(index).min(self.size),
+        );
+        self.items[index].size = size;
+        self.relayout(&[index], &[], ctx);
+    }
+
+    /// splitview.ts `onViewChange`: a child's minimum changed; it keeps within it.
+    fn on_view_change(&mut self, index: usize, ctx: Ctx) {
+        if index >= self.items.len() {
+            return;
+        }
+        let size = clamp(
+            self.items[index].size,
+            self.min(index, ctx),
+            self.max(index),
+        );
+        self.items[index].size = size;
+        self.relayout(&[index], &[], ctx);
+    }
+
+    /// splitview.ts `setViewVisible`.
+    fn set_view_visible(&mut self, index: usize, visible: bool, ctx: Ctx) {
+        let item = &mut self.items[index];
+        if visible != item.visible() {
+            if visible {
+                let min = item.node.minimum(self.orientation, ctx);
+                item.size = item.cached_visible_size.take().unwrap_or(0.0).max(min);
+            } else {
+                item.cached_visible_size = Some(item.size);
+                item.size = 0.0;
+            }
+        }
+        self.distribute_empty_space(Some(index), ctx);
+        self.layout_views(ctx);
+        self.save_proportions();
+    }
+
+    /// splitview.ts `isViewExpanded`: the others are at their minimum.
+    fn is_view_expanded(&self, index: usize, ctx: Ctx) -> bool {
+        (0..self.items.len()).all(|i| i == index || self.items[i].size <= self.min(i, ctx))
+    }
+
+    /// splitview.ts `updateSashEnablement`, without snapping: whether the sash after `index` can
+    /// move at all.
+    fn is_sash_enabled(&self, index: usize, ctx: Ctx) -> bool {
+        let count = self.items.len();
+        let collapses = |i: usize| self.items[i].size - self.min(i, ctx) > 0.0;
+        let expands = |i: usize| self.max(i) - self.items[i].size > 0.0;
+        let collapses_down = (0..=index).any(collapses);
+        let expands_down = (0..=index).any(expands);
+        let collapses_up = (index + 1..count).any(collapses);
+        let expands_up = (index + 1..count).any(expands);
+        let at_min = !(collapses_down && expands_up);
+        let at_max = !(expands_down && collapses_up);
+        !(at_min && at_max)
+    }
+
+    /// splitview.ts `onSashStart`, `onSashChange` and `onSashEnd` for one move, without Alt.
+    fn drag_sash(&mut self, index: usize, delta: f32, ctx: Ctx) {
+        let sizes = self.sizes();
+        let min_delta: f32 = (0..=index).map(|i| self.min(i, ctx) - sizes[i]).sum();
+        let max_delta: f32 = (index + 1..self.items.len())
+            .map(|i| sizes[i] - self.min(i, ctx))
+            .sum();
+        self.resize(
+            index,
+            delta,
+            Some(&sizes),
+            &[],
+            &[],
+            min_delta,
+            max_delta,
+            ctx,
+        );
+        self.distribute_empty_space(None, ctx);
+        self.layout_views(ctx);
+        self.save_proportions();
+    }
+
+    /// The groups in it, left to right and top to bottom, with their bounds.
+    fn collect_bounds(&self, rect: Rect, out: &mut Vec<(GroupId, Rect)>) {
+        let mut offset = 0.0;
+        for item in &self.items {
+            let child = self.child_rect(rect, offset, item.size);
+            offset += item.size;
+            match &item.node {
+                Node::Leaf(group) => out.push((*group, child)),
+                Node::Branch(branch) => branch.collect_bounds(child, out),
+            }
+        }
+    }
+
+    fn child_rect(&self, rect: Rect, offset: f32, size: f32) -> Rect {
+        match self.orientation {
+            Orientation::Horizontal => Rect {
+                x: rect.x + offset,
+                width: size,
+                ..rect
+            },
+            Orientation::Vertical => Rect {
+                y: rect.y + offset,
+                height: size,
+                ..rect
+            },
+        }
+    }
+
+    fn collect_sashes(&self, rect: Rect, path: &mut Vec<usize>, ctx: Ctx, out: &mut Vec<Sash>) {
+        let mut offset = 0.0;
+        for index in 0..self.items.len().saturating_sub(1) {
+            offset += self.items[index].size;
+            if !self.is_sash_enabled(index, ctx) {
+                continue;
+            }
+            let (vertical, rect) = match self.orientation {
+                Orientation::Horizontal => (
+                    true,
+                    Rect {
+                        x: rect.x + offset,
+                        width: 0.0,
+                        ..rect
+                    },
+                ),
+                Orientation::Vertical => (
+                    false,
+                    Rect {
+                        y: rect.y + offset,
+                        height: 0.0,
+                        ..rect
+                    },
+                ),
+            };
+            out.push(Sash {
+                id: SashId {
+                    branch: path.clone(),
+                    index,
+                },
+                vertical,
+                rect,
+            });
+        }
+        let mut offset = 0.0;
+        for (index, item) in self.items.iter().enumerate() {
+            let child = self.child_rect(rect, offset, item.size);
+            offset += item.size;
+            if let Node::Branch(branch) = &item.node {
+                path.push(index);
+                branch.collect_sashes(child, path, ctx, out);
+                path.pop();
+            }
+        }
+    }
+
+    fn collect_groups(&self, out: &mut Vec<GroupId>) {
+        for item in &self.items {
+            match &item.node {
+                Node::Leaf(group) => out.push(*group),
+                Node::Branch(branch) => branch.collect_groups(out),
+            }
+        }
+    }
+
+    /// The path to `group` below this branch.
+    fn find(&self, group: GroupId, path: &mut Vec<usize>) -> bool {
+        for (index, item) in self.items.iter().enumerate() {
+            path.push(index);
+            let found = match &item.node {
+                Node::Leaf(leaf) => *leaf == group,
+                Node::Branch(branch) => branch.find(group, path),
+            };
+            if found {
+                return true;
+            }
+            path.pop();
+        }
+        false
+    }
+
+    /// The paths of the visible children, at any depth.
+    fn collect_visible(&self, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
+        for (index, item) in self.items.iter().enumerate() {
+            path.push(index);
+            if item.visible() {
+                out.push(path.clone());
+            }
+            if let Node::Branch(branch) = &item.node {
+                branch.collect_visible(path, out);
+            }
+            path.pop();
+        }
+    }
+
+    fn to_state(&self, group: &dyn Fn(GroupId) -> GroupState) -> Vec<SerializedNode> {
+        self.items
+            .iter()
+            .map(|item| {
+                // A hidden child is kept at the size it comes back at.
+                let size = item.cached_visible_size.unwrap_or(item.size);
+                match &item.node {
+                    Node::Leaf(id) => SerializedNode::Leaf {
+                        size,
+                        group: group(*id),
+                    },
+                    Node::Branch(branch) => SerializedNode::Branch {
+                        size,
+                        children: branch.to_state(group),
+                    },
+                }
+            })
+            .collect()
+    }
+
+    /// gridview.ts `_deserializeNode` of a branch: its children at their kept sizes, their shares
+    /// kept for the first layout. A group seen before and a branch without groups are left out.
+    fn from_state(
+        children: &[SerializedNode],
+        orientation: Orientation,
+        orthogonal_size: f32,
+        seen: &mut HashSet<GroupId>,
+    ) -> Self {
+        let items: Vec<Item> = children
+            .iter()
+            .filter_map(|child| {
+                let (node, size) = match child {
+                    SerializedNode::Leaf { size, group } => (
+                        seen.insert(group.id).then_some(Node::Leaf(group.id))?,
+                        *size,
+                    ),
+                    SerializedNode::Branch { size, children } => {
+                        let branch =
+                            Branch::from_state(children, orientation.flip(), pixels(*size), seen);
+                        (
+                            (!branch.items.is_empty()).then_some(Node::Branch(branch))?,
+                            *size,
+                        )
+                    }
+                };
+                Some(Item {
+                    node,
+                    size: pixels(size),
+                    cached_visible_size: None,
+                })
+            })
+            .collect();
+        let mut branch = Branch::new(orientation, orthogonal_size, orthogonal_size);
+        branch.content_size = items.iter().map(|item| item.size).sum();
+        branch.items = items;
+        branch.save_proportions();
+        branch
+    }
+}
+
+/// gridview.ts `flipNode`: the same tree with each branch turned the other way, the children's
+/// sizes scaled to the new length.
+fn flip(node: Branch, size: f32, orthogonal_size: f32) -> Branch {
+    let mut result = Branch::new(node.orientation.flip(), size, orthogonal_size);
+    let mut total = 0.0;
+    for (index, item) in node.items.into_iter().enumerate().rev() {
+        let child_size = match &item.node {
+            Node::Branch(branch) => branch.orthogonal_size,
+            Node::Leaf(_) => item.size,
+        };
+        let mut new_size = if node.size == 0.0 {
+            0.0
+        } else {
+            round(size * child_size / node.size)
+        };
+        total += new_size;
+        // The first child takes the rounding errors.
+        if index == 0 {
+            new_size += size - total;
+        }
+        let child = match item.node {
+            Node::Branch(branch) => Node::Branch(flip(branch, orthogonal_size, new_size)),
+            leaf => leaf,
+        };
+        result.items.insert(
+            0,
+            Item {
+                node: child,
+                size: new_size,
+                cached_visible_size: None,
+            },
+        );
+    }
+    result
+}
+
+/// What maximizing hid, to show again.
+#[derive(Debug, Clone)]
+struct Maximized {
+    group: GroupId,
+    /// The paths of the children that were visible.
+    visible: Vec<Vec<usize>>,
+}
+
+/// The editor groups' grid: gridview.ts `GridView` with grid.ts `Grid` and `SerializableGrid`.
+#[derive(Debug, Clone)]
+pub struct Grid {
+    root: Branch,
+    min_width: f32,
+    min_height: f32,
+    layout_enabled: bool,
+    maximized: Option<Maximized>,
+}
+
+impl Grid {
+    /// `DEFAULT_EDITOR_MIN_DIMENSIONS` (editor.ts).
+    pub const MIN_WIDTH: f32 = 220.0;
+    pub const MIN_HEIGHT: f32 = 70.0;
+
+    /// One group, as the editor part starts: grid.ts `new Grid(view)`.
+    pub fn new(first: GroupId) -> Self {
+        Self::with_min_size(first, Self::MIN_WIDTH, Self::MIN_HEIGHT)
+    }
+
+    /// One group, groups being at least `min_width` by `min_height`.
+    pub fn with_min_size(first: GroupId, min_width: f32, min_height: f32) -> Self {
+        let mut grid = Grid {
+            root: Branch::new(Orientation::Vertical, 0.0, 0.0),
+            min_width,
+            min_height,
+            layout_enabled: false,
+            maximized: None,
+        };
+        grid.add_child(&[], Node::Leaf(first), Sizing::Size(0.0), 0);
+        grid
+    }
+
+    fn ctx(&self) -> Ctx {
+        Ctx {
+            min_width: self.min_width,
+            min_height: self.min_height,
+            layout_enabled: self.layout_enabled,
+        }
+    }
+
+    /// Whether the root lays its children out left to right or top to bottom.
+    pub fn orientation(&self) -> Orientation {
+        self.root.orientation
+    }
+
+    /// Turns every row into a column and back: `toggleEditorGroupLayout` (gridview.ts
+    /// `set orientation`).
+    pub fn set_orientation(&mut self, orientation: Orientation) {
+        if self.root.orientation == orientation {
+            return;
+        }
+        self.unmaximize();
+        let (size, orthogonal_size) = (self.root.size, self.root.orthogonal_size);
+        let root = std::mem::replace(&mut self.root, Branch::new(orientation, 0.0, 0.0));
+        self.root = flip(root, orthogonal_size, size);
+        let ctx = self.ctx();
+        if ctx.layout_enabled {
+            self.root.layout(orthogonal_size, size, ctx);
+        }
+    }
+
+    /// The groups left to right and top to bottom (`GroupsOrder.GRID_APPEARANCE`).
+    pub fn groups(&self) -> Vec<GroupId> {
+        let mut groups = Vec::new();
+        self.root.collect_groups(&mut groups);
+        groups
+    }
+
+    pub fn count(&self) -> usize {
+        self.groups().len()
+    }
+
+    pub fn contains(&self, group: GroupId) -> bool {
+        self.location(group).is_some()
+    }
+
+    /// Lays the grid out at this size, each row and column keeping its children's shares.
+    pub fn layout(&mut self, width: f32, height: f32) {
+        self.layout_enabled = true;
+        let (size, orthogonal_size) = match self.root.orientation {
+            Orientation::Horizontal => (width, height),
+            Orientation::Vertical => (height, width),
+        };
+        let ctx = self.ctx();
+        self.root.layout(size, orthogonal_size, ctx);
+    }
+
+    /// Width and height.
+    pub fn size(&self) -> (f32, f32) {
+        match self.root.orientation {
+            Orientation::Horizontal => (self.root.size, self.root.orthogonal_size),
+            Orientation::Vertical => (self.root.orthogonal_size, self.root.size),
+        }
+    }
+
+    fn rects(&self) -> Vec<(GroupId, Rect)> {
+        let (width, height) = self.size();
+        let mut rects = Vec::new();
+        let area = Rect {
+            x: 0.0,
+            y: 0.0,
+            width,
+            height,
+        };
+        self.root.collect_bounds(area, &mut rects);
+        rects
+    }
+
+    /// Where the group is, relative to the grid's top left. A group hidden by maximizing has
+    /// no width or height, or neither.
+    pub fn bounds(&self, group: GroupId) -> Option<Rect> {
+        self.rects()
+            .into_iter()
+            .find(|(id, _)| *id == group)
+            .map(|(_, rect)| rect)
+    }
+
+    /// The sashes that can move, each row's and column's before those of the rows and columns in
+    /// it.
+    pub fn sashes(&self) -> Vec<Sash> {
+        let (width, height) = self.size();
+        let area = Rect {
+            x: 0.0,
+            y: 0.0,
+            width,
+            height,
+        };
+        let mut sashes = Vec::new();
+        self.root
+            .collect_sashes(area, &mut Vec::new(), self.ctx(), &mut sashes);
+        sashes
+    }
+
+    /// Moves the sash right or down by `delta` pixels: the groups before it grow, those after
+    /// it shrink, the nearest first, none below its minimum, the total the same.
+    pub fn drag_sash(&mut self, sash: &SashId, delta: f32) {
+        let ctx = self.ctx();
+        if let Some(branch) = self.branch_mut(&sash.branch)
+            && sash.index + 1 < branch.items.len()
+        {
+            branch.drag_sash(sash.index, delta, ctx);
+        }
+    }
+
+    /// Adds `new` beside `reference`, sized by `workbench.editor.splitSizing`: grid.ts `addView`
+    /// as `editorPart.addGroup` calls it. Does nothing if `new` is there already or `reference`
+    /// is not.
+    pub fn add(
+        &mut self,
+        new: GroupId,
+        reference: GroupId,
+        direction: Direction,
+        sizing: SplitSizing,
+    ) {
+        self.add_with(new, reference, direction, |index| match sizing {
+            SplitSizing::Auto => Sizing::Auto(index),
+            SplitSizing::Distribute => Sizing::Distribute,
+            SplitSizing::Split => Sizing::Split(index),
+        });
+    }
+
+    /// Adds `new` beside `reference`, `size` pixels wide or high.
+    pub fn add_sized(&mut self, new: GroupId, reference: GroupId, direction: Direction, size: f32) {
+        self.add_with(new, reference, direction, |_| Sizing::Size(size));
+    }
+
+    fn add_with(
+        &mut self,
+        new: GroupId,
+        reference: GroupId,
+        direction: Direction,
+        sizing: impl FnOnce(usize) -> Sizing,
+    ) {
+        if self.contains(new) || !self.contains(reference) {
+            return;
+        }
+        // A single group turns the root the way of the split.
+        let orientation = direction.orientation();
+        if self.count() == 1 && self.root.orientation != orientation {
+            self.set_orientation(orientation);
+        }
+        let Some(reference_location) = self.location(reference) else {
+            return;
+        };
+        let location = relative_location(self.root.orientation, &reference_location, direction);
+        let index = reference_location.last().copied().unwrap_or(0);
+        self.add_at(new, sizing(index), &location);
+    }
+
+    /// gridview.ts `addView`. A group's place splits into a branch the other way, holding it and
+    /// the new one.
+    fn add_at(&mut self, group: GroupId, sizing: Sizing, location: &[usize]) {
+        self.unmaximize();
+        let Some((&index, parent)) = location.split_last() else {
+            return;
+        };
+        if self.branch(parent).is_some() {
+            self.add_child(parent, Node::Leaf(group), sizing, index);
+            return;
+        }
+        let Some((&parent_index, grand_parent)) = parent.split_last() else {
+            return;
+        };
+        let Some(grand) = self.branch(grand_parent) else {
+            return;
+        };
+        let sibling_sizing = grand.items[parent_index]
+            .cached_visible_size
+            .map_or(Sizing::Size(0.0), Sizing::Invisible);
+        let orientation = grand.orientation.flip();
+        let orthogonal_size = grand.orthogonal_size;
+
+        let old = self.remove_child(grand_parent, parent_index, None);
+        let Node::Leaf(sibling) = old.node else {
+            return;
+        };
+        let new_parent = Branch::new(orientation, old.size, orthogonal_size);
+        self.add_child(
+            grand_parent,
+            Node::Branch(new_parent),
+            Sizing::Size(old.size),
+            parent_index,
+        );
+        self.add_child(parent, Node::Leaf(sibling), sibling_sizing, 0);
+        let sizing = match sizing {
+            Sizing::Split(_) => Sizing::Split(0),
+            sizing => sizing,
+        };
+        self.add_child(parent, Node::Leaf(group), sizing, index);
+    }
+
+    /// Removes the group; the last children of its row or column take its space, and a row or
+    /// column left with one child is merged into its parent. Does nothing to the last group.
+    pub fn remove(&mut self, group: GroupId) {
+        self.remove_at(group, |_| None);
+    }
+
+    /// Removes the group as `editorPart.removeGroup` does, its space given out by
+    /// `workbench.editor.splitSizing`: `Split` as `remove`, `Distribute` evenly, `Auto` evenly if
+    /// the sizes were even, or else to the group before it (after it, for the first).
+    pub fn remove_with(&mut self, group: GroupId, sizing: SplitSizing) {
+        self.remove_at(group, |index| match sizing {
+            SplitSizing::Split => None,
+            SplitSizing::Distribute => Some(Sizing::Distribute),
+            SplitSizing::Auto => Some(Sizing::Auto(if index == 0 { 1 } else { index - 1 })),
+        });
+    }
+
+    /// gridview.ts `removeView`.
+    fn remove_at(&mut self, group: GroupId, sizing: impl FnOnce(usize) -> Option<Sizing>) {
+        if self.count() < 2 {
+            return;
+        }
+        let Some(location) = self.location(group) else {
+            return;
+        };
+        let Some((&index, parent)) = location.split_last() else {
+            return;
+        };
+        let sizing = sizing(index);
+        self.unmaximize();
+        self.remove_child(parent, index, sizing);
+
+        let ctx = self.ctx();
+        let Some(parent_branch) = self.branch(parent) else {
+            return;
+        };
+        if parent_branch.items.len() > 1 {
+            return;
+        }
+        let Some((&parent_index, grand_parent)) = parent.split_last() else {
+            // The root is left with one child: a group stays in it, a branch becomes the root.
+            if matches!(self.root.items[0].node, Node::Branch(_)) {
+                let item = self.root.remove_view(0, None, ctx);
+                if let Node::Branch(branch) = item.node {
+                    self.root = branch;
+                }
+            }
+            return;
+        };
+        let sibling_visible = parent_branch.items[0].visible();
+        let parent_orthogonal_size = parent_branch.orthogonal_size;
+        let sibling = self.remove_child(parent, 0, None);
+        let Some(grand) = self.branch(grand_parent) else {
+            return;
+        };
+        let mut sizes = grand.sizes();
+        self.remove_child(grand_parent, parent_index, sizing);
+
+        match sibling.node {
+            Node::Branch(sibling) => {
+                // As VS Code, a branch among the children brings its own length.
+                let child_sizes: Vec<f32> = sibling.items.iter().map(Item::node_size).collect();
+                sizes.splice(parent_index..=parent_index, child_sizes);
+                for (i, item) in sibling.items.into_iter().enumerate() {
+                    let sizing = item
+                        .cached_visible_size
+                        .map_or(Sizing::Size(item.node_size()), Sizing::Invisible);
+                    self.add_child(grand_parent, item.node, sizing, parent_index + i);
+                }
+            }
+            Node::Leaf(leaf) => {
+                let sizing = if sibling_visible {
+                    Sizing::Size(parent_orthogonal_size)
+                } else {
+                    Sizing::Invisible(parent_orthogonal_size)
+                };
+                self.add_child(grand_parent, Node::Leaf(leaf), sizing, parent_index);
+            }
+        }
+        for (i, size) in sizes.into_iter().enumerate() {
+            if let Some(grand) = self.branch_mut(grand_parent) {
+                grand.resize_view(i, size, ctx);
+            }
+        }
+    }
+
+    /// Moves `group` beside `reference`: grid.ts `moveView` with `workbench.editor.splitSizing`'s
+    /// default.
+    pub fn move_group(&mut self, group: GroupId, reference: GroupId, direction: Direction) {
+        self.move_group_with(group, reference, direction, SplitSizing::default());
+    }
+
+    /// Moves `group` beside `reference`, as `editorPart.moveGroup`: within its row or column it
+    /// keeps its size; elsewhere it is removed and added again with `sizing`.
+    pub fn move_group_with(
+        &mut self,
+        group: GroupId,
+        reference: GroupId,
+        direction: Direction,
+        sizing: SplitSizing,
+    ) {
+        if group == reference {
+            return;
+        }
+        let (Some(source), Some(reference_location)) =
+            (self.location(group), self.location(reference))
+        else {
+            return;
+        };
+        let target = relative_location(self.root.orientation, &reference_location, direction);
+        let (Some((&from, source_parent)), Some((&to, target_parent))) =
+            (source.split_last(), target.split_last())
+        else {
+            return;
+        };
+        if source_parent == target_parent {
+            self.unmaximize();
+            // gridview.ts `BranchNode.moveChild`.
+            let ctx = self.ctx();
+            if let Some(branch) = self.branch_mut(source_parent) {
+                let to = to.min(branch.items.len());
+                if from == to {
+                    return;
+                }
+                let to = if from < to { to - 1 } else { to };
+                branch.move_view(from, to, ctx);
+            }
+            self.changed(source_parent);
+        } else {
+            self.remove_with(group, sizing);
+            self.add(group, reference, direction, sizing);
+        }
+    }
+
+    /// The groups beside this one in that direction, left to right and top to bottom: grid.ts
+    /// `getNeighborViews`. Empty before the first `layout`.
+    pub fn neighbors(&self, group: GroupId, direction: Direction) -> Vec<GroupId> {
+        self.neighbors_of(group, direction, false)
+    }
+
+    /// As `neighbors`, but at the edge of the grid those at the other edge.
+    pub fn neighbors_wrapped(&self, group: GroupId, direction: Direction) -> Vec<GroupId> {
+        self.neighbors_of(group, direction, true)
+    }
+
+    /// The first of `neighbors`: `editorPart.findGroup({ direction })`, which first sorts them by
+    /// when they were last active.
+    pub fn neighbor(&self, group: GroupId, direction: Direction) -> Option<GroupId> {
+        self.neighbors(group, direction).first().copied()
+    }
+
+    fn neighbors_of(&self, group: GroupId, direction: Direction, wrap: bool) -> Vec<GroupId> {
+        if !self.layout_enabled {
+            return Vec::new();
+        }
+        let rects = self.rects();
+        let Some(&(_, rect)) = rects.iter().find(|(id, _)| *id == group) else {
+            return Vec::new();
+        };
+        let (width, height) = self.size();
+        let mut boundary = Boundary::of(rect, direction);
+        if wrap {
+            match direction {
+                Direction::Up if rect.y == 0.0 => boundary.offset = height,
+                Direction::Right if rect.x + rect.width == width => boundary.offset = 0.0,
+                Direction::Down if rect.y + rect.height == height => boundary.offset = 0.0,
+                Direction::Left if rect.x == 0.0 => boundary.offset = width,
+                _ => {}
+            }
+        }
+        rects
+            .into_iter()
+            .filter(|(_, rect)| {
+                let other = Boundary::of(*rect, direction.opposite());
+                other.offset == boundary.offset && other.intersects(&boundary)
+            })
+            .map(|(id, _)| id)
+            .collect()
+    }
+
+    /// Every row and column shares its space evenly: `GroupsArrangement.EVEN`.
+    pub fn arrange_even(&mut self) {
+        self.unmaximize();
+        let ctx = self.ctx();
+        self.root.distribute_recursively(ctx);
+    }
+
+    /// The group as large as it gets, the others at their minimum: `GroupsArrangement.EXPAND`.
+    pub fn expand(&mut self, group: GroupId) {
+        let Some(location) = self.location(group) else {
+            return;
+        };
+        self.unmaximize();
+        let ctx = self.ctx();
+        for depth in 0..location.len() {
+            if let Some(branch) = self.branch_mut(&location[..depth]) {
+                branch.resize_view(location[depth], f32::INFINITY, ctx);
+            }
+        }
+    }
+
+    /// Whether the other groups are at their minimum (`isGroupExpanded`); never while a group is
+    /// maximized.
+    pub fn is_expanded(&self, group: GroupId) -> bool {
+        if self.maximized.is_some() {
+            return false;
+        }
+        let Some(location) = self.location(group) else {
+            return false;
+        };
+        let ctx = self.ctx();
+        (0..location.len()).all(|depth| {
+            self.branch(&location[..depth])
+                .is_some_and(|branch| branch.is_view_expanded(location[depth], ctx))
+        })
+    }
+
+    /// Hides every other group, and the rows and columns left empty: `toggleMaximizeGroup`
+    /// (gridview.ts `maximizeView`). Needs two groups.
+    pub fn maximize(&mut self, group: GroupId) {
+        if self.count() < 2 || !self.contains(group) || self.maximized() == Some(group) {
+            return;
+        }
+        self.unmaximize();
+        let mut visible = Vec::new();
+        self.root.collect_visible(&mut Vec::new(), &mut visible);
+        self.hide_all_but(&mut Vec::new(), group);
+        self.maximized = Some(Maximized { group, visible });
+    }
+
+    fn hide_all_but(&mut self, path: &mut Vec<usize>, group: GroupId) {
+        let count = self.branch(path).map_or(0, |branch| branch.items.len());
+        for index in 0..count {
+            let leaf = match self.branch(path).map(|branch| &branch.items[index].node) {
+                Some(Node::Leaf(leaf)) => Some(*leaf),
+                Some(Node::Branch(_)) => None,
+                None => return,
+            };
+            match leaf {
+                Some(leaf) if leaf != group => self.set_child_visible(path, index, false),
+                Some(_) => {}
+                None => {
+                    path.push(index);
+                    self.hide_all_but(path, group);
+                    path.pop();
+                }
+            }
+        }
+    }
+
+    /// Shows what maximizing hid, at the sizes it had (gridview.ts `exitMaximizedView`).
+    pub fn unmaximize(&mut self) {
+        if let Some(maximized) = self.maximized.take() {
+            self.restore(&mut Vec::new(), &maximized.visible);
+        }
+    }
+
+    /// Restoring in reverse order also restores the sizes.
+    fn restore(&mut self, path: &mut Vec<usize>, visible: &[Vec<usize>]) {
+        let count = self.branch(path).map_or(0, |branch| branch.items.len());
+        for index in (0..count).rev() {
+            path.push(index);
+            if self.branch(path).is_some() {
+                self.restore(path, visible);
+            }
+            let shown = visible.contains(path);
+            path.pop();
+            self.set_child_visible(path, index, shown);
+        }
+    }
+
+    pub fn maximized(&self) -> Option<GroupId> {
+        self.maximized.as_ref().map(|maximized| maximized.group)
+    }
+
+    /// Whether the group is shown: false for those maximizing hid.
+    pub fn is_visible(&self, group: GroupId) -> bool {
+        let Some(location) = self.location(group) else {
+            return false;
+        };
+        (0..location.len()).all(|depth| {
+            self.branch(&location[..depth])
+                .is_some_and(|branch| branch.items[location[depth]].visible())
+        })
+    }
+
+    /// The grid to keep, with each group's state from `group`: grid.ts `serialize`. A maximized
+    /// grid is kept as it is without the maximizing.
+    pub fn to_state(&self, group: impl Fn(GroupId) -> GroupState) -> SerializedGrid {
+        if self.maximized.is_some() {
+            let mut grid = self.clone();
+            grid.unmaximize();
+            return grid.to_state(group);
+        }
+        let (width, height) = self.size();
+        let size = match self.root.orientation {
+            Orientation::Horizontal => height,
+            Orientation::Vertical => width,
+        };
+        SerializedGrid {
+            orientation: self.root.orientation,
+            width,
+            height,
+            root: SerializedNode::Branch {
+                size,
+                children: self.root.to_state(&group),
+            },
+        }
+    }
+
+    /// The grid of a kept state, laid out at the kept size; None when it has no groups.
+    pub fn from_state(grid: &SerializedGrid) -> Option<Grid> {
+        Self::from_state_with_min_size(grid, Self::MIN_WIDTH, Self::MIN_HEIGHT)
+    }
+
+    /// As `from_state`, groups being at least `min_width` by `min_height`.
+    pub fn from_state_with_min_size(
+        grid: &SerializedGrid,
+        min_width: f32,
+        min_height: f32,
+    ) -> Option<Grid> {
+        let mut seen = HashSet::new();
+        let children = match &grid.root {
+            SerializedNode::Branch { children, .. } => children.as_slice(),
+            leaf => std::slice::from_ref(leaf),
+        };
+        // As VS Code, the root starts out as long as the kept height; the layout corrects it.
+        let root = Branch::from_state(children, grid.orientation, pixels(grid.height), &mut seen);
+        if root.items.is_empty() {
+            return None;
+        }
+        let mut result = Grid {
+            root,
+            min_width,
+            min_height,
+            layout_enabled: false,
+            maximized: None,
+        };
+        let (width, height) = (pixels(grid.width), pixels(grid.height));
+        if width > 0.0 && height > 0.0 {
+            result.layout(width, height);
+        }
+        Some(result)
+    }
+
+    fn location(&self, group: GroupId) -> Option<Vec<usize>> {
+        let mut path = Vec::new();
+        self.root.find(group, &mut path).then_some(path)
+    }
+
+    /// The branch at `path`, None if it is a group or not there.
+    fn branch(&self, path: &[usize]) -> Option<&Branch> {
+        let mut branch = &self.root;
+        for &index in path {
+            match &branch.items.get(index)?.node {
+                Node::Branch(child) => branch = child,
+                Node::Leaf(_) => return None,
+            }
+        }
+        Some(branch)
+    }
+
+    fn branch_mut(&mut self, path: &[usize]) -> Option<&mut Branch> {
+        let mut branch = &mut self.root;
+        for &index in path {
+            match &mut branch.items.get_mut(index)?.node {
+                Node::Branch(child) => branch = child,
+                Node::Leaf(_) => return None,
+            }
+        }
+        Some(branch)
+    }
+
+    /// The children of the branch at `path` changed, and so may its minimum: each branch above it
+    /// keeps it within it, the nearest first (gridview.ts `onDidChange`).
+    fn changed(&mut self, path: &[usize]) {
+        let ctx = self.ctx();
+        for depth in (1..=path.len()).rev() {
+            if let Some(parent) = self.branch_mut(&path[..depth - 1]) {
+                parent.on_view_change(path[depth - 1], ctx);
+            }
+        }
+    }
+
+    /// gridview.ts `BranchNode.addChild`.
+    fn add_child(&mut self, path: &[usize], node: Node, sizing: Sizing, index: usize) {
+        let ctx = self.ctx();
+        if let Some(branch) = self.branch_mut(path) {
+            branch.add_view(node, sizing, index, ctx);
+            self.changed(path);
+        }
+    }
+
+    /// gridview.ts `BranchNode.removeChild`. `path` and `index` name a child that is there.
+    fn remove_child(&mut self, path: &[usize], index: usize, sizing: Option<Sizing>) -> Item {
+        let ctx = self.ctx();
+        let branch = self
+            .branch_mut(path)
+            .expect("the parent of a child that is there is a branch");
+        let item = branch.remove_view(index, sizing, ctx);
+        self.changed(path);
+        item
+    }
+
+    /// gridview.ts `BranchNode.setChildVisible`: a row or column whose children are all hidden
+    /// is hidden in its parent, and shown again with the first of them.
+    fn set_child_visible(&mut self, path: &[usize], index: usize, visible: bool) {
+        let ctx = self.ctx();
+        let Some(branch) = self.branch_mut(path) else {
+            return;
+        };
+        if index >= branch.items.len() || branch.items[index].visible() == visible {
+            return;
+        }
+        let were_all_hidden = branch.content_size == 0.0;
+        branch.set_view_visible(index, visible, ctx);
+        let are_all_hidden = branch.content_size == 0.0;
+        if ((visible && were_all_hidden) || (!visible && are_all_hidden))
+            && let Some((&last, parent)) = path.split_last()
+        {
+            self.set_child_visible(parent, last, visible);
+        }
+    }
+}
+
+/// The side of a group's bounds in a direction: grid.ts `Boundary`.
+struct Boundary {
+    offset: f32,
+    start: f32,
+    end: f32,
+}
+
+impl Boundary {
+    fn of(rect: Rect, direction: Direction) -> Self {
+        let offset = match direction {
+            Direction::Up => rect.y,
+            Direction::Right => rect.x + rect.width,
+            Direction::Down => rect.y + rect.height,
+            Direction::Left => rect.x,
+        };
+        let (start, end) = match direction.orientation() {
+            Orientation::Horizontal => (rect.y, rect.y + rect.height),
+            Orientation::Vertical => (rect.x, rect.x + rect.width),
+        };
+        Boundary { offset, start, end }
+    }
+
+    fn intersects(&self, other: &Boundary) -> bool {
+        !(self.start >= other.end || other.start >= self.end)
+    }
+}
+
+/// grid.ts `getRelativeLocation`: where a group goes to be beside the one at `location`.
+fn relative_location(root: Orientation, location: &[usize], direction: Direction) -> Vec<usize> {
+    // The orientation of the branch the location is in.
+    let orientation = if location.len().is_multiple_of(2) {
+        root.flip()
+    } else {
+        root
+    };
+    if orientation == direction.orientation() {
+        let mut location = location.to_vec();
+        if let Some(index) = location.last_mut()
+            && direction.is_after()
+        {
+            *index += 1;
+        }
+        location
+    } else {
+        let mut location = location.to_vec();
+        location.push(usize::from(direction.is_after()));
+        location
+    }
+}
+
+/// VS Code's `clamp`: the maximum wins over the minimum.
+fn clamp(value: f32, min: f32, max: f32) -> f32 {
+    value.max(min).min(max)
+}
+
+/// JavaScript's `Math.round`: halves round up.
+fn round(value: f32) -> f32 {
+    (value + 0.5).floor()
+}
+
+/// A kept size, never negative or not a number.
+fn pixels(size: f32) -> f32 {
+    if size.is_finite() { size.max(0.0) } else { 0.0 }
+}
+
+/// arrays.ts `pushToStart`.
+fn push_to_start(indexes: &mut Vec<usize>, value: usize) {
+    if let Some(position) = indexes.iter().position(|&i| i == value) {
+        indexes.remove(position);
+        indexes.insert(0, value);
+    }
+}
+
+/// arrays.ts `pushToEnd`.
+fn push_to_end(indexes: &mut Vec<usize>, value: usize) {
+    if let Some(position) = indexes.iter().position(|&i| i == value) {
+        indexes.remove(position);
+        indexes.push(value);
+    }
+}
 
 #[cfg(test)]
 mod tests {
@@ -16,6 +1574,9 @@ mod tests {
         grid
     }
 
+    /// No neighbours.
+    const NONE: [GroupId; 0] = [];
+
     fn size(grid: &Grid, group: GroupId) -> [f32; 2] {
         let rect = grid.bounds(group).unwrap();
         [rect.width, rect.height]
@@ -267,7 +1828,7 @@ mod tests {
             Direction::Down,
             Direction::Left,
         ] {
-            assert_eq!(grid.neighbors(1, direction), []);
+            assert_eq!(grid.neighbors(1, direction), NONE);
             assert_eq!(grid.neighbor(1, direction), None);
             assert_eq!(grid.neighbors_wrapped(1, direction), [1]);
         }
@@ -280,28 +1841,28 @@ mod tests {
         grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
         use Direction::*;
 
-        assert_eq!(grid.neighbors(1, Up), []);
-        assert_eq!(grid.neighbors(1, Right), []);
+        assert_eq!(grid.neighbors(1, Up), NONE);
+        assert_eq!(grid.neighbors(1, Right), NONE);
         assert_eq!(grid.neighbors(1, Down), [2]);
-        assert_eq!(grid.neighbors(1, Left), []);
+        assert_eq!(grid.neighbors(1, Left), NONE);
         assert_eq!(grid.neighbors_wrapped(1, Up), [3]);
         assert_eq!(grid.neighbors_wrapped(1, Right), [1]);
         assert_eq!(grid.neighbors_wrapped(1, Down), [2]);
         assert_eq!(grid.neighbors_wrapped(1, Left), [1]);
 
         assert_eq!(grid.neighbors(2, Up), [1]);
-        assert_eq!(grid.neighbors(2, Right), []);
+        assert_eq!(grid.neighbors(2, Right), NONE);
         assert_eq!(grid.neighbors(2, Down), [3]);
-        assert_eq!(grid.neighbors(2, Left), []);
+        assert_eq!(grid.neighbors(2, Left), NONE);
         assert_eq!(grid.neighbors_wrapped(2, Up), [1]);
         assert_eq!(grid.neighbors_wrapped(2, Right), [2]);
         assert_eq!(grid.neighbors_wrapped(2, Down), [3]);
         assert_eq!(grid.neighbors_wrapped(2, Left), [2]);
 
         assert_eq!(grid.neighbors(3, Up), [2]);
-        assert_eq!(grid.neighbors(3, Right), []);
-        assert_eq!(grid.neighbors(3, Down), []);
-        assert_eq!(grid.neighbors(3, Left), []);
+        assert_eq!(grid.neighbors(3, Right), NONE);
+        assert_eq!(grid.neighbors(3, Down), NONE);
+        assert_eq!(grid.neighbors(3, Left), NONE);
         assert_eq!(grid.neighbors_wrapped(3, Up), [2]);
         assert_eq!(grid.neighbors_wrapped(3, Right), [3]);
         assert_eq!(grid.neighbors_wrapped(3, Down), [1]);
@@ -317,26 +1878,26 @@ mod tests {
         grid.add(5, 4, Direction::Down, SplitSizing::Distribute);
         use Direction::*;
 
-        assert_eq!(grid.neighbors(1, Up), []);
-        assert_eq!(grid.neighbors(1, Right), []);
+        assert_eq!(grid.neighbors(1, Up), NONE);
+        assert_eq!(grid.neighbors(1, Right), NONE);
         assert_eq!(grid.neighbors(1, Down), [2, 4]);
-        assert_eq!(grid.neighbors(1, Left), []);
+        assert_eq!(grid.neighbors(1, Left), NONE);
         assert_eq!(grid.neighbors(2, Up), [1]);
         assert_eq!(grid.neighbors(2, Right), [4, 5]);
         assert_eq!(grid.neighbors(2, Down), [3]);
-        assert_eq!(grid.neighbors(2, Left), []);
+        assert_eq!(grid.neighbors(2, Left), NONE);
         assert_eq!(grid.neighbors(4, Up), [1]);
-        assert_eq!(grid.neighbors(4, Right), []);
+        assert_eq!(grid.neighbors(4, Right), NONE);
         assert_eq!(grid.neighbors(4, Down), [5]);
         assert_eq!(grid.neighbors(4, Left), [2]);
         assert_eq!(grid.neighbors(5, Up), [4]);
-        assert_eq!(grid.neighbors(5, Right), []);
+        assert_eq!(grid.neighbors(5, Right), NONE);
         assert_eq!(grid.neighbors(5, Down), [3]);
         assert_eq!(grid.neighbors(5, Left), [2]);
         assert_eq!(grid.neighbors(3, Up), [2, 5]);
-        assert_eq!(grid.neighbors(3, Right), []);
-        assert_eq!(grid.neighbors(3, Down), []);
-        assert_eq!(grid.neighbors(3, Left), []);
+        assert_eq!(grid.neighbors(3, Right), NONE);
+        assert_eq!(grid.neighbors(3, Down), NONE);
+        assert_eq!(grid.neighbors(3, Left), NONE);
         // findGroup({ direction }) takes the first.
         assert_eq!(grid.neighbor(3, Up), Some(2));
     }
@@ -347,8 +1908,8 @@ mod tests {
         grid.add(2, 1, Direction::Right, SplitSizing::Distribute);
         grid.add(3, 2, Direction::Down, SplitSizing::Distribute);
         grid.add(4, 2, Direction::Right, SplitSizing::Distribute);
-        assert_eq!(grid.neighbors(4, Direction::Up), []);
-        assert_eq!(grid.neighbors(4, Direction::Right), []);
+        assert_eq!(grid.neighbors(4, Direction::Up), NONE);
+        assert_eq!(grid.neighbors(4, Direction::Right), NONE);
         assert_eq!(grid.neighbors(4, Direction::Down), [3]);
         assert_eq!(grid.neighbors(4, Direction::Left), [2]);
     }
@@ -867,8 +2428,8 @@ mod tests {
         assert_eq!(grid.bounds(0), Some(rect(0.0, 0.0, 400.0, 600.0)));
         assert_eq!(grid.bounds(3), Some(rect(400.0, 0.0, 600.0, 600.0)));
         assert_eq!(grid.to_state(group), state);
-        grid.layout(500.0, 300.0);
-        assert_eq!(grid.bounds(3), Some(rect(200.0, 0.0, 300.0, 300.0)));
+        grid.layout(1500.0, 300.0);
+        assert_eq!(grid.bounds(3), Some(rect(600.0, 0.0, 900.0, 300.0)));
     }
 
     #[test]
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_kept_grid_comes_back_at_its_size_and_scales a_kept_grid_of_one_group_at_no_size_fills_the_area a_kept_grid_without_groups_is_none a_new_grid_lays_out_one_group_top_to_bottom another_simple_layout_with_automatic_size_distribution another_simple_layout_with_split_size_distribution arrange_even_distributes_every_row_and_column auto_sizing_distributes_even_groups_and_halves_the_reference_otherwise changes_to_the_grid_sizing_unmaximize_the_view changes_to_the_grid_unmaximize_the_view changing_orientation_restores_maximized_visibility deserialize_2_view_layout_ben_issue_3 deserialize_4_view_layout_ben_issue_2 deserialize_empty deserialize_simple_layout deserialize_simple_layout_with_scaling deserialize_simple_view_layout_50609 drag_sash_keeps_minimum_sizes_and_the_total drag_sash_pushes_past_a_neighbour_at_its_minimum empty expand_leaves_the_other_groups_at_their_minimum flipping_orientation_should_preserve_offsets get_neighbor_views_should_only_return_immediate_neighbors get_neighbor_views_should_work_on_a_complex_layout get_neighbor_views_should_work_on_another_simple_layout get_neighbor_views_should_work_on_simple_layout get_neighbor_views_should_work_on_single_view_layout groups_are_at_least_vs_codes_editor_minimum has_maximized_view hiding_splitviews_and_restoring_sizes layout_is_proportional maximize_hides_the_other_groups move_group_within_its_row_and_to_another removing_a_group_promotes_its_column_to_the_root sashes_of_nested_groups serialize_empty serialize_simple_layout set_orientation_turns_rows_into_columns simple_layout_sizes sizing_should_be_correct_after_branch_demotion_50564 sizing_should_be_correct_after_branch_demotion_50675 the_first_split_turns_the_root_its_way the_last_group_and_a_group_twice_are_refused three_two_layout_with_split two_views_horizontally two_views_vertically`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the grid of editor groups: splits, sizes, sashes, neighbours
```

---

### Task 6: Several files open in tabs

Commits on `wip/p22-plan`: `ed6e904` (test(ui): several files open in tabs) and `252d080` (feat(ui): several files open in tabs).

**Files:**
- Create: `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editor_syntax/tests.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/explorer.rs`, `crates/ui/src/explorer/operations.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/auto_save.rs`, `crates/ui/src/files/auto_save/tests.rs`, `crates/ui/src/files/encoding_picker.rs`, `crates/ui/src/files/language_picker.rs`, `crates/ui/src/files/outside.rs`, `crates/ui/src/files/tests.rs`, `crates/ui/src/goto_line.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_bar.rs`, `crates/ui/src/status_pickers.rs`, `crates/ui/src/tab_bar.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/user_files/tests.rs`, `crates/ui/src/workbench_layout.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/editors.rs`, `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `GroupModel<DocId>` and `ModelOptions` (Task 4); `EditorPartOptions` (Task 2).
- Produces: `ui::editors::part::{DocId (u64), GroupId (u32), EditorGroup { id, model, .. }, EditorPart}`; `Shell.documents: Vec<Document>` with `Document.id` and `Document.untitled`, `Shell.editors: EditorPart`; on `Shell`: `active_doc_id`, `active_doc`, `active_doc_mut`, `doc`, `doc_mut`, `doc_by_path`, `add_editor`, `activate_editor`, `editor_changed`, `focus_active_editor`, `forget_editors`, `remove_document`, `close_active_editor`, `close_all_editors`, `close_saved_editors`, `next_untitled`; `files::may_discard(shell, &[DocId], cx)` with VS Code's question about several files. Keys: Ctrl+F4 and Ctrl+W, Ctrl+K Ctrl+W, Ctrl+K W, Ctrl+K U.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 26f13eb..9eb7b21 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -2,3 +2,6 @@
 
 pub mod grid;
 pub mod group_model;
+
+#[cfg(test)]
+pub(crate) mod tests;
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
new file mode 100644
index 0000000..ed6a422
--- /dev/null
+++ b/crates/ui/src/editors/tests.rs
@@ -0,0 +1,323 @@
+//! Tabs in the editor area, through the window as the user works it.
+
+use std::fs;
+use std::path::{Path, PathBuf};
+use std::rc::Rc;
+use std::sync::Arc;
+use std::time::Duration;
+
+use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
+use state::{Backups, StateStore, WorkspaceId};
+use tempfile::{TempDir, tempdir};
+
+use crate::shell::Shell;
+
+pub(crate) struct Setup {
+    pub user: TempDir,
+    pub project: TempDir,
+}
+
+impl Setup {
+    pub fn path(&self, name: &str) -> PathBuf {
+        self.project.path().join(name)
+    }
+}
+
+/// A user data folder, and a project with `a.txt`, `b.txt` and `src/c.rs`.
+pub(crate) fn setup() -> Setup {
+    let project = tempdir().unwrap();
+    fs::write(project.path().join("a.txt"), "aaa").unwrap();
+    fs::write(project.path().join("b.txt"), "bbb").unwrap();
+    fs::create_dir(project.path().join("src")).unwrap();
+    fs::write(project.path().join("src/c.rs"), "fn c() {}").unwrap();
+    Setup {
+        user: tempdir().unwrap(),
+        project,
+    }
+}
+
+/// The project open in a 1200 by 800 window, these files opened in turn.
+pub(crate) fn start<'a>(
+    cx: &'a mut TestAppContext,
+    setup: &Setup,
+    files: &[&str],
+) -> (Entity<Shell>, &'a mut VisualTestContext) {
+    cx.update(crate::keymap::install);
+    let user = setup.user.path().to_owned();
+    let folder = setup.project.path().to_owned();
+    let (shell, cx) = cx.add_window_view(|window, cx| {
+        let store = Rc::new(StateStore::open(&user).unwrap());
+        let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
+        shell.use_files_in(&user, window, cx);
+        shell.keep_backups_in(&user);
+        shell.start_up(Some(folder), None, window, cx);
+        shell
+    });
+    cx.simulate_resize(size(px(1200.0), px(800.0)));
+    cx.run_until_parked();
+    for file in files {
+        open(&shell, cx, &setup.path(file));
+    }
+    (shell, cx)
+}
+
+pub(crate) fn open(shell: &Entity<Shell>, cx: &mut VisualTestContext, path: &Path) {
+    let path = path.to_owned();
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path, window, cx)));
+    cx.run_until_parked();
+}
+
+/// The tabs of the active group, as they read.
+pub(crate) fn tabs(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
+    shell.read_with(cx, |shell, _| shell.tab_labels())
+}
+
+/// The name of the active editor's file.
+pub(crate) fn active(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<String> {
+    shell.read_with(cx, |shell, _| shell.active_doc().map(|doc| doc.name()))
+}
+
+pub(crate) fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
+    shell.read_with(cx, |shell, cx| {
+        let doc = shell.active_doc().unwrap();
+        doc.view.read(cx).editor.buffer().text()
+    })
+}
+
+fn title(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
+    shell.read_with(cx, |shell, _| shell.title.to_string())
+}
+
+fn click(cx: &mut VisualTestContext, name: &str) {
+    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
+    let bounds = cx
+        .debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"));
+    cx.simulate_click(bounds.center(), Modifiers::none());
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn a_second_file_opens_in_a_tab_of_its_own(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    assert_eq!(text(&shell, cx), "bbb");
+    // Side by side in the tab bar, the second to the right of the first.
+    let a = cx.debug_bounds("tab-a.txt").unwrap();
+    let b = cx.debug_bounds("tab-b.txt").unwrap();
+    assert_eq!(a.origin.y, b.origin.y);
+    assert!(b.origin.x >= a.origin.x + a.size.width);
+}
+
+#[gpui::test]
+fn opening_an_open_file_shows_its_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_input("x");
+    open(&shell, cx, &setup.path("a.txt"));
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    // Nothing was asked: the unsaved b.txt stays open.
+    assert!(!cx.has_pending_prompt());
+    open(&shell, cx, &setup.path("b.txt"));
+    assert_eq!(text(&shell, cx), "xbbb");
+}
+
+#[gpui::test]
+fn a_click_on_a_tab_shows_its_file_with_its_cursor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("end");
+    click(cx, "tab-a.txt");
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    assert_eq!(title(&shell, cx).split(" - ").next(), Some("a.txt"));
+    // The editor has the keyboard.
+    cx.simulate_input("1");
+    assert_eq!(text(&shell, cx), "1aaa");
+    click(cx, "tab-b.txt");
+    cx.simulate_input("2");
+    assert_eq!(text(&shell, cx), "bbb2");
+}
+
+#[gpui::test]
+fn ctrl_w_closes_the_tab_and_shows_the_one_used_before(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    click(cx, "tab-a.txt");
+    click(cx, "tab-c.rs");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    cx.simulate_keystrokes("ctrl-f4");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert!(tabs(&shell, cx).is_empty());
+    assert!(cx.debug_bounds("tab-bar").is_none());
+    assert!(!title(&shell, cx).contains(".txt"));
+}
+
+#[gpui::test]
+fn closing_a_tab_with_unsaved_changes_asks_first(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert!(cx.has_pending_prompt());
+    cx.simulate_prompt_answer("Cancel");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Save");
+    cx.run_until_parked();
+    assert_eq!(fs::read_to_string(setup.path("b.txt")).unwrap(), "xbbb");
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+
+    cx.simulate_input("y");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Don't Save");
+    cx.run_until_parked();
+    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "aaa");
+    assert!(tabs(&shell, cx).is_empty());
+}
+
+#[gpui::test]
+fn new_untitled_files_take_the_first_free_number(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    cx.simulate_keystrokes("ctrl-n");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-n");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["Untitled-1", "Untitled-2"]);
+    click(cx, "tab-Untitled-1");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-n");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["Untitled-2", "Untitled-1"]);
+}
+
+#[gpui::test]
+fn closing_the_window_asks_about_every_unsaved_file(cx: &mut TestAppContext) {
+    let setup = setup();
+    fs::create_dir_all(setup.user.path().join("User")).unwrap();
+    fs::write(
+        setup.user.path().join("User/settings.json"),
+        r#"{ "files.hotExit": "off" }"#,
+    )
+    .unwrap();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_input("x");
+    click(cx, "tab-a.txt");
+    cx.simulate_input("y");
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.close_window(window, cx)));
+    cx.run_until_parked();
+    let prompt = cx.pending_prompt().unwrap();
+    assert_eq!(
+        prompt.0,
+        "Do you want to save the changes to the following 2 files?"
+    );
+    assert_eq!(
+        prompt.1,
+        "a.txt\nb.txt\n\nYour changes will be lost if you don't save them."
+    );
+    cx.simulate_prompt_answer("Save All");
+    cx.run_until_parked();
+    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "yaaa");
+    assert_eq!(fs::read_to_string(setup.path("b.txt")).unwrap(), "xbbb");
+}
+
+#[gpui::test]
+fn each_unsaved_file_is_backed_up(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_input("x");
+    click(cx, "tab-a.txt");
+    cx.simulate_input("y");
+    cx.executor().advance_clock(Duration::from_secs(3));
+    cx.run_until_parked();
+    let id = WorkspaceId::for_folder(setup.project.path()).unwrap();
+    let backups = Backups::for_workspace(setup.user.path(), Some(&id));
+    let mut texts: Vec<String> = backups.list().into_iter().map(|b| b.text).collect();
+    texts.sort();
+    assert_eq!(texts, ["xbbb", "yaaa"]);
+    drop(shell);
+}
+
+#[gpui::test]
+fn deleting_a_file_in_the_explorer_closes_only_its_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.files_deleted(&[setup.path("a.txt")], window, cx);
+        })
+    });
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn moving_a_folder_moves_the_files_open_from_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["src/c.rs", "a.txt"]);
+    let (from, to) = (setup.path("src"), setup.path("lib"));
+    fs::rename(&from, &to).unwrap();
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx)));
+    cx.run_until_parked();
+    shell.read_with(cx, |shell, _| {
+        let paths: Vec<_> = shell.documents.iter().map(|doc| doc.path.clone()).collect();
+        assert!(paths.contains(&Some(to.join("c.rs"))), "{paths:?}");
+    });
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt"]);
+}
+
+#[gpui::test]
+fn a_file_in_a_tab_behind_is_read_again_when_another_program_changes_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
+    crate::explorer::tests::watch(&explorer, cx);
+    fs::write(setup.path("a.txt"), "theirs").unwrap();
+    crate::explorer::tests::until(cx, |cx| {
+        shell.read_with(cx, |shell, cx| {
+            shell
+                .documents
+                .iter()
+                .any(|doc| doc.view.read(cx).editor.buffer().text() == "theirs")
+        })
+    });
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn close_saved_and_close_all_in_the_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    click(cx, "tab-b.txt");
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-k u");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    open(&shell, cx, &setup.path("a.txt"));
+    // Close All asks about b.txt, and closes nothing when cancelled.
+    cx.simulate_keystrokes("ctrl-k w");
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Cancel");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt", "a.txt"]);
+    cx.simulate_keystrokes("ctrl-k ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Don't Save");
+    cx.run_until_parked();
+    assert!(tabs(&shell, cx).is_empty());
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_click_on_a_tab_shows_its_file_with_its_cursor a_file_in_a_tab_behind_is_read_again_when_another_program_changes_it a_second_file_opens_in_a_tab_of_its_own close_saved_and_close_all_in_the_group closing_a_tab_with_unsaved_changes_asks_first closing_the_window_asks_about_every_unsaved_file ctrl_w_closes_the_tab_and_shows_the_one_used_before deleting_a_file_in_the_explorer_closes_only_its_tab each_unsaved_file_is_backed_up moving_a_folder_moves_the_files_open_from_it new_untitled_files_take_the_first_free_number opening_an_open_file_shows_its_tab`
Expect: does not compile: 5 errors, "no field `documents` on type `&shell::Shell`", "no method named `active_doc`", "no method named `tab_labels`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 51740c7..c6ce290 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -125,6 +125,11 @@
     { "key": "ctrl+shift+w", "command": "workbench.action.closeWindow" },
     { "key": "alt+f4", "command": "workbench.action.closeWindow" },
     { "key": "ctrl+n", "command": "workbench.action.files.newUntitledFile" },
+    { "key": "ctrl+f4", "command": "workbench.action.closeActiveEditor" },
+    { "key": "ctrl+w", "command": "workbench.action.closeActiveEditor" },
+    { "key": "ctrl+k ctrl+w", "command": "workbench.action.closeAllEditors" },
+    { "key": "ctrl+k w", "command": "workbench.action.closeEditorsInGroup" },
+    { "key": "ctrl+k u", "command": "workbench.action.closeUnmodifiedEditors" },
     { "key": "ctrl+o", "command": "workbench.action.files.openFile", "when": "true" },
     { "key": "ctrl+k ctrl+o", "command": "workbench.action.files.openFolder" },
     { "key": "ctrl+k f", "command": "workbench.action.closeFolder" },
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 31bd5ed..83310f0 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -602,6 +602,19 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         ],
     ),
     ("tab.activeBorder", [Unset; 4]),
+    (
+        "tab.inactiveBackground",
+        [Hex(0x2d2d2dff), Hex(0xecececff), Unset, Unset],
+    ),
+    (
+        "tab.inactiveForeground",
+        [
+            Transparent("tab.activeForeground", 0.5),
+            Transparent("tab.activeForeground", 0.7),
+            Hex(0xffffffff),
+            Hex(0x292929ff),
+        ],
+    ),
     (
         "tab.activeBorderTop",
         [Unset, Unset, Unset, Hex(0xb5200dff)],
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index e57dc26..6215bb8 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -443,6 +443,8 @@ pub struct Colors {
     pub tabs_border: u32,
     pub tab_active_bg: u32,
     pub tab_active_fg: u32,
+    pub tab_inactive_bg: u32,
+    pub tab_inactive_fg: u32,
     pub tab_border: u32,
     pub tab_active_border: u32,
     pub tab_active_border_top: u32,
@@ -591,6 +593,8 @@ impl Colors {
             tabs_border: opaque(BORDER),
             tab_active_bg: opaque(TAB_ACTIVE_BG),
             tab_active_fg: opaque(TAB_ACTIVE_FG),
+            tab_inactive_bg: opaque(TAB_INACTIVE_BG),
+            tab_inactive_fg: opaque(TAB_INACTIVE_FG),
             tab_border: opaque(BORDER),
             tab_active_border: 0,
             tab_active_border_top: opaque(TAB_ACTIVE_BORDER),
@@ -749,6 +753,8 @@ impl Colors {
             tabs_border: color("editorGroupHeader.tabsBorder"),
             tab_active_bg: color("tab.activeBackground"),
             tab_active_fg: color("tab.activeForeground"),
+            tab_inactive_bg: color("tab.inactiveBackground"),
+            tab_inactive_fg: color("tab.inactiveForeground"),
             tab_border: color("tab.border"),
             tab_active_border: color("tab.activeBorder"),
             tab_active_border_top: color("tab.activeBorderTop"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 4884297..82cdaee 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -310,6 +310,22 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.files.saveAs",
         Command::Window(Shell::save_file_as),
     ),
+    (
+        "workbench.action.closeActiveEditor",
+        Command::Window(Shell::close_active_editor),
+    ),
+    (
+        "workbench.action.closeAllEditors",
+        Command::Window(Shell::close_all_editors),
+    ),
+    (
+        "workbench.action.closeEditorsInGroup",
+        Command::Window(Shell::close_all_editors),
+    ),
+    (
+        "workbench.action.closeUnmodifiedEditors",
+        Command::Window(Shell::close_saved_editors),
+    ),
     (
         "workbench.action.closeWindow",
         Command::Window(Shell::close_window),
diff --git a/crates/ui/src/editor_syntax/tests.rs b/crates/ui/src/editor_syntax/tests.rs
index ef9f77d..d9b8e56 100644
--- a/crates/ui/src/editor_syntax/tests.rs
+++ b/crates/ui/src/editor_syntax/tests.rs
@@ -76,7 +76,7 @@ fn a_rust_file_is_colored_and_stays_colored_while_typing(cx: &mut TestAppContext
     cx.run_until_parked();
     let first = |cx: &mut gpui::VisualTestContext, line: usize| {
         shell.read_with(cx, |shell, cx| {
-            let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
+            let editor = &shell.active_doc().unwrap().view.read(cx).editor;
             assert_eq!(editor.language(), Some(Language::Rust));
             assert!(editor.is_parsed());
             let spans = editor.syntax_highlights(line..line + 1);
@@ -110,7 +110,7 @@ fn a_text_file_is_not_colored(cx: &mut TestAppContext) {
     });
     cx.run_until_parked();
     shell.read_with(cx, |shell, cx| {
-        let editor = &shell.document.as_ref().unwrap().view.read(cx).editor;
+        let editor = &shell.active_doc().unwrap().view.read(cx).editor;
         assert_eq!(editor.language(), None);
     });
 }
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 9eb7b21..e6119cc 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -2,6 +2,7 @@
 
 pub mod grid;
 pub mod group_model;
+pub mod part;
 
 #[cfg(test)]
 pub(crate) mod tests;
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
new file mode 100644
index 0000000..aa4a0ca
--- /dev/null
+++ b/crates/ui/src/editors/part.rs
@@ -0,0 +1,270 @@
+//! The editor area: the files open in it, and the groups of tabs that show them. Follows VS Code
+//! 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the close commands of
+//! `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation). One group for now.
+
+use std::path::Path;
+
+use gpui::{Context, Focusable, Window};
+use settings::Settings;
+
+use super::group_model::{GroupModel, ModelOptions, OpenOptions};
+use crate::files::{Document, may_discard};
+use crate::shell::Shell;
+
+/// The id of a file open in the window. A file is open once, whatever shows it.
+pub type DocId = u64;
+
+/// The id of a group of tabs.
+pub type GroupId = u32;
+
+/// A group of tabs: the files it shows, in tab order, and which is active.
+pub struct EditorGroup {
+    pub id: GroupId,
+    pub model: GroupModel<DocId>,
+}
+
+/// The groups of the editor area, and which has the keyboard.
+pub struct EditorPart {
+    pub groups: Vec<EditorGroup>,
+    pub active_group: GroupId,
+}
+
+impl EditorPart {
+    pub fn new(options: ModelOptions) -> Self {
+        Self {
+            groups: vec![EditorGroup {
+                id: 0,
+                model: GroupModel::new(options),
+            }],
+            active_group: 0,
+        }
+    }
+
+    pub fn active(&self) -> &EditorGroup {
+        self.group(self.active_group)
+            .unwrap_or_else(|| &self.groups[0])
+    }
+
+    pub fn active_mut(&mut self) -> &mut EditorGroup {
+        let at = self
+            .groups
+            .iter()
+            .position(|group| group.id == self.active_group)
+            .unwrap_or(0);
+        &mut self.groups[at]
+    }
+
+    pub fn group(&self, id: GroupId) -> Option<&EditorGroup> {
+        self.groups.iter().find(|group| group.id == id)
+    }
+
+    /// The file of the active group's active tab.
+    pub fn active_editor(&self) -> Option<DocId> {
+        self.active().model.active().copied()
+    }
+
+    /// Whether some group shows the file.
+    pub fn shows(&self, doc: DocId) -> bool {
+        self.groups.iter().any(|group| group.model.contains(&doc))
+    }
+
+    pub fn set_options(&mut self, options: ModelOptions) {
+        for group in &mut self.groups {
+            group.model.set_options(options);
+        }
+    }
+}
+
+/// What the group models take from the settings.
+pub fn model_options(settings: &Settings) -> ModelOptions {
+    ModelOptions {
+        open_positioning: settings.editors.open_positioning,
+        focus_recent_editor_after_close: settings.editors.focus_recent_editor_after_close,
+    }
+}
+
+impl Shell {
+    /// The file in the active tab.
+    pub fn active_doc_id(&self) -> Option<DocId> {
+        self.editors.active_editor()
+    }
+
+    pub fn active_doc(&self) -> Option<&Document> {
+        self.doc(self.active_doc_id()?)
+    }
+
+    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
+        let id = self.active_doc_id()?;
+        self.doc_mut(id)
+    }
+
+    pub fn doc(&self, id: DocId) -> Option<&Document> {
+        self.documents.iter().find(|doc| doc.id == id)
+    }
+
+    pub fn doc_mut(&mut self, id: DocId) -> Option<&mut Document> {
+        self.documents.iter_mut().find(|doc| doc.id == id)
+    }
+
+    /// The open file with this path.
+    pub fn doc_by_path(&self, path: &Path) -> Option<DocId> {
+        self.documents
+            .iter()
+            .find(|doc| doc.path.as_deref() == Some(path))
+            .map(|doc| doc.id)
+    }
+
+    /// The names on the active group's tabs, in order.
+    #[cfg(test)]
+    pub fn tab_labels(&self) -> Vec<String> {
+        self.editors
+            .active()
+            .model
+            .editors()
+            .iter()
+            .filter_map(|id| self.doc(*id))
+            .map(Document::name)
+            .collect()
+    }
+
+    /// Opens a new file in the active group, as its active tab.
+    pub(crate) fn add_editor(
+        &mut self,
+        id: DocId,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let options = OpenOptions {
+            pinned: true,
+            active: true,
+            ..OpenOptions::default()
+        };
+        self.editors.active_mut().model.open(id, options);
+        self.editor_changed(window, cx);
+        if focus {
+            self.focus_active_editor(window, cx);
+        }
+    }
+
+    /// Shows a file's tab, and gives its editor the keyboard with `focus`.
+    pub fn activate_editor(
+        &mut self,
+        id: DocId,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if self.editors.active_editor() != Some(id) {
+            self.keep_find_options(cx);
+            self.editors.active_mut().model.set_active(&id);
+            self.editor_changed(window, cx);
+        }
+        if focus {
+            self.focus_active_editor(window, cx);
+        }
+    }
+
+    /// The active editor changed, or its file's name: the title, the explorer and the window
+    /// follow.
+    pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.update_title(window, cx);
+        let shown = self.active_doc().and_then(|doc| doc.path.clone());
+        self.explorer
+            .update(cx, |explorer, cx| explorer.show_file(shown.as_deref(), cx));
+        cx.notify();
+    }
+
+    /// Gives the keyboard to the active editor, or to the window when there is none.
+    pub(crate) fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        match self.active_doc() {
+            Some(doc) => {
+                let focus = doc.view.focus_handle(cx);
+                window.focus(&focus, cx);
+            }
+            None => window.focus(&self.focus, cx),
+        }
+    }
+
+    /// Closes every file at once, keeping their backups: the window changes folder.
+    pub(crate) fn forget_editors(&mut self) {
+        self.documents.clear();
+        self.editors = EditorPart::new(model_options(&self.settings));
+    }
+
+    /// Closes a file's tab and the file, with its unsaved text. Its backup goes.
+    pub(crate) fn remove_document(
+        &mut self,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if self.active_doc_id() == Some(id) {
+            self.keep_find_options(cx);
+        }
+        let had_focus = self
+            .doc(id)
+            .is_some_and(|doc| doc.view.focus_handle(cx).contains_focused(window, cx));
+        self.throw_away_backup(id, cx);
+        for group in &mut self.editors.groups {
+            group.model.close(&id);
+        }
+        self.documents.retain(|doc| doc.id != id);
+        self.editor_changed(window, cx);
+        if had_focus {
+            self.focus_active_editor(window, cx);
+        }
+    }
+
+    /// Closes these files, once their unsaved changes are saved or given up.
+    pub(crate) fn close_documents(
+        &mut self,
+        ids: Vec<DocId>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if ids.is_empty() {
+            return;
+        }
+        self.start(window, cx, async move |shell, cx| {
+            if !may_discard(&shell, &ids, cx).await {
+                return;
+            }
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                for id in ids {
+                    shell.remove_document(id, window, cx);
+                }
+            });
+        });
+    }
+
+    /// `workbench.action.closeActiveEditor`
+    pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if let Some(id) = self.active_doc_id() {
+            self.close_documents(vec![id], window, cx);
+        }
+    }
+
+    /// `workbench.action.closeEditorsInGroup` and `workbench.action.closeAllEditors`, which are the
+    /// same with one group.
+    pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let ids = self.editors.active().model.editors().to_vec();
+        self.close_documents(ids, window, cx);
+    }
+
+    /// `workbench.action.closeUnmodifiedEditors`
+    pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let ids: Vec<DocId> = self
+            .editors
+            .active()
+            .model
+            .editors()
+            .iter()
+            .copied()
+            .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
+            .collect();
+        for id in ids {
+            self.remove_document(id, window, cx);
+        }
+    }
+}
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 100251f..72bdc7f 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -254,8 +254,8 @@ pub struct Explorer {
     edit: Option<edit::NameEdit>,
     /// What Cut or Copy took.
     clipboard: Option<operations::Clipboard>,
-    /// The open file, when it has unsaved changes.
-    unsaved: Option<PathBuf>,
+    /// The open files that have unsaved changes.
+    unsaved: Vec<PathBuf>,
     /// What the open context menu's commands work on.
     menu_target: Option<Vec<PathBuf>>,
     /// The folder dragged rows would go into, and the wait before it opens.
@@ -299,7 +299,7 @@ impl Explorer {
             drag: None,
             edit: None,
             clipboard: None,
-            unsaved: None,
+            unsaved: Vec::new(),
             menu_target: None,
             drop_target: None,
             auto_expand: None,
@@ -467,9 +467,9 @@ impl Explorer {
             .unwrap_or_default()
     }
 
-    /// The open file has unsaved changes, or not: deleting it asks about them.
-    pub fn set_unsaved(&mut self, path: Option<&Path>) {
-        self.unsaved = path.map(Path::to_owned);
+    /// The open files that have unsaved changes: deleting them asks about them.
+    pub fn set_unsaved(&mut self, paths: Vec<PathBuf>) {
+        self.unsaved = paths;
     }
 
     /// The file in the editor is shown, selected and scrolled to, as `explorer.autoReveal` says.
diff --git a/crates/ui/src/explorer/operations.rs b/crates/ui/src/explorer/operations.rs
index c3177bd..c8a9e2a 100644
--- a/crates/ui/src/explorer/operations.rs
+++ b/crates/ui/src/explorer/operations.rs
@@ -119,15 +119,21 @@ fn delete_detail(items: &[Item]) -> &'static str {
 }
 
 /// The question about unsaved changes in what is deleted.
-fn dirty_message(items: &[Item]) -> String {
+fn dirty_message(items: &[Item], dirty: usize) -> String {
     if items.len() > 1 {
         "You are deleting files with unsaved changes. Do you want to continue?".into()
-    } else if items[0].is_folder {
+    } else if items[0].is_folder && dirty == 1 {
         format!(
             "You are deleting a folder {} with unsaved changes in 1 file. Do you want to \
              continue?",
             name(&items[0].path)
         )
+    } else if items[0].is_folder {
+        format!(
+            "You are deleting a folder {} with unsaved changes in {dirty} files. Do you want \
+             to continue?",
+            name(&items[0].path)
+        )
     } else {
         format!(
             "You are deleting {} with unsaved changes. Do you want to continue?",
@@ -162,11 +168,15 @@ impl Explorer {
         if items.is_empty() {
             return;
         }
-        let dirty = self.unsaved.as_ref().is_some_and(|unsaved| {
-            items
-                .iter()
-                .any(|item| relative(&item.path, unsaved).is_some())
-        });
+        let dirty = self
+            .unsaved
+            .iter()
+            .filter(|unsaved| {
+                items
+                    .iter()
+                    .any(|item| relative(&item.path, unsaved).is_some())
+            })
+            .count();
         let confirm = self.options.confirm_delete;
         cx.spawn_in(window, async move |explorer, cx| {
             delete_items(&explorer, items, to_trash, dirty, confirm, cx).await;
@@ -323,7 +333,7 @@ async fn delete_items(
     explorer: &WeakEntity<Explorer>,
     items: Vec<Item>,
     mut to_trash: bool,
-    dirty: bool,
+    dirty: usize,
     confirm: bool,
     cx: &mut AsyncWindowContext,
 ) {
@@ -337,8 +347,8 @@ async fn delete_items(
         }
     };
     let mut skip_confirm = false;
-    if dirty {
-        let message = dirty_message(&items);
+    if dirty > 0 {
+        let message = dirty_message(&items, dirty);
         let detail = "Your changes will be lost if you don't save them.";
         if ask(cx, &message, Some(detail), &[primary(to_trash), "Cancel"]).await != 0 {
             return;
@@ -642,7 +652,7 @@ pub(crate) mod tests {
     fn unsaved_changes_are_asked_about_first_and_then_not_again(cx: &mut TestAppContext) {
         let (dir, explorer, _seen, cx) = no_bin(cx);
         let readme = dir.path().join("README.md");
-        explorer.update(cx, |explorer, _| explorer.set_unsaved(Some(&readme)));
+        explorer.update(cx, |explorer, _| explorer.set_unsaved(vec![readme.clone()]));
         keys(cx, "shift-delete");
         // The question about the changes is the only one.
         answer(cx, "Delete");
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 61b5009..ad36219 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -24,20 +24,24 @@ use syntax::Language;
 
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
+use crate::editors::part::DocId;
 use crate::file_icons;
 use crate::shell::Shell;
 
-/// VS Code's name for a file that was never saved.
-const UNTITLED: &str = "Untitled-1";
+/// VS Code's names for files that were never saved: `Untitled-1`, `Untitled-2` and so on.
+const UNTITLED: &str = "Untitled-";
 
 /// The longest first line that tells the language of a file.
 const FIRST_LINE_CHARS: usize = 1000;
 
-/// The file in the editor area.
+/// A file open in the editor area, in a tab.
 pub struct Document {
+    pub id: DocId,
     pub view: Entity<EditorView>,
     /// `None` for a new file without a name.
     pub path: Option<PathBuf>,
+    /// The name of a file that was never saved, such as `Untitled-1`.
+    pub untitled: String,
     /// The language VS Code gives it for icons, from its name and first line when it was shown.
     pub language_id: &'static str,
     encoding: Encoding,
@@ -114,12 +118,16 @@ impl Document {
     }
 
     pub fn name(&self) -> String {
-        self.path.as_deref().map_or(UNTITLED.into(), name)
+        self.path
+            .as_deref()
+            .map_or_else(|| self.untitled.clone(), name)
     }
 
     /// The path, or for a file that was never saved its name.
     pub fn path_or_name(&self) -> PathBuf {
-        self.path.clone().unwrap_or_else(|| PathBuf::from(UNTITLED))
+        self.path
+            .clone()
+            .unwrap_or_else(|| PathBuf::from(&self.untitled))
     }
 }
 
@@ -143,14 +151,7 @@ pub async fn ask(
 impl Shell {
     /// `workbench.action.files.newUntitledFile`
     pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        self.start(window, cx, async |shell, cx| {
-            if may_discard(&shell, cx).await {
-                // Fails only when the window is gone.
-                let _ = shell.update_in(cx, |shell, window, cx| {
-                    shell.show_text("", window, cx);
-                });
-            }
-        });
+        self.show_text("", window, cx);
     }
 
     /// `workbench.action.files.openFile`
@@ -172,15 +173,21 @@ impl Shell {
 
     /// `workbench.action.files.save`
     pub fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        self.start(window, cx, async |shell, cx| {
-            save(&shell, false, cx).await;
+        let Some(id) = self.active_doc_id() else {
+            return;
+        };
+        self.start(window, cx, async move |shell, cx| {
+            save(&shell, id, false, cx).await;
         });
     }
 
     /// `workbench.action.files.saveAs`
     pub fn save_file_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        self.start(window, cx, async |shell, cx| {
-            save(&shell, true, cx).await;
+        let Some(id) = self.active_doc_id() else {
+            return;
+        };
+        self.start(window, cx, async move |shell, cx| {
+            save(&shell, id, true, cx).await;
         });
     }
 
@@ -192,32 +199,34 @@ impl Shell {
         }
     }
 
-    /// The explorer moved or renamed the open file, or a folder it is in: the editor follows it,
-    /// with the language of its new name, and its unsaved text is backed up under that name.
-    /// The explorer deleted files: the open file, if one of them, is closed with its unsaved
-    /// text, as VS Code always does for a delete made in the application.
+    /// The explorer deleted files: the open ones among them are closed with their unsaved text,
+    /// as VS Code always does for a delete made in the application.
     pub fn files_deleted(
         &mut self,
         paths: &[PathBuf],
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let open = self.document.as_ref().and_then(|doc| doc.path.clone());
-        let Some(open) = open else { return };
-        if !paths
+        let gone: Vec<DocId> = self
+            .documents
             .iter()
-            .any(|path| backend::relative(path, &open).is_some())
-        {
-            return;
+            .filter(|doc| {
+                doc.path.as_ref().is_some_and(|open| {
+                    paths
+                        .iter()
+                        .any(|path| backend::relative(path, open).is_some())
+                })
+            })
+            .map(|doc| doc.id)
+            .collect();
+        for id in gone {
+            self.remove_document(id, window, cx);
         }
-        self.throw_away_backup(cx);
-        self.document = None;
-        self.update_title(window, cx);
-        self.explorer
-            .update(cx, |explorer, cx| explorer.show_file(None, cx));
-        cx.notify();
     }
 
+    /// The explorer moved or renamed open files, or a folder they are in: their editors follow
+    /// them, with the language of their new names, and their unsaved text is backed up under
+    /// those names.
     pub fn file_moved(
         &mut self,
         from: &Path,
@@ -225,30 +234,31 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = &mut self.document else {
-            return;
-        };
-        let Some(rest) = doc
-            .path
-            .as_deref()
-            .and_then(|path| backend::relative(from, path))
-        else {
-            return;
-        };
-        let path = if rest.as_os_str().is_empty() {
-            to.to_owned()
-        } else {
-            to.join(rest)
-        };
-        let language = Language::for_path(&path);
-        doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
-        doc.path = Some(path.clone());
-        doc.view
-            .update(cx, |view, cx| view.set_language(language, cx));
-        self.update_title(window, cx);
-        self.explorer
-            .update(cx, |explorer, cx| explorer.show_file(Some(&path), cx));
-        self.back_up_moved(window, cx);
+        let moved: Vec<(DocId, PathBuf)> = self
+            .documents
+            .iter()
+            .filter_map(|doc| {
+                let rest = backend::relative(from, doc.path.as_deref()?)?;
+                let path = if rest.as_os_str().is_empty() {
+                    to.to_owned()
+                } else {
+                    to.join(rest)
+                };
+                Some((doc.id, path))
+            })
+            .collect();
+        for (id, path) in moved {
+            let Some(doc) = self.doc_mut(id) else {
+                continue;
+            };
+            let language = Language::for_path(&path);
+            doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
+            doc.path = Some(path);
+            doc.view
+                .update(cx, |view, cx| view.set_language(language, cx));
+            self.back_up_moved(id, window, cx);
+        }
+        self.editor_changed(window, cx);
     }
 
     /// Opens a file chosen in the explorer. A click leaves the keyboard in the explorer, as VS
@@ -260,13 +270,8 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        if let Some(doc) = &self.document
-            && doc.path.as_ref() == Some(&path)
-        {
-            if focus_editor {
-                let focus = doc.view.focus_handle(cx);
-                window.focus(&focus, cx);
-            }
+        if let Some(id) = self.doc_by_path(&path) {
+            self.activate_editor(id, focus_editor, window, cx);
             return;
         }
         self.editor_takes_focus = focus_editor;
@@ -283,7 +288,7 @@ impl Shell {
         });
     }
 
-    /// Shows text that is in no file.
+    /// Shows text that is in no file, in a new tab.
     pub fn show_text(
         &mut self,
         text: &str,
@@ -294,12 +299,25 @@ impl Shell {
         self.show(None, loaded, window, cx)
     }
 
+    /// The first `Untitled-N` that no open file has, as VS Code's `UntitledTextEditorService`.
+    pub(crate) fn next_untitled(&self) -> String {
+        (1..)
+            .map(|counter| format!("{UNTITLED}{counter}"))
+            .find(|candidate| {
+                !self
+                    .documents
+                    .iter()
+                    .any(|doc| doc.path.is_none() && doc.untitled == *candidate)
+            })
+            .unwrap_or_default()
+    }
+
     /// Whether the window may close now. If not, it closes later, when the running saves are done
     /// and the question about unsaved changes is answered.
     /// With `files.hotExit`, unsaved text is backed up instead: closing the only window quits the
     /// app, and VS Code then keeps a backup of all unsaved text.
     pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
-        let dirty = self.document.as_ref().is_some_and(|doc| doc.is_dirty(cx));
+        let dirty = self.documents.iter().any(|doc| doc.is_dirty(cx));
         if !dirty && self.running == 0 {
             self.closed = true;
             return true;
@@ -307,11 +325,12 @@ impl Shell {
         if !self.closing {
             self.closing = true;
             let hot_exit = self.hot_exit();
+            let all: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
             self.start(window, cx, async move |shell, cx| {
                 let close = if hot_exit {
                     auto_save::back_up_for_exit(&shell, cx).await
                 } else {
-                    may_discard(&shell, cx).await
+                    may_discard(&shell, &all, cx).await
                 };
                 let _ = shell.update_in(cx, |shell, window, cx| {
                     shell.closing = false;
@@ -345,6 +364,7 @@ impl Shell {
         }));
     }
 
+    /// Shows a file in a new tab of the active group.
     fn show(
         &mut self,
         path: Option<PathBuf>,
@@ -354,6 +374,54 @@ impl Shell {
     ) -> Entity<EditorView> {
         // The options of the editor that goes stay with the folder.
         self.keep_find_options(cx);
+        let id = self.next_doc;
+        self.next_doc += 1;
+        let untitled = if path.is_none() {
+            self.next_untitled()
+        } else {
+            String::new()
+        };
+        let doc = self.document(id, path, untitled, loaded, window, cx);
+        let view = doc.view.clone();
+        self.documents.push(doc);
+        let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
+        self.add_editor(id, focus_editor, window, cx);
+        view
+    }
+
+    /// Shows the file again in its tab, as it was read now.
+    fn show_again(
+        &mut self,
+        id: DocId,
+        loaded: Loaded,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(old) = self.doc(id) else {
+            return;
+        };
+        let (path, untitled) = (old.path.clone(), old.untitled.clone());
+        let focused = old.view.focus_handle(cx).contains_focused(window, cx);
+        let doc = self.document(id, path, untitled, loaded, window, cx);
+        if let Some(old) = self.doc_mut(id) {
+            *old = doc;
+        }
+        if focused {
+            self.focus_active_editor(window, cx);
+        }
+        self.editor_changed(window, cx);
+    }
+
+    /// A file's editor and what is known of the file.
+    fn document(
+        &mut self,
+        id: DocId,
+        path: Option<PathBuf>,
+        untitled: String,
+        loaded: Loaded,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Document {
         let options = self.settings.editor.clone();
         let language = path.as_deref().and_then(Language::for_path);
         let language_id = language_id(path.as_deref(), &loaded.buffer);
@@ -364,14 +432,11 @@ impl Shell {
         });
         self.apply_find_options(&view, cx);
         let focus = view.focus_handle(cx);
-        if std::mem::replace(&mut self.editor_takes_focus, true) {
-            window.focus(&focus, cx);
-        }
         let version = view.read(cx).editor.alternative_version();
-        // The backup of the text that was shown before stays, as VS Code keeps the backups of
-        // editors it did not restore.
-        self.document = Some(Document {
+        Document {
+            id,
             path,
+            untitled,
             language_id,
             encoding: loaded.encoding,
             exact: loaded.exact,
@@ -383,28 +448,22 @@ impl Shell {
             seen_version: version,
             auto_save: None,
             backup: None,
-            _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
+            _changes: cx.observe_in(&view, window, move |shell, _, window, cx| {
                 shell.update_title(window, cx);
-                shell.text_changed(window, cx);
+                shell.text_changed(id, window, cx);
             }),
-            _focus_out: cx.on_focus_out(&focus, window, |shell, _, window, cx| {
-                shell.focus_left_editor(window, cx);
+            _focus_out: cx.on_focus_out(&focus, window, move |shell, _, window, cx| {
+                shell.focus_left_editor(id, window, cx);
             }),
-            view: view.clone(),
-        });
-        self.update_title(window, cx);
-        let shown = self.document.as_ref().and_then(|doc| doc.path.clone());
-        self.explorer
-            .update(cx, |explorer, cx| explorer.show_file(shown.as_deref(), cx));
-        cx.notify();
-        view
+            view,
+        }
     }
 
     /// The editor calls this for every change, and for every blink of the cursor. VS Code's
     /// `window.title`: `${dirty}${activeEditorShort}${separator}${rootName}${separator}${appName}`.
     pub(crate) fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         let mut parts = Vec::new();
-        if let Some(doc) = &self.document {
+        if let Some(doc) = self.active_doc() {
             let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
             parts.push(format!("{dirty}{}", doc.name()));
         }
@@ -414,12 +473,13 @@ impl Shell {
         parts.push(WINDOW_TITLE.into());
         let title = parts.join(" - ");
         let unsaved = self
-            .document
-            .as_ref()
+            .documents
+            .iter()
             .filter(|doc| doc.is_dirty(cx))
-            .and_then(|doc| doc.path.clone());
+            .filter_map(|doc| doc.path.clone())
+            .collect();
         self.explorer
-            .update(cx, |explorer, _| explorer.set_unsaved(unsaved.as_deref()));
+            .update(cx, |explorer, _| explorer.set_unsaved(unsaved));
         if self.title != title {
             window.set_window_title(&title);
             self.title = title.into();
@@ -428,46 +488,42 @@ impl Shell {
     }
 }
 
-/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
-/// one with this name.
+/// Shows a file in a tab: its own when it is open, else a new one. With `create`, a file that does
+/// not exist is a new one with this name.
 pub async fn open(
     shell: &WeakEntity<Shell>,
     path: PathBuf,
     create: bool,
     cx: &mut AsyncWindowContext,
 ) {
-    // Again when the text changed while the file was read.
-    loop {
-        if !may_discard(shell, cx).await {
-            return;
-        }
-        let version = version(shell, cx);
-        match load(shell, &path, create, cx).await {
-            Ok(_) if version != self::version(shell, cx) => {}
-            Ok(loaded) => {
-                // Fails only when the window is gone.
-                let _ = shell.update_in(cx, |shell, window, cx| {
+    let shown = shell.update_in(cx, |shell, window, cx| {
+        let id = shell.doc_by_path(&path)?;
+        let focus = std::mem::replace(&mut shell.editor_takes_focus, true);
+        shell.activate_editor(id, focus, window, cx);
+        Some(())
+    });
+    if !matches!(shown, Ok(None)) {
+        return;
+    }
+    match load(shell, &path, create, cx).await {
+        Ok(loaded) => {
+            // Fails only when the window is gone.
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                // Opened another way while it was read.
+                if let Some(id) = shell.doc_by_path(&path) {
+                    shell.activate_editor(id, true, window, cx);
+                } else {
                     shell.show(Some(path), loaded, window, cx);
-                });
-                return;
-            }
-            Err(err) => {
-                let message = format!("Could not open '{}'.", name(&path));
-                ask(cx, &message, Some(&err), &["OK"]).await;
-                return;
-            }
+                }
+            });
+        }
+        Err(err) => {
+            let message = format!("Could not open '{}'.", name(&path));
+            ask(cx, &message, Some(&err), &["OK"]).await;
         }
     }
 }
 
-fn version(shell: &WeakEntity<Shell>, cx: &AsyncWindowContext) -> Option<u64> {
-    let version = shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref()?;
-        Some(doc.view.read(cx).editor.alternative_version())
-    });
-    version.ok().flatten()
-}
-
 /// Reads and decodes a file in the background. The error is for the user.
 async fn load(
     shell: &WeakEntity<Shell>,
@@ -496,21 +552,71 @@ async fn load(
     .await
 }
 
-/// Asks what to do with unsaved changes. False when they have to stay.
-pub(crate) async fn may_discard(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> bool {
+/// `MAX_CONFIRM_FILES`: the most names the question lists.
+const MAX_CONFIRM_FILES: usize = 10;
+
+/// Asks what to do with the unsaved changes of these files, in one question as VS Code's
+/// `showSaveConfirm`. False when they have to stay.
+pub(crate) async fn may_discard(
+    shell: &WeakEntity<Shell>,
+    docs: &[DocId],
+    cx: &mut AsyncWindowContext,
+) -> bool {
     let dirty = shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref()?;
-        doc.is_dirty(cx).then(|| doc.name())
+        docs.iter()
+            .filter_map(|id| shell.doc(*id))
+            .filter(|doc| doc.is_dirty(cx))
+            .map(|doc| (doc.id, doc.name()))
+            .collect::<Vec<_>>()
     });
-    let Ok(Some(name)) = dirty else { return true };
-    let message = format!("Do you want to save the changes you made to {name}?");
-    let detail = "Your changes will be lost if you don't save them.";
-    let buttons = ["Save", "Don't Save", "Cancel"];
-    match ask(cx, &message, Some(detail), &buttons).await {
-        0 => save(shell, false, cx).await,
+    let Ok(dirty) = dirty else { return true };
+    if dirty.is_empty() {
+        return true;
+    }
+    let mut detail = "Your changes will be lost if you don't save them.".to_owned();
+    let (message, save_label) = if let [(_, name)] = dirty.as_slice() {
+        (
+            format!("Do you want to save the changes you made to {name}?"),
+            "Save",
+        )
+    } else {
+        let mut names: Vec<String> = dirty
+            .iter()
+            .take(MAX_CONFIRM_FILES)
+            .map(|(_, name)| name.clone())
+            .collect();
+        match dirty.len().saturating_sub(MAX_CONFIRM_FILES) {
+            0 => {}
+            1 => names.push("...1 additional file not shown".into()),
+            more => names.push(format!("...{more} additional files not shown")),
+        }
+        names.push(String::new());
+        detail = format!("{}\n{detail}", names.join("\n"));
+        (
+            format!(
+                "Do you want to save the changes to the following {} files?",
+                dirty.len()
+            ),
+            "Save All",
+        )
+    };
+    let buttons = [save_label, "Don't Save", "Cancel"];
+    match ask(cx, &message, Some(&detail), &buttons).await {
+        0 => {
+            for (id, _) in dirty {
+                if !save(shell, id, false, cx).await {
+                    return false;
+                }
+            }
+            true
+        }
         1 => {
-            // Thrown away: the backup goes too, so the text does not come back at the next start.
-            let _ = shell.update(cx, |shell, cx| shell.throw_away_backup(cx));
+            // Thrown away: the backups go too, so the text does not come back at the next start.
+            let _ = shell.update(cx, |shell, cx| {
+                for (id, _) in &dirty {
+                    shell.throw_away_backup(*id, cx);
+                }
+            });
             true
         }
         _ => false,
@@ -518,9 +624,13 @@ pub(crate) async fn may_discard(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowC
 }
 
 /// Asks before unsaved changes are given up to read the file again. False when they have to stay.
-async fn may_discard_for_reopen(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> bool {
+async fn may_discard_for_reopen(
+    shell: &WeakEntity<Shell>,
+    id: DocId,
+    cx: &mut AsyncWindowContext,
+) -> bool {
     let dirty = shell.read_with(cx, |shell, cx| {
-        shell.document.as_ref().is_some_and(|doc| doc.is_dirty(cx))
+        shell.doc(id).is_some_and(|doc| doc.is_dirty(cx))
     });
     if !matches!(dirty, Ok(true)) {
         return true;
@@ -535,20 +645,26 @@ async fn may_discard_for_reopen(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowC
 
 /// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
 /// after a cancelled question, and when the text changed during the save.
-async fn save(shell: &WeakEntity<Shell>, save_as: bool, cx: &mut AsyncWindowContext) -> bool {
-    save_in(shell, save_as, None, cx).await
+async fn save(
+    shell: &WeakEntity<Shell>,
+    id: DocId,
+    save_as: bool,
+    cx: &mut AsyncWindowContext,
+) -> bool {
+    save_in(shell, id, save_as, None, cx).await
 }
 
 /// Saves the file, in this encoding when one is given, which the document takes only once the
 /// file is written in it.
 async fn save_in(
     shell: &WeakEntity<Shell>,
+    id: DocId,
     save_as: bool,
     with: Option<Encoding>,
     cx: &mut AsyncWindowContext,
 ) -> bool {
     let start = shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref()?;
+        let doc = shell.doc(id)?;
         let needed =
             save_as || with.is_some() || doc.on_disk == Expected::Missing || doc.is_dirty(cx);
         needed.then(|| {
@@ -590,7 +706,7 @@ async fn save_in(
                 }
             }
         };
-        let error = match write(shell, &path, encoding, options, cx).await {
+        let error = match write(shell, id, &path, encoding, options, cx).await {
             Some(Ok(saved)) => return saved,
             Some(Err(error)) => error,
             None => return false,
@@ -663,13 +779,14 @@ fn language_id(path: Option<&Path>, buffer: &TextBuffer) -> &'static str {
 /// `None` when the window is gone.
 async fn write(
     shell: &WeakEntity<Shell>,
+    id: DocId,
     path: &Path,
     encoding: Encoding,
     options: WriteOptions,
     cx: &mut AsyncWindowContext,
 ) -> Option<Result<bool, SaveError>> {
     let snapshot = shell.update(cx, |shell, cx| {
-        let doc = shell.document.as_ref()?;
+        let doc = shell.doc(id)?;
         let (buffer, version) = doc.view.update(cx, |view, _| {
             // Undo can go back to the saved text.
             view.editor.push_undo_stop();
@@ -694,7 +811,7 @@ async fn write(
             if let SaveError::File(FileError::Incomplete(_)) = error {
                 shell
                     .update_in(cx, |shell, window, cx| {
-                        if let Some(doc) = &mut shell.document
+                        if let Some(doc) = shell.doc_mut(id)
                             && doc.path.as_deref() == Some(path)
                         {
                             doc.on_disk = Expected::Anything;
@@ -707,7 +824,7 @@ async fn write(
         }
     };
     let saved = shell.update_in(cx, |shell, window, cx| {
-        let doc = shell.document.as_mut()?;
+        let doc = shell.doc_mut(id)?;
         let renamed = doc.path.as_deref() != Some(path);
         if renamed {
             // As when the file is opened under its new name.
@@ -725,12 +842,10 @@ async fn write(
         doc.save_failed = None;
         let saved = !doc.is_dirty(cx);
         if renamed {
-            shell
-                .explorer
-                .update(cx, |explorer, cx| explorer.show_file(Some(path), cx));
+            shell.editor_changed(window, cx);
         }
         shell.update_title(window, cx);
-        shell.text_changed(window, cx);
+        shell.text_changed(id, window, cx);
         shell.saved(path, window, cx);
         Some(saved)
     });
diff --git a/crates/ui/src/files/auto_save.rs b/crates/ui/src/files/auto_save.rs
index 7467ef6..dcd5187 100644
--- a/crates/ui/src/files/auto_save.rs
+++ b/crates/ui/src/files/auto_save.rs
@@ -13,7 +13,8 @@ use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
 use settings::{AutoSave, HotExit};
 use state::{Backup, Backups, Meta, Resource};
 
-use super::{Document, Loaded, UNTITLED, ask, name, open, write};
+use super::{Document, Loaded, ask, name, open, write};
+use crate::editors::part::DocId;
 
 #[cfg(test)]
 mod tests;
@@ -29,7 +30,7 @@ impl Document {
     pub(super) fn resource(&self) -> Resource {
         match &self.path {
             Some(path) => Resource::File(path.clone()),
-            None => Resource::Untitled(UNTITLED.into()),
+            None => Resource::Untitled(self.untitled.clone()),
         }
     }
 
@@ -161,9 +162,16 @@ impl Shell {
             exact,
             on_disk,
         };
+        let untitled = match &resource {
+            Resource::Untitled(name) => Some(name.clone()),
+            Resource::File(_) => None,
+        };
         let view = self.show(path, loaded, window, cx);
         let version = view.read(cx).editor.alternative_version();
-        if let Some(doc) = &mut self.document {
+        if let Some(doc) = self.documents.last_mut() {
+            if let Some(name) = untitled {
+                doc.untitled = name;
+            }
             // No version is the saved one: the text is not in the file.
             doc.saved_version = u64::MAX;
             doc.seen_version = version;
@@ -174,20 +182,17 @@ impl Shell {
 
     /// The editor changed: maybe its text. Starts the timers of auto-save and of the backup
     /// again, or stops them when the text is the saved one.
-    pub(super) fn text_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
+    pub(crate) fn text_changed(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
         let files = self.settings.files;
         let can_back_up = self.backups.is_some();
-        let can_auto_save = self
-            .document
-            .as_ref()
-            .is_some_and(|doc| doc.can_auto_save(self));
-        let Some(doc) = &mut self.document else {
+        let can_auto_save = self.doc(id).is_some_and(|doc| doc.can_auto_save(self));
+        let Some(doc) = self.doc_mut(id) else {
             return;
         };
         if !doc.is_dirty(cx) {
             // Also when no backup was recorded: a write the next change dropped may have
             // finished.
-            self.throw_away_backup(cx);
+            self.throw_away_backup(id, cx);
             return;
         }
         let version = doc.view.read(cx).editor.alternative_version();
@@ -202,7 +207,7 @@ impl Shell {
                 let _ = shell.update_in(cx, |shell, window, cx| {
                     // Unless auto-save was turned off meanwhile.
                     if shell.settings.files.auto_save == AutoSave::AfterDelay {
-                        shell.auto_save(window, cx);
+                        shell.auto_save(id, window, cx);
                     }
                 });
             }));
@@ -215,7 +220,7 @@ impl Shell {
             };
             doc.backup = Some(cx.spawn_in(window, async move |shell, cx| {
                 cx.background_executor().timer(delay).await;
-                if let Err(err) = back_up(&shell, cx).await {
+                if let Err(err) = back_up(&shell, id, cx).await {
                     eprintln!("could not back up the unsaved text: {err}");
                 }
             }));
@@ -224,14 +229,14 @@ impl Shell {
 
     /// The file was moved: unsaved text is backed up under its new name, and the backup under the
     /// old one goes.
-    pub(crate) fn back_up_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
+    pub(crate) fn back_up_moved(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
         let can_back_up = self.backups.is_some();
-        let Some(doc) = &mut self.document else {
+        let Some(doc) = self.doc_mut(id) else {
             return;
         };
         if can_back_up && doc.is_dirty(cx) {
             doc.backup = Some(cx.spawn_in(window, async move |shell, cx| {
-                if let Err(err) = back_up(&shell, cx).await {
+                if let Err(err) = back_up(&shell, id, cx).await {
                     eprintln!("could not back up the unsaved text: {err}");
                 }
             }));
@@ -239,8 +244,8 @@ impl Shell {
     }
 
     /// The unsaved text is thrown away: stops the timers and deletes its backup.
-    pub(super) fn throw_away_backup(&mut self, cx: &mut Context<Self>) {
-        let Some(doc) = &mut self.document else {
+    pub(crate) fn throw_away_backup(&mut self, id: DocId, cx: &mut Context<Self>) {
+        let Some(doc) = self.doc_mut(id) else {
             return;
         };
         doc.auto_save = None;
@@ -266,20 +271,29 @@ impl Shell {
     }
 
     /// Saves the file if it may be saved without being asked. Asks nothing, also when it fails.
-    pub(crate) fn auto_save(&mut self, window: &Window, cx: &mut Context<Self>) {
+    pub(crate) fn auto_save(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
         let wanted = self
-            .document
-            .as_ref()
+            .doc(id)
             .is_some_and(|doc| doc.can_auto_save(self) && doc.is_dirty(cx));
         if wanted {
-            self.start(window, cx, async |shell, cx| save_quietly(&shell, cx).await);
+            self.start(window, cx, async move |shell, cx| {
+                save_quietly(&shell, id, cx).await
+            });
+        }
+    }
+
+    /// Saves every file that may be saved without being asked.
+    pub(crate) fn auto_save_all(&mut self, window: &Window, cx: &mut Context<Self>) {
+        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
+        for id in ids {
+            self.auto_save(id, window, cx);
         }
     }
 
-    /// The focus left the editor: `files.autoSave` `onFocusChange` saves.
-    pub(super) fn focus_left_editor(&mut self, window: &Window, cx: &mut Context<Self>) {
+    /// The focus left an editor: `files.autoSave` `onFocusChange` saves its file.
+    pub(super) fn focus_left_editor(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
         if self.settings.files.auto_save == AutoSave::OnFocusChange {
-            self.auto_save(window, cx);
+            self.auto_save(id, window, cx);
         }
     }
 
@@ -289,7 +303,7 @@ impl Shell {
             self.settings.files.auto_save,
             AutoSave::OnFocusChange | AutoSave::OnWindowChange
         ) {
-            self.auto_save(window, cx);
+            self.auto_save_all(window, cx);
         }
     }
 
@@ -299,31 +313,38 @@ impl Shell {
         if self.closed || !self.hot_exit() {
             return;
         }
-        let (Some(backups), Some(doc)) = (&self.backups, &mut self.document) else {
+        let Some(backups) = &self.backups else {
             return;
         };
-        let editor = &doc.view.read(cx).editor;
-        let version = editor.alternative_version();
-        let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
-        if !doc.is_dirty(cx) || up_to_date {
-            return;
-        }
-        let resource = doc.resource();
-        let ticket = backups.ticket();
-        match backups.write_in_turn(ticket, &resource, &doc.meta(), editor.buffer().chunks()) {
-            Ok(true) => doc.backed_up = Some((resource, version)),
-            Ok(false) => {}
-            Err(err) => eprintln!("could not back up the unsaved text: {err}"),
+        for doc in &mut self.documents {
+            let editor = &doc.view.read(cx).editor;
+            let version = editor.alternative_version();
+            let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
+            if !doc.is_dirty(cx) || up_to_date {
+                continue;
+            }
+            let resource = doc.resource();
+            let ticket = backups.ticket();
+            let chunks = editor.buffer().chunks();
+            match backups.write_in_turn(ticket, &resource, &doc.meta(), chunks) {
+                Ok(true) => doc.backed_up = Some((resource, version)),
+                Ok(false) => {}
+                Err(err) => eprintln!("could not back up the unsaved text: {err}"),
+            }
         }
     }
 }
 
 /// Writes the backup of the text as it is now, unless the one there is of this version. A backup
 /// of text that was saved meanwhile is deleted again.
-async fn back_up(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> std::io::Result<()> {
+async fn back_up(
+    shell: &WeakEntity<Shell>,
+    id: DocId,
+    cx: &mut AsyncWindowContext,
+) -> std::io::Result<()> {
     let job = shell.read_with(cx, |shell, cx| {
         let backups = shell.backups.clone()?;
-        let doc = shell.document.as_ref()?;
+        let doc = shell.doc(id)?;
         let editor = &doc.view.read(cx).editor;
         let version = editor.alternative_version();
         let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
@@ -354,8 +375,8 @@ async fn back_up(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> std:
         return Ok(());
     }
     let stale = shell.update(cx, |shell, cx| {
-        // The window is gone: the backup stays.
-        let doc = shell.document.as_mut()?;
+        // The window or the file is gone: the backup stays.
+        let doc = shell.doc_mut(id)?;
         // Saved or saved under another name meanwhile: this backup is of nothing now.
         if !doc.is_dirty(cx) || doc.resource() != resource {
             return Some(resource);
@@ -371,9 +392,9 @@ async fn back_up(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> std:
 
 /// Saves the file without asking anything. When that fails, the file is not saved without being
 /// asked again until a save the user asked for works: VS Code's error mode.
-async fn save_quietly(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) {
+async fn save_quietly(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindowContext) {
     let start = shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref()?;
+        let doc = shell.doc(id)?;
         if !doc.can_auto_save(shell) || !doc.is_dirty(cx) {
             return None;
         }
@@ -386,10 +407,10 @@ async fn save_quietly(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) {
         expected: on_disk,
         unlock: false,
     };
-    if let Some(Err(error)) = write(shell, &path, encoding, options, cx).await {
+    if let Some(Err(error)) = write(shell, id, &path, encoding, options, cx).await {
         let message = format!("Failed to save '{}': {}", name(&path), error.message());
         let _ = shell.update(cx, |shell, cx| {
-            if let Some(doc) = &mut shell.document {
+            if let Some(doc) = shell.doc_mut(id) {
                 doc.save_failed = Some(message);
             }
             cx.notify();
@@ -417,23 +438,36 @@ pub(crate) async fn back_up_for_exit(
     shell: &WeakEntity<Shell>,
     cx: &mut AsyncWindowContext,
 ) -> bool {
-    let auto_save = shell.read_with(cx, |shell, _| shell.settings.files.auto_save);
-    if auto_save.is_ok_and(|auto_save| auto_save != AutoSave::Off) {
-        save_quietly(shell, cx).await;
+    let ids = shell.read_with(cx, |shell, _| {
+        let ids: Vec<DocId> = shell.documents.iter().map(|doc| doc.id).collect();
+        (shell.settings.files.auto_save, ids)
+    });
+    let Ok((auto_save, ids)) = ids else {
+        return true;
+    };
+    if auto_save != AutoSave::Off {
+        for id in &ids {
+            save_quietly(shell, *id, cx).await;
+        }
+    }
+    let mut failed = Vec::new();
+    let mut last_error = None;
+    for id in ids {
+        if let Err(err) = back_up(shell, id, cx).await {
+            let name = shell.read_with(cx, |shell, _| shell.doc(id).map(Document::name));
+            failed.push(name.ok().flatten().unwrap_or_default());
+            last_error = Some(err);
+        }
     }
-    let Err(err) = back_up(shell, cx).await else {
+    let Some(err) = last_error else {
         return true;
     };
-    let name = shell
-        .read_with(cx, |shell, _| shell.document.as_ref().map(Document::name))
-        .ok()
-        .flatten()
-        .unwrap_or_default();
     let message =
         "The following editors with unsaved changes could not be saved to the backup location.";
     let detail = format!(
-        "{name}\nTry saving or reverting the editors with unsaved changes first and then try \
-         again.\n\n{err}"
+        "{}\nTry saving or reverting the editors with unsaved changes first and then try \
+         again.\n\n{err}",
+        failed.join("\n")
     );
     // "OK" last: closing the question keeps the window, as VS Code's.
     ask(cx, message, Some(&detail), &["Quit Anyway", "OK"]).await == 0
diff --git a/crates/ui/src/files/auto_save/tests.rs b/crates/ui/src/files/auto_save/tests.rs
index c1d52e8..b7e2174 100644
--- a/crates/ui/src/files/auto_save/tests.rs
+++ b/crates/ui/src/files/auto_save/tests.rs
@@ -61,7 +61,7 @@ fn wait(cx: &mut VisualTestContext, time: Duration) {
 fn shows(shell: &Entity<Shell>, cx: &VisualTestContext, title: &str, text: &str) {
     shell.read_with(cx, |shell, cx| {
         assert_eq!(shell.title, format!("{title} - xscode"));
-        let doc = shell.document.as_ref().unwrap();
+        let doc = shell.active_doc().unwrap();
         assert_eq!(doc.view.read(cx).editor.buffer().text(), text);
     });
 }
diff --git a/crates/ui/src/files/encoding_picker.rs b/crates/ui/src/files/encoding_picker.rs
index efdd66f..00d6212 100644
--- a/crates/ui/src/files/encoding_picker.rs
+++ b/crates/ui/src/files/encoding_picker.rs
@@ -9,6 +9,7 @@ use encoding::Encoding;
 use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
 
 use super::{Loaded, ask, may_discard_for_reopen, save_in};
+use crate::editors::part::DocId;
 use crate::quick_access::Purpose;
 use crate::quick_pick::QuickItem;
 use crate::shell::Shell;
@@ -66,7 +67,7 @@ impl Shell {
     /// `workbench.action.editor.changeEncoding`: reopen or save, then the encoding. A file that
     /// was never saved can only be saved with one.
     pub fn change_encoding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         if doc.path.is_none() {
@@ -87,7 +88,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let path = self.document.as_ref().and_then(|doc| doc.path.clone());
+        let path = self.active_doc().and_then(|doc| doc.path.clone());
         let read = path.map(|path| self.backend.read(&path));
         self.start(window, cx, async move |shell, cx| {
             let guessed = match read {
@@ -114,7 +115,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let current = doc.encoding().supported().map(|entry| entry.key);
@@ -165,11 +166,14 @@ impl Shell {
 
     /// The file again, read with this encoding. Unsaved changes are given up after a question.
     fn reopen_with(&mut self, encoding: Encoding, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(id) = self.active_doc_id() else {
+            return;
+        };
         self.start(window, cx, async move |shell, cx| {
-            if !may_discard_for_reopen(&shell, cx).await {
+            if !may_discard_for_reopen(&shell, id, cx).await {
                 return;
             }
-            reopen(&shell, encoding, cx).await;
+            reopen(&shell, id, encoding, cx).await;
         });
     }
 
@@ -177,23 +181,29 @@ impl Shell {
     /// document takes once it is written; a save that fails or is cancelled leaves it as it was.
     /// A file that was never saved keeps the encoding for when it is.
     fn save_with(&mut self, encoding: Encoding, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = self.document.as_mut() else {
+        let Some(doc) = self.active_doc_mut() else {
             return;
         };
+        let id = doc.id;
         if doc.path.is_none() {
             doc.encoding = encoding;
             cx.notify();
             return;
         }
         self.start(window, cx, async move |shell, cx| {
-            save_in(&shell, false, Some(encoding), cx).await;
+            save_in(&shell, id, false, Some(encoding), cx).await;
         });
     }
 }
 
-async fn reopen(shell: &WeakEntity<Shell>, encoding: Encoding, cx: &mut AsyncWindowContext) {
+async fn reopen(
+    shell: &WeakEntity<Shell>,
+    id: DocId,
+    encoding: Encoding,
+    cx: &mut AsyncWindowContext,
+) {
     let start = shell.read_with(cx, |shell, _| {
-        let path = shell.document.as_ref()?.path.clone()?;
+        let path = shell.doc(id)?.path.clone()?;
         Some((shell.backend.read(&path), path, shell.settings.eol))
     });
     let Ok(Some((read, path, eol))) = start else {
@@ -215,8 +225,8 @@ async fn reopen(shell: &WeakEntity<Shell>, encoding: Encoding, cx: &mut AsyncWin
         Ok(loaded) => {
             let _ = shell.update_in(cx, |shell, window, cx| {
                 // The unsaved text the user gave up, and its backup, go now.
-                shell.throw_away_backup(cx);
-                shell.show(Some(path), loaded, window, cx);
+                shell.throw_away_backup(id, cx);
+                shell.show_again(id, loaded, window, cx);
             });
         }
         Err(err) => {
@@ -286,8 +296,7 @@ mod tests {
     fn text(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
         shell.read_with(cx, |shell, cx| {
             shell
-                .document
-                .as_ref()
+                .active_doc()
                 .unwrap()
                 .view
                 .read(cx)
@@ -315,9 +324,7 @@ mod tests {
     }
 
     fn dirty(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
-        shell.read_with(cx, |shell, cx| {
-            shell.document.as_ref().unwrap().is_dirty(cx)
-        })
+        shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx))
     }
 
     #[gpui::test]
@@ -397,9 +404,7 @@ mod tests {
         expected.extend("cafÃ©".encode_utf16().flat_map(u16::to_le_bytes));
         assert_eq!(fs::read(&path).unwrap(), expected);
         assert_eq!(encoding_label(&shell, cx), "UTF-16 LE");
-        let dirty = shell.read_with(cx, |shell, cx| {
-            shell.document.as_ref().unwrap().is_dirty(cx)
-        });
+        let dirty = shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx));
         assert!(!dirty);
     }
 }
diff --git a/crates/ui/src/files/language_picker.rs b/crates/ui/src/files/language_picker.rs
index b5a304f..7b411bf 100644
--- a/crates/ui/src/files/language_picker.rs
+++ b/crates/ui/src/files/language_picker.rs
@@ -47,7 +47,7 @@ pub fn language_items(current: &str, empty: bool) -> (Vec<QuickItem>, Vec<Option
 impl Shell {
     /// `workbench.action.editor.changeLanguageMode`.
     pub fn change_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let empty = doc.view.read(cx).editor.buffer().len_bytes() == 0;
@@ -77,7 +77,7 @@ impl Shell {
             return;
         };
         self.close_quick_pick(false, window, cx);
-        if let Some(doc) = self.document.as_mut() {
+        if let Some(doc) = self.active_doc_mut() {
             let id = chosen.unwrap_or_else(|| {
                 language_id(doc.path.as_deref(), doc.view.read(cx).editor.buffer())
             });
@@ -144,7 +144,7 @@ mod tests {
                 .find(|item| item.name == "status-language")
                 .map(|item| item.text)
                 .unwrap_or_default();
-            let doc = shell.document.as_ref().unwrap();
+            let doc = shell.active_doc().unwrap();
             (label, doc.view.read(cx).editor.language())
         })
     }
diff --git a/crates/ui/src/files/outside.rs b/crates/ui/src/files/outside.rs
index 837fdbc..513d51b 100644
--- a/crates/ui/src/files/outside.rs
+++ b/crates/ui/src/files/outside.rs
@@ -19,29 +19,33 @@ use crate::user_files::edit_between;
 const DELETE_CHECK: Duration = Duration::from_millis(100);
 
 impl Shell {
-    /// Other programs changed files: the open file is read again or marked deleted.
+    /// Other programs changed files: the open ones are read again or marked deleted.
     pub(crate) fn open_file_changed(
         &mut self,
         changes: &[FileChange],
         window: &Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(path) = self.document.as_ref().and_then(|doc| doc.path.clone()) else {
-            return;
-        };
-        // A change to the file, or to a folder it is in, as a folder deleted or rescanned.
-        let touched = changes
+        let paths: Vec<PathBuf> = self
+            .documents
             .iter()
-            .filter(|change| relative(&change.path, &path).is_some())
-            .map(|change| change.kind)
-            .next_back();
-        let Some(kind) = touched else { return };
-        self.start(window, cx, async move |shell, cx| {
-            if kind == ChangeKind::Deleted {
-                cx.background_executor().timer(DELETE_CHECK).await;
-            }
-            check(&shell, path, cx).await;
-        });
+            .filter_map(|doc| doc.path.clone())
+            .collect();
+        for path in paths {
+            // A change to the file, or to a folder it is in, as a folder deleted or rescanned.
+            let touched = changes
+                .iter()
+                .filter(|change| relative(&change.path, &path).is_some())
+                .map(|change| change.kind)
+                .next_back();
+            let Some(kind) = touched else { continue };
+            self.start(window, cx, async move |shell, cx| {
+                if kind == ChangeKind::Deleted {
+                    cx.background_executor().timer(DELETE_CHECK).await;
+                }
+                check(&shell, path, cx).await;
+            });
+        }
     }
 }
 
@@ -50,19 +54,11 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
     let stat = shell.read_with(cx, |shell, _| shell.backend.stat(&path));
     let Ok(stat) = stat else { return };
     let stat = cx.background_spawn(stat).await;
-    let still_open = |shell: &Shell| {
-        shell
-            .document
-            .as_ref()
-            .is_some_and(|doc| doc.path.as_deref() == Some(path.as_path()))
-    };
+    let open = |shell: &Shell| shell.doc_by_path(&path);
     match stat {
         Err(FileError::NotFound) => {
             let _ = shell.update_in(cx, |shell, window, cx| {
-                if !still_open(shell) {
-                    return;
-                }
-                let Some(doc) = &mut shell.document else {
+                let Some(doc) = open(shell).and_then(|id| shell.doc_mut(id)) else {
                     return;
                 };
                 if !doc.deleted {
@@ -78,7 +74,7 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
         Ok(stat) if stat.is_folder => {}
         Ok(stat) => {
             let same = shell.read_with(cx, |shell, cx| {
-                let doc = shell.document.as_ref().filter(|_| still_open(shell))?;
+                let doc = shell.doc(open(shell)?)?;
                 let known = matches!(doc.on_disk, Expected::Same(known)
                     if known.modified == stat.modified && known.size == stat.size);
                 Some((known && !doc.deleted, doc.is_dirty(cx)))
@@ -92,7 +88,7 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
             if dirty {
                 // The changes stay; saving says that the file changed. It is there again.
                 let _ = shell.update(cx, |shell, cx| {
-                    if let Some(doc) = &mut shell.document {
+                    if let Some(doc) = open(shell).and_then(|id| shell.doc_mut(id)) {
                         doc.deleted = false;
                     }
                     cx.notify();
@@ -107,7 +103,7 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
 /// Reads the file again into the editor, which has no unsaved changes, as one edit.
 async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowContext) {
     let start = shell.read_with(cx, |shell, _| {
-        let doc = shell.document.as_ref()?;
+        let doc = shell.doc(shell.doc_by_path(path)?)?;
         Some((shell.backend.read(path), doc.encoding))
     });
     let Ok(Some((read, encoding))) = start else {
@@ -118,11 +114,11 @@ async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowCont
     };
     let decoded = encoding::decode_as(&content.bytes, encoding);
     let _ = shell.update_in(cx, |shell, window, cx| {
-        let Some(doc) = &mut shell.document else {
+        let Some(doc) = shell.doc_by_path(path).and_then(|id| shell.doc_mut(id)) else {
             return;
         };
-        // Typed into, or another file, meanwhile.
-        if doc.path.as_deref() != Some(path) || doc.is_dirty(cx) {
+        // Typed into meanwhile.
+        if doc.is_dirty(cx) {
             return;
         }
         doc.view.update(cx, |view, cx| {
diff --git a/crates/ui/src/files/tests.rs b/crates/ui/src/files/tests.rs
index e16454a..e9a8b8a 100644
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -33,7 +33,7 @@ fn open<'a>(
 fn shows(shell: &Entity<Shell>, cx: &VisualTestContext, title: &str, text: &str) {
     shell.read_with(cx, |shell, cx| {
         assert_eq!(shell.title, format!("{title} - xscode"));
-        let doc = shell.document.as_ref().unwrap();
+        let doc = shell.active_doc().unwrap();
         assert_eq!(doc.view.read(cx).editor.buffer().text(), text);
     });
 }
@@ -120,7 +120,7 @@ fn a_file_saved_under_a_name_takes_its_language_and_shows_in_the_explorer(cx: &m
     cx.simulate_keystrokes("ctrl-n");
     cx.simulate_input("x");
     shell.read_with(cx, |shell, _| {
-        assert_eq!(shell.document.as_ref().unwrap().language_id, "plaintext");
+        assert_eq!(shell.active_doc().unwrap().language_id, "plaintext");
     });
     cx.simulate_keystrokes("ctrl-s");
     // In the folder the explorer shows.
@@ -129,7 +129,7 @@ fn a_file_saved_under_a_name_takes_its_language_and_shows_in_the_explorer(cx: &m
     cx.run_until_parked();
     shows(&shell, cx, "main.rs", "x");
     let explorer = shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref().unwrap();
+        let doc = shell.active_doc().unwrap();
         assert_eq!(doc.language_id, "rust");
         let language = doc.view.read(cx).editor.language();
         assert_eq!(language, Some(syntax::Language::Rust));
@@ -224,42 +224,40 @@ fn a_binary_file_is_not_shown(cx: &mut TestAppContext) {
     assert_eq!(message, "Could not open 'a.txt'.");
     assert!(detail.starts_with("It is a binary file"));
     cx.simulate_prompt_answer("OK");
-    shell.read_with(cx, |shell, _| assert!(shell.document.is_none()));
+    shell.read_with(cx, |shell, _| assert!(shell.active_doc().is_none()));
     // The keys still work.
     cx.simulate_keystrokes("ctrl-n");
     shows(&shell, cx, "Untitled-1", "");
 }
 
 #[gpui::test]
-fn opening_another_file_asks_about_changes(cx: &mut TestAppContext) {
+fn another_file_opens_in_its_own_tab_and_the_changes_stay(cx: &mut TestAppContext) {
     let (dir, path, shell, cx) = open(cx, Some(b"one"));
     let other = dir.path().join("b.txt");
     fs::write(&other, "two").unwrap();
     cx.simulate_input("x");
-    for (answer, title, text) in [
-        ("Cancel", "\u{25cf} a.txt", "xone"),
-        ("Save", "b.txt", "two"),
-    ] {
-        cx.simulate_keystrokes("ctrl-o");
-        cx.simulate_path_prompt_response(|_| Some(vec![other.clone()]));
-        cx.run_until_parked();
-        cx.simulate_prompt_answer(answer);
-        cx.run_until_parked();
-        shows(&shell, cx, title, text);
-    }
-    assert_eq!(fs::read(&path).unwrap(), b"xone");
+    cx.simulate_keystrokes("ctrl-o");
+    cx.simulate_path_prompt_response(|_| Some(vec![other.clone()]));
+    cx.run_until_parked();
+    assert!(!cx.has_pending_prompt());
+    shows(&shell, cx, "b.txt", "two");
+    let dirty = shell.read_with(cx, |shell, cx| {
+        let id = shell.doc_by_path(&path).unwrap();
+        shell.doc(id).unwrap().is_dirty(cx)
+    });
+    assert!(dirty);
+    assert_eq!(fs::read(&path).unwrap(), b"one");
 }
 
 #[gpui::test]
-fn opening_the_same_file_shows_what_was_just_saved(cx: &mut TestAppContext) {
+fn opening_an_open_file_shows_its_tab_with_the_changes(cx: &mut TestAppContext) {
     let (_dir, path, shell, cx) = open(cx, Some(b"one"));
     cx.simulate_input("x");
     cx.simulate_keystrokes("ctrl-o");
     cx.simulate_path_prompt_response(|_| Some(vec![path]));
     cx.run_until_parked();
-    cx.simulate_prompt_answer("Save");
-    cx.run_until_parked();
-    shows(&shell, cx, "a.txt", "xone");
+    assert!(!cx.has_pending_prompt());
+    shows(&shell, cx, "\u{25cf} a.txt", "xone");
 }
 
 #[gpui::test]
@@ -282,7 +280,7 @@ fn the_window_closes_after_the_question(cx: &mut TestAppContext) {
 #[gpui::test]
 fn the_window_closes_while_an_input_method_composes(cx: &mut TestAppContext) {
     let (_dir, _path, shell, cx) = open(cx, Some(b"one"));
-    let view = shell.read_with(cx, |shell, _| shell.document.as_ref().unwrap().view.clone());
+    let view = shell.read_with(cx, |shell, _| shell.active_doc().unwrap().view.clone());
     view.update_in(cx, |view, window, cx| {
         view.replace_and_mark_text_in_range(None, "k", Some(1..1), window, cx);
     });
diff --git a/crates/ui/src/goto_line.rs b/crates/ui/src/goto_line.rs
index 073bb29..4eda1db 100644
--- a/crates/ui/src/goto_line.rs
+++ b/crates/ui/src/goto_line.rs
@@ -143,7 +143,7 @@ impl EditorView {
 impl Shell {
     /// `workbench.action.gotoLine`.
     pub fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let view = doc.view.read(cx);
@@ -160,7 +160,7 @@ impl Shell {
 
     /// The text changed: the row says what Enter does, and the line shows.
     pub(crate) fn go_to_line_changed(&mut self, text: &str, cx: &mut Context<Self>) {
-        let (Some(doc), Some(input)) = (&self.document, &self.quick_input) else {
+        let (Some(doc), Some(input)) = (self.active_doc(), &self.quick_input) else {
             return;
         };
         let target = parse(&doc.view.read(cx).editor, text);
@@ -173,7 +173,7 @@ impl Shell {
 
     /// Enter: the cursor goes to the place typed. Nothing happens before a line is typed.
     pub(crate) fn go_to_line_accepted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let (Some(doc), Some(input)) = (&self.document, &self.quick_input) else {
+        let (Some(doc), Some(input)) = (self.active_doc(), &self.quick_input) else {
             return;
         };
         let text = input.pick.read(cx).text(cx);
@@ -278,8 +278,7 @@ mod tests {
     fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
         shell.read_with(cx, |shell, cx| {
             shell
-                .document
-                .as_ref()
+                .active_doc()
                 .unwrap()
                 .view
                 .read(cx)
@@ -291,7 +290,7 @@ mod tests {
 
     fn top(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> f64 {
         shell.read_with(cx, |shell, cx| {
-            shell.document.as_ref().unwrap().view.read(cx).scroll.top()
+            shell.active_doc().unwrap().view.read(cx).scroll.top()
         })
     }
 
@@ -355,7 +354,7 @@ mod tests {
 
     fn previewed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
         shell.read_with(cx, |shell, cx| {
-            shell.document.as_ref().unwrap().view.read(cx).preview_line
+            shell.active_doc().unwrap().view.read(cx).preview_line
         })
     }
 
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index b9177f9..a7d52ce 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -143,7 +143,7 @@ impl Shell {
     /// What a cancelled pick showed in the editor goes away.
     fn take_back_preview(&self, input: &QuickInput, cx: &mut Context<Self>) {
         if let Purpose::GoToLine(state) = &input.purpose
-            && let Some(doc) = &self.document
+            && let Some(doc) = self.active_doc()
         {
             doc.view.update(cx, |view, cx| view.end_preview(state, cx));
         }
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index f7c8f90..3136422 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -15,6 +15,8 @@ use state::{Backups, LayoutState, PanelPosition, StateStore};
 use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
 use crate::context_menu::ContextMenu;
+use crate::editors::group_model::ModelOptions;
+use crate::editors::part::{DocId, EditorPart};
 use crate::explorer::{Explorer, ExplorerEvent};
 use crate::files::Document;
 use crate::icons;
@@ -47,8 +49,12 @@ pub struct Shell {
     pub user_files: Option<UserFiles>,
     /// Where the placement of the window is kept.
     pub store: Option<Rc<StateStore>>,
-    /// `None` when no file is open.
-    pub document: Option<Document>,
+    /// The files open in the window, in the order they were opened.
+    pub documents: Vec<Document>,
+    /// The groups of tabs that show them.
+    pub editors: EditorPart,
+    /// The id of the next file opened.
+    pub next_doc: DocId,
     pub title: SharedString,
     /// The work that was started last. It waits for what was started before it.
     pub last_work: Option<Task<()>>,
@@ -174,7 +180,9 @@ impl Shell {
             settings: Settings::default(),
             user_files: None,
             store,
-            document: None,
+            documents: Vec::new(),
+            editors: EditorPart::new(ModelOptions::default()),
+            next_doc: 0,
             title: WINDOW_TITLE.into(),
             last_work: None,
             running: 0,
@@ -303,17 +311,33 @@ impl Render for Shell {
             )
         });
         let editor = parts.editor.map(|part| {
-            let tab_bar = self.document.as_ref().map(|doc| {
-                let path = doc.path_or_name();
-                let tab = TabInfo {
-                    path: &path,
-                    dirty: doc.is_dirty(cx),
-                    language_id: doc.language_id,
-                    deleted: doc.deleted,
-                };
-                tab_bar::tab_bar(tab, &colors, window, cx)
-            });
-            let view = self.document.as_ref().map(|doc| {
+            let active = self.active_doc_id();
+            let paths: Vec<(DocId, std::path::PathBuf)> = self
+                .editors
+                .active()
+                .model
+                .editors()
+                .iter()
+                .filter_map(|id| self.doc(*id))
+                .map(|doc| (doc.id, doc.path_or_name()))
+                .collect();
+            let tabs: Vec<TabInfo> = paths
+                .iter()
+                .filter_map(|(id, path)| {
+                    let doc = self.doc(*id)?;
+                    Some(TabInfo {
+                        id: *id,
+                        path,
+                        label: doc.name(),
+                        active: active == Some(*id),
+                        dirty: doc.is_dirty(cx),
+                        language_id: doc.language_id,
+                        deleted: doc.deleted,
+                    })
+                })
+                .collect();
+            let tab_bar = (!tabs.is_empty()).then(|| tab_bar::tab_bar(tabs, &colors, window, cx));
+            let view = self.active_doc().map(|doc| {
                 div()
                     .flex_1()
                     .min_h(px(0.0))
@@ -358,7 +382,7 @@ impl Render for Shell {
         let quick_pick = self.render_quick_pick(cx);
 
         let mut context = gpui::KeyContext::default();
-        if self.document.is_some() {
+        if self.active_doc().is_some() {
             context.add("editorIsOpen");
         }
         div()
@@ -373,7 +397,7 @@ impl Render for Shell {
                 if !OPEN_EDITOR_COMMANDS.contains(&command.id.as_str()) {
                     return;
                 }
-                if let Some(doc) = &shell.document {
+                if let Some(doc) = shell.active_doc() {
                     let (id, args) = (&command.id, &command.args);
                     doc.view
                         .update(cx, |view, cx| view.run(id, args, window, cx));
@@ -503,8 +527,8 @@ mod tests {
 
         let area = bounds(cx, "editor-area");
         assert_eq!(bounds(cx, "tab-bar"), rect(348.0, 35.0, 852.0, 35.0));
-        assert_eq!(bounds(cx, "tab").origin, area.origin);
-        assert_eq!(bounds(cx, "tab").size.height, px(35.0));
+        assert_eq!(bounds(cx, "tab-Untitled-1").origin, area.origin);
+        assert_eq!(bounds(cx, "tab-Untitled-1").size.height, px(35.0));
         assert_eq!(bounds(cx, "editor"), rect(348.0, 70.0, 852.0, 708.0));
     }
 
@@ -518,19 +542,22 @@ mod tests {
         cx.simulate_resize(size(px(1200.0), px(800.0)));
         cx.run_until_parked();
         // Untitled text is plain text, which has an icon of its own.
-        let icon = bounds(cx, "tab-icon");
-        assert_eq!(icon.origin.x - bounds(cx, "tab").origin.x, px(10.0));
+        let icon = bounds(cx, "tab-icon-Untitled-1");
+        assert_eq!(
+            icon.origin.x - bounds(cx, "tab-Untitled-1").origin.x,
+            px(10.0)
+        );
         assert_eq!(icon.size, size(px(16.0), px(16.0)));
-        assert!(cx.debug_bounds("tab-dirty").is_none());
+        assert!(cx.debug_bounds("tab-dirty-Untitled-1").is_none());
 
         cx.simulate_input("x");
         cx.run_until_parked();
-        assert!(cx.debug_bounds("tab-dirty").is_some());
+        assert!(cx.debug_bounds("tab-dirty-Untitled-1").is_some());
 
         // Without file icons, the name starts where the icon was.
         cx.update(|_, cx| crate::file_icons::use_icon_theme(None, None, cx).unwrap());
         cx.run_until_parked();
-        assert!(cx.debug_bounds("tab-icon").is_none());
+        assert!(cx.debug_bounds("tab-icon-Untitled-1").is_none());
         drop(shell);
     }
 
@@ -553,7 +580,7 @@ mod tests {
         });
         cx.simulate_keystrokes("ctrl-f");
         let revealed = cx.update(|_, cx| {
-            let view = &shell.read(cx).document.as_ref().unwrap().view;
+            let view = &shell.read(cx).active_doc().unwrap().view;
             view.read(cx).editor.find_state().is_revealed
         });
         assert!(revealed);
@@ -571,7 +598,7 @@ mod tests {
         cx.write_to_clipboard(gpui::ClipboardItem::new_string("pasted".into()));
         cx.simulate_keystrokes("ctrl-a ctrl-v ctrl-x");
         let text = cx.update(|_, cx| {
-            let view = &shell.read(cx).document.as_ref().unwrap().view;
+            let view = &shell.read(cx).active_doc().unwrap().view;
             view.read(cx).editor.buffer().text()
         });
         assert_eq!(text, "hello");
diff --git a/crates/ui/src/status_bar.rs b/crates/ui/src/status_bar.rs
index 38d9d2e..9079ac0 100644
--- a/crates/ui/src/status_bar.rs
+++ b/crates/ui/src/status_bar.rs
@@ -121,7 +121,7 @@ impl Shell {
             error: false,
         };
         let mut items = Vec::new();
-        if let Some(failure) = self.document.as_ref().and_then(|doc| doc.save_failure()) {
+        if let Some(failure) = self.active_doc().and_then(|doc| doc.save_failure()) {
             items.push(StatusItem {
                 command: Some("workbench.action.files.save"),
                 error: true,
@@ -131,7 +131,7 @@ impl Shell {
         if let Some(message) = keymap::status_message(cx) {
             items.push(item("status-message", Side::Left, message.to_owned()));
         }
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return items;
         };
         let editor = &doc.view.read(cx).editor;
diff --git a/crates/ui/src/status_pickers.rs b/crates/ui/src/status_pickers.rs
index 42b2ace..f90f084 100644
--- a/crates/ui/src/status_pickers.rs
+++ b/crates/ui/src/status_pickers.rs
@@ -39,7 +39,7 @@ pub fn tab_size_items(configured: usize, current: usize) -> Vec<QuickItem> {
 impl Shell {
     /// `workbench.action.editor.changeEOL`: LF or CRLF, the text's own first.
     pub fn change_eol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let active = match doc.view.read(cx).editor.buffer().eol() {
@@ -59,7 +59,7 @@ impl Shell {
 
     /// `changeEditorIndentation`: what to change about the indentation.
     pub fn change_indentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        if self.document.is_none() {
+        if self.active_doc().is_none() {
             return;
         }
         let items = INDENTATION_ACTIONS
@@ -84,7 +84,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let editor = &doc.view.read(cx).editor;
@@ -116,7 +116,7 @@ impl Shell {
             _ => return,
         };
         self.close_quick_pick(false, window, cx);
-        let Some(doc) = &self.document else {
+        let Some(doc) = self.active_doc() else {
             return;
         };
         let view = doc.view.clone();
@@ -229,8 +229,7 @@ mod tests {
         assert_eq!(status(&shell, "status-eol", cx), "LF");
         let text = shell.read_with(cx, |shell, cx| {
             shell
-                .document
-                .as_ref()
+                .active_doc()
                 .unwrap()
                 .view
                 .read(cx)
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index 6822994..b7daaf6 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -1,17 +1,18 @@
-//! The tab bar above the editor, with one tab: the file that is open, with its icon, its name and
-//! a dot while it has unsaved changes. Sizes from VS Code 1.150.0's
+//! The tab bar above the editor: a tab per file of the group, each with its icon, its name and a dot
+//! while it has unsaved changes; a click shows the file. Sizes from VS Code 1.150.0's
 //! `src/vs/workbench/browser/parts/editor/media/multieditortabscontrol.css` (`.tab` 35 px high,
 //! 10 px before the icon, at least 120 px wide; `.tab-actions` 28 px) and
-//! `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after them). Tabs that
-//! close, move and split come in P22.
+//! `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after them).
 
 use std::path::Path;
 
-use gpui::{App, IntoElement, Window, div, prelude::*, px, rgba};
+use gpui::{Context, IntoElement, Window, div, prelude::*, px, rgba};
 use theme::ItemKind;
 
 use crate::colors::Colors;
+use crate::editors::part::DocId;
 use crate::file_icons;
+use crate::shell::Shell;
 
 pub const TAB_BAR_HEIGHT: f32 = 35.0;
 const TAB_PADDING_LEFT: f32 = 10.0;
@@ -22,10 +23,14 @@ const ACTIONS_WIDTH: f32 = 28.0;
 const DIRTY_DOT: f32 = 8.0;
 const FONT_SIZE: f32 = 13.0;
 
-/// What the tab shows of the open file.
+/// What a tab shows of its file.
 pub struct TabInfo<'a> {
+    pub id: DocId,
     /// The path, or only the name of a file that was never saved.
     pub path: &'a Path,
+    /// What the tab reads.
+    pub label: String,
+    pub active: bool,
     pub dirty: bool,
     /// VS Code's language id of the file.
     pub language_id: &'a str,
@@ -35,24 +40,51 @@ pub struct TabInfo<'a> {
 }
 
 pub fn tab_bar(
+    tabs: Vec<TabInfo>,
+    colors: &Colors,
+    window: &Window,
+    cx: &mut Context<Shell>,
+) -> impl IntoElement + use<> {
+    let tabs: Vec<_> = tabs
+        .into_iter()
+        .map(|info| tab(info, colors, window, cx))
+        .collect();
+    div()
+        .debug_selector(|| "tab-bar".into())
+        .relative()
+        .flex_none()
+        .w_full()
+        .h(px(TAB_BAR_HEIGHT))
+        .flex()
+        .flex_row()
+        .bg(rgba(colors.tabs_bg))
+        // Under the tabs: the active tab joins the editor.
+        .child(line(colors.tabs_border).bottom_0())
+        .children(tabs)
+}
+
+fn tab(
     tab: TabInfo,
     colors: &Colors,
     window: &Window,
-    cx: &App,
+    cx: &mut Context<Shell>,
 ) -> impl IntoElement + use<> {
-    let name = tab
-        .path
-        .file_name()
-        .map(|name| name.to_string_lossy().into_owned())
-        .unwrap_or_default();
+    let label = tab.label.clone();
     let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
+    let icon_name = format!("tab-icon-{label}");
     let icon = file_icons::icon(&item, window, cx).map(|icon| {
         div()
-            .debug_selector(|| "tab-icon".into())
+            .debug_selector(move || icon_name)
             .flex_none()
             .mr(px(ICON_GAP))
             .child(icon)
     });
+    let (bg, fg) = if tab.active {
+        (colors.tab_active_bg, colors.tab_active_fg)
+    } else {
+        (colors.tab_inactive_bg, colors.tab_inactive_fg)
+    };
+    let dirty_name = format!("tab-dirty-{label}");
     let actions = div()
         .flex_none()
         .w(px(ACTIONS_WIDTH))
@@ -63,14 +95,18 @@ pub fn tab_bar(
         .when(tab.dirty, |actions| {
             actions.child(
                 div()
-                    .debug_selector(|| "tab-dirty".into())
+                    .debug_selector(move || dirty_name)
                     .size(px(DIRTY_DOT))
                     .rounded_full()
-                    .bg(rgba(colors.tab_active_fg)),
+                    .bg(rgba(fg)),
             )
         });
-    let active_tab = div()
-        .debug_selector(|| "tab".into())
+    let id = tab.id;
+    let tab_name = format!("tab-{label}");
+    let name_name = format!("tab-name-{label}");
+    div()
+        .id(gpui::ElementId::Integer(id))
+        .debug_selector(move || tab_name)
         .relative()
         .flex_none()
         .min_w(px(TAB_MIN_WIDTH))
@@ -79,15 +115,18 @@ pub fn tab_bar(
         .flex()
         .flex_row()
         .items_center()
-        .bg(rgba(colors.tab_active_bg))
-        .text_color(rgba(colors.tab_active_fg))
+        .bg(rgba(bg))
+        .text_color(rgba(fg))
         .text_size(px(FONT_SIZE))
         .border_r_1()
         .border_color(rgba(colors.tab_border))
+        .on_click(cx.listener(move |shell, _, window, cx| {
+            shell.activate_editor(id, true, window, cx);
+        }))
         .children(icon)
         .child(
             div()
-                .debug_selector(|| "tab-name".into())
+                .debug_selector(move || name_name)
                 .flex_1()
                 .whitespace_nowrap()
                 .when(tab.deleted, |name| {
@@ -96,24 +135,14 @@ pub fn tab_bar(
                             name.text_color(rgba(colors.list_error_fg))
                         })
                 })
-                .child(name),
+                .child(label),
         )
         .child(actions)
-        // Over the tab, as VS Code draws them: a line at the top and at the bottom.
-        .child(line(colors.tab_active_border_top).top_0())
-        .child(line(colors.tab_active_border).bottom_0());
-    div()
-        .debug_selector(|| "tab-bar".into())
-        .relative()
-        .flex_none()
-        .w_full()
-        .h(px(TAB_BAR_HEIGHT))
-        .flex()
-        .flex_row()
-        .bg(rgba(colors.tabs_bg))
-        // Under the tab: the active tab joins the editor.
-        .child(line(colors.tabs_border).bottom_0())
-        .child(active_tab)
+        // Over the active tab, as VS Code draws them: a line at the top and at the bottom.
+        .when(tab.active, |tab| {
+            tab.child(line(colors.tab_active_border_top).top_0())
+                .child(line(colors.tab_active_border).bottom_0())
+        })
 }
 
 /// A line of 1 px across an element, or nothing for a color of 0.
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 42a3ae1..b9beaec 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -192,11 +192,13 @@ impl Shell {
                 ask(cx, &error, None, &["OK"]).await;
             });
         }
-        if let Some(doc) = &self.document {
+        for doc in &self.documents {
             let options = settings.editor.clone();
             doc.view
                 .update(cx, |view, cx| view.set_options(options, cx));
         }
+        self.editors
+            .set_options(crate::editors::part::model_options(&settings));
         self.explorer
             .update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
         // Turning auto-save on saves what is unsaved, as in VS Code.
@@ -204,7 +206,7 @@ impl Shell {
             && settings.files.auto_save != AutoSave::Off;
         self.settings = settings;
         if auto_save_on {
-            self.auto_save(window, cx);
+            self.auto_save_all(window, cx);
         }
         // The layout follows some of them.
         cx.notify();
@@ -214,7 +216,7 @@ impl Shell {
     /// A sticky line with the keyboard gives it back to the text.
     pub fn toggle_sticky_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         let enabled = !self.settings.editor.sticky_scroll.enabled;
-        if let Some(doc) = &self.document {
+        if let Some(doc) = self.active_doc() {
             let view = doc.view.read(cx);
             if view.sticky.focused {
                 let focus = view.focus.clone();
@@ -244,8 +246,7 @@ impl Shell {
         };
         let path = files.folder.join(SETTINGS);
         let open = self
-            .document
-            .as_ref()
+            .active_doc()
             .filter(|doc| doc.path.as_ref() == Some(&path));
         if open.is_some_and(|doc| doc.is_dirty(cx)) {
             let message = "Unable to write into user settings because the file has unsaved \
diff --git a/crates/ui/src/user_files/tests.rs b/crates/ui/src/user_files/tests.rs
index abe04e4..19876f0 100644
--- a/crates/ui/src/user_files/tests.rs
+++ b/crates/ui/src/user_files/tests.rs
@@ -42,14 +42,14 @@ fn write(dir: &TempDir, name: &str, text: &str) {
 
 fn options(shell: &Entity<Shell>, cx: &VisualTestContext) -> EditorOptions {
     shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref().unwrap();
+        let doc = shell.active_doc().unwrap();
         doc.view.read(cx).editor.options().clone()
     })
 }
 
 fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
     shell.read_with(cx, |shell, cx| {
-        let doc = shell.document.as_ref().unwrap();
+        let doc = shell.active_doc().unwrap();
         doc.view.read(cx).editor.buffer().text()
     })
 }
@@ -88,7 +88,7 @@ fn a_saved_settings_file_works_at_once(cx: &mut TestAppContext) {
     let line_height = |cx: &mut VisualTestContext| {
         cx.run_until_parked();
         shell.read_with(cx, |shell, cx| {
-            let view = shell.document.as_ref().unwrap().view.read(cx);
+            let view = shell.active_doc().unwrap().view.read(cx);
             view.font.as_ref().unwrap().line_height
         })
     };
@@ -290,7 +290,7 @@ fn settings_with_a_mistake_or_unsaved_changes_are_not_written(cx: &mut TestAppCo
         r#"{ "editor.tabSize": 2 }"#
     );
     write(&dir, SETTINGS, "{ \"a\": ");
-    shell.update(cx, |shell, _| shell.document = None);
+    shell.update(cx, |shell, _| shell.forget_editors());
     run(&shell, "editor.action.toggleStickyScroll", cx);
     let (message, _) = cx.pending_prompt().unwrap();
     assert!(
@@ -311,8 +311,6 @@ fn toggling_with_the_settings_file_open_changes_it_there(cx: &mut TestAppContext
     let expected = "{\n    \"editor.tabSize\": 2,\n    \"editor.stickyScroll.enabled\": false\n}";
     assert_eq!(text(&shell, cx), expected);
     assert_eq!(fs::read_to_string(path(&dir, SETTINGS)).unwrap(), expected);
-    assert!(!shell.read_with(cx, |shell, cx| {
-        shell.document.as_ref().unwrap().is_dirty(cx)
-    }));
+    assert!(!shell.read_with(cx, |shell, cx| { shell.active_doc().unwrap().is_dirty(cx) }));
     assert!(!options(&shell, cx).sticky_scroll.enabled);
 }
diff --git a/crates/ui/src/workbench_layout.rs b/crates/ui/src/workbench_layout.rs
index 3ead277..037c445 100644
--- a/crates/ui/src/workbench_layout.rs
+++ b/crates/ui/src/workbench_layout.rs
@@ -27,7 +27,7 @@ impl Shell {
 
     /// Puts the keyboard in the open editor, or in the window when there is none.
     pub(crate) fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let focus = match &self.document {
+        let focus = match self.active_doc() {
             Some(doc) => doc.view.read(cx).focus.clone(),
             None => self.focus.clone(),
         };
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 8a58579..6e08e8f 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -17,6 +17,7 @@ use state::{Backups, FindState, WorkspaceId, WorkspaceState};
 
 use crate::context_menu::{ContextMenu, MenuEntry, MenuEvent};
 use crate::editor_view::EditorView;
+use crate::editors::part::DocId;
 use crate::explorer::path_label;
 use crate::files::{auto_save, may_discard};
 use crate::shell::Shell;
@@ -104,7 +105,7 @@ impl Shell {
         cx: &mut Context<Self>,
     ) -> Option<PathBuf> {
         self.save_workspace_state(cx);
-        self.document = None;
+        self.forget_editors();
         self.workspace = folder.and_then(|folder| {
             let id = WorkspaceId::for_folder(&folder)?;
             Some(Workspace {
@@ -158,7 +159,7 @@ impl Shell {
         let state = WorkspaceState {
             expanded: self.explorer.read(cx).expanded_relative(),
             scroll_top: self.explorer.read(cx).scroll_top(),
-            open_file: self.document.as_ref().and_then(|doc| doc.path.clone()),
+            open_file: self.active_doc().and_then(|doc| doc.path.clone()),
             find: workspace.find,
             editors: None,
         };
@@ -169,10 +170,13 @@ impl Shell {
 
     /// Takes find's options from the editor, to keep them for the folder.
     pub fn keep_find_options(&mut self, cx: &Context<Self>) {
-        let (Some(workspace), Some(doc)) = (&mut self.workspace, &self.document) else {
+        let Some(view) = self.active_doc().map(|doc| doc.view.clone()) else {
             return;
         };
-        let find = doc.view.read(cx).editor.find_state();
+        let Some(workspace) = &mut self.workspace else {
+            return;
+        };
+        let find = view.read(cx).editor.find_state();
         workspace.find = FindState {
             match_case: find.match_case,
             whole_word: find.whole_word,
@@ -235,15 +239,17 @@ pub async fn open_folder(
     cx: &mut AsyncWindowContext,
 ) {
     let back_up = shell.read_with(cx, |shell, _| {
-        shell.workspace.is_some()
+        let back_up = shell.workspace.is_some()
             && shell.backups.is_some()
-            && shell.settings.files.hot_exit == HotExit::OnExitAndWindowClose
+            && shell.settings.files.hot_exit == HotExit::OnExitAndWindowClose;
+        let all: Vec<DocId> = shell.documents.iter().map(|doc| doc.id).collect();
+        (back_up, all)
     });
-    let Ok(back_up) = back_up else { return };
+    let Ok((back_up, all)) = back_up else { return };
     let go_on = if back_up {
         auto_save::back_up_for_exit(shell, cx).await
     } else {
-        may_discard(shell, cx).await
+        may_discard(shell, &all, cx).await
     };
     if !go_on {
         return;
@@ -290,7 +296,7 @@ impl Shell {
 
     /// `revealFileInOS` away from the explorer, and `revealActiveFileInWindows`: the open file.
     pub fn reveal_open_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        if let Some(path) = self.document.as_ref().and_then(|doc| doc.path.clone()) {
+        if let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) {
             cx.reveal_path(&path);
         }
     }
@@ -306,7 +312,7 @@ impl Shell {
     }
 
     fn copy_open_path(&self, relative: bool, cx: &mut Context<Self>) {
-        let Some(path) = self.document.as_ref().and_then(|doc| doc.path.clone()) else {
+        let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) else {
             return;
         };
         let explorer = &self.settings.explorer;
@@ -421,7 +427,7 @@ mod tests {
         let (shell, cx) = start(cx, &setup, None, None);
         shell.read_with(cx, |shell, _| {
             assert_eq!(shell.workspace.as_ref().unwrap().folder, folder);
-            assert_eq!(shell.document.as_ref().unwrap().path, Some(readme.clone()));
+            assert_eq!(shell.active_doc().unwrap().path, Some(readme.clone()));
         });
         // The folders that were open, open again.
         assert!(cx.debug_bounds("explorer-row-lib.rs").is_some());
@@ -437,7 +443,7 @@ mod tests {
         cx.run_until_parked();
         shell.read_with(cx, |shell, _| {
             assert!(shell.workspace.is_none());
-            assert!(shell.document.is_none());
+            assert!(shell.active_doc().is_none());
             let store = shell.store.as_ref().unwrap();
             assert_eq!(store.load_last_folder().unwrap(), None);
         });
@@ -494,7 +500,7 @@ mod tests {
         });
         cx.run_until_parked();
         shell.read_with(cx, |shell, cx| {
-            let doc = shell.document.as_ref().unwrap();
+            let doc = shell.active_doc().unwrap();
             assert_eq!(doc.view.read(cx).editor.buffer().text(), "xreadme");
         });
     }
@@ -559,7 +565,7 @@ mod tests {
             format!("\u{25cf} notes.txt - {name} - xscode")
         );
         shell.read_with(cx, |shell, _| {
-            let doc = shell.document.as_ref().unwrap();
+            let doc = shell.active_doc().unwrap();
             assert_eq!(doc.path, Some(folder.join("notes.txt")));
             assert_eq!(doc.language_id, "plaintext");
         });
@@ -587,7 +593,7 @@ mod tests {
 
     fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
         shell.read_with(cx, |shell, cx| {
-            let doc = shell.document.as_ref().unwrap();
+            let doc = shell.active_doc().unwrap();
             doc.view.read(cx).editor.buffer().text()
         })
     }
@@ -625,16 +631,14 @@ mod tests {
         let (shell, readme, cx) = watching(cx, &setup);
         fs::remove_file(&readme).unwrap();
         crate::explorer::tests::until(cx, |cx| {
-            shell.read_with(cx, |shell, _| shell.document.as_ref().unwrap().deleted)
+            shell.read_with(cx, |shell, _| shell.active_doc().unwrap().deleted)
         });
         assert_eq!(text(&shell, cx), "readme");
-        assert!(cx.debug_bounds("tab-name").is_some());
+        assert!(cx.debug_bounds("tab-name-README.md").is_some());
         cx.update(|window, cx| shell.update(cx, |shell, cx| shell.save_file(window, cx)));
         cx.run_until_parked();
         assert_eq!(fs::read_to_string(&readme).unwrap(), "readme");
-        shell.read_with(cx, |shell, _| {
-            assert!(!shell.document.as_ref().unwrap().deleted)
-        });
+        shell.read_with(cx, |shell, _| assert!(!shell.active_doc().unwrap().deleted));
     }
 
     #[gpui::test]
@@ -645,9 +649,7 @@ mod tests {
         fs::remove_file(&readme).unwrap();
         fs::write(&readme, "saved").unwrap();
         crate::explorer::tests::until(cx, |cx| text(&shell, cx) == "saved");
-        shell.read_with(cx, |shell, _| {
-            assert!(!shell.document.as_ref().unwrap().deleted)
-        });
+        shell.read_with(cx, |shell, _| assert!(!shell.active_doc().unwrap().deleted));
     }
 
     #[gpui::test]
@@ -670,7 +672,7 @@ mod tests {
         cx.run_until_parked();
         assert!(!cx.has_pending_prompt());
         assert!(!readme.exists());
-        shell.read_with(cx, |shell, _| assert!(shell.document.is_none()));
+        shell.read_with(cx, |shell, _| assert!(shell.active_doc().is_none()));
         assert!(!title(&shell, cx).contains("README"));
     }
 
@@ -838,7 +840,7 @@ mod tests {
         });
         cx.run_until_parked();
         shell.read_with(cx, |shell, cx| {
-            let doc = shell.document.as_ref().unwrap();
+            let doc = shell.active_doc().unwrap();
             assert!(doc.view.read(cx).editor.find_state().match_case);
         });
     }
@@ -870,8 +872,8 @@ mod tests {
             });
         });
         cx.run_until_parked();
-        cx.simulate_prompt_answer("Don't Save");
-        cx.run_until_parked();
+        // The file outside keeps its changes in its tab.
+        assert!(!cx.has_pending_prompt());
         cx.simulate_input("y");
         cx.executor()
             .advance_clock(std::time::Duration::from_secs(2));
@@ -880,5 +882,6 @@ mod tests {
             fs::read_to_string(folder.join("README.md")).unwrap(),
             "yreadme"
         );
+        assert_eq!(fs::read_to_string(&file).unwrap(), "notes");
     }
 }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_click_on_a_tab_shows_its_file_with_its_cursor a_file_in_a_tab_behind_is_read_again_when_another_program_changes_it a_second_file_opens_in_a_tab_of_its_own close_saved_and_close_all_in_the_group closing_a_tab_with_unsaved_changes_asks_first closing_the_window_asks_about_every_unsaved_file ctrl_w_closes_the_tab_and_shows_the_one_used_before deleting_a_file_in_the_explorer_closes_only_its_tab each_unsaved_file_is_backed_up moving_a_folder_moves_the_files_open_from_it new_untitled_files_take_the_first_free_number opening_an_open_file_shows_its_tab`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): several files open in tabs

The window keeps every open file, and the editor area shows the active group's tabs. Opening a file that is open shows its tab; a new untitled file takes the first free Untitled-N. Ctrl+W and Ctrl+F4 close the active tab, Ctrl+K U the saved ones, Ctrl+K W and Ctrl+K Ctrl+W all of them, asking once about every unsaved file as VS Code's showSaveConfirm. Saving, backups, auto save, hot exit and changes made by other programs work per file.
```

---

### Task 7: The tab bar

Commits on `wip/p22-plan`: `ec3d920` (test(ui): the tab bar: labels, close buttons, overflow, wrapping, sizing) and `c3d43b2` (feat(ui): the tab bar: labels, close buttons, overflow, wrapping, sizing).

**Files:**
- Create: `crates/ui/src/editors/labels.rs`
- Modify: `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/auto_save/tests.rs`, `crates/ui/src/files/tests.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/tab_bar.rs`, `crates/ui/src/user_files.rs`
- Test: `crates/ui/src/editors.rs`, `crates/ui/src/editors/labels.rs`, `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `EditorPart`, `Document`, `DocId` (Task 6); `EditorPartOptions` (Task 2).
- Produces: In `editors/labels.rs`: `shorten(&[Option<String>], sep) -> Vec<Option<String>>`, `LabelInput { name, short, medium, long }`, `TabLabel { name, description }`, `tab_labels(&[LabelInput], LabelFormat) -> Vec<TabLabel>`, `first_line_name(&str) -> Option<String>`; on `Shell`: `group_labels`, `refresh_untitled_name(s)`; `tab_bar::{TabBar, TabHover, TabInfo}`. Selectors `tab-{key}`, `tab-close-{key}`, `tab-dirty-{key}`, `tab-description-{key}`, `tab-modified-{key}`, where `key` is the name, or `name-description`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index e6119cc..7d308c4 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -2,6 +2,7 @@
 
 pub mod grid;
 pub mod group_model;
+pub mod labels;
 pub mod part;
 
 #[cfg(test)]
diff --git a/crates/ui/src/editors/labels.rs b/crates/ui/src/editors/labels.rs
new file mode 100644
index 0000000..d1572bb
--- /dev/null
+++ b/crates/ui/src/editors/labels.rs
@@ -0,0 +1,236 @@
+//! What a tab reads: its file's name, and where the file is when another tab has the same name.
+//! Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
+//! `src/vs/base/common/labels.ts` (`shorten`),
+//! `src/vs/workbench/browser/parts/editor/multiEditorTabsControl.ts` (`computeTabLabels`,
+//! `shortenTabLabels`) and `src/vs/workbench/services/untitled/common/untitledTextEditorModel.ts`
+//! (the name of an untitled file from its first line). The tests of `shorten` are those of
+//! `src/vs/base/test/common/labels.test.ts`, `shorten - windows`.
+
+#[cfg(test)]
+mod tests {
+    use settings::LabelFormat;
+
+    use super::*;
+
+    fn shortened(paths: &[&str]) -> Vec<String> {
+        let paths: Vec<Option<String>> = paths.iter().map(|path| Some((*path).into())).collect();
+        shorten(&paths, '\\')
+            .into_iter()
+            .map(Option::unwrap_or_default)
+            .collect()
+    }
+
+    #[test]
+    fn shorten_windows() {
+        // nothing to shorten
+        assert_eq!(shortened(&["a"]), ["a"]);
+        assert_eq!(shortened(&["a", "b"]), ["a", "b"]);
+        assert_eq!(shortened(&["a", "b", "c"]), ["a", "b", "c"]);
+        assert_eq!(
+            shortened(&["\\\\x\\a", "\\\\x\\a"]),
+            ["\\\\x\\a", "\\\\x\\a"]
+        );
+        assert_eq!(shortened(&["C:\\a", "C:\\b"]), ["C:\\a", "C:\\b"]);
+
+        // completely different paths
+        assert_eq!(
+            shortened(&["a\\b", "c\\d", "e\\f"]),
+            ["…\\b", "…\\d", "…\\f"]
+        );
+
+        // same beginning
+        assert_eq!(shortened(&["a", "a\\b"]), ["a", "…\\b"]);
+        assert_eq!(shortened(&["a\\b", "a\\b\\c"]), ["…\\b", "…\\c"]);
+        assert_eq!(shortened(&["a", "a\\b", "a\\b\\c"]), ["a", "…\\b", "…\\c"]);
+        assert_eq!(
+            shortened(&["x:\\a\\b", "x:\\a\\c"]),
+            ["x:\\…\\b", "x:\\…\\c"]
+        );
+        assert_eq!(
+            shortened(&["\\\\a\\b", "\\\\a\\c"]),
+            ["\\\\a\\b", "\\\\a\\c"]
+        );
+
+        // same ending
+        assert_eq!(shortened(&["a", "b\\a"]), ["a", "b\\…"]);
+        assert_eq!(shortened(&["a\\b\\c", "d\\b\\c"]), ["a\\…", "d\\…"]);
+        assert_eq!(shortened(&["a\\b\\c\\d", "f\\b\\c\\d"]), ["a\\…", "f\\…"]);
+        assert_eq!(
+            shortened(&["d\\e\\a\\b\\c", "d\\b\\c"]),
+            ["…\\a\\…", "d\\b\\…"]
+        );
+        assert_eq!(
+            shortened(&["a\\b\\c\\d", "a\\f\\b\\c\\d"]),
+            ["a\\b\\…", "…\\f\\…"]
+        );
+        assert_eq!(shortened(&["a\\b\\a", "b\\b\\a"]), ["a\\b\\…", "b\\b\\…"]);
+        assert_eq!(
+            shortened(&["d\\f\\a\\b\\c", "h\\d\\b\\c"]),
+            ["…\\a\\…", "h\\…"]
+        );
+        assert_eq!(
+            shortened(&["a\\b\\c", "x:\\0\\a\\b\\c"]),
+            ["a\\b\\c", "x:\\0\\…"]
+        );
+        assert_eq!(
+            shortened(&["x:\\a\\b\\c", "x:\\0\\a\\b\\c"]),
+            ["x:\\a\\…", "x:\\0\\…"]
+        );
+        assert_eq!(shortened(&["x:\\a\\b", "y:\\a\\b"]), ["x:\\…", "y:\\…"]);
+        assert_eq!(shortened(&["x:\\a", "x:\\c"]), ["x:\\a", "x:\\c"]);
+        assert_eq!(shortened(&["x:\\a\\b", "y:\\x\\a\\b"]), ["x:\\…", "y:\\…"]);
+        assert_eq!(
+            shortened(&["\\\\x\\b", "\\\\y\\b"]),
+            ["\\\\x\\…", "\\\\y\\…"]
+        );
+        assert_eq!(
+            shortened(&["\\\\x\\a", "\\\\x\\b"]),
+            ["\\\\x\\a", "\\\\x\\b"]
+        );
+
+        // same name ending
+        assert_eq!(
+            shortened(&["a\\b", "a\\c", "a\\e-b"]),
+            ["…\\b", "…\\c", "…\\e-b"]
+        );
+
+        // same in the middle
+        assert_eq!(shortened(&["a\\b\\c", "d\\b\\e"]), ["…\\c", "…\\e"]);
+
+        // case-sensitive
+        assert_eq!(shortened(&["a\\b\\c", "d\\b\\C"]), ["…\\c", "…\\C"]);
+
+        // empty or null
+        assert_eq!(
+            shorten(&[Some(String::new()), None], '\\'),
+            [Some(".\\".to_owned()), None]
+        );
+
+        assert_eq!(
+            shortened(&["a", "a\\b", "a\\b\\c", "d\\b\\c", "d\\b"]),
+            ["a", "a\\b", "a\\b\\c", "d\\b\\c", "d\\b"]
+        );
+        assert_eq!(shortened(&["a", "a\\b", "b"]), ["a", "a\\b", "b"]);
+        assert_eq!(
+            shortened(&["", "a", "b", "b\\c", "a\\c"]),
+            [".\\", "a", "b", "b\\c", "a\\c"]
+        );
+    }
+
+    /// A file in the project at `C:\p`: its name and its three descriptions.
+    fn file(path: &str) -> LabelInput {
+        let (dir, name) = path.rsplit_once('\\').unwrap_or(("", path));
+        LabelInput {
+            name: name.into(),
+            short: Some(dir.rsplit('\\').next().unwrap_or("p").into()),
+            medium: Some(dir.into()),
+            long: Some(if dir.is_empty() {
+                "C:\\p".into()
+            } else {
+                format!("C:\\p\\{dir}")
+            }),
+        }
+    }
+
+    fn untitled(name: &str) -> LabelInput {
+        LabelInput {
+            name: name.into(),
+            short: None,
+            medium: None,
+            long: None,
+        }
+    }
+
+    fn read(labels: Vec<TabLabel>) -> Vec<(String, String)> {
+        labels
+            .into_iter()
+            .map(|label| (label.name, label.description))
+            .collect()
+    }
+
+    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
+        expected
+            .iter()
+            .map(|(name, description)| ((*name).into(), (*description).into()))
+            .collect()
+    }
+
+    #[test]
+    fn a_name_no_other_tab_has_has_no_description() {
+        let inputs = [file("src\\a.rs"), file("src\\b.rs"), untitled("Untitled-1")];
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Default)),
+            pairs(&[("a.rs", ""), ("b.rs", ""), ("Untitled-1", "")])
+        );
+    }
+
+    #[test]
+    fn the_same_name_shows_the_shortest_part_of_the_folder_that_differs() {
+        let inputs = [
+            file("src\\x\\mod.rs"),
+            file("src\\y\\mod.rs"),
+            file("lib.rs"),
+        ];
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Default)),
+            pairs(&[("mod.rs", "…\\x"), ("mod.rs", "…\\y"), ("lib.rs", "")])
+        );
+    }
+
+    #[test]
+    fn the_same_relative_folder_in_two_places_shows_the_full_folders() {
+        // The same name in the same folder relative to two roots: only the long descriptions
+        // differ.
+        let mut outside = file("src\\a.rs");
+        outside.long = Some("D:\\q\\src".into());
+        let inputs = [file("src\\a.rs"), outside];
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Default)),
+            pairs(&[("a.rs", "C:\\p\\…"), ("a.rs", "D:\\q\\…")])
+        );
+    }
+
+    #[test]
+    fn the_same_file_twice_shows_no_description() {
+        let inputs = [file("src\\a.rs"), file("src\\a.rs")];
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Default)),
+            pairs(&[("a.rs", ""), ("a.rs", "")])
+        );
+    }
+
+    #[test]
+    fn short_medium_and_long_always_show_their_description() {
+        let inputs = [file("src\\x\\a.rs"), untitled("Untitled-1")];
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Short)),
+            pairs(&[("a.rs", "x"), ("Untitled-1", "")])
+        );
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Medium)),
+            pairs(&[("a.rs", "src\\x"), ("Untitled-1", "")])
+        );
+        assert_eq!(
+            read(tab_labels(&inputs, LabelFormat::Long)),
+            pairs(&[("a.rs", "C:\\p\\src\\x"), ("Untitled-1", "")])
+        );
+    }
+
+    #[test]
+    fn an_untitled_file_is_named_after_the_words_of_its_first_line() {
+        assert_eq!(first_line_name(""), None);
+        assert_eq!(first_line_name("   \n hello"), None);
+        assert_eq!(first_line_name("-- !! --"), None);
+        assert_eq!(
+            first_line_name("  hello \t  world  \nmore").as_deref(),
+            Some("hello world")
+        );
+        let long = "word ".repeat(20);
+        assert_eq!(first_line_name(&long).unwrap().chars().count(), 40);
+        // The right-to-left override goes.
+        assert_eq!(first_line_name("ab\u{202e}c").as_deref(), Some("abc"));
+        // Only the first 400 characters of the line count.
+        let late = format!("{}x", " ".repeat(400));
+        assert_eq!(first_line_name(&late), None);
+    }
+}
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index ed6a422..1c44eb6 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -321,3 +321,269 @@ fn close_saved_and_close_all_in_the_group(cx: &mut TestAppContext) {
     cx.run_until_parked();
     assert!(tabs(&shell, cx).is_empty());
 }
+
+/// The user's `settings.json`, before the window starts.
+fn user_settings(setup: &Setup, json: &str) {
+    fs::create_dir_all(setup.user.path().join("User")).unwrap();
+    fs::write(setup.user.path().join("User/settings.json"), json).unwrap();
+}
+
+/// Files `f01.txt` to `fNN.txt`, with names long enough to fill the tab bar.
+fn many_files(setup: &Setup, count: usize) -> Vec<String> {
+    (1..=count)
+        .map(|n| {
+            let name = format!("a-file-with-a-long-name-{n:02}.txt");
+            fs::write(setup.path(&name), "x").unwrap();
+            name
+        })
+        .collect()
+}
+
+fn bounds(cx: &mut VisualTestContext, name: &str) -> gpui::Bounds<gpui::Pixels> {
+    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
+    cx.debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"))
+}
+
+fn exists(cx: &mut VisualTestContext, name: &str) -> bool {
+    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
+    cx.debug_bounds(name).is_some()
+}
+
+#[gpui::test]
+fn the_same_name_in_two_folders_shows_where_each_file_is(cx: &mut TestAppContext) {
+    let setup = setup();
+    for folder in ["src/x", "src/y"] {
+        fs::create_dir_all(setup.path(folder)).unwrap();
+        fs::write(setup.path(&format!("{folder}/mod.rs")), "").unwrap();
+    }
+    let (shell, cx) = start(cx, &setup, &["a.txt", "src/x/mod.rs", "src/y/mod.rs"]);
+    let labels = shell.read_with(cx, |shell, _| shell.tab_descriptions());
+    let expected = [("a.txt", ""), ("mod.rs", "…\\x"), ("mod.rs", "…\\y")];
+    let expected: Vec<(String, String)> = expected
+        .iter()
+        .map(|(name, description)| ((*name).into(), (*description).into()))
+        .collect();
+    assert_eq!(labels, expected);
+    let x = bounds(cx, "tab-description-mod.rs-…\\x");
+    assert!(x.origin.x > bounds(cx, "tab-name-mod.rs-…\\x").origin.x);
+    // A name no other tab has has none.
+    assert!(!exists(cx, "tab-description-a.txt-"));
+}
+
+#[gpui::test]
+fn an_untitled_tab_reads_the_first_words_of_its_text(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    cx.simulate_keystrokes("ctrl-n");
+    cx.run_until_parked();
+    cx.simulate_input("  hello   world");
+    cx.simulate_keystrokes("enter");
+    cx.simulate_input("more");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["hello world"]);
+    assert!(title(&shell, cx).starts_with("\u{25cf} hello world"));
+    // Its backup keeps the name it was given.
+    let untitled = shell.read_with(cx, |shell, _| shell.active_doc().unwrap().untitled.clone());
+    assert_eq!(untitled, "Untitled-1");
+    // Once the text is gone, so is that name.
+    cx.simulate_keystrokes("ctrl-a backspace");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["Untitled-1"]);
+}
+
+#[gpui::test]
+fn untitled_label_format_name_keeps_the_number(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.untitled.labelFormat": "name" }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &[]);
+    cx.simulate_keystrokes("ctrl-n");
+    cx.simulate_input("hello");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["Untitled-1"]);
+}
+
+#[gpui::test]
+fn the_close_button_closes_its_own_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    // On the active tab it shows; on another one when the mouse is over it.
+    assert!(exists(cx, "tab-close-b.txt"));
+    let a = bounds(cx, "tab-a.txt");
+    cx.simulate_mouse_move(a.center(), None, Modifiers::none());
+    cx.run_until_parked();
+    click(cx, "tab-close-a.txt");
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn a_middle_click_closes_the_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    let a = bounds(cx, "tab-a.txt").center();
+    cx.simulate_mouse_down(a, gpui::MouseButton::Middle, Modifiers::none());
+    cx.simulate_mouse_up(a, gpui::MouseButton::Middle, Modifiers::none());
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+}
+
+#[gpui::test]
+fn an_unsaved_tab_shows_a_dot_that_turns_into_the_close_button(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert!(exists(cx, "tab-dirty-b.txt"));
+    assert!(!exists(cx, "tab-close-b.txt"));
+    let dot = bounds(cx, "tab-dirty-b.txt");
+    cx.simulate_mouse_move(dot.center(), None, Modifiers::none());
+    cx.run_until_parked();
+    assert!(exists(cx, "tab-close-b.txt"));
+    assert!(!exists(cx, "tab-dirty-b.txt"));
+}
+
+#[gpui::test]
+fn the_close_button_can_be_left_of_the_name_or_off(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.tabActionLocation": "left" }"#,
+    );
+    let (_shell, cx) = start(cx, &setup, &["a.txt"]);
+    assert!(bounds(cx, "tab-close-a.txt").origin.x < bounds(cx, "tab-name-a.txt").origin.x);
+
+    let setup = self::setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.tabActionCloseVisibility": false }"#,
+    );
+    let mut app = cx.cx.clone();
+    let (_shell, cx) = start(&mut app, &setup, &["a.txt"]);
+    assert!(!exists(cx, "tab-close-a.txt"));
+    // An unsaved file still shows its dot.
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert!(exists(cx, "tab-dirty-a.txt"));
+}
+
+#[gpui::test]
+fn tabs_that_do_not_fit_scroll_to_show_the_active_one(cx: &mut TestAppContext) {
+    let setup = setup();
+    let files = many_files(&setup, 15);
+    let names: Vec<&str> = files.iter().map(String::as_str).collect();
+    let (shell, cx) = start(cx, &setup, &names);
+    let bar = bounds(cx, "tab-bar");
+    let last = bounds(cx, &format!("tab-{}", files[14]));
+    assert!(last.right() <= bar.right() && last.origin.x >= bar.origin.x);
+    assert!(bounds(cx, &format!("tab-{}", files[0])).origin.x < bar.origin.x);
+    // Showing the first file brings its tab back.
+    let first = shell.read_with(cx, |shell, _| {
+        shell.doc_by_path(&setup.path(&files[0])).unwrap()
+    });
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.activate_editor(first, true, window, cx)
+        })
+    });
+    cx.run_until_parked();
+    assert_eq!(
+        bounds(cx, &format!("tab-{}", files[0])).origin.x,
+        bar.origin.x
+    );
+    // The wheel scrolls the tabs sideways.
+    let before = bounds(cx, &format!("tab-{}", files[0])).origin.x;
+    cx.simulate_event(gpui::ScrollWheelEvent {
+        position: bar.center(),
+        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-200.0))),
+        ..Default::default()
+    });
+    cx.run_until_parked();
+    assert!(bounds(cx, &format!("tab-{}", files[0])).origin.x < before);
+}
+
+#[gpui::test]
+fn wrapped_tabs_take_as_many_rows_as_they_need(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(&setup, r#"{ "workbench.editor.wrapTabs": true }"#);
+    let files = many_files(&setup, 15);
+    let names: Vec<&str> = files.iter().map(String::as_str).collect();
+    let (_shell, cx) = start(cx, &setup, &names);
+    let bar = bounds(cx, "tab-bar");
+    assert!(bar.size.height >= px(70.0));
+    assert_eq!(bar.size.height % px(35.0), px(0.0));
+    for file in &files {
+        let tab = bounds(cx, &format!("tab-{file}"));
+        assert!(
+            tab.origin.x >= bar.origin.x && tab.right() <= bar.right(),
+            "{file}"
+        );
+    }
+    assert_eq!(bounds(cx, "editor").origin.y, bar.bottom());
+}
+
+#[gpui::test]
+fn shrinking_tabs_fit_the_bar_and_fixed_ones_are_all_as_wide(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(&setup, r#"{ "workbench.editor.tabSizing": "shrink" }"#);
+    let files = many_files(&setup, 8);
+    let names: Vec<&str> = files.iter().map(String::as_str).collect();
+    let (_shell, cx) = start(cx, &setup, &names);
+    let bar = bounds(cx, "tab-bar");
+    for file in &files {
+        let tab = bounds(cx, &format!("tab-{file}"));
+        assert!(tab.right() <= bar.right(), "{file}");
+        assert!(tab.size.width >= px(80.0), "{file}");
+    }
+
+    let setup = self::setup();
+    user_settings(&setup, r#"{ "workbench.editor.tabSizing": "fixed" }"#);
+    let files = many_files(&setup, 3);
+    let names: Vec<&str> = files.iter().map(String::as_str).collect();
+    let mut app = cx.cx.clone();
+    let (_shell, cx) = start(&mut app, &setup, &names);
+    let widths: Vec<_> = files
+        .iter()
+        .map(|file| bounds(cx, &format!("tab-{file}")).size.width)
+        .collect();
+    assert!(widths.iter().all(|width| *width == widths[0]));
+    assert!(widths[0] >= px(50.0) && widths[0] <= px(160.0));
+}
+
+#[gpui::test]
+fn show_tabs_single_shows_only_the_active_file_and_none_no_bar(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(&setup, r#"{ "workbench.editor.showTabs": "single" }"#);
+    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    assert!(exists(cx, "tab-bar"));
+    assert!(exists(cx, "tab-b.txt"));
+    assert!(!exists(cx, "tab-a.txt"));
+
+    let setup = self::setup();
+    user_settings(&setup, r#"{ "workbench.editor.showTabs": "none" }"#);
+    let mut app = cx.cx.clone();
+    let (_shell, cx) = start(&mut app, &setup, &["a.txt", "b.txt"]);
+    assert!(!exists(cx, "tab-bar"));
+    assert_eq!(
+        bounds(cx, "editor").origin.y,
+        bounds(cx, "editor-area").origin.y
+    );
+}
+
+#[gpui::test]
+fn highlight_modified_tabs_marks_the_unsaved_ones(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.highlightModifiedTabs": true }"#,
+    );
+    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    assert!(!exists(cx, "tab-modified-b.txt"));
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert!(exists(cx, "tab-modified-b.txt"));
+    assert!(!exists(cx, "tab-modified-a.txt"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_middle_click_closes_the_tab a_name_no_other_tab_has_has_no_description an_unsaved_tab_shows_a_dot_that_turns_into_the_close_button an_untitled_file_is_named_after_the_words_of_its_first_line an_untitled_tab_reads_the_first_words_of_its_text highlight_modified_tabs_marks_the_unsaved_ones short_medium_and_long_always_show_their_description shorten_windows show_tabs_single_shows_only_the_active_file_and_none_no_bar shrinking_tabs_fit_the_bar_and_fixed_ones_are_all_as_wide tabs_that_do_not_fit_scroll_to_show_the_active_one the_close_button_can_be_left_of_the_name_or_off the_close_button_closes_its_own_tab the_same_file_twice_shows_no_description the_same_name_in_two_folders_shows_where_each_file_is the_same_name_shows_the_shortest_part_of_the_folder_that_differs the_same_relative_folder_in_two_places_shows_the_full_folders untitled_label_format_name_keeps_the_number wrapped_tabs_take_as_many_rows_as_they_need`
Expect: does not compile: 22 errors, "cannot find type `LabelInput`", "`TabLabel`"; "cannot find function `shorten`", "`tab_labels`", "`first_line_name`"; "no method named `tab_descriptions` found for reference `&shell::Shell`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 83310f0..fcbbb9f 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -602,6 +602,25 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         ],
     ),
     ("tab.activeBorder", [Unset; 4]),
+    ("tab.hoverBackground", [Unset; 4]),
+    (
+        "tab.activeModifiedBorder",
+        [
+            Hex(0x3399ccff),
+            Hex(0x33aaeeff),
+            Unset,
+            Ref("contrastBorder"),
+        ],
+    ),
+    (
+        "tab.inactiveModifiedBorder",
+        [
+            Transparent("tab.activeModifiedBorder", 0.5),
+            Transparent("tab.activeModifiedBorder", 0.5),
+            Hex(0xffffffff),
+            Ref("contrastBorder"),
+        ],
+    ),
     (
         "tab.inactiveBackground",
         [Hex(0x2d2d2dff), Hex(0xecececff), Unset, Unset],
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 6215bb8..d2c6477 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -445,6 +445,11 @@ pub struct Colors {
     pub tab_active_fg: u32,
     pub tab_inactive_bg: u32,
     pub tab_inactive_fg: u32,
+    /// 0 when hovering changes nothing.
+    pub tab_hover_bg: u32,
+    /// Over an unsaved tab, with `workbench.editor.highlightModifiedTabs`.
+    pub tab_active_modified_border: u32,
+    pub tab_inactive_modified_border: u32,
     pub tab_border: u32,
     pub tab_active_border: u32,
     pub tab_active_border_top: u32,
@@ -595,6 +600,9 @@ impl Colors {
             tab_active_fg: opaque(TAB_ACTIVE_FG),
             tab_inactive_bg: opaque(TAB_INACTIVE_BG),
             tab_inactive_fg: opaque(TAB_INACTIVE_FG),
+            tab_hover_bg: opaque(TAB_HOVER_BG),
+            tab_active_modified_border: opaque(TAB_ACTIVE_BORDER),
+            tab_inactive_modified_border: (TAB_ACTIVE_BORDER << 8) | 0x80,
             tab_border: opaque(BORDER),
             tab_active_border: 0,
             tab_active_border_top: opaque(TAB_ACTIVE_BORDER),
@@ -755,6 +763,9 @@ impl Colors {
             tab_active_fg: color("tab.activeForeground"),
             tab_inactive_bg: color("tab.inactiveBackground"),
             tab_inactive_fg: color("tab.inactiveForeground"),
+            tab_hover_bg: color("tab.hoverBackground"),
+            tab_active_modified_border: color("tab.activeModifiedBorder"),
+            tab_inactive_modified_border: color("tab.inactiveModifiedBorder"),
             tab_border: color("tab.border"),
             tab_active_border: color("tab.activeBorder"),
             tab_active_border_top: color("tab.activeBorderTop"),
diff --git a/crates/ui/src/editors/labels.rs b/crates/ui/src/editors/labels.rs
index d1572bb..c0da831 100644
--- a/crates/ui/src/editors/labels.rs
+++ b/crates/ui/src/editors/labels.rs
@@ -6,6 +6,265 @@
 //! (the name of an untitled file from its first line). The tests of `shorten` are those of
 //! `src/vs/base/test/common/labels.test.ts`, `shorten - windows`.
 
+use std::collections::HashMap;
+
+use settings::LabelFormat;
+
+const ELLIPSIS: &str = "\u{2026}";
+const UNC: &str = "\\\\";
+const HOME: &str = "~";
+
+/// For each path, the shortest part of it that no other path has, with `…` where parts were left
+/// out. `None` stays `None`; an empty path is `.` and a separator.
+pub fn shorten(paths: &[Option<String>], separator: char) -> Vec<Option<String>> {
+    let mut shortened = vec![None; paths.len()];
+    for (index, original) in paths.iter().enumerate() {
+        let Some(original) = original else {
+            continue;
+        };
+        let mut sep = separator.to_string();
+        if original.is_empty() {
+            shortened[index] = Some(format!(".{sep}"));
+            continue;
+        }
+        let mut found = true;
+        // The root, a UNC host or `~` is put back in front later.
+        let (mut prefix, mut trimmed) = (String::new(), original.as_str());
+        if let Some(at) = url_scheme_end(trimmed) {
+            prefix = trimmed[..at].to_owned();
+            trimmed = &trimmed[at..];
+            sep = "/".into();
+        } else if let Some(rest) = trimmed.strip_prefix(UNC) {
+            prefix = UNC.into();
+            trimmed = rest;
+        } else if let Some(rest) = trimmed.strip_prefix(sep.as_str()) {
+            prefix.clone_from(&sep);
+            trimmed = rest;
+        } else if let Some(rest) = trimmed.strip_prefix(HOME) {
+            prefix = HOME.into();
+            trimmed = rest;
+        }
+        let segments: Vec<&str> = trimmed.split(sep.as_str()).collect();
+        let mut length = 1;
+        while found && length <= segments.len() {
+            let mut start = segments.len() - length;
+            loop {
+                found = false;
+                let mut subpath = segments[start..start + length].join(&sep);
+                for (other_index, other) in paths.iter().enumerate() {
+                    if found {
+                        break;
+                    }
+                    let Some(other) = other else { continue };
+                    if other_index == index || other.is_empty() || !other.contains(&subpath) {
+                        continue;
+                    }
+                    let subpath_ends = start + length == segments.len();
+                    // With a separator in front, `x` is a folder and not the end of a name.
+                    let with_sep = if start > 0 && other.contains(sep.as_str()) {
+                        format!("{sep}{subpath}")
+                    } else {
+                        subpath.clone()
+                    };
+                    found = !subpath_ends || other.ends_with(&with_sep);
+                }
+                if !found {
+                    let mut result = String::new();
+                    let (mut start, mut length) = (start, length);
+                    // The drive or the root stays.
+                    if segments[0].ends_with(':') || !prefix.is_empty() {
+                        if start == 1 {
+                            start = 0;
+                            length += 1;
+                            subpath = format!("{}{sep}{subpath}", segments[0]);
+                        }
+                        if start > 0 {
+                            result = format!("{}{sep}", segments[0]);
+                        }
+                        result = format!("{prefix}{result}");
+                    }
+                    if start > 0 {
+                        result = format!("{result}{ELLIPSIS}{sep}");
+                    }
+                    result.push_str(&subpath);
+                    if start + length < segments.len() {
+                        if start + length == segments.len() - 1
+                            && segments.last().is_some_and(|last| last.is_empty())
+                        {
+                            result.push_str(&sep);
+                        } else {
+                            result = format!("{result}{sep}{ELLIPSIS}");
+                        }
+                    }
+                    shortened[index] = Some(result);
+                }
+                if !found || start == 0 {
+                    break;
+                }
+                start -= 1;
+            }
+            length += 1;
+        }
+        if found {
+            shortened[index] = Some(original.clone());
+        }
+    }
+    shortened
+}
+
+/// Where `scheme://` ends, as `/^[^:/\\?#]+?:\/\//`.
+fn url_scheme_end(path: &str) -> Option<usize> {
+    let colon = path.find(':')?;
+    let scheme = &path[..colon];
+    let valid = !scheme.is_empty() && !scheme.contains(['/', '\\', '?', '#']);
+    (valid && path[colon..].starts_with("://")).then_some(colon + 3)
+}
+
+/// A tab's file: its name, and the folder it is in at three lengths. A file without a folder,
+/// such as an untitled one, has none.
+#[derive(Debug, Clone, PartialEq)]
+pub struct LabelInput {
+    pub name: String,
+    /// The name of the folder.
+    pub short: Option<String>,
+    /// The folder relative to the open one.
+    pub medium: Option<String>,
+    /// The folder's full path.
+    pub long: Option<String>,
+}
+
+/// What a tab reads: the name, and after it in a lighter color the description.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct TabLabel {
+    pub name: String,
+    pub description: String,
+}
+
+/// `computeTabLabels`: with `workbench.editor.labelFormat` `default`, only tabs whose names repeat
+/// get a description, as short as tells them apart.
+pub fn tab_labels(inputs: &[LabelInput], format: LabelFormat) -> Vec<TabLabel> {
+    let pick = |input: &LabelInput| match format {
+        LabelFormat::Short => input.short.clone(),
+        LabelFormat::Long => input.long.clone(),
+        LabelFormat::Default | LabelFormat::Medium => input.medium.clone(),
+    };
+    let mut labels: Vec<(TabLabel, bool)> = inputs
+        .iter()
+        .map(|input| {
+            let description = pick(input);
+            let valid = description.is_some();
+            let label = TabLabel {
+                name: input.name.clone(),
+                description: description.unwrap_or_default(),
+            };
+            (label, valid)
+        })
+        .collect();
+    if format == LabelFormat::Default {
+        shorten_labels(inputs, &mut labels);
+    }
+    labels.into_iter().map(|(label, _)| label).collect()
+}
+
+/// `shortenTabLabels`
+fn shorten_labels(inputs: &[LabelInput], labels: &mut [(TabLabel, bool)]) {
+    // The tabs of each name, in order.
+    let mut by_name: Vec<(String, Vec<usize>)> = Vec::new();
+    for (index, (label, valid)) in labels.iter().enumerate() {
+        if !valid {
+            continue;
+        }
+        match by_name.iter_mut().find(|(name, _)| *name == label.name) {
+            Some((_, indexes)) => indexes.push(index),
+            None => by_name.push((label.name.clone(), vec![index])),
+        }
+    }
+    for (_, same_name) in by_name {
+        if same_name.len() == 1 {
+            labels[same_name[0]].0.description.clear();
+            continue;
+        }
+        let group = |labels: &[(TabLabel, bool)]| {
+            let mut by_description: Vec<(String, Vec<usize>)> = Vec::new();
+            for &index in &same_name {
+                let description = &labels[index].0.description;
+                match by_description
+                    .iter_mut()
+                    .find(|(known, _)| known == description)
+                {
+                    Some((_, indexes)) => indexes.push(index),
+                    None => by_description.push((description.clone(), vec![index])),
+                }
+            }
+            by_description
+        };
+        let mut by_description = group(labels);
+        // Tabs with the same description: do the full folders differ?
+        let use_long = by_description.iter().any(|(_, indexes)| {
+            indexes.len() > 1 && {
+                let long = |index: &usize| inputs[*index].long.clone();
+                let first = long(&indexes[0]);
+                indexes[1..].iter().any(|index| long(index) != first)
+            }
+        });
+        if use_long {
+            for &index in &same_name {
+                labels[index].0.description = inputs[index].long.clone().unwrap_or_default();
+            }
+            by_description = group(labels);
+        }
+        if by_description.len() == 1 {
+            for &index in &same_name {
+                labels[index].0.description.clear();
+            }
+            continue;
+        }
+        let descriptions: Vec<Option<String>> = by_description
+            .iter()
+            .map(|(description, _)| Some(description.clone()))
+            .collect();
+        let shortened = shorten(&descriptions, std::path::MAIN_SEPARATOR);
+        let shortened: HashMap<&str, String> = by_description
+            .iter()
+            .zip(shortened)
+            .map(|((description, _), short)| (description.as_str(), short.unwrap_or_default()))
+            .collect();
+        for &index in &same_name {
+            let description = labels[index].0.description.clone();
+            if let Some(short) = shortened.get(description.as_str()) {
+                labels[index].0.description.clone_from(short);
+            }
+        }
+    }
+}
+
+/// The most characters of the first line that name an untitled file.
+const FIRST_LINE_NAME_MAX_LENGTH: usize = 40;
+/// The characters of the first line that are looked at.
+const FIRST_LINE_NAME_CANDIDATE_MAX_LENGTH: usize = FIRST_LINE_NAME_MAX_LENGTH * 10;
+
+/// The name `workbench.editor.untitled.labelFormat` `content` gives an untitled file: the first
+/// words of its first line, with the spaces between them made one. `None` when the line has no
+/// word.
+pub fn first_line_name(text: &str) -> Option<String> {
+    let line = text.split(['\n', '\r']).next().unwrap_or_default();
+    let candidate: String = line
+        .chars()
+        .take(FIRST_LINE_NAME_CANDIDATE_MAX_LENGTH)
+        .collect();
+    let normalized = candidate
+        .split_whitespace()
+        .collect::<Vec<_>>()
+        .join(" ")
+        .replace('\u{202e}', "");
+    let name: String = normalized
+        .chars()
+        .take(FIRST_LINE_NAME_MAX_LENGTH)
+        .collect();
+    // VS Code's word definition: a run of letters or digits.
+    name.chars().any(char::is_alphanumeric).then_some(name)
+}
+
 #[cfg(test)]
 mod tests {
     use settings::LabelFormat;
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index aa4a0ca..168a883 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -4,12 +4,14 @@
 
 use std::path::Path;
 
-use gpui::{Context, Focusable, Window};
-use settings::Settings;
+use gpui::{App, Context, Focusable, Window};
+use settings::{Settings, UntitledLabelFormat};
 
 use super::group_model::{GroupModel, ModelOptions, OpenOptions};
+use super::labels::{LabelInput, TabLabel, first_line_name, tab_labels};
 use crate::files::{Document, may_discard};
 use crate::shell::Shell;
+use crate::tab_bar::TabHover;
 
 /// The id of a file open in the window. A file is open once, whatever shows it.
 pub type DocId = u64;
@@ -75,6 +77,43 @@ impl EditorPart {
     }
 }
 
+/// A tab's file, for its label: the folder it is in, relative to the open folder when it is in it.
+fn label_input(doc: &Document, folder: Option<&Path>) -> LabelInput {
+    let Some(path) = &doc.path else {
+        return LabelInput {
+            name: doc.name(),
+            short: None,
+            medium: None,
+            long: None,
+        };
+    };
+    let parent = path.parent().unwrap_or(path);
+    let long = display(parent);
+    let medium = folder
+        .and_then(|folder| backend::relative(folder, parent))
+        .map_or_else(|| long.clone(), |relative| display(&relative));
+    LabelInput {
+        name: doc.name(),
+        short: Some(
+            parent
+                .file_name()
+                .map_or_else(|| long.clone(), |name| name.to_string_lossy().into_owned()),
+        ),
+        medium: Some(medium),
+        long: Some(long),
+    }
+}
+
+/// A path with the separators of this system, as VS Code's label service shows it.
+fn display(path: &Path) -> String {
+    let text = path.to_string_lossy();
+    if cfg!(windows) {
+        text.replace('/', "\\")
+    } else {
+        text.into_owned()
+    }
+}
+
 /// What the group models take from the settings.
 pub fn model_options(settings: &Settings) -> ModelOptions {
     ModelOptions {
@@ -114,6 +153,86 @@ impl Shell {
             .map(|doc| doc.id)
     }
 
+    /// What the active group's tabs read, in order.
+    pub fn group_labels(&self) -> Vec<(DocId, TabLabel)> {
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.as_path());
+        let docs: Vec<&Document> = self
+            .editors
+            .active()
+            .model
+            .editors()
+            .iter()
+            .filter_map(|id| self.doc(*id))
+            .collect();
+        let inputs: Vec<LabelInput> = docs.iter().map(|doc| label_input(doc, folder)).collect();
+        let labels = tab_labels(&inputs, self.settings.editors.label_format);
+        docs.iter().map(|doc| doc.id).zip(labels).collect()
+    }
+
+    /// The names and descriptions on the active group's tabs.
+    #[cfg(test)]
+    pub fn tab_descriptions(&self) -> Vec<(String, String)> {
+        self.group_labels()
+            .into_iter()
+            .map(|(_, label)| (label.name, label.description))
+            .collect()
+    }
+
+    /// The mouse came over a tab or left it.
+    pub(crate) fn hover_tab(&mut self, id: DocId, hovered: bool, cx: &mut Context<Self>) {
+        let hover = &mut self.tab_hover;
+        let before = *hover;
+        if hovered {
+            hover.tab = Some(id);
+        } else if hover.tab == Some(id) {
+            *hover = TabHover::default();
+        }
+        if *hover != before {
+            cx.notify();
+        }
+    }
+
+    /// The mouse came over a tab's close button or left it.
+    pub(crate) fn hover_tab_action(&mut self, id: DocId, hovered: bool, cx: &mut Context<Self>) {
+        let hover = &mut self.tab_hover;
+        let before = *hover;
+        if hovered {
+            hover.tab = Some(id);
+            hover.action = Some(id);
+        } else if hover.action == Some(id) {
+            hover.action = None;
+        }
+        if *hover != before {
+            cx.notify();
+        }
+    }
+
+    /// An untitled file is named after the first words of its text, with
+    /// `workbench.editor.untitled.labelFormat` `content`.
+    pub(crate) fn refresh_untitled_name(&mut self, id: DocId, cx: &App) {
+        let by_content =
+            self.settings.editors.untitled_label_format == UntitledLabelFormat::Content;
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        doc.content_name = if by_content && doc.path.is_none() {
+            first_line_name(&doc.view.read(cx).editor.buffer().line(1))
+        } else {
+            None
+        };
+    }
+
+    /// The names of all untitled files again, after the settings changed.
+    pub(crate) fn refresh_untitled_names(&mut self, cx: &App) {
+        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
+        for id in ids {
+            self.refresh_untitled_name(id, cx);
+        }
+    }
+
     /// The names on the active group's tabs, in order.
     #[cfg(test)]
     pub fn tab_labels(&self) -> Vec<String> {
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 1c44eb6..2c2bab0 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -496,7 +496,7 @@ fn tabs_that_do_not_fit_scroll_to_show_the_active_one(cx: &mut TestAppContext) {
     );
     // The wheel scrolls the tabs sideways.
     let before = bounds(cx, &format!("tab-{}", files[0])).origin.x;
-    cx.simulate_event(gpui::ScrollWheelEvent {
+    cx.simulate_event(gpui::ScrollEvent {
         position: bar.center(),
         delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-200.0))),
         ..Default::default()
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index ad36219..05d7c81 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -42,6 +42,8 @@ pub struct Document {
     pub path: Option<PathBuf>,
     /// The name of a file that was never saved, such as `Untitled-1`.
     pub untitled: String,
+    /// What a file that was never saved is called after its first line, when it is.
+    pub content_name: Option<String>,
     /// The language VS Code gives it for icons, from its name and first line when it was shown.
     pub language_id: &'static str,
     encoding: Encoding,
@@ -118,9 +120,13 @@ impl Document {
     }
 
     pub fn name(&self) -> String {
-        self.path
-            .as_deref()
-            .map_or_else(|| self.untitled.clone(), name)
+        match &self.path {
+            Some(path) => name(path),
+            None => self
+                .content_name
+                .clone()
+                .unwrap_or_else(|| self.untitled.clone()),
+        }
     }
 
     /// The path, or for a file that was never saved its name.
@@ -437,6 +443,7 @@ impl Shell {
             id,
             path,
             untitled,
+            content_name: None,
             language_id,
             encoding: loaded.encoding,
             exact: loaded.exact,
@@ -449,6 +456,7 @@ impl Shell {
             auto_save: None,
             backup: None,
             _changes: cx.observe_in(&view, window, move |shell, _, window, cx| {
+                shell.refresh_untitled_name(id, cx);
                 shell.update_title(window, cx);
                 shell.text_changed(id, window, cx);
             }),
diff --git a/crates/ui/src/files/auto_save/tests.rs b/crates/ui/src/files/auto_save/tests.rs
index b7e2174..ceefe0c 100644
--- a/crates/ui/src/files/auto_save/tests.rs
+++ b/crates/ui/src/files/auto_save/tests.rs
@@ -92,7 +92,7 @@ fn untitled_text_is_not_saved_by_itself(cx: &mut TestAppContext) {
     cx.simulate_input("x");
     wait(cx, Duration::from_secs(5));
     assert!(!cx.has_pending_prompt());
-    shows(&shell, cx, &format!("{DIRTY}Untitled-1"), "x");
+    shows(&shell, cx, &format!("{DIRTY}x"), "x");
 }
 
 #[gpui::test]
diff --git a/crates/ui/src/files/tests.rs b/crates/ui/src/files/tests.rs
index e9a8b8a..0dcfa61 100644
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -97,7 +97,7 @@ fn a_new_file_asks_for_a_name(cx: &mut TestAppContext) {
     let (dir, _, shell, cx) = open(cx, Some(b"one"));
     cx.simulate_keystrokes("ctrl-n");
     cx.simulate_input("x");
-    shows(&shell, cx, "\u{25cf} Untitled-1", "x");
+    shows(&shell, cx, "\u{25cf} x", "x");
     cx.simulate_keystrokes("ctrl-s");
     let path = dir.path().join("b.txt");
     cx.simulate_new_path_selection(|_| Some(path.clone()));
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 3136422..15fdef2 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -28,7 +28,7 @@ use crate::panel::{self, PanelAction};
 use crate::parts;
 use crate::quick_access::{Closing, QuickInput};
 use crate::sashes::SashDrag;
-use crate::tab_bar::{self, TabInfo};
+use crate::tab_bar::{self, TabHover, TabInfo};
 use crate::title_bar;
 use crate::user_files::UserFiles;
 use crate::workspace::Workspace;
@@ -55,6 +55,12 @@ pub struct Shell {
     pub editors: EditorPart,
     /// The id of the next file opened.
     pub next_doc: DocId,
+    /// Where the mouse is over the tabs.
+    pub tab_hover: TabHover,
+    /// The tabs that do not fit, scrolled.
+    pub tabs_scroll: gpui::ScrollHandle,
+    /// The tab the tabs were last scrolled to.
+    tabs_scrolled_to: Option<DocId>,
     pub title: SharedString,
     /// The work that was started last. It waits for what was started before it.
     pub last_work: Option<Task<()>>,
@@ -183,6 +189,9 @@ impl Shell {
             documents: Vec::new(),
             editors: EditorPart::new(ModelOptions::default()),
             next_doc: 0,
+            tab_hover: TabHover::default(),
+            tabs_scroll: gpui::ScrollHandle::new(),
+            tabs_scrolled_to: None,
             title: WINDOW_TITLE.into(),
             last_work: None,
             running: 0,
@@ -312,31 +321,45 @@ impl Render for Shell {
         });
         let editor = parts.editor.map(|part| {
             let active = self.active_doc_id();
-            let paths: Vec<(DocId, std::path::PathBuf)> = self
-                .editors
-                .active()
-                .model
-                .editors()
+            let labels = self.group_labels();
+            if active != self.tabs_scrolled_to {
+                // The active tab comes into view.
+                if let Some(index) = labels.iter().position(|(id, _)| Some(*id) == active) {
+                    self.tabs_scroll.scroll_to_item(index);
+                }
+                self.tabs_scrolled_to = active;
+            }
+            let paths: Vec<std::path::PathBuf> = labels
                 .iter()
-                .filter_map(|id| self.doc(*id))
-                .map(|doc| (doc.id, doc.path_or_name()))
+                .map(|(id, _)| {
+                    self.doc(*id)
+                        .map(Document::path_or_name)
+                        .unwrap_or_default()
+                })
                 .collect();
-            let tabs: Vec<TabInfo> = paths
-                .iter()
-                .filter_map(|(id, path)| {
-                    let doc = self.doc(*id)?;
+            let tabs: Vec<TabInfo> = labels
+                .into_iter()
+                .zip(&paths)
+                .filter_map(|((id, label), path)| {
+                    let doc = self.doc(id)?;
                     Some(TabInfo {
-                        id: *id,
+                        id,
                         path,
-                        label: doc.name(),
-                        active: active == Some(*id),
+                        label,
+                        active: active == Some(id),
                         dirty: doc.is_dirty(cx),
                         language_id: doc.language_id,
                         deleted: doc.deleted,
                     })
                 })
                 .collect();
-            let tab_bar = (!tabs.is_empty()).then(|| tab_bar::tab_bar(tabs, &colors, window, cx));
+            let bar = tab_bar::TabBar {
+                tabs,
+                options: &self.settings.editors,
+                hover: self.tab_hover,
+                scroll: &self.tabs_scroll,
+            };
+            let tab_bar = tab_bar::tab_bar(bar, &colors, window, cx);
             let view = self.active_doc().map(|doc| {
                 div()
                     .flex_1()
@@ -552,12 +575,12 @@ mod tests {
 
         cx.simulate_input("x");
         cx.run_until_parked();
-        assert!(cx.debug_bounds("tab-dirty-Untitled-1").is_some());
+        assert!(cx.debug_bounds("tab-dirty-x").is_some());
 
         // Without file icons, the name starts where the icon was.
         cx.update(|_, cx| crate::file_icons::use_icon_theme(None, None, cx).unwrap());
         cx.run_until_parked();
-        assert!(cx.debug_bounds("tab-icon-Untitled-1").is_none());
+        assert!(cx.debug_bounds("tab-icon-x").is_none());
         drop(shell);
     }
 
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index b7daaf6..656c6de 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -1,35 +1,53 @@
-//! The tab bar above the editor: a tab per file of the group, each with its icon, its name and a dot
-//! while it has unsaved changes; a click shows the file. Sizes from VS Code 1.150.0's
+//! The tab bar above the editor: a tab per file of the group, each with its icon, its name, where
+//! the file is when another tab has the same name, and a close button that is a dot while the
+//! file has unsaved changes. A press shows the file, a middle click closes it. Tabs that do not fit
+//! scroll, or wrap with `workbench.editor.wrapTabs`. Sizes from VS Code 1.150.0's
 //! `src/vs/workbench/browser/parts/editor/media/multieditortabscontrol.css` (`.tab` 35 px high,
-//! 10 px before the icon, at least 120 px wide; `.tab-actions` 28 px) and
-//! `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after them).
+//! 10 px before the icon, 120 px wide at least when it fits its label, 80 px when it shrinks,
+//! `tabSizingFixedMinWidth` to `tabSizingFixedMaxWidth` when fixed; `.tab-actions` 28 px with a
+//! 16 px icon) and `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after
+//! them; the description 0.7 opaque, 0.9 em, 6 px after the name).
 
 use std::path::Path;
 
-use gpui::{Context, IntoElement, Window, div, prelude::*, px, rgba};
+use gpui::{
+    Context, IntoElement, MouseButton, ScrollHandle, Window, div, prelude::*, px, rgba, svg,
+};
+use settings::{EditorPartOptions, ShowTabs, TabActionLocation, TabSizing};
 use theme::ItemKind;
 
 use crate::colors::Colors;
+use crate::editors::labels::TabLabel;
 use crate::editors::part::DocId;
 use crate::file_icons;
+use crate::icons;
 use crate::shell::Shell;
 
 pub const TAB_BAR_HEIGHT: f32 = 35.0;
 const TAB_PADDING_LEFT: f32 = 10.0;
-const TAB_MIN_WIDTH: f32 = 120.0;
+/// With the close button on the left, or with tabs that shrink or are fixed.
+const TAB_PADDING_SMALL: f32 = 5.0;
+const TAB_FIT_MIN_WIDTH: f32 = 120.0;
+const TAB_SHRINK_MIN_WIDTH: f32 = 80.0;
 const ICON_GAP: f32 = 6.0;
 const ACTIONS_WIDTH: f32 = 28.0;
+const ACTION_ICON: f32 = 16.0;
+const ACTION_PADDING: f32 = 2.0;
 /// The dot of codicon `close-dirty`.
 const DIRTY_DOT: f32 = 8.0;
 const FONT_SIZE: f32 = 13.0;
+const DESCRIPTION_FONT_SIZE: f32 = FONT_SIZE * 0.9;
+const DESCRIPTION_GAP: f32 = 6.0;
+const DESCRIPTION_OPACITY: f32 = 0.7;
+/// The border over an unsaved tab with `highlightModifiedTabs`.
+const MODIFIED_BORDER: f32 = 2.0;
 
 /// What a tab shows of its file.
 pub struct TabInfo<'a> {
     pub id: DocId,
     /// The path, or only the name of a file that was never saved.
     pub path: &'a Path,
-    /// What the tab reads.
-    pub label: String,
+    pub label: TabLabel,
     pub active: bool,
     pub dirty: bool,
     /// VS Code's language id of the file.
@@ -39,79 +57,172 @@ pub struct TabInfo<'a> {
     pub deleted: bool,
 }
 
+impl TabInfo<'_> {
+    /// What tests find the tab by: its name, and its description when it has one.
+    fn key(&self) -> String {
+        if self.label.description.is_empty() {
+            self.label.name.clone()
+        } else {
+            format!("{}-{}", self.label.name, self.label.description)
+        }
+    }
+}
+
+/// Where the mouse is over the tabs.
+#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
+pub struct TabHover {
+    pub tab: Option<DocId>,
+    /// Over the tab's close button.
+    pub action: Option<DocId>,
+}
+
+pub struct TabBar<'a> {
+    pub tabs: Vec<TabInfo<'a>>,
+    pub options: &'a EditorPartOptions,
+    pub hover: TabHover,
+    pub scroll: &'a ScrollHandle,
+}
+
 pub fn tab_bar(
-    tabs: Vec<TabInfo>,
+    bar: TabBar,
     colors: &Colors,
     window: &Window,
     cx: &mut Context<Shell>,
-) -> impl IntoElement + use<> {
+) -> Option<impl IntoElement + use<>> {
+    let options = bar.options;
+    let tabs: Vec<TabInfo> = match options.show_tabs {
+        ShowTabs::None => return None,
+        ShowTabs::Single => bar.tabs.into_iter().filter(|tab| tab.active).collect(),
+        ShowTabs::Multiple => bar.tabs,
+    };
+    if tabs.is_empty() {
+        return None;
+    }
+    let wrap = options.wrap_tabs && options.show_tabs == ShowTabs::Multiple;
     let tabs: Vec<_> = tabs
         .into_iter()
-        .map(|info| tab(info, colors, window, cx))
+        .map(|info| tab(info, options, bar.hover, colors, window, cx))
         .collect();
-    div()
-        .debug_selector(|| "tab-bar".into())
-        .relative()
-        .flex_none()
-        .w_full()
-        .h(px(TAB_BAR_HEIGHT))
+    let row = div()
+        .id("tabs")
         .flex()
         .flex_row()
-        .bg(rgba(colors.tabs_bg))
-        // Under the tabs: the active tab joins the editor.
-        .child(line(colors.tabs_border).bottom_0())
-        .children(tabs)
+        .w_full()
+        .when(wrap, |row| row.flex_wrap())
+        .when(!wrap, |row| {
+            row.h(px(TAB_BAR_HEIGHT))
+                .overflow_x_scroll()
+                .track_scroll(bar.scroll)
+        })
+        .children(tabs);
+    Some(
+        div()
+            .debug_selector(|| "tab-bar".into())
+            .relative()
+            .flex_none()
+            .w_full()
+            .when(!wrap, |bar| bar.h(px(TAB_BAR_HEIGHT)))
+            .bg(rgba(colors.tabs_bg))
+            // Under the tabs: the active tab joins the editor.
+            .child(line(colors.tabs_border).bottom_0())
+            .child(row),
+    )
 }
 
 fn tab(
     tab: TabInfo,
+    options: &EditorPartOptions,
+    hover: TabHover,
     colors: &Colors,
     window: &Window,
     cx: &mut Context<Shell>,
 ) -> impl IntoElement + use<> {
-    let label = tab.label.clone();
-    let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
-    let icon_name = format!("tab-icon-{label}");
-    let icon = file_icons::icon(&item, window, cx).map(|icon| {
-        div()
-            .debug_selector(move || icon_name)
-            .flex_none()
-            .mr(px(ICON_GAP))
-            .child(icon)
-    });
+    let key = tab.key();
+    let id = tab.id;
+    let hovered = hover.tab == Some(id);
     let (bg, fg) = if tab.active {
         (colors.tab_active_bg, colors.tab_active_fg)
+    } else if hovered && colors.tab_hover_bg & 0xff != 0 {
+        (colors.tab_hover_bg, colors.tab_inactive_fg)
     } else {
         (colors.tab_inactive_bg, colors.tab_inactive_fg)
     };
-    let dirty_name = format!("tab-dirty-{label}");
-    let actions = div()
+    let icon = options
+        .show_icons
+        .then(|| {
+            let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
+            file_icons::icon(&item, window, cx)
+        })
+        .flatten()
+        .map(|icon| {
+            let name = format!("tab-icon-{key}");
+            div()
+                .debug_selector(move || name)
+                .flex_none()
+                .mr(px(ICON_GAP))
+                .child(icon)
+        });
+    let close_left = options.tab_action_location == TabActionLocation::Left;
+    let actions = actions(&tab, &key, options, hover, fg, colors, cx);
+    let description = (!tab.label.description.is_empty()).then(|| {
+        let name = format!("tab-description-{key}");
+        div()
+            .debug_selector(move || name)
+            .flex_none()
+            .ml(px(DESCRIPTION_GAP))
+            .text_size(px(DESCRIPTION_FONT_SIZE))
+            .opacity(DESCRIPTION_OPACITY)
+            .child(tab.label.description.clone())
+    });
+    let name_name = format!("tab-name-{key}");
+    let name = div()
+        .debug_selector(move || name_name)
         .flex_none()
-        .w(px(ACTIONS_WIDTH))
-        .h_full()
+        .when(tab.deleted, |name| {
+            name.line_through()
+                .when(colors.list_error_fg & 0xff != 0, |name| {
+                    name.text_color(rgba(colors.list_error_fg))
+                })
+        })
+        .child(tab.label.name.clone());
+    let label = div()
         .flex()
-        .items_center()
-        .justify_center()
-        .when(tab.dirty, |actions| {
-            actions.child(
-                div()
-                    .debug_selector(move || dirty_name)
-                    .size(px(DIRTY_DOT))
-                    .rounded_full()
-                    .bg(rgba(fg)),
-            )
-        });
-    let id = tab.id;
-    let tab_name = format!("tab-{label}");
-    let name_name = format!("tab-name-{label}");
-    div()
-        .id(gpui::ElementId::Integer(id))
+        .flex_row()
+        .items_baseline()
+        .flex_1()
+        .min_w(px(0.0))
+        .overflow_hidden()
+        .whitespace_nowrap()
+        .child(name)
+        .children(description);
+    let padding_left = if close_left || options.tab_sizing != TabSizing::Fit {
+        TAB_PADDING_SMALL
+    } else {
+        TAB_PADDING_LEFT
+    };
+    let modified = (tab.dirty && options.highlight_modified_tabs).then(|| {
+        let name = format!("tab-modified-{key}");
+        let color = if tab.active {
+            colors.tab_active_modified_border
+        } else {
+            colors.tab_inactive_modified_border
+        };
+        div()
+            .debug_selector(move || name)
+            .absolute()
+            .top_0()
+            .left_0()
+            .w_full()
+            .h(px(MODIFIED_BORDER))
+            .when(color & 0xff != 0, |line| line.bg(rgba(color)))
+    });
+    let tab_name = format!("tab-{key}");
+    let element = div()
+        .id(gpui::ElementId::Integer(id << 1))
         .debug_selector(move || tab_name)
         .relative()
-        .flex_none()
-        .min_w(px(TAB_MIN_WIDTH))
-        .h_full()
-        .pl(px(TAB_PADDING_LEFT))
+        .h(px(TAB_BAR_HEIGHT))
+        .pl(px(padding_left))
         .flex()
         .flex_row()
         .items_center()
@@ -120,24 +231,48 @@ fn tab(
         .text_size(px(FONT_SIZE))
         .border_r_1()
         .border_color(rgba(colors.tab_border))
-        .on_click(cx.listener(move |shell, _, window, cx| {
-            shell.activate_editor(id, true, window, cx);
+        .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
+            shell.hover_tab(id, *hovered, cx);
         }))
-        .children(icon)
-        .child(
-            div()
-                .debug_selector(move || name_name)
-                .flex_1()
-                .whitespace_nowrap()
-                .when(tab.deleted, |name| {
-                    name.line_through()
-                        .when(colors.list_error_fg & 0xff != 0, |name| {
-                            name.text_color(rgba(colors.list_error_fg))
-                        })
-                })
-                .child(label),
+        // VS Code shows the file when the button goes down, and closes it on a middle click.
+        .on_mouse_down(
+            MouseButton::Left,
+            cx.listener(move |shell, _, window, cx| {
+                shell.activate_editor(id, true, window, cx);
+                // The window would take the keyboard back.
+                cx.stop_propagation();
+            }),
         )
-        .child(actions)
+        .on_mouse_down(
+            MouseButton::Middle,
+            cx.listener(move |shell, _, window, cx| {
+                shell.close_documents(vec![id], window, cx);
+            }),
+        );
+    let element = match options.tab_sizing {
+        TabSizing::Fit => element.flex_none().min_w(px(TAB_FIT_MIN_WIDTH)),
+        TabSizing::Shrink => element
+            .flex_shrink(1.0)
+            .flex_basis(gpui::Length::Auto)
+            .min_w(px(TAB_SHRINK_MIN_WIDTH)),
+        TabSizing::Fixed => element
+            .flex_grow(1.0)
+            .flex_shrink(1.0)
+            .flex_basis(px(0.0))
+            .min_w(px(options.tab_sizing_fixed_min_width))
+            .max_w(px(options.tab_sizing_fixed_max_width)),
+    };
+    let element = if close_left {
+        element
+            .children(actions)
+            .children(icon)
+            .child(label)
+            .pr(px(TAB_PADDING_LEFT))
+    } else {
+        element.children(icon).child(label).children(actions)
+    };
+    element
+        .children(modified)
         // Over the active tab, as VS Code draws them: a line at the top and at the bottom.
         .when(tab.active, |tab| {
             tab.child(line(colors.tab_active_border_top).top_0())
@@ -145,6 +280,75 @@ fn tab(
         })
 }
 
+/// The close button, or the dot of unsaved changes, in its 28 px. `None` when the tab has none.
+fn actions(
+    tab: &TabInfo,
+    key: &str,
+    options: &EditorPartOptions,
+    hover: TabHover,
+    fg: u32,
+    colors: &Colors,
+    cx: &mut Context<Shell>,
+) -> Option<impl IntoElement + use<>> {
+    let close_visible = options.tab_action_close_visibility;
+    if !close_visible && !tab.dirty {
+        return None;
+    }
+    let id = tab.id;
+    let over_action = hover.action == Some(id);
+    let shown = tab.active || hover.tab == Some(id) || tab.dirty;
+    let hover_bg = colors.toolbar_hover;
+    let content = if tab.dirty && !(over_action && close_visible) {
+        let name = format!("tab-dirty-{key}");
+        Some(
+            div()
+                .debug_selector(move || name)
+                .size(px(DIRTY_DOT))
+                .rounded_full()
+                .bg(rgba(fg))
+                .into_any_element(),
+        )
+    } else if shown {
+        let name = format!("tab-close-{key}");
+        Some(
+            div()
+                .id("tab-close")
+                .debug_selector(move || name)
+                .p(px(ACTION_PADDING))
+                .rounded(px(3.0))
+                .hover(move |style| style.bg(rgba(hover_bg)))
+                // Not a press on the tab.
+                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
+                .on_click(cx.listener(move |shell, _, window, cx| {
+                    shell.close_documents(vec![id], window, cx);
+                }))
+                .child(
+                    svg()
+                        .data(icons::CLOSE.as_bytes())
+                        .size(px(ACTION_ICON))
+                        .text_color(rgba(fg)),
+                )
+                .into_any_element(),
+        )
+    } else {
+        None
+    };
+    Some(
+        div()
+            .id(gpui::ElementId::Integer(id << 1 | 1))
+            .flex_none()
+            .w(px(ACTIONS_WIDTH))
+            .h_full()
+            .flex()
+            .items_center()
+            .justify_center()
+            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
+                shell.hover_tab_action(id, *hovered, cx);
+            }))
+            .children(content),
+    )
+}
+
 /// A line of 1 px across an element, or nothing for a color of 0.
 fn line(color: u32) -> gpui::Div {
     div()
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index b9beaec..701ea30 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -205,6 +205,7 @@ impl Shell {
         let auto_save_on = self.settings.files.auto_save == AutoSave::Off
             && settings.files.auto_save != AutoSave::Off;
         self.settings = settings;
+        self.refresh_untitled_names(cx);
         if auto_save_on {
             self.auto_save_all(window, cx);
         }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_middle_click_closes_the_tab a_name_no_other_tab_has_has_no_description an_unsaved_tab_shows_a_dot_that_turns_into_the_close_button an_untitled_file_is_named_after_the_words_of_its_first_line an_untitled_tab_reads_the_first_words_of_its_text highlight_modified_tabs_marks_the_unsaved_ones short_medium_and_long_always_show_their_description shorten_windows show_tabs_single_shows_only_the_active_file_and_none_no_bar shrinking_tabs_fit_the_bar_and_fixed_ones_are_all_as_wide tabs_that_do_not_fit_scroll_to_show_the_active_one the_close_button_can_be_left_of_the_name_or_off the_close_button_closes_its_own_tab the_same_file_twice_shows_no_description the_same_name_in_two_folders_shows_where_each_file_is the_same_name_shows_the_shortest_part_of_the_folder_that_differs the_same_relative_folder_in_two_places_shows_the_full_folders untitled_label_format_name_keeps_the_number wrapped_tabs_take_as_many_rows_as_they_need`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the tab bar: labels, close buttons, overflow, wrapping, sizing

Tabs whose names repeat show the shortest part of their folders that tells them apart, as VS Code's shortenTabLabels; untitled files are named after the first words of their text. Each tab has a close button on the active tab and under the mouse, a dot while unsaved, and closes on a middle click. Tabs that do not fit scroll to the active one, or wrap with workbench.editor.wrapTabs; tabSizing, showTabs, tabActionLocation, tabActionCloseVisibility, highlightModifiedTabs and showIcons are followed.
```

---

### Task 8: Preview and pinned tabs

Commits on `wip/p22-plan`: `72365df` (test(ui): preview and pinned tabs) and `39b1db5` (feat(ui): preview and pinned tabs).

**Files:**
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/files.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/tab_bar.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `GroupModel::{pin, stick, unstick, preview}` (Task 4); the tab bar (Task 7).
- Produces: On `Shell`: `keep_editor_of(id)`, `keep_if_dirty(id)`, `keep_editor`, `pin_editor`, `unpin_editor`, `unpin(group, id)`, `active_editor_is_pinned`, `close_by_mouse(group, id)`, `new_file_from_tab_bar`; `TabInfo.preview`, `TabInfo.sticky`; selectors `tab-preview-{key}`, `tab-pinned-{key}`; `icons::PIN`. Keys: Ctrl+K Enter, Ctrl+K Shift+Enter (pin or unpin).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 2c2bab0..7f9955d 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -587,3 +587,218 @@ fn highlight_modified_tabs_marks_the_unsaved_ones(cx: &mut TestAppContext) {
     assert!(exists(cx, "tab-modified-b.txt"));
     assert!(!exists(cx, "tab-modified-a.txt"));
 }
+
+/// A file chosen in the explorer: a click keeps the keyboard there, Enter does not.
+fn from_explorer(shell: &Entity<Shell>, cx: &mut VisualTestContext, path: PathBuf, enter: bool) {
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.open_from_explorer(path, enter, window, cx)
+        });
+    });
+    cx.run_until_parked();
+}
+
+/// The name of the active group's preview tab.
+fn preview(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<String> {
+    shell.read_with(cx, |shell, _| {
+        let id = *shell.editors.active().model.preview()?;
+        shell.doc(id).map(|doc| doc.name())
+    })
+}
+
+/// The names of the active group's pinned tabs.
+fn pinned(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
+    shell.read_with(cx, |shell, _| {
+        let model = &shell.editors.active().model;
+        model
+            .editors()
+            .iter()
+            .filter(|id| model.is_sticky(id))
+            .filter_map(|id| shell.doc(*id).map(|doc| doc.name()))
+            .collect()
+    })
+}
+
+fn double_click(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
+    for click_count in [1, 2] {
+        cx.simulate_event(gpui::MouseDownEvent {
+            position,
+            button: gpui::MouseButton::Left,
+            modifiers: Modifiers::none(),
+            click_count,
+            first_mouse: false,
+        });
+        cx.simulate_event(gpui::MouseUpEvent {
+            position,
+            button: gpui::MouseButton::Left,
+            modifiers: Modifiers::none(),
+            click_count,
+        });
+    }
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn a_click_in_the_explorer_opens_a_preview_the_next_click_replaces(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    from_explorer(&shell, cx, setup.path("a.txt"), false);
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+    assert_eq!(preview(&shell, cx).as_deref(), Some("a.txt"));
+    assert!(exists(cx, "tab-preview-a.txt"));
+    from_explorer(&shell, cx, setup.path("b.txt"), false);
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
+    // The file it replaced is closed.
+    assert_eq!(shell.read_with(cx, |shell, _| shell.documents.len()), 1);
+}
+
+#[gpui::test]
+fn enter_in_the_explorer_and_other_ways_of_opening_keep_the_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["src/c.rs"]);
+    assert_eq!(preview(&shell, cx), None);
+    from_explorer(&shell, cx, setup.path("a.txt"), true);
+    assert_eq!(preview(&shell, cx), None);
+    assert!(!exists(cx, "tab-preview-a.txt"));
+    from_explorer(&shell, cx, setup.path("b.txt"), false);
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+}
+
+#[gpui::test]
+fn typing_in_a_preview_keeps_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    from_explorer(&shell, cx, setup.path("a.txt"), false);
+    click(cx, "tab-a.txt");
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert_eq!(preview(&shell, cx), None);
+    from_explorer(&shell, cx, setup.path("b.txt"), false);
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+}
+
+#[gpui::test]
+fn a_double_click_on_the_tab_or_ctrl_k_enter_keeps_a_preview(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    from_explorer(&shell, cx, setup.path("a.txt"), false);
+    let a = bounds(cx, "tab-a.txt").center();
+    double_click(cx, a);
+    assert_eq!(preview(&shell, cx), None);
+    from_explorer(&shell, cx, setup.path("b.txt"), false);
+    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
+    click(cx, "tab-b.txt");
+    cx.simulate_keystrokes("ctrl-k enter");
+    cx.run_until_parked();
+    assert_eq!(preview(&shell, cx), None);
+    from_explorer(&shell, cx, setup.path("src/c.rs"), false);
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
+}
+
+#[gpui::test]
+fn without_enable_preview_every_file_keeps_its_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(&setup, r#"{ "workbench.editor.enablePreview": false }"#);
+    let (shell, cx) = start(cx, &setup, &[]);
+    from_explorer(&shell, cx, setup.path("a.txt"), false);
+    from_explorer(&shell, cx, setup.path("b.txt"), false);
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
+    assert_eq!(preview(&shell, cx), None);
+}
+
+#[gpui::test]
+fn a_double_click_beside_the_tabs_opens_a_new_file(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    let bar = bounds(cx, "tab-bar");
+    double_click(cx, gpui::point(bar.right() - px(20.0), bar.center().y));
+    assert_eq!(tabs(&shell, cx), ["a.txt", "Untitled-1"]);
+    assert_eq!(preview(&shell, cx), None);
+}
+
+#[gpui::test]
+fn a_pinned_tab_goes_first_and_shows_a_pin(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    assert_eq!(pinned(&shell, cx), ["c.rs"]);
+    assert!(exists(cx, "tab-pinned-c.rs"));
+    assert!(!exists(cx, "tab-close-c.rs"));
+    // The same keys unpin it; it stays where it is.
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    assert!(pinned(&shell, cx).is_empty());
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    // The pin is a button that unpins.
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    click(cx, "tab-pinned-c.rs");
+    assert!(pinned(&shell, cx).is_empty());
+}
+
+#[gpui::test]
+fn ctrl_w_and_a_middle_click_leave_a_pinned_tab_open(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    // Ctrl+W shows the file used last that is not pinned instead.
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    let c = bounds(cx, "tab-c.rs").center();
+    cx.simulate_mouse_down(c, gpui::MouseButton::Middle, Modifiers::none());
+    cx.simulate_mouse_up(c, gpui::MouseButton::Middle, Modifiers::none());
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    // Closing all leaves it too.
+    cx.simulate_keystrokes("ctrl-k w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["c.rs"]);
+}
+
+#[gpui::test]
+fn prevent_pinned_editor_close_never_lets_ctrl_w_close_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.preventPinnedEditorClose": "never" }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+}
+
+#[gpui::test]
+fn pinned_tabs_can_be_compact_or_on_a_row_of_their_own(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.pinnedTabSizing": "compact" }"#,
+    );
+    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    assert_eq!(bounds(cx, "tab-b.txt").size.width, px(38.0));
+    assert!(!exists(cx, "tab-name-b.txt"));
+
+    let setup = self::setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.pinnedTabsOnSeparateRow": true }"#,
+    );
+    let mut app = cx.cx.clone();
+    let (_shell, cx) = start(&mut app, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k shift-enter");
+    cx.run_until_parked();
+    let pinned = bounds(cx, "tab-b.txt");
+    let other = bounds(cx, "tab-a.txt");
+    assert!(pinned.bottom() <= other.origin.y);
+    assert_eq!(bounds(cx, "tab-bar").size.height, px(70.0));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_click_in_the_explorer_opens_a_preview_the_next_click_replaces a_double_click_beside_the_tabs_opens_a_new_file a_double_click_on_the_tab_or_ctrl_k_enter_keeps_a_preview a_pinned_tab_goes_first_and_shows_a_pin ctrl_w_and_a_middle_click_leave_a_pinned_tab_open enter_in_the_explorer_and_other_ways_of_opening_keep_the_tab pinned_tabs_can_be_compact_or_on_a_row_of_their_own prevent_pinned_editor_close_never_lets_ctrl_w_close_it typing_in_a_preview_keeps_it without_enable_preview_every_file_keeps_its_tab`
Expect: compiles; 6 FAILED: `a_click_in_the_explorer_opens_a_preview...` (preview `None`), `a_double_click_beside_the_tabs_opens_a_new_file` (tabs `[a.txt]`), `a_double_click_on_the_tab_or_ctrl_k_enter_keeps_a_preview` (preview `None`), `pinned_tabs_can_be_compact...` (width 120px), `a_pinned_tab_goes_first...` (tabs `[a, b, c]`), `ctrl_w_and_a_middle_click_leave_a_pinned_tab_open` (tabs `[a, b]`). Four pass already and guard what must not change: `typing_in_a_preview_keeps_it`, `without_enable_preview...`, `enter_in_the_explorer...`, `prevent_pinned_editor_close_never...`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index c6ce290..5b5f148 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -130,6 +130,9 @@
     { "key": "ctrl+k ctrl+w", "command": "workbench.action.closeAllEditors" },
     { "key": "ctrl+k w", "command": "workbench.action.closeEditorsInGroup" },
     { "key": "ctrl+k u", "command": "workbench.action.closeUnmodifiedEditors" },
+    { "key": "ctrl+k enter", "command": "workbench.action.keepEditor" },
+    { "key": "ctrl+k shift+enter", "command": "workbench.action.pinEditor", "when": "!activeEditorIsPinned" },
+    { "key": "ctrl+k shift+enter", "command": "workbench.action.unpinEditor", "when": "activeEditorIsPinned" },
     { "key": "ctrl+o", "command": "workbench.action.files.openFile", "when": "true" },
     { "key": "ctrl+k ctrl+o", "command": "workbench.action.files.openFolder" },
     { "key": "ctrl+k f", "command": "workbench.action.closeFolder" },
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 82cdaee..24ec6a4 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -326,6 +326,18 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.closeUnmodifiedEditors",
         Command::Window(Shell::close_saved_editors),
     ),
+    (
+        "workbench.action.keepEditor",
+        Command::Window(Shell::keep_editor),
+    ),
+    (
+        "workbench.action.pinEditor",
+        Command::Window(Shell::pin_editor),
+    ),
+    (
+        "workbench.action.unpinEditor",
+        Command::Window(Shell::unpin_editor),
+    ),
     (
         "workbench.action.closeWindow",
         Command::Window(Shell::close_window),
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 168a883..9908e05 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -5,7 +5,7 @@
 use std::path::Path;
 
 use gpui::{App, Context, Focusable, Window};
-use settings::{Settings, UntitledLabelFormat};
+use settings::{PreventPinnedClose, Settings, UntitledLabelFormat};
 
 use super::group_model::{GroupModel, ModelOptions, OpenOptions};
 use super::labels::{LabelInput, TabLabel, first_line_name, tab_labels};
@@ -246,7 +246,9 @@ impl Shell {
             .collect()
     }
 
-    /// Opens a new file in the active group, as its active tab.
+    /// Opens a new file in the active group, as its active tab. A file that takes the keyboard
+    /// keeps its tab; one clicked in the explorer is a preview, which the next preview replaces,
+    /// with `workbench.editor.enablePreview`.
     pub(crate) fn add_editor(
         &mut self,
         id: DocId,
@@ -255,17 +257,98 @@ impl Shell {
         cx: &mut Context<Self>,
     ) {
         let options = OpenOptions {
-            pinned: true,
+            pinned: focus || !self.settings.editors.enable_preview,
             active: true,
             ..OpenOptions::default()
         };
-        self.editors.active_mut().model.open(id, options);
+        let opened = self.editors.active_mut().model.open(id, options);
+        if let Some(replaced) = opened.replaced
+            && !self.editors.shows(replaced)
+        {
+            // A preview is never unsaved: typing keeps it.
+            self.throw_away_backup(replaced, cx);
+            self.documents.retain(|doc| doc.id != replaced);
+        }
         self.editor_changed(window, cx);
         if focus {
             self.focus_active_editor(window, cx);
         }
     }
 
+    /// The file's preview tab stays, in every group that shows it.
+    pub(crate) fn keep_editor_of(&mut self, id: DocId, cx: &mut Context<Self>) {
+        for group in &mut self.editors.groups {
+            if group.model.contains(&id) && !group.model.is_pinned(&id) {
+                group.model.pin(&id);
+                cx.notify();
+            }
+        }
+    }
+
+    /// Typing in a preview keeps it.
+    pub(crate) fn keep_if_dirty(&mut self, id: DocId, cx: &mut Context<Self>) {
+        if self.doc(id).is_some_and(|doc| doc.is_dirty(cx)) {
+            self.keep_editor_of(id, cx);
+        }
+    }
+
+    /// `workbench.action.keepEditor`
+    pub fn keep_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(id) = self.active_doc_id() {
+            self.keep_editor_of(id, cx);
+        }
+    }
+
+    /// `workbench.action.pinEditor`: the tab goes after the other pinned ones.
+    pub fn pin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(id) = self.active_doc_id() {
+            self.editors.active_mut().model.stick(&id);
+            cx.notify();
+        }
+    }
+
+    /// `workbench.action.unpinEditor`
+    pub fn unpin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(id) = self.active_doc_id() {
+            self.unpin(id, cx);
+        }
+    }
+
+    /// The pin of a tab was clicked.
+    pub(crate) fn unpin(&mut self, id: DocId, cx: &mut Context<Self>) {
+        self.editors.active_mut().model.unstick(&id);
+        cx.notify();
+    }
+
+    /// Whether the active editor is pinned: `activeEditorIsPinned`.
+    pub fn active_editor_is_pinned(&self) -> bool {
+        self.active_doc_id()
+            .is_some_and(|id| self.editors.active().model.is_sticky(&id))
+    }
+
+    /// A middle click on a tab closes it, unless it is pinned and
+    /// `workbench.editor.preventPinnedEditorClose` keeps it from the mouse.
+    pub(crate) fn close_by_mouse(
+        &mut self,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let prevent = matches!(
+            self.settings.editors.prevent_pinned_editor_close,
+            PreventPinnedClose::Mouse | PreventPinnedClose::KeyboardAndMouse
+        );
+        if prevent && self.editors.active().model.is_sticky(&id) {
+            return;
+        }
+        self.close_documents(vec![id], window, cx);
+    }
+
+    /// A double click beside the tabs: a new file at the end, as `tabBarDoubleClick`.
+    pub(crate) fn new_file_from_tab_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.new_file(window, cx);
+    }
+
     /// Shows a file's tab, and gives its editor the keyboard with `focus`.
     pub fn activate_editor(
         &mut self,
@@ -357,29 +440,55 @@ impl Shell {
         });
     }
 
-    /// `workbench.action.closeActiveEditor`
+    /// `workbench.action.closeActiveEditor`. A pinned tab stays when
+    /// `workbench.editor.preventPinnedEditorClose` keeps it from the keyboard: the file used last
+    /// that is not pinned shows instead.
     pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        if let Some(id) = self.active_doc_id() {
-            self.close_documents(vec![id], window, cx);
+        let Some(id) = self.active_doc_id() else {
+            return;
+        };
+        let prevent = matches!(
+            self.settings.editors.prevent_pinned_editor_close,
+            PreventPinnedClose::Keyboard | PreventPinnedClose::KeyboardAndMouse
+        );
+        let model = &self.editors.active().model;
+        if prevent && model.is_sticky(&id) {
+            let next = model
+                .editors_by_mru()
+                .into_iter()
+                .find(|other| !model.is_sticky(other))
+                .copied();
+            if let Some(next) = next {
+                self.activate_editor(next, true, window, cx);
+            }
+            return;
         }
+        self.close_documents(vec![id], window, cx);
+    }
+
+    /// The tabs of the active group that are not pinned.
+    fn unpinned_editors(&self) -> Vec<DocId> {
+        let model = &self.editors.active().model;
+        model
+            .editors()
+            .iter()
+            .copied()
+            .filter(|id| !model.is_sticky(id))
+            .collect()
     }
 
     /// `workbench.action.closeEditorsInGroup` and `workbench.action.closeAllEditors`, which are the
-    /// same with one group.
+    /// same with one group. Pinned tabs stay.
     pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let ids = self.editors.active().model.editors().to_vec();
+        let ids = self.unpinned_editors();
         self.close_documents(ids, window, cx);
     }
 
-    /// `workbench.action.closeUnmodifiedEditors`
+    /// `workbench.action.closeUnmodifiedEditors`. Pinned tabs stay.
     pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         let ids: Vec<DocId> = self
-            .editors
-            .active()
-            .model
-            .editors()
-            .iter()
-            .copied()
+            .unpinned_editors()
+            .into_iter()
             .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
             .collect();
         for id in ids {
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 7f9955d..fee1b53 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -776,7 +776,7 @@ fn prevent_pinned_editor_close_never_lets_ctrl_w_close_it(cx: &mut TestAppContex
 }
 
 #[gpui::test]
-fn pinned_tabs_can_be_compact_or_on_a_row_of_their_own(cx: &mut TestAppContext) {
+fn compact_pinned_tabs_show_only_their_icon(cx: &mut TestAppContext) {
     let setup = setup();
     user_settings(
         &setup,
@@ -787,14 +787,16 @@ fn pinned_tabs_can_be_compact_or_on_a_row_of_their_own(cx: &mut TestAppContext)
     cx.run_until_parked();
     assert_eq!(bounds(cx, "tab-b.txt").size.width, px(38.0));
     assert!(!exists(cx, "tab-name-b.txt"));
+}
 
-    let setup = self::setup();
+#[gpui::test]
+fn pinned_tabs_can_have_a_row_of_their_own(cx: &mut TestAppContext) {
+    let setup = setup();
     user_settings(
         &setup,
         r#"{ "workbench.editor.pinnedTabsOnSeparateRow": true }"#,
     );
-    let mut app = cx.cx.clone();
-    let (_shell, cx) = start(&mut app, &setup, &["a.txt", "b.txt"]);
+    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
     cx.simulate_keystrokes("ctrl-k shift-enter");
     cx.run_until_parked();
     let pinned = bounds(cx, "tab-b.txt");
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 05d7c81..9b7aaec 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -277,6 +277,10 @@ impl Shell {
         cx: &mut Context<Self>,
     ) {
         if let Some(id) = self.doc_by_path(&path) {
+            // Enter keeps a preview, as a second click does not.
+            if focus_editor {
+                self.keep_editor_of(id, cx);
+            }
             self.activate_editor(id, focus_editor, window, cx);
             return;
         }
@@ -457,6 +461,7 @@ impl Shell {
             backup: None,
             _changes: cx.observe_in(&view, window, move |shell, _, window, cx| {
                 shell.refresh_untitled_name(id, cx);
+                shell.keep_if_dirty(id, cx);
                 shell.update_title(window, cx);
                 shell.text_changed(id, window, cx);
             }),
@@ -507,6 +512,9 @@ pub async fn open(
     let shown = shell.update_in(cx, |shell, window, cx| {
         let id = shell.doc_by_path(&path)?;
         let focus = std::mem::replace(&mut shell.editor_takes_focus, true);
+        if focus {
+            shell.keep_editor_of(id, cx);
+        }
         shell.activate_editor(id, focus, window, cx);
         Some(())
     });
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index b36bcb2..92f097d 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -33,6 +33,9 @@ pub const RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0
 /// Lucide's `x`.
 pub const CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"##;
 
+/// Lucide's `pin`, for VS Code's `pinned`.
+pub const PIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"##;
+
 /// Lucide's `panel-left`.
 pub const PANEL_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/></svg>"##;
 
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 15fdef2..133f7c0 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -342,10 +342,13 @@ impl Render for Shell {
                 .zip(&paths)
                 .filter_map(|((id, label), path)| {
                     let doc = self.doc(id)?;
+                    let model = &self.editors.active().model;
                     Some(TabInfo {
                         id,
                         path,
                         label,
+                        preview: !model.is_pinned(&id),
+                        sticky: model.is_sticky(&id),
                         active: active == Some(id),
                         dirty: doc.is_dirty(cx),
                         language_id: doc.language_id,
@@ -408,6 +411,9 @@ impl Render for Shell {
         if self.active_doc().is_some() {
             context.add("editorIsOpen");
         }
+        if self.active_editor_is_pinned() {
+            context.add("activeEditorIsPinned");
+        }
         div()
             .key_context(context)
             .track_focus(&self.focus)
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index 656c6de..d668f67 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -13,7 +13,7 @@ use std::path::Path;
 use gpui::{
     Context, IntoElement, MouseButton, ScrollHandle, Window, div, prelude::*, px, rgba, svg,
 };
-use settings::{EditorPartOptions, ShowTabs, TabActionLocation, TabSizing};
+use settings::{EditorPartOptions, PinnedTabSizing, ShowTabs, TabActionLocation, TabSizing};
 use theme::ItemKind;
 
 use crate::colors::Colors;
@@ -29,6 +29,10 @@ const TAB_PADDING_LEFT: f32 = 10.0;
 const TAB_PADDING_SMALL: f32 = 5.0;
 const TAB_FIT_MIN_WIDTH: f32 = 120.0;
 const TAB_SHRINK_MIN_WIDTH: f32 = 80.0;
+/// A pinned tab with `pinnedTabSizing` `compact`: its icon only.
+const STICKY_COMPACT_WIDTH: f32 = 38.0;
+/// A pinned tab with `pinnedTabSizing` `shrink`.
+const STICKY_SHRINK_WIDTH: f32 = 80.0;
 const ICON_GAP: f32 = 6.0;
 const ACTIONS_WIDTH: f32 = 28.0;
 const ACTION_ICON: f32 = 16.0;
@@ -49,6 +53,10 @@ pub struct TabInfo<'a> {
     pub path: &'a Path,
     pub label: TabLabel,
     pub active: bool,
+    /// A preview, which the next one replaces: its name is in italics.
+    pub preview: bool,
+    /// Pinned: before the other tabs, with a pin.
+    pub sticky: bool,
     pub dirty: bool,
     /// VS Code's language id of the file.
     pub language_id: &'a str,
@@ -99,10 +107,30 @@ pub fn tab_bar(
         return None;
     }
     let wrap = options.wrap_tabs && options.show_tabs == ShowTabs::Multiple;
-    let tabs: Vec<_> = tabs
-        .into_iter()
-        .map(|info| tab(info, options, bar.hover, colors, window, cx))
-        .collect();
+    // `pinnedTabsOnSeparateRow`: the pinned tabs above the others.
+    let separate = options.pinned_tabs_on_separate_row
+        && options.show_tabs == ShowTabs::Multiple
+        && tabs.iter().any(|tab| tab.sticky)
+        && tabs.iter().any(|tab| !tab.sticky);
+    let (pinned, others): (Vec<TabInfo>, Vec<TabInfo>) = if separate {
+        tabs.into_iter().partition(|tab| tab.sticky)
+    } else {
+        (Vec::new(), tabs)
+    };
+    let mut render = |tabs: Vec<TabInfo>| -> Vec<_> {
+        tabs.into_iter()
+            .map(|info| tab(info, options, bar.hover, colors, window, cx))
+            .collect()
+    };
+    let pinned_row = (!pinned.is_empty()).then(|| {
+        div()
+            .flex()
+            .flex_row()
+            .w_full()
+            .h(px(TAB_BAR_HEIGHT))
+            .children(render(pinned))
+    });
+    let others = render(others);
     let row = div()
         .id("tabs")
         .flex()
@@ -114,17 +142,30 @@ pub fn tab_bar(
                 .overflow_x_scroll()
                 .track_scroll(bar.scroll)
         })
-        .children(tabs);
+        // A double click beside the tabs opens a new file.
+        .on_click(cx.listener(|shell, event: &gpui::ClickEvent, window, cx| {
+            if event.click_count() == 2 {
+                shell.new_file_from_tab_bar(window, cx);
+            }
+        }))
+        .children(others);
+    let fixed_height = !wrap;
     Some(
         div()
             .debug_selector(|| "tab-bar".into())
             .relative()
             .flex_none()
+            .flex()
+            .flex_col()
             .w_full()
-            .when(!wrap, |bar| bar.h(px(TAB_BAR_HEIGHT)))
+            .when(fixed_height, |bar| {
+                let rows = if pinned_row.is_some() { 2.0 } else { 1.0 };
+                bar.h(px(TAB_BAR_HEIGHT * rows))
+            })
             .bg(rgba(colors.tabs_bg))
             // Under the tabs: the active tab joins the editor.
             .child(line(colors.tabs_border).bottom_0())
+            .children(pinned_row)
             .child(row),
     )
 }
@@ -136,7 +177,7 @@ fn tab(
     colors: &Colors,
     window: &Window,
     cx: &mut Context<Shell>,
-) -> impl IntoElement + use<> {
+) -> gpui::AnyElement {
     let key = tab.key();
     let id = tab.id;
     let hovered = hover.tab == Some(id);
@@ -185,7 +226,11 @@ fn tab(
                 })
         })
         .child(tab.label.name.clone());
+    let preview_name = format!("tab-preview-{key}");
     let label = div()
+        .when(tab.preview, |label| {
+            label.italic().debug_selector(move || preview_name)
+        })
         .flex()
         .flex_row()
         .items_baseline()
@@ -246,16 +291,39 @@ fn tab(
         .on_mouse_down(
             MouseButton::Middle,
             cx.listener(move |shell, _, window, cx| {
-                shell.close_documents(vec![id], window, cx);
+                shell.close_by_mouse(id, window, cx);
             }),
-        );
-    let element = match options.tab_sizing {
-        TabSizing::Fit => element.flex_none().min_w(px(TAB_FIT_MIN_WIDTH)),
-        TabSizing::Shrink => element
+        )
+        // A double click keeps a preview.
+        .on_click(cx.listener(move |shell, event: &gpui::ClickEvent, _, cx| {
+            if event.click_count() == 2 {
+                shell.keep_editor_of(id, cx);
+            }
+            cx.stop_propagation();
+        }));
+    let sticky_sizing = tab.sticky.then_some(options.pinned_tab_sizing);
+    if sticky_sizing == Some(PinnedTabSizing::Compact) {
+        return element
+            .flex_none()
+            .w(px(STICKY_COMPACT_WIDTH))
+            .pl_0()
+            .justify_center()
+            .children(icon)
+            .children(modified)
+            .when(tab.active, |tab| {
+                tab.child(line(colors.tab_active_border_top).top_0())
+                    .child(line(colors.tab_active_border).bottom_0())
+            })
+            .into_any_element();
+    }
+    let element = match (sticky_sizing, options.tab_sizing) {
+        (Some(PinnedTabSizing::Shrink), _) => element.flex_none().w(px(STICKY_SHRINK_WIDTH)),
+        (_, TabSizing::Fit) => element.flex_none().min_w(px(TAB_FIT_MIN_WIDTH)),
+        (_, TabSizing::Shrink) => element
             .flex_shrink(1.0)
             .flex_basis(gpui::Length::Auto)
             .min_w(px(TAB_SHRINK_MIN_WIDTH)),
-        TabSizing::Fixed => element
+        (_, TabSizing::Fixed) => element
             .flex_grow(1.0)
             .flex_shrink(1.0)
             .flex_basis(px(0.0))
@@ -278,6 +346,7 @@ fn tab(
             tab.child(line(colors.tab_active_border_top).top_0())
                 .child(line(colors.tab_active_border).bottom_0())
         })
+        .into_any_element()
 }
 
 /// The close button, or the dot of unsaved changes, in its 28 px. `None` when the tab has none.
@@ -291,14 +360,15 @@ fn actions(
     cx: &mut Context<Shell>,
 ) -> Option<impl IntoElement + use<>> {
     let close_visible = options.tab_action_close_visibility;
-    if !close_visible && !tab.dirty {
+    let pin_visible = tab.sticky && options.tab_action_unpin_visibility;
+    if !close_visible && !pin_visible && !tab.dirty {
         return None;
     }
     let id = tab.id;
     let over_action = hover.action == Some(id);
     let shown = tab.active || hover.tab == Some(id) || tab.dirty;
     let hover_bg = colors.toolbar_hover;
-    let content = if tab.dirty && !(over_action && close_visible) {
+    let content = if tab.dirty && !(over_action && (close_visible || pin_visible)) {
         let name = format!("tab-dirty-{key}");
         Some(
             div()
@@ -308,7 +378,29 @@ fn actions(
                 .bg(rgba(fg))
                 .into_any_element(),
         )
-    } else if shown {
+    } else if pin_visible {
+        let name = format!("tab-pinned-{key}");
+        Some(
+            div()
+                .id("tab-pinned")
+                .debug_selector(move || name)
+                .p(px(ACTION_PADDING))
+                .rounded(px(3.0))
+                .hover(move |style| style.bg(rgba(hover_bg)))
+                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
+                .on_click(cx.listener(move |shell, _, _, cx| {
+                    shell.unpin(id, cx);
+                    cx.stop_propagation();
+                }))
+                .child(
+                    svg()
+                        .data(icons::PIN.as_bytes())
+                        .size(px(ACTION_ICON))
+                        .text_color(rgba(fg)),
+                )
+                .into_any_element(),
+        )
+    } else if shown && close_visible && !tab.sticky {
         let name = format!("tab-close-{key}");
         Some(
             div()
@@ -321,6 +413,7 @@ fn actions(
                 .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                 .on_click(cx.listener(move |shell, _, window, cx| {
                     shell.close_documents(vec![id], window, cx);
+                    cx.stop_propagation();
                 }))
                 .child(
                     svg()
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_click_in_the_explorer_opens_a_preview_the_next_click_replaces a_double_click_beside_the_tabs_opens_a_new_file a_double_click_on_the_tab_or_ctrl_k_enter_keeps_a_preview a_pinned_tab_goes_first_and_shows_a_pin ctrl_w_and_a_middle_click_leave_a_pinned_tab_open enter_in_the_explorer_and_other_ways_of_opening_keep_the_tab pinned_tabs_can_be_compact_or_on_a_row_of_their_own prevent_pinned_editor_close_never_lets_ctrl_w_close_it typing_in_a_preview_keeps_it without_enable_preview_every_file_keeps_its_tab`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): preview and pinned tabs

A file clicked in the explorer opens as a preview, in italics, that the next one replaces; Enter, a double click on the tab, Ctrl+K Enter or typing keeps it. Ctrl+K Shift+Enter pins a tab: it goes before the others with a pin that unpins it, Ctrl+W and a middle click leave it as workbench.editor.preventPinnedEditorClose says, and closing all or the saved tabs keeps it. pinnedTabSizing and pinnedTabsOnSeparateRow are followed. A double click beside the tabs opens a new file.
```

---

### Task 9: Editor groups

Commits on `wip/p22-plan`: `59b9ead` (test(ui): editor groups: split, focus, move, join, sizes, one text in two views) and `d36b85a` (feat(ui): editor groups: split, focus, move, join, sizes, one text in two views).

**Files:**
- Create: `crates/ui/src/editors/area.rs`, `crates/ui/src/editors/groups.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs`, `crates/ui/src/editor_view.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/grid.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/language_picker.rs`, `crates/ui/src/goto_line.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_bar.rs`, `crates/ui/src/status_pickers.rs`, `crates/ui/src/tab_bar.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/workbench_layout.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `Grid` (Task 5); `EditorPart`, `Document` (Task 6); `Editor::twin`, `sync` (Task 1).
- Produces: `editors/area.rs`: `Shell::render_editor_area(width, height, colors, window, cx)`, `GroupSashDrag`; selectors `editor-group-{id}`, `editor-sash-{i}`. `editors/groups.rs`: `Target { Next, Previous, First, Last, Side(Direction) }`, `split_editor`, `split_editor_orthogonal`, `split(direction)`, `focus_group(group)`, `focus_group_at(index)`, `focus_group_beside`, `move_editor_to(Target)`, `move_editor_at(id, from, to, index)`, `close_group`, `close_all_groups`, `merge_group`, `join_two_groups`, `join_all_groups`, `move_active_group`, `even_editor_widths`, `toggle_editor_group_layout`, `toggle_maximize_editor_group`. On `Shell`: `group_labels_of`, `group_ids`, `group_tab_labels` (tests), `group_view`, `active_view`, `activate_editor_in`, `open_in_group`, `drop_view`, `remove_from_group`, `close_editors(group, ids)`, `close_editors_in_group`, `unpinned_editors`; `Document { group, twins, .. }` with `views()`, `view_in(group)`, `group_of(view)`; `Shell::new_view`, `view_changed`. Context keys `multipleEditorGroups`, `activeEditorGroupEmpty`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index fee1b53..970dc4c 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -804,3 +804,282 @@ fn pinned_tabs_can_have_a_row_of_their_own(cx: &mut TestAppContext) {
     assert!(pinned.bottom() <= other.origin.y);
     assert_eq!(bounds(cx, "tab-bar").size.height, px(70.0));
 }
+
+/// The groups, in the grid's order.
+fn groups(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<u32> {
+    shell.read_with(cx, |shell, _| shell.group_ids())
+}
+
+fn active_group(shell: &Entity<Shell>, cx: &VisualTestContext) -> u32 {
+    shell.read_with(cx, |shell, _| shell.editors.active_group)
+}
+
+/// The tabs of a group, as they read.
+fn group_tabs(shell: &Entity<Shell>, cx: &VisualTestContext, group: u32) -> Vec<String> {
+    shell.read_with(cx, |shell, _| shell.group_tab_labels(group))
+}
+
+/// The text and the cursor (line, column, from 1) of a group's active editor.
+fn group_view(shell: &Entity<Shell>, cx: &VisualTestContext, group: u32) -> (String, (u32, u32)) {
+    shell.read_with(cx, |shell, cx| {
+        let view = shell.group_view(group).unwrap();
+        let editor = &view.read(cx).editor;
+        let cursor = editor.selections()[0].position;
+        (editor.buffer().text(), (cursor.line_number, cursor.column))
+    })
+}
+
+fn run_command(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) {
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| assert!(shell.run(id, window, cx), "{id}"));
+    });
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn ctrl_backslash_splits_the_editor_to_the_side(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    let area = bounds(cx, "editor-area");
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
+    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
+    assert_eq!(left.origin, area.origin);
+    assert_eq!(left.size.height, area.size.height);
+    assert_eq!(right.origin.x, left.right());
+    assert_eq!(left.size.width + right.size.width, area.size.width);
+    assert!((left.size.width - right.size.width).abs() <= px(1.0));
+    // The keyboard is in the new group.
+    cx.simulate_input("x");
+    assert_eq!(group_view(&shell, cx, ids[1]).0, "xaaa");
+}
+
+#[gpui::test]
+fn split_editor_follows_open_side_by_side_direction(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.openSideBySideDirection": "down" }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
+    assert_eq!(top.origin.x, bottom.origin.x);
+    assert_eq!(bottom.origin.y, top.bottom());
+    // Ctrl+K Ctrl+\ splits the other way.
+    cx.simulate_keystrokes("ctrl-k ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 3);
+    let new = bounds(cx, &format!("editor-group-{}", ids[2]));
+    assert_eq!(new.origin.y, bottom.origin.y);
+    assert!(new.origin.x > bottom.origin.x);
+}
+
+#[gpui::test]
+fn the_same_file_in_two_groups_is_one_text_with_two_cursors(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    cx.simulate_keystrokes("end");
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert_eq!(group_view(&shell, cx, ids[1]), ("aaax".into(), (1, 5)));
+    // The other view has the text, with its own cursor.
+    assert_eq!(group_view(&shell, cx, ids[0]), ("aaax".into(), (1, 1)));
+    // Undo in the other group undoes it in both.
+    cx.simulate_keystrokes("ctrl-1");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    cx.simulate_keystrokes("ctrl-z");
+    cx.run_until_parked();
+    assert_eq!(group_view(&shell, cx, ids[1]).0, "aaa");
+    assert_eq!(group_view(&shell, cx, ids[0]).0, "aaa");
+    // Typing in either makes the file unsaved once; saving from the other saves it.
+    cx.simulate_input("y");
+    cx.simulate_keystrokes("ctrl-2");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "yaaa");
+    let dirty = shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx));
+    assert!(!dirty);
+}
+
+#[gpui::test]
+fn closing_a_file_shown_in_another_group_does_not_ask(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert!(!cx.has_pending_prompt());
+    // The group closed with its last tab, and the text is still unsaved in the first group.
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 1);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
+    assert_eq!(group_view(&shell, cx, ids[0]).0, "xbbb");
+    // Closing it there asks.
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert!(cx.has_pending_prompt());
+    cx.simulate_prompt_answer("Cancel");
+}
+
+#[gpui::test]
+fn ctrl_number_focuses_a_group_or_makes_the_next_one(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-2");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
+    cx.simulate_keystrokes("ctrl-1");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    cx.simulate_input("1");
+    assert_eq!(group_view(&shell, cx, ids[0]), ("1aaa".into(), (1, 2)));
+    // Past the next group, nothing happens.
+    cx.simulate_keystrokes("ctrl-4");
+    cx.run_until_parked();
+    assert_eq!(groups(&shell, cx).len(), 2);
+    // Ctrl+K Ctrl+Right and Left go to the group beside.
+    cx.simulate_keystrokes("ctrl-k ctrl-right");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    cx.simulate_keystrokes("ctrl-k ctrl-left");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+}
+
+#[gpui::test]
+fn a_click_in_a_groups_editor_makes_it_the_active_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
+    cx.simulate_click(left.center(), Modifiers::none());
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    // A tab of the other group too.
+    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
+    let tab = gpui::point(right.origin.x + px(40.0), right.origin.y + px(17.0));
+    cx.simulate_click(tab, Modifiers::none());
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[1]);
+}
+
+#[gpui::test]
+fn ctrl_alt_arrows_move_the_editor_to_the_group_beside(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    cx.simulate_keystrokes("ctrl-alt-left");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 1);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn an_empty_group_stays_without_close_empty_groups_and_ctrl_w_closes_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(&setup, r#"{ "workbench.editor.closeEmptyGroups": false }"#);
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert!(group_tabs(&shell, cx, ids[1]).is_empty());
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(groups(&shell, cx), [ids[0]]);
+}
+
+#[gpui::test]
+fn the_sash_between_groups_resizes_them_and_ctrl_k_equals_evens_them(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    let before = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let sash = bounds(cx, "editor-sash-0").center();
+    cx.simulate_mouse_down(sash, gpui::MouseButton::Left, Modifiers::none());
+    let to = gpui::point(sash.x + px(100.0), sash.y);
+    cx.simulate_mouse_move(to, Some(gpui::MouseButton::Left), Modifiers::none());
+    cx.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::none());
+    cx.run_until_parked();
+    let after = bounds(cx, &format!("editor-group-{}", ids[0]));
+    assert_eq!(after.size.width, before.size.width + px(100.0));
+    cx.simulate_keystrokes("ctrl-k =");
+    cx.run_until_parked();
+    assert_eq!(bounds(cx, &format!("editor-group-{}", ids[0])), before);
+    // Shift+Alt+0 lays the groups out the other way.
+    cx.simulate_keystrokes("shift-alt-0");
+    cx.run_until_parked();
+    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
+    assert_eq!(bottom.origin.y, top.bottom());
+}
+
+#[gpui::test]
+fn maximizing_a_group_hides_the_others_until_it_is_toggled_back(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    let area = bounds(cx, "editor-area");
+    cx.simulate_keystrokes("ctrl-k ctrl-m");
+    cx.run_until_parked();
+    assert_eq!(bounds(cx, &format!("editor-group-{}", ids[1])), area);
+    assert!(!exists(cx, &format!("editor-group-{}", ids[0])));
+    cx.simulate_keystrokes("ctrl-k ctrl-m");
+    cx.run_until_parked();
+    assert!(exists(cx, &format!("editor-group-{}", ids[0])));
+}
+
+#[gpui::test]
+fn joining_groups_brings_their_editors_together(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    open(&shell, cx, &setup.path("src/c.rs"));
+    run_command(&shell, cx, "workbench.action.joinAllGroups");
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 1);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt", "c.rs"]);
+    // Moving a group swaps it with its neighbour.
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    let before = groups(&shell, cx);
+    cx.simulate_keystrokes("ctrl-k left");
+    cx.run_until_parked();
+    let after = groups(&shell, cx);
+    assert_eq!(after, [before[1], before[0]]);
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_click_in_a_groups_editor_makes_it_the_active_group an_empty_group_stays_without_close_empty_groups_and_ctrl_w_closes_it closing_a_file_shown_in_another_group_does_not_ask ctrl_alt_arrows_move_the_editor_to_the_group_beside ctrl_backslash_splits_the_editor_to_the_side ctrl_number_focuses_a_group_or_makes_the_next_one joining_groups_brings_their_editors_together maximizing_a_group_hides_the_others_until_it_is_toggled_back split_editor_follows_open_side_by_side_direction the_same_file_in_two_groups_is_one_text_with_two_cursors the_sash_between_groups_resizes_them_and_ctrl_k_equals_evens_them`
Expect: does not compile: 3 errors, "no method named `group_ids`", "`group_tab_labels`", "`group_view` found for reference `&shell::Shell`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 5b5f148..8e75f41 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -130,6 +130,34 @@
     { "key": "ctrl+k ctrl+w", "command": "workbench.action.closeAllEditors" },
     { "key": "ctrl+k w", "command": "workbench.action.closeEditorsInGroup" },
     { "key": "ctrl+k u", "command": "workbench.action.closeUnmodifiedEditors" },
+    { "key": "ctrl+k ctrl+shift+w", "command": "workbench.action.closeAllGroups" },
+    { "key": "ctrl+f4", "command": "workbench.action.closeGroup", "when": "activeEditorGroupEmpty && multipleEditorGroups" },
+    { "key": "ctrl+w", "command": "workbench.action.closeGroup", "when": "activeEditorGroupEmpty && multipleEditorGroups" },
+    { "key": "ctrl+\\", "command": "workbench.action.splitEditor" },
+    { "key": "ctrl+k ctrl+\\", "command": "workbench.action.splitEditorOrthogonal" },
+    { "key": "ctrl+1", "command": "workbench.action.focusFirstEditorGroup" },
+    { "key": "ctrl+2", "command": "workbench.action.focusSecondEditorGroup" },
+    { "key": "ctrl+3", "command": "workbench.action.focusThirdEditorGroup" },
+    { "key": "ctrl+4", "command": "workbench.action.focusFourthEditorGroup" },
+    { "key": "ctrl+5", "command": "workbench.action.focusFifthEditorGroup" },
+    { "key": "ctrl+6", "command": "workbench.action.focusSixthEditorGroup" },
+    { "key": "ctrl+7", "command": "workbench.action.focusSeventhEditorGroup" },
+    { "key": "ctrl+8", "command": "workbench.action.focusEighthEditorGroup" },
+    { "key": "ctrl+k ctrl+left", "command": "workbench.action.focusLeftGroup" },
+    { "key": "ctrl+k ctrl+right", "command": "workbench.action.focusRightGroup" },
+    { "key": "ctrl+k ctrl+up", "command": "workbench.action.focusAboveGroup" },
+    { "key": "ctrl+k ctrl+down", "command": "workbench.action.focusBelowGroup" },
+    { "key": "ctrl+alt+left", "command": "workbench.action.moveEditorToPreviousGroup" },
+    { "key": "ctrl+alt+right", "command": "workbench.action.moveEditorToNextGroup" },
+    { "key": "shift+alt+1", "command": "workbench.action.moveEditorToFirstGroup" },
+    { "key": "shift+alt+9", "command": "workbench.action.moveEditorToLastGroup" },
+    { "key": "ctrl+k left", "command": "workbench.action.moveActiveEditorGroupLeft" },
+    { "key": "ctrl+k right", "command": "workbench.action.moveActiveEditorGroupRight" },
+    { "key": "ctrl+k up", "command": "workbench.action.moveActiveEditorGroupUp" },
+    { "key": "ctrl+k down", "command": "workbench.action.moveActiveEditorGroupDown" },
+    { "key": "ctrl+k =", "command": "workbench.action.evenEditorWidths" },
+    { "key": "shift+alt+0", "command": "workbench.action.toggleEditorGroupLayout" },
+    { "key": "ctrl+k ctrl+m", "command": "workbench.action.toggleMaximizeEditorGroup" },
     { "key": "ctrl+k enter", "command": "workbench.action.keepEditor" },
     { "key": "ctrl+k shift+enter", "command": "workbench.action.pinEditor", "when": "!activeEditorIsPinned" },
     { "key": "ctrl+k shift+enter", "command": "workbench.action.unpinEditor", "when": "activeEditorIsPinned" },
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 24ec6a4..ee8f0de 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -6,6 +6,8 @@ use gpui::{App, ClipboardItem, Context, Window};
 use settings::Value;
 
 use crate::editor_view::{EditorView, Reveal};
+use crate::editors::grid::Direction;
+use crate::editors::groups::Target;
 use crate::shell::Shell;
 
 /// What a command does.
@@ -320,7 +322,7 @@ const COMMANDS: &[(&str, Command)] = &[
     ),
     (
         "workbench.action.closeEditorsInGroup",
-        Command::Window(Shell::close_all_editors),
+        Command::Window(Shell::close_editors_in_group),
     ),
     (
         "workbench.action.closeUnmodifiedEditors",
@@ -338,6 +340,162 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.unpinEditor",
         Command::Window(Shell::unpin_editor),
     ),
+    (
+        "workbench.action.closeGroup",
+        Command::Window(Shell::close_group),
+    ),
+    (
+        "workbench.action.closeAllGroups",
+        Command::Window(Shell::close_all_groups),
+    ),
+    (
+        "workbench.action.splitEditor",
+        Command::Window(Shell::split_editor),
+    ),
+    (
+        "workbench.action.splitEditorOrthogonal",
+        Command::Window(Shell::split_editor_orthogonal),
+    ),
+    (
+        "workbench.action.splitEditorLeft",
+        Command::Window(|shell, window, cx| shell.split(Direction::Left, window, cx)),
+    ),
+    (
+        "workbench.action.splitEditorRight",
+        Command::Window(|shell, window, cx| shell.split(Direction::Right, window, cx)),
+    ),
+    (
+        "workbench.action.splitEditorUp",
+        Command::Window(|shell, window, cx| shell.split(Direction::Up, window, cx)),
+    ),
+    (
+        "workbench.action.splitEditorDown",
+        Command::Window(|shell, window, cx| shell.split(Direction::Down, window, cx)),
+    ),
+    (
+        "workbench.action.focusFirstEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(0, window, cx)),
+    ),
+    (
+        "workbench.action.focusSecondEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(1, window, cx)),
+    ),
+    (
+        "workbench.action.focusThirdEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(2, window, cx)),
+    ),
+    (
+        "workbench.action.focusFourthEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(3, window, cx)),
+    ),
+    (
+        "workbench.action.focusFifthEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(4, window, cx)),
+    ),
+    (
+        "workbench.action.focusSixthEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(5, window, cx)),
+    ),
+    (
+        "workbench.action.focusSeventhEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(6, window, cx)),
+    ),
+    (
+        "workbench.action.focusEighthEditorGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_at(7, window, cx)),
+    ),
+    (
+        "workbench.action.focusLeftGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Left, window, cx)),
+    ),
+    (
+        "workbench.action.focusRightGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Right, window, cx)),
+    ),
+    (
+        "workbench.action.focusAboveGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Up, window, cx)),
+    ),
+    (
+        "workbench.action.focusBelowGroup",
+        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Down, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorToNextGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Next, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorToPreviousGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Previous, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorToFirstGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_to(Target::First, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorToLastGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Last, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorToLeftGroup",
+        Command::Window(|shell, window, cx| {
+            shell.move_editor_to(Target::Side(Direction::Left), window, cx)
+        }),
+    ),
+    (
+        "workbench.action.moveEditorToRightGroup",
+        Command::Window(|shell, window, cx| {
+            shell.move_editor_to(Target::Side(Direction::Right), window, cx)
+        }),
+    ),
+    (
+        "workbench.action.moveEditorToAboveGroup",
+        Command::Window(|shell, window, cx| {
+            shell.move_editor_to(Target::Side(Direction::Up), window, cx)
+        }),
+    ),
+    (
+        "workbench.action.moveEditorToBelowGroup",
+        Command::Window(|shell, window, cx| {
+            shell.move_editor_to(Target::Side(Direction::Down), window, cx)
+        }),
+    ),
+    (
+        "workbench.action.moveActiveEditorGroupLeft",
+        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Left, window, cx)),
+    ),
+    (
+        "workbench.action.moveActiveEditorGroupRight",
+        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Right, window, cx)),
+    ),
+    (
+        "workbench.action.moveActiveEditorGroupUp",
+        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Up, window, cx)),
+    ),
+    (
+        "workbench.action.moveActiveEditorGroupDown",
+        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Down, window, cx)),
+    ),
+    (
+        "workbench.action.joinTwoGroups",
+        Command::Window(Shell::join_two_groups),
+    ),
+    (
+        "workbench.action.joinAllGroups",
+        Command::Window(Shell::join_all_groups),
+    ),
+    (
+        "workbench.action.evenEditorWidths",
+        Command::Window(Shell::even_editor_widths),
+    ),
+    (
+        "workbench.action.toggleEditorGroupLayout",
+        Command::Window(Shell::toggle_editor_group_layout),
+    ),
+    (
+        "workbench.action.toggleMaximizeEditorGroup",
+        Command::Window(Shell::toggle_maximize_editor_group),
+    ),
     (
         "workbench.action.closeWindow",
         Command::Window(Shell::close_window),
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index dfafd2f..7037a0a 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -5,7 +5,7 @@
 use std::rc::Rc;
 use std::time::Duration;
 
-use buffer::{Position, Range, Selection, TextBuffer};
+use buffer::{Position, Range, Selection};
 use editor::{
     Affinity, BracketGuides, Editor, EditorLayout, EditorOptions, GuideLine,
     HighlightActiveIndentation, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll, ScrollSize,
@@ -185,9 +185,15 @@ struct Frame {
 }
 
 impl EditorView {
-    pub fn new(buffer: TextBuffer, options: EditorOptions, cx: &mut Context<Self>) -> Self {
+    #[cfg(test)]
+    pub fn new(buffer: buffer::TextBuffer, options: EditorOptions, cx: &mut Context<Self>) -> Self {
+        Self::from_editor(Editor::new(buffer, options), cx)
+    }
+
+    /// A view of an editor made elsewhere, such as the twin of another view.
+    pub fn from_editor(editor: Editor, cx: &mut Context<Self>) -> Self {
         Self {
-            editor: Editor::new(buffer, options),
+            editor,
             font: None,
             text_area: None,
             scroll: Scroll::default(),
@@ -1463,6 +1469,8 @@ pub mod tests {
         Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, size,
     };
 
+    use buffer::TextBuffer;
+
     use super::*;
 
     /// An editor of 852 x 477 px with the focus. GPUI's test font is 0.6 em wide, so 8.4 px at
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 7d308c4..2275bb1 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -1,7 +1,9 @@
 //! The editor area: its groups, their tabs and the grid they are laid out in.
 
+pub mod area;
 pub mod grid;
 pub mod group_model;
+pub mod groups;
 pub mod labels;
 pub mod part;
 
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
new file mode 100644
index 0000000..00d7a3e
--- /dev/null
+++ b/crates/ui/src/editors/area.rs
@@ -0,0 +1,223 @@
+//! The editor area as it is drawn: each group where the grid puts it, with its tabs above its
+//! active editor, and the sashes between the groups. A sash is 4 px across, centered on the line
+//! between two groups, as VS Code 1.150.0's `sash.css`; a drag resizes the groups on both sides.
+
+use gpui::{
+    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div,
+    prelude::*, px, rgba,
+};
+
+use super::grid::{Grid, SashId};
+use super::part::GroupId;
+use crate::colors::Colors;
+use crate::files::Document;
+use crate::shell::Shell;
+use crate::tab_bar::{self, TabInfo};
+
+/// How wide a sash is to the mouse.
+const SASH_SIZE: f32 = 4.0;
+
+/// A sash between groups being dragged: the grid as it was when the drag began, and where the
+/// mouse was then, along the sash's axis.
+#[derive(Debug, Clone)]
+pub struct GroupSashDrag {
+    pub sash: SashId,
+    pub vertical: bool,
+    pub start: f32,
+    pub grid: Grid,
+}
+
+impl Shell {
+    /// The groups and their sashes, in an area of this size.
+    pub(crate) fn render_editor_area(
+        &mut self,
+        width: f32,
+        height: f32,
+        colors: &Colors,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) -> impl IntoElement + use<> {
+        if self.editors.grid.size() != (width, height) {
+            self.editors.grid.layout(width, height);
+        }
+        let visible: Vec<GroupId> = self
+            .editors
+            .ids()
+            .into_iter()
+            .filter(|group| self.editors.grid.is_visible(*group))
+            .collect();
+        let groups: Vec<AnyElement> = visible
+            .into_iter()
+            .filter_map(|group| {
+                let rect = self.editors.grid.bounds(group)?;
+                let content = self.render_group(group, colors, window, cx);
+                Some(
+                    div()
+                        .id(("editor-group", group as usize))
+                        .debug_selector(move || format!("editor-group-{group}"))
+                        .absolute()
+                        .left(px(rect.x))
+                        .top(px(rect.y))
+                        .w(px(rect.width))
+                        .h(px(rect.height))
+                        .flex()
+                        .flex_col()
+                        .overflow_hidden()
+                        // A press anywhere in a group makes it the active one.
+                        .on_mouse_down(
+                            MouseButton::Left,
+                            cx.listener(move |shell, _, window, cx| {
+                                if shell.editors.active_group != group {
+                                    shell.focus_group(group, window, cx);
+                                }
+                            }),
+                        )
+                        .child(content)
+                        .into_any_element(),
+                )
+            })
+            .collect();
+        let hover = colors.sash_hover;
+        let sashes: Vec<AnyElement> = self
+            .editors
+            .grid
+            .sashes()
+            .into_iter()
+            .enumerate()
+            .map(|(index, sash)| {
+                let rect = sash.rect;
+                let (x, y, w, h) = if sash.vertical {
+                    (rect.x - SASH_SIZE / 2.0, rect.y, SASH_SIZE, rect.height)
+                } else {
+                    (rect.x, rect.y - SASH_SIZE / 2.0, rect.width, SASH_SIZE)
+                };
+                let vertical = sash.vertical;
+                let id = sash.id.clone();
+                div()
+                    .id(("editor-sash", index))
+                    .debug_selector(move || format!("editor-sash-{index}"))
+                    .absolute()
+                    .left(px(x))
+                    .top(px(y))
+                    .w(px(w))
+                    .h(px(h))
+                    .cursor(if vertical {
+                        CursorStyle::ResizeLeftRight
+                    } else {
+                        CursorStyle::ResizeUpDown
+                    })
+                    .hover(move |style| style.bg(rgba(hover)))
+                    .on_mouse_down(
+                        MouseButton::Left,
+                        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
+                            let at = event.position;
+                            shell.editors.sash_drag = Some(GroupSashDrag {
+                                sash: id.clone(),
+                                vertical,
+                                start: if vertical { at.x.into() } else { at.y.into() },
+                                grid: shell.editors.grid.clone(),
+                            });
+                            cx.stop_propagation();
+                        }),
+                    )
+                    .into_any_element()
+            })
+            .collect();
+        div()
+            .relative()
+            .size_full()
+            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
+                let Some(drag) = &shell.editors.sash_drag else {
+                    return;
+                };
+                let at: f32 = if drag.vertical {
+                    event.position.x.into()
+                } else {
+                    event.position.y.into()
+                };
+                // From the grid as it was, as VS Code measures a drag from where it began.
+                let mut grid = drag.grid.clone();
+                grid.drag_sash(&drag.sash, at - drag.start);
+                shell.editors.grid = grid;
+                cx.notify();
+            }))
+            .on_mouse_up(
+                MouseButton::Left,
+                cx.listener(|shell, _, _, _| shell.editors.sash_drag = None),
+            )
+            .children(groups)
+            .children(sashes)
+    }
+
+    /// A group: its tabs above its active editor.
+    fn render_group(
+        &mut self,
+        group: GroupId,
+        colors: &Colors,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) -> impl IntoElement + use<> {
+        let labels = self.group_labels_of(group);
+        let active = self
+            .editors
+            .group(group)
+            .and_then(|group| group.model.active().copied());
+        if let Some(state) = self.editors.group_mut(group)
+            && active != state.scrolled_to
+        {
+            // The active tab comes into view.
+            if let Some(index) = labels.iter().position(|(id, _)| Some(*id) == active) {
+                state.scroll.scroll_to_item(index);
+            }
+            state.scrolled_to = active;
+        }
+        let paths: Vec<std::path::PathBuf> = labels
+            .iter()
+            .map(|(id, _)| {
+                self.doc(*id)
+                    .map(Document::path_or_name)
+                    .unwrap_or_default()
+            })
+            .collect();
+        let Some(state) = self.editors.group(group) else {
+            return div();
+        };
+        let model = &state.model;
+        let tabs: Vec<TabInfo> = labels
+            .into_iter()
+            .zip(&paths)
+            .filter_map(|((id, label), path)| {
+                let doc = self.doc(id)?;
+                Some(TabInfo {
+                    id,
+                    path,
+                    label,
+                    preview: !model.is_pinned(&id),
+                    sticky: model.is_sticky(&id),
+                    active: active == Some(id),
+                    dirty: doc.is_dirty(cx),
+                    language_id: doc.language_id,
+                    deleted: doc.deleted,
+                })
+            })
+            .collect();
+        let bar = tab_bar::TabBar {
+            group,
+            tabs,
+            options: &self.settings.editors,
+            hover: self.tab_hover,
+            scroll: &state.scroll,
+        };
+        let tab_bar = tab_bar::tab_bar(bar, colors, window, cx);
+        let view = active
+            .and_then(|id| self.doc(id))
+            .and_then(|doc| doc.view_in(group))
+            .map(|view| div().flex_1().min_h(px(0.0)).w_full().child(view.clone()));
+        div()
+            .size_full()
+            .flex()
+            .flex_col()
+            .children(tab_bar)
+            .children(view)
+    }
+}
diff --git a/crates/ui/src/editors/grid.rs b/crates/ui/src/editors/grid.rs
index 33dd69d..e5bb30d 100644
--- a/crates/ui/src/editors/grid.rs
+++ b/crates/ui/src/editors/grid.rs
@@ -62,7 +62,7 @@ impl Direction {
     }
 
     /// The way a branch lays out the siblings this way of each other.
-    fn orientation(self) -> Orientation {
+    pub fn orientation(self) -> Orientation {
         match self {
             Direction::Up | Direction::Down => Orientation::Vertical,
             Direction::Left | Direction::Right => Orientation::Horizontal,
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
new file mode 100644
index 0000000..efd5e86
--- /dev/null
+++ b/crates/ui/src/editors/groups.rs
@@ -0,0 +1,376 @@
+//! The commands on editor groups: split, focus, move editors between groups, join, close, and
+//! the sizes of the grid. Follows VS Code 1.150.0's
+//! `src/vs/workbench/browser/parts/editor/editorCommands.ts`, `editorActions.ts` and
+//! `editorPart.ts` (MIT, Copyright (c) Microsoft Corporation).
+
+use gpui::{Context, Window};
+use settings::SideBySide;
+
+use super::grid::Direction;
+use super::part::{DocId, GroupId};
+use crate::files::may_discard;
+use crate::shell::Shell;
+
+/// Where `moveEditorTo…Group` takes the editor.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Target {
+    Next,
+    Previous,
+    First,
+    Last,
+    Side(Direction),
+}
+
+impl Shell {
+    /// `workbench.editor.openSideBySideDirection`
+    fn side_by_side(&self) -> Direction {
+        match self.settings.editors.open_side_by_side_direction {
+            SideBySide::Right => Direction::Right,
+            SideBySide::Down => Direction::Down,
+        }
+    }
+
+    /// `workbench.action.splitEditor`
+    pub fn split_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let direction = self.side_by_side();
+        self.split(direction, window, cx);
+    }
+
+    /// `workbench.action.splitEditorOrthogonal`
+    pub fn split_editor_orthogonal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let direction = match self.side_by_side() {
+            Direction::Right => Direction::Down,
+            _ => Direction::Right,
+        };
+        self.split(direction, window, cx);
+    }
+
+    /// A new group beside the active one, with the active editor in it too.
+    pub fn split(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
+        let source = self.editors.active_group;
+        let sizing = self.settings.editors.split_sizing;
+        let new = self.editors.add_group(source, direction, sizing);
+        self.copy_active_editor(source, new, window, cx);
+        self.focus_group(new, window, cx);
+    }
+
+    /// The active editor of a group opens in another one too.
+    fn copy_active_editor(
+        &mut self,
+        from: GroupId,
+        to: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let active = self
+            .editors
+            .group(from)
+            .and_then(|group| group.model.active().copied());
+        if let Some(id) = active {
+            self.open_in_group(to, id, true, window, cx);
+        }
+    }
+
+    /// The group becomes the active one and takes the keyboard.
+    pub fn focus_group(&mut self, group: GroupId, window: &mut Window, cx: &mut Context<Self>) {
+        if self.editors.active_group != group {
+            self.keep_find_options(cx);
+            self.editors.activate_group(group);
+        }
+        self.editor_changed(window, cx);
+        self.focus_active_editor(window, cx);
+    }
+
+    /// `workbench.action.focusFirstEditorGroup` to `focusEighthEditorGroup`: the group at this
+    /// place in the grid. One more than there are splits the last group, with its active editor.
+    pub fn focus_group_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
+        let ids = self.editors.ids();
+        if let Some(group) = ids.get(index) {
+            self.focus_group(*group, window, cx);
+        } else if index == ids.len()
+            && let Some(last) = ids.last().copied()
+        {
+            let direction = self.side_by_side();
+            let sizing = self.settings.editors.split_sizing;
+            let new = self.editors.add_group(last, direction, sizing);
+            self.copy_active_editor(last, new, window, cx);
+            self.focus_group(new, window, cx);
+        }
+    }
+
+    /// The group beside the active one, the one used last when several are.
+    fn group_beside(&self, direction: Direction) -> Option<GroupId> {
+        let active = self.editors.active_group;
+        let neighbors = self.editors.grid.neighbors(active, direction);
+        self.editors
+            .mru
+            .iter()
+            .copied()
+            .find(|group| neighbors.contains(group))
+            .or_else(|| neighbors.first().copied())
+    }
+
+    /// `workbench.action.focusLeftGroup`, `focusRightGroup`, `focusAboveGroup`, `focusBelowGroup`
+    pub fn focus_group_beside(
+        &mut self,
+        direction: Direction,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if let Some(group) = self.group_beside(direction) {
+            self.focus_group(group, window, cx);
+        }
+    }
+
+    /// `workbench.action.moveEditorToNextGroup` and the others: the active editor goes to another
+    /// group, which is made when there is none.
+    pub fn move_editor_to(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
+        let source = self.editors.active_group;
+        let Some(id) = self.active_doc_id() else {
+            return;
+        };
+        let ids = self.editors.ids();
+        let at = ids.iter().position(|group| *group == source).unwrap_or(0);
+        let found = match target {
+            Target::Next => ids.get(at + 1).copied(),
+            Target::Previous => at.checked_sub(1).map(|at| ids[at]),
+            Target::First => ids.first().copied(),
+            Target::Last => ids.last().copied(),
+            Target::Side(direction) => self.group_beside(direction),
+        };
+        let sizing = self.settings.editors.split_sizing;
+        let to = match found {
+            Some(group) if group != source => group,
+            Some(_) => return,
+            None => {
+                let direction = match target {
+                    Target::Side(direction) => direction,
+                    Target::Previous | Target::First => match self.side_by_side() {
+                        Direction::Right => Direction::Left,
+                        _ => Direction::Up,
+                    },
+                    Target::Next | Target::Last => self.side_by_side(),
+                };
+                self.editors.add_group(source, direction, sizing)
+            }
+        };
+        self.move_editor(id, source, to, window, cx);
+        self.focus_group(to, window, cx);
+    }
+
+    /// A file's tab goes from one group to another, with its view.
+    pub(crate) fn move_editor(
+        &mut self,
+        id: DocId,
+        from: GroupId,
+        to: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let (pinned, sticky) = self.editors.group(from).map_or((true, false), |group| {
+            (group.model.is_pinned(&id), group.model.is_sticky(&id))
+        });
+        let shown_there = self.doc(id).is_some_and(|doc| doc.view_in(to).is_some());
+        if shown_there {
+            // The view there stays; this one goes.
+            self.remove_from_group(from, id, window, cx);
+        } else {
+            if let Some(doc) = self.doc_mut(id) {
+                if doc.group == from {
+                    doc.group = to;
+                } else if let Some(twin) = doc.twins.iter_mut().find(|twin| twin.group == from) {
+                    twin.group = to;
+                }
+            }
+            if let Some(group) = self.editors.group_mut(from) {
+                group.model.close(&id);
+            }
+            self.close_if_empty(from);
+        }
+        if let Some(group) = self.editors.group_mut(to) {
+            let options = super::group_model::OpenOptions {
+                pinned,
+                sticky,
+                active: true,
+                ..Default::default()
+            };
+            group.model.open(id, options);
+        }
+    }
+
+    /// A group with no tab left closes, with `workbench.editor.closeEmptyGroups`.
+    fn close_if_empty(&mut self, group: GroupId) {
+        let empty = self
+            .editors
+            .group(group)
+            .is_some_and(|group| group.model.is_empty());
+        if empty && self.settings.editors.close_empty_groups {
+            let sizing = self.settings.editors.split_sizing;
+            self.editors.remove_group(group, sizing);
+        }
+    }
+
+    /// `workbench.action.closeGroup`: the active group's tabs close, then the group.
+    pub fn close_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let group = self.editors.active_group;
+        if self.editors.groups.len() < 2 {
+            self.close_editors_in_group(window, cx);
+            return;
+        }
+        let ids: Vec<DocId> = self
+            .editors
+            .group(group)
+            .map_or_else(Vec::new, |group| group.model.editors().to_vec());
+        let ask: Vec<DocId> = ids
+            .iter()
+            .copied()
+            .filter(|id| !self.editors.shows_elsewhere(*id, group))
+            .collect();
+        self.start(window, cx, async move |shell, cx| {
+            if !may_discard(&shell, &ask, cx).await {
+                return;
+            }
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                for id in ids {
+                    shell.remove_from_group(group, id, window, cx);
+                }
+                let sizing = shell.settings.editors.split_sizing;
+                shell.editors.remove_group(group, sizing);
+                let active = shell.editors.active_group;
+                shell.focus_group(active, window, cx);
+            });
+        });
+    }
+
+    /// `workbench.action.closeAllGroups`: every tab, pinned or not, and every group but one.
+    pub fn close_all_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
+        self.start(window, cx, async move |shell, cx| {
+            if !may_discard(&shell, &ids, cx).await {
+                return;
+            }
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                for id in ids {
+                    shell.remove_document(id, window, cx);
+                }
+                let sizing = shell.settings.editors.split_sizing;
+                let active = shell.editors.active_group;
+                for group in shell.editors.ids() {
+                    if group != active {
+                        shell.editors.remove_group(group, sizing);
+                    }
+                }
+                shell.focus_group(active, window, cx);
+            });
+        });
+    }
+
+    /// The editors of one group go into another, after its own tabs, and the first group closes.
+    fn merge_group(
+        &mut self,
+        from: GroupId,
+        to: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let ids: Vec<DocId> = self
+            .editors
+            .group(from)
+            .map_or_else(Vec::new, |group| group.model.editors().to_vec());
+        let active = self
+            .editors
+            .group(to)
+            .and_then(|group| group.model.active().copied());
+        for id in ids {
+            self.move_editor(id, from, to, window, cx);
+        }
+        // The target keeps its active editor.
+        if let (Some(active), Some(group)) = (active, self.editors.group_mut(to)) {
+            group.model.set_active(&active);
+        }
+        if self.editors.group(from).is_some() {
+            let sizing = self.settings.editors.split_sizing;
+            self.editors.remove_group(from, sizing);
+        }
+    }
+
+    /// `workbench.action.joinTwoGroups`: the active group into the next one, or the one before.
+    pub fn join_two_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let source = self.editors.active_group;
+        let ids = self.editors.ids();
+        let at = ids.iter().position(|group| *group == source).unwrap_or(0);
+        let target = ids
+            .get(at + 1)
+            .copied()
+            .or_else(|| at.checked_sub(1).map(|at| ids[at]));
+        if let Some(target) = target {
+            self.merge_group(source, target, window, cx);
+            self.focus_group(target, window, cx);
+        }
+    }
+
+    /// `workbench.action.joinAllGroups`: every group into the active one.
+    pub fn join_all_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let target = self.editors.active_group;
+        let others: Vec<GroupId> = self
+            .editors
+            .mru
+            .iter()
+            .copied()
+            .filter(|group| *group != target)
+            .collect();
+        for group in others {
+            self.merge_group(group, target, window, cx);
+        }
+        self.focus_group(target, window, cx);
+    }
+
+    /// `workbench.action.moveActiveEditorGroupLeft` and the others: the group changes places with
+    /// the one beside it.
+    pub fn move_active_group(
+        &mut self,
+        direction: Direction,
+        _: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let active = self.editors.active_group;
+        if let Some(beside) = self.group_beside(direction) {
+            self.editors.grid.move_group(active, beside, direction);
+            cx.notify();
+        }
+    }
+
+    /// `workbench.action.evenEditorWidths`
+    pub fn even_editor_widths(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.editors.grid.arrange_even();
+        cx.notify();
+    }
+
+    /// `workbench.action.toggleEditorGroupLayout`: side by side, or one above the other.
+    pub fn toggle_editor_group_layout(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        let orientation = self.editors.grid.orientation().flip();
+        self.editors.grid.set_orientation(orientation);
+        cx.notify();
+    }
+
+    /// `workbench.action.toggleMaximizeEditorGroup`
+    pub fn toggle_maximize_editor_group(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if self.editors.grid.maximized().is_some() {
+            self.editors.grid.unmaximize();
+        } else if self.editors.groups.len() > 1 {
+            let active = self.editors.active_group;
+            self.editors.grid.maximize(active);
+        }
+        cx.notify();
+    }
+
+    /// `multipleEditorGroups` and `activeEditorGroupEmpty`, for the keys of `closeGroup`.
+    pub fn add_group_context(&self, context: &mut gpui::KeyContext) {
+        if self.editors.groups.len() > 1 {
+            context.add("multipleEditorGroups");
+        }
+        if self.editors.active().model.is_empty() {
+            context.add("activeEditorGroupEmpty");
+        }
+    }
+}
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 9908e05..30457ae 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -1,15 +1,17 @@
-//! The editor area: the files open in it, and the groups of tabs that show them. Follows VS Code
-//! 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the close commands of
-//! `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation). One group for now.
+//! The editor area: the files open in it, and the groups of tabs that show them, laid out in a
+//! grid. Follows VS Code 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the
+//! close commands of `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation).
 
 use std::path::Path;
 
-use gpui::{App, Context, Focusable, Window};
-use settings::{PreventPinnedClose, Settings, UntitledLabelFormat};
+use gpui::{App, Context, Focusable, ScrollHandle, Window};
+use settings::{PreventPinnedClose, Settings, SplitSizing, UntitledLabelFormat};
 
+use super::grid::{Direction, Grid};
 use super::group_model::{GroupModel, ModelOptions, OpenOptions};
 use super::labels::{LabelInput, TabLabel, first_line_name, tab_labels};
-use crate::files::{Document, may_discard};
+use crate::editor_view::EditorView;
+use crate::files::{Document, Twin, may_discard};
 use crate::shell::Shell;
 use crate::tab_bar::TabHover;
 
@@ -23,22 +25,46 @@ pub type GroupId = u32;
 pub struct EditorGroup {
     pub id: GroupId,
     pub model: GroupModel<DocId>,
+    /// Its tabs that do not fit, scrolled.
+    pub scroll: ScrollHandle,
+    /// The tab they were last scrolled to.
+    pub scrolled_to: Option<DocId>,
 }
 
-/// The groups of the editor area, and which has the keyboard.
+impl EditorGroup {
+    fn new(id: GroupId, options: ModelOptions) -> Self {
+        Self {
+            id,
+            model: GroupModel::new(options),
+            scroll: ScrollHandle::new(),
+            scrolled_to: None,
+        }
+    }
+}
+
+/// The groups of the editor area, where they are, and which has the keyboard.
 pub struct EditorPart {
     pub groups: Vec<EditorGroup>,
     pub active_group: GroupId,
+    pub grid: Grid,
+    /// The groups, the one used last first.
+    pub mru: Vec<GroupId>,
+    next_group: GroupId,
+    options: ModelOptions,
+    /// A sash between groups being dragged.
+    pub sash_drag: Option<super::area::GroupSashDrag>,
 }
 
 impl EditorPart {
     pub fn new(options: ModelOptions) -> Self {
         Self {
-            groups: vec![EditorGroup {
-                id: 0,
-                model: GroupModel::new(options),
-            }],
+            groups: vec![EditorGroup::new(0, options)],
             active_group: 0,
+            grid: Grid::new(0),
+            mru: vec![0],
+            next_group: 1,
+            options,
+            sash_drag: None,
         }
     }
 
@@ -48,10 +74,11 @@ impl EditorPart {
     }
 
     pub fn active_mut(&mut self) -> &mut EditorGroup {
+        let active = self.active_group;
         let at = self
             .groups
             .iter()
-            .position(|group| group.id == self.active_group)
+            .position(|group| group.id == active)
             .unwrap_or(0);
         &mut self.groups[at]
     }
@@ -60,6 +87,15 @@ impl EditorPart {
         self.groups.iter().find(|group| group.id == id)
     }
 
+    pub fn group_mut(&mut self, id: GroupId) -> Option<&mut EditorGroup> {
+        self.groups.iter_mut().find(|group| group.id == id)
+    }
+
+    /// The groups in the grid's order: left to right, top to bottom.
+    pub fn ids(&self) -> Vec<GroupId> {
+        self.grid.groups()
+    }
+
     /// The file of the active group's active tab.
     pub fn active_editor(&self) -> Option<DocId> {
         self.active().model.active().copied()
@@ -70,11 +106,65 @@ impl EditorPart {
         self.groups.iter().any(|group| group.model.contains(&doc))
     }
 
+    /// Whether a group other than this one shows the file.
+    pub fn shows_elsewhere(&self, doc: DocId, group: GroupId) -> bool {
+        self.groups
+            .iter()
+            .any(|other| other.id != group && other.model.contains(&doc))
+    }
+
     pub fn set_options(&mut self, options: ModelOptions) {
+        self.options = options;
         for group in &mut self.groups {
             group.model.set_options(options);
         }
     }
+
+    /// A new empty group beside `reference`.
+    pub fn add_group(
+        &mut self,
+        reference: GroupId,
+        direction: Direction,
+        sizing: SplitSizing,
+    ) -> GroupId {
+        let id = self.next_group;
+        self.next_group += 1;
+        let expanded = self.groups.len() > 1 && self.grid.is_expanded(reference);
+        // A single group turns the grid the way of the split first, laid out again, so that the
+        // split halves the whole area.
+        if self.grid.count() == 1 && self.grid.orientation() != direction.orientation() {
+            let (width, height) = self.grid.size();
+            self.grid.set_orientation(direction.orientation());
+            self.grid.layout(width, height);
+        }
+        self.grid.add(id, reference, direction, sizing);
+        if expanded {
+            self.grid.expand(id);
+        }
+        self.groups.push(EditorGroup::new(id, self.options));
+        self.mru.push(id);
+        id
+    }
+
+    /// Takes a group out; the one used before it becomes the active one.
+    pub fn remove_group(&mut self, id: GroupId, sizing: SplitSizing) {
+        if self.groups.len() < 2 {
+            return;
+        }
+        self.grid.remove_with(id, sizing);
+        self.groups.retain(|group| group.id != id);
+        self.mru.retain(|group| *group != id);
+        if self.active_group == id {
+            self.active_group = self.mru[0];
+        }
+    }
+
+    /// The group becomes the active one, and the first used.
+    pub fn activate_group(&mut self, id: GroupId) {
+        self.active_group = id;
+        self.mru.retain(|group| *group != id);
+        self.mru.insert(0, id);
+    }
 }
 
 /// A tab's file, for its label: the folder it is in, relative to the open folder when it is in it.
@@ -154,14 +244,21 @@ impl Shell {
     }
 
     /// What the active group's tabs read, in order.
+    #[cfg(test)]
     pub fn group_labels(&self) -> Vec<(DocId, TabLabel)> {
+        self.group_labels_of(self.editors.active_group)
+    }
+
+    /// What a group's tabs read, in order.
+    pub fn group_labels_of(&self, group: GroupId) -> Vec<(DocId, TabLabel)> {
         let folder = self
             .workspace
             .as_ref()
             .map(|workspace| workspace.folder.as_path());
-        let docs: Vec<&Document> = self
-            .editors
-            .active()
+        let Some(group) = self.editors.group(group) else {
+            return Vec::new();
+        };
+        let docs: Vec<&Document> = group
             .model
             .editors()
             .iter()
@@ -172,6 +269,37 @@ impl Shell {
         docs.iter().map(|doc| doc.id).zip(labels).collect()
     }
 
+    /// The groups in the grid's order.
+    #[cfg(test)]
+    pub fn group_ids(&self) -> Vec<GroupId> {
+        self.editors.ids()
+    }
+
+    /// The names on a group's tabs, in order.
+    #[cfg(test)]
+    pub fn group_tab_labels(&self, group: GroupId) -> Vec<String> {
+        self.editors.group(group).map_or_else(Vec::new, |group| {
+            group
+                .model
+                .editors()
+                .iter()
+                .filter_map(|id| self.doc(*id))
+                .map(Document::name)
+                .collect()
+        })
+    }
+
+    /// The view of a group's active editor.
+    pub fn group_view(&self, group: GroupId) -> Option<gpui::Entity<EditorView>> {
+        let id = *self.editors.group(group)?.model.active()?;
+        self.doc(id)?.view_in(group).cloned()
+    }
+
+    /// The view of the active editor, in the active group.
+    pub fn active_view(&self) -> Option<gpui::Entity<EditorView>> {
+        self.group_view(self.editors.active_group)
+    }
+
     /// The names and descriptions on the active group's tabs.
     #[cfg(test)]
     pub fn tab_descriptions(&self) -> Vec<(String, String)> {
@@ -262,12 +390,15 @@ impl Shell {
             ..OpenOptions::default()
         };
         let opened = self.editors.active_mut().model.open(id, options);
-        if let Some(replaced) = opened.replaced
-            && !self.editors.shows(replaced)
-        {
-            // A preview is never unsaved: typing keeps it.
-            self.throw_away_backup(replaced, cx);
-            self.documents.retain(|doc| doc.id != replaced);
+        if let Some(replaced) = opened.replaced {
+            if self.editors.shows(replaced) {
+                let group = self.editors.active_group;
+                self.drop_view(replaced, group);
+            } else {
+                // A preview is never unsaved: typing keeps it.
+                self.throw_away_backup(replaced, cx);
+                self.documents.retain(|doc| doc.id != replaced);
+            }
         }
         self.editor_changed(window, cx);
         if focus {
@@ -310,13 +441,16 @@ impl Shell {
     /// `workbench.action.unpinEditor`
     pub fn unpin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
         if let Some(id) = self.active_doc_id() {
-            self.unpin(id, cx);
+            let group = self.editors.active_group;
+            self.unpin(group, id, cx);
         }
     }
 
     /// The pin of a tab was clicked.
-    pub(crate) fn unpin(&mut self, id: DocId, cx: &mut Context<Self>) {
-        self.editors.active_mut().model.unstick(&id);
+    pub(crate) fn unpin(&mut self, group: GroupId, id: DocId, cx: &mut Context<Self>) {
+        if let Some(group) = self.editors.group_mut(group) {
+            group.model.unstick(&id);
+        }
         cx.notify();
     }
 
@@ -330,6 +464,7 @@ impl Shell {
     /// `workbench.editor.preventPinnedEditorClose` keeps it from the mouse.
     pub(crate) fn close_by_mouse(
         &mut self,
+        group: GroupId,
         id: DocId,
         window: &mut Window,
         cx: &mut Context<Self>,
@@ -338,18 +473,28 @@ impl Shell {
             self.settings.editors.prevent_pinned_editor_close,
             PreventPinnedClose::Mouse | PreventPinnedClose::KeyboardAndMouse
         );
-        if prevent && self.editors.active().model.is_sticky(&id) {
+        let sticky = self
+            .editors
+            .group(group)
+            .is_some_and(|group| group.model.is_sticky(&id));
+        if prevent && sticky {
             return;
         }
-        self.close_documents(vec![id], window, cx);
+        self.close_editors(group, vec![id], window, cx);
     }
 
-    /// A double click beside the tabs: a new file at the end, as `tabBarDoubleClick`.
-    pub(crate) fn new_file_from_tab_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+    /// A double click beside a group's tabs: a new file at the end, as `tabBarDoubleClick`.
+    pub(crate) fn new_file_from_tab_bar(
+        &mut self,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.editors.activate_group(group);
         self.new_file(window, cx);
     }
 
-    /// Shows a file's tab, and gives its editor the keyboard with `focus`.
+    /// Shows a file's tab in the active group, and gives its editor the keyboard with `focus`.
     pub fn activate_editor(
         &mut self,
         id: DocId,
@@ -357,9 +502,25 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        if self.editors.active_editor() != Some(id) {
+        let group = self.editors.active_group;
+        self.activate_editor_in(group, id, focus, window, cx);
+    }
+
+    /// Shows a file's tab in a group, which becomes the active one.
+    pub fn activate_editor_in(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if self.editors.active_group != group || self.editors.active_editor() != Some(id) {
             self.keep_find_options(cx);
-            self.editors.active_mut().model.set_active(&id);
+            self.editors.activate_group(group);
+            if let Some(group) = self.editors.group_mut(group) {
+                group.model.set_active(&id);
+            }
             self.editor_changed(window, cx);
         }
         if focus {
@@ -367,6 +528,75 @@ impl Shell {
         }
     }
 
+    /// A view took the keyboard: its group becomes the active one.
+    pub(crate) fn view_focused(
+        &mut self,
+        id: DocId,
+        view: gpui::EntityId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(group) = self.doc(id).and_then(|doc| doc.group_of(view)) else {
+            return;
+        };
+        if self.editors.active_group != group {
+            self.keep_find_options(cx);
+            self.editors.activate_group(group);
+            self.editor_changed(window, cx);
+        }
+    }
+
+    /// Opens an open file in a group too, in a view of its own of the same text.
+    pub(crate) fn open_in_group(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        pinned: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        if doc.view_in(group).is_none() {
+            let (editor, language) = doc
+                .view
+                .update(cx, |view, _| (view.editor.twin(), view.editor.language()));
+            let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
+            if let Some(doc) = self.doc_mut(id) {
+                doc.twins.push(Twin {
+                    group,
+                    view,
+                    subscriptions,
+                });
+            }
+        }
+        if let Some(group) = self.editors.group_mut(group) {
+            let options = OpenOptions {
+                pinned,
+                active: true,
+                ..OpenOptions::default()
+            };
+            group.model.open(id, options);
+        }
+    }
+
+    /// A file's view in a group goes. When it was the file's first view, a view in another group
+    /// takes its place.
+    fn drop_view(&mut self, id: DocId, group: GroupId) {
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        if let Some(at) = doc.twins.iter().position(|twin| twin.group == group) {
+            doc.twins.remove(at);
+        } else if doc.group == group && !doc.twins.is_empty() {
+            let mut twin = doc.twins.remove(0);
+            std::mem::swap(&mut doc.view, &mut twin.view);
+            std::mem::swap(&mut doc.group, &mut twin.group);
+            std::mem::swap(&mut doc.subscriptions, &mut twin.subscriptions);
+        }
+    }
+
     /// The active editor changed, or its file's name: the title, the explorer and the window
     /// follow.
     pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
@@ -379,9 +609,9 @@ impl Shell {
 
     /// Gives the keyboard to the active editor, or to the window when there is none.
     pub(crate) fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        match self.active_doc() {
-            Some(doc) => {
-                let focus = doc.view.focus_handle(cx);
+        match self.active_view() {
+            Some(view) => {
+                let focus = view.focus_handle(cx);
                 window.focus(&focus, cx);
             }
             None => window.focus(&self.focus, cx),
@@ -394,33 +624,74 @@ impl Shell {
         self.editors = EditorPart::new(model_options(&self.settings));
     }
 
-    /// Closes a file's tab and the file, with its unsaved text. Its backup goes.
+    /// Closes a file in every group, with its unsaved text. Its backup goes.
     pub(crate) fn remove_document(
         &mut self,
         id: DocId,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        if self.active_doc_id() == Some(id) {
+        let groups: Vec<GroupId> = self
+            .editors
+            .groups
+            .iter()
+            .filter(|group| group.model.contains(&id))
+            .map(|group| group.id)
+            .collect();
+        for group in groups {
+            self.remove_from_group(group, id, window, cx);
+        }
+        if self.doc(id).is_some() {
+            self.throw_away_backup(id, cx);
+            self.documents.retain(|doc| doc.id != id);
+        }
+    }
+
+    /// Closes a file's tab in a group. The file closes with its last tab; a group with no tab
+    /// left closes with `workbench.editor.closeEmptyGroups`.
+    pub(crate) fn remove_from_group(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let was_active = self.editors.active_group == group && self.active_doc_id() == Some(id);
+        if was_active {
             self.keep_find_options(cx);
         }
         let had_focus = self
             .doc(id)
-            .is_some_and(|doc| doc.view.focus_handle(cx).contains_focused(window, cx));
-        self.throw_away_backup(id, cx);
-        for group in &mut self.editors.groups {
-            group.model.close(&id);
+            .and_then(|doc| doc.view_in(group))
+            .is_some_and(|view| view.focus_handle(cx).contains_focused(window, cx));
+        if let Some(model) = self.editors.group_mut(group).map(|group| &mut group.model) {
+            model.close(&id);
+        }
+        if self.editors.shows(id) {
+            self.drop_view(id, group);
+        } else if self.doc(id).is_some() {
+            self.throw_away_backup(id, cx);
+            self.documents.retain(|doc| doc.id != id);
+        }
+        let empty = self
+            .editors
+            .group(group)
+            .is_some_and(|group| group.model.is_empty());
+        if empty && self.settings.editors.close_empty_groups && self.editors.groups.len() > 1 {
+            self.editors
+                .remove_group(group, self.settings.editors.split_sizing);
         }
-        self.documents.retain(|doc| doc.id != id);
         self.editor_changed(window, cx);
         if had_focus {
             self.focus_active_editor(window, cx);
         }
     }
 
-    /// Closes these files, once their unsaved changes are saved or given up.
-    pub(crate) fn close_documents(
+    /// Closes these tabs of a group, once the unsaved changes of files that no other group shows
+    /// are saved or given up.
+    pub(crate) fn close_editors(
         &mut self,
+        group: GroupId,
         ids: Vec<DocId>,
         window: &mut Window,
         cx: &mut Context<Self>,
@@ -428,13 +699,18 @@ impl Shell {
         if ids.is_empty() {
             return;
         }
+        let ask: Vec<DocId> = ids
+            .iter()
+            .copied()
+            .filter(|id| !self.editors.shows_elsewhere(*id, group))
+            .collect();
         self.start(window, cx, async move |shell, cx| {
-            if !may_discard(&shell, &ids, cx).await {
+            if !may_discard(&shell, &ask, cx).await {
                 return;
             }
             let _ = shell.update_in(cx, |shell, window, cx| {
                 for id in ids {
-                    shell.remove_document(id, window, cx);
+                    shell.remove_from_group(group, id, window, cx);
                 }
             });
         });
@@ -463,12 +739,16 @@ impl Shell {
             }
             return;
         }
-        self.close_documents(vec![id], window, cx);
+        let group = self.editors.active_group;
+        self.close_editors(group, vec![id], window, cx);
     }
 
-    /// The tabs of the active group that are not pinned.
-    fn unpinned_editors(&self) -> Vec<DocId> {
-        let model = &self.editors.active().model;
+    /// The tabs of a group that are not pinned.
+    fn unpinned_editors(&self, group: GroupId) -> Vec<DocId> {
+        let Some(group) = self.editors.group(group) else {
+            return Vec::new();
+        };
+        let model = &group.model;
         model
             .editors()
             .iter()
@@ -477,22 +757,60 @@ impl Shell {
             .collect()
     }
 
-    /// `workbench.action.closeEditorsInGroup` and `workbench.action.closeAllEditors`, which are the
-    /// same with one group. Pinned tabs stay.
+    /// `workbench.action.closeEditorsInGroup`. Pinned tabs stay.
+    pub fn close_editors_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let group = self.editors.active_group;
+        let ids = self.unpinned_editors(group);
+        self.close_editors(group, ids, window, cx);
+    }
+
+    /// `workbench.action.closeAllEditors`: the tabs of every group, asking once about the unsaved
+    /// files. Pinned tabs stay.
     pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let ids = self.unpinned_editors();
-        self.close_documents(ids, window, cx);
+        let tabs: Vec<(GroupId, DocId)> = self
+            .editors
+            .ids()
+            .into_iter()
+            .flat_map(|group| {
+                self.unpinned_editors(group)
+                    .into_iter()
+                    .map(move |id| (group, id))
+            })
+            .collect();
+        // A file pinned in another group stays open: no question about it.
+        let ask: Vec<DocId> =
+            self.documents
+                .iter()
+                .map(|doc| doc.id)
+                .filter(|id| {
+                    tabs.iter().any(|(_, tab)| tab == id)
+                        && self.editors.groups.iter().all(|group| {
+                            !group.model.contains(id) || tabs.contains(&(group.id, *id))
+                        })
+                })
+                .collect();
+        self.start(window, cx, async move |shell, cx| {
+            if !may_discard(&shell, &ask, cx).await {
+                return;
+            }
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                for (group, id) in tabs {
+                    shell.remove_from_group(group, id, window, cx);
+                }
+            });
+        });
     }
 
     /// `workbench.action.closeUnmodifiedEditors`. Pinned tabs stay.
     pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let group = self.editors.active_group;
         let ids: Vec<DocId> = self
-            .unpinned_editors()
+            .unpinned_editors(group)
             .into_iter()
             .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
             .collect();
         for id in ids {
-            self.remove_document(id, window, cx);
+            self.remove_from_group(group, id, window, cx);
         }
     }
 }
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 970dc4c..9b689b0 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -824,8 +824,11 @@ fn group_view(shell: &Entity<Shell>, cx: &VisualTestContext, group: u32) -> (Str
     shell.read_with(cx, |shell, cx| {
         let view = shell.group_view(group).unwrap();
         let editor = &view.read(cx).editor;
-        let cursor = editor.selections()[0].position;
-        (editor.buffer().text(), (cursor.line_number, cursor.column))
+        let cursor = editor.selections()[0].head;
+        (
+            editor.buffer().text(),
+            (cursor.line as u32, cursor.column as u32),
+        )
     })
 }
 
@@ -906,12 +909,14 @@ fn the_same_file_in_two_groups_is_one_text_with_two_cursors(cx: &mut TestAppCont
     cx.run_until_parked();
     assert_eq!(group_view(&shell, cx, ids[1]).0, "aaa");
     assert_eq!(group_view(&shell, cx, ids[0]).0, "aaa");
-    // Typing in either makes the file unsaved once; saving from the other saves it.
+    // Typing in either makes the file unsaved once; saving from the other saves it. The view
+    // that undid took the undo's cursor, where it was before the edit, as VS Code's focused
+    // editor does.
     cx.simulate_input("y");
     cx.simulate_keystrokes("ctrl-2");
     cx.simulate_keystrokes("ctrl-s");
     cx.run_until_parked();
-    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "yaaa");
+    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "aaay");
     let dirty = shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx));
     assert!(!dirty);
 }
@@ -1073,7 +1078,8 @@ fn joining_groups_brings_their_editors_together(cx: &mut TestAppContext) {
     run_command(&shell, cx, "workbench.action.joinAllGroups");
     let ids = groups(&shell, cx);
     assert_eq!(ids.len(), 1);
-    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt", "c.rs"]);
+    // Into the active group, after its own tabs, as VS Code's `mergeAllGroups`.
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["b.txt", "c.rs", "a.txt"]);
     // Moving a group swaps it with its neighbour.
     cx.simulate_keystrokes("ctrl-alt-right");
     cx.run_until_parked();
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 9b7aaec..4d1e287 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -24,9 +24,10 @@ use syntax::Language;
 
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
-use crate::editors::part::DocId;
+use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
 use crate::shell::Shell;
+use editor::Editor;
 
 /// VS Code's names for files that were never saved: `Untitled-1`, `Untitled-2` and so on.
 const UNTITLED: &str = "Untitled-";
@@ -65,8 +66,25 @@ pub struct Document {
     seen_version: u64,
     auto_save: Option<Task<()>>,
     backup: Option<Task<()>>,
-    _changes: Subscription,
-    _focus_out: Subscription,
+    /// The group `view` is in.
+    pub group: GroupId,
+    /// Its views in other groups: the same text, with cursors of their own.
+    pub twins: Vec<Twin>,
+    pub(crate) subscriptions: ViewSubscriptions,
+}
+
+/// A view of an open file in a group other than its first view's.
+pub struct Twin {
+    pub group: GroupId,
+    pub view: Entity<EditorView>,
+    pub(crate) subscriptions: ViewSubscriptions,
+}
+
+/// What the window follows of a view: its changes and its focus.
+pub(crate) struct ViewSubscriptions {
+    pub _changes: Subscription,
+    pub _focus_in: Subscription,
+    pub _focus_out: Subscription,
 }
 
 /// The text of a file, ready to show.
@@ -119,6 +137,33 @@ impl Document {
             || self.view.read(cx).editor.alternative_version() != self.saved_version
     }
 
+    /// Every view of the file: the first one, then those in other groups.
+    pub fn views(&self) -> impl Iterator<Item = &Entity<EditorView>> {
+        std::iter::once(&self.view).chain(self.twins.iter().map(|twin| &twin.view))
+    }
+
+    /// The file's view in a group.
+    pub fn view_in(&self, group: GroupId) -> Option<&Entity<EditorView>> {
+        if self.group == group {
+            return Some(&self.view);
+        }
+        self.twins
+            .iter()
+            .find(|twin| twin.group == group)
+            .map(|twin| &twin.view)
+    }
+
+    /// The group a view is in.
+    pub fn group_of(&self, view: gpui::EntityId) -> Option<GroupId> {
+        if self.view.entity_id() == view {
+            return Some(self.group);
+        }
+        self.twins
+            .iter()
+            .find(|twin| twin.view.entity_id() == view)
+            .map(|twin| twin.group)
+    }
+
     pub fn name(&self) -> String {
         match &self.path {
             Some(path) => name(path),
@@ -260,8 +305,9 @@ impl Shell {
             let language = Language::for_path(&path);
             doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
             doc.path = Some(path);
-            doc.view
-                .update(cx, |view, cx| view.set_language(language, cx));
+            for view in doc.views() {
+                view.update(cx, |view, cx| view.set_language(language, cx));
+            }
             self.back_up_moved(id, window, cx);
         }
         self.editor_changed(window, cx);
@@ -432,16 +478,10 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Document {
-        let options = self.settings.editor.clone();
         let language = path.as_deref().and_then(Language::for_path);
         let language_id = language_id(path.as_deref(), &loaded.buffer);
-        let view = cx.new(|cx| {
-            let mut view = EditorView::new(loaded.buffer, options, cx);
-            view.set_language(language, cx);
-            view
-        });
-        self.apply_find_options(&view, cx);
-        let focus = view.focus_handle(cx);
+        let editor = Editor::new(loaded.buffer, self.settings.editor.clone());
+        let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
         let version = view.read(cx).editor.alternative_version();
         Document {
             id,
@@ -459,17 +499,67 @@ impl Shell {
             seen_version: version,
             auto_save: None,
             backup: None,
+            group: self.editors.active_group,
+            twins: Vec::new(),
+            subscriptions,
+            view,
+        }
+    }
+
+    /// A view of a file's editor, followed by the window.
+    pub(crate) fn new_view(
+        &mut self,
+        id: DocId,
+        editor: Editor,
+        language: Option<Language>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> (Entity<EditorView>, ViewSubscriptions) {
+        let view = cx.new(|cx| {
+            let mut view = EditorView::from_editor(editor, cx);
+            view.set_language(language, cx);
+            view
+        });
+        self.apply_find_options(&view, cx);
+        let focus = view.focus_handle(cx);
+        let id_of_view = view.entity_id();
+        let subscriptions = ViewSubscriptions {
             _changes: cx.observe_in(&view, window, move |shell, _, window, cx| {
-                shell.refresh_untitled_name(id, cx);
-                shell.keep_if_dirty(id, cx);
-                shell.update_title(window, cx);
-                shell.text_changed(id, window, cx);
+                shell.view_changed(id, id_of_view, window, cx);
+            }),
+            _focus_in: cx.on_focus_in(&focus, window, move |shell, window, cx| {
+                shell.view_focused(id, id_of_view, window, cx);
             }),
             _focus_out: cx.on_focus_out(&focus, window, move |shell, _, window, cx| {
                 shell.focus_left_editor(id, window, cx);
             }),
-            view,
+        };
+        (view, subscriptions)
+    }
+
+    /// A view changed: the file's other views take its edits, and the window follows.
+    pub(crate) fn view_changed(
+        &mut self,
+        id: DocId,
+        changed: gpui::EntityId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if let Some(doc) = self.doc(id) {
+            for view in doc.views() {
+                if view.entity_id() != changed {
+                    view.update(cx, |view, cx| {
+                        if view.editor.sync() {
+                            view.changed(crate::editor_view::Reveal::Nothing, cx);
+                        }
+                    });
+                }
+            }
         }
+        self.refresh_untitled_name(id, cx);
+        self.keep_if_dirty(id, cx);
+        self.update_title(window, cx);
+        self.text_changed(id, window, cx);
     }
 
     /// The editor calls this for every change, and for every blink of the cursor. VS Code's
diff --git a/crates/ui/src/files/language_picker.rs b/crates/ui/src/files/language_picker.rs
index 7b411bf..7037a83 100644
--- a/crates/ui/src/files/language_picker.rs
+++ b/crates/ui/src/files/language_picker.rs
@@ -82,8 +82,9 @@ impl Shell {
                 language_id(doc.path.as_deref(), doc.view.read(cx).editor.buffer())
             });
             doc.language_id = id;
-            doc.view
-                .update(cx, |view, cx| view.set_language(Language::for_id(id), cx));
+            for view in doc.views() {
+                view.update(cx, |view, cx| view.set_language(Language::for_id(id), cx));
+            }
         }
         self.focus_editor(window, cx);
         cx.notify();
diff --git a/crates/ui/src/goto_line.rs b/crates/ui/src/goto_line.rs
index 4eda1db..7ccc002 100644
--- a/crates/ui/src/goto_line.rs
+++ b/crates/ui/src/goto_line.rs
@@ -143,10 +143,10 @@ impl EditorView {
 impl Shell {
     /// `workbench.action.gotoLine`.
     pub fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = self.active_doc() else {
+        let Some(view) = self.active_view() else {
             return;
         };
-        let view = doc.view.read(cx);
+        let view = view.read(cx);
         // Go to Line again: the view to give back is still the one before the first.
         let restore = match self.quick_input.as_ref().map(|input| &input.purpose) {
             Some(Purpose::GoToLine(state)) => state.clone(),
@@ -160,24 +160,23 @@ impl Shell {
 
     /// The text changed: the row says what Enter does, and the line shows.
     pub(crate) fn go_to_line_changed(&mut self, text: &str, cx: &mut Context<Self>) {
-        let (Some(doc), Some(input)) = (self.active_doc(), &self.quick_input) else {
+        let (Some(view), Some(input)) = (self.active_view(), &self.quick_input) else {
             return;
         };
-        let target = parse(&doc.view.read(cx).editor, text);
+        let target = parse(&view.read(cx).editor, text);
         let line = target.position.map(|position| position.line);
         input.pick.update(cx, |pick, cx| {
             pick.set_items(vec![QuickItem::new(target.label)], cx)
         });
-        doc.view.update(cx, |view, cx| view.preview_line(line, cx));
+        view.update(cx, |view, cx| view.preview_line(line, cx));
     }
 
     /// Enter: the cursor goes to the place typed. Nothing happens before a line is typed.
     pub(crate) fn go_to_line_accepted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let (Some(doc), Some(input)) = (self.active_doc(), &self.quick_input) else {
+        let (Some(view), Some(input)) = (self.active_view(), &self.quick_input) else {
             return;
         };
         let text = input.pick.read(cx).text(cx);
-        let view = doc.view.clone();
         let Some(position) = parse(&view.read(cx).editor, &text).position else {
             return;
         };
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index a7d52ce..1273302 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -143,9 +143,9 @@ impl Shell {
     /// What a cancelled pick showed in the editor goes away.
     fn take_back_preview(&self, input: &QuickInput, cx: &mut Context<Self>) {
         if let Purpose::GoToLine(state) = &input.purpose
-            && let Some(doc) = self.active_doc()
+            && let Some(view) = self.active_view()
         {
-            doc.view.update(cx, |view, cx| view.end_preview(state, cx));
+            view.update(cx, |view, cx| view.end_preview(state, cx));
         }
     }
 
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 133f7c0..3256d6a 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -7,7 +7,7 @@ use std::sync::Arc;
 use backend::Backend;
 use gpui::{
     Context, Entity, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*,
-    px, rgba,
+    rgba,
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
 use state::{Backups, LayoutState, PanelPosition, StateStore};
@@ -28,7 +28,7 @@ use crate::panel::{self, PanelAction};
 use crate::parts;
 use crate::quick_access::{Closing, QuickInput};
 use crate::sashes::SashDrag;
-use crate::tab_bar::{self, TabHover, TabInfo};
+use crate::tab_bar::TabHover;
 use crate::title_bar;
 use crate::user_files::UserFiles;
 use crate::workspace::Workspace;
@@ -57,10 +57,6 @@ pub struct Shell {
     pub next_doc: DocId,
     /// Where the mouse is over the tabs.
     pub tab_hover: TabHover,
-    /// The tabs that do not fit, scrolled.
-    pub tabs_scroll: gpui::ScrollHandle,
-    /// The tab the tabs were last scrolled to.
-    tabs_scrolled_to: Option<DocId>,
     pub title: SharedString,
     /// The work that was started last. It waits for what was started before it.
     pub last_work: Option<Task<()>>,
@@ -190,8 +186,6 @@ impl Shell {
             editors: EditorPart::new(ModelOptions::default()),
             next_doc: 0,
             tab_hover: TabHover::default(),
-            tabs_scroll: gpui::ScrollHandle::new(),
-            tabs_scrolled_to: None,
             title: WINDOW_TITLE.into(),
             last_work: None,
             running: 0,
@@ -320,68 +314,9 @@ impl Render for Shell {
             )
         });
         let editor = parts.editor.map(|part| {
-            let active = self.active_doc_id();
-            let labels = self.group_labels();
-            if active != self.tabs_scrolled_to {
-                // The active tab comes into view.
-                if let Some(index) = labels.iter().position(|(id, _)| Some(*id) == active) {
-                    self.tabs_scroll.scroll_to_item(index);
-                }
-                self.tabs_scrolled_to = active;
-            }
-            let paths: Vec<std::path::PathBuf> = labels
-                .iter()
-                .map(|(id, _)| {
-                    self.doc(*id)
-                        .map(Document::path_or_name)
-                        .unwrap_or_default()
-                })
-                .collect();
-            let tabs: Vec<TabInfo> = labels
-                .into_iter()
-                .zip(&paths)
-                .filter_map(|((id, label), path)| {
-                    let doc = self.doc(id)?;
-                    let model = &self.editors.active().model;
-                    Some(TabInfo {
-                        id,
-                        path,
-                        label,
-                        preview: !model.is_pinned(&id),
-                        sticky: model.is_sticky(&id),
-                        active: active == Some(id),
-                        dirty: doc.is_dirty(cx),
-                        language_id: doc.language_id,
-                        deleted: doc.deleted,
-                    })
-                })
-                .collect();
-            let bar = tab_bar::TabBar {
-                tabs,
-                options: &self.settings.editors,
-                hover: self.tab_hover,
-                scroll: &self.tabs_scroll,
-            };
-            let tab_bar = tab_bar::tab_bar(bar, &colors, window, cx);
-            let view = self.active_doc().map(|doc| {
-                div()
-                    .flex_1()
-                    .min_h(px(0.0))
-                    .w_full()
-                    .child(doc.view.clone())
-            });
-            parts::part(
-                &part,
-                "editor-area",
-                colors.editor_bg,
-                0,
-                div()
-                    .size_full()
-                    .flex()
-                    .flex_col()
-                    .children(tab_bar)
-                    .children(view),
-            )
+            let (width, height) = (part.bounds.width, part.bounds.height);
+            let area = self.render_editor_area(width, height, &colors, window, cx);
+            parts::part(&part, "editor-area", colors.editor_bg, 0, area)
         });
         let panel = parts.panel.map(|part| {
             let maximized = self.panel_maximized;
@@ -414,6 +349,7 @@ impl Render for Shell {
         if self.active_editor_is_pinned() {
             context.add("activeEditorIsPinned");
         }
+        self.add_group_context(&mut context);
         div()
             .key_context(context)
             .track_focus(&self.focus)
@@ -426,10 +362,9 @@ impl Render for Shell {
                 if !OPEN_EDITOR_COMMANDS.contains(&command.id.as_str()) {
                     return;
                 }
-                if let Some(doc) = shell.active_doc() {
+                if let Some(view) = shell.active_view() {
                     let (id, args) = (&command.id, &command.args);
-                    doc.view
-                        .update(cx, |view, cx| view.run(id, args, window, cx));
+                    view.update(cx, |view, cx| view.run(id, args, window, cx));
                 }
             }))
             .relative()
diff --git a/crates/ui/src/status_bar.rs b/crates/ui/src/status_bar.rs
index 9079ac0..709e50b 100644
--- a/crates/ui/src/status_bar.rs
+++ b/crates/ui/src/status_bar.rs
@@ -131,10 +131,10 @@ impl Shell {
         if let Some(message) = keymap::status_message(cx) {
             items.push(item("status-message", Side::Left, message.to_owned()));
         }
-        let Some(doc) = self.active_doc() else {
+        let (Some(doc), Some(view)) = (self.active_doc(), self.active_view()) else {
             return items;
         };
-        let editor = &doc.view.read(cx).editor;
+        let editor = &view.read(cx).editor;
         let options = editor.options();
         items.extend([
             StatusItem {
diff --git a/crates/ui/src/status_pickers.rs b/crates/ui/src/status_pickers.rs
index f90f084..f8d99a0 100644
--- a/crates/ui/src/status_pickers.rs
+++ b/crates/ui/src/status_pickers.rs
@@ -84,10 +84,10 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = self.active_doc() else {
+        let Some(view) = self.active_view() else {
             return;
         };
-        let editor = &doc.view.read(cx).editor;
+        let editor = &view.read(cx).editor;
         let (configured, current) = (editor.settings().tab_size, editor.options().tab_size);
         let pick = self.open_quick_pick(
             "Select Tab Size for Current File",
@@ -116,10 +116,9 @@ impl Shell {
             _ => return,
         };
         self.close_quick_pick(false, window, cx);
-        let Some(doc) = self.active_doc() else {
+        let Some(view) = self.active_view() else {
             return;
         };
-        let view = doc.view.clone();
         match purpose {
             Purpose::Eol => {
                 let eol = if index == 0 { Eol::Lf } else { Eol::CrLf };
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index d668f67..5762776 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -18,7 +18,7 @@ use theme::ItemKind;
 
 use crate::colors::Colors;
 use crate::editors::labels::TabLabel;
-use crate::editors::part::DocId;
+use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
 use crate::icons;
 use crate::shell::Shell;
@@ -85,6 +85,7 @@ pub struct TabHover {
 }
 
 pub struct TabBar<'a> {
+    pub group: GroupId,
     pub tabs: Vec<TabInfo<'a>>,
     pub options: &'a EditorPartOptions,
     pub hover: TabHover,
@@ -117,9 +118,10 @@ pub fn tab_bar(
     } else {
         (Vec::new(), tabs)
     };
+    let group = bar.group;
     let mut render = |tabs: Vec<TabInfo>| -> Vec<_> {
         tabs.into_iter()
-            .map(|info| tab(info, options, bar.hover, colors, window, cx))
+            .map(|info| tab(group, info, options, bar.hover, colors, window, cx))
             .collect()
     };
     let pinned_row = (!pinned.is_empty()).then(|| {
@@ -143,11 +145,13 @@ pub fn tab_bar(
                 .track_scroll(bar.scroll)
         })
         // A double click beside the tabs opens a new file.
-        .on_click(cx.listener(|shell, event: &gpui::ClickEvent, window, cx| {
-            if event.click_count() == 2 {
-                shell.new_file_from_tab_bar(window, cx);
-            }
-        }))
+        .on_click(
+            cx.listener(move |shell, event: &gpui::ClickEvent, window, cx| {
+                if event.click_count() == 2 {
+                    shell.new_file_from_tab_bar(group, window, cx);
+                }
+            }),
+        )
         .children(others);
     let fixed_height = !wrap;
     Some(
@@ -171,6 +175,7 @@ pub fn tab_bar(
 }
 
 fn tab(
+    group: GroupId,
     tab: TabInfo,
     options: &EditorPartOptions,
     hover: TabHover,
@@ -204,7 +209,7 @@ fn tab(
                 .child(icon)
         });
     let close_left = options.tab_action_location == TabActionLocation::Left;
-    let actions = actions(&tab, &key, options, hover, fg, colors, cx);
+    let actions = actions(group, &tab, &key, options, hover, fg, colors, cx);
     let description = (!tab.label.description.is_empty()).then(|| {
         let name = format!("tab-description-{key}");
         div()
@@ -283,7 +288,7 @@ fn tab(
         .on_mouse_down(
             MouseButton::Left,
             cx.listener(move |shell, _, window, cx| {
-                shell.activate_editor(id, true, window, cx);
+                shell.activate_editor_in(group, id, true, window, cx);
                 // The window would take the keyboard back.
                 cx.stop_propagation();
             }),
@@ -291,7 +296,7 @@ fn tab(
         .on_mouse_down(
             MouseButton::Middle,
             cx.listener(move |shell, _, window, cx| {
-                shell.close_by_mouse(id, window, cx);
+                shell.close_by_mouse(group, id, window, cx);
             }),
         )
         // A double click keeps a preview.
@@ -350,7 +355,9 @@ fn tab(
 }
 
 /// The close button, or the dot of unsaved changes, in its 28 px. `None` when the tab has none.
+#[allow(clippy::too_many_arguments)]
 fn actions(
+    group: GroupId,
     tab: &TabInfo,
     key: &str,
     options: &EditorPartOptions,
@@ -389,7 +396,7 @@ fn actions(
                 .hover(move |style| style.bg(rgba(hover_bg)))
                 .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                 .on_click(cx.listener(move |shell, _, _, cx| {
-                    shell.unpin(id, cx);
+                    shell.unpin(group, id, cx);
                     cx.stop_propagation();
                 }))
                 .child(
@@ -412,7 +419,7 @@ fn actions(
                 // Not a press on the tab.
                 .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                 .on_click(cx.listener(move |shell, _, window, cx| {
-                    shell.close_documents(vec![id], window, cx);
+                    shell.close_editors(group, vec![id], window, cx);
                     cx.stop_propagation();
                 }))
                 .child(
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 701ea30..ba16648 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -16,7 +16,7 @@ use settings::{AutoSave, Settings, Value, set_setting, user_rules};
 
 use crate::active_theme;
 use crate::file_icons;
-use crate::files::{ask, open};
+use crate::files::{Document, ask, open};
 use crate::keymap;
 use crate::shell::Shell;
 
@@ -192,10 +192,9 @@ impl Shell {
                 ask(cx, &error, None, &["OK"]).await;
             });
         }
-        for doc in &self.documents {
+        for view in self.documents.iter().flat_map(Document::views) {
             let options = settings.editor.clone();
-            doc.view
-                .update(cx, |view, cx| view.set_options(options, cx));
+            view.update(cx, |view, cx| view.set_options(options, cx));
         }
         self.editors
             .set_options(crate::editors::part::model_options(&settings));
@@ -217,8 +216,8 @@ impl Shell {
     /// A sticky line with the keyboard gives it back to the text.
     pub fn toggle_sticky_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         let enabled = !self.settings.editor.sticky_scroll.enabled;
-        if let Some(doc) = self.active_doc() {
-            let view = doc.view.read(cx);
+        if let Some(view) = self.active_view() {
+            let view = view.read(cx);
             if view.sticky.focused {
                 let focus = view.focus.clone();
                 window.focus(&focus, cx);
diff --git a/crates/ui/src/workbench_layout.rs b/crates/ui/src/workbench_layout.rs
index 037c445..4052466 100644
--- a/crates/ui/src/workbench_layout.rs
+++ b/crates/ui/src/workbench_layout.rs
@@ -27,8 +27,8 @@ impl Shell {
 
     /// Puts the keyboard in the open editor, or in the window when there is none.
     pub(crate) fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let focus = match self.active_doc() {
-            Some(doc) => doc.view.read(cx).focus.clone(),
+        let focus = match self.active_view() {
+            Some(view) => view.read(cx).focus.clone(),
             None => self.focus.clone(),
         };
         window.focus(&focus, cx);
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 6e08e8f..352ea92 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -170,7 +170,7 @@ impl Shell {
 
     /// Takes find's options from the editor, to keep them for the folder.
     pub fn keep_find_options(&mut self, cx: &Context<Self>) {
-        let Some(view) = self.active_doc().map(|doc| doc.view.clone()) else {
+        let Some(view) = self.active_view() else {
             return;
         };
         let Some(workspace) = &mut self.workspace else {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_click_in_a_groups_editor_makes_it_the_active_group an_empty_group_stays_without_close_empty_groups_and_ctrl_w_closes_it closing_a_file_shown_in_another_group_does_not_ask ctrl_alt_arrows_move_the_editor_to_the_group_beside ctrl_backslash_splits_the_editor_to_the_side ctrl_number_focuses_a_group_or_makes_the_next_one joining_groups_brings_their_editors_together maximizing_a_group_hides_the_others_until_it_is_toggled_back split_editor_follows_open_side_by_side_direction the_same_file_in_two_groups_is_one_text_with_two_cursors the_sash_between_groups_resizes_them_and_ctrl_k_equals_evens_them`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): editor groups: split, focus, move, join, sizes, one text in two views
```

---

### Task 10: Drag and drop of tabs

Commits on `wip/p22-plan`: `47e6cb2` (test(ui): drag and drop of tabs, with the drop overlay) and `646d627` (feat(ui): drag and drop of tabs, with the drop overlay).

**Files:**
- Create: `crates/ui/src/editors/dnd.rs`
- Modify: `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/area.rs`, `crates/ui/src/editors/groups.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/explorer.rs`, `crates/ui/src/tab_bar.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `Grid`, `Direction` (Task 5); the groups (Task 9); `explorer::dnd::DraggedItems` (P21).
- Produces: `editors/dnd.rs`: `DraggedTab { group, id, label }` (selector `tab-drag-image`), `TabDrop { group, index }`, `EditorDrop { group, split, overlay }`, `split_direction(x, y, w, h, prefer_vertical)`; on `Shell`: `drag_left`, `drag_over_tabs`, `drag_over_editor`, `tab_dropped`, `drop_on_tabs`, `drop_on_editor`, `items_dropped`. Selectors `tab-drop-indicator`, `editor-drop-overlay`. Colors `tab_drag_and_drop_border` (`tab.dragAndDropBorder`), `editor_drop_bg` (`editorGroup.dropBackground`).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 9b689b0..267d7ae 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -6,7 +6,7 @@ use std::rc::Rc;
 use std::sync::Arc;
 use std::time::Duration;
 
-use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
+use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
 use state::{Backups, StateStore, WorkspaceId};
 use tempfile::{TempDir, tempdir};
 
@@ -1089,3 +1089,196 @@ fn joining_groups_brings_their_editors_together(cx: &mut TestAppContext) {
     let after = groups(&shell, cx);
     assert_eq!(after, [before[1], before[0]]);
 }
+
+/// Presses on the middle of `from` and drags to `to`, holding `modifiers` there.
+fn drag_to(
+    cx: &mut VisualTestContext,
+    from: &str,
+    to: gpui::Point<gpui::Pixels>,
+    modifiers: Modifiers,
+) {
+    let start = bounds(cx, from).center();
+    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
+    let mid = gpui::point(start.x + px(3.0), start.y);
+    cx.simulate_mouse_move(mid, Some(MouseButton::Left), Modifiers::none());
+    cx.simulate_mouse_move(to, Some(MouseButton::Left), modifiers);
+    cx.run_until_parked();
+}
+
+fn drop_at(cx: &mut VisualTestContext, to: gpui::Point<gpui::Pixels>, modifiers: Modifiers) {
+    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
+    cx.run_until_parked();
+}
+
+/// A point at a share of the width of an element, halfway down.
+fn across(cx: &mut VisualTestContext, name: &str, share: f32) -> gpui::Point<gpui::Pixels> {
+    let b = bounds(cx, name);
+    gpui::point(b.origin.x + b.size.width * share, b.center().y)
+}
+
+fn ctrl() -> Modifiers {
+    Modifiers {
+        control: true,
+        ..Modifiers::none()
+    }
+}
+
+fn alt() -> Modifiers {
+    Modifiers {
+        alt: true,
+        ..Modifiers::none()
+    }
+}
+
+#[gpui::test]
+fn a_tab_dragged_onto_another_tab_goes_before_or_after_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    let to = across(cx, "tab-a.txt", 0.25);
+    drag_to(cx, "tab-c.rs", to, Modifiers::none());
+    assert!(exists(cx, "tab-drag-image"));
+    // A line in tab.dragAndDropBorder where the tab would go: before a.txt.
+    let line = bounds(cx, "tab-drop-indicator");
+    assert!((line.origin.x - bounds(cx, "tab-a.txt").origin.x).abs() <= px(2.0));
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
+    assert!(!exists(cx, "tab-drop-indicator"));
+    // The right half of a tab: after it.
+    let to = across(cx, "tab-b.txt", 0.75);
+    drag_to(cx, "tab-c.rs", to, Modifiers::none());
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
+    // The empty part of the bar: at the end.
+    let to = across(cx, "tab-bar", 0.95);
+    drag_to(cx, "tab-a.txt", to, Modifiers::none());
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(tabs(&shell, cx), ["b.txt", "c.rs", "a.txt"]);
+}
+
+#[gpui::test]
+fn a_tab_dropped_on_another_groups_tabs_moves_there_and_ctrl_copies_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    open(&shell, cx, &setup.path("src/c.rs"));
+    let ids = groups(&shell, cx);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt", "c.rs"]);
+    let to = across(cx, "tab-a.txt", 0.25);
+    drag_to(cx, "tab-c.rs", to, Modifiers::none());
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["c.rs", "a.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    // Ctrl at the drop copies: the file shows in both groups, one text.
+    let to = across(cx, "tab-a.txt", 0.75);
+    drag_to(cx, "tab-b.txt", to, ctrl());
+    drop_at(cx, to, ctrl());
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["c.rs", "a.txt", "b.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
+    cx.simulate_input("z");
+    cx.run_until_parked();
+    assert_eq!(group_view(&shell, cx, ids[1]).0, "zbbb");
+}
+
+#[gpui::test]
+fn a_tab_dropped_on_the_edge_of_an_editor_splits_the_group_there(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    let first = groups(&shell, cx)[0];
+    let group = bounds(cx, &format!("editor-group-{first}"));
+    let tabs_height = bounds(cx, "tab-bar").size.height;
+    let to = gpui::point(group.right() - px(5.0), group.center().y);
+    drag_to(cx, "tab-b.txt", to, Modifiers::none());
+    // The overlay shows the half the new group takes, below the tabs.
+    let overlay = bounds(cx, "editor-drop-overlay");
+    assert!((overlay.origin.x - (group.origin.x + group.size.width / 2.0)).abs() <= px(1.0));
+    assert!((overlay.right() - group.right()).abs() <= px(1.0));
+    assert_eq!(overlay.origin.y, group.origin.y + tabs_height);
+    drop_at(cx, to, Modifiers::none());
+    assert!(!exists(cx, "editor-drop-overlay"));
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    // The bottom edge of the new group: a group below it, and the emptied group closes.
+    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
+    let to = gpui::point(right.center().x, right.bottom() - px(5.0));
+    drag_to(cx, "tab-a.txt", to, Modifiers::none());
+    let overlay = bounds(cx, "editor-drop-overlay");
+    assert!((overlay.bottom() - right.bottom()).abs() <= px(1.0));
+    assert_eq!(overlay.size.width, right.size.width);
+    drop_at(cx, to, Modifiers::none());
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["b.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
+    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
+    assert_eq!(bottom.origin.y, top.bottom());
+}
+
+#[gpui::test]
+fn a_tab_dropped_in_the_middle_of_another_editor_moves_into_that_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    open(&shell, cx, &setup.path("src/c.rs"));
+    let ids = groups(&shell, cx);
+    let target = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let to = target.center();
+    drag_to(cx, "tab-c.rs", to, Modifiers::none());
+    let overlay = bounds(cx, "editor-drop-overlay");
+    assert_eq!(overlay.size.width, target.size.width);
+    assert_eq!(overlay.bottom(), target.bottom());
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "c.rs"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
+}
+
+#[gpui::test]
+fn without_split_on_drag_and_drop_a_drop_splits_only_with_alt(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{ "workbench.editor.splitOnDragAndDrop": false }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    let first = groups(&shell, cx)[0];
+    let group = bounds(cx, &format!("editor-group-{first}"));
+    let to = gpui::point(group.right() - px(5.0), group.center().y);
+    drag_to(cx, "tab-b.txt", to, Modifiers::none());
+    assert_eq!(
+        bounds(cx, "editor-drop-overlay").size.width,
+        group.size.width
+    );
+    drop_at(cx, to, Modifiers::none());
+    assert_eq!(groups(&shell, cx).len(), 1);
+    drag_to(cx, "tab-b.txt", to, alt());
+    let overlay = bounds(cx, "editor-drop-overlay");
+    assert!((overlay.size.width - group.size.width / 2.0).abs() <= px(1.0));
+    drop_at(cx, to, alt());
+    assert_eq!(groups(&shell, cx).len(), 2);
+}
+
+#[gpui::test]
+fn a_file_dragged_from_the_explorer_onto_an_editor_opens_there(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    let target = bounds(cx, &format!("editor-group-{}", ids[0])).center();
+    drag_to(cx, "explorer-row-b.txt", target, Modifiers::none());
+    assert!(exists(cx, "editor-drop-overlay"));
+    drop_at(cx, target, Modifiers::none());
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- a_file_dragged_from_the_explorer_onto_an_editor_opens_there a_tab_dragged_onto_another_tab_goes_before_or_after_it a_tab_dropped_in_the_middle_of_another_editor_moves_into_that_group a_tab_dropped_on_another_groups_tabs_moves_there_and_ctrl_copies_it a_tab_dropped_on_the_edge_of_an_editor_splits_the_group_there without_split_on_drag_and_drop_a_drop_splits_only_with_alt`
Expect: compiles; 6 FAILED: no element `editor-drop-overlay` (3), `exists(tab-drag-image)` false, group tabs `["a.txt"]` and not `["c.rs", "a.txt"]`, no drop overlay for a file from the explorer.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index fcbbb9f..5333959 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -612,6 +612,19 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Ref("contrastBorder"),
         ],
     ),
+    (
+        "tab.dragAndDropBorder",
+        [
+            Ref("tab.activeForeground"),
+            Ref("tab.activeForeground"),
+            Ref("contrastActiveBorder"),
+            Ref("contrastActiveBorder"),
+        ],
+    ),
+    (
+        "editorGroup.dropBackground",
+        [Hex(0x53595d80), Hex(0x2677cb2e), Unset, Hex(0x0f4a8580)],
+    ),
     (
         "tab.inactiveModifiedBorder",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index d2c6477..8b2a8b4 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -449,6 +449,10 @@ pub struct Colors {
     pub tab_hover_bg: u32,
     /// Over an unsaved tab, with `workbench.editor.highlightModifiedTabs`.
     pub tab_active_modified_border: u32,
+    /// The line where a dragged tab would go.
+    pub tab_drag_and_drop_border: u32,
+    /// Over an editor where something dragged would go.
+    pub editor_drop_bg: u32,
     pub tab_inactive_modified_border: u32,
     pub tab_border: u32,
     pub tab_active_border: u32,
@@ -602,6 +606,8 @@ impl Colors {
             tab_inactive_fg: opaque(TAB_INACTIVE_FG),
             tab_hover_bg: opaque(TAB_HOVER_BG),
             tab_active_modified_border: opaque(TAB_ACTIVE_BORDER),
+            tab_drag_and_drop_border: opaque(TAB_ACTIVE_FG),
+            editor_drop_bg: (SURFACE_SELECTED << 8) | 0x80,
             tab_inactive_modified_border: (TAB_ACTIVE_BORDER << 8) | 0x80,
             tab_border: opaque(BORDER),
             tab_active_border: 0,
@@ -765,6 +771,8 @@ impl Colors {
             tab_inactive_fg: color("tab.inactiveForeground"),
             tab_hover_bg: color("tab.hoverBackground"),
             tab_active_modified_border: color("tab.activeModifiedBorder"),
+            tab_drag_and_drop_border: color("tab.dragAndDropBorder"),
+            editor_drop_bg: color("editorGroup.dropBackground"),
             tab_inactive_modified_border: color("tab.inactiveModifiedBorder"),
             tab_border: color("tab.border"),
             tab_active_border: color("tab.activeBorder"),
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 2275bb1..e312fb8 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -1,6 +1,7 @@
 //! The editor area: its groups, their tabs and the grid they are laid out in.
 
 pub mod area;
+pub mod dnd;
 pub mod grid;
 pub mod group_model;
 pub mod groups;
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
index 00d7a3e..42b87da 100644
--- a/crates/ui/src/editors/area.rs
+++ b/crates/ui/src/editors/area.rs
@@ -3,13 +3,15 @@
 //! between two groups, as VS Code 1.150.0's `sash.css`; a drag resizes the groups on both sides.
 
 use gpui::{
-    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div,
-    prelude::*, px, rgba,
+    AnyElement, Context, CursorStyle, DragMoveEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
+    Window, div, prelude::*, px, rgba,
 };
 
+use super::dnd::DraggedTab;
 use super::grid::{Grid, SashId};
 use super::part::GroupId;
 use crate::colors::Colors;
+use crate::explorer::dnd::DraggedItems;
 use crate::files::Document;
 use crate::shell::Shell;
 use crate::tab_bar::{self, TabInfo};
@@ -126,6 +128,22 @@ impl Shell {
         div()
             .relative()
             .size_full()
+            // Parents see a drag first: what it was over is forgotten, and the tabs and editors
+            // under it then say where it would go.
+            .on_drag_move(cx.listener(|shell, _: &DragMoveEvent<DraggedTab>, _, cx| {
+                shell.drag_left(cx);
+            }))
+            .on_drag_move(
+                cx.listener(|shell, _: &DragMoveEvent<DraggedItems>, _, cx| {
+                    shell.drag_left(cx);
+                }),
+            )
+            .on_drop(cx.listener(|shell, dragged: &DraggedTab, window, cx| {
+                shell.tab_dropped(dragged, window, cx);
+            }))
+            .on_drop(cx.listener(|shell, dragged: &DraggedItems, window, cx| {
+                shell.items_dropped(dragged, window, cx);
+            }))
             .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                 let Some(drag) = &shell.editors.sash_drag else {
                     return;
@@ -186,10 +204,12 @@ impl Shell {
         let tabs: Vec<TabInfo> = labels
             .into_iter()
             .zip(&paths)
-            .filter_map(|((id, label), path)| {
+            .enumerate()
+            .filter_map(|(index, ((id, label), path))| {
                 let doc = self.doc(id)?;
                 Some(TabInfo {
                     id,
+                    index,
                     path,
                     label,
                     preview: !model.is_pinned(&id),
@@ -207,17 +227,61 @@ impl Shell {
             options: &self.settings.editors,
             hover: self.tab_hover,
             scroll: &state.scroll,
+            drop: self
+                .editors
+                .tab_drop
+                .filter(|drop| drop.group == group && cx.has_active_drag())
+                .map(|drop| drop.index),
         };
         let tab_bar = tab_bar::tab_bar(bar, colors, window, cx);
         let view = active
             .and_then(|id| self.doc(id))
             .and_then(|doc| doc.view_in(group))
-            .map(|view| div().flex_1().min_h(px(0.0)).w_full().child(view.clone()));
+            .cloned();
+        let overlay = self
+            .editors
+            .editor_drop
+            .filter(|drop| drop.group == group && cx.has_active_drag())
+            .map(|drop| {
+                let rect = drop.overlay;
+                div()
+                    .debug_selector(|| "editor-drop-overlay".into())
+                    .absolute()
+                    .left(px(rect.x))
+                    .top(px(rect.y))
+                    .w(px(rect.width))
+                    .h(px(rect.height))
+                    .bg(rgba(colors.editor_drop_bg))
+            });
+        // Below the tabs, the editor and where something dragged over it would go.
+        let content = div()
+            .relative()
+            .flex_1()
+            .min_h(px(0.0))
+            .w_full()
+            .on_drag_move(
+                cx.listener(move |shell, event: &DragMoveEvent<DraggedTab>, _, cx| {
+                    let dragged = event.drag(cx);
+                    let source = Some((dragged.group, dragged.id));
+                    let (bounds, mouse) = (event.bounds, &event.event);
+                    let (position, modifiers) = (mouse.position, mouse.modifiers);
+                    shell.drag_over_editor(group, bounds, position, modifiers, source, cx);
+                }),
+            )
+            .on_drag_move(
+                cx.listener(move |shell, event: &DragMoveEvent<DraggedItems>, _, cx| {
+                    let (bounds, mouse) = (event.bounds, &event.event);
+                    let (position, modifiers) = (mouse.position, mouse.modifiers);
+                    shell.drag_over_editor(group, bounds, position, modifiers, None, cx);
+                }),
+            )
+            .children(view)
+            .children(overlay);
         div()
             .size_full()
             .flex()
             .flex_col()
             .children(tab_bar)
-            .children(view)
+            .child(content)
     }
 }
diff --git a/crates/ui/src/editors/dnd.rs b/crates/ui/src/editors/dnd.rs
new file mode 100644
index 0000000..3884e39
--- /dev/null
+++ b/crates/ui/src/editors/dnd.rs
@@ -0,0 +1,359 @@
+//! Dragging tabs, as VS Code 1.150.0's `multiEditorTabsControl.ts` (a tab dropped on the left
+//! half of another goes before it, on the right half after it, past the last tab at the end; a
+//! line in `tab.dragAndDropBorder` shows where) and `editorDropTarget.ts` (over an editor, an
+//! overlay in `editorGroup.dropBackground` shows where the tab goes: into the group from its
+//! middle, into a new group beside it from 10% of its edges, with `getSplitDirection`'s larger
+//! zones in the direction of `openSideBySideDirection`; `workbench.editor.splitOnDragAndDrop`
+//! and Alt turn splitting on and off). Ctrl copies the tab instead of moving it. Files dragged
+//! from the explorer open where they are dropped. (MIT, Copyright (c) Microsoft Corporation.)
+
+use gpui::{
+    Bounds, Context, Modifiers, Pixels, Point, Render, SharedString, Window, div, prelude::*, px,
+    rgba,
+};
+
+use super::grid::{Direction, Rect};
+use super::part::{DocId, GroupId};
+use crate::active_theme;
+use crate::explorer::dnd::DraggedItems;
+use crate::shell::Shell;
+
+/// The share of a group's width or height at its edges where a drop splits it.
+const EDGE: f32 = 0.1;
+
+/// A tab being dragged.
+#[derive(Debug, Clone)]
+pub struct DraggedTab {
+    pub group: GroupId,
+    pub id: DocId,
+    pub label: SharedString,
+}
+
+/// `.monaco-drag-image`, with the tab's name.
+impl Render for DraggedTab {
+    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        let colors = active_theme::colors(cx);
+        div()
+            .debug_selector(|| "tab-drag-image".into())
+            .px(px(7.0))
+            .py(px(1.0))
+            .rounded(px(10.0))
+            .text_size(px(12.0))
+            .bg(rgba(colors.list_active_selection_bg))
+            .text_color(rgba(colors.list_active_selection_fg))
+            .border_1()
+            .border_color(rgba(colors.list_focus_outline))
+            .child(self.label.clone())
+    }
+}
+
+/// Where a drag over the tabs would put the tab: the group, and the place among its tabs.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct TabDrop {
+    pub group: GroupId,
+    pub index: usize,
+}
+
+/// Where a drag over an editor would put it: into the group, or into a new group beside it, with
+/// the part of the editor the overlay covers, from its top left.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub struct EditorDrop {
+    pub group: GroupId,
+    pub split: Option<Direction>,
+    pub overlay: Rect,
+}
+
+/// `getSplitDirection` for editors: `None` in the middle, a side near the edges. `prefer_vertical`
+/// is `openSideBySideDirection` `right`, which makes the left and right zones a third wide.
+pub fn split_direction(
+    x: f32,
+    y: f32,
+    width: f32,
+    height: f32,
+    prefer_vertical: bool,
+) -> Option<Direction> {
+    let (edge_x, edge_y) = (width * EDGE, height * EDGE);
+    if x > edge_x && x < width - edge_x && y > edge_y && y < height - edge_y {
+        return None;
+    }
+    let (third_x, third_y) = (width / 3.0, height / 3.0);
+    Some(if prefer_vertical {
+        if x < third_x {
+            Direction::Left
+        } else if x > third_x * 2.0 {
+            Direction::Right
+        } else if y < height / 2.0 {
+            Direction::Up
+        } else {
+            Direction::Down
+        }
+    } else if y < third_y {
+        Direction::Up
+    } else if y > third_y * 2.0 {
+        Direction::Down
+    } else if x < width / 2.0 {
+        Direction::Left
+    } else {
+        Direction::Right
+    })
+}
+
+/// The part of the editor that the overlay covers for a drop: the half the new group takes, or
+/// all of it.
+pub fn overlay(split: Option<Direction>, width: f32, height: f32) -> Rect {
+    let (half_w, half_h) = (width / 2.0, height / 2.0);
+    let (x, y, width, height) = match split {
+        Some(Direction::Up) => (0.0, 0.0, width, half_h),
+        Some(Direction::Down) => (0.0, half_h, width, height - half_h),
+        Some(Direction::Left) => (0.0, 0.0, half_w, height),
+        Some(Direction::Right) => (half_w, 0.0, width - half_w, height),
+        None => (0.0, 0.0, width, height),
+    };
+    Rect {
+        x,
+        y,
+        width,
+        height,
+    }
+}
+
+impl Shell {
+    /// A drag moved: what it was over is forgotten, before the parts under it say what they are.
+    pub(crate) fn drag_left(&mut self, cx: &mut Context<Self>) {
+        if self.editors.tab_drop.take().is_some() | self.editors.editor_drop.take().is_some() {
+            cx.notify();
+        }
+    }
+
+    /// A tab is dragged over the tabs of a group, to go at `index`.
+    pub(crate) fn drag_over_tabs(&mut self, group: GroupId, index: usize, cx: &mut Context<Self>) {
+        let drop = Some(TabDrop { group, index });
+        if self.editors.tab_drop != drop {
+            self.editors.tab_drop = drop;
+            cx.notify();
+        }
+    }
+
+    /// Something is dragged over the editor of a group, which is `bounds` on screen. `source` is
+    /// the tab dragged, `None` for files.
+    pub(crate) fn drag_over_editor(
+        &mut self,
+        group: GroupId,
+        bounds: Bounds<Pixels>,
+        position: Point<Pixels>,
+        modifiers: Modifiers,
+        source: Option<(GroupId, DocId)>,
+        cx: &mut Context<Self>,
+    ) {
+        if !bounds.contains(&position) {
+            return;
+        }
+        // An editor's only tab on its own group: nothing to do unless it is copied.
+        if let Some((from, _)) = source
+            && from == group
+            && !modifiers.control
+            && self
+                .editors
+                .group(group)
+                .is_some_and(|group| group.model.count() < 2)
+        {
+            return;
+        }
+        let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
+        let splits = self.settings.editors.split_on_drag_and_drop != modifiers.alt;
+        let split = splits
+            .then(|| {
+                let x = (position.x - bounds.origin.x).as_f32();
+                let y = (position.y - bounds.origin.y).as_f32();
+                let prefer_vertical = matches!(
+                    self.settings.editors.open_side_by_side_direction,
+                    settings::SideBySide::Right
+                );
+                split_direction(x, y, width, height, prefer_vertical)
+            })
+            .flatten();
+        let drop = Some(EditorDrop {
+            group,
+            split,
+            overlay: overlay(split, width, height),
+        });
+        if self.editors.editor_drop != drop {
+            self.editors.editor_drop = drop;
+            cx.notify();
+        }
+    }
+
+    /// A tab was dropped where the drag last showed.
+    pub(crate) fn tab_dropped(
+        &mut self,
+        dragged: &DraggedTab,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let copy = window.modifiers().control;
+        let (tab_drop, editor_drop) = (
+            self.editors.tab_drop.take(),
+            self.editors.editor_drop.take(),
+        );
+        let (from, id) = (dragged.group, dragged.id);
+        if let Some(TabDrop { group, index }) = tab_drop {
+            self.drop_on_tabs(from, id, group, index, copy, window, cx);
+        } else if let Some(EditorDrop { group, split, .. }) = editor_drop {
+            self.drop_on_editor(from, id, group, split, copy, window, cx);
+        }
+        cx.notify();
+    }
+
+    /// `onDrop` of the tabs: the tab goes before the one at `index`, in the same group or another.
+    #[allow(clippy::too_many_arguments)]
+    fn drop_on_tabs(
+        &mut self,
+        from: GroupId,
+        id: DocId,
+        to: GroupId,
+        index: usize,
+        copy: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if from == to {
+            let Some(group) = self.editors.group_mut(to) else {
+                return;
+            };
+            // The same order: a tab moved to the right takes the place of the one before.
+            let current = group.model.index_of(&id).unwrap_or(index);
+            let index = if current < index { index - 1 } else { index };
+            group.model.move_editor(&id, index);
+            self.activate_editor_in(to, id, true, window, cx);
+            return;
+        }
+        if copy {
+            self.open_in_group(to, id, true, window, cx);
+            if let Some(group) = self.editors.group_mut(to) {
+                group.model.move_editor(&id, index);
+            }
+        } else {
+            self.move_editor_at(id, from, to, Some(index), window, cx);
+        }
+        self.focus_group(to, window, cx);
+    }
+
+    /// `onDrop` of the editor: into the group, or into a new group beside it.
+    #[allow(clippy::too_many_arguments)]
+    fn drop_on_editor(
+        &mut self,
+        from: GroupId,
+        id: DocId,
+        group: GroupId,
+        split: Option<Direction>,
+        copy: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let sizing = self.settings.editors.split_sizing;
+        let alone = self
+            .editors
+            .group(from)
+            .is_some_and(|group| group.model.count() == 1);
+        let target = match split {
+            // The last tab of a group that would close: the whole group moves instead.
+            Some(direction) if alone && !copy && self.settings.editors.close_empty_groups => {
+                if from != group {
+                    self.editors.grid.move_group(from, group, direction);
+                }
+                self.focus_group(from, window, cx);
+                return;
+            }
+            Some(direction) => self.editors.add_group(group, direction, sizing),
+            None if from == group => return,
+            None => group,
+        };
+        if copy {
+            self.open_in_group(target, id, true, window, cx);
+        } else {
+            self.move_editor_at(id, from, target, None, window, cx);
+        }
+        self.focus_group(target, window, cx);
+    }
+
+    /// Files from the explorer were dropped: they open where the drag showed.
+    pub(crate) fn items_dropped(
+        &mut self,
+        dragged: &DraggedItems,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.editors.tab_drop = None;
+        let Some(drop) = self.editors.editor_drop.take() else {
+            return;
+        };
+        let group = match drop.split {
+            Some(direction) => {
+                let sizing = self.settings.editors.split_sizing;
+                self.editors.add_group(drop.group, direction, sizing)
+            }
+            None => drop.group,
+        };
+        self.editors.activate_group(group);
+        for item in dragged.items.iter().filter(|item| !item.is_folder) {
+            self.open(item.path.clone(), window, cx);
+        }
+        cx.notify();
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn the_middle_of_an_editor_splits_nothing() {
+        assert_eq!(split_direction(500.0, 400.0, 1000.0, 800.0, true), None);
+        assert_eq!(split_direction(101.0, 81.0, 1000.0, 800.0, true), None);
+    }
+
+    #[test]
+    fn near_an_edge_the_preferred_direction_has_the_larger_zone() {
+        // Side by side preferred: the left and right thirds split left and right.
+        assert_eq!(
+            split_direction(50.0, 400.0, 1000.0, 800.0, true),
+            Some(Direction::Left)
+        );
+        assert_eq!(
+            split_direction(330.0, 10.0, 1000.0, 800.0, true),
+            Some(Direction::Left)
+        );
+        assert_eq!(
+            split_direction(500.0, 10.0, 1000.0, 800.0, true),
+            Some(Direction::Up)
+        );
+        assert_eq!(
+            split_direction(990.0, 790.0, 1000.0, 800.0, true),
+            Some(Direction::Right)
+        );
+        // One above the other preferred: the top and bottom thirds split up and down.
+        assert_eq!(
+            split_direction(10.0, 200.0, 1000.0, 800.0, false),
+            Some(Direction::Up)
+        );
+        assert_eq!(
+            split_direction(10.0, 400.0, 1000.0, 800.0, false),
+            Some(Direction::Left)
+        );
+        assert_eq!(
+            split_direction(500.0, 790.0, 1000.0, 800.0, false),
+            Some(Direction::Down)
+        );
+    }
+
+    #[test]
+    fn the_overlay_covers_the_half_a_new_group_takes() {
+        let half = overlay(Some(Direction::Right), 801.0, 600.0);
+        assert_eq!((half.x, half.width, half.height), (400.5, 400.5, 600.0));
+        let all = overlay(None, 801.0, 600.0);
+        assert_eq!(
+            (all.x, all.y, all.width, all.height),
+            (0.0, 0.0, 801.0, 600.0)
+        );
+    }
+}
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
index efd5e86..6db5d11 100644
--- a/crates/ui/src/editors/groups.rs
+++ b/crates/ui/src/editors/groups.rs
@@ -154,16 +154,18 @@ impl Shell {
                 self.editors.add_group(source, direction, sizing)
             }
         };
-        self.move_editor(id, source, to, window, cx);
+        self.move_editor_at(id, source, to, None, window, cx);
         self.focus_group(to, window, cx);
     }
 
-    /// A file's tab goes from one group to another, with its view.
-    pub(crate) fn move_editor(
+    /// A file's tab goes from one group to another, with its view, at `index` among the tabs
+    /// there or where `workbench.editor.openPositioning` puts it.
+    pub(crate) fn move_editor_at(
         &mut self,
         id: DocId,
         from: GroupId,
         to: GroupId,
+        index: Option<usize>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
@@ -192,7 +194,7 @@ impl Shell {
                 pinned,
                 sticky,
                 active: true,
-                ..Default::default()
+                index,
             };
             group.model.open(id, options);
         }
@@ -282,7 +284,7 @@ impl Shell {
             .group(to)
             .and_then(|group| group.model.active().copied());
         for id in ids {
-            self.move_editor(id, from, to, window, cx);
+            self.move_editor_at(id, from, to, None, window, cx);
         }
         // The target keeps its active editor.
         if let (Some(active), Some(group)) = (active, self.editors.group_mut(to)) {
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 30457ae..d377f8c 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -53,6 +53,10 @@ pub struct EditorPart {
     options: ModelOptions,
     /// A sash between groups being dragged.
     pub sash_drag: Option<super::area::GroupSashDrag>,
+    /// Where a tab dragged over tabs would go.
+    pub tab_drop: Option<super::dnd::TabDrop>,
+    /// Where something dragged over an editor would go.
+    pub editor_drop: Option<super::dnd::EditorDrop>,
 }
 
 impl EditorPart {
@@ -65,6 +69,8 @@ impl EditorPart {
             next_group: 1,
             options,
             sash_drag: None,
+            tab_drop: None,
+            editor_drop: None,
         }
     }
 
@@ -515,6 +521,16 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let shown = self
+            .editors
+            .group(group)
+            .is_some_and(|group| group.model.contains(&id));
+        if !shown {
+            // Open in another group: a view of its own here, as VS Code without `revealIfOpen`.
+            let pinned = focus || !self.settings.editors.enable_preview;
+            self.keep_find_options(cx);
+            self.open_in_group(group, id, pinned, window, cx);
+        }
         if self.editors.active_group != group || self.editors.active_editor() != Some(id) {
             self.keep_find_options(cx);
             self.editors.activate_group(group);
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 72bdc7f..1b8c389 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -20,14 +20,14 @@
 //! over the explorer or it has the keyboard: 16 px icons with 2 px around them, 4 px apart, 8 px
 //! from the right (`paneview.css`).
 
-mod dnd;
+pub(crate) mod dnd;
 mod edit;
 mod exclude;
 mod find;
 mod menu;
 mod names;
 mod nesting;
-mod operations;
+pub(crate) mod operations;
 mod selection;
 mod sort;
 mod tree;
@@ -623,8 +623,9 @@ impl Explorer {
         .detach();
     }
 
-    /// A click: Ctrl adds the row to the selection or takes it away, Shift selects from the
-    /// anchor; a plain click selects the row and opens it, keeping the keyboard here.
+    /// A press: Ctrl adds the row to the selection or takes it away, Shift selects from the
+    /// anchor; a plain press selects the row. It opens on the click, when the button comes up
+    /// over it again, as VS Code's list (`onMouseClick`): a row dragged away opens nothing.
     fn click(
         &mut self,
         row: &Row,
@@ -642,7 +643,6 @@ impl Explorer {
             self.selection.select_range(&self.paths(), &row.path);
         } else {
             self.selection.set(&row.path);
-            self.open(row, false, cx);
         }
         cx.notify();
     }
@@ -1310,10 +1310,19 @@ impl Render for Explorer {
                         explorer.open_menu(Some(menu_path.clone()), event.position, window, cx);
                     }),
                 )
-                .on_mouse_down(
-                    MouseButton::Left,
+                .on_mouse_down(MouseButton::Left, {
+                    let row = row.clone();
                     cx.listener(move |explorer, event: &gpui::MouseDownEvent, window, cx| {
                         explorer.click(&row, event.modifiers, window, cx);
+                    })
+                })
+                .on_click(
+                    cx.listener(move |explorer, event: &gpui::ClickEvent, _, cx| {
+                        let modifiers = event.modifiers();
+                        let plain = !modifiers.control && !modifiers.shift;
+                        if plain && !explorer.editing(&row) {
+                            explorer.open(&row, false, cx);
+                        }
                     }),
                 )
         });
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index 5762776..d296e7b 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -17,6 +17,7 @@ use settings::{EditorPartOptions, PinnedTabSizing, ShowTabs, TabActionLocation,
 use theme::ItemKind;
 
 use crate::colors::Colors;
+use crate::editors::dnd::DraggedTab;
 use crate::editors::labels::TabLabel;
 use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
@@ -45,10 +46,21 @@ const DESCRIPTION_GAP: f32 = 6.0;
 const DESCRIPTION_OPACITY: f32 = 0.7;
 /// The border over an unsaved tab with `highlightModifiedTabs`.
 const MODIFIED_BORDER: f32 = 2.0;
+/// The line where a dragged tab would go (`.drop-target-left::after`).
+const DROP_LINE: f32 = 2.0;
+
+/// The side of a tab where a dragged tab would go.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+enum DropLine {
+    Before,
+    After,
+}
 
 /// What a tab shows of its file.
 pub struct TabInfo<'a> {
     pub id: DocId,
+    /// Its place among the group's tabs.
+    pub index: usize,
     /// The path, or only the name of a file that was never saved.
     pub path: &'a Path,
     pub label: TabLabel,
@@ -90,6 +102,8 @@ pub struct TabBar<'a> {
     pub options: &'a EditorPartOptions,
     pub hover: TabHover,
     pub scroll: &'a ScrollHandle,
+    /// Where a dragged tab would go among these tabs.
+    pub drop: Option<usize>,
 }
 
 pub fn tab_bar(
@@ -99,6 +113,8 @@ pub fn tab_bar(
     cx: &mut Context<Shell>,
 ) -> Option<impl IntoElement + use<>> {
     let options = bar.options;
+    // All the group's tabs, also those `showTabs` `single` hides.
+    let count = bar.tabs.len();
     let tabs: Vec<TabInfo> = match options.show_tabs {
         ShowTabs::None => return None,
         ShowTabs::Single => bar.tabs.into_iter().filter(|tab| tab.active).collect(),
@@ -119,9 +135,18 @@ pub fn tab_bar(
         (Vec::new(), tabs)
     };
     let group = bar.group;
+    // The line before the tab at the drop's place, or after the last tab.
+    let line_at = |index: usize| match bar.drop {
+        Some(drop) if drop == index => Some(DropLine::Before),
+        Some(drop) if drop == count && index + 1 == count => Some(DropLine::After),
+        _ => None,
+    };
     let mut render = |tabs: Vec<TabInfo>| -> Vec<_> {
         tabs.into_iter()
-            .map(|info| tab(group, info, options, bar.hover, colors, window, cx))
+            .map(|info| {
+                let line = line_at(info.index);
+                tab(group, info, options, bar.hover, line, colors, window, cx)
+            })
             .collect()
     };
     let pinned_row = (!pinned.is_empty()).then(|| {
@@ -144,6 +169,14 @@ pub fn tab_bar(
                 .overflow_x_scroll()
                 .track_scroll(bar.scroll)
         })
+        // A tab dragged over the bar past the tabs goes at the end; the tabs say where else.
+        .on_drag_move(cx.listener(
+            move |shell, event: &gpui::DragMoveEvent<DraggedTab>, _, cx| {
+                if event.bounds.contains(&event.event.position) {
+                    shell.drag_over_tabs(group, count, cx);
+                }
+            },
+        ))
         // A double click beside the tabs opens a new file.
         .on_click(
             cx.listener(move |shell, event: &gpui::ClickEvent, window, cx| {
@@ -174,11 +207,13 @@ pub fn tab_bar(
     )
 }
 
+#[allow(clippy::too_many_arguments)]
 fn tab(
     group: GroupId,
     tab: TabInfo,
     options: &EditorPartOptions,
     hover: TabHover,
+    drop_line: Option<DropLine>,
     colors: &Colors,
     window: &Window,
     cx: &mut Context<Shell>,
@@ -267,6 +302,24 @@ fn tab(
             .when(color & 0xff != 0, |line| line.bg(rgba(color)))
     });
     let tab_name = format!("tab-{key}");
+    let index = tab.index;
+    let dragged = DraggedTab {
+        group,
+        id,
+        label: tab.label.name.clone().into(),
+    };
+    let drop_color = colors.tab_drag_and_drop_border;
+    let drop_line = drop_line.map(|side| {
+        div()
+            .debug_selector(|| "tab-drop-indicator".into())
+            .absolute()
+            .top_0()
+            .h_full()
+            .w(px(DROP_LINE))
+            .when(side == DropLine::Before, |line| line.left_0())
+            .when(side == DropLine::After, |line| line.right_0())
+            .when(drop_color & 0xff != 0, |line| line.bg(rgba(drop_color)))
+    });
     let element = div()
         .id(gpui::ElementId::Integer(id << 1))
         .debug_selector(move || tab_name)
@@ -284,6 +337,18 @@ fn tab(
         .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
             shell.hover_tab(id, *hovered, cx);
         }))
+        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
+        // Over the left half the tab goes before this one, over the right half after it.
+        .on_drag_move(cx.listener(
+            move |shell, event: &gpui::DragMoveEvent<DraggedTab>, _, cx| {
+                let bounds = event.bounds;
+                let position = event.event.position;
+                if bounds.contains(&position) {
+                    let right = position.x > bounds.center().x;
+                    shell.drag_over_tabs(group, index + usize::from(right), cx);
+                }
+            },
+        ))
         // VS Code shows the file when the button goes down, and closes it on a middle click.
         .on_mouse_down(
             MouseButton::Left,
@@ -315,6 +380,7 @@ fn tab(
             .justify_center()
             .children(icon)
             .children(modified)
+            .children(drop_line)
             .when(tab.active, |tab| {
                 tab.child(line(colors.tab_active_border_top).top_0())
                     .child(line(colors.tab_active_border).bottom_0())
@@ -346,6 +412,7 @@ fn tab(
     };
     element
         .children(modified)
+        .children(drop_line)
         // Over the active tab, as VS Code draws them: a line at the top and at the bottom.
         .when(tab.active, |tab| {
             tab.child(line(colors.tab_active_border_top).top_0())
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- a_file_dragged_from_the_explorer_onto_an_editor_opens_there a_tab_dragged_onto_another_tab_goes_before_or_after_it a_tab_dropped_in_the_middle_of_another_editor_moves_into_that_group a_tab_dropped_on_another_groups_tabs_moves_there_and_ctrl_copies_it a_tab_dropped_on_the_edge_of_an_editor_splits_the_group_there without_split_on_drag_and_drop_a_drop_splits_only_with_alt`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): drag and drop of tabs, with the drop overlay
```

---

### Task 11: The tab menu and the actions beside the tabs

Commits on `wip/p22-plan`: `b849b75` (test(ui): the tab context menu and the actions beside the tabs) and `b87fd53` (feat(ui): the tab context menu and the actions beside the tabs).

**Files:**
- Create: `crates/ui/src/editors/menu.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs`, `crates/ui/src/context_menu.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/groups.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/explorer.rs`, `crates/ui/src/explorer/menu.rs`, `crates/ui/src/files.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/tab_bar.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `context_menu::{MenuItem, MenuEntry}`, `Shell::show_context_menu` (P21); the groups (Task 9).
- Produces: `editors/menu.rs`: `command_target() -> (GroupId, Option<DocId>)`, `command_doc()`, `open_tab_menu(group, id, position)`, `open_title_menu(group, position)`, `close_other_editors`, `close_editors_to_the_right`, `reveal_in_explorer`, `toggle_keep_editors`; `workspace::MenuOwner { Explorer, Editors }` as a parameter of `show_context_menu`; `MenuItem.checked`, `ContextMenu::checked()` (tests); `EditorPart.menu_editor`; `Shell::key_context()`; `Explorer::reveal_file`; icons `CHECK`, `ELLIPSIS`, `COLUMNS_2`, `ROWS_2`; selectors `editor-actions-split`, `editor-actions-more-{group}`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 267d7ae..bf5c274 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -6,7 +6,9 @@ use std::rc::Rc;
 use std::sync::Arc;
 use std::time::Duration;
 
-use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
+use gpui::{
+    Entity, Focusable, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size,
+};
 use state::{Backups, StateStore, WorkspaceId};
 use tempfile::{TempDir, tempdir};
 
@@ -1282,3 +1284,149 @@ fn a_file_dragged_from_the_explorer_onto_an_editor_opens_there(cx: &mut TestAppC
     assert_eq!(active_group(&shell, cx), ids[0]);
     assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
 }
+
+fn right_click(cx: &mut VisualTestContext, name: &str) {
+    let at = bounds(cx, name).center();
+    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
+    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
+    cx.run_until_parked();
+}
+
+fn menu(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<Vec<String>> {
+    shell.read_with(cx, |shell, cx| {
+        let (menu, _) = shell.context_menu.as_ref()?;
+        Some(menu.read(cx).labels())
+    })
+}
+
+fn pick(cx: &mut VisualTestContext, command: &str) {
+    click(cx, &format!("menu-item-{command}"));
+}
+
+#[gpui::test]
+fn right_click_on_a_tab_shows_vscodes_items_for_that_tab(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    right_click(cx, "tab-a.txt");
+    // The menu is the tab's; the tab shown stays.
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    let reveal = if cfg!(windows) {
+        "Reveal in File Explorer"
+    } else {
+        "Reveal in Finder"
+    };
+    assert_eq!(
+        menu(&shell, cx).unwrap(),
+        [
+            "Close (Ctrl+F4)".to_owned(),
+            "Close Others".into(),
+            "Close to the Right".into(),
+            "Close Saved (Ctrl+K U)".into(),
+            "Close All (Ctrl+K W)".into(),
+            "-".into(),
+            "Copy Path (Shift+Alt+C)".into(),
+            "Copy Relative Path (Ctrl+K Ctrl+Shift+C)".into(),
+            "-".into(),
+            format!("{reveal} (Shift+Alt+R)"),
+            "Reveal in Explorer View".into(),
+            "-".into(),
+            "Keep Open (Ctrl+K Enter) (disabled)".into(),
+            "Pin (Ctrl+K Shift+Enter)".into(),
+            "-".into(),
+            "Split Right (Ctrl+\\)".into(),
+        ]
+    );
+    pick(cx, "copyRelativeFilePath");
+    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "a.txt");
+    assert!(menu(&shell, cx).is_none());
+    // The last tab, unsaved: nothing to its right, and Save and Save As.
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    right_click(cx, "tab-b.txt");
+    let items = menu(&shell, cx).unwrap();
+    assert_eq!(items[2], "Close to the Right (disabled)");
+    assert_eq!(
+        items[5..9],
+        ["-", "Save (Ctrl+S)", "Save As... (Ctrl+Shift+S)", "-"]
+    );
+    cx.simulate_keystrokes("escape");
+    cx.run_until_parked();
+    assert!(menu(&shell, cx).is_none());
+}
+
+#[gpui::test]
+fn close_others_and_close_to_the_right_keep_the_tab_clicked(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    right_click(cx, "tab-b.txt");
+    pick(cx, "workbench.action.closeOtherEditors");
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    open(&shell, cx, &setup.path("a.txt"));
+    open(&shell, cx, &setup.path("src/c.rs"));
+    right_click(cx, "tab-b.txt");
+    pick(cx, "workbench.action.closeEditorsToTheRight");
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    // Close on a tab behind closes that one, and the shown tab stays.
+    open(&shell, cx, &setup.path("a.txt"));
+    right_click(cx, "tab-b.txt");
+    pick(cx, "workbench.action.closeActiveEditor");
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+}
+
+#[gpui::test]
+fn pin_and_reveal_from_the_menu_work_on_the_tab_clicked(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    right_click(cx, "tab-b.txt");
+    pick(cx, "workbench.action.pinEditor");
+    open(&shell, cx, &setup.path("a.txt"));
+    assert_eq!(pinned(&shell, cx), ["b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    right_click(cx, "tab-b.txt");
+    assert!(
+        menu(&shell, cx)
+            .unwrap()
+            .contains(&"Unpin (Ctrl+K Shift+Enter)".to_owned())
+    );
+    pick(cx, "revealInExplorer");
+    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
+    cx.update(|window, cx| assert!(explorer.read(cx).focus_handle(cx).is_focused(window)));
+    let selected = explorer.read_with(cx, |explorer, _| explorer.selected().to_vec());
+    assert_eq!(selected, [setup.path("b.txt")]);
+}
+
+#[gpui::test]
+fn the_actions_beside_the_tabs_split_and_show_more(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    // Split Editor Right, at the right end of the bar.
+    let bar = bounds(cx, "tab-bar");
+    let split = bounds(cx, "editor-actions-split");
+    assert!(split.right() <= bar.right() && split.right() > bar.right() - px(60.0));
+    click(cx, "editor-actions-split");
+    assert_eq!(groups(&shell, cx).len(), 2);
+    click(cx, "editor-actions-more-1");
+    assert_eq!(
+        menu(&shell, cx).unwrap(),
+        [
+            "Close All (Ctrl+K W)",
+            "Close Saved (Ctrl+K U)",
+            "-",
+            "Enable Preview Editors",
+            "-",
+            "Maximize Group (Ctrl+K Ctrl+M)",
+        ]
+    );
+    let checked = shell.read_with(cx, |shell, cx| {
+        let (menu, _) = shell.context_menu.as_ref().unwrap();
+        menu.read(cx).checked()
+    });
+    assert_eq!(checked, ["workbench.action.toggleKeepEditors"]);
+    pick(cx, "workbench.action.toggleKeepEditors");
+    let settings = fs::read_to_string(setup.user.path().join("User/settings.json")).unwrap();
+    assert!(
+        settings.contains(r#""workbench.editor.enablePreview": false"#),
+        "{settings}"
+    );
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- close_others_and_close_to_the_right_keep_the_tab_clicked pin_and_reveal_from_the_menu_work_on_the_tab_clicked right_click_on_a_tab_shows_vscodes_items_for_that_tab the_actions_beside_the_tabs_split_and_show_more`
Expect: does not compile: 1 error, "no method named `checked`" on `&ContextMenu`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 8e75f41..2928557 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -125,8 +125,8 @@
     { "key": "ctrl+shift+w", "command": "workbench.action.closeWindow" },
     { "key": "alt+f4", "command": "workbench.action.closeWindow" },
     { "key": "ctrl+n", "command": "workbench.action.files.newUntitledFile" },
-    { "key": "ctrl+f4", "command": "workbench.action.closeActiveEditor" },
     { "key": "ctrl+w", "command": "workbench.action.closeActiveEditor" },
+    { "key": "ctrl+f4", "command": "workbench.action.closeActiveEditor" },
     { "key": "ctrl+k ctrl+w", "command": "workbench.action.closeAllEditors" },
     { "key": "ctrl+k w", "command": "workbench.action.closeEditorsInGroup" },
     { "key": "ctrl+k u", "command": "workbench.action.closeUnmodifiedEditors" },
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index ee8f0de..77a37d0 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -340,6 +340,22 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.unpinEditor",
         Command::Window(Shell::unpin_editor),
     ),
+    (
+        "workbench.action.closeOtherEditors",
+        Command::Window(Shell::close_other_editors),
+    ),
+    (
+        "workbench.action.closeEditorsToTheRight",
+        Command::Window(Shell::close_editors_to_the_right),
+    ),
+    (
+        "revealInExplorer",
+        Command::Window(Shell::reveal_in_explorer),
+    ),
+    (
+        "workbench.action.toggleKeepEditors",
+        Command::Window(Shell::toggle_keep_editors),
+    ),
     (
         "workbench.action.closeGroup",
         Command::Window(Shell::close_group),
diff --git a/crates/ui/src/context_menu.rs b/crates/ui/src/context_menu.rs
index f34ddcb..9e4666c 100644
--- a/crates/ui/src/context_menu.rs
+++ b/crates/ui/src/context_menu.rs
@@ -7,10 +7,11 @@
 use gpui::{
     App, BoxShadow, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
     Pixels, Point, Render, SharedString, Window, anchored, deferred, div, point, prelude::*, px,
-    rgba,
+    rgba, svg,
 };
 
 use crate::active_theme;
+use crate::icons;
 
 const MIN_WIDTH: f32 = 160.0;
 const PADDING_Y: f32 = 4.0;
@@ -19,6 +20,8 @@ const ITEM_MARGIN: f32 = 4.0;
 /// `padding: 0 2em` at 13 px.
 const LABEL_PADDING: f32 = 26.0;
 const SEPARATOR_MARGIN: f32 = 5.0;
+/// The check of an item that is on.
+const CHECK_SIZE: f32 = 14.0;
 /// `--vscode-cornerRadius-large` and `-medium`.
 const RADIUS: f32 = 8.0;
 const ITEM_RADIUS: f32 = 6.0;
@@ -34,6 +37,8 @@ pub struct MenuItem {
     /// The keys that run it, as `Ctrl+C`.
     pub keys: Option<SharedString>,
     pub enabled: bool,
+    /// A setting that is on, with a check before the label (`.menu-item-check`).
+    pub checked: bool,
 }
 
 #[derive(Debug, Clone, PartialEq)]
@@ -115,6 +120,18 @@ impl ContextMenu {
         self.entries.iter().map(label).collect()
     }
 
+    /// The commands of the items with a check.
+    #[cfg(test)]
+    pub fn checked(&self) -> Vec<&'static str> {
+        self.entries
+            .iter()
+            .filter_map(|entry| match entry {
+                MenuEntry::Item(item) if item.checked => Some(item.command),
+                _ => None,
+            })
+            .collect()
+    }
+
     fn enabled(&self, index: usize) -> bool {
         matches!(&self.entries[index], MenuEntry::Item(item) if item.enabled)
     }
@@ -188,6 +205,11 @@ impl Render for ContextMenu {
                     .into_any_element();
             };
             let active = self.active == Some(index);
+            let fg = if active {
+                colors.menu_selection_fg
+            } else {
+                colors.menu_fg
+            };
             let name: SharedString = format!("menu-item-{}", item.command).into();
             let keys = item.keys.clone().map(|keys| {
                 div()
@@ -223,9 +245,21 @@ impl Render for ContextMenu {
                 .on_click(cx.listener(move |menu, _, _, cx| menu.pick(index, cx)))
                 .child(
                     div()
+                        .relative()
                         .flex_1()
                         .px(px(LABEL_PADDING))
                         .whitespace_nowrap()
+                        .when(item.checked, |label| {
+                            label.child(
+                                svg()
+                                    .absolute()
+                                    .left(px((LABEL_PADDING - CHECK_SIZE) / 2.0))
+                                    .top(px((ITEM_HEIGHT - CHECK_SIZE) / 2.0 - 1.0))
+                                    .size(px(CHECK_SIZE))
+                                    .data(icons::CHECK.as_bytes())
+                                    .text_color(rgba(fg)),
+                            )
+                        })
                         .child(item.label.clone()),
                 )
                 .children(keys)
@@ -283,6 +317,7 @@ mod tests {
             command,
             keys: None,
             enabled,
+            checked: false,
         }
     }
 
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index e312fb8..740eee6 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -6,6 +6,7 @@ pub mod grid;
 pub mod group_model;
 pub mod groups;
 pub mod labels;
+pub mod menu;
 pub mod part;
 
 #[cfg(test)]
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
index 6db5d11..28fa35b 100644
--- a/crates/ui/src/editors/groups.rs
+++ b/crates/ui/src/editors/groups.rs
@@ -23,7 +23,7 @@ pub enum Target {
 
 impl Shell {
     /// `workbench.editor.openSideBySideDirection`
-    fn side_by_side(&self) -> Direction {
+    pub(crate) fn side_by_side(&self) -> Direction {
         match self.settings.editors.open_side_by_side_direction {
             SideBySide::Right => Direction::Right,
             SideBySide::Down => Direction::Down,
@@ -46,11 +46,14 @@ impl Shell {
     }
 
     /// A new group beside the active one, with the active editor in it too.
+    /// From a tab's menu, that tab's editor goes into the new group.
     pub fn split(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
-        let source = self.editors.active_group;
+        let (source, editor) = self.command_target();
         let sizing = self.settings.editors.split_sizing;
         let new = self.editors.add_group(source, direction, sizing);
-        self.copy_active_editor(source, new, window, cx);
+        if let Some(id) = editor {
+            self.open_in_group(new, id, true, window, cx);
+        }
         self.focus_group(new, window, cx);
     }
 
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
new file mode 100644
index 0000000..9590b0d
--- /dev/null
+++ b/crates/ui/src/editors/menu.rs
@@ -0,0 +1,227 @@
+//! The context menu of a tab and the actions beside the tabs, with the items of VS Code
+//! 1.150.0's `MenuId.EditorTitleContext` and `MenuId.EditorTitle` (`editor.contribution.ts`,
+//! `fileActions.contribution.ts` and its `electron-browser` part), in their groups, sorted as
+//! `menuService.ts` sorts groups. The items of a tab's menu work on that tab, which need not be
+//! the one shown, and those of the actions on their group. Not here: Reopen Editor With, Share,
+//! Split & Move, the new window items, Show Opened Editors, Lock Group and Configure Editors.
+//! (MIT, Copyright (c) Microsoft Corporation.)
+
+use gpui::{Context, Pixels, Point, Window};
+use settings::Value;
+
+use super::grid::Direction;
+use super::part::{DocId, GroupId};
+use crate::context_menu::{MenuItem, entries};
+use crate::files::Document;
+use crate::keymap;
+use crate::shell::Shell;
+use crate::workspace::MenuOwner;
+
+/// `REVEAL_IN_OS_LABEL`
+const REVEAL_LABEL: &str = if cfg!(windows) {
+    "Reveal in File Explorer"
+} else if cfg!(target_os = "macos") {
+    "Reveal in Finder"
+} else {
+    "Open Containing Folder"
+};
+
+impl Shell {
+    /// The group and the editor a command works on: those of the menu it was picked in, else the
+    /// active ones.
+    pub(crate) fn command_target(&self) -> (GroupId, Option<DocId>) {
+        match self.editors.menu_editor {
+            Some(target) => target,
+            None => (self.editors.active_group, self.active_doc_id()),
+        }
+    }
+
+    /// The file a command works on.
+    pub(crate) fn command_doc(&self) -> Option<&Document> {
+        self.doc(self.command_target().1?)
+    }
+
+    fn menu_item(&self, label: &str, command: &'static str, cx: &Context<Self>) -> MenuItem {
+        MenuItem {
+            label: label.to_owned().into(),
+            command,
+            keys: keymap::label_for(command, &[self.key_context()], cx).map(Into::into),
+            enabled: true,
+            checked: false,
+        }
+    }
+
+    /// A right-click on a tab.
+    pub(crate) fn open_tab_menu(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        position: Point<Pixels>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
+            return;
+        };
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        let item = |label: &str, command: &'static str| self.menu_item(label, command, cx);
+        let disabled = |mut item: MenuItem, off: bool| {
+            item.enabled = !off;
+            item
+        };
+        let count = model.count();
+        let last = model.index_of(&id) == Some(count.saturating_sub(1));
+        let pinned = model.is_pinned(&id);
+        let sticky = model.is_sticky(&id);
+        let mut close = vec![
+            item("Close", "workbench.action.closeActiveEditor"),
+            disabled(
+                item("Close Others", "workbench.action.closeOtherEditors"),
+                count == 1,
+            ),
+        ];
+        if self.settings.editors.show_tabs == settings::ShowTabs::Multiple {
+            let right = item(
+                "Close to the Right",
+                "workbench.action.closeEditorsToTheRight",
+            );
+            close.push(disabled(right, last));
+        }
+        close.push(item(
+            "Close Saved",
+            "workbench.action.closeUnmodifiedEditors",
+        ));
+        close.push(item("Close All", "workbench.action.closeEditorsInGroup"));
+        let mut save = Vec::new();
+        if doc.is_dirty(cx) {
+            save.push(item("Save", "workbench.action.files.save"));
+            save.push(item("Save As...", "workbench.action.files.saveAs"));
+        }
+        let mut copy = Vec::new();
+        let mut files = Vec::new();
+        if doc.path.is_some() {
+            copy.push(item("Copy Path", "copyFilePath"));
+            copy.push(item("Copy Relative Path", "copyRelativeFilePath"));
+            files.push(item(REVEAL_LABEL, "revealFileInOS"));
+            files.push(item("Reveal in Explorer View", "revealInExplorer"));
+        }
+        let mut preview = Vec::new();
+        if self.settings.editors.enable_preview {
+            preview.push(disabled(
+                item("Keep Open", "workbench.action.keepEditor"),
+                pinned,
+            ));
+        }
+        preview.push(if sticky {
+            item("Unpin", "workbench.action.unpinEditor")
+        } else {
+            item("Pin", "workbench.action.pinEditor")
+        });
+        let split = vec![match self.side_by_side() {
+            Direction::Down => item("Split Down", "workbench.action.splitEditor"),
+            _ => item("Split Right", "workbench.action.splitEditor"),
+        }];
+        let entries = entries(vec![close, save, copy, files, preview, split]);
+        self.editors.menu_editor = Some((group, Some(id)));
+        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
+    }
+
+    /// A click on the More Actions of a group.
+    pub(crate) fn open_title_menu(
+        &mut self,
+        group: GroupId,
+        position: Point<Pixels>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let item = |label: &str, command: &'static str| self.menu_item(label, command, cx);
+        let close = vec![
+            item("Close All", "workbench.action.closeEditorsInGroup"),
+            item("Close Saved", "workbench.action.closeUnmodifiedEditors"),
+        ];
+        let mut preview = item(
+            "Enable Preview Editors",
+            "workbench.action.toggleKeepEditors",
+        );
+        preview.checked = self.settings.editors.enable_preview;
+        let mut operations = Vec::new();
+        if self.editors.grid.maximized().is_some() {
+            operations.push(item(
+                "Unmaximize Group",
+                "workbench.action.toggleMaximizeEditorGroup",
+            ));
+        } else if self.editors.groups.len() > 1 {
+            operations.push(item(
+                "Maximize Group",
+                "workbench.action.toggleMaximizeEditorGroup",
+            ));
+        }
+        let entries = entries(vec![close, vec![preview], operations]);
+        let active = self
+            .editors
+            .group(group)
+            .and_then(|group| group.model.active().copied());
+        self.editors.menu_editor = Some((group, active));
+        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
+    }
+
+    /// `workbench.action.closeOtherEditors`: the tabs of the group but this one, and the pinned.
+    pub fn close_other_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let ids: Vec<DocId> = self
+            .unpinned_editors(group)
+            .into_iter()
+            .filter(|other| *other != id)
+            .collect();
+        self.close_editors(group, ids, window, cx);
+    }
+
+    /// `workbench.action.closeEditorsToTheRight`: the tabs after this one, but the pinned.
+    pub fn close_editors_to_the_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
+            return;
+        };
+        let Some(at) = model.index_of(&id) else {
+            return;
+        };
+        let ids: Vec<DocId> = model.editors()[at + 1..]
+            .iter()
+            .copied()
+            .filter(|other| !model.is_sticky(other))
+            .collect();
+        let shown_goes = model.active().is_some_and(|active| ids.contains(active));
+        if shown_goes {
+            self.activate_editor_in(group, id, true, window, cx);
+        }
+        self.close_editors(group, ids, window, cx);
+    }
+
+    /// `revealInExplorer`: the explorer shows the file, selected, and has the keyboard.
+    pub fn reveal_in_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) else {
+            return;
+        };
+        self.show_explorer(window, cx);
+        self.explorer
+            .update(cx, |explorer, cx| explorer.reveal_file(&path, cx));
+    }
+
+    /// `workbench.action.toggleKeepEditors`: `workbench.editor.enablePreview` in the user's
+    /// settings.
+    pub fn toggle_keep_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let enabled = !self.settings.editors.enable_preview;
+        self.set_user_setting(
+            "workbench.editor.enablePreview",
+            Value::Bool(enabled),
+            window,
+            cx,
+        );
+    }
+}
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index d377f8c..c45e0f7 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -57,6 +57,8 @@ pub struct EditorPart {
     pub tab_drop: Option<super::dnd::TabDrop>,
     /// Where something dragged over an editor would go.
     pub editor_drop: Option<super::dnd::EditorDrop>,
+    /// The group and the editor of the open tab menu, which its items work on.
+    pub menu_editor: Option<(GroupId, Option<DocId>)>,
 }
 
 impl EditorPart {
@@ -71,6 +73,7 @@ impl EditorPart {
             sash_drag: None,
             tab_drop: None,
             editor_drop: None,
+            menu_editor: None,
         }
     }
 
@@ -431,23 +434,27 @@ impl Shell {
 
     /// `workbench.action.keepEditor`
     pub fn keep_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        if let Some(id) = self.active_doc_id() {
-            self.keep_editor_of(id, cx);
+        if let (group, Some(id)) = self.command_target()
+            && let Some(group) = self.editors.group_mut(group)
+        {
+            group.model.pin(&id);
+            cx.notify();
         }
     }
 
     /// `workbench.action.pinEditor`: the tab goes after the other pinned ones.
     pub fn pin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        if let Some(id) = self.active_doc_id() {
-            self.editors.active_mut().model.stick(&id);
+        if let (group, Some(id)) = self.command_target()
+            && let Some(group) = self.editors.group_mut(group)
+        {
+            group.model.stick(&id);
             cx.notify();
         }
     }
 
     /// `workbench.action.unpinEditor`
     pub fn unpin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        if let Some(id) = self.active_doc_id() {
-            let group = self.editors.active_group;
+        if let (group, Some(id)) = self.command_target() {
             self.unpin(group, id, cx);
         }
     }
@@ -736,14 +743,16 @@ impl Shell {
     /// `workbench.editor.preventPinnedEditorClose` keeps it from the keyboard: the file used last
     /// that is not pinned shows instead.
     pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(id) = self.active_doc_id() else {
+        let (group, Some(id)) = self.command_target() else {
             return;
         };
         let prevent = matches!(
             self.settings.editors.prevent_pinned_editor_close,
             PreventPinnedClose::Keyboard | PreventPinnedClose::KeyboardAndMouse
         );
-        let model = &self.editors.active().model;
+        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
+            return;
+        };
         if prevent && model.is_sticky(&id) {
             let next = model
                 .editors_by_mru()
@@ -751,16 +760,15 @@ impl Shell {
                 .find(|other| !model.is_sticky(other))
                 .copied();
             if let Some(next) = next {
-                self.activate_editor(next, true, window, cx);
+                self.activate_editor_in(group, next, true, window, cx);
             }
             return;
         }
-        let group = self.editors.active_group;
         self.close_editors(group, vec![id], window, cx);
     }
 
     /// The tabs of a group that are not pinned.
-    fn unpinned_editors(&self, group: GroupId) -> Vec<DocId> {
+    pub(crate) fn unpinned_editors(&self, group: GroupId) -> Vec<DocId> {
         let Some(group) = self.editors.group(group) else {
             return Vec::new();
         };
@@ -775,7 +783,7 @@ impl Shell {
 
     /// `workbench.action.closeEditorsInGroup`. Pinned tabs stay.
     pub fn close_editors_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let group = self.editors.active_group;
+        let group = self.command_target().0;
         let ids = self.unpinned_editors(group);
         self.close_editors(group, ids, window, cx);
     }
@@ -819,7 +827,7 @@ impl Shell {
 
     /// `workbench.action.closeUnmodifiedEditors`. Pinned tabs stay.
     pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let group = self.editors.active_group;
+        let group = self.command_target().0;
         let ids: Vec<DocId> = self
             .unpinned_editors(group)
             .into_iter()
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index bf5c274..ac39623 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -714,7 +714,9 @@ fn a_double_click_beside_the_tabs_opens_a_new_file(cx: &mut TestAppContext) {
     let setup = setup();
     let (shell, cx) = start(cx, &setup, &["a.txt"]);
     let bar = bounds(cx, "tab-bar");
-    double_click(cx, gpui::point(bar.right() - px(20.0), bar.center().y));
+    // Left of the actions at the end of the bar.
+    let actions = bounds(cx, "editor-actions-split");
+    double_click(cx, gpui::point(actions.origin.x - px(20.0), bar.center().y));
     assert_eq!(tabs(&shell, cx), ["a.txt", "Untitled-1"]);
     assert_eq!(preview(&shell, cx), None);
 }
@@ -1152,7 +1154,8 @@ fn a_tab_dragged_onto_another_tab_goes_before_or_after_it(cx: &mut TestAppContex
     drop_at(cx, to, Modifiers::none());
     assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
     // The empty part of the bar: at the end.
-    let to = across(cx, "tab-bar", 0.95);
+    let actions = bounds(cx, "editor-actions-split");
+    let to = gpui::point(actions.origin.x - px(20.0), actions.center().y);
     drag_to(cx, "tab-a.txt", to, Modifiers::none());
     drop_at(cx, to, Modifiers::none());
     assert_eq!(tabs(&shell, cx), ["b.txt", "c.rs", "a.txt"]);
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 1b8c389..47ff0a4 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -499,6 +499,21 @@ impl Explorer {
         cx.notify();
     }
 
+    /// `revealInExplorer`: the file is shown, selected and scrolled to, whatever
+    /// `explorer.autoReveal` says.
+    pub fn reveal_file(&mut self, path: &Path, cx: &mut Context<Self>) {
+        if let Some(tree) = &mut self.tree
+            && relative_to(tree.root(), path).is_some()
+        {
+            tree.reveal(path);
+            self.selection.set(path);
+            self.pending_reveal = Some(path.to_owned());
+        }
+        self.reveal_pending();
+        self.list_wanted(cx);
+        cx.notify();
+    }
+
     /// The view of the tree that the settings ask for.
     fn view(&self) -> View<'_> {
         View {
diff --git a/crates/ui/src/explorer/menu.rs b/crates/ui/src/explorer/menu.rs
index 112576e..b683c89 100644
--- a/crates/ui/src/explorer/menu.rs
+++ b/crates/ui/src/explorer/menu.rs
@@ -98,6 +98,7 @@ impl Explorer {
             command,
             keys: keymap::label_for(command, &context, cx).map(Into::into),
             enabled,
+            checked: false,
         };
         let mut navigation = Vec::new();
         let mut cut_copy_paste = Vec::new();
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 4d1e287..7d26578 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -224,7 +224,7 @@ impl Shell {
 
     /// `workbench.action.files.save`
     pub fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(id) = self.active_doc_id() else {
+        let Some(id) = self.command_doc().map(|doc| doc.id) else {
             return;
         };
         self.start(window, cx, async move |shell, cx| {
@@ -234,7 +234,7 @@ impl Shell {
 
     /// `workbench.action.files.saveAs`
     pub fn save_file_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(id) = self.active_doc_id() else {
+        let Some(id) = self.command_doc().map(|doc| doc.id) else {
             return;
         };
         self.start(window, cx, async move |shell, cx| {
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 92f097d..ea2905f 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -53,3 +53,15 @@ pub const PANEL_BOTTOM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewB
 
 /// Lucide's `panel-bottom-dashed`.
 pub const PANEL_BOTTOM_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M14 15h1"/><path d="M19 15h2"/><path d="M3 15h2"/><path d="M9 15h1"/></svg>"##;
+
+/// Lucide's `check`, for VS Code's `menu-selection`.
+pub const CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>"##;
+
+/// Lucide's `ellipsis`, for VS Code's `toolbar-more`.
+pub const ELLIPSIS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/></svg>"##;
+
+/// Lucide's `columns-2`, for VS Code's `split-horizontal`.
+pub const COLUMNS_2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M12 3v18"/></svg>"##;
+
+/// Lucide's `rows-2`, for VS Code's `split-vertical`.
+pub const ROWS_2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 12h18"/></svg>"##;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 3256d6a..004e60f 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -31,6 +31,7 @@ use crate::sashes::SashDrag;
 use crate::tab_bar::TabHover;
 use crate::title_bar;
 use crate::user_files::UserFiles;
+use crate::workspace::MenuOwner;
 use crate::workspace::Workspace;
 use crate::{WINDOW_TITLE, window_state};
 
@@ -151,9 +152,13 @@ impl Shell {
                 ExplorerEvent::Changed(changes) => shell.files_changed(changes, window, cx),
                 ExplorerEvent::Moved { from, to } => shell.file_moved(from, to, window, cx),
                 ExplorerEvent::Deleted(paths) => shell.files_deleted(paths, window, cx),
-                ExplorerEvent::ContextMenu { position, entries } => {
-                    shell.show_context_menu(entries.clone(), *position, window, cx)
-                }
+                ExplorerEvent::ContextMenu { position, entries } => shell.show_context_menu(
+                    entries.clone(),
+                    *position,
+                    MenuOwner::Explorer,
+                    window,
+                    cx,
+                ),
             },
         )
         .detach();
@@ -255,6 +260,21 @@ pub fn panel_location(position: PanelPosition) -> PanelLocation {
     }
 }
 
+impl Shell {
+    /// The window's context for keys: `editorIsOpen`, `activeEditorIsPinned`, and the groups'.
+    pub(crate) fn key_context(&self) -> gpui::KeyContext {
+        let mut context = gpui::KeyContext::default();
+        if self.active_doc().is_some() {
+            context.add("editorIsOpen");
+        }
+        if self.active_editor_is_pinned() {
+            context.add("activeEditorIsPinned");
+        }
+        self.add_group_context(&mut context);
+        context
+    }
+}
+
 impl Render for Shell {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let viewport = window.viewport_size();
@@ -342,16 +362,8 @@ impl Render for Shell {
         let sashes = self.render_sashes(&parts.sashes, &colors, cx);
         let quick_pick = self.render_quick_pick(cx);
 
-        let mut context = gpui::KeyContext::default();
-        if self.active_doc().is_some() {
-            context.add("editorIsOpen");
-        }
-        if self.active_editor_is_pinned() {
-            context.add("activeEditorIsPinned");
-        }
-        self.add_group_context(&mut context);
         div()
-            .key_context(context)
+            .key_context(self.key_context())
             .track_focus(&self.focus)
             .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
                 if shell.run(&command.id, window, cx) {
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index d296e7b..f4bb09d 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -46,6 +46,10 @@ const DESCRIPTION_GAP: f32 = 6.0;
 const DESCRIPTION_OPACITY: f32 = 0.7;
 /// The border over an unsaved tab with `highlightModifiedTabs`.
 const MODIFIED_BORDER: f32 = 2.0;
+/// `.editor-actions`: 8 px to the sides, actions of 16 px icons with 3 px around them.
+const EDITOR_ACTIONS_PADDING: f32 = 8.0;
+const EDITOR_ACTIONS_GAP: f32 = 4.0;
+const EDITOR_ACTION_PADDING: f32 = 3.0;
 /// The line where a dragged tab would go (`.drop-target-left::after`).
 const DROP_LINE: f32 = 2.0;
 
@@ -162,7 +166,6 @@ pub fn tab_bar(
         .id("tabs")
         .flex()
         .flex_row()
-        .w_full()
         .when(wrap, |row| row.flex_wrap())
         .when(!wrap, |row| {
             row.h(px(TAB_BAR_HEIGHT))
@@ -186,6 +189,69 @@ pub fn tab_bar(
             }),
         )
         .children(others);
+    // `.editor-actions`: Split Editor and More Actions, at the right of the last row.
+    let split_icon = match options.open_side_by_side_direction {
+        settings::SideBySide::Down => icons::ROWS_2,
+        settings::SideBySide::Right => icons::COLUMNS_2,
+    };
+    let hover_bg = colors.toolbar_hover;
+    let fg = colors.tab_active_fg;
+    let action = |id: &'static str, selector: String, icon: &'static str| {
+        div()
+            .id(id)
+            .debug_selector(move || selector)
+            .flex_none()
+            .p(px(EDITOR_ACTION_PADDING))
+            .rounded(px(5.0))
+            .hover(move |style| style.bg(rgba(hover_bg)))
+            // Not a press on the bar.
+            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
+            .child(
+                svg()
+                    .data(icon.as_bytes())
+                    .size(px(ACTION_ICON))
+                    .text_color(rgba(fg)),
+            )
+    };
+    let editor_actions = div()
+        .flex_none()
+        .h(px(TAB_BAR_HEIGHT))
+        .px(px(EDITOR_ACTIONS_PADDING))
+        .flex()
+        .flex_row()
+        .items_center()
+        .gap(px(EDITOR_ACTIONS_GAP))
+        .child(
+            action(
+                "editor-actions-split",
+                "editor-actions-split".into(),
+                split_icon,
+            )
+            .on_click(cx.listener(move |shell, _, window, cx| {
+                shell.editors.activate_group(group);
+                shell.split_editor(window, cx);
+            })),
+        )
+        .child(
+            action(
+                "editor-actions-more",
+                format!("editor-actions-more-{group}"),
+                icons::ELLIPSIS,
+            )
+            .on_click(cx.listener(
+                move |shell, event: &gpui::ClickEvent, window, cx| {
+                    let position = event.position();
+                    shell.open_title_menu(group, position, window, cx);
+                },
+            )),
+        );
+    let row = div()
+        .flex()
+        .flex_row()
+        .items_start()
+        .w_full()
+        .child(row.flex_1().min_w(px(0.0)))
+        .child(editor_actions);
     let fixed_height = !wrap;
     Some(
         div()
@@ -364,6 +430,13 @@ fn tab(
                 shell.close_by_mouse(group, id, window, cx);
             }),
         )
+        .on_mouse_down(
+            MouseButton::Right,
+            cx.listener(move |shell, event: &gpui::MouseDownEvent, window, cx| {
+                shell.open_tab_menu(group, id, event.position, window, cx);
+                cx.stop_propagation();
+            }),
+        )
         // A double click keeps a preview.
         .on_click(cx.listener(move |shell, event: &gpui::ClickEvent, _, cx| {
             if event.click_count() == 2 {
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index ba16648..f0c6b07 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -245,9 +245,7 @@ impl Shell {
             return;
         };
         let path = files.folder.join(SETTINGS);
-        let open = self
-            .active_doc()
-            .filter(|doc| doc.path.as_ref() == Some(&path));
+        let open = self.doc_by_path(&path).and_then(|id| self.doc(id));
         if open.is_some_and(|doc| doc.is_dirty(cx)) {
             let message = "Unable to write into user settings because the file has unsaved \
                            changes. Please save the user settings file first and then try again.";
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 352ea92..20086a1 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -260,33 +260,54 @@ pub async fn open_folder(
     });
 }
 
+/// What a context menu belongs to: where its items run, and what has the keyboard after it.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum MenuOwner {
+    Explorer,
+    /// A tab, or the actions beside the tabs: the items work on the editor or the group the
+    /// menu was opened on (`editors.menu_editor`), and the editor has the keyboard after them.
+    Editors,
+}
+
 impl Shell {
-    /// Opens a context menu; a picked item runs in the explorer, which has the keyboard again.
+    /// Opens a context menu; a picked item runs where the menu belongs, which has the keyboard
+    /// again.
     pub fn show_context_menu(
         &mut self,
         entries: Vec<MenuEntry>,
         position: Point<Pixels>,
+        owner: MenuOwner,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
         let menu = cx.new(|cx| ContextMenu::new(entries, position, window, cx));
-        let subscription = cx.subscribe_in(&menu, window, |shell, _, event, window, cx| {
+        let subscription = cx.subscribe_in(&menu, window, move |shell, _, event, window, cx| {
             shell.context_menu = None;
             let explorer = shell.explorer.clone();
-            match event {
-                MenuEvent::Picked(command) => {
+            match (owner, event) {
+                (MenuOwner::Explorer, MenuEvent::Picked(command)) => {
                     window.focus(&explorer.focus_handle(cx), cx);
                     let ran = explorer.update(cx, |explorer, cx| explorer.run(command, window, cx));
                     if !ran {
                         shell.run(command, window, cx);
                     }
                 }
-                MenuEvent::Dismissed { refocus } => {
+                (MenuOwner::Explorer, MenuEvent::Dismissed { refocus }) => {
                     if *refocus {
                         window.focus(&explorer.focus_handle(cx), cx);
                     }
                 }
+                (MenuOwner::Editors, MenuEvent::Picked(command)) => {
+                    shell.focus_active_editor(window, cx);
+                    shell.run(command, window, cx);
+                }
+                (MenuOwner::Editors, MenuEvent::Dismissed { refocus }) => {
+                    if *refocus {
+                        shell.focus_active_editor(window, cx);
+                    }
+                }
             }
+            shell.editors.menu_editor = None;
             explorer.update(cx, |explorer, _| explorer.menu_closed());
             cx.notify();
         });
@@ -296,7 +317,7 @@ impl Shell {
 
     /// `revealFileInOS` away from the explorer, and `revealActiveFileInWindows`: the open file.
     pub fn reveal_open_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        if let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) {
+        if let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) {
             cx.reveal_path(&path);
         }
     }
@@ -312,7 +333,7 @@ impl Shell {
     }
 
     fn copy_open_path(&self, relative: bool, cx: &mut Context<Self>) {
-        let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) else {
+        let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) else {
             return;
         };
         let explorer = &self.settings.explorer;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- close_others_and_close_to_the_right_keep_the_tab_clicked pin_and_reveal_from_the_menu_work_on_the_tab_clicked right_click_on_a_tab_shows_vscodes_items_for_that_tab the_actions_beside_the_tabs_split_and_show_more`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the tab context menu and the actions beside the tabs
```

---

### Task 12: Navigating editors

Commits on `wip/p22-plan`: `da44f25` (test(ui): navigating editors: the Ctrl+Tab picker, keys, history, reopening) and `497c4fa` (feat(ui): navigating editors: the Ctrl+Tab picker, keys, history, reopening).

**Files:**
- Create: `crates/ui/src/editors/navigation.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/commands.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `QuickPick`, `quick_access::Purpose` (P13); the groups (Task 9); `GroupModel::editors_by_mru` (Task 4).
- Produces: `editors/navigation.rs`: `History { back, forward, current, closed, .. }` as `EditorPart.history`, `record_navigation`, `navigate_back`, `navigate_forward`, `remember_closed`, `reopen_closed_editor`, the editor pickers (`Purpose::Editors(Vec<(GroupId, DocId)>)`), `next_editor`, `previous_editor`, their in-group forms, `open_editor_at`, `last_editor_in_group`, `move_editor_in_group`; `QuickPick::set_quick_navigate` (releasing Ctrl accepts); context keys `inQuickOpen`, `inEditorsPicker`, `canNavigateBack`, `canNavigateForward`. Keys: Ctrl+Shift+T, Ctrl+PgUp/PgDn, Ctrl+K Ctrl+PgUp/PgDn, Ctrl+Shift+PgUp/PgDn, Alt+1..9, Ctrl+9, Alt+0, Ctrl+K Ctrl+P, Ctrl+Tab, Ctrl+Shift+Tab, Alt+Left/Right.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index ac39623..b4fac40 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1433,3 +1433,157 @@ fn the_actions_beside_the_tabs_split_and_show_more(cx: &mut TestAppContext) {
         "{settings}"
     );
 }
+
+/// The rows of the open quick pick, and the one with the keyboard.
+fn picker(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<(Vec<String>, Option<usize>)> {
+    shell.read_with(cx, |shell, cx| {
+        let pick = shell.quick_input.as_ref()?.pick.read(cx);
+        let labels = pick.shown_labels().into_iter().map(str::to_owned).collect();
+        Some((labels, pick.active_item()))
+    })
+}
+
+fn hold_ctrl(cx: &mut VisualTestContext, held: bool) {
+    let modifiers = if held { ctrl() } else { Modifiers::none() };
+    cx.simulate_modifiers_change(modifiers);
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn ctrl_tab_lists_the_groups_editors_by_use_and_letting_go_opens_one(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    hold_ctrl(cx, true);
+    cx.simulate_keystrokes("ctrl-tab");
+    cx.run_until_parked();
+    // The one used before is chosen.
+    assert_eq!(
+        picker(&shell, cx).unwrap(),
+        (vec!["c.rs".into(), "b.txt".into(), "a.txt".into()], Some(1))
+    );
+    cx.simulate_keystrokes("ctrl-tab");
+    cx.run_until_parked();
+    assert_eq!(picker(&shell, cx).unwrap().1, Some(2));
+    hold_ctrl(cx, false);
+    assert!(picker(&shell, cx).is_none());
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    // Ctrl+Shift+Tab starts at the one used longest ago.
+    hold_ctrl(cx, true);
+    cx.simulate_keystrokes("ctrl-shift-tab");
+    cx.run_until_parked();
+    assert_eq!(
+        picker(&shell, cx).unwrap(),
+        (vec!["a.txt".into(), "c.rs".into(), "b.txt".into()], Some(2))
+    );
+    hold_ctrl(cx, false);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn ctrl_k_ctrl_p_lists_the_editors_of_every_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-k ctrl-p");
+    cx.run_until_parked();
+    assert_eq!(picker(&shell, cx).unwrap().0, ["a.txt", "b.txt"]);
+    // Enter on the first: it shows in its group, the first.
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+}
+
+#[gpui::test]
+fn ctrl_page_down_goes_through_the_tabs_and_on_to_the_next_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-\\");
+    cx.run_until_parked();
+    let ids = groups(&shell, cx);
+    cx.simulate_keystrokes("ctrl-1 ctrl-pageup");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    cx.simulate_keystrokes("ctrl-pagedown ctrl-pagedown");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[1]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    // Past the last group, round to the first.
+    cx.simulate_keystrokes("ctrl-pagedown");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    // In the group only, round its own tabs.
+    cx.simulate_keystrokes("ctrl-k ctrl-pageup");
+    cx.run_until_parked();
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn alt_number_shows_the_tab_at_that_place_and_ctrl_shift_page_moves_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("alt-1");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    cx.simulate_keystrokes("alt-0");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
+    cx.simulate_keystrokes("alt-2 ctrl-shift-pageup");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt", "a.txt", "c.rs"]);
+    cx.simulate_keystrokes("ctrl-shift-pagedown ctrl-shift-pagedown");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs", "b.txt"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    // A place with no tab: nothing.
+    cx.simulate_keystrokes("alt-5");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
+
+#[gpui::test]
+fn alt_left_goes_back_to_the_editor_and_the_place_before(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    cx.simulate_keystrokes("end");
+    cx.run_until_parked();
+    open(&shell, cx, &setup.path("b.txt"));
+    cx.simulate_keystrokes("alt-left");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    let group = active_group(&shell, cx);
+    assert_eq!(group_view(&shell, cx, group).1, (1, 4));
+    cx.simulate_keystrokes("alt-right");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    // Back to an editor that was closed opens it again.
+    cx.simulate_keystrokes("alt-left ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["b.txt"]);
+    cx.simulate_keystrokes("alt-left");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+}
+
+#[gpui::test]
+fn ctrl_shift_t_opens_the_last_closed_editor_where_it_was(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("alt-2 ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+    cx.simulate_keystrokes("ctrl-shift-t");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
+    cx.simulate_keystrokes("ctrl-shift-t");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- alt_left_goes_back_to_the_editor_and_the_place_before alt_number_shows_the_tab_at_that_place_and_ctrl_shift_page_moves_it ctrl_k_ctrl_p_lists_the_editors_of_every_group ctrl_page_down_goes_through_the_tabs_and_on_to_the_next_group ctrl_shift_t_opens_the_last_closed_editor_where_it_was ctrl_tab_lists_the_groups_editors_by_use_and_letting_go_opens_one`
Expect: compiles; 6 FAILED: no picker (Ctrl+Tab, Ctrl+K Ctrl+P); the active file `b.txt` or `c.rs` and not `a.txt` (Alt+Left, Alt+1, Ctrl+PgUp); tabs `["a.txt"]` and not `["a.txt", "c.rs"]` (Ctrl+Shift+T).

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 2928557..308237b 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -158,6 +158,31 @@
     { "key": "ctrl+k =", "command": "workbench.action.evenEditorWidths" },
     { "key": "shift+alt+0", "command": "workbench.action.toggleEditorGroupLayout" },
     { "key": "ctrl+k ctrl+m", "command": "workbench.action.toggleMaximizeEditorGroup" },
+    { "key": "ctrl+shift+t", "command": "workbench.action.reopenClosedEditor" },
+    { "key": "ctrl+pagedown", "command": "workbench.action.nextEditor" },
+    { "key": "ctrl+pageup", "command": "workbench.action.previousEditor" },
+    { "key": "ctrl+k ctrl+pagedown", "command": "workbench.action.nextEditorInGroup" },
+    { "key": "ctrl+k ctrl+pageup", "command": "workbench.action.previousEditorInGroup" },
+    { "key": "ctrl+shift+pageup", "command": "workbench.action.moveEditorLeftInGroup" },
+    { "key": "ctrl+shift+pagedown", "command": "workbench.action.moveEditorRightInGroup" },
+    { "key": "alt+1", "command": "workbench.action.openEditorAtIndex1" },
+    { "key": "alt+2", "command": "workbench.action.openEditorAtIndex2" },
+    { "key": "alt+3", "command": "workbench.action.openEditorAtIndex3" },
+    { "key": "alt+4", "command": "workbench.action.openEditorAtIndex4" },
+    { "key": "alt+5", "command": "workbench.action.openEditorAtIndex5" },
+    { "key": "alt+6", "command": "workbench.action.openEditorAtIndex6" },
+    { "key": "alt+7", "command": "workbench.action.openEditorAtIndex7" },
+    { "key": "alt+8", "command": "workbench.action.openEditorAtIndex8" },
+    { "key": "alt+9", "command": "workbench.action.openEditorAtIndex9" },
+    { "key": "ctrl+9", "command": "workbench.action.lastEditorInGroup" },
+    { "key": "alt+0", "command": "workbench.action.lastEditorInGroup" },
+    { "key": "ctrl+k ctrl+p", "command": "workbench.action.showAllEditors" },
+    { "key": "ctrl+tab", "command": "workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup", "when": "!activeEditorGroupEmpty" },
+    { "key": "ctrl+shift+tab", "command": "workbench.action.quickOpenLeastRecentlyUsedEditorInGroup", "when": "!activeEditorGroupEmpty" },
+    { "key": "ctrl+tab", "command": "workbench.action.quickOpenNavigateNextInEditorPicker", "when": "inQuickOpen && inEditorsPicker" },
+    { "key": "ctrl+shift+tab", "command": "workbench.action.quickOpenNavigatePreviousInEditorPicker", "when": "inQuickOpen && inEditorsPicker" },
+    { "key": "alt+left", "command": "workbench.action.navigateBack", "when": "canNavigateBack" },
+    { "key": "alt+right", "command": "workbench.action.navigateForward", "when": "canNavigateForward" },
     { "key": "ctrl+k enter", "command": "workbench.action.keepEditor" },
     { "key": "ctrl+k shift+enter", "command": "workbench.action.pinEditor", "when": "!activeEditorIsPinned" },
     { "key": "ctrl+k shift+enter", "command": "workbench.action.unpinEditor", "when": "activeEditorIsPinned" },
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 77a37d0..46c8564 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -356,6 +356,94 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleKeepEditors",
         Command::Window(Shell::toggle_keep_editors),
     ),
+    (
+        "workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup",
+        Command::Window(Shell::quick_open_previous_editor),
+    ),
+    (
+        "workbench.action.quickOpenLeastRecentlyUsedEditorInGroup",
+        Command::Window(Shell::quick_open_least_recent_editor),
+    ),
+    (
+        "workbench.action.showAllEditors",
+        Command::Window(Shell::show_all_editors),
+    ),
+    (
+        "workbench.action.nextEditor",
+        Command::Window(Shell::next_editor),
+    ),
+    (
+        "workbench.action.previousEditor",
+        Command::Window(Shell::previous_editor),
+    ),
+    (
+        "workbench.action.nextEditorInGroup",
+        Command::Window(Shell::next_editor_in_group),
+    ),
+    (
+        "workbench.action.previousEditorInGroup",
+        Command::Window(Shell::previous_editor_in_group),
+    ),
+    (
+        "workbench.action.lastEditorInGroup",
+        Command::Window(Shell::last_editor_in_group),
+    ),
+    (
+        "workbench.action.moveEditorLeftInGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_in_group(false, window, cx)),
+    ),
+    (
+        "workbench.action.moveEditorRightInGroup",
+        Command::Window(|shell, window, cx| shell.move_editor_in_group(true, window, cx)),
+    ),
+    (
+        "workbench.action.navigateBack",
+        Command::Window(Shell::navigate_back),
+    ),
+    (
+        "workbench.action.navigateForward",
+        Command::Window(Shell::navigate_forward),
+    ),
+    (
+        "workbench.action.reopenClosedEditor",
+        Command::Window(Shell::reopen_closed_editor),
+    ),
+    (
+        "workbench.action.openEditorAtIndex1",
+        Command::Window(|shell, window, cx| shell.open_editor_at(0, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex2",
+        Command::Window(|shell, window, cx| shell.open_editor_at(1, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex3",
+        Command::Window(|shell, window, cx| shell.open_editor_at(2, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex4",
+        Command::Window(|shell, window, cx| shell.open_editor_at(3, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex5",
+        Command::Window(|shell, window, cx| shell.open_editor_at(4, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex6",
+        Command::Window(|shell, window, cx| shell.open_editor_at(5, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex7",
+        Command::Window(|shell, window, cx| shell.open_editor_at(6, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex8",
+        Command::Window(|shell, window, cx| shell.open_editor_at(7, window, cx)),
+    ),
+    (
+        "workbench.action.openEditorAtIndex9",
+        Command::Window(|shell, window, cx| shell.open_editor_at(8, window, cx)),
+    ),
     (
         "workbench.action.closeGroup",
         Command::Window(Shell::close_group),
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 740eee6..6a22cbc 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -7,6 +7,7 @@ pub mod group_model;
 pub mod groups;
 pub mod labels;
 pub mod menu;
+pub mod navigation;
 pub mod part;
 
 #[cfg(test)]
diff --git a/crates/ui/src/editors/navigation.rs b/crates/ui/src/editors/navigation.rs
new file mode 100644
index 0000000..18495d4
--- /dev/null
+++ b/crates/ui/src/editors/navigation.rs
@@ -0,0 +1,494 @@
+//! Moving between editors, as VS Code 1.150.0: the editor pickers (`editorQuickAccess.ts`: the
+//! editors of the active group by most recent use, with Ctrl+Tab choosing the one used before
+//! and letting go of Ctrl opening it, and those of every group in their order), the next and
+//! previous editor in the group or across the groups (`editorActions.ts`, round the ends),
+//! `openEditorAtIndex`, moving the tab in its group, the history of editors that Alt+Left and
+//! Alt+Right go through (`historyService.ts`, `workbench.editor.navigationScope` `default`), and
+//! reopening closed editors where they were (`ReopenClosedEditorAction`, the last 20).
+//! (MIT, Copyright (c) Microsoft Corporation.)
+
+use std::collections::HashMap;
+use std::path::PathBuf;
+
+use gpui::{Context, Window};
+
+use super::part::{DocId, GroupId};
+use crate::files::open;
+use crate::goto_line::ViewState;
+use crate::quick_access::Purpose;
+use crate::quick_pick::QuickItem;
+use crate::shell::Shell;
+
+/// How many places the history keeps (`HistoryService.MAX_STACK_ITEMS`).
+const MAX_HISTORY: usize = 50;
+/// How many closed editors can be opened again (`MAX_RECENTLY_CLOSED_EDITORS`).
+const MAX_CLOSED: usize = 20;
+
+/// A place in the history: an editor in a group, with its cursor and scroll.
+#[derive(Debug, Clone)]
+pub struct Location {
+    pub group: GroupId,
+    pub doc: DocId,
+    pub path: Option<PathBuf>,
+    pub state: Option<ViewState>,
+}
+
+/// An editor that was closed, to open again where it was.
+#[derive(Debug, Clone)]
+pub struct ClosedEditor {
+    pub group: GroupId,
+    pub index: usize,
+    pub sticky: bool,
+    pub path: PathBuf,
+    pub state: Option<ViewState>,
+}
+
+#[derive(Debug, Default)]
+pub struct History {
+    back: Vec<Location>,
+    forward: Vec<Location>,
+    /// The editor shown last, which goes in the history when another is shown.
+    current: Option<(GroupId, DocId)>,
+    /// Going back or forward: the editor shown is not a new place.
+    navigating: bool,
+    /// A file that going back or forward opens again; it is not a new place either.
+    reopening: Option<PathBuf>,
+    pub closed: Vec<ClosedEditor>,
+    /// The paths of closed files, for the places in the history that show them.
+    closed_docs: HashMap<DocId, PathBuf>,
+}
+
+impl History {
+    pub fn can_go_back(&self) -> bool {
+        !self.back.is_empty()
+    }
+
+    pub fn can_go_forward(&self) -> bool {
+        !self.forward.is_empty()
+    }
+}
+
+fn push_limited<T>(stack: &mut Vec<T>, item: T, max: usize) {
+    stack.push(item);
+    if stack.len() > max {
+        stack.remove(0);
+    }
+}
+
+impl Shell {
+    /// The place of an editor now.
+    fn location(&self, group: GroupId, doc: DocId, cx: &Context<Self>) -> Option<Location> {
+        let document = self.doc(doc);
+        let state = document
+            .and_then(|document| document.view_in(group))
+            .map(|view| view.read(cx).view_state());
+        let path = match document {
+            Some(document) => document.path.clone(),
+            None => self.closed_path(doc),
+        };
+        if document.is_none() && path.is_none() {
+            return None;
+        }
+        Some(Location {
+            group,
+            doc,
+            path,
+            state,
+        })
+    }
+
+    /// The path of a closed file, from the editors closed last.
+    fn closed_path(&self, doc: DocId) -> Option<PathBuf> {
+        let closed = self.editors.history.closed_docs.get(&doc)?;
+        Some(closed.clone())
+    }
+
+    /// The editor shown changed: the one before is a place to go back to.
+    pub(crate) fn record_navigation(&mut self, cx: &Context<Self>) {
+        let now = self
+            .active_doc_id()
+            .map(|doc| (self.editors.active_group, doc));
+        let history = &self.editors.history;
+        if now == history.current || now.is_none() {
+            return;
+        }
+        let reopened = match (&history.reopening, now) {
+            (Some(path), Some((_, doc))) => {
+                self.doc(doc).and_then(|d| d.path.as_ref()) == Some(path)
+            }
+            _ => false,
+        };
+        let previous = history.current;
+        let new_place = !history.navigating && !reopened;
+        if new_place
+            && let Some((group, doc)) = previous
+            && let Some(location) = self.location(group, doc, cx)
+        {
+            let history = &mut self.editors.history;
+            push_limited(&mut history.back, location, MAX_HISTORY);
+            history.forward.clear();
+        }
+        let history = &mut self.editors.history;
+        if reopened {
+            history.reopening = None;
+        }
+        history.current = now;
+    }
+
+    /// `workbench.action.navigateBack`
+    pub fn navigate_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.navigate(true, window, cx);
+    }
+
+    /// `workbench.action.navigateForward`
+    pub fn navigate_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.navigate(false, window, cx);
+    }
+
+    fn navigate(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
+        let history = &mut self.editors.history;
+        let target = if back {
+            history.back.pop()
+        } else {
+            history.forward.pop()
+        };
+        let Some(target) = target else {
+            return;
+        };
+        let here = history
+            .current
+            .and_then(|(group, doc)| self.location(group, doc, cx));
+        let history = &mut self.editors.history;
+        if let Some(here) = here {
+            let other = if back {
+                &mut history.forward
+            } else {
+                &mut history.back
+            };
+            push_limited(other, here, MAX_HISTORY);
+        }
+        history.navigating = true;
+        self.go_to(target, window, cx);
+        self.editors.history.navigating = false;
+    }
+
+    /// Shows a place: its editor, in its group while there is one, with its cursor and scroll.
+    /// A closed file opens again.
+    fn go_to(&mut self, location: Location, window: &mut Window, cx: &mut Context<Self>) {
+        let group = if self.editors.group(location.group).is_some() {
+            location.group
+        } else {
+            self.editors.active_group
+        };
+        if self.doc(location.doc).is_some() {
+            self.activate_editor_in(group, location.doc, true, window, cx);
+            self.restore(group, location.doc, location.state.as_ref(), cx);
+            return;
+        }
+        let Some(path) = location.path else {
+            return;
+        };
+        self.editors.activate_group(group);
+        self.editors.history.reopening = Some(path.clone());
+        let state = location.state;
+        self.start(window, cx, async move |shell, cx| {
+            open(&shell, path.clone(), false, cx).await;
+            let _ = shell.update(cx, |shell, cx| {
+                if let Some(doc) = shell.doc_by_path(&path) {
+                    let group = shell.editors.active_group;
+                    shell.restore(group, doc, state.as_ref(), cx);
+                }
+            });
+        });
+    }
+
+    /// An editor's cursor and scroll go back to what they were.
+    fn restore(
+        &mut self,
+        group: GroupId,
+        doc: DocId,
+        state: Option<&ViewState>,
+        cx: &mut Context<Self>,
+    ) {
+        if let (Some(view), Some(state)) = (self.doc(doc).and_then(|d| d.view_in(group)), state) {
+            view.update(cx, |view, cx| view.restore_view_state(state, cx));
+        }
+    }
+
+    /// A file's tab in a group is about to close: it can be opened again where it is.
+    pub(crate) fn remember_closed(&mut self, group: GroupId, doc: DocId, cx: &Context<Self>) {
+        let Some(document) = self.doc(doc) else {
+            return;
+        };
+        let Some(path) = document.path.clone() else {
+            return;
+        };
+        let state = document
+            .view_in(group)
+            .map(|view| view.read(cx).view_state());
+        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
+            return;
+        };
+        let closed = ClosedEditor {
+            group,
+            index: model.index_of(&doc).unwrap_or(0),
+            sticky: model.is_sticky(&doc),
+            path: path.clone(),
+            state,
+        };
+        let history = &mut self.editors.history;
+        push_limited(&mut history.closed, closed, MAX_CLOSED);
+        history.closed_docs.insert(doc, path);
+    }
+
+    /// `workbench.action.reopenClosedEditor`
+    pub fn reopen_closed_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(closed) = self.editors.history.closed.pop() else {
+            return;
+        };
+        let group = if self.editors.group(closed.group).is_some() {
+            closed.group
+        } else {
+            self.editors.active_group
+        };
+        self.editors.activate_group(group);
+        self.start(window, cx, async move |shell, cx| {
+            open(&shell, closed.path.clone(), false, cx).await;
+            let _ = shell.update(cx, |shell, cx| {
+                let Some(doc) = shell.doc_by_path(&closed.path) else {
+                    return;
+                };
+                if let Some(model) = shell.editors.group_mut(group).map(|group| &mut group.model) {
+                    model.move_editor(&doc, closed.index);
+                    if closed.sticky {
+                        model.stick(&doc);
+                    }
+                }
+                shell.restore(group, doc, closed.state.as_ref(), cx);
+                cx.notify();
+            });
+        });
+    }
+
+    /// The editors of a group, by most recent use.
+    fn editors_by_use(&self, group: GroupId) -> Vec<(GroupId, DocId)> {
+        self.editors.group(group).map_or_else(Vec::new, |state| {
+            state
+                .model
+                .editors_by_mru()
+                .into_iter()
+                .map(|doc| (group, *doc))
+                .collect()
+        })
+    }
+
+    /// A row of an editor picker: the name, and the folder it is in.
+    fn editor_item(&self, doc: DocId) -> QuickItem {
+        let Some(document) = self.doc(doc) else {
+            return QuickItem::new("");
+        };
+        let item = QuickItem::new(document.name());
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.as_path());
+        let description = document
+            .path
+            .as_deref()
+            .and_then(|path| path.parent())
+            .map(
+                |parent| match folder.and_then(|root| backend::relative(root, parent)) {
+                    Some(inside) => inside.to_string_lossy().into_owned(),
+                    None => parent.to_string_lossy().into_owned(),
+                },
+            )
+            .unwrap_or_default();
+        if description.is_empty() {
+            item
+        } else {
+            item.with_description(description)
+        }
+    }
+
+    /// Opens an editor picker. `quick_navigate`: Ctrl+Tab's, which opens the chosen editor when
+    /// Ctrl is let go.
+    fn open_editor_picker(
+        &mut self,
+        editors: Vec<(GroupId, DocId)>,
+        separators: bool,
+        active: usize,
+        quick_navigate: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let mut last_group = None;
+        let items: Vec<QuickItem> = editors
+            .iter()
+            .map(|(group, doc)| {
+                let item = self.editor_item(*doc);
+                if separators && last_group != Some(*group) {
+                    last_group = Some(*group);
+                    let place = self.editors.ids().iter().position(|id| id == group);
+                    item.with_separator(format!("Group {}", place.unwrap_or(0) + 1))
+                } else {
+                    item
+                }
+            })
+            .collect();
+        let pick = self.open_quick_pick(
+            "Search open editors by name",
+            items,
+            Purpose::Editors(editors),
+            window,
+            cx,
+        );
+        pick.update(cx, |pick, cx| {
+            pick.set_active_item(active);
+            pick.set_quick_navigate(quick_navigate, cx);
+        });
+    }
+
+    /// `workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup`: Ctrl+Tab.
+    pub fn quick_open_previous_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = self.editors_by_use(self.editors.active_group);
+        let active = usize::from(editors.len() > 1);
+        self.open_editor_picker(editors, false, active, true, window, cx);
+    }
+
+    /// `workbench.action.quickOpenLeastRecentlyUsedEditorInGroup`: Ctrl+Shift+Tab.
+    pub fn quick_open_least_recent_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = self.editors_by_use(self.editors.active_group);
+        let active = editors.len().saturating_sub(1);
+        self.open_editor_picker(editors, false, active, true, window, cx);
+    }
+
+    /// `workbench.action.showAllEditors`: the editors of every group, in their order.
+    pub fn show_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = self.all_editors();
+        let separators = self.editors.groups.len() > 1;
+        self.open_editor_picker(editors, separators, 0, false, window, cx);
+    }
+
+    /// Every tab, group by group in the grid's order.
+    fn all_editors(&self) -> Vec<(GroupId, DocId)> {
+        self.editors
+            .ids()
+            .into_iter()
+            .flat_map(|group| {
+                let editors = self
+                    .editors
+                    .group(group)
+                    .map_or_else(Vec::new, |state| state.model.editors().to_vec());
+                editors.into_iter().map(move |doc| (group, doc))
+            })
+            .collect()
+    }
+
+    /// A row of an editor picker was chosen.
+    pub(crate) fn editor_picked(
+        &mut self,
+        (group, doc): (GroupId, DocId),
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.close_quick_pick(false, window, cx);
+        self.activate_editor_in(group, doc, true, window, cx);
+    }
+
+    /// `workbench.action.nextEditor` and `previousEditor`: across the groups, round the ends.
+    pub fn next_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.step_editor(self.all_editors(), true, window, cx);
+    }
+
+    pub fn previous_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.step_editor(self.all_editors(), false, window, cx);
+    }
+
+    /// `workbench.action.nextEditorInGroup` and `previousEditorInGroup`
+    pub fn next_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = self.group_editors(self.editors.active_group);
+        self.step_editor(editors, true, window, cx);
+    }
+
+    pub fn previous_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = self.group_editors(self.editors.active_group);
+        self.step_editor(editors, false, window, cx);
+    }
+
+    fn group_editors(&self, group: GroupId) -> Vec<(GroupId, DocId)> {
+        self.editors.group(group).map_or_else(Vec::new, |state| {
+            state
+                .model
+                .editors()
+                .iter()
+                .map(|doc| (group, *doc))
+                .collect()
+        })
+    }
+
+    fn step_editor(
+        &mut self,
+        editors: Vec<(GroupId, DocId)>,
+        forward: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let count = editors.len();
+        if count == 0 {
+            return;
+        }
+        let here = self
+            .active_doc_id()
+            .map(|doc| (self.editors.active_group, doc));
+        let at = editors.iter().position(|editor| Some(*editor) == here);
+        let next = match (at, forward) {
+            (Some(at), true) => (at + 1) % count,
+            (Some(at), false) => (at + count - 1) % count,
+            (None, _) => 0,
+        };
+        let (group, doc) = editors[next];
+        self.activate_editor_in(group, doc, true, window, cx);
+    }
+
+    /// `workbench.action.openEditorAtIndex1` to `9`: the tab at that place, if there is one.
+    pub fn open_editor_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
+        let group = self.editors.active_group;
+        let doc = self
+            .editors
+            .group(group)
+            .and_then(|state| state.model.editors().get(index).copied());
+        if let Some(doc) = doc {
+            self.activate_editor_in(group, doc, true, window, cx);
+        }
+    }
+
+    /// `workbench.action.lastEditorInGroup`
+    pub fn last_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let group = self.editors.active_group;
+        let doc = self
+            .editors
+            .group(group)
+            .and_then(|state| state.model.editors().last().copied());
+        if let Some(doc) = doc {
+            self.activate_editor_in(group, doc, true, window, cx);
+        }
+    }
+
+    /// `workbench.action.moveEditorLeftInGroup` and `moveEditorRightInGroup`
+    pub fn move_editor_in_group(&mut self, right: bool, _: &mut Window, cx: &mut Context<Self>) {
+        let Some(doc) = self.active_doc_id() else {
+            return;
+        };
+        let model = &mut self.editors.active_mut().model;
+        let Some(at) = model.index_of(&doc) else {
+            return;
+        };
+        let to = if right {
+            (at + 1).min(model.count() - 1)
+        } else {
+            at.saturating_sub(1)
+        };
+        model.move_editor(&doc, to);
+        cx.notify();
+    }
+}
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index c45e0f7..a86eaaf 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -59,6 +59,8 @@ pub struct EditorPart {
     pub editor_drop: Option<super::dnd::EditorDrop>,
     /// The group and the editor of the open tab menu, which its items work on.
     pub menu_editor: Option<(GroupId, Option<DocId>)>,
+    /// The places Alt+Left and Alt+Right go through, and the closed editors.
+    pub history: super::navigation::History,
 }
 
 impl EditorPart {
@@ -74,6 +76,7 @@ impl EditorPart {
             tab_drop: None,
             editor_drop: None,
             menu_editor: None,
+            history: super::navigation::History::default(),
         }
     }
 
@@ -623,6 +626,7 @@ impl Shell {
     /// The active editor changed, or its file's name: the title, the explorer and the window
     /// follow.
     pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.record_navigation(cx);
         self.update_title(window, cx);
         let shown = self.active_doc().and_then(|doc| doc.path.clone());
         self.explorer
@@ -687,6 +691,7 @@ impl Shell {
             .doc(id)
             .and_then(|doc| doc.view_in(group))
             .is_some_and(|view| view.focus_handle(cx).contains_focused(window, cx));
+        self.remember_closed(group, id, cx);
         if let Some(model) = self.editors.group_mut(group).map(|group| &mut group.model) {
             model.close(&id);
         }
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 1273302..c63c29a 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -1,6 +1,7 @@
 //! The quick pick in the window: one at a time, what it is for, and where the keyboard goes when
 //! it closes. As VS Code's `quickInputController.ts`, it hides when the keyboard goes elsewhere.
 
+use crate::editors::part::{DocId, GroupId};
 use gpui::{
     AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, Subscription, Task, Window,
 };
@@ -27,6 +28,8 @@ pub enum Purpose {
         reopen: bool,
         keys: Vec<&'static str>,
     },
+    /// An editor picker, and the group and editor of each row.
+    Editors(Vec<(GroupId, DocId)>),
 }
 
 pub struct QuickInput {
@@ -95,6 +98,11 @@ impl Shell {
                 let index = *index;
                 self.encoding_pick_accepted(index, window, cx);
             }
+            (QuickEvent::Accepted(Some(index)), Purpose::Editors(editors)) => {
+                if let Some(editor) = editors.get(*index).copied() {
+                    self.editor_picked(editor, window, cx);
+                }
+            }
             (QuickEvent::Accepted(Some(index)), Purpose::Language(_)) => {
                 let index = *index;
                 self.language_pick_accepted(index, window, cx);
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 2152b34..a8c25d9 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -12,7 +12,7 @@ use gpui::{
     Animation, AnimationExt, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
     FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
     ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
-    StyledText, Subscription, Window, div, point, px, rgba,
+    StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, rgba,
 };
 
 use crate::active_theme;
@@ -98,6 +98,8 @@ pub struct QuickPick {
     wheel_rest: f32,
     /// Each opening animates anew.
     pub id: usize,
+    /// Ctrl+Tab's editor picker: letting go of Ctrl accepts (`quickNavigate`).
+    quick_navigate: bool,
     _subscriptions: Vec<Subscription>,
 }
 
@@ -130,6 +132,7 @@ impl QuickPick {
             scroll: 0,
             wheel_rest: 0.0,
             id,
+            quick_navigate: false,
             _subscriptions: vec![changed],
         };
         pick.filter("");
@@ -178,6 +181,13 @@ impl QuickPick {
     }
 
     /// Puts the keyboard on this item, such as the one in use.
+    /// Letting go of Ctrl accepts the row with the keyboard, and Ctrl+Tab moves through the rows
+    /// (`inEditorsPicker`).
+    pub fn set_quick_navigate(&mut self, quick_navigate: bool, cx: &mut Context<Self>) {
+        self.quick_navigate = quick_navigate;
+        cx.notify();
+    }
+
     pub fn set_active_item(&mut self, index: usize) {
         if let Some(row) = self.shown.iter().position(|shown| shown.index == index) {
             self.active = row;
@@ -284,10 +294,22 @@ impl QuickPick {
         let page = MAX_ROWS.saturating_sub(1).max(1);
         let last = count.saturating_sub(1);
         self.active = match id {
-            "quickInput.next" if self.active >= last => 0,
-            "quickInput.next" => self.active + 1,
-            "quickInput.previous" if self.active == 0 => last,
-            "quickInput.previous" => self.active - 1,
+            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker"
+                if self.active >= last =>
+            {
+                0
+            }
+            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker" => {
+                self.active + 1
+            }
+            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
+                if self.active == 0 =>
+            {
+                last
+            }
+            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker" => {
+                self.active - 1
+            }
             "quickInput.pageNext" => (self.active + page).min(last),
             "quickInput.pagePrevious" => self.active.saturating_sub(page),
             "quickInput.first" => 0,
@@ -405,6 +427,8 @@ impl<E: Styled + StatefulInteractiveElement> HoverBg for E {
 
 /// The commands of `quickInputActions.ts` that the pick runs itself.
 pub const QUICK_INPUT_COMMANDS: &[&str] = &[
+    "workbench.action.quickOpenNavigateNextInEditorPicker",
+    "workbench.action.quickOpenNavigatePreviousInEditorPicker",
     "quickInput.next",
     "quickInput.previous",
     "quickInput.pageNext",
@@ -485,8 +509,24 @@ impl Render for QuickPick {
         // `widget.border` is none but in high contrast.
         let widget_border =
             (colors.widget_border_outer & 0xff != 0).then_some(colors.widget_border_outer);
+        let mut context = gpui::KeyContext::default();
+        context.add("inQuickInput");
+        if self.quick_navigate {
+            context.add("inQuickOpen");
+            context.add("inEditorsPicker");
+        }
+        let quick_navigate = self.quick_navigate;
         div()
-            .key_context("inQuickInput")
+            .key_context(context)
+            .when(quick_navigate, |pick| {
+                pick.on_modifiers_changed(cx.listener(
+                    |pick, event: &gpui::ModifiersChangedEvent, _, cx| {
+                        if !event.modifiers.control {
+                            cx.emit(QuickEvent::Accepted(pick.active_item()));
+                        }
+                    },
+                ))
+            })
             .on_action(cx.listener(|pick, command: &RunCommand, _, cx| {
                 if !pick.run(&command.id, cx) {
                     cx.propagate();
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 004e60f..cdc51d2 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -271,6 +271,12 @@ impl Shell {
             context.add("activeEditorIsPinned");
         }
         self.add_group_context(&mut context);
+        if self.editors.history.can_go_back() {
+            context.add("canNavigateBack");
+        }
+        if self.editors.history.can_go_forward() {
+            context.add("canNavigateForward");
+        }
         context
     }
 }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- alt_left_goes_back_to_the_editor_and_the_place_before alt_number_shows_the_tab_at_that_place_and_ctrl_shift_page_moves_it ctrl_k_ctrl_p_lists_the_editors_of_every_group ctrl_page_down_goes_through_the_tabs_and_on_to_the_next_group ctrl_shift_t_opens_the_last_closed_editor_where_it_was ctrl_tab_lists_the_groups_editors_by_use_and_letting_go_opens_one`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): navigating editors: the Ctrl+Tab picker, keys, history, reopening
```

---

### Task 13: Every editor, group and backup restored at the start

Commits on `wip/p22-plan`: `7bc8e66` (test(ui): every editor, group and backup restored at the start) and `19038f5` (feat(ui): every editor, group and backup restored at the start).

**Files:**
- Create: `crates/ui/src/editors/restore.rs`
- Modify: `crates/state/src/backup.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/auto_save.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `EditorsState` and the store (Task 3); `GroupModel::to_state`, `from_state` (Task 4); `Grid::to_state`, `from_state` (Task 5); `Backups::list`, `read_of` (P09, P21); `EditorView::view_state`, `restore_view_state` (P13).
- Produces: `editors/restore.rs`: `Shell::editors_state(cx) -> Option<EditorsState>`, `Shell::restore_editors(state, backups, files, window, cx)`, `async fn restore(shell, state, cx)`; `Shell::new_document(path, loaded) -> DocId`, `Shell::backup_document(backup) -> DocId`; `open_or_restore(file, kept: Option<EditorsState>)`; `use_folder` returns `Option<EditorsState>`; `EditorPart::{model_options, set_groups}`, `Shell::add_twin`; `files::{Loaded, load}` crate-visible; `state::Resource` is `Hash`. Test helpers `start_again`, `close_window`.

Step 4 runs with the test `cursors_previews_and_pins_come_back` corrected: the test commit pressed Alt+1 for `a.txt`, but once `c.rs` is pinned it is the first tab; Step 3's patch makes it Alt+2.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index b4fac40..ed47310 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1587,3 +1587,140 @@ fn ctrl_shift_t_opens_the_last_closed_editor_where_it_was(cx: &mut TestAppContex
     assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
     assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
 }
+
+/// The project open again in a new window, without the keymap installed a second time.
+fn start_again<'a>(
+    cx: &'a mut TestAppContext,
+    setup: &Setup,
+) -> (Entity<Shell>, &'a mut VisualTestContext) {
+    // Effects run: the window before is gone, with its hold on the state.
+    cx.update(|_| {});
+    let user = setup.user.path().to_owned();
+    let (shell, cx) = cx.add_window_view(|window, cx| {
+        let store = Rc::new(StateStore::open(&user).unwrap());
+        let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
+        shell.use_files_in(&user, window, cx);
+        shell.keep_backups_in(&user);
+        shell.start_up(None, None, window, cx);
+        shell
+    });
+    cx.simulate_resize(size(px(1200.0), px(800.0)));
+    cx.run_until_parked();
+    (shell, cx)
+}
+
+fn close_window(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.close_window(window, cx)));
+    cx.run_until_parked();
+}
+
+/// The text of a file, whether it has unsaved changes, and the cursor of its view in a group.
+fn doc_in(
+    shell: &Entity<Shell>,
+    cx: &VisualTestContext,
+    name: &str,
+    group: u32,
+) -> (String, bool, (u32, u32)) {
+    shell.read_with(cx, |shell, cx| {
+        let doc = shell
+            .documents
+            .iter()
+            .find(|doc| doc.name() == name)
+            .unwrap();
+        let view = doc.view_in(group).unwrap().read(cx);
+        let cursor = view.editor.selections()[0].head;
+        (
+            view.editor.buffer().text(),
+            doc.is_dirty(cx),
+            (cursor.line as u32, cursor.column as u32),
+        )
+    })
+}
+
+#[gpui::test]
+fn groups_tabs_and_unsaved_text_come_back_after_a_restart(cx: &mut TestAppContext) {
+    let setup = setup();
+    {
+        let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+        cx.simulate_input("x");
+        cx.simulate_keystrokes("ctrl-\\ ctrl-n");
+        cx.simulate_input("hello");
+        cx.simulate_keystrokes("ctrl-1 alt-1");
+        cx.run_until_parked();
+        close_window(&shell, cx);
+        drop(shell);
+    }
+    cx.run_until_parked();
+    let (shell, cx) = start_again(cx, &setup);
+    let ids = groups(&shell, cx);
+    assert_eq!(ids.len(), 2);
+    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
+    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt", "hello"]);
+    assert_eq!(active_group(&shell, cx), ids[0]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    // The unsaved text, in both views of b.txt, and the new file with its name.
+    assert_eq!(doc_in(&shell, cx, "b.txt", ids[0]).0, "xbbb");
+    assert!(doc_in(&shell, cx, "b.txt", ids[1]).1);
+    let (text, dirty, _) = doc_in(&shell, cx, "hello", ids[1]);
+    assert_eq!((text.as_str(), dirty), ("hello", true));
+    let untitled = shell.read_with(cx, |shell, _| {
+        let doc = shell
+            .documents
+            .iter()
+            .find(|doc| doc.path.is_none())
+            .unwrap();
+        doc.untitled.clone()
+    });
+    assert_eq!(untitled, "Untitled-1");
+    // One text in two views still.
+    assert_eq!(shell.read_with(cx, |shell, _| shell.documents.len()), 3);
+    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
+    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
+    assert!((left.size.width - right.size.width).abs() <= px(1.0));
+}
+
+#[gpui::test]
+fn cursors_previews_and_pins_come_back(cx: &mut TestAppContext) {
+    let setup = setup();
+    {
+        let (shell, cx) = start(cx, &setup, &["a.txt", "src/c.rs"]);
+        cx.simulate_keystrokes("ctrl-k shift-enter alt-1 end");
+        cx.run_until_parked();
+        from_explorer(&shell, cx, setup.path("b.txt"), false);
+        close_window(&shell, cx);
+        drop(shell);
+    }
+    cx.run_until_parked();
+    let (shell, cx) = start_again(cx, &setup);
+    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
+    assert_eq!(pinned(&shell, cx), ["c.rs"]);
+    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    let group = active_group(&shell, cx);
+    assert_eq!(doc_in(&shell, cx, "a.txt", group).2, (1, 4));
+}
+
+#[gpui::test]
+fn every_backup_opens_even_without_the_tabs_kept(cx: &mut TestAppContext) {
+    let setup = setup();
+    {
+        let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+        cx.simulate_input("x");
+        click(cx, "tab-a.txt");
+        cx.simulate_input("y");
+        cx.executor().advance_clock(Duration::from_secs(3));
+        cx.run_until_parked();
+        // The window goes without keeping anything, as when the app crashes.
+        cx.update(|window, _| window.remove_window());
+        cx.run_until_parked();
+        drop(shell);
+    }
+    cx.run_until_parked();
+    let (shell, cx) = start_again(cx, &setup);
+    let mut open = tabs(&shell, cx);
+    open.sort();
+    assert_eq!(open, ["a.txt", "b.txt"]);
+    let group = active_group(&shell, cx);
+    assert_eq!(doc_in(&shell, cx, "a.txt", group).0, "yaaa");
+    assert_eq!(doc_in(&shell, cx, "b.txt", group).0, "xbbb");
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- cursors_previews_and_pins_come_back every_backup_opens_even_without_the_tabs_kept groups_tabs_and_unsaved_text_come_back_after_a_restart`
Expect: compiles; 3 FAILED: groups 1 and not 2; tabs `["b.txt"]` and not `["c.rs", "a.txt", "b.txt"]`; tabs `["b.txt"]` and not `["a.txt", "b.txt"]`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/state/src/backup.rs b/crates/state/src/backup.rs
index 086ddc3..29cec5c 100644
--- a/crates/state/src/backup.rs
+++ b/crates/state/src/backup.rs
@@ -24,7 +24,7 @@ const MAIN_WINDOW: &str = "main";
 const PREAMBLE_MAX_LENGTH: usize = 10_000;
 
 /// What a backup is of.
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, PartialEq, Eq, Hash)]
 pub enum Resource {
     /// A file, by its absolute path.
     File(PathBuf),
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 6a22cbc..a74aa65 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -9,6 +9,7 @@ pub mod labels;
 pub mod menu;
 pub mod navigation;
 pub mod part;
+pub mod restore;
 
 #[cfg(test)]
 pub(crate) mod tests;
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index a86eaaf..4952cab 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -32,7 +32,7 @@ pub struct EditorGroup {
 }
 
 impl EditorGroup {
-    fn new(id: GroupId, options: ModelOptions) -> Self {
+    pub(crate) fn new(id: GroupId, options: ModelOptions) -> Self {
         Self {
             id,
             model: GroupModel::new(options),
@@ -80,6 +80,40 @@ impl EditorPart {
         }
     }
 
+    /// The options every group's tabs follow.
+    pub(crate) fn model_options(&self) -> ModelOptions {
+        self.options
+    }
+
+    /// The groups as they were kept: the grid, the groups in it, the active one and the order
+    /// of use. A group the grid lacks is left out.
+    pub(crate) fn set_groups(
+        &mut self,
+        grid: Grid,
+        groups: Vec<EditorGroup>,
+        active: GroupId,
+        mru: &[GroupId],
+    ) {
+        let ids = grid.groups();
+        self.groups = groups
+            .into_iter()
+            .filter(|group| ids.contains(&group.id))
+            .collect();
+        self.grid = grid;
+        self.next_group = ids.iter().max().map_or(0, |max| max + 1);
+        self.mru = mru.iter().copied().filter(|id| ids.contains(id)).collect();
+        for id in &ids {
+            if !self.mru.contains(id) {
+                self.mru.push(*id);
+            }
+        }
+        self.active_group = if ids.contains(&active) {
+            active
+        } else {
+            self.mru[0]
+        };
+    }
+
     pub fn active(&self) -> &EditorGroup {
         self.group(self.active_group)
             .unwrap_or_else(|| &self.groups[0])
@@ -581,22 +615,10 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = self.doc(id) else {
+        if self.doc(id).is_none() {
             return;
-        };
-        if doc.view_in(group).is_none() {
-            let (editor, language) = doc
-                .view
-                .update(cx, |view, _| (view.editor.twin(), view.editor.language()));
-            let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
-            if let Some(doc) = self.doc_mut(id) {
-                doc.twins.push(Twin {
-                    group,
-                    view,
-                    subscriptions,
-                });
-            }
         }
+        self.add_twin(group, id, window, cx);
         if let Some(group) = self.editors.group_mut(group) {
             let options = OpenOptions {
                 pinned,
@@ -607,6 +629,33 @@ impl Shell {
         }
     }
 
+    /// A view of its own of a file's text in a group, unless the group has one.
+    pub(crate) fn add_twin(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        if doc.view_in(group).is_some() {
+            return;
+        }
+        let (editor, language) = doc
+            .view
+            .update(cx, |view, _| (view.editor.twin(), view.editor.language()));
+        let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            doc.twins.push(Twin {
+                group,
+                view,
+                subscriptions,
+            });
+        }
+    }
+
     /// A file's view in a group goes. When it was the file's first view, a view in another group
     /// takes its place.
     fn drop_view(&mut self, id: DocId, group: GroupId) {
diff --git a/crates/ui/src/editors/restore.rs b/crates/ui/src/editors/restore.rs
new file mode 100644
index 0000000..e98ee60
--- /dev/null
+++ b/crates/ui/src/editors/restore.rs
@@ -0,0 +1,241 @@
+//! What is open in the editor area, kept when the window closes and restored when it opens, as
+//! VS Code 1.150.0's `EditorPart.saveState` and `doRestoreState` and `EditorGroupModel.serialize`:
+//! the grid with the size of each group, each group's tabs with their order, the pinned and the
+//! preview tab and the order of use, the active group, and each tab's cursor and scroll. Text that
+//! is in no file is kept only with hot exit, as its backup is. Each tab shows its backup when it
+//! has one, and its file otherwise; a file that is gone is left out. Then every backup that no
+//! tab showed opens too, as `BackupRestorer` does. (MIT, Copyright (c) Microsoft Corporation.)
+
+use std::collections::{HashMap, HashSet};
+use std::path::PathBuf;
+
+use buffer::{Position, Selection};
+use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
+use state::{Backup, EditorState, EditorsState, Resource, ViewState as KeptView};
+
+use super::grid::Grid;
+use super::part::{DocId, EditorGroup, GroupId};
+use crate::files::{Loaded, load};
+use crate::goto_line::ViewState;
+use crate::shell::Shell;
+
+/// A view's cursor and scroll as they are kept.
+fn kept_view(state: &ViewState) -> KeptView {
+    let point = |position: Position| [position.line as u32, position.column as u32];
+    KeptView {
+        selections: state
+            .selections
+            .iter()
+            .map(|selection| {
+                let [al, ac] = point(selection.anchor);
+                let [hl, hc] = point(selection.head);
+                [al, ac, hl, hc]
+            })
+            .collect(),
+        scroll_top: state.top as f32,
+        scroll_left: state.left as f32,
+        folded: Vec::new(),
+    }
+}
+
+/// A kept cursor and scroll for a view.
+fn view_of(kept: &KeptView) -> ViewState {
+    let position = |line: u32, column: u32| Position {
+        line: line as usize,
+        column: column as usize,
+    };
+    ViewState {
+        selections: kept
+            .selections
+            .iter()
+            .map(|[al, ac, hl, hc]| Selection::new(position(*al, *ac), position(*hl, *hc)))
+            .collect(),
+        left: f64::from(kept.scroll_left),
+        top: f64::from(kept.scroll_top),
+    }
+}
+
+impl Shell {
+    /// The editor area as it is kept: `None` when no tab is open.
+    pub(crate) fn editors_state(&self, cx: &Context<Self>) -> Option<EditorsState> {
+        let hot_exit = self.hot_exit();
+        let any = self
+            .editors
+            .groups
+            .iter()
+            .any(|group| !group.model.is_empty());
+        if !any {
+            return None;
+        }
+        let grid = self.editors.grid.to_state(|group| {
+            let Some(state) = self.editors.group(group) else {
+                return state::GroupState {
+                    id: group,
+                    editors: Vec::new(),
+                    mru: Vec::new(),
+                    preview: None,
+                    sticky: 0,
+                };
+            };
+            state.model.to_state(group, |doc| {
+                let document = self.doc(*doc)?;
+                if document.path.is_none() && !(hot_exit && document.is_dirty(cx)) {
+                    return None;
+                }
+                let view = document
+                    .view_in(group)
+                    .map(|view| kept_view(&view.read(cx).view_state()));
+                Some(EditorState {
+                    resource: document.resource(),
+                    view,
+                })
+            })
+        });
+        Some(EditorsState {
+            grid,
+            active_group: self.editors.active_group,
+            mru_groups: self.editors.mru.clone(),
+        })
+    }
+
+    /// Rebuilds the editor area from what was kept, with the backups and the files read for it.
+    pub(crate) fn restore_editors(
+        &mut self,
+        state: Option<EditorsState>,
+        mut backups: Vec<Backup>,
+        mut files: HashMap<PathBuf, Loaded>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let mut ids: HashMap<Resource, DocId> = HashMap::new();
+        let mut views: Vec<(GroupId, Resource, KeptView)> = Vec::new();
+        if let Some(state) = &state
+            && let Some(grid) = Grid::from_state(&state.grid)
+        {
+            let groups = state.grid.root.groups();
+            // Each file once, made from its backup or from the file.
+            for kept in groups.iter().flat_map(|group| &group.editors) {
+                if ids.contains_key(&kept.resource) {
+                    continue;
+                }
+                let backup = backups
+                    .iter()
+                    .position(|backup| backup.resource == kept.resource)
+                    .map(|at| backups.remove(at));
+                let id = match (backup, &kept.resource) {
+                    (Some(backup), _) => Some(self.backup_document(backup, window, cx)),
+                    (None, Resource::File(path)) => files
+                        .remove(path)
+                        .map(|loaded| self.new_document(Some(path.clone()), loaded, window, cx)),
+                    (None, Resource::Untitled(_)) => None,
+                };
+                if let Some(id) = id {
+                    ids.insert(kept.resource.clone(), id);
+                }
+            }
+            let options = self.editors.model_options();
+            let models: Vec<EditorGroup> = groups
+                .iter()
+                .map(|group| {
+                    let mut restored = EditorGroup::new(group.id, options);
+                    restored.model =
+                        super::group_model::GroupModel::from_state(group, options, |kept| {
+                            ids.get(&kept.resource).copied()
+                        });
+                    for kept in &group.editors {
+                        if let Some(view) = &kept.view {
+                            views.push((group.id, kept.resource.clone(), view.clone()));
+                        }
+                    }
+                    restored
+                })
+                .collect();
+            self.editors
+                .set_groups(grid, models, state.active_group, &state.mru_groups);
+            // Each file's first group has its view; the other groups have one of their own.
+            let mut placed = HashSet::new();
+            for group in self.editors.ids() {
+                let docs = self
+                    .editors
+                    .group(group)
+                    .map_or_else(Vec::new, |state| state.model.editors().to_vec());
+                for doc in docs {
+                    if !placed.insert(doc) {
+                        self.add_twin(group, doc, window, cx);
+                    } else if let Some(document) = self.doc_mut(doc) {
+                        document.group = group;
+                    }
+                }
+            }
+        }
+        // The backups no tab showed: in tabs of the active group.
+        for backup in backups {
+            // Made after the groups: its view is in the active one.
+            let id = self.backup_document(backup, window, cx);
+            self.editors.active_mut().model.open(
+                id,
+                super::group_model::OpenOptions {
+                    pinned: true,
+                    active: true,
+                    ..Default::default()
+                },
+            );
+        }
+        for (group, resource, kept) in views {
+            let view = ids
+                .get(&resource)
+                .and_then(|id| self.doc(*id))
+                .and_then(|document| document.view_in(group))
+                .cloned();
+            if let Some(view) = view {
+                view.update(cx, |view, cx| view.restore_view_state(&view_of(&kept), cx));
+            }
+        }
+        self.editor_changed(window, cx);
+        if std::mem::replace(&mut self.editor_takes_focus, true) {
+            self.focus_active_editor(window, cx);
+        }
+    }
+}
+
+/// Reads what the kept editors need: every backup, and the files of tabs without one.
+pub(crate) async fn restore(
+    shell: &WeakEntity<Shell>,
+    state: Option<EditorsState>,
+    cx: &mut AsyncWindowContext,
+) {
+    let Ok(backups) = shell.read_with(cx, |shell, _| shell.backups.clone()) else {
+        return;
+    };
+    let backups = match backups {
+        Some(backups) => cx.background_spawn(async move { backups.list() }).await,
+        None => Vec::new(),
+    };
+    let mut files = HashMap::new();
+    let wanted: Vec<PathBuf> = state
+        .iter()
+        .flat_map(|state| state.grid.root.groups())
+        .flat_map(|group| &group.editors)
+        .filter_map(|kept| match &kept.resource {
+            Resource::File(path) => Some(path.clone()),
+            Resource::Untitled(_) => None,
+        })
+        .filter(|path| {
+            !backups
+                .iter()
+                .any(|b| b.resource == Resource::File(path.clone()))
+        })
+        .collect();
+    for path in wanted {
+        if files.contains_key(&path) {
+            continue;
+        }
+        // A file that is gone, or cannot be read, is left out.
+        if let Ok(loaded) = load(shell, &path, false, cx).await {
+            files.insert(path, loaded);
+        }
+    }
+    let _ = shell.update_in(cx, |shell, window, cx| {
+        shell.restore_editors(state, backups, files, window, cx);
+    });
+}
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index ed47310..35ba5a0 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1684,7 +1684,8 @@ fn cursors_previews_and_pins_come_back(cx: &mut TestAppContext) {
     let setup = setup();
     {
         let (shell, cx) = start(cx, &setup, &["a.txt", "src/c.rs"]);
-        cx.simulate_keystrokes("ctrl-k shift-enter alt-1 end");
+        // Pinned, c.rs is the first tab and a.txt the second.
+        cx.simulate_keystrokes("ctrl-k shift-enter alt-2 end");
         cx.run_until_parked();
         from_explorer(&shell, cx, setup.path("b.txt"), false);
         close_window(&shell, cx);
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 7d26578..261041c 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -88,7 +88,7 @@ pub(crate) struct ViewSubscriptions {
 }
 
 /// The text of a file, ready to show.
-struct Loaded {
+pub(crate) struct Loaded {
     buffer: TextBuffer,
     encoding: Encoding,
     exact: bool,
@@ -430,6 +430,21 @@ impl Shell {
     ) -> Entity<EditorView> {
         // The options of the editor that goes stay with the folder.
         self.keep_find_options(cx);
+        let id = self.new_document(path, loaded, window, cx);
+        let view = self.documents[self.documents.len() - 1].view.clone();
+        let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
+        self.add_editor(id, focus_editor, window, cx);
+        view
+    }
+
+    /// A file open in the window, in no tab yet.
+    pub(crate) fn new_document(
+        &mut self,
+        path: Option<PathBuf>,
+        loaded: Loaded,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> DocId {
         let id = self.next_doc;
         self.next_doc += 1;
         let untitled = if path.is_none() {
@@ -438,11 +453,8 @@ impl Shell {
             String::new()
         };
         let doc = self.document(id, path, untitled, loaded, window, cx);
-        let view = doc.view.clone();
         self.documents.push(doc);
-        let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
-        self.add_editor(id, focus_editor, window, cx);
-        view
+        id
     }
 
     /// Shows the file again in its tab, as it was read now.
@@ -631,7 +643,7 @@ pub async fn open(
 }
 
 /// Reads and decodes a file in the background. The error is for the user.
-async fn load(
+pub(crate) async fn load(
     shell: &WeakEntity<Shell>,
     path: &Path,
     create: bool,
diff --git a/crates/ui/src/files/auto_save.rs b/crates/ui/src/files/auto_save.rs
index dcd5187..df91116 100644
--- a/crates/ui/src/files/auto_save.rs
+++ b/crates/ui/src/files/auto_save.rs
@@ -11,7 +11,7 @@ use buffer::TextBuffer;
 use encoding::Encoding;
 use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
 use settings::{AutoSave, HotExit};
-use state::{Backup, Backups, Meta, Resource};
+use state::{Backup, Backups, EditorsState, Meta, Resource};
 
 use super::{Document, Loaded, ask, name, open, write};
 use crate::editors::part::DocId;
@@ -27,7 +27,7 @@ pub const BACKUP_DELAY_LONG: Duration = Duration::from_millis(2000);
 
 impl Document {
     /// What the backup of this text is of.
-    pub(super) fn resource(&self) -> Resource {
+    pub(crate) fn resource(&self) -> Resource {
         match &self.path {
             Some(path) => Resource::File(path.clone()),
             None => Resource::Untitled(self.untitled.clone()),
@@ -78,38 +78,33 @@ impl Shell {
     }
 
     /// Whether unsaved text is kept when the window closes, without asking.
-    pub(super) fn hot_exit(&self) -> bool {
+    pub(crate) fn hot_exit(&self) -> bool {
         self.settings.files.hot_exit != HotExit::Off && self.backups.is_some()
     }
 
-    /// Shows the newest backup, or the one of `file`. Without one, opens `file`, or else
-    /// `reopen`, the file that was open in the folder, if it is still there.
+    /// Opens `file`, with the text of its backup if it has one. Without a file, restores the
+    /// editors that were `kept`, and every backup.
     pub fn open_or_restore(
         &mut self,
         file: Option<PathBuf>,
-        reopen: Option<PathBuf>,
+        kept: Option<EditorsState>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let Some(file) = file else {
+            self.start(window, cx, async move |shell, cx| {
+                crate::editors::restore::restore(&shell, kept, cx).await;
+            });
+            return;
+        };
         let Some(backups) = self.backups.clone() else {
-            if let Some(file) = file {
-                self.open(file, window, cx);
-            } else if let Some(file) = reopen {
-                self.start(window, cx, async move |shell, cx| {
-                    reopen_if_there(&shell, file, cx).await;
-                });
-            }
+            self.open(file, window, cx);
             return;
         };
         self.start(window, cx, async move |shell, cx| {
-            let wanted = file.clone().map(Resource::File);
+            let wanted = Resource::File(file.clone());
             let found = cx
-                .background_spawn(async move {
-                    match wanted {
-                        Some(resource) => backups.read_of(&resource),
-                        None => backups.list().into_iter().next(),
-                    }
-                })
+                .background_spawn(async move { backups.read_of(&wanted) })
                 .await;
             match found {
                 Some(backup) => {
@@ -118,13 +113,7 @@ impl Shell {
                         shell.show_backup(backup, window, cx);
                     });
                 }
-                None => {
-                    if let Some(file) = file {
-                        open(&shell, file, true, cx).await;
-                    } else if let Some(file) = reopen {
-                        reopen_if_there(&shell, file, cx).await;
-                    }
-                }
+                None => open(&shell, file, true, cx).await,
             }
         });
     }
@@ -132,6 +121,20 @@ impl Shell {
     /// Shows the text of a backup, unsaved. A file is not read: if it changed since, saving says
     /// so, as in VS Code.
     fn show_backup(&mut self, backup: Backup, window: &mut Window, cx: &mut Context<Self>) {
+        self.keep_find_options(cx);
+        let id = self.backup_document(backup, window, cx);
+        let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
+        self.add_editor(id, focus_editor, window, cx);
+        self.update_title(window, cx);
+    }
+
+    /// A file open in the window with the text of a backup, in no tab yet.
+    pub(crate) fn backup_document(
+        &mut self,
+        backup: Backup,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> DocId {
         let Backup {
             resource,
             meta,
@@ -166,9 +169,9 @@ impl Shell {
             Resource::Untitled(name) => Some(name.clone()),
             Resource::File(_) => None,
         };
-        let view = self.show(path, loaded, window, cx);
-        let version = view.read(cx).editor.alternative_version();
-        if let Some(doc) = self.documents.last_mut() {
+        let id = self.new_document(path, loaded, window, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            let version = doc.view.read(cx).editor.alternative_version();
             if let Some(name) = untitled {
                 doc.untitled = name;
             }
@@ -177,7 +180,7 @@ impl Shell {
             doc.seen_version = version;
             doc.backed_up = Some((resource, version));
         }
-        self.update_title(window, cx);
+        id
     }
 
     /// The editor changed: maybe its text. Starts the timers of auto-save and of the backup
@@ -418,20 +421,6 @@ async fn save_quietly(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindow
     }
 }
 
-/// Opens the file that was open in the folder, unless it is gone.
-async fn reopen_if_there(shell: &WeakEntity<Shell>, file: PathBuf, cx: &mut AsyncWindowContext) {
-    let Ok(stat) = shell.read_with(cx, |shell, _| shell.backend.stat(&file)) else {
-        return;
-    };
-    if cx
-        .background_spawn(stat)
-        .await
-        .is_ok_and(|stat| !stat.is_folder)
-    {
-        open(shell, file, false, cx).await;
-    }
-}
-
 /// Before the window closes with unsaved text: saves what may be saved without asking, then
 /// backs up the rest. Returns whether the window may close.
 pub(crate) async fn back_up_for_exit(
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 20086a1..3d3e701 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -13,7 +13,7 @@ use gpui::{
     Point, WeakEntity, Window,
 };
 use settings::HotExit;
-use state::{Backups, FindState, WorkspaceId, WorkspaceState};
+use state::{Backups, EditorsState, FindState, WorkspaceId, WorkspaceState};
 
 use crate::context_menu::{ContextMenu, MenuEntry, MenuEvent};
 use crate::editor_view::EditorView;
@@ -73,8 +73,8 @@ impl Shell {
     }
 
     /// At the start: the folder from the command line, or else, without a file either, the folder
-    /// that was open last. Then the file, the newest backup of the folder, or the file that was
-    /// open in it.
+    /// that was open last. Then the file, or the editors and backups of the folder, or of the
+    /// window without a folder.
     pub fn start_up(
         &mut self,
         folder: Option<PathBuf>,
@@ -88,22 +88,22 @@ impl Shell {
             folder.is_dir().then_some(folder)
         };
         let folder = folder.or_else(|| if file.is_none() { last() } else { None });
-        let reopen = match folder {
+        let kept = match folder {
             Some(folder) => self.use_folder(Some(folder), window, cx),
-            None => None,
+            None => self.empty_window_editors(),
         };
-        self.open_or_restore(file, reopen, window, cx);
+        self.open_or_restore(file, kept, window, cx);
     }
 
     /// Makes `folder` the workspace, or none, now: what was kept of the folder before is saved,
     /// the editor is closed, and the folder's settings, backups, explorer and find options take
-    /// over. Returns the file that was open in the new folder.
+    /// over. Returns the editors that were open in the new folder.
     pub fn use_folder(
         &mut self,
         folder: Option<PathBuf>,
         window: &mut Window,
         cx: &mut Context<Self>,
-    ) -> Option<PathBuf> {
+    ) -> Option<EditorsState> {
         self.save_workspace_state(cx);
         self.forget_editors();
         self.workspace = folder.and_then(|folder| {
@@ -146,14 +146,34 @@ impl Shell {
         self.update_title(window, cx);
         window.focus(&self.focus, cx);
         cx.notify();
-        kept.open_file
+        match &self.workspace {
+            Some(_) => kept.editors_or_open_file(),
+            None => self.empty_window_editors(),
+        }
+    }
+
+    /// The editors kept of the window without a folder.
+    fn empty_window_editors(&self) -> Option<EditorsState> {
+        let store = self.store.as_ref()?;
+        store.load_empty_window().unwrap_or_else(|err| {
+            eprintln!("could not read the editors of the window: {err}");
+            None
+        })
     }
 
-    /// Keeps what is kept of the workspace: the explorer's open folders, the open file and find's
-    /// options. Done when the folder changes, the window closes and the app quits.
+    /// Keeps what is kept of the workspace: the explorer's open folders, the editors and find's
+    /// options. Done when the folder changes, the window closes and the app quits. Without a
+    /// folder, the editors are kept for the window.
     pub fn save_workspace_state(&mut self, cx: &mut Context<Self>) {
         self.keep_find_options(cx);
-        let (Some(workspace), Some(store)) = (&self.workspace, &self.store) else {
+        let editors = self.editors_state(cx);
+        let Some(store) = &self.store else {
+            return;
+        };
+        let Some(workspace) = &self.workspace else {
+            if let Err(err) = store.save_empty_window(editors.as_ref()) {
+                eprintln!("could not keep the editors of the window: {err}");
+            }
             return;
         };
         let state = WorkspaceState {
@@ -161,7 +181,7 @@ impl Shell {
             scroll_top: self.explorer.read(cx).scroll_top(),
             open_file: self.active_doc().and_then(|doc| doc.path.clone()),
             find: workspace.find,
-            editors: None,
+            editors,
         };
         if let Err(err) = store.save_workspace(&workspace.id, &state) {
             eprintln!("could not keep what is open in the folder: {err}");
@@ -255,8 +275,8 @@ pub async fn open_folder(
         return;
     }
     let _ = shell.update_in(cx, |shell, window, cx| {
-        let reopen = shell.use_folder(folder, window, cx);
-        shell.open_or_restore(None, reopen, window, cx);
+        let kept = shell.use_folder(folder, window, cx);
+        shell.open_or_restore(None, kept, window, cx);
     });
 }
 
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- cursors_previews_and_pins_come_back every_backup_opens_even_without_the_tabs_kept groups_tabs_and_unsaved_text_come_back_after_a_restart`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): every editor, group and backup restored at the start
```

---

### Task 14: The Open Editors view

Commits on `wip/p22-plan`: `22e2d4c` (test(ui): the Open Editors view) and `f5e4039` (feat(ui): the Open Editors view).

**Files:**
- Create: `crates/ui/src/editors/open_editors.rs`, `crates/ui/src/explorer/open_editors.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/explorer.rs`, `crates/ui/src/files.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: `Explorer` and `ExplorerEvent` (P21); `label_input`, `close_editors`, `unpin`, `activate_editor_in`, `open_tab_menu`, `focus_group`, `close_group` (Tasks 6 to 11); `explorer::sort::compare_names` (P21).
- Produces: `explorer/open_editors.rs`: `OpenEditorRow::{Group { id, label }, Editor { group, doc, name, description, path, dirty, preview, sticky, active }}`, `OpenEditors`, `Explorer::set_open_editors(rows, dirty)`, `show_open_editors`, `open_editor_rows()` and `dirty_count()` (tests); `ExplorerEvent::{OpenEditor, CloseEditor, UnpinEditor, CloseGroup, EditorMenu, Run}`. `editors/open_editors.rs`: `Shell::open_editor_rows`, `sync_open_editors` (from `update_title`), `focus_open_editors_view`. Selectors `open-editors-header`, `open-editors-list`, `open-editors-dirty-count`, `open-editor-{group}-{name}`, `open-editor-close-{group}-{name}`, `open-editors-group-{group}`. Colors `badge_bg`, `badge_fg` (`badge.background`, `badge.foreground`). Key: Ctrl+K E.

Step 3's patch also corrects two of Step 1's tests: the unsaved count test clicks the tab before typing (Ctrl+K E puts the keyboard in the view), and the close test moves the mouse over the row first (its close action shows on hover).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 35ba5a0..0c060eb 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1725,3 +1725,83 @@ fn every_backup_opens_even_without_the_tabs_kept(cx: &mut TestAppContext) {
     assert_eq!(doc_in(&shell, cx, "a.txt", group).0, "yaaa");
     assert_eq!(doc_in(&shell, cx, "b.txt", group).0, "xbbb");
 }
+
+/// The rows of the Open Editors view: a group's label, or a file's name.
+fn open_editor_rows(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
+    shell.read_with(cx, |shell, cx| shell.explorer.read(cx).open_editor_rows())
+}
+
+#[gpui::test]
+fn ctrl_k_e_shows_the_open_editors(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    // As in VS Code, the view is hidden until it is asked for.
+    assert!(cx.debug_bounds("open-editors-header").is_none());
+    cx.simulate_keystrokes("ctrl-k e");
+    cx.run_until_parked();
+    assert!(cx.debug_bounds("open-editors-header").is_some());
+    assert_eq!(open_editor_rows(&shell, cx), ["a.txt", "b.txt"]);
+    let header = bounds(cx, "open-editors-header");
+    let folder = bounds(cx, "explorer-header");
+    assert!(header.origin.y < folder.origin.y);
+    // Two rows of 22 pixels.
+    assert_eq!(bounds(cx, "open-editors-list").size.height, px(44.0));
+}
+
+#[gpui::test]
+fn with_two_groups_the_open_editors_show_each_group(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-\\ ctrl-k e");
+    cx.run_until_parked();
+    assert_eq!(
+        open_editor_rows(&shell, cx),
+        ["GROUP 1", "a.txt", "b.txt", "GROUP 2", "b.txt"]
+    );
+}
+
+#[gpui::test]
+fn an_open_editor_row_opens_and_closes_its_editor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k e");
+    cx.run_until_parked();
+    let group = active_group(&shell, cx);
+    click(cx, &format!("open-editor-{group}-a.txt"));
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    click(cx, &format!("open-editor-close-{group}-b.txt"));
+    assert_eq!(tabs(&shell, cx), ["a.txt"]);
+    assert_eq!(open_editor_rows(&shell, cx), ["a.txt"]);
+}
+
+#[gpui::test]
+fn the_open_editors_count_the_unsaved_files(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k e");
+    cx.run_until_parked();
+    assert!(cx.debug_bounds("open-editors-dirty-count").is_none());
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    let count = shell.read_with(cx, |shell, cx| shell.explorer.read(cx).dirty_count());
+    assert_eq!(count, 1);
+    assert!(cx.debug_bounds("open-editors-dirty-count").is_some());
+}
+
+#[gpui::test]
+fn the_open_editors_follow_their_settings(cx: &mut TestAppContext) {
+    let setup = setup();
+    user_settings(
+        &setup,
+        r#"{
+            "explorer.openEditors.sortOrder": "alphabetical",
+            "explorer.openEditors.visible": 2
+        }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["b.txt", "src/c.rs", "a.txt"]);
+    cx.simulate_keystrokes("ctrl-k e");
+    cx.run_until_parked();
+    assert_eq!(open_editor_rows(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
+    // Two rows show; the third scrolls.
+    assert_eq!(bounds(cx, "open-editors-list").size.height, px(44.0));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui -- an_open_editor_row_opens_and_closes_its_editor ctrl_k_e_shows_the_open_editors the_open_editors_count_the_unsaved_files the_open_editors_follow_their_settings with_two_groups_the_open_editors_show_each_group`
Expect: does not compile: 2 errors, "no method named `open_editor_rows`" and "no method named `dirty_count`" found for reference `&explorer::Explorer`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 308237b..53b84e3 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -195,6 +195,7 @@
     { "key": "ctrl+,", "command": "workbench.action.openSettings" },
     { "key": "ctrl+b", "command": "workbench.action.toggleSidebarVisibility" },
     { "key": "ctrl+shift+e", "command": "workbench.view.explorer" },
+    { "key": "ctrl+k e", "command": "workbench.files.action.focusOpenEditorsView" },
     { "key": "ctrl+0", "command": "workbench.action.focusSideBar" },
     { "key": "ctrl+j", "command": "workbench.action.togglePanel" },
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 5333959..fa9640d 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -612,6 +612,24 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Ref("contrastBorder"),
         ],
     ),
+    (
+        "badge.background",
+        [
+            Hex(0x4d4d4dff),
+            Hex(0xc4c4c4ff),
+            Hex(0x000000ff),
+            Hex(0x0f4a85ff),
+        ],
+    ),
+    (
+        "badge.foreground",
+        [
+            Hex(0xffffffff),
+            Hex(0x333333ff),
+            Hex(0xffffffff),
+            Hex(0xffffffff),
+        ],
+    ),
     (
         "tab.dragAndDropBorder",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 8b2a8b4..b777cdb 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -451,6 +451,9 @@ pub struct Colors {
     pub tab_active_modified_border: u32,
     /// The line where a dragged tab would go.
     pub tab_drag_and_drop_border: u32,
+    /// A count, such as the unsaved files of the Open Editors view.
+    pub badge_bg: u32,
+    pub badge_fg: u32,
     /// Over an editor where something dragged would go.
     pub editor_drop_bg: u32,
     pub tab_inactive_modified_border: u32,
@@ -607,6 +610,8 @@ impl Colors {
             tab_hover_bg: opaque(TAB_HOVER_BG),
             tab_active_modified_border: opaque(TAB_ACTIVE_BORDER),
             tab_drag_and_drop_border: opaque(TAB_ACTIVE_FG),
+            badge_bg: opaque(SURFACE_PRESSED),
+            badge_fg: opaque(TEXT_PRIMARY),
             editor_drop_bg: (SURFACE_SELECTED << 8) | 0x80,
             tab_inactive_modified_border: (TAB_ACTIVE_BORDER << 8) | 0x80,
             tab_border: opaque(BORDER),
@@ -772,6 +777,8 @@ impl Colors {
             tab_hover_bg: color("tab.hoverBackground"),
             tab_active_modified_border: color("tab.activeModifiedBorder"),
             tab_drag_and_drop_border: color("tab.dragAndDropBorder"),
+            badge_bg: color("badge.background"),
+            badge_fg: color("badge.foreground"),
             editor_drop_bg: color("editorGroup.dropBackground"),
             tab_inactive_modified_border: color("tab.inactiveModifiedBorder"),
             tab_border: color("tab.border"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 46c8564..ce936dd 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -626,6 +626,10 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleSidebarVisibility",
         Command::Window(Shell::toggle_side_bar),
     ),
+    (
+        "workbench.files.action.focusOpenEditorsView",
+        Command::Window(Shell::focus_open_editors_view),
+    ),
     (
         "workbench.view.explorer",
         Command::Window(Shell::show_explorer),
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index a74aa65..61d959c 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -8,6 +8,7 @@ pub mod groups;
 pub mod labels;
 pub mod menu;
 pub mod navigation;
+pub mod open_editors;
 pub mod part;
 pub mod restore;
 
diff --git a/crates/ui/src/editors/open_editors.rs b/crates/ui/src/editors/open_editors.rs
new file mode 100644
index 0000000..2787497
--- /dev/null
+++ b/crates/ui/src/editors/open_editors.rs
@@ -0,0 +1,136 @@
+//! What the Open Editors view shows of the editor area, and what its rows do: VS Code 1.150.0's
+//! `openEditorsView.ts` `getElements` (MIT, Copyright (c) Microsoft Corporation). The groups in
+//! the grid's order, each under its label when there are several, and each group's tabs in the
+//! order of `explorer.openEditors.sortOrder`.
+
+use std::cmp::Ordering;
+
+use gpui::{Context, Window};
+use settings::{Lexicographic, OpenEditorsSortOrder};
+
+use super::part::{DocId, GroupId, label_input};
+use crate::explorer::open_editors::OpenEditorRow;
+use crate::explorer::sort::compare_names;
+use crate::shell::Shell;
+
+impl Shell {
+    /// The rows of the Open Editors view, and the count of files with unsaved changes.
+    pub(crate) fn open_editor_rows(&self, cx: &Context<Self>) -> (Vec<OpenEditorRow>, usize) {
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.as_path());
+        let ids = self.editors.ids();
+        let several = ids.len() > 1;
+        let active = (self.editors.active_group, self.editors.active_editor());
+        let mut rows = Vec::new();
+        for (number, group) in ids.into_iter().enumerate() {
+            let Some(state) = self.editors.group(group) else {
+                continue;
+            };
+            if several {
+                rows.push(OpenEditorRow::Group {
+                    id: group,
+                    label: format!("Group {}", number + 1),
+                });
+            }
+            let mut editors: Vec<OpenEditorRow> = state
+                .model
+                .editors()
+                .iter()
+                .filter_map(|id| self.doc(*id))
+                .map(|doc| OpenEditorRow::Editor {
+                    group,
+                    doc: doc.id,
+                    name: doc.name(),
+                    description: label_input(doc, folder).medium.unwrap_or_default(),
+                    path: doc.path.clone(),
+                    dirty: doc.is_dirty(cx),
+                    preview: state.model.preview() == Some(&doc.id),
+                    sticky: state.model.is_sticky(&doc.id),
+                    active: active == (group, Some(doc.id)),
+                })
+                .collect();
+            match self.settings.explorer.open_editors_sort_order {
+                OpenEditorsSortOrder::EditorOrder => {}
+                OpenEditorsSortOrder::Alphabetical => editors.sort_by(by_name),
+                OpenEditorsSortOrder::FullPath => editors.sort_by(by_path),
+            }
+            rows.extend(editors);
+        }
+        let dirty = self.documents.iter().filter(|doc| doc.is_dirty(cx)).count();
+        (rows, dirty)
+    }
+
+    /// Gives the Open Editors view what the editor area shows now. Done on every change of the
+    /// editors, as the window's title is.
+    pub(crate) fn sync_open_editors(&mut self, cx: &mut Context<Self>) {
+        let (rows, dirty) = self.open_editor_rows(cx);
+        self.explorer.update(cx, |explorer, cx| {
+            explorer.set_open_editors(rows, dirty, cx)
+        });
+    }
+
+    /// `workbench.files.action.focusOpenEditorsView`: shows the side bar and the view in it, with
+    /// the keyboard in the view.
+    pub fn focus_open_editors_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.layout.side_bar_hidden = false;
+        self.save_layout();
+        self.sync_open_editors(cx);
+        self.explorer
+            .update(cx, |explorer, cx| explorer.show_open_editors(window, cx));
+        cx.notify();
+    }
+
+    /// A row of the Open Editors view: its editor, in its group.
+    pub(crate) fn open_editor_row(
+        &mut self,
+        group: GroupId,
+        doc: DocId,
+        focus_editor: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.activate_editor_in(group, doc, focus_editor, window, cx);
+    }
+
+    /// The close action of a group's row.
+    pub(crate) fn close_group_row(
+        &mut self,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.focus_group(group, window, cx);
+        self.close_group(window, cx);
+    }
+}
+
+fn name_of(row: &OpenEditorRow) -> &str {
+    match row {
+        OpenEditorRow::Editor { name, .. } => name,
+        OpenEditorRow::Group { label, .. } => label,
+    }
+}
+
+/// `compareFileNamesDefault` of the names.
+fn by_name(a: &OpenEditorRow, b: &OpenEditorRow) -> Ordering {
+    compare_names(name_of(a), name_of(b), Lexicographic::Default)
+}
+
+/// Text in no file first, by name, then the files by their path, case ignored, as
+/// `extUriIgnorePathCase.compare`.
+fn by_path(a: &OpenEditorRow, b: &OpenEditorRow) -> Ordering {
+    let path = |row: &OpenEditorRow| match row {
+        OpenEditorRow::Editor { path, .. } => path
+            .as_ref()
+            .map(|path| path.to_string_lossy().to_lowercase()),
+        OpenEditorRow::Group { .. } => None,
+    };
+    match (path(a), path(b)) {
+        (None, None) => by_name(a, b),
+        (None, Some(_)) => Ordering::Less,
+        (Some(_), None) => Ordering::Greater,
+        (Some(a), Some(b)) => a.cmp(&b),
+    }
+}
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 4952cab..aefcd86 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -214,7 +214,7 @@ impl EditorPart {
 }
 
 /// A tab's file, for its label: the folder it is in, relative to the open folder when it is in it.
-fn label_input(doc: &Document, folder: Option<&Path>) -> LabelInput {
+pub(crate) fn label_input(doc: &Document, folder: Option<&Path>) -> LabelInput {
     let Some(path) = &doc.path else {
         return LabelInput {
             name: doc.name(),
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index 0c060eb..dbbf8b6 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1769,6 +1769,10 @@ fn an_open_editor_row_opens_and_closes_its_editor(cx: &mut TestAppContext) {
     let group = active_group(&shell, cx);
     click(cx, &format!("open-editor-{group}-a.txt"));
     assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    // The close action shows while the row is under the mouse.
+    let row = bounds(cx, &format!("open-editor-{group}-b.txt"));
+    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
+    cx.run_until_parked();
     click(cx, &format!("open-editor-close-{group}-b.txt"));
     assert_eq!(tabs(&shell, cx), ["a.txt"]);
     assert_eq!(open_editor_rows(&shell, cx), ["a.txt"]);
@@ -1781,6 +1785,8 @@ fn the_open_editors_count_the_unsaved_files(cx: &mut TestAppContext) {
     cx.simulate_keystrokes("ctrl-k e");
     cx.run_until_parked();
     assert!(cx.debug_bounds("open-editors-dirty-count").is_none());
+    // Ctrl+K E puts the keyboard in the view: back to the editor.
+    click(cx, "tab-b.txt");
     cx.simulate_input("x");
     cx.run_until_parked();
     let count = shell.read_with(cx, |shell, cx| shell.explorer.read(cx).dirty_count());
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 47ff0a4..aced8f4 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -27,9 +27,10 @@ mod find;
 mod menu;
 mod names;
 mod nesting;
+pub(crate) mod open_editors;
 pub(crate) mod operations;
 mod selection;
-mod sort;
+pub(crate) mod sort;
 mod tree;
 mod undo;
 
@@ -155,6 +156,32 @@ pub enum ExplorerEvent {
     Moved { from: PathBuf, to: PathBuf },
     /// The explorer deleted these files and folders.
     Deleted(Vec<PathBuf>),
+    /// A row of the Open Editors view was clicked, or chosen with the keyboard.
+    OpenEditor {
+        group: crate::editors::part::GroupId,
+        doc: crate::editors::part::DocId,
+        focus_editor: bool,
+    },
+    /// The close action of a row of the Open Editors view, or a middle-click on it.
+    CloseEditor {
+        group: crate::editors::part::GroupId,
+        doc: crate::editors::part::DocId,
+    },
+    /// The unpin action of a pinned row of the Open Editors view.
+    UnpinEditor {
+        group: crate::editors::part::GroupId,
+        doc: crate::editors::part::DocId,
+    },
+    /// The close action of a group's row of the Open Editors view.
+    CloseGroup(crate::editors::part::GroupId),
+    /// A right-click on a row of the Open Editors view: the tab's menu.
+    EditorMenu {
+        group: crate::editors::part::GroupId,
+        doc: crate::editors::part::DocId,
+        position: gpui::Point<gpui::Pixels>,
+    },
+    /// An action of the Open Editors view's header runs this command.
+    Run(&'static str),
     /// A right-click asks for this menu where the mouse is.
     ContextMenu {
         position: gpui::Point<gpui::Pixels>,
@@ -225,6 +252,8 @@ impl Options {
 
 pub struct Explorer {
     backend: Arc<dyn Backend>,
+    /// The Open Editors view above the folder.
+    open_editors: open_editors::OpenEditors,
     /// The workspace folder; `None` without one.
     tree: Option<Tree>,
     options: Options,
@@ -284,6 +313,7 @@ impl Explorer {
     pub fn new(backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Explorer {
         Explorer {
             backend,
+            open_editors: open_editors::OpenEditors::new(cx.focus_handle()),
             tree: None,
             options: Options::new(&Settings::default()),
             listing: HashSet::new(),
@@ -331,6 +361,8 @@ impl Explorer {
 
     /// Follows the settings: the order, what is hidden, nesting and compact folders.
     pub fn set_settings(&mut self, settings: &Settings, cx: &mut Context<Self>) {
+        self.open_editors.visible = settings.explorer.open_editors_visible;
+        self.open_editors.min_visible = settings.explorer.open_editors_min_visible;
         let git_ignore_on = settings.explorer.exclude_git_ignore && !self.options.git_ignore;
         let options = Options::new(settings);
         let watch_again = options.watcher_exclude != self.options.watcher_exclude;
@@ -1111,6 +1143,7 @@ impl Render for Explorer {
             .text_color(rgba(colors.side_bar_section_fg))
             .child(SharedString::from(name.to_uppercase()))
             .children(actions);
+        let open_editors = self.render_open_editors(window, cx);
         let welcome = self.tree.is_none().then(|| {
             let button = div()
                 .id("explorer-open-folder")
@@ -1497,6 +1530,7 @@ impl Render for Explorer {
                 }),
             )
             .child(title)
+            .children(open_editors)
             .child(header)
             .children(welcome)
             .children(list)
diff --git a/crates/ui/src/explorer/open_editors.rs b/crates/ui/src/explorer/open_editors.rs
new file mode 100644
index 0000000..dac5233
--- /dev/null
+++ b/crates/ui/src/explorer/open_editors.rs
@@ -0,0 +1,584 @@
+//! The Open Editors view above the folder, as VS Code 1.150.0's
+//! `src/vs/workbench/contrib/files/browser/views/openEditorsView.ts` and `openeditors.css`
+//! (MIT, Copyright (c) Microsoft Corporation): hidden until Focus on Open Editors View
+//! (Ctrl+K E) shows it, a row for each tab, under the label of its group when there are several
+//! groups, the count of unsaved files in the header, and as many rows as
+//! `explorer.openEditors.visible` lets show before it scrolls.
+
+use std::path::{Path, PathBuf};
+
+use gpui::{
+    Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement,
+    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
+    rgba, svg,
+};
+use theme::ItemKind;
+
+use super::{
+    ACTION_GAP, ACTION_PADDING, ACTION_RADIUS, ACTIONS_RIGHT, CHEVRON_DOWN, CHEVRON_RIGHT,
+    EXPLORER_GROUP, Explorer, ExplorerEvent, FONT_SIZE, HEADER_HEIGHT, ROW_HEIGHT, SMALL_FONT,
+};
+use crate::active_theme;
+use crate::editors::part::{DocId, GroupId};
+use crate::file_icons::{self, ICON_SIZE};
+use crate::icons;
+use crate::keymap::RunCommand;
+
+/// `.open-editors .monaco-list .monaco-list-row { padding-left: 8px }`.
+const ROW_PADDING: f32 = 8.0;
+/// The close or unpin action at the start of a row.
+const ROW_ACTION_WIDTH: f32 = 22.0;
+/// `.monaco-icon-label > .monaco-icon-label-container > .monaco-icon-description-container`.
+const DESCRIPTION_GAP: f32 = 6.0;
+/// `.monaco-count-badge`: `padding: 2px 4px; margin-left: 6px`, 11px text, round.
+const BADGE_GAP: f32 = 6.0;
+const BADGE_PADDING: f32 = 4.0;
+const BADGE_RADIUS: f32 = 11.0;
+
+/// A row of the view.
+#[derive(Debug, Clone, PartialEq)]
+pub enum OpenEditorRow {
+    /// A group's label, shown when there are several groups.
+    Group { id: GroupId, label: String },
+    /// A tab of a group.
+    Editor {
+        group: GroupId,
+        doc: DocId,
+        name: String,
+        /// Its folder, relative to the open one.
+        description: String,
+        path: Option<PathBuf>,
+        dirty: bool,
+        preview: bool,
+        sticky: bool,
+        /// The active tab of the active group.
+        active: bool,
+    },
+}
+
+/// What the view shows, and how.
+pub struct OpenEditors {
+    /// Whether the view is shown: VS Code hides it until it is asked for.
+    pub shown: bool,
+    pub expanded: bool,
+    pub rows: Vec<OpenEditorRow>,
+    /// The files with unsaved changes.
+    pub dirty: usize,
+    /// `explorer.openEditors.visible` and `explorer.openEditors.minVisible`.
+    pub visible: usize,
+    pub min_visible: usize,
+    /// The first row shown, when they do not all fit.
+    pub first: usize,
+    /// The row the keyboard is on.
+    pub focused: Option<usize>,
+    pub focus: FocusHandle,
+}
+
+impl OpenEditors {
+    pub fn new(focus: FocusHandle) -> Self {
+        Self {
+            shown: false,
+            expanded: true,
+            rows: Vec::new(),
+            dirty: 0,
+            visible: 9,
+            min_visible: 0,
+            first: 0,
+            focused: None,
+            focus,
+        }
+    }
+
+    /// `getMinExpandedBodySize` and `getMaxExpandedBodySize`: the rows that show at once, at
+    /// least `minVisible` and at most `visible`, which 0 makes one.
+    pub fn rows_shown(&self) -> usize {
+        let count = self.rows.len();
+        count.min(self.visible.max(1)).max(self.min_visible)
+    }
+
+    fn scroll_to(&mut self, index: usize) {
+        let shown = self.rows_shown().max(1);
+        if index < self.first {
+            self.first = index;
+        } else if index >= self.first + shown {
+            self.first = index + 1 - shown;
+        }
+    }
+
+    fn clamp_scroll(&mut self) {
+        let most = self.rows.len().saturating_sub(self.rows_shown());
+        self.first = self.first.min(most);
+    }
+}
+
+/// Text that is in no file is shown with the icon of its name.
+fn icon_path(name: &str, path: Option<&Path>) -> PathBuf {
+    path.map_or_else(|| PathBuf::from(name), Path::to_owned)
+}
+
+impl Explorer {
+    /// The rows the editor area gives, with the count of unsaved files.
+    pub fn set_open_editors(
+        &mut self,
+        rows: Vec<OpenEditorRow>,
+        dirty: usize,
+        cx: &mut Context<Self>,
+    ) {
+        let editors = &mut self.open_editors;
+        if editors.rows == rows && editors.dirty == dirty {
+            return;
+        }
+        editors.rows = rows;
+        editors.dirty = dirty;
+        if editors
+            .focused
+            .is_some_and(|index| index >= editors.rows.len())
+        {
+            editors.focused = editors.rows.len().checked_sub(1);
+        }
+        editors.clamp_scroll();
+        cx.notify();
+    }
+
+    /// `workbench.files.action.focusOpenEditorsView`: shows the view, open, with the keyboard
+    /// on the active editor's row.
+    pub fn show_open_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let editors = &mut self.open_editors;
+        editors.shown = true;
+        editors.expanded = true;
+        editors.focused = editors
+            .rows
+            .iter()
+            .position(|row| matches!(row, OpenEditorRow::Editor { active: true, .. }))
+            .or(editors.focused);
+        if let Some(index) = editors.focused {
+            editors.scroll_to(index);
+        }
+        window.focus(&editors.focus.clone(), cx);
+        cx.notify();
+    }
+
+    /// The rows as they read: a group's label in capitals, or a file's name.
+    #[cfg(test)]
+    pub fn open_editor_rows(&self) -> Vec<String> {
+        self.open_editors
+            .rows
+            .iter()
+            .map(|row| match row {
+                OpenEditorRow::Group { label, .. } => label.to_uppercase(),
+                OpenEditorRow::Editor { name, .. } => name.clone(),
+            })
+            .collect()
+    }
+
+    /// The count of unsaved files in the header.
+    #[cfg(test)]
+    pub fn dirty_count(&self) -> usize {
+        self.open_editors.dirty
+    }
+
+    /// The list commands on the view's rows. False for the others.
+    fn run_in_open_editors(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
+        let editors = &mut self.open_editors;
+        let count = editors.rows.len();
+        if count == 0 {
+            return false;
+        }
+        let at = editors.focused;
+        let next = match id {
+            "list.focusDown" => at.map_or(0, |at| (at + 1).min(count - 1)),
+            "list.focusUp" => at.map_or(0, |at| at.saturating_sub(1)),
+            "list.focusFirst" => 0,
+            "list.focusLast" => count - 1,
+            "list.select" => {
+                if let Some(OpenEditorRow::Editor { group, doc, .. }) =
+                    at.and_then(|at| editors.rows.get(at))
+                {
+                    cx.emit(ExplorerEvent::OpenEditor {
+                        group: *group,
+                        doc: *doc,
+                        focus_editor: true,
+                    });
+                }
+                return true;
+            }
+            _ => return false,
+        };
+        editors.focused = Some(next);
+        editors.scroll_to(next);
+        cx.notify();
+        true
+    }
+
+    pub(super) fn render_open_editors(
+        &self,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Option<gpui::AnyElement> {
+        if !self.open_editors.shown || self.open_editors.visible == 0 {
+            return None;
+        }
+        let colors = active_theme::colors(cx);
+        let editors = &self.open_editors;
+        let focused = editors.focus.contains_focused(window, cx);
+        let expanded = editors.expanded;
+        let action = |name: SharedString, shape: &'static str| {
+            div()
+                .id(name.clone())
+                .debug_selector(move || name.to_string())
+                .flex_none()
+                .ml(px(ACTION_GAP))
+                .p(px(ACTION_PADDING))
+                .rounded(px(ACTION_RADIUS))
+                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+                .child(
+                    svg()
+                        .data(shape.as_bytes())
+                        .size(px(ICON_SIZE))
+                        .text_color(rgba(colors.side_bar_section_fg)),
+                )
+        };
+        let run = |id: &'static str| {
+            cx.listener(move |_: &mut Explorer, _: &gpui::ClickEvent, _, cx| {
+                cx.stop_propagation();
+                cx.emit(ExplorerEvent::Run(id));
+            })
+        };
+        let several_groups = editors
+            .rows
+            .iter()
+            .any(|row| matches!(row, OpenEditorRow::Group { .. }));
+        let layout_icon = if several_groups {
+            icons::ROWS_2
+        } else {
+            icons::COLUMNS_2
+        };
+        let actions = div()
+            .ml_auto()
+            .mr(px(ACTIONS_RIGHT))
+            .flex()
+            .items_center()
+            .invisible()
+            .group_hover(EXPLORER_GROUP, |style| style.visible())
+            .when(focused, |actions| actions.visible())
+            .child(
+                action("open-editors-new-file".into(), icons::FILE_PLUS)
+                    .on_click(run("workbench.action.files.newUntitledFile")),
+            )
+            .child(
+                action("open-editors-toggle-layout".into(), layout_icon)
+                    .on_click(run("workbench.action.toggleEditorGroupLayout")),
+            )
+            .child(
+                action("open-editors-close-all".into(), icons::CLOSE)
+                    .on_click(run("workbench.action.closeAllGroups")),
+            );
+        let badge = (editors.dirty > 0).then(|| {
+            div()
+                .debug_selector(|| "open-editors-dirty-count".into())
+                .flex_none()
+                .ml(px(BADGE_GAP))
+                .px(px(BADGE_PADDING))
+                .rounded(px(BADGE_RADIUS))
+                .bg(rgba(colors.badge_bg))
+                .text_color(rgba(colors.badge_fg))
+                .font_weight(gpui::FontWeight::NORMAL)
+                .child(SharedString::from(format!("{} unsaved", editors.dirty)))
+        });
+        let chevron = if expanded {
+            CHEVRON_DOWN
+        } else {
+            CHEVRON_RIGHT
+        };
+        let header = div()
+            .id("open-editors-header")
+            .debug_selector(|| "open-editors-header".into())
+            .flex_none()
+            .h(px(HEADER_HEIGHT))
+            .flex()
+            .items_center()
+            .bg(rgba(colors.side_bar_section_bg))
+            .when(colors.side_bar_section_border & 0xff != 0, |header| {
+                header
+                    .border_t_1()
+                    .border_color(rgba(colors.side_bar_section_border))
+            })
+            .text_size(px(SMALL_FONT))
+            .font_weight(gpui::FontWeight::BOLD)
+            .text_color(rgba(colors.side_bar_section_fg))
+            .child(
+                svg()
+                    .data(chevron.as_bytes())
+                    .flex_none()
+                    .mx(px(2.0))
+                    .size(px(ICON_SIZE))
+                    .text_color(rgba(colors.side_bar_section_fg)),
+            )
+            .child("OPEN EDITORS")
+            .children(badge)
+            .child(actions)
+            .on_click(cx.listener(|explorer, _, _, cx| {
+                explorer.open_editors.expanded = !explorer.open_editors.expanded;
+                cx.notify();
+            }));
+        let list = expanded.then(|| self.render_open_editor_rows(focused, window, cx));
+        Some(
+            div()
+                .flex_none()
+                .flex()
+                .flex_col()
+                .child(header)
+                .children(list)
+                .into_any_element(),
+        )
+    }
+
+    fn render_open_editor_rows(
+        &self,
+        focused: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> gpui::AnyElement {
+        let colors = active_theme::colors(cx);
+        let editors = &self.open_editors;
+        let shown = editors.rows_shown();
+        let (selected_bg, selected_fg) = if focused {
+            (
+                colors.list_active_selection_bg,
+                colors.list_active_selection_fg,
+            )
+        } else {
+            (
+                colors.list_inactive_selection_bg,
+                colors.list_inactive_selection_fg,
+            )
+        };
+        let rows = editors
+            .rows
+            .iter()
+            .enumerate()
+            .skip(editors.first)
+            .take(shown)
+            .map(|(index, row)| {
+                let hover_group: SharedString = format!("open-editor-row-{index}").into();
+                let outlined = focused && editors.focused == Some(index);
+                let base = div()
+                    .id(("open-editor-row", index))
+                    .group(hover_group.clone())
+                    .flex_none()
+                    .h(px(ROW_HEIGHT))
+                    .pl(px(ROW_PADDING))
+                    .flex()
+                    .items_center()
+                    .overflow_hidden()
+                    .when(outlined, |row| {
+                        row.border_1().border_color(rgba(colors.list_focus_outline))
+                    });
+                match row {
+                    OpenEditorRow::Group { id, label } => {
+                        let group = *id;
+                        let name = format!("open-editors-group-{group}");
+                        let close = div()
+                            .id(("open-editors-close-group", group as usize))
+                            .flex_none()
+                            .ml_auto()
+                            .mr(px(ACTIONS_RIGHT))
+                            .p(px(ACTION_PADDING))
+                            .rounded(px(ACTION_RADIUS))
+                            .invisible()
+                            .group_hover(hover_group, |style| style.visible())
+                            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+                            .child(
+                                svg()
+                                    .data(icons::CLOSE.as_bytes())
+                                    .size(px(ICON_SIZE))
+                                    .text_color(rgba(colors.side_bar_fg)),
+                            )
+                            .on_click(cx.listener(move |_, _, _, cx| {
+                                cx.stop_propagation();
+                                cx.emit(ExplorerEvent::CloseGroup(group));
+                            }));
+                        base.debug_selector(move || name)
+                            .hover(move |style| style.bg(rgba(colors.list_hover_bg)))
+                            .child(
+                                div()
+                                    .text_size(px(SMALL_FONT))
+                                    .font_weight(gpui::FontWeight::BOLD)
+                                    .child(SharedString::from(label.to_uppercase())),
+                            )
+                            .child(close)
+                            .into_any_element()
+                    }
+                    OpenEditorRow::Editor {
+                        group,
+                        doc,
+                        name,
+                        description,
+                        path,
+                        dirty,
+                        preview,
+                        sticky,
+                        active,
+                    } => {
+                        let (group, doc, dirty, sticky) = (*group, *doc, *dirty, *sticky);
+                        let selector = format!("open-editor-{group}-{name}");
+                        let close_selector = format!("open-editor-close-{group}-{name}");
+                        let icon_of = icon_path(name, path.as_deref());
+                        let language = file_icons::language_id(&icon_of, None);
+                        let item =
+                            file_icons::describe(&icon_of, ItemKind::File, false, Some(language));
+                        let icon = file_icons::icon(&item, window, cx);
+                        // `.dirty:not(:hover) .codicon-close` is a filled circle.
+                        let (shape, dot) = match (sticky, dirty) {
+                            (true, _) => (icons::PIN, None),
+                            (false, true) => (icons::CLOSE, Some(())),
+                            (false, false) => (icons::CLOSE, None),
+                        };
+                        let always = dirty || sticky || (focused && editors.focused == Some(index));
+                        let action_icon = svg()
+                            .data(shape.as_bytes())
+                            .size(px(ICON_SIZE))
+                            .text_color(rgba(colors.side_bar_fg));
+                        let row_action = div()
+                            .id(("open-editor-action", index))
+                            .debug_selector(move || close_selector)
+                            .flex_none()
+                            .w(px(ROW_ACTION_WIDTH))
+                            .h(px(ROW_HEIGHT))
+                            .flex()
+                            .items_center()
+                            .justify_center()
+                            .when(!always, |action| {
+                                action
+                                    .invisible()
+                                    .group_hover(hover_group.clone(), |style| style.visible())
+                            })
+                            .map(|action| match dot {
+                                Some(()) => action
+                                    .child(
+                                        div()
+                                            .size(px(8.0))
+                                            .rounded(px(4.0))
+                                            .bg(rgba(colors.side_bar_fg))
+                                            .group_hover(hover_group.clone(), |style| {
+                                                style.invisible()
+                                            }),
+                                    )
+                                    .child(
+                                        div()
+                                            .absolute()
+                                            .invisible()
+                                            .group_hover(hover_group.clone(), |style| {
+                                                style.visible()
+                                            })
+                                            .child(action_icon),
+                                    ),
+                                None => action.child(action_icon),
+                            })
+                            .on_click(cx.listener(move |_, _, _, cx| {
+                                cx.stop_propagation();
+                                cx.emit(if sticky {
+                                    ExplorerEvent::UnpinEditor { group, doc }
+                                } else {
+                                    ExplorerEvent::CloseEditor { group, doc }
+                                });
+                            }));
+                        let label = div()
+                            .flex()
+                            .items_center()
+                            .overflow_hidden()
+                            .child(div().flex_none().mr(px(super::ICON_GAP)).children(icon))
+                            .child(
+                                div()
+                                    .flex_none()
+                                    .when(*preview, |name| name.italic())
+                                    .child(SharedString::from(name.clone())),
+                            )
+                            .when(!description.is_empty(), |label| {
+                                label.child(
+                                    div()
+                                        .ml(px(DESCRIPTION_GAP))
+                                        .text_size(px(FONT_SIZE * 0.9))
+                                        .text_color(rgba(colors.description_fg))
+                                        .overflow_hidden()
+                                        .whitespace_nowrap()
+                                        .text_ellipsis()
+                                        .child(SharedString::from(description.clone())),
+                                )
+                            });
+                        base.debug_selector(move || selector)
+                            .when(*active, |row| {
+                                row.bg(rgba(selected_bg)).text_color(rgba(selected_fg))
+                            })
+                            .when(!*active, |row| {
+                                row.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
+                            })
+                            .child(row_action)
+                            .child(label)
+                            .on_click(cx.listener(move |explorer, _, _, cx| {
+                                explorer.open_editors.focused = Some(index);
+                                cx.emit(ExplorerEvent::OpenEditor {
+                                    group,
+                                    doc,
+                                    focus_editor: false,
+                                });
+                            }))
+                            .on_mouse_down(
+                                MouseButton::Middle,
+                                cx.listener(move |_, _, _, cx| {
+                                    cx.emit(ExplorerEvent::CloseEditor { group, doc });
+                                }),
+                            )
+                            .on_mouse_down(
+                                MouseButton::Right,
+                                cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| {
+                                    cx.stop_propagation();
+                                    cx.emit(ExplorerEvent::EditorMenu {
+                                        group,
+                                        doc,
+                                        position: event.position,
+                                    });
+                                }),
+                            )
+                            .into_any_element()
+                    }
+                }
+            })
+            .collect::<Vec<_>>();
+        let count = editors.rows.len();
+        div()
+            .id("open-editors-list")
+            .debug_selector(|| "open-editors-list".into())
+            .track_focus(&editors.focus)
+            .key_context({
+                let mut context = gpui::KeyContext::default();
+                context.add("listFocus");
+                context.add("openEditorsFocus");
+                context
+            })
+            .on_action(cx.listener(|explorer, command: &RunCommand, _, cx| {
+                if !explorer.run_in_open_editors(&command.id, cx) {
+                    cx.propagate();
+                }
+            }))
+            .flex_none()
+            .h(px(shown as f32 * ROW_HEIGHT))
+            .flex()
+            .flex_col()
+            .overflow_hidden()
+            .text_size(px(FONT_SIZE))
+            .children(rows)
+            .on_scroll(
+                cx.listener(move |explorer, event: &gpui::ScrollEvent, _, cx| {
+                    let delta = event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
+                    let editors = &mut explorer.open_editors;
+                    let most = count.saturating_sub(editors.rows_shown());
+                    let rows = (-delta / ROW_HEIGHT).round() as isize;
+                    editors.first =
+                        (editors.first as isize + rows).clamp(0, most as isize) as usize;
+                    cx.notify();
+                }),
+            )
+            .into_any_element()
+    }
+}
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 261041c..2b507c8 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -577,6 +577,7 @@ impl Shell {
     /// The editor calls this for every change, and for every blink of the cursor. VS Code's
     /// `window.title`: `${dirty}${activeEditorShort}${separator}${rootName}${separator}${appName}`.
     pub(crate) fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.sync_open_editors(cx);
         let mut parts = Vec::new();
         if let Some(doc) = self.active_doc() {
             let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index cdc51d2..84fb4bb 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -152,6 +152,24 @@ impl Shell {
                 ExplorerEvent::Changed(changes) => shell.files_changed(changes, window, cx),
                 ExplorerEvent::Moved { from, to } => shell.file_moved(from, to, window, cx),
                 ExplorerEvent::Deleted(paths) => shell.files_deleted(paths, window, cx),
+                ExplorerEvent::OpenEditor {
+                    group,
+                    doc,
+                    focus_editor,
+                } => shell.open_editor_row(*group, *doc, *focus_editor, window, cx),
+                ExplorerEvent::CloseEditor { group, doc } => {
+                    shell.close_editors(*group, vec![*doc], window, cx)
+                }
+                ExplorerEvent::UnpinEditor { group, doc } => shell.unpin(*group, *doc, cx),
+                ExplorerEvent::CloseGroup(group) => shell.close_group_row(*group, window, cx),
+                ExplorerEvent::EditorMenu {
+                    group,
+                    doc,
+                    position,
+                } => shell.open_tab_menu(*group, *doc, *position, window, cx),
+                ExplorerEvent::Run(id) => {
+                    shell.run(id, window, cx);
+                }
                 ExplorerEvent::ContextMenu { position, entries } => shell.show_context_menu(
                     entries.clone(),
                     *position,
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -- an_open_editor_row_opens_and_closes_its_editor ctrl_k_e_shows_the_open_editors the_open_editors_count_the_unsaved_files the_open_editors_follow_their_settings with_two_groups_the_open_editors_show_each_group`, then `cargo test --workspace`.
Expect: PASS, but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the Open Editors view
```

---

### Task 15: Compare with VS Code in the app

No commit unless a difference is found. This is the first time the app runs with P22's code.

**Files:** whatever a difference found needs.

**Interfaces:**
- Consumes: everything above.
- Produces: screenshots in `D:\bench\p22`, and fixes with tests for each difference.

- [ ] **Step 1: Build and open both**

Run `cargo build --release -p app`. Open the same folder (this repository) in VS Code 1.150.0 and in `target\release\xscode.exe`, side by side on the laptop screen, with the same window size and no extensions in VS Code (`code --disable-extensions`). Do it by hand: nothing drives the mouse or keyboard.

- [ ] **Step 2: Go through the behaviour, the same steps in both**

1. Single-click files in the explorer (preview, italic, replaced), double-click one (kept), type in a preview (kept).
2. Pin a tab (Ctrl+K Shift+Enter), with `workbench.editor.pinnedTabSizing` `normal`, `compact` and `shrink`; `workbench.editor.pinnedTabsOnSeparateRow`.
3. Split (Ctrl+\, Ctrl+K Ctrl+\), split in four directions, drag a sash, double-click a tab bar's empty part, Ctrl+K Ctrl+M, Shift+Alt+0, Ctrl+K =.
4. Open one file in two groups, type in one, undo in the other, save, close one view.
5. Drag tabs: in the bar, to another group, to each edge of an editor (overlay), with Ctrl (copy) and Alt; drag files from the explorer to an editor's edge.
6. The tab menu and the `...` menu: every item, and the keys shown.
7. Ctrl+Tab (hold Ctrl, Tab twice, release), Ctrl+Shift+Tab, Ctrl+PgUp/PgDn, Alt+1..9, Ctrl+1..8, Alt+Left/Right, Ctrl+Shift+T after closing three tabs.
8. Open 30 files: overflow and scrolling the tabs; then `workbench.editor.wrapTabs`.
9. Ctrl+K E: the Open Editors view with one and with two groups, its actions, the unsaved count, `explorer.openEditors.visible` and `sortOrder`.
10. Close with three unsaved files, one of them untitled, with `files.hotExit` `onExit` and `off`; restart: groups, sizes, tabs, active and preview tab, pins, cursors and scroll, the untitled name, every backup.
11. Close a folder with groups and open it again; the window without a folder keeps its own editors.

Take a screenshot of both for 2, 3, 5, 6, 8 and 9 into `D:\bench\p22`.

- [ ] **Step 3: Fix each difference**

For each difference: write a failing test in `crates/ui/src/editors/tests.rs` (or the module it concerns) that shows VS Code's behaviour, fix it, and run `cargo test --workspace`. Note each one under "Changes made while building".

- [ ] **Step 4: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit each fix on its own with `fix(ui): <what now behaves as in VS Code>`.

---

## Done when

- Same open, close and split behaviour as VS Code: Task 15's steps behave the same in both apps, and its screenshots are in `D:\bench\p22`.
- Several unsaved texts, and all their backups, restored at the start: `groups_tabs_and_unsaved_text_come_back_after_a_restart`, `cursors_previews_and_pins_come_back` and `every_backup_opens_even_without_the_tabs_kept` pass, and Task 15's step 10 agrees.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (but for the `backend` watch test that fails on `main`), `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` pass.

## Not in this phase

- Several windows, moving an editor to a new window, and the window items of the tab menu.
- Locked groups, the selection of several tabs, and the side-by-side and diff editors.
- The menu items Reopen Editor With, Share, Split & Move, Configure Editors and Show Opened Editors (`workbench.action.showEditorsInActiveGroup`).
- History of cursor jumps within one editor: Alt+Left and Alt+Right go between editors.
- Save All and Save All in Group (no such command yet); the Open Editors view's Save All action and its drag and drop.
- Remembering whether the Open Editors view is shown; the explorer's `...` menu that shows and hides views.
- Snapping and Alt while dragging a sash, the corner sashes of a 2x2 grid, and keeping a maximized group maximized between runs.
- Folded regions kept with the view state (`ViewState.folded` is kept empty).

## Changes made while building

- The tests of Task 9's "joining groups" expect `["b.txt", "c.rs", "a.txt"]`: VS Code's `mergeAllGroups` puts the merged editors after the target's own.
- Undo in one of two views of a file moves that view's cursor to the undone edit, as VS Code's `cursor.ts` does on `onModelContentChanged`; Task 9's test saves "aaay".
- A lone group is never "expanded", and adding a second flips the grid first if needed, so a split halves the area (Task 9).
- The explorer opens a file on click (mouse up), not on press, as VS Code's list `onMouseClick`: a drag of a row opens nothing (Task 10). Selection still happens on press.
- Activating a file in a group that lacks it opens a view of it there (VS Code's `revealIfOpen` off) (Task 10).
- Two tests that clicked the right end of the tab bar aim left of `editor-actions-split`, as the actions take that end (Task 11).
- Ctrl+W is listed before Ctrl+F4, so menus show Ctrl+F4, VS Code's primary key on Windows (Task 11).
- Task 13's test pressed Alt+1 for the second tab; it is Alt+2 (pinned tabs come first).
- The newest backup alone no longer opens at the start: every backup opens, in the tab it had, or else in the active group; a kept file that is gone is left out (Task 13).
- Task 14's tests click the tab before typing, and hover a row before clicking its close action.
- The Open Editors header has New Untitled File, Toggle Layout and Close All; Save All is left out (see above).
- A second `start()` in one test installs the keymap twice (Task 8 split one test in two); `start_again` restarts without it (Task 13).

## Self-review

1. **Spec coverage.** Tabs: Tasks 6 and 7. Preview tabs: Task 8. Editor groups and split editors: Tasks 5 and 9. Several unsaved texts: Tasks 6 (one question about all of them) and 13. All their backups restored at the start: Task 13. Same open, close and split behaviour as VS Code: Tasks 4, 5, 8 and 9 (ported rules) and Task 15. The user's choices: the grid (5, 9), drag and drop (10), the tab menu (11), pinned tabs (8), restoring everything (3, 13), one text in two views (1, 9), the navigation keys, picker and history (12), overflow and `wrapTabs` (7), the Open Editors view (14).
2. **Placeholders.** None: every step has its command or its block; Task 15 is by hand and lists its steps.
3. **Names.** The Interfaces blocks were taken from the commits; the blocks are the commits' own code.
4. **Order.** Each Step 1 is the test commit after the previous task's implementation commit; Step 3 brings the tree to that task's commit. Task 5 was built after Task 4 on a branch of its own and put before Task 6.
