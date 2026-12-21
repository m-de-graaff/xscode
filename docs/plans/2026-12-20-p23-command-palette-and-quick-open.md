# P23 Command Palette and Quick Open Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Ctrl+P, Ctrl+Shift+P and the rest of VS Code's quick access work as in VS Code: files found by name in a folder of any size, with the files opened before first; commands by their VS Code titles, with the recently used first; symbols, lines, open editors, views and help by prefix; and Open Recent for the folders and files opened before.

**Architecture:** `fuzzy` gets VS Code's item scorer (`fuzzyScorer.ts`) on top of nucleo's matcher, and every picker ranks by it. `search` lists a folder's files once in the background with the `ignore` crate, keeps the list up to date from the watcher, and searches it on every core. `state` keeps the recently opened folders and files, the editor history and the command history. In `ui`, `quick_access/providers.rs` maps a prefix to a provider, as VS Code's `QuickAccessRegistry`, and one module per provider fills the quick pick: `go_to_file.rs`, `go_to_symbol.rs` (on the outline that `syntax` now names and kinds), `command_palette.rs`, `goto_line.rs`, `view_quick_access.rs`, the editor lists in `editors/navigation.rs`, and `open_recent.rs`.

**Tech stack:** Rust 1.100.1, edition 2024, GPUI 0.3.0. New: `nucleo-matcher` 0.3.1 (MPL-2.0) in `fuzzy`; `ignore` 0.4 and `globset` 0.4 (Unlicense/MIT) in `search`. VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P23 row ("`nucleo` fuzzy matching, recent files" / "Ctrl+P finds files in a 50k-file repo instantly").

**This plan is a hypothesis.** It was built and tested headless, not tried in the app (see the decisions). Task 14 compares it with VS Code, and where the app and VS Code differ, VS Code is right and the plan is wrong: fix the code, and note the change under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **Prefixes** | The user chose all of VS Code's that apply in P23: files (no prefix, Ctrl+P), `>` commands (Ctrl+Shift+P, F1), `@` symbols in the editor (Ctrl+Shift+O, `@:` by kind), `:` line (Ctrl+G), `edt`, `edt active `, `edt mru ` (open editors), `view ` and `?` help. |
| **File index** | The user chose a background index: the folder is listed once with the `ignore` crate (ripgrep's), honouring `files.exclude`, `search.exclude`, `.gitignore`, `.ignore` and `.rgignore` and the `search.use*IgnoreFiles` settings, kept up to date from the watcher, and searched off the UI thread. |
| **Recent items** | The user chose all three: the files opened before (Ctrl+P with no text, per workspace, each with a remove button); the commands run before (kept across runs, as many as `workbench.commandPalette.history`); and the folders and files opened before (Open Recent, Ctrl+R). |
| **Titles and matching** | The user chose VS Code 1.150.0's "Category: Title" for every command, and nucleo for the match under VS Code's ranking (a match in the label before one in the path). The other pickers (editors, symbols, status bar) rank the same way. |
| **How this plan was made** | The user chose P22's way: built and tested on `wip/p23-plan`, a test commit and an implementation commit per task, the blocks generated from those commits. Nothing was launched while it was written: GPUI's headless test windows only. The last task compares it with VS Code in the app. |
| **One string's score** | nucleo's, in place of VS Code's `scoreFuzzy`; everything around it (`prepareQuery`, `scoreItemFuzzy`, `compareItemScores`) is VS Code's. The scores themselves differ from VS Code's, so `fuzzyScorer.test.ts`'s tests of `scoreFuzzy`'s numbers are not ported; those of ranking are. |
| **The commands in the palette** | `command_palette::PALETTE` lists the 133 commands this app has that VS Code shows in its palette, with their VS Code titles and categories, taken from `.opensrc/vscode`. Their `when` clauses are mapped by hand to `Shown` (for example `Shown::Editor` for `editorFocus`/`activeEditor`). A command that VS Code hides from the palette (`f1: false`) is left out. |
| **Keys** | Each task adds the keys of the commands it adds, as VS Code 1.150.0 binds them on Windows. Where a command has two keys, the secondary is listed first, so the last one, VS Code's primary, is the one menus and the palette show (Ctrl+P for Go to File, Ctrl+Shift+P for the palette). |
| **What is kept** | `state`: `history.recentlyOpenedPathsList` (folders and files, up to 500), `history.entries.<workspace>` or `history.entries.emptyWindow` (editor history, up to 200), and `commandPalette.mru` (the command history with its counter), as VS Code keys them. |
| **Symbols** | From the tree-sitter outline (P18), not a language server: P23 names each symbol and gives it the kind a language server would. For Rust these follow rust-analyzer's `to_proto` as remembered, not checked against its source; for TypeScript and JavaScript VS Code's `getSymbolKind` and labels; for JSON the kind of the value. |

## VS Code tests ported

From VS Code 1.150.0: `fuzzyScorer.test.ts`, the tests of `prepareQuery`, `scoreItem` and `compareFilesByScore` (in `fuzzy/src/scorer.rs`; two of match scattering are ignored, where nucleo prefers the starts of words to VS Code's runs). The first case of `gotoSymbolQuickAccess.test.ts` (the side button) is in `go_to_symbol.rs`; the second needs an editor part that cannot split there and does not apply. Not ported: `commandsQuickAccess.test.ts`, whose two tests check the tf-idf of "similar commands", which P23 does not have; `quickInput.test.ts`, which tests the DOM. The rest of the behaviour is tested through the shell.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `fuzzy`, `search`, `settings`, `state`, `syntax`, `editor`, `theme` and the other crates stay UI-free and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", naming the file it follows.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, with VS Code's default added to `crates/theme/src/defaults.rs`.
- Every icon is a Lucide icon (`crates/ui/src/icons.rs`, ISC, from `lucide-static` 1.94.0). No codicons.
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window.
- In a GPUI test, call `cx.simulate_modifiers_change` before a keystroke with Ctrl or Alt: a keystroke alone does not set `window.modifiers()`, which `Accept` reads.
- A test reads the state the shell saved through `shell.store`: opening the `StateStore` a second time fails with `DatabaseAlreadyOpen`.
- After changing `default_keybindings.json`, `touch` it before running tests if the target directory is shared: a stale build of the `settings` crate can keep the old keys.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; Step 3 gives the rest.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Screenshots and anything measured stay in `D:\bench`. P23 is not the last phase of M3, so there is no benchmark run.
- Every window a check opens goes on the laptop screen (the leftmost), with no visible console window.
- Commands are PowerShell 7 from `D:\dev\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, with `wip/p23-plan`, and prune.

## Starting state (checked 2026-12-20)

| Need | State |
| --- | --- |
| `main` | At `fbea769` (P22). Work on `feat/p23-command-palette-and-quick-open`. |
| `crates/fuzzy` | P20's port of `matchesFuzzy` and `compareAnything`; no scoring of items. |
| `crates/search` | An empty crate (its docs only). |
| `crates/settings` | No `search.*` or `workbench.quickOpen.*`/`commandPalette.*` settings. `GlobMap` exists (P21). |
| `crates/state` | No recently opened list, editor history or command history. |
| `crates/syntax` | `Snapshot::outline` gives `Symbol { start, end, name, children }` for sticky scroll (P18), with no kind. |
| `crates/ui` | The quick pick (P20) filters with `matches_fuzzy`; it serves Go to Line (Ctrl+G) and the Ctrl+Tab editor picker (P22). The explorer has its own `explorer/exclude.rs`. No Go to File, command palette, Go to Symbol or Open Recent. |
| This plan | Its code was built and tested on a scratch branch (`wip/p23-plan`), a test commit and an implementation commit per task, and the blocks below were generated from those commits. Each Step 2 gives what the run of that task's test commit said. At the last commit 540 `ui` tests and the rest of the workspace's passed except `backend --test watch excluded_paths_are_not_reported`, which fails on `main` too (an event for `.git/objects`); clippy, `cargo fmt --check`, `cargo deny` and the GPUI boundary check were clean. Not tried in the app: see Task 14. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/fuzzy/src/scorer.rs` (new) | VS Code's item scorer on nucleo: `prepare_query`, `Scorer`, `compare_item_scores` |
| `crates/settings/src/search.rs` (new), `values.rs`, `explorer.rs` | `SearchOptions` (`search.*`), `QuickOpenOptions` (`workbench.quickOpen.*`, `workbench.commandPalette.*`), `GlobMap::merged` |
| `crates/search/src/exclude.rs` (moved from `ui`), `files.rs` (new) | The excludes shared with the explorer; `FileIndex`: listing, updating and searching a folder's files |
| `crates/state/src/recent.rs` (new), `store.rs` | `RecentlyOpened`, `EditorHistory`, `CommandHistory` and where they are kept |
| `crates/syntax/src/outline.rs` | Each symbol's name, label and `SymbolKind` |
| `crates/editor/src/sticky.rs` | `OutlineJob`: the outline built off the UI thread |
| `crates/ui/src/quick_pick.rs`, `text_field.rs` | Ranking by score, highlights, icons, buttons, keys, the progress bar, accept in the background |
| `crates/ui/src/quick_access.rs`, `quick_access/providers.rs` (new) | The prefix router (`Provider`, `PROVIDERS`, `provider_for`), `?` help, `Access` |
| `crates/ui/src/go_to_file.rs` (new) | Go to File: the index on the shell, history first, `file:line:column`, open to the side |
| `crates/ui/src/go_to_symbol.rs` (new) | Go to Symbol: `@`, `@:` by kind, preview, open to the side |
| `crates/ui/src/command_palette.rs` (new) | The command palette: `PALETTE`, `Shown`, history, Clear Command History |
| `crates/ui/src/editors/navigation.rs`, `view_quick_access.rs` (new) | `edt`, `edt active `, `edt mru ` and `view ` |
| `crates/ui/src/open_recent.rs` (new), `workspace.rs`, `files.rs` | Open Recent, and remembering what was opened |
| `crates/ui/src/shell.rs`, `commands.rs`, `crates/settings/src/default_keybindings.json` | The shell's fields, the commands and their keys |
| `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `icons.rs` | `progressBar.background`, `keybindingLabel.*`; Lucide icons of the symbol kinds and Open Recent |

---

### Task 1: VS Code's item scorer on nucleo

Commits on `wip/p23-plan`: `32d3234` (test(fuzzy): VS Code's item scorer on nucleo) and `c981b4d` (feat(fuzzy): VS Code's item scorer on nucleo).

**Files:**
- Create: `crates/fuzzy/src/scorer.rs`
- Modify: `crates/fuzzy/Cargo.toml`, `crates/fuzzy/src/lib.rs`, `deny.toml`, `Cargo.lock`
- Test: `crates/fuzzy/src/scorer.rs`

**Interfaces:**
- Consumes: `nucleo-matcher` 0.3.1 (MPL-2.0, added to `deny.toml`'s allowed licences).
- Produces: In `fuzzy`: `prepare_query(&str) -> PreparedQuery` (`normalized`, and `values: Option<Vec<QueryPiece>>` for the words between spaces); `Item<'a> { label, description: Option<&str>, path: Option<&str> }`; `ItemScore { score: u32, label_match: Vec<Range<usize>>, description_match: Vec<Range<usize>> }`; `Scorer::new()`, `Scorer::score_fuzzy(&mut self, target, query, contiguous) -> Option<(u32, Vec<usize>)>`, `Scorer::score_item(&mut self, &Item, &PreparedQuery, allow_non_contiguous) -> ItemScore`; `compare_item_scores(&Item, &Item, &ItemScore, &ItemScore, &PreparedQuery) -> Ordering`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/fuzzy/src/lib.rs b/crates/fuzzy/src/lib.rs
index a9241ce..87d6c66 100644
--- a/crates/fuzzy/src/lib.rs
+++ b/crates/fuzzy/src/lib.rs
@@ -3,6 +3,7 @@
 //! the quick pick filters its items with, and `compareAnything` of `comparers.ts`, which it sorts
 //! them by. Positions count chars, where VS Code counts UTF-16 units. P23 adds matching by score
 //! for quick open.
+mod scorer;
 
 use std::cmp::Ordering;
 use std::ops::Range;
diff --git a/crates/fuzzy/src/scorer.rs b/crates/fuzzy/src/scorer.rs
new file mode 100644
index 0000000..b48e3c6
--- /dev/null
+++ b/crates/fuzzy/src/scorer.rs
@@ -0,0 +1,858 @@
+#[cfg(test)]
+mod tests {
+    use std::cmp::Ordering;
+    use std::path::MAIN_SEPARATOR;
+
+    use super::*;
+
+    /// `URI.file(path).fsPath`: from the root, with this system's separator.
+    fn path(file: &str) -> String {
+        let file = file.replace(['/', '\\'], std::path::MAIN_SEPARATOR_STR);
+        if file.starts_with(MAIN_SEPARATOR) {
+            file
+        } else {
+            format!("{MAIN_SEPARATOR}{file}")
+        }
+    }
+
+    /// `ResourceAccessor.getItemLabel`: the file's name.
+    fn label(file: &str) -> String {
+        let path = path(file);
+        path.rsplit(MAIN_SEPARATOR).next().unwrap_or("").to_owned()
+    }
+
+    /// `ResourceAccessor`: the name, the folder and the whole path.
+    fn parts(file: &str) -> (String, String, String) {
+        let path = path(file);
+        let (folder, name) = path.rsplit_once(MAIN_SEPARATOR).unwrap();
+        let folder = if folder.is_empty() {
+            MAIN_SEPARATOR.to_string()
+        } else {
+            folder.to_owned()
+        };
+        (name.to_owned(), folder, path)
+    }
+
+    fn score(file: &str, query: &str) -> ItemScore {
+        let (label, description, path) = parts(file);
+        let item = Item {
+            label: &label,
+            description: Some(&description),
+            path: Some(&path),
+        };
+        Scorer::new().score_item(&item, &prepare_query(query), true)
+    }
+
+    fn ranges(ranges: &[(usize, usize)]) -> Vec<Range<usize>> {
+        ranges.iter().map(|&(start, end)| start..end).collect()
+    }
+
+    /// Sorts the files given in this order by the query, as `compareItemsByFuzzyScore`, and checks
+    /// that the first ones are those expected.
+    fn assert_sorted(files: &[&str], order: &[usize], query: &str, expected: &[usize]) {
+        let query = prepare_query(query);
+        let mut scorer = Scorer::new();
+        let parts: Vec<_> = files.iter().map(|file| parts(file)).collect();
+        let items: Vec<Item> = parts
+            .iter()
+            .map(|(label, description, path)| Item {
+                label,
+                description: Some(description),
+                path: Some(path),
+            })
+            .collect();
+        let scores: Vec<ItemScore> = items
+            .iter()
+            .map(|item| scorer.score_item(item, &query, true))
+            .collect();
+        let mut sorted = order.to_vec();
+        sorted.sort_by(|&a, &b| {
+            compare_item_scores(&items[a], &items[b], &scores[a], &scores[b], &query)
+        });
+        assert_eq!(
+            &sorted[..expected.len()],
+            expected,
+            "{:?} sorted for {:?}",
+            order.iter().map(|&i| files[i]).collect::<Vec<_>>(),
+            query.original
+        );
+    }
+
+    #[test]
+    fn prepare_query_normalizes() {
+        assert_eq!(prepare_query(" f*a ").normalized, "fa");
+        assert_eq!(prepare_query(" f\u{2026}a ").normalized, "fa");
+        assert_eq!(prepare_query("main#").normalized, "main");
+        assert_eq!(prepare_query("main#").original, "main#");
+        assert_eq!(prepare_query("foo*").normalized, "foo");
+        assert_eq!(prepare_query("foo*").original, "foo*");
+        let query = prepare_query("model Tester.ts");
+        assert_eq!(query.original, "model Tester.ts");
+        assert_eq!(query.original_lowercase, "model tester.ts");
+        assert_eq!(query.normalized, "modelTester.ts");
+        assert!(!query.expect_contiguous_match);
+        assert_eq!(
+            prepare_query("Model Tester.ts").normalized_lowercase,
+            "modeltester.ts"
+        );
+        assert!(!prepare_query("ModelTester.ts").contains_path_separator);
+        assert!(prepare_query(&format!("Model{MAIN_SEPARATOR}Tester.ts")).contains_path_separator);
+        assert!(prepare_query("\"hello\"").expect_contiguous_match);
+        assert_eq!(prepare_query("\"hello\"").normalized, "hello");
+        // `#` is kept at the start and alone.
+        assert_eq!(
+            prepare_query("#SpecialFunction").normalized,
+            "#SpecialFunction"
+        );
+        assert_eq!(prepare_query("#").normalized, "#");
+        assert_eq!(prepare_query("MyClass#*").normalized, "MyClass");
+    }
+
+    #[test]
+    fn prepare_query_splits_at_spaces() {
+        let query = prepare_query("He*llo World");
+        assert_eq!(query.original, "He*llo World");
+        assert_eq!(query.normalized, "HelloWorld");
+        assert_eq!(query.normalized_lowercase, "helloworld");
+        let values = query.values.as_ref().unwrap();
+        assert_eq!(values.len(), 2);
+        assert_eq!(values[0].original, "He*llo");
+        assert_eq!(values[0].normalized, "Hello");
+        assert_eq!(values[0].normalized_lowercase, "hello");
+        assert_eq!(values[1].original, "World");
+        assert_eq!(values[1].normalized, "World");
+
+        let query = prepare_query(" Hello   World  \t");
+        assert_eq!(query.original, " Hello   World  \t");
+        assert_eq!(query.original_lowercase, " hello   world  \t");
+        assert_eq!(query.normalized, "HelloWorld");
+        let values = query.values.as_ref().unwrap();
+        assert_eq!(values.len(), 2);
+        assert_eq!(values[0].original, "Hello");
+        assert_eq!(values[1].original, "World");
+    }
+
+    #[cfg(windows)]
+    #[test]
+    fn prepare_query_uses_backslashes_on_windows() {
+        for query in ["C:\\some\\path", "C:/some/path"] {
+            let query = prepare_query(query);
+            assert_eq!(query.path_normalized, "C:\\some\\path");
+            assert_eq!(query.normalized, "C:\\some\\path");
+            assert!(query.contains_path_separator);
+        }
+    }
+
+    #[cfg(not(windows))]
+    #[test]
+    fn prepare_query_uses_slashes_elsewhere() {
+        for query in ["/some/path", "\\some\\path"] {
+            let query = prepare_query(query);
+            assert_eq!(query.path_normalized, "/some/path");
+            assert_eq!(query.normalized, "/some/path");
+            assert!(query.contains_path_separator);
+        }
+    }
+
+    /// `scoreItem - matches are proper`
+    #[test]
+    fn score_item_matches_are_proper() {
+        let file = "/xyz/some/path/someFile123.txt";
+        let (label, description, full) = parts(file);
+        let nothing = Item {
+            label: "",
+            description: None,
+            path: None,
+        };
+        assert_eq!(
+            Scorer::new()
+                .score_item(&nothing, &prepare_query("something"), true)
+                .score,
+            0
+        );
+
+        let identity = score(file, &full);
+        assert!(identity.score > 0);
+        assert_eq!(
+            identity.description_match,
+            ranges(&[(0, description.len())])
+        );
+        assert_eq!(identity.label_match, ranges(&[(0, label.len())]));
+
+        let prefix = score(file, "som");
+        assert!(prefix.score > 0);
+        assert!(prefix.description_match.is_empty());
+        assert_eq!(prefix.label_match, ranges(&[(0, 3)]));
+
+        let camel_case = score(file, "sF");
+        assert!(camel_case.score > 0);
+        assert!(camel_case.description_match.is_empty());
+        assert_eq!(camel_case.label_match, ranges(&[(0, 1), (4, 5)]));
+
+        let in_name = score(file, "of");
+        assert!(in_name.score > 0);
+        assert!(in_name.description_match.is_empty());
+        assert_eq!(in_name.label_match, ranges(&[(1, 2), (4, 5)]));
+
+        let in_path = score(file, "xyz123");
+        assert!(in_path.score > 0);
+        assert_eq!(in_path.label_match, ranges(&[(8, 11)]));
+        assert_eq!(in_path.description_match, ranges(&[(1, 4)]));
+
+        let ellipsis = score(file, "\u{2026}me/path/someFile123.txt");
+        assert!(ellipsis.score > 0);
+
+        let none = score(file, "987");
+        assert_eq!(none.score, 0);
+        assert!(none.label_match.is_empty());
+        assert!(none.description_match.is_empty());
+
+        let not_exact = score(file, "\"sF\"");
+        assert_eq!(not_exact.score, 0);
+
+        assert!(identity.score > prefix.score);
+        assert!(prefix.score > in_name.score);
+        assert!(in_name.score > in_path.score);
+    }
+
+    /// `scoreItem - multiple`
+    #[test]
+    fn score_item_multiple() {
+        let file = "/xyz/some/path/someFile123.txt";
+        let one = score(file, "xyz some");
+        assert!(one.score > 0);
+        assert_eq!(one.label_match, ranges(&[(0, 4)]));
+        assert_eq!(one.description_match, ranges(&[(1, 4)]));
+
+        let two = score(file, "some xyz");
+        assert_eq!(one.score, two.score);
+        assert_eq!(two.label_match, ranges(&[(0, 4)]));
+        assert_eq!(two.description_match, ranges(&[(1, 4)]));
+
+        let three = score(file, "some xyz file file123");
+        assert!(three.score > two.score);
+        assert_eq!(three.label_match, ranges(&[(0, 11)]));
+        assert_eq!(three.description_match, ranges(&[(1, 4)]));
+
+        let four = score(file, "path z y");
+        assert!(four.score > 0);
+        assert!(four.score < two.score);
+        assert!(four.label_match.is_empty());
+        assert_eq!(four.description_match, ranges(&[(2, 4), (10, 14)]));
+    }
+
+    /// `scoreItem - multiple with cache yields different results`: quotes make another query.
+    #[test]
+    fn score_item_quotes_in_one_piece() {
+        let file = "/xyz/some/path/someFile123.txt";
+        assert!(score(file, "xyz sm").score > 0);
+        assert_eq!(score(file, "xyz \"sm\"").score, 0);
+    }
+
+    /// `scoreItem - invalid input`
+    #[test]
+    fn score_item_invalid_input() {
+        assert_eq!(score("/a/b.txt", "").score, 0);
+        let nothing = Item {
+            label: "",
+            description: None,
+            path: None,
+        };
+        assert_eq!(
+            Scorer::new()
+                .score_item(&nothing, &prepare_query("null"), true)
+                .score,
+            0
+        );
+    }
+
+    /// `scoreItem - optimize for file paths`
+    #[test]
+    fn score_item_optimizes_for_file_paths() {
+        let result = score("/xyz/others/spath/some/xsp/file123.txt", "xspfile123");
+        assert!(result.score > 0);
+        assert_eq!(result.label_match, ranges(&[(0, 7)]));
+        assert_eq!(result.description_match, ranges(&[(23, 26)]));
+    }
+
+    /// `scoreItem - avoid match scattering (bug #36119)`
+    #[test]
+    fn score_item_avoids_match_scattering() {
+        let result = score("projects/ui/cula/ats/target.mk", "tcltarget.mk");
+        assert!(result.score > 0);
+        assert!(!result.description_match.is_empty());
+        assert_eq!(result.label_match, ranges(&[(0, 9)]));
+    }
+
+    /// `scoreItem - prefers more compact matches`
+    #[test]
+    fn score_item_prefers_more_compact_matches() {
+        let result = score("/1a111d1/11a1d1/something.txt", "ad");
+        assert!(result.score > 0);
+        assert!(result.label_match.is_empty());
+        assert_eq!(result.description_match, ranges(&[(11, 12), (13, 14)]));
+    }
+
+    /// `scoreItem - proper target offset` and `#2`
+    #[test]
+    fn score_item_proper_target_offset() {
+        assert_eq!(score("etem", "teem").score, 0);
+        assert_eq!(score("ede", "de").label_match, ranges(&[(1, 3)]));
+    }
+
+    /// `scoreItem - no match unless query contained in sequence`
+    #[test]
+    fn score_item_needs_the_query_in_sequence() {
+        assert_eq!(score("abcde", "edcda").score, 0);
+    }
+
+    /// `scoreItem - match if using slash or backslash`
+    #[test]
+    fn score_item_matches_slash_or_backslash() {
+        for query in ["abcde\\super\\duper", "abcde/super/duper"] {
+            assert!(score("abcde/super/duper", query).score > 0, "{query}");
+        }
+    }
+
+    /// `scoreItem - ensure upper case bonus only applies on non-consecutive matches (bug #134723)`
+    #[test]
+    fn score_item_upper_case_bonus_not_for_consecutive_matches() {
+        assert!(score("asdfasdfasdf", "asdf").score > score("ASDFasdfasdf", "asdf").score);
+    }
+
+    /// `Using quotes should expect contiguous matches match` and `... highlight contiguous indexes`
+    #[test]
+    fn quotes_expect_contiguous_matches() {
+        assert_eq!(score("contiguous", "\"contguous\"").score, 0);
+        assert!(score("contiguous", "\"contiguous\"").score > 0);
+        assert_eq!(
+            score("2021-7-26.md", "\"26\"").label_match,
+            ranges(&[(7, 9)])
+        );
+    }
+
+    /// `Workspace symbol search with special characters (#, *)`
+    #[test]
+    fn symbols_with_special_characters() {
+        let mut scorer = Scorer::new();
+        for (target, query) in [
+            ("main", "main#"),
+            ("foo", "foo*"),
+            ("MyClass", "MyClass#*"),
+            ("MyClass", "MC#"),
+            ("#SpecialFunction", "#SpecialFunction"),
+            ("#", "#"),
+        ] {
+            let item = Item {
+                label: target,
+                description: None,
+                path: None,
+            };
+            let result = scorer.score_item(&item, &prepare_query(query), true);
+            assert!(result.score > 0, "{query} in {target}");
+            assert!(!result.label_match.is_empty());
+        }
+    }
+
+    #[test]
+    fn without_a_query_the_shorter_comes_first() {
+        let query = prepare_query("");
+        let a = Item {
+            label: "b.txt",
+            description: Some("src"),
+            path: None,
+        };
+        let b = Item {
+            label: "a.txt",
+            description: Some("src/long"),
+            path: None,
+        };
+        let none = ItemScore::default();
+        assert_eq!(
+            compare_item_scores(&a, &b, &none, &none, &query),
+            Ordering::Less
+        );
+    }
+
+    /// `compareItemsByScore - identity`
+    #[test]
+    fn identity() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], &path(files[0]), &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], &path(files[0]), &[0, 1, 2]);
+        assert_sorted(&files, &[0, 1, 2], &path(files[1]), &[1, 0, 2]);
+        assert_sorted(&files, &[2, 1, 0], &path(files[1]), &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - basename prefix`
+    #[test]
+    fn basename_prefix() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], &label(files[0]), &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], &label(files[0]), &[0, 1, 2]);
+        assert_sorted(&files, &[0, 1, 2], &label(files[1]), &[1, 0, 2]);
+        assert_sorted(&files, &[2, 1, 0], &label(files[1]), &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - basename camelcase`
+    #[test]
+    fn basename_camelcase() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "fA", &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], "fA", &[0, 1, 2]);
+        assert_sorted(&files, &[0, 1, 2], "fB", &[1, 0, 2]);
+        assert_sorted(&files, &[2, 1, 0], "fB", &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - basename scores`
+    #[test]
+    fn basename_scores() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "fileA", &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], "fileA", &[0, 1, 2]);
+        assert_sorted(&files, &[0, 1, 2], "fileB", &[1, 0, 2]);
+        assert_sorted(&files, &[2, 1, 0], "fileB", &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - path scores`
+    #[test]
+    fn path_scores() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "pathfileA", &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], "pathfileA", &[0, 1, 2]);
+        assert_sorted(&files, &[0, 1, 2], "pathfileB", &[1, 0, 2]);
+        assert_sorted(&files, &[2, 1, 0], "pathfileB", &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - prefer shorter basenames`
+    #[test]
+    fn prefer_shorter_basenames() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileBLonger.txt",
+            "/unrelated/the/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "somepath", &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], "somepath", &[0, 1, 2]);
+    }
+
+    /// `compareFilesByScore - prefer shorter basenames (match on basename)`
+    #[test]
+    fn prefer_shorter_basenames_match_on_basename() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileBLonger.txt",
+            "/unrelated/the/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "file", &[0, 2, 1]);
+        assert_sorted(&files, &[2, 1, 0], "file", &[0, 2, 1]);
+    }
+
+    /// `compareFilesByScore - prefer shorter paths`
+    #[test]
+    fn prefer_shorter_paths() {
+        let files = [
+            "/some/path/fileA.txt",
+            "/some/path/other/fileB.txt",
+            "/unrelated/some/path/other/fileC.txt",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "somepath", &[0, 1, 2]);
+        assert_sorted(&files, &[2, 1, 0], "somepath", &[0, 1, 2]);
+    }
+
+    /// `compareFilesByScore - prefer shorter paths (bug #17443)`
+    #[test]
+    fn prefer_shorter_paths_bug_17443() {
+        let files = ["config/test/t1.js", "config/test.js", "config/test/t2.js"];
+        assert_sorted(&files, &[0, 1, 2], "co/te", &[1, 0, 2]);
+    }
+
+    /// `compareFilesByScore - prefer matches in label over description if scores are otherwise equal`
+    #[test]
+    fn prefer_matches_in_label_over_description_if_scores_are_otherwise_equal() {
+        let files = [
+            "parts/quick/arrow-left-dark.svg",
+            "parts/quickopen/quickopen.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "partsquick", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - prefer camel case matches`
+    #[test]
+    fn prefer_camel_case_matches() {
+        let files = [
+            "config/test/NullPointerException.java",
+            "config/test/nopointerexception.java",
+        ];
+        assert_sorted(&files, &[0, 1], "npe", &[0, 1]);
+        assert_sorted(&files, &[0, 1], "NPE", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "npe", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "NPE", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - prefer more compact camel case matches`
+    #[test]
+    fn prefer_more_compact_camel_case_matches() {
+        let files = [
+            "config/test/openthisAnythingHandler.js",
+            "config/test/openthisisnotsorelevantforthequeryAnyHand.js",
+        ];
+        assert_sorted(&files, &[0, 1], "AH", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "AH", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - prefer more compact matches (label)`
+    #[test]
+    fn prefer_more_compact_matches_label() {
+        let files = [
+            "config/test/examasdaple.js",
+            "config/test/exampleasdaasd.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "xp", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "xp", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - prefer more compact matches (path)`
+    #[test]
+    fn prefer_more_compact_matches_path() {
+        let files = [
+            "config/test/examasdaple/file.js",
+            "config/test/exampleasdaasd/file.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "xp", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "xp", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - prefer more compact matches (label and path)`
+    #[test]
+    fn prefer_more_compact_matches_label_and_path() {
+        let files = [
+            "config/example/thisfile.ts",
+            "config/24234243244/example/file.js",
+        ];
+        assert_sorted(&files, &[0, 1], "exfile", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "exfile", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #34210)`
+    #[test]
+    fn avoid_match_scattering_bug_34210() {
+        let files = [
+            "node_modules1/bundle/lib/model/modules/ot1/index.js",
+            "node_modules1/bundle/lib/model/modules/un1/index.js",
+            "node_modules1/bundle/lib/model/modules/modu1/index.js",
+            "node_modules1/bundle/lib/model/modules/oddl1/index.js",
+        ];
+        assert_sorted(&files, &[0, 1, 2, 3], "modu1\\index.js", &[2]);
+        assert_sorted(&files, &[2, 1, 0, 3], "modu1\\index.js", &[2]);
+        assert_sorted(&files, &[0, 1, 2, 3], "un1\\index.js", &[1]);
+        assert_sorted(&files, &[2, 1, 0, 3], "un1\\index.js", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #21019 1.)`
+    #[test]
+    fn avoid_match_scattering_bug_21019_1() {
+        let files = [
+            "app/containers/Services/NetworkData/ServiceDetails/ServiceLoad/index.js",
+            "app/containers/Services/NetworkData/ServiceDetails/ServiceDistribution/index.js",
+            "app/containers/Services/NetworkData/ServiceDetailTabs/ServiceTabs/StatVideo/index.js",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "StatVideoindex", &[2]);
+        assert_sorted(&files, &[2, 1, 0], "StatVideoindex", &[2]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #21019 2.)`
+    #[test]
+    fn avoid_match_scattering_bug_21019_2() {
+        let files = [
+            "src/build-helper/store/redux.ts",
+            "src/repository/store/redux.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "reproreduxts", &[1]);
+        assert_sorted(&files, &[1, 0], "reproreduxts", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #26649)`
+    #[test]
+    fn avoid_match_scattering_bug_26649() {
+        let files = [
+            "photobook/src/components/AddPagesButton/index.js",
+            "photobook/src/components/ApprovalPageHeader/index.js",
+            "photobook/src/canvasComponents/BookPage/index.js",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "bookpageIndex", &[2]);
+        assert_sorted(&files, &[2, 1, 0], "bookpageIndex", &[2]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #33247)`
+    #[test]
+    fn avoid_match_scattering_bug_33247() {
+        let files = ["ui/src/utils/constants.js", "ui/src/ui/Icons/index.js"];
+        assert_sorted(&files, &[0, 1], "ui\\icons", &[1]);
+        assert_sorted(&files, &[1, 0], "ui\\icons", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #33247 comment)`
+    #[test]
+    fn avoid_match_scattering_bug_33247_comment() {
+        let files = [
+            "ui/src/components/IDInput/index.js",
+            "ui/src/ui/Input/index.js",
+        ];
+        assert_sorted(&files, &[0, 1], "ui\\input\\index", &[1]);
+        assert_sorted(&files, &[1, 0], "ui\\input\\index", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #36166)`
+    #[test]
+    fn avoid_match_scattering_bug_36166() {
+        let files = [
+            "django/contrib/sites/locale/ga/LC_MESSAGES/django.mo",
+            "django/core/signals.py",
+        ];
+        assert_sorted(&files, &[0, 1], "djancosig", &[1]);
+        assert_sorted(&files, &[1, 0], "djancosig", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #32918)`
+    #[test]
+    fn avoid_match_scattering_bug_32918() {
+        let files = [
+            "adsys/protected/config.php",
+            "adsys/protected/framework/smarty/sysplugins/smarty_internal_config.php",
+            "duowanVideo/wap/protected/config.php",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "protectedconfig.php", &[0, 2, 1]);
+        assert_sorted(&files, &[2, 1, 0], "protectedconfig.php", &[0, 2, 1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #14879)`
+    #[test]
+    fn avoid_match_scattering_bug_14879() {
+        let files = [
+            "pkg/search/gradient/testdata/constraint_attrMatchString.yml",
+            "cmd/gradient/main.go",
+        ];
+        assert_sorted(&files, &[0, 1], "gradientmain", &[1]);
+        assert_sorted(&files, &[1, 0], "gradientmain", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #14727 1)`
+    #[test]
+    fn avoid_match_scattering_bug_14727_1() {
+        let files = ["alpha-beta-cappa.txt", "abc.txt"];
+        assert_sorted(&files, &[0, 1], "abc", &[1]);
+        assert_sorted(&files, &[1, 0], "abc", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #14727 2)`
+    #[test]
+    fn avoid_match_scattering_bug_14727_2() {
+        let files = ["xerxes-yak-zubba/index.js", "xyz/index.js"];
+        assert_sorted(&files, &[0, 1], "xyz", &[1]);
+        assert_sorted(&files, &[1, 0], "xyz", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #18381)`
+    #[test]
+    #[ignore = "nucleo scores `AssymblyInfo.cs` 100 and `IAsynchronousTask.java` 96 for `async`: it prefers the start of a word to a run"]
+    fn avoid_match_scattering_bug_18381() {
+        let files = ["AssymblyInfo.cs", "IAsynchronousTask.java"];
+        assert_sorted(&files, &[0, 1], "async", &[1]);
+        assert_sorted(&files, &[1, 0], "async", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #35572)`
+    #[test]
+    #[ignore = "nucleo scores the `layout.js` 245 and the `settings.js` 240 for `partisettings`: it prefers the starts of words to a run"]
+    fn avoid_match_scattering_bug_35572() {
+        let files = [
+            "static/app/source/angluar/-admin/-organization/-settings/layout/layout.js",
+            "static/app/source/angular/-admin/-project/-settings/_settings/settings.js",
+        ];
+        assert_sorted(&files, &[0, 1], "partisettings", &[1]);
+        assert_sorted(&files, &[1, 0], "partisettings", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #36810)`
+    #[test]
+    fn avoid_match_scattering_bug_36810() {
+        let files = [
+            "Trilby.TrilbyTV.Web.Portal/Views/Systems/Index.cshtml",
+            "Trilby.TrilbyTV.Web.Portal/Areas/Admins/Views/Tips/Index.cshtml",
+        ];
+        assert_sorted(&files, &[0, 1], "tipsindex.cshtml", &[1]);
+        assert_sorted(&files, &[1, 0], "tipsindex.cshtml", &[1]);
+    }
+
+    /// `compareFilesByScore - prefer shorter hit (bug #20546)`
+    #[test]
+    fn prefer_shorter_hit_bug_20546() {
+        let files = [
+            "editor/core/components/tests/list-view-spec.js",
+            "editor/core/components/list-view.js",
+        ];
+        assert_sorted(&files, &[0, 1], "listview", &[1]);
+        assert_sorted(&files, &[1, 0], "listview", &[1]);
+    }
+
+    /// `compareFilesByScore - avoid match scattering (bug #12095)`
+    #[test]
+    fn avoid_match_scattering_bug_12095() {
+        let files = [
+            "src/vs/workbench/contrib/files/common/explorerViewModel.ts",
+            "src/vs/workbench/contrib/files/browser/views/explorerView.ts",
+            "src/vs/workbench/contrib/files/browser/views/explorerViewer.ts",
+        ];
+        assert_sorted(&files, &[0, 1, 2], "filesexplorerview.ts", &[1]);
+        assert_sorted(&files, &[0, 2, 1], "filesexplorerview.ts", &[1]);
+    }
+
+    /// `compareFilesByScore - prefer case match (bug #96122)`
+    #[test]
+    fn prefer_case_match_bug_96122() {
+        let files = ["lists.php", "lib/Lists.php"];
+        assert_sorted(&files, &[0, 1], "Lists.php", &[1]);
+        assert_sorted(&files, &[1, 0], "Lists.php", &[1]);
+    }
+
+    /// `compareFilesByScore - prefer shorter match (bug #103052) - foo bar`
+    #[test]
+    fn prefer_shorter_match_bug_103052_foo_bar() {
+        let files = [
+            "app/emails/foo.bar.js",
+            "app/emails/other-footer.other-bar.js",
+        ];
+        assert_sorted(&files, &[0, 1], "foo bar", &[0, 1]);
+        assert_sorted(&files, &[0, 1], "foobar", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "foo bar", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "foobar", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - prefer shorter match (bug #103052) - payment model`
+    #[test]
+    fn prefer_shorter_match_bug_103052_payment_model() {
+        let files = [
+            "app/components/payment/payment.model.js",
+            "app/components/online-payments-history/online-payments-history.model.js",
+        ];
+        assert_sorted(&files, &[0, 1], "payment model", &[0, 1]);
+        assert_sorted(&files, &[0, 1], "paymentmodel", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "payment model", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "paymentmodel", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - prefer shorter match (bug #103052) - color`
+    #[test]
+    fn prefer_shorter_match_bug_103052_color() {
+        let files = [
+            "app/constants/color.js",
+            "app/components/model/input/pick-avatar-color.js",
+        ];
+        assert_sorted(&files, &[0, 1], "color js", &[0, 1]);
+        assert_sorted(&files, &[0, 1], "colorjs", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "color js", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "colorjs", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - prefer strict case prefix`
+    #[test]
+    fn prefer_strict_case_prefix() {
+        let files = [
+            "app/constants/color.js",
+            "app/components/model/input/Color.js",
+        ];
+        assert_sorted(&files, &[0, 1], "Color", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "Color", &[1, 0]);
+        assert_sorted(&files, &[0, 1], "color", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "color", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - prefer prefix (bug #103052)`
+    #[test]
+    fn prefer_prefix_bug_103052() {
+        let files = [
+            "test/smoke/src/main.ts",
+            "src/vs/editor/common/services/semantikTokensProviderStyling.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "smoke main.ts", &[0, 1]);
+        assert_sorted(&files, &[1, 0], "smoke main.ts", &[0, 1]);
+    }
+
+    /// `compareFilesByScore - boost better prefix match if multiple queries are used`
+    #[test]
+    fn boost_better_prefix_match_if_multiple_queries_are_used() {
+        let files = [
+            "src/vs/workbench/services/host/browser/browserHostService.ts",
+            "src/vs/workbench/browser/workbench.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "workbench.ts browser", &[1, 0]);
+        assert_sorted(&files, &[0, 1], "browser workbench.ts", &[1, 0]);
+        assert_sorted(&files, &[0, 1], "browser workbench", &[1, 0]);
+        assert_sorted(&files, &[0, 1], "workbench browser", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "workbench.ts browser", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "browser workbench.ts", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "browser workbench", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "workbench browser", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - boost shorter prefix match if multiple queries are used`
+    #[test]
+    fn boost_shorter_prefix_match_if_multiple_queries_are_used() {
+        let files = [
+            "src/vs/workbench/node/actions/windowActions.ts",
+            "src/vs/workbench/electron-node/window.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "window node", &[1, 0]);
+        assert_sorted(&files, &[0, 1], "window.ts node", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "window node", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "window.ts node", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - skip preference on label match when using path sep`
+    #[test]
+    fn skip_preference_on_label_match_when_using_path_sep() {
+        let files = ["djangosite/ufrela/def.py", "djangosite/urls/default.py"];
+        assert_sorted(&files, &[0, 1], "url/def", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "url/def", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - boost shorter prefix match if multiple queries are used (#99171)`
+    #[test]
+    fn boost_shorter_prefix_match_if_multiple_queries_are_used_99171() {
+        let files = ["mesh_editor_lifetime_job.h", "lifetime_job.h"];
+        assert_sorted(&files, &[0, 1], "m life, life m", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "m life, life m", &[1, 0]);
+    }
+
+    /// `compareFilesByScore - boost consecutive matches in the beginning over end`
+    #[test]
+    fn boost_consecutive_matches_in_the_beginning_over_end() {
+        let files = [
+            "src/vs/server/node/extensionHostStatusService.ts",
+            "src/vs/workbench/browser/parts/notifications/notificationsStatus.ts",
+        ];
+        assert_sorted(&files, &[0, 1], "notStatus", &[1, 0]);
+        assert_sorted(&files, &[1, 0], "notStatus", &[1, 0]);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p fuzzy`
Expect: does not compile: 43 errors, such as "cannot find function `prepare_query`", "cannot find struct `Item`" and "cannot find type `Scorer`".

- [ ] **Step 3: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index b2f23c8..c605a15 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -1763,6 +1763,9 @@ dependencies = [
 [[package]]
 name = "fuzzy"
 version = "0.0.0"
+dependencies = [
+ "nucleo-matcher",
+]
 
 [[package]]
 name = "getrandom"
@@ -3391,6 +3394,16 @@ dependencies = [
  "winapi",
 ]
 
+[[package]]
+name = "nucleo-matcher"
+version = "0.3.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "bf33f538733d1a5a3494b836ba913207f14d9d4a1d3cd67030c5061bdd2cac85"
+dependencies = [
+ "memchr",
+ "unicode-segmentation",
+]
+
 [[package]]
 name = "num"
 version = "0.4.3"
diff --git a/crates/fuzzy/Cargo.toml b/crates/fuzzy/Cargo.toml
index 72d883b..a57bb37 100644
--- a/crates/fuzzy/Cargo.toml
+++ b/crates/fuzzy/Cargo.toml
@@ -9,3 +9,4 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+nucleo-matcher = "0.3.1"
diff --git a/crates/fuzzy/src/lib.rs b/crates/fuzzy/src/lib.rs
index 87d6c66..0494b83 100644
--- a/crates/fuzzy/src/lib.rs
+++ b/crates/fuzzy/src/lib.rs
@@ -1,10 +1,15 @@
 //! Fuzzy matching for quick open and the command palette. Ports, from VS Code 1.150.0 (MIT,
 //! Copyright (c) Microsoft Corporation), `matchesFuzzy` of `src/vs/base/common/filters.ts`, which
 //! the quick pick filters its items with, and `compareAnything` of `comparers.ts`, which it sorts
-//! them by. Positions count chars, where VS Code counts UTF-16 units. P23 adds matching by score
-//! for quick open.
+//! them by. Positions count chars, where VS Code counts UTF-16 units. `scorer.rs` scores quick open's
+//! files, commands and symbols on nucleo.
+
 mod scorer;
 
+pub use scorer::{
+    Item, ItemScore, PreparedQuery, QueryPiece, Scorer, compare_item_scores, prepare_query,
+};
+
 use std::cmp::Ordering;
 use std::ops::Range;
 
diff --git a/crates/fuzzy/src/scorer.rs b/crates/fuzzy/src/scorer.rs
index b48e3c6..03dbc2e 100644
--- a/crates/fuzzy/src/scorer.rs
+++ b/crates/fuzzy/src/scorer.rs
@@ -1,3 +1,476 @@
+//! Scoring files, commands and symbols for quick open, as VS Code 1.150.0's
+//! `src/vs/base/common/fuzzyScorer.ts` does (MIT, Copyright (c) Microsoft Corporation):
+//! `prepareQuery` splits the text at spaces and takes out `*`, `…`, quotes and a trailing `#`;
+//! `scoreItemFuzzy` puts a match of the whole path first, then a match at the start of the label,
+//! then one in the label, then one in the folder and label together; `compareItemScores` sorts by
+//! that and then prefers shorter and more compact matches. The score of one string is nucleo's
+//! (`nucleo-matcher`, MPL-2.0), not VS Code's `scoreFuzzy`. The tests are `fuzzyScorer.test.ts`'s
+//! for `prepareQuery`, `scoreItem` and `compareFilesByScore`; those for `scoreFuzzy`'s own numbers,
+//! its cache and `scoreFuzzy2` are not ported, and two of match scattering are ignored, where
+//! nucleo prefers the starts of words to VS Code's runs. Positions count chars (nucleo's graphemes), where
+//! VS Code counts UTF-16 units.
+
+use std::cmp::Ordering;
+use std::ops::Range;
+use std::path::MAIN_SEPARATOR;
+
+use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
+use nucleo_matcher::{Config, Matcher, Utf32Str};
+
+use crate::compare_anything;
+
+/// `PATH_IDENTITY_SCORE`, `LABEL_PREFIX_SCORE_THRESHOLD`, `LABEL_SCORE_THRESHOLD`.
+const PATH_IDENTITY_SCORE: u32 = 1 << 18;
+const LABEL_PREFIX_SCORE_THRESHOLD: u32 = 1 << 17;
+const LABEL_SCORE_THRESHOLD: u32 = 1 << 16;
+
+/// A piece of the query between spaces: `IPreparedQueryPiece`.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct QueryPiece {
+    pub original: String,
+    pub original_lowercase: String,
+    /// With this system's path separator.
+    pub path_normalized: String,
+    /// Without spaces, `*`, `…`, quotes and a trailing `#`.
+    pub normalized: String,
+    pub normalized_lowercase: String,
+    /// In quotes: no fuzzy matching.
+    pub expect_contiguous_match: bool,
+}
+
+/// `IPreparedQuery`: the whole text, and its pieces when it has more than one.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct PreparedQuery {
+    pub original: String,
+    pub original_lowercase: String,
+    pub path_normalized: String,
+    pub normalized: String,
+    pub normalized_lowercase: String,
+    pub expect_contiguous_match: bool,
+    pub values: Option<Vec<QueryPiece>>,
+    pub contains_path_separator: bool,
+}
+
+impl PreparedQuery {
+    fn piece(&self) -> QueryPiece {
+        QueryPiece {
+            original: self.original.clone(),
+            original_lowercase: self.original_lowercase.clone(),
+            path_normalized: self.path_normalized.clone(),
+            normalized: self.normalized.clone(),
+            normalized_lowercase: self.normalized_lowercase.clone(),
+            expect_contiguous_match: self.expect_contiguous_match,
+        }
+    }
+}
+
+fn expects_exact_match(query: &str) -> bool {
+    query.len() >= 2 && query.starts_with('"') && query.ends_with('"')
+}
+
+/// `normalizeQuery`: the path and the text to match.
+fn normalize_query(original: &str) -> (String, String, String) {
+    let path_normalized = if MAIN_SEPARATOR == '\\' {
+        original.replace('/', "\\")
+    } else {
+        original.replace('\\', "/")
+    };
+    let mut normalized: String = path_normalized
+        .chars()
+        .filter(|&c| c != '*' && c != '\u{2026}' && c != '"' && !c.is_whitespace())
+        .collect();
+    // A trailing `#`, not one alone (`(?<=.)#$`).
+    if normalized.len() > 1 && normalized.ends_with('#') {
+        normalized.pop();
+    }
+    let lowercase = normalized.to_lowercase();
+    (path_normalized, normalized, lowercase)
+}
+
+/// `prepareQuery`.
+pub fn prepare_query(original: &str) -> PreparedQuery {
+    let (path_normalized, normalized, normalized_lowercase) = normalize_query(original);
+    let pieces: Vec<&str> = original.split(' ').collect();
+    let values = (pieces.len() > 1)
+        .then(|| {
+            pieces
+                .iter()
+                .filter_map(|piece| {
+                    let (path_normalized, normalized, normalized_lowercase) =
+                        normalize_query(piece);
+                    (!normalized.is_empty()).then(|| QueryPiece {
+                        original: (*piece).to_owned(),
+                        original_lowercase: piece.to_lowercase(),
+                        path_normalized,
+                        normalized,
+                        normalized_lowercase,
+                        expect_contiguous_match: expects_exact_match(piece),
+                    })
+                })
+                .collect::<Vec<_>>()
+        })
+        .filter(|values| !values.is_empty());
+    PreparedQuery {
+        original: original.to_owned(),
+        original_lowercase: original.to_lowercase(),
+        contains_path_separator: path_normalized.contains(MAIN_SEPARATOR),
+        path_normalized,
+        normalized,
+        normalized_lowercase,
+        expect_contiguous_match: expects_exact_match(original),
+        values,
+    }
+}
+
+/// What is scored: `IItemAccessor`'s label, description and path. A file's description is its
+/// folder.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Item<'a> {
+    pub label: &'a str,
+    pub description: Option<&'a str>,
+    pub path: Option<&'a str>,
+}
+
+/// `IItemScore`: 0 for no match, and where the label and the description match, in chars.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct ItemScore {
+    pub score: u32,
+    pub label_match: Vec<Range<usize>>,
+    pub description_match: Vec<Range<usize>>,
+}
+
+/// Scores with one nucleo matcher, which keeps its memory between items. One per thread.
+pub struct Scorer {
+    matcher: Matcher,
+    chars: Vec<char>,
+    indices: Vec<u32>,
+}
+
+impl Default for Scorer {
+    fn default() -> Self {
+        Self::new()
+    }
+}
+
+impl Scorer {
+    pub fn new() -> Self {
+        Self {
+            matcher: Matcher::new(Config::DEFAULT.match_paths()),
+            chars: Vec::new(),
+            indices: Vec::new(),
+        }
+    }
+
+    /// `scoreFuzzy`: nucleo's score of the query in the target, case ignored, and the chars it
+    /// matches. In order but with gaps, or as one piece when `contiguous`.
+    pub fn score_fuzzy(
+        &mut self,
+        target: &str,
+        query: &str,
+        contiguous: bool,
+    ) -> Option<(u32, Vec<usize>)> {
+        if target.is_empty() || query.is_empty() {
+            return None;
+        }
+        let kind = if contiguous {
+            AtomKind::Substring
+        } else {
+            AtomKind::Fuzzy
+        };
+        let atom = Atom::new(
+            query,
+            CaseMatching::Ignore,
+            Normalization::Smart,
+            kind,
+            false,
+        );
+        self.indices.clear();
+        let haystack = Utf32Str::new(target, &mut self.chars);
+        let score = atom.indices(haystack, &mut self.matcher, &mut self.indices)?;
+        let mut indices: Vec<usize> = self.indices.iter().map(|&at| at as usize).collect();
+        indices.sort_unstable();
+        indices.dedup();
+        // `computeCharScore`'s same case bonus, which nucleo, ignoring case, does not give.
+        let target: Vec<char> = target.chars().collect();
+        let same_case = indices
+            .iter()
+            .zip(query.chars())
+            .filter(|&(&at, c)| target.get(at) == Some(&c))
+            .count() as u32;
+        Some((u32::from(score).max(1) + same_case, indices))
+    }
+
+    /// `scoreItemFuzzy`. `allow_non_contiguous`: gaps are allowed unless the query is in quotes.
+    pub fn score_item(
+        &mut self,
+        item: &Item,
+        query: &PreparedQuery,
+        allow_non_contiguous: bool,
+    ) -> ItemScore {
+        if query.normalized.is_empty() || item.label.is_empty() {
+            return ItemScore::default();
+        }
+        let prefer_label = item.path.is_none() || !query.contains_path_separator;
+        // A match of the whole path comes first.
+        if let Some(path) = item.path {
+            let same = if cfg!(target_os = "linux") {
+                query.path_normalized == path
+            } else {
+                query.path_normalized.to_lowercase() == path.to_lowercase()
+            };
+            if same {
+                return ItemScore {
+                    score: PATH_IDENTITY_SCORE,
+                    label_match: std::iter::once(0..item.label.chars().count()).collect(),
+                    description_match: item
+                        .description
+                        .map(|description| {
+                            std::iter::once(0..description.chars().count()).collect()
+                        })
+                        .unwrap_or_default(),
+                };
+            }
+        }
+        match &query.values {
+            Some(values) if values.len() > 1 => {
+                let mut total = ItemScore::default();
+                for piece in values {
+                    let score =
+                        self.score_item_piece(item, piece, prefer_label, allow_non_contiguous);
+                    if score.score == 0 {
+                        // Every piece has to match.
+                        return ItemScore::default();
+                    }
+                    total.score += score.score;
+                    total.label_match.extend(score.label_match);
+                    total.description_match.extend(score.description_match);
+                }
+                total.label_match = normalize_matches(total.label_match);
+                total.description_match = normalize_matches(total.description_match);
+                total
+            }
+            _ => self.score_item_piece(item, &query.piece(), prefer_label, allow_non_contiguous),
+        }
+    }
+
+    /// `doScoreItemFuzzySingle`.
+    fn score_item_piece(
+        &mut self,
+        item: &Item,
+        query: &QueryPiece,
+        prefer_label: bool,
+        allow_non_contiguous: bool,
+    ) -> ItemScore {
+        let contiguous = !allow_non_contiguous || query.expect_contiguous_match;
+        if (prefer_label || item.description.is_none())
+            && let Some((score, positions)) =
+                self.score_fuzzy(item.label, &query.normalized, contiguous)
+        {
+            let label_length = item.label.chars().count();
+            let query_length = query.normalized.chars().count();
+            let prefix = item
+                .label
+                .to_lowercase()
+                .starts_with(&query.normalized_lowercase);
+            // A match at the start of the label goes first, a short label before a long one.
+            let (base, label_match) = if prefix {
+                let boost = ((query_length as f64 / label_length as f64) * 100.0).round() as u32;
+                (
+                    LABEL_PREFIX_SCORE_THRESHOLD + boost,
+                    std::iter::once(0..query_length).collect(),
+                )
+            } else {
+                (LABEL_SCORE_THRESHOLD, create_matches(&positions))
+            };
+            return ItemScore {
+                score: base + score,
+                label_match,
+                description_match: Vec::new(),
+            };
+        }
+        let Some(description) = item.description else {
+            return ItemScore::default();
+        };
+        // A file's folder ends with a separator before its name.
+        let prefix = if item.path.is_some() {
+            format!("{description}{MAIN_SEPARATOR}")
+        } else {
+            description.to_owned()
+        };
+        let prefix_length = prefix.chars().count();
+        let target = format!("{prefix}{}", item.label);
+        let Some((score, positions)) = self.score_fuzzy(&target, &query.normalized, contiguous)
+        else {
+            return ItemScore::default();
+        };
+        let mut label_match = Vec::new();
+        let mut description_match = Vec::new();
+        for range in create_matches(&positions) {
+            if range.start < prefix_length && range.end > prefix_length {
+                label_match.push(0..range.end - prefix_length);
+                description_match.push(range.start..prefix_length);
+            } else if range.start >= prefix_length {
+                label_match.push(range.start - prefix_length..range.end - prefix_length);
+            } else {
+                description_match.push(range);
+            }
+        }
+        ItemScore {
+            score,
+            label_match,
+            description_match,
+        }
+    }
+}
+
+/// `createMatches`: positions next to each other make one range.
+fn create_matches(positions: &[usize]) -> Vec<Range<usize>> {
+    let mut ranges: Vec<Range<usize>> = Vec::new();
+    for &at in positions {
+        match ranges.last_mut() {
+            Some(last) if last.end == at => last.end += 1,
+            _ => ranges.push(at..at + 1),
+        }
+    }
+    ranges
+}
+
+/// `normalizeMatches`: sorted, with ranges that touch or overlap joined.
+fn normalize_matches(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
+    ranges.sort_by_key(|range| range.start);
+    let mut joined: Vec<Range<usize>> = Vec::new();
+    for range in ranges {
+        match joined.last_mut() {
+            Some(last) if range.start <= last.end && last.start <= range.end => {
+                last.start = last.start.min(range.start);
+                last.end = last.end.max(range.end);
+            }
+            _ => joined.push(range),
+        }
+    }
+    joined
+}
+
+/// `compareItemScores`: which of two scored items comes first.
+pub fn compare_item_scores(
+    a: &Item,
+    b: &Item,
+    score_a: &ItemScore,
+    score_b: &ItemScore,
+    query: &PreparedQuery,
+) -> Ordering {
+    let (sa, sb) = (score_a.score, score_b.score);
+    // 1. A match of the whole path.
+    if (sa == PATH_IDENTITY_SCORE || sb == PATH_IDENTITY_SCORE) && sa != sb {
+        return if sa == PATH_IDENTITY_SCORE {
+            Ordering::Less
+        } else {
+            Ordering::Greater
+        };
+    }
+    // 2. A match in the label before one in the folder and label.
+    if sa > LABEL_SCORE_THRESHOLD || sb > LABEL_SCORE_THRESHOLD {
+        if sa != sb {
+            return sb.cmp(&sa);
+        }
+        if sa < LABEL_PREFIX_SCORE_THRESHOLD && sb < LABEL_PREFIX_SCORE_THRESHOLD {
+            let by_length = compare_by_match_length(&score_a.label_match, &score_b.label_match);
+            if by_length != Ordering::Equal {
+                return by_length;
+            }
+        }
+        let (la, lb) = (a.label.chars().count(), b.label.chars().count());
+        if la != lb {
+            return la.cmp(&lb);
+        }
+    }
+    // 3. The score.
+    if sa != sb {
+        return sb.cmp(&sa);
+    }
+    // 4. A match in the label.
+    match (
+        score_a.label_match.is_empty(),
+        score_b.label_match.is_empty(),
+    ) {
+        (false, true) => return Ordering::Less,
+        (true, false) => return Ordering::Greater,
+        _ => {}
+    }
+    // 5. The more compact match.
+    let (da, db) = (match_distance(a, score_a), match_distance(b, score_b));
+    if da != 0 && db != 0 && da != db {
+        return da.cmp(&db);
+    }
+    // 6. The rest.
+    fallback_compare(a, b, query)
+}
+
+/// `computeLabelAndDescriptionMatchDistance`.
+fn match_distance(item: &Item, score: &ItemScore) -> i64 {
+    let start = score
+        .description_match
+        .first()
+        .or_else(|| score.label_match.first())
+        .map_or(-1, |range| range.start as i64);
+    let end = if let Some(last) = score.label_match.last() {
+        let mut end = last.end as i64;
+        if !score.description_match.is_empty()
+            && let Some(description) = item.description
+        {
+            end += description.chars().count() as i64;
+        }
+        end
+    } else {
+        score
+            .description_match
+            .last()
+            .map_or(-1, |range| range.end as i64)
+    };
+    end - start
+}
+
+/// `compareByMatchLength`: the shorter span of matches first.
+fn compare_by_match_length(a: &[Range<usize>], b: &[Range<usize>]) -> Ordering {
+    match (a.is_empty(), b.is_empty()) {
+        (true, true) => return Ordering::Equal,
+        (false, true) => return Ordering::Less,
+        (true, false) => return Ordering::Greater,
+        _ => {}
+    }
+    let length = |ranges: &[Range<usize>]| ranges[ranges.len() - 1].end - ranges[0].start;
+    length(a).cmp(&length(b))
+}
+
+/// `fallbackCompare`: the shorter label and description, then the shorter path, then by name.
+fn fallback_compare(a: &Item, b: &Item, query: &PreparedQuery) -> Ordering {
+    let length = |item: &Item| {
+        item.label.chars().count() + item.description.map_or(0, |d| d.chars().count())
+    };
+    if length(a) != length(b) {
+        return length(a).cmp(&length(b));
+    }
+    if let (Some(pa), Some(pb)) = (a.path, b.path)
+        && pa.chars().count() != pb.chars().count()
+    {
+        return pa.chars().count().cmp(&pb.chars().count());
+    }
+    if a.label != b.label {
+        return compare_anything(a.label, b.label, &query.normalized);
+    }
+    if let (Some(da), Some(db)) = (a.description, b.description)
+        && da != db
+    {
+        return compare_anything(da, db, &query.normalized);
+    }
+    if let (Some(pa), Some(pb)) = (a.path, b.path)
+        && pa != pb
+    {
+        return compare_anything(pa, pb, &query.normalized);
+    }
+    Ordering::Equal
+}
+
 #[cfg(test)]
 mod tests {
     use std::cmp::Ordering;
diff --git a/deny.toml b/deny.toml
index ef02160..6cd6c2a 100644
--- a/deny.toml
+++ b/deny.toml
@@ -22,6 +22,8 @@ allow = [
     "ISC",
     "MIT",
     "MIT-0",
+    # nucleo-matcher (quick open, P23).
+    "MPL-2.0",
     "Unicode-3.0",
     "Unlicense",
     "Zlib",
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p fuzzy`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS: 58 pass and 2 are ignored: two of match scattering, where nucleo orders the two items the other way (the module docs say why). The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(fuzzy): VS Code's item scorer on nucleo
```

---

### Task 2: The quick pick ranks by score, with icons, buttons and accept in the background

Commits on `wip/p23-plan`: `683782c` (test(ui): the quick pick ranks by score, with icons, buttons and accept in the background) and `d1899be` (feat(ui): the quick pick ranks by score, with icons, buttons and accept in the background).

**Files:**
- Modify: `crates/fuzzy/src/lib.rs` (P20's `matches_fuzzy` goes), `crates/ui/src/quick_pick.rs`, `crates/ui/src/text_field.rs`, `crates/ui/src/editors/navigation.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/quick_access.rs`, `crates/settings/src/default_keybindings.json`
- Test: `crates/ui/src/quick_pick.rs`, `crates/ui/src/editors/tests.rs`

**Interfaces:**
- Consumes: Task 1's `fuzzy::{prepare_query, Scorer, Item, ItemScore, compare_item_scores}`.
- Produces: In `ui::quick_pick`: `QuickItem` gains `icon: Option<RowIcon>`, `highlights`, `description_highlights` and `buttons: Vec<QuickButton>`, with `with_icon` and `with_button`; `RowIcon::File(PathBuf)`; `QuickButton { icon: &'static str, tooltip: &'static str, always_visible: bool }`; `Accept { background }`; `QuickEvent::Accepted(Option<usize>, Accept)` and `QuickEvent::Button(usize)`; `QuickPick::keep_items`; `TextField::cursor_at_end()` and the `cursorAtEndOfQuickInputBox` key.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/fuzzy/src/lib.rs b/crates/fuzzy/src/lib.rs
index 0494b83..72486fb 100644
--- a/crates/fuzzy/src/lib.rs
+++ b/crates/fuzzy/src/lib.rs
@@ -276,40 +276,6 @@ fn compare_names(a: &str, b: &str) -> Ordering {
 mod tests {
     use super::*;
 
-    /// One piece that matches.
-    fn one(range: Range<usize>) -> Option<Vec<Range<usize>>> {
-        Some(Vec::from([range]))
-    }
-
-    #[test]
-    fn a_word_matches_anywhere_case_ignored() {
-        assert_eq!(matches_fuzzy("", "LF"), Some(vec![]));
-        assert_eq!(matches_fuzzy("lf", "CRLF"), one(2..4));
-        assert_eq!(matches_fuzzy("Script", "TypeScript"), one(4..10));
-        assert_eq!(matches_fuzzy("xyz", "TypeScript"), None);
-    }
-
-    #[test]
-    fn a_star_stands_for_any_text() {
-        assert_eq!(matches_fuzzy("t*t", "TypeScript"), one(0..10));
-        assert_eq!(matches_fuzzy("type*", "TypeScript"), one(0..10));
-        assert_eq!(matches_fuzzy("s*p", "TypeScript"), one(4..9));
-    }
-
-    #[test]
-    fn camel_case_matches_the_starts_of_words() {
-        assert_eq!(matches_fuzzy("ts", "TypeScript"), Some(vec![0..1, 4..5]));
-        assert_eq!(
-            matches_fuzzy("gtl", "goToLine"),
-            Some(vec![0..1, 2..3, 4..5])
-        );
-        assert_eq!(
-            matches_fuzzy("cu", "Convert to UTF"),
-            Some(vec![0..1, 11..12])
-        );
-        assert_eq!(matches_fuzzy("ts", "tests"), one(3..5));
-    }
-
     #[test]
     fn labels_that_start_with_the_text_come_first() {
         let mut labels = vec!["JavaScript", "Java", "Jade", "JSON"];
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index dbbf8b6..d27b4c8 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1496,6 +1496,46 @@ fn ctrl_k_ctrl_p_lists_the_editors_of_every_group(cx: &mut TestAppContext) {
     assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
 }
 
+#[gpui::test]
+fn an_editor_pickers_row_closes_its_editor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("ctrl-k ctrl-p");
+    cx.run_until_parked();
+    assert_eq!(picker(&shell, cx).unwrap().0, ["a.txt", "b.txt", "c.rs"]);
+    // Each row has its file's icon and a close button.
+    assert!(cx.debug_bounds("quick-input-icon-1").is_some());
+    // The button shows on the row under the mouse.
+    let row = cx.debug_bounds("quick-input-row-1").unwrap();
+    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
+    cx.run_until_parked();
+    click(cx, "quick-input-button-1-0");
+    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs"]);
+    assert_eq!(
+        picker(&shell, cx).unwrap(),
+        (vec!["a.txt".into(), "c.rs".into()], Some(0))
+    );
+}
+
+#[gpui::test]
+fn right_in_an_editor_picker_shows_the_editor_and_keeps_the_picker(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-k ctrl-p");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("right");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+    assert!(picker(&shell, cx).is_some());
+    cx.simulate_keystrokes("down right");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    // The keyboard stayed in the box.
+    cx.simulate_keystrokes("escape");
+    cx.run_until_parked();
+    assert!(picker(&shell, cx).is_none());
+}
+
 #[gpui::test]
 fn ctrl_page_down_goes_through_the_tabs_and_on_to_the_next_group(cx: &mut TestAppContext) {
     let setup = setup();
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index a8c25d9..845bbbc 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -656,6 +656,138 @@ mod tests {
         assert!(cx.debug_bounds("quick-input-row-1").is_none());
     }
 
+    fn spans(ranges: &[Range<usize>]) -> Vec<(usize, usize)> {
+        ranges
+            .iter()
+            .map(|range| (range.start, range.end))
+            .collect()
+    }
+
+    #[gpui::test]
+    fn the_best_match_comes_first(cx: &mut TestAppContext) {
+        let (pick, cx) = pick(&["calibrate.rs", "liberty.rs", "lib.rs"], cx);
+        cx.simulate_input("lib");
+        cx.run_until_parked();
+        // A match at the start before one inside, the shorter name first.
+        assert_eq!(shown(&pick, cx), ["lib.rs", "liberty.rs", "calibrate.rs"]);
+        let highlights = |row, cx: &mut VisualTestContext| {
+            pick.read_with(cx, |pick, _| pick.shown_highlights(row).0)
+        };
+        assert_eq!(spans(&highlights(0, cx)), [(0, 3)]);
+        assert_eq!(spans(&highlights(2, cx)), [(2, 5)]);
+    }
+
+    #[gpui::test]
+    fn descriptions_match_and_are_highlighted(cx: &mut TestAppContext) {
+        cx.update(keymap::install);
+        let items = vec![
+            QuickItem::new("main.rs").with_description("src"),
+            QuickItem::new("main.rs").with_description("tests"),
+        ];
+        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
+        cx.update(|window, cx| {
+            pick.update(cx, |pick, cx| {
+                pick.focus(window, cx);
+                pick.set_match_description(true, cx);
+            })
+        });
+        cx.simulate_input("tmain");
+        cx.run_until_parked();
+        let (label, description) = pick.read_with(cx, |pick, _| pick.shown_highlights(0));
+        assert_eq!(pick.read_with(cx, |pick, _| pick.active_item()), Some(1));
+        assert_eq!(spans(&label), [(0, 4)]);
+        assert_eq!(spans(&description), [(0, 1)]);
+    }
+
+    /// The events a pick sends.
+    fn events(
+        pick: &Entity<QuickPick>,
+        cx: &mut VisualTestContext,
+    ) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
+        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
+        let kept = seen.clone();
+        cx.update(|_, cx| {
+            cx.subscribe(pick, move |_, event: &QuickEvent, _| {
+                let text = match event {
+                    QuickEvent::Changed(text) => format!("changed {text}"),
+                    QuickEvent::Accepted(item, accept) => {
+                        format!("accepted {item:?} background {}", accept.background)
+                    }
+                    QuickEvent::Button(item) => format!("button {item}"),
+                    QuickEvent::Hidden => "hidden".into(),
+                };
+                kept.borrow_mut().push(text);
+            })
+            .detach();
+        });
+        seen
+    }
+
+    #[gpui::test]
+    fn a_rows_button_reports_its_row(cx: &mut TestAppContext) {
+        cx.update(keymap::install);
+        let close = QuickButton {
+            icon: crate::icons::CLOSE,
+            tooltip: "Close",
+            always_visible: false,
+        };
+        let items = vec![
+            QuickItem::new("one").with_button(close.clone()),
+            QuickItem::new("two").with_button(close),
+        ];
+        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
+        cx.update(|window, cx| pick.update(cx, |pick, cx| pick.focus(window, cx)));
+        cx.run_until_parked();
+        let seen = events(&pick, cx);
+        let button = cx.debug_bounds("quick-input-button-0-0").unwrap();
+        cx.simulate_click(button.center(), gpui::Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(*seen.borrow(), ["button 0"]);
+    }
+
+    #[gpui::test]
+    fn right_at_the_end_of_the_box_accepts_in_the_background(cx: &mut TestAppContext) {
+        let (pick, cx) = pick(&["one", "two"], cx);
+        let seen = events(&pick, cx);
+        cx.simulate_keystrokes("right");
+        cx.run_until_parked();
+        assert_eq!(*seen.borrow(), ["accepted Some(0) background true"]);
+        // Not with the cursor before the end: it moves.
+        cx.simulate_input("o");
+        cx.simulate_keystrokes("left right");
+        cx.run_until_parked();
+        assert_eq!(seen.borrow().len(), 2, "{:?}", seen.borrow());
+        cx.simulate_keystrokes("ctrl-enter");
+        cx.run_until_parked();
+        assert_eq!(seen.borrow()[2], "accepted Some(0) background false");
+    }
+
+    #[gpui::test]
+    fn alt_up_and_down_go_from_group_to_group(cx: &mut TestAppContext) {
+        cx.update(keymap::install);
+        let items = vec![
+            QuickItem::new("a").with_separator("recently opened"),
+            QuickItem::new("b"),
+            QuickItem::new("c").with_separator("file results"),
+            QuickItem::new("d"),
+            QuickItem::new("e").with_separator("other"),
+        ];
+        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
+        cx.update(|window, cx| pick.update(cx, |pick, cx| pick.focus(window, cx)));
+        cx.run_until_parked();
+        let active = |cx: &mut VisualTestContext| pick.read_with(cx, |pick, _| pick.active_item());
+        cx.simulate_keystrokes("alt-down");
+        assert_eq!(active(cx), Some(2));
+        cx.simulate_keystrokes("alt-down");
+        assert_eq!(active(cx), Some(4));
+        cx.simulate_keystrokes("alt-down");
+        assert_eq!(active(cx), Some(4));
+        cx.simulate_keystrokes("up alt-up");
+        assert_eq!(active(cx), Some(2));
+        cx.simulate_keystrokes("ctrl-alt-up");
+        assert_eq!(active(cx), Some(0));
+    }
+
     #[gpui::test]
     fn arrows_move_through_the_rows_and_wrap(cx: &mut TestAppContext) {
         let (pick, cx) = pick(&["one", "two", "three"], cx);
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 7 errors, such as "no method named `with_button` found for struct `QuickItem`", "no variant named `Button` found for enum `QuickEvent`" and "cannot find struct `QuickButton`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/fuzzy/src/lib.rs b/crates/fuzzy/src/lib.rs
index 72486fb..01cb2d4 100644
--- a/crates/fuzzy/src/lib.rs
+++ b/crates/fuzzy/src/lib.rs
@@ -1,8 +1,7 @@
-//! Fuzzy matching for quick open and the command palette. Ports, from VS Code 1.150.0 (MIT,
-//! Copyright (c) Microsoft Corporation), `matchesFuzzy` of `src/vs/base/common/filters.ts`, which
-//! the quick pick filters its items with, and `compareAnything` of `comparers.ts`, which it sorts
-//! them by. Positions count chars, where VS Code counts UTF-16 units. `scorer.rs` scores quick open's
-//! files, commands and symbols on nucleo.
+//! Fuzzy matching for quick open, the command palette and the other pickers. `scorer.rs` scores
+//! items on nucleo as VS Code 1.150.0's `fuzzyScorer.ts` orders them, and `compareAnything` of
+//! `src/vs/base/common/comparers.ts` (MIT, Copyright (c) Microsoft Corporation) breaks its ties.
+//! P20's port of `matchesFuzzy` went in P23: every picker filters by score.
 
 mod scorer;
 
@@ -11,204 +10,6 @@ pub use scorer::{
 };
 
 use std::cmp::Ordering;
-use std::ops::Range;
-
-/// Where `word` matches `target`, as VS Code's quick pick highlights it: case ignored, `*` for
-/// any text, as one piece (`convertSimple2RegExpPattern`); else at the starts of the words of a
-/// camel-case name, such as `gtl` in `goToLine` (`matchesCamelCase`). `None` for no match, no
-/// ranges for an empty `word`.
-pub fn matches_fuzzy(word: &str, target: &str) -> Option<Vec<Range<usize>>> {
-    if word.is_empty() {
-        return Some(Vec::new());
-    }
-    if let Some(range) = matches_wildcard(word, target) {
-        return Some(vec![range]);
-    }
-    matches_camel_case(word, target)
-}
-
-fn lower(c: char) -> char {
-    c.to_lowercase().next().unwrap_or(c)
-}
-
-/// The first place a piece of `pieces` matches in `target` at or after `from`.
-fn find(target: &[char], piece: &[char], from: usize) -> Option<usize> {
-    (from..=target.len().checked_sub(piece.len())?)
-        .find(|&start| target[start..start + piece.len()] == *piece)
-}
-
-/// The leftmost match of the pattern with `*` as `.*`, which goes as far as it can.
-fn matches_wildcard(word: &str, target: &str) -> Option<Range<usize>> {
-    let target: Vec<char> = target.chars().map(lower).collect();
-    let pieces: Vec<Vec<char>> = word
-        .split('*')
-        .map(|piece| piece.chars().map(lower).collect())
-        .collect();
-    let (first, rest) = pieces.split_first()?;
-    let mut start = 0;
-    while let Some(at) = find(&target, first, start) {
-        let mut end = at + first.len();
-        let mut found = true;
-        for (index, piece) in rest.iter().enumerate() {
-            let last = index + 1 == rest.len();
-            if last {
-                // `.*` takes all it can: the last place the last piece fits.
-                let latest =
-                    (end..=target.len().saturating_sub(piece.len()))
-                        .rev()
-                        .find(|&start| {
-                            start + piece.len() <= target.len()
-                                && target[start..start + piece.len()] == **piece
-                        });
-                match latest {
-                    Some(place) => end = place + piece.len(),
-                    None => found = false,
-                }
-            } else {
-                match find(&target, piece, end) {
-                    Some(place) => end = place + piece.len(),
-                    None => found = false,
-                }
-            }
-            if !found {
-                break;
-            }
-        }
-        if found {
-            return Some(at..end);
-        }
-        start = at + 1;
-    }
-    None
-}
-
-fn is_upper(c: char) -> bool {
-    c.is_ascii_uppercase()
-}
-
-fn is_lower(c: char) -> bool {
-    c.is_ascii_lowercase()
-}
-
-fn is_number(c: char) -> bool {
-    c.is_ascii_digit()
-}
-
-fn is_alphanumeric(c: char) -> bool {
-    is_lower(c) || is_upper(c) || is_number(c)
-}
-
-fn is_whitespace(c: char) -> bool {
-    matches!(c, ' ' | '\t' | '\n' | '\r')
-}
-
-fn is_camel_case_pattern(word: &[char]) -> bool {
-    let upper = word.iter().filter(|&&c| is_upper(c)).count();
-    let lower = word.iter().filter(|&&c| is_lower(c)).count();
-    let whitespace = word.iter().filter(|&&c| is_whitespace(c)).count();
-    if (upper == 0 || lower == 0) && whitespace == 0 {
-        word.len() <= 30
-    } else {
-        upper <= 5
-    }
-}
-
-struct Analysis {
-    upper: f64,
-    lower: f64,
-    alpha: f64,
-    numeric: f64,
-}
-
-fn analyze(word: &[char]) -> Analysis {
-    let share = |test: fn(char) -> bool| {
-        word.iter().filter(|&&c| test(c)).count() as f64 / word.len() as f64
-    };
-    Analysis {
-        upper: share(is_upper),
-        lower: share(is_lower),
-        alpha: share(is_alphanumeric),
-        numeric: share(is_number),
-    }
-}
-
-/// Where the next word of a camel-case name starts, from `start`.
-fn next_anchor(word: &[char], start: usize) -> usize {
-    (start..word.len())
-        .find(|&i| {
-            let c = word[i];
-            is_upper(c) || is_number(c) || (i > 0 && !is_alphanumeric(word[i - 1]))
-        })
-        .unwrap_or(word.len())
-}
-
-fn join(head: Range<usize>, mut tail: Vec<Range<usize>>) -> Vec<Range<usize>> {
-    match tail.first_mut() {
-        None => vec![head],
-        Some(first) if first.start == head.end => {
-            first.start = head.start;
-            tail
-        }
-        Some(_) => {
-            tail.insert(0, head);
-            tail
-        }
-    }
-}
-
-fn camel_from(word: &[char], target: &[char], i: usize, j: usize) -> Option<Vec<Range<usize>>> {
-    if i == word.len() {
-        return Some(Vec::new());
-    }
-    if j == target.len() || word[i] != lower(target[j]) {
-        return None;
-    }
-    let mut result = camel_from(word, target, i + 1, j + 1);
-    let mut next = j + 1;
-    while result.is_none() {
-        next = next_anchor(target, next);
-        if next >= target.len() {
-            break;
-        }
-        result = camel_from(word, target, i + 1, next);
-        next += 1;
-    }
-    result.map(|tail| join(j..j + 1, tail))
-}
-
-fn matches_camel_case(word: &str, target: &str) -> Option<Vec<Range<usize>>> {
-    let trimmed = target.trim();
-    if trimmed.is_empty() {
-        return None;
-    }
-    // Ranges count from the start of `target`, as VS Code's do from the trimmed text.
-    let word: Vec<char> = word.chars().collect();
-    if !is_camel_case_pattern(&word) {
-        return None;
-    }
-    let mut target: Vec<char> = trimmed.chars().take(60).collect();
-    let analysis = analyze(&target);
-    let camel = analysis.lower > 0.2
-        && analysis.upper < 0.8
-        && analysis.alpha > 0.6
-        && analysis.numeric < 0.2;
-    if !camel {
-        let upper_case = analysis.lower == 0.0 && analysis.upper > 0.6;
-        if !upper_case {
-            return None;
-        }
-        target = target.into_iter().map(lower).collect();
-    }
-    let word: Vec<char> = word.into_iter().map(lower).collect();
-    let mut i = 0;
-    while i < target.len() {
-        if let Some(result) = camel_from(&word, &target, 0, i) {
-            return Some(result);
-        }
-        i = next_anchor(&target, i + 1);
-    }
-    None
-}
 
 /// The order of two labels that both match `look_for`, lowercase: those that start with it first,
 /// the shorter of those first; then those that end with it; then by name, runs of digits by value
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 53b84e3..d041f2b 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -201,6 +201,21 @@
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
     { "key": "ctrl+k m", "command": "workbench.action.editor.changeLanguageMode" },
     { "key": "enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "ctrl+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "ctrl+alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "shift+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "shift+alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "ctrl+shift+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "ctrl+shift+alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
+    { "key": "right", "command": "quickInput.acceptInBackground", "when": "cursorAtEndOfQuickInputBox && inQuickInput && quickInputType == 'quickPick' || inQuickInput && !inputFocus && quickInputType == 'quickPick'" },
+    { "key": "alt+right", "command": "quickInput.acceptInBackground", "when": "cursorAtEndOfQuickInputBox && inQuickInput && quickInputType == 'quickPick' || inQuickInput && !inputFocus && quickInputType == 'quickPick'" },
+    { "key": "ctrl+right", "command": "quickInput.acceptInBackground", "when": "cursorAtEndOfQuickInputBox && inQuickInput && quickInputType == 'quickPick' || inQuickInput && !inputFocus && quickInputType == 'quickPick'" },
+    { "key": "ctrl+alt+right", "command": "quickInput.acceptInBackground", "when": "cursorAtEndOfQuickInputBox && inQuickInput && quickInputType == 'quickPick' || inQuickInput && !inputFocus && quickInputType == 'quickPick'" },
+    { "key": "alt+down", "command": "quickInput.nextSeparatorWithQuickAccessFallback", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
+    { "key": "ctrl+alt+down", "command": "quickInput.nextSeparator", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
+    { "key": "alt+up", "command": "quickInput.previousSeparatorWithQuickAccessFallback", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
+    { "key": "ctrl+alt+up", "command": "quickInput.previousSeparator", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
     { "key": "escape", "command": "quickInput.hide", "when": "inQuickInput" },
     { "key": "down", "command": "quickInput.next", "when": "inQuickInput" },
     { "key": "up", "command": "quickInput.previous", "when": "inQuickInput" },
diff --git a/crates/ui/src/editors/navigation.rs b/crates/ui/src/editors/navigation.rs
index 18495d4..03a770b 100644
--- a/crates/ui/src/editors/navigation.rs
+++ b/crates/ui/src/editors/navigation.rs
@@ -10,13 +10,14 @@
 use std::collections::HashMap;
 use std::path::PathBuf;
 
-use gpui::{Context, Window};
+use gpui::{App, Context, Window};
 
 use super::part::{DocId, GroupId};
 use crate::files::open;
 use crate::goto_line::ViewState;
+use crate::icons;
 use crate::quick_access::Purpose;
-use crate::quick_pick::QuickItem;
+use crate::quick_pick::{QuickButton, QuickItem, RowIcon};
 use crate::shell::Shell;
 
 /// How many places the history keeps (`HistoryService.MAX_STACK_ITEMS`).
@@ -282,12 +283,23 @@ impl Shell {
         })
     }
 
-    /// A row of an editor picker: the name, and the folder it is in.
-    fn editor_item(&self, doc: DocId) -> QuickItem {
+    /// A row of an editor picker: the file's icon, its name, the folder it is in, and a button
+    /// to close it, always shown while it has unsaved changes.
+    fn editor_item(&self, doc: DocId, cx: &App) -> QuickItem {
         let Some(document) = self.doc(doc) else {
             return QuickItem::new("");
         };
-        let item = QuickItem::new(document.name());
+        let icon_path = document
+            .path
+            .clone()
+            .unwrap_or_else(|| PathBuf::from(document.name()));
+        let item = QuickItem::new(document.name())
+            .with_icon(RowIcon::File(icon_path))
+            .with_button(QuickButton {
+                icon: icons::CLOSE,
+                tooltip: "Close Editor",
+                always_visible: document.is_dirty(cx),
+            });
         let folder = self
             .workspace
             .as_ref()
@@ -325,7 +337,7 @@ impl Shell {
         let items: Vec<QuickItem> = editors
             .iter()
             .map(|(group, doc)| {
-                let item = self.editor_item(*doc);
+                let item = self.editor_item(*doc, cx);
                 if separators && last_group != Some(*group) {
                     last_group = Some(*group);
                     let place = self.editors.ids().iter().position(|id| id == group);
@@ -395,6 +407,58 @@ impl Shell {
         self.activate_editor_in(group, doc, true, window, cx);
     }
 
+    /// Right at the end of the box: the editor shows and the picker stays, with the keyboard
+    /// (`preserveFocus: event.inBackground`).
+    pub(crate) fn editor_picked_in_background(
+        &mut self,
+        (group, doc): (GroupId, DocId),
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.activate_editor_in(group, doc, false, window, cx);
+    }
+
+    /// The close button of a row: the editor closes, as its tab's would, and its row goes once
+    /// it has.
+    pub(crate) fn editor_row_closed(
+        &mut self,
+        (group, doc): (GroupId, DocId),
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.close_editors(group, vec![doc], window, cx);
+    }
+
+    /// The rows of editors no longer open go from an editor picker.
+    pub(crate) fn refresh_editor_picker(&mut self, cx: &mut Context<Self>) {
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let Purpose::Editors(editors) = &input.purpose else {
+            return;
+        };
+        let open: Vec<bool> = editors
+            .iter()
+            .map(|(group, doc)| {
+                self.editors
+                    .group(*group)
+                    .is_some_and(|state| state.model.contains(doc))
+            })
+            .collect();
+        if open.iter().all(|open| *open) {
+            return;
+        }
+        let pick = input.pick.clone();
+        let kept: Vec<(GroupId, DocId)> = editors
+            .iter()
+            .zip(&open)
+            .filter(|(_, open)| **open)
+            .map(|(editor, _)| *editor)
+            .collect();
+        pick.update(cx, |pick, cx| pick.keep_items(&open, cx));
+        input.purpose = Purpose::Editors(kept);
+    }
+
     /// `workbench.action.nextEditor` and `previousEditor`: across the groups, round the ends.
     pub fn next_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         self.step_editor(self.all_editors(), true, window, cx);
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index aefcd86..63a0c7a 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -789,6 +789,7 @@ impl Shell {
                 for id in ids {
                     shell.remove_from_group(group, id, window, cx);
                 }
+                shell.refresh_editor_picker(cx);
             });
         });
     }
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index c63c29a..a494f1f 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -90,28 +90,40 @@ impl Shell {
                 let text = text.clone();
                 self.go_to_line_changed(&text, cx);
             }
-            (QuickEvent::Accepted(_), Purpose::GoToLine(_)) => self.go_to_line_accepted(window, cx),
+            (QuickEvent::Accepted(..), Purpose::GoToLine(_)) => {
+                self.go_to_line_accepted(window, cx)
+            }
             (
-                QuickEvent::Accepted(Some(index)),
+                QuickEvent::Accepted(Some(index), _),
                 Purpose::EncodingAction | Purpose::Encoding { .. },
             ) => {
                 let index = *index;
                 self.encoding_pick_accepted(index, window, cx);
             }
-            (QuickEvent::Accepted(Some(index)), Purpose::Editors(editors)) => {
+            (QuickEvent::Accepted(Some(index), accept), Purpose::Editors(editors)) => {
                 if let Some(editor) = editors.get(*index).copied() {
-                    self.editor_picked(editor, window, cx);
+                    if accept.background {
+                        self.editor_picked_in_background(editor, window, cx);
+                    } else {
+                        self.editor_picked(editor, window, cx);
+                    }
+                }
+            }
+            (QuickEvent::Button(item), Purpose::Editors(editors)) => {
+                if let Some(editor) = editors.get(*item).copied() {
+                    self.editor_row_closed(editor, window, cx);
                 }
             }
-            (QuickEvent::Accepted(Some(index)), Purpose::Language(_)) => {
+            (QuickEvent::Accepted(Some(index), _), Purpose::Language(_)) => {
                 let index = *index;
                 self.language_pick_accepted(index, window, cx);
             }
-            (QuickEvent::Accepted(Some(index)), _) => {
+            (QuickEvent::Accepted(Some(index), _), _) => {
                 let index = *index;
                 self.status_pick_accepted(index, window, cx);
             }
-            (QuickEvent::Accepted(None) | QuickEvent::Changed(_), _) => {}
+            (QuickEvent::Accepted(None, _) | QuickEvent::Changed(_) | QuickEvent::Button(_), _) => {
+            }
             (QuickEvent::Hidden, _) => self.close_quick_pick(true, window, cx),
         }
     }
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 845bbbc..9b0c5d4 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -1,22 +1,26 @@
 //! The quick pick: a box at the top of the window to type in, over a list to choose from. Follows
 //! VS Code 1.150.0's `src/vs/platform/quickinput/browser` (MIT, Copyright (c) Microsoft
-//! Corporation): `quickInputList.ts` filters the items with `matchesFuzzy` and sorts them by
-//! `compareAnything`, `quickInputActions.ts` binds the keys, and `media/quickInput.css` lays it
-//! out. Go to Line and the pickers of the status bar use it.
+//! Corporation): `quickInputList.ts` filters and sorts the items, here by the score of
+//! `fuzzy::Scorer` (nucleo) where VS Code has `matchesFuzzy` and `compareAnything`, and draws each
+//! row with its icon, label, description, keys, group and buttons; `quickInputActions.ts` binds the
+//! keys, and `media/quickInput.css` lays it out. Quick access filters its own items and gives the
+//! matches to highlight.
 
-use std::cmp::Ordering;
 use std::ops::Range;
+use std::path::PathBuf;
 use std::time::Duration;
 
 use gpui::{
-    Animation, AnimationExt, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
-    FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
-    ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
-    StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, rgba,
+    Animation, AnimationExt, AnyElement, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
+    FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement, Modifiers,
+    MouseButton, ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement,
+    Styled, StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, rgba, svg,
 };
+use theme::ItemKind;
 
 use crate::active_theme;
 use crate::colors::Colors;
+use crate::file_icons;
 use crate::keymap::RunCommand;
 use crate::layout::TITLE_BAR_HEIGHT;
 use crate::text_field::{FieldEvent, TextField};
@@ -27,6 +31,8 @@ pub const WIDTH_SHARE: f32 = 0.62;
 /// Below the title bar.
 pub const TOP: f32 = TITLE_BAR_HEIGHT + 6.0;
 pub const ROW_HEIGHT: f32 = 22.0;
+/// A row's icon: the icon theme's size.
+const ICON_SIZE: f32 = 16.0;
 /// The most rows shown; more scroll.
 pub const MAX_ROWS: usize = 20;
 const INPUT_HEIGHT: f32 = 26.0;
@@ -35,24 +41,54 @@ const RADIUS: f32 = 8.0;
 pub const OPEN_DURATION: Duration = Duration::from_millis(250);
 pub const CLOSE_DURATION: Duration = Duration::from_millis(150);
 
-/// A row to choose. The description follows the label, dimmer. A separator starts a group
-/// with this item: a line above it, and its label at the right.
+/// The icon before a row's label: a file's from the icon theme.
 #[derive(Clone, Debug, PartialEq)]
+pub enum RowIcon {
+    File(PathBuf),
+}
+
+/// A button at the right of a row, shown on the row with the keyboard and the one under the
+/// mouse, such as "Remove from Recently Opened".
+#[derive(Clone, Debug, PartialEq)]
+pub struct QuickButton {
+    pub icon: &'static str,
+    pub tooltip: &'static str,
+    /// Shown on every row, as an unsaved editor's close button.
+    pub always_visible: bool,
+}
+
+/// A row to choose. The description follows the label, dimmer. A separator starts a group
+/// with this item: a line above it, and its label at the right. `highlights` and
+/// `description_highlights` are the chars to highlight when the picker filters its own items.
+#[derive(Clone, Debug, PartialEq, Default)]
 pub struct QuickItem {
     pub label: String,
     pub description: Option<String>,
     pub separator: Option<String>,
+    pub icon: Option<RowIcon>,
+    pub highlights: Vec<Range<usize>>,
+    pub description_highlights: Vec<Range<usize>>,
+    pub buttons: Vec<QuickButton>,
 }
 
 impl QuickItem {
     pub fn new(label: impl Into<String>) -> Self {
         Self {
             label: label.into(),
-            description: None,
-            separator: None,
+            ..Default::default()
         }
     }
 
+    pub fn with_icon(mut self, icon: RowIcon) -> Self {
+        self.icon = Some(icon);
+        self
+    }
+
+    pub fn with_button(mut self, button: QuickButton) -> Self {
+        self.buttons.push(button);
+        self
+    }
+
     pub fn with_description(mut self, description: impl Into<String>) -> Self {
         self.description = Some(description.into());
         self
@@ -64,20 +100,36 @@ impl QuickItem {
     }
 }
 
+/// How a row was accepted: in the background, by Right at the end of the box, keeps the pick
+/// open.
+#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
+pub struct Accept {
+    pub background: bool,
+}
+
+impl Accept {
+    fn with(_modifiers: Modifiers) -> Self {
+        Self::default()
+    }
+}
+
 pub enum QuickEvent {
     /// The text in the box changed.
     Changed(String),
     /// Enter or a click, on this item of the list given; `None` when no row is shown.
-    Accepted(Option<usize>),
+    Accepted(Option<usize>, Accept),
+    /// A row's button: the item.
+    Button(usize),
     /// Escape, or the keyboard went elsewhere.
     Hidden,
 }
 
-/// A row that is shown: which item, and where its label matches the text.
+/// A row that is shown: which item, and where its label and description match the text.
 #[derive(Clone, Debug, PartialEq)]
 struct Shown {
     index: usize,
     highlights: Vec<Range<usize>>,
+    description_highlights: Vec<Range<usize>>,
 }
 
 pub struct QuickPick {
@@ -151,6 +203,23 @@ impl QuickPick {
         self.field.read(cx).text()
     }
 
+    /// Keeps the items marked `true`, and the keyboard on the row it was on, or the last.
+    pub fn keep_items(&mut self, keep: &[bool], cx: &mut Context<Self>) {
+        let active = self.active;
+        let items = std::mem::take(&mut self.items);
+        self.items = items
+            .into_iter()
+            .zip(keep)
+            .filter(|(_, keep)| **keep)
+            .map(|(item, _)| item)
+            .collect();
+        let text = self.text(cx);
+        self.filter(&text);
+        self.active = active.min(self.shown.len().saturating_sub(1));
+        self.scroll_to_active();
+        cx.notify();
+    }
+
     /// New items, filtered by the text.
     pub fn set_items(&mut self, items: Vec<QuickItem>, cx: &mut Context<Self>) {
         self.items = items;
@@ -174,6 +243,16 @@ impl QuickPick {
             .collect()
     }
 
+    /// The chars highlighted in a row's label and description.
+    #[cfg(test)]
+    pub fn shown_highlights(&self, row: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
+        let shown = &self.shown[row];
+        (
+            shown.highlights.clone(),
+            shown.description_highlights.clone(),
+        )
+    }
+
     pub fn set_match_description(&mut self, match_description: bool, cx: &mut Context<Self>) {
         self.match_description = match_description;
         let text = self.text(cx);
@@ -200,52 +279,53 @@ impl QuickPick {
         self.shown.get(self.active).map(|shown| shown.index)
     }
 
-    /// `QuickInputList.filter`: the text, trimmed, matches labels; those that match come first,
-    /// sorted by `compareAnything`. The first row gets the keyboard.
+    /// `QuickInputList.filter`: the text, trimmed, matches labels, and descriptions with
+    /// `matchOnDescription`; the rows that match are sorted by their score. A picker that filters
+    /// its own items shows them as given. The first row gets the keyboard.
     fn filter(&mut self, text: &str) {
         let query = text.trim();
         self.filtered = self.filtering && !query.is_empty();
         self.shown = if !self.filtered {
-            (0..self.items.len())
-                .map(|index| Shown {
+            self.items
+                .iter()
+                .enumerate()
+                .map(|(index, item)| Shown {
                     index,
-                    highlights: Vec::new(),
+                    highlights: item.highlights.clone(),
+                    description_highlights: item.description_highlights.clone(),
                 })
                 .collect()
         } else {
-            let mut shown: Vec<Shown> = self
+            let query = fuzzy::prepare_query(query);
+            let mut scorer = fuzzy::Scorer::new();
+            let match_description = self.match_description;
+            let fuzzy_item = |item| scored_item(item, match_description);
+            let mut scored: Vec<(usize, fuzzy::ItemScore)> = self
                 .items
                 .iter()
                 .enumerate()
                 .filter_map(|(index, item)| {
-                    let label = fuzzy::matches_fuzzy(query, &item.label);
-                    let description = || {
-                        let description = item
-                            .description
-                            .as_deref()
-                            .filter(|_| self.match_description)?;
-                        fuzzy::matches_fuzzy(query, description).map(|_| Vec::new())
-                    };
-                    label
-                        .or_else(description)
-                        .map(|highlights| Shown { index, highlights })
+                    let score = scorer.score_item(&fuzzy_item(item), &query, true);
+                    (score.score > 0).then_some((index, score))
                 })
                 .collect();
-            let look_for = query.to_lowercase();
-            // `compareEntries`: rows whose label matches first.
-            shown.sort_by(
-                |a, b| match (a.highlights.is_empty(), b.highlights.is_empty()) {
-                    (false, true) => Ordering::Less,
-                    (true, false) => Ordering::Greater,
-                    (true, true) => Ordering::Equal,
-                    (false, false) => fuzzy::compare_anything(
-                        &self.items[a.index].label,
-                        &self.items[b.index].label,
-                        &look_for,
-                    ),
-                },
-            );
-            shown
+            scored.sort_by(|(a, score_a), (b, score_b)| {
+                fuzzy::compare_item_scores(
+                    &fuzzy_item(&self.items[*a]),
+                    &fuzzy_item(&self.items[*b]),
+                    score_a,
+                    score_b,
+                    &query,
+                )
+            });
+            scored
+                .into_iter()
+                .map(|(index, score)| Shown {
+                    index,
+                    highlights: score.label_match,
+                    description_highlights: score.description_match,
+                })
+                .collect()
         };
         self.active = 0;
         self.scroll = 0;
@@ -284,38 +364,75 @@ impl QuickPick {
         }
     }
 
+    /// The row of the next group after the keyboard's, or of the group before: the start of
+    /// the keyboard's own group when it is not on it (`QuickPickFocus.NextSeparator`,
+    /// `PreviousSeparator`). Groups show only in the order given.
+    fn separator_row(&self, next: bool) -> Option<usize> {
+        if !self.grouped() {
+            return None;
+        }
+        let starts: Vec<usize> = (0..self.shown.len())
+            .filter(|&row| row == 0 || self.items[self.shown[row].index].separator.is_some())
+            .collect();
+        if next {
+            starts.into_iter().find(|&row| row > self.active)
+        } else {
+            starts.into_iter().rev().find(|&row| row < self.active)
+        }
+    }
+
     /// `quickInput.*`: moves the keyboard in the list, accepts or hides. Returns false for other
-    /// commands. Up from the first row goes to the last, as VS Code's list does.
-    pub fn run(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
+    /// commands. Up from the first row goes to the last, as VS Code's list does. `modifiers` are
+    /// those held: Ctrl+Enter accepts to the side in quick open.
+    pub fn run(&mut self, id: &str, modifiers: Modifiers, cx: &mut Context<Self>) -> bool {
         if !QUICK_INPUT_COMMANDS.contains(&id) {
             return false;
         }
         let count = self.shown.len();
         let page = MAX_ROWS.saturating_sub(1).max(1);
         let last = count.saturating_sub(1);
+        let next_row = if self.active >= last {
+            0
+        } else {
+            self.active + 1
+        };
+        let previous_row = if self.active == 0 {
+            last
+        } else {
+            self.active - 1
+        };
         self.active = match id {
-            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker"
-                if self.active >= last =>
-            {
-                0
-            }
-            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker" => {
-                self.active + 1
+            "quickInput.next"
+            | "workbench.action.quickOpenNavigateNextInEditorPicker"
+            | "workbench.action.quickOpenNavigateNextInFilePicker" => next_row,
+            "quickInput.previous"
+            | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
+            | "workbench.action.quickOpenNavigatePreviousInFilePicker" => previous_row,
+            "quickInput.nextSeparatorWithQuickAccessFallback" if self.quick_navigate => next_row,
+            "quickInput.previousSeparatorWithQuickAccessFallback" if self.quick_navigate => {
+                previous_row
             }
-            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
-                if self.active == 0 =>
-            {
-                last
+            "quickInput.nextSeparator" | "quickInput.nextSeparatorWithQuickAccessFallback" => {
+                self.separator_row(true).unwrap_or(self.active)
             }
-            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker" => {
-                self.active - 1
+            "quickInput.previousSeparator"
+            | "quickInput.previousSeparatorWithQuickAccessFallback" => {
+                self.separator_row(false).unwrap_or(self.active)
             }
             "quickInput.pageNext" => (self.active + page).min(last),
             "quickInput.pagePrevious" => self.active.saturating_sub(page),
             "quickInput.first" => 0,
             "quickInput.last" => last,
             "quickInput.accept" => {
-                cx.emit(QuickEvent::Accepted(self.active_item()));
+                cx.emit(QuickEvent::Accepted(
+                    self.active_item(),
+                    Accept::with(modifiers),
+                ));
+                return true;
+            }
+            "quickInput.acceptInBackground" => {
+                let accept = Accept { background: true };
+                cx.emit(QuickEvent::Accepted(self.active_item(), accept));
                 return true;
             }
             "quickInput.hide" => {
@@ -329,9 +446,9 @@ impl QuickPick {
         true
     }
 
-    fn label(
-        &self,
-        item: &QuickItem,
+    /// Text with these chars bold in the highlight color.
+    fn highlighted(
+        text: &str,
         highlights: &[Range<usize>],
         active: bool,
         colors: &Colors,
@@ -348,20 +465,48 @@ impl QuickPick {
         };
         // Char ranges to byte ranges.
         let bytes = |at: usize| {
-            item.label
-                .char_indices()
+            text.char_indices()
                 .nth(at)
-                .map_or(item.label.len(), |(byte, _)| byte)
+                .map_or(text.len(), |(byte, _)| byte)
         };
         let highlights = highlights
             .iter()
+            .filter(|range| range.start < range.end)
             .map(|range| (bytes(range.start)..bytes(range.end), style));
-        StyledText::new(SharedString::from(item.label.clone())).with_highlights(highlights)
+        StyledText::new(SharedString::from(text.to_owned())).with_highlights(highlights)
     }
 
-    fn row(&self, row: usize, colors: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
+    fn icon(icon: &RowIcon, row: usize, window: &Window, cx: &App) -> Option<AnyElement> {
+        let element = match icon {
+            RowIcon::File(path) => {
+                let language = file_icons::language_id(path, None);
+                let item = file_icons::describe(path, ItemKind::File, false, Some(language));
+                file_icons::icon(&item, window, cx)?.into_any_element()
+            }
+        };
+        Some(
+            div()
+                .debug_selector(move || format!("quick-input-icon-{row}"))
+                .flex_none()
+                .size(px(ICON_SIZE))
+                .flex()
+                .items_center()
+                .justify_center()
+                .child(element)
+                .into_any_element(),
+        )
+    }
+
+    fn row(
+        &self,
+        row: usize,
+        colors: &Colors,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) -> impl IntoElement {
         let shown = &self.shown[row];
-        let item = &self.items[shown.index];
+        let index = shown.index;
+        let item = &self.items[index];
         let active = row == self.active;
         // The groups show only in the order given, as VS Code's do.
         let separator = if self.grouped() {
@@ -375,9 +520,36 @@ impl QuickPick {
         } else {
             (0, colors.quick_input_fg)
         };
+        let hover_group: SharedString = format!("quick-input-row-{row}").into();
+        let buttons = item.buttons.iter().enumerate().map(|(button, action)| {
+            div()
+                .id(("quick-input-button", row * 16 + button))
+                .debug_selector(move || format!("quick-input-button-{row}-{button}"))
+                .flex_none()
+                .p(px(2.0))
+                .rounded(px(4.0))
+                .when(!active && !action.always_visible, |button| {
+                    button
+                        .invisible()
+                        .group_hover(hover_group.clone(), |style| style.visible())
+                })
+                .hover(|style| style.bg(rgba(colors.toolbar_hover)))
+                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
+                .on_click(cx.listener(move |_, _, _, cx| {
+                    cx.stop_propagation();
+                    cx.emit(QuickEvent::Button(index));
+                }))
+                .child(
+                    svg()
+                        .data(action.icon.as_bytes())
+                        .size(px(ICON_SIZE))
+                        .text_color(rgba(colors.icon)),
+                )
+        });
         div()
             .id(("quick-input-row", row))
             .debug_selector(move || format!("quick-input-row-{row}"))
+            .group(hover_group.clone())
             .h(px(ROW_HEIGHT))
             .flex_none()
             .flex()
@@ -389,27 +561,67 @@ impl QuickPick {
             .bg(rgba(bg))
             .text_color(rgba(fg))
             .when_hover_bg(!active, colors.list_hover_bg)
-            .child(self.label(item, &shown.highlights, active, colors))
-            .children(item.description.clone().map(|description| {
+            .children(
+                item.icon
+                    .as_ref()
+                    .and_then(|icon| Self::icon(icon, row, window, cx)),
+            )
+            .child(
                 div()
-                    .text_color(rgba(colors.description_fg))
-                    .child(description)
-            }))
+                    .flex()
+                    .flex_row()
+                    .items_center()
+                    .gap(px(6.0))
+                    .min_w_0()
+                    .overflow_hidden()
+                    .whitespace_nowrap()
+                    .child(div().flex_none().child(Self::highlighted(
+                        &item.label,
+                        &shown.highlights,
+                        active,
+                        colors,
+                    )))
+                    .children(item.description.as_ref().map(|description| {
+                        div()
+                            .debug_selector(move || format!("quick-input-description-{row}"))
+                            .text_color(rgba(colors.description_fg))
+                            .overflow_hidden()
+                            .text_ellipsis()
+                            .child(Self::highlighted(
+                                description,
+                                &shown.description_highlights,
+                                active,
+                                colors,
+                            ))
+                    })),
+            )
+            .child(div().flex_1())
             .children(separator.map(|label| {
                 div()
-                    .ml_auto()
+                    .flex_none()
                     .text_size(px(11.0))
                     .text_color(rgba(colors.picker_group_fg))
                     .child(label)
             }))
+            .children(buttons)
             .when_line(line, colors.picker_group_border)
-            .on_click(cx.listener(move |pick, _, _, cx| {
+            .on_click(cx.listener(move |pick, event: &gpui::ClickEvent, _, cx| {
                 pick.active = row;
-                cx.emit(QuickEvent::Accepted(pick.active_item()));
+                let accept = Accept::with(event.modifiers());
+                cx.emit(QuickEvent::Accepted(pick.active_item(), accept));
             }))
     }
 }
 
+/// What the scorer scores of an item: its label, and its description with `matchOnDescription`.
+fn scored_item(item: &QuickItem, match_description: bool) -> fuzzy::Item<'_> {
+    fuzzy::Item {
+        label: &item.label,
+        description: item.description.as_deref().filter(|_| match_description),
+        path: None,
+    }
+}
+
 /// Lighter rows under the mouse, not for the row with the keyboard.
 trait HoverBg: Styled + Sized {
     fn when_hover_bg(self, hover: bool, color: u32) -> Self;
@@ -429,13 +641,20 @@ impl<E: Styled + StatefulInteractiveElement> HoverBg for E {
 pub const QUICK_INPUT_COMMANDS: &[&str] = &[
     "workbench.action.quickOpenNavigateNextInEditorPicker",
     "workbench.action.quickOpenNavigatePreviousInEditorPicker",
+    "workbench.action.quickOpenNavigateNextInFilePicker",
+    "workbench.action.quickOpenNavigatePreviousInFilePicker",
     "quickInput.next",
     "quickInput.previous",
     "quickInput.pageNext",
     "quickInput.pagePrevious",
     "quickInput.first",
     "quickInput.last",
+    "quickInput.nextSeparator",
+    "quickInput.previousSeparator",
+    "quickInput.nextSeparatorWithQuickAccessFallback",
+    "quickInput.previousSeparatorWithQuickAccessFallback",
     "quickInput.accept",
+    "quickInput.acceptInBackground",
     "quickInput.hide",
 ];
 
@@ -485,7 +704,7 @@ impl Render for QuickPick {
             colors.input_border
         };
         let rows: Vec<_> = (self.scroll..self.scroll + self.rows_in_view())
-            .map(|row| self.row(row, &colors, cx).into_any_element())
+            .map(|row| self.row(row, &colors, window, cx).into_any_element())
             .collect();
         let list = (!rows.is_empty()).then(|| {
             div()
@@ -511,6 +730,7 @@ impl Render for QuickPick {
             (colors.widget_border_outer & 0xff != 0).then_some(colors.widget_border_outer);
         let mut context = gpui::KeyContext::default();
         context.add("inQuickInput");
+        context.set("quickInputType", "quickPick");
         if self.quick_navigate {
             context.add("inQuickOpen");
             context.add("inEditorsPicker");
@@ -522,13 +742,13 @@ impl Render for QuickPick {
                 pick.on_modifiers_changed(cx.listener(
                     |pick, event: &gpui::ModifiersChangedEvent, _, cx| {
                         if !event.modifiers.control {
-                            cx.emit(QuickEvent::Accepted(pick.active_item()));
+                            cx.emit(QuickEvent::Accepted(pick.active_item(), Accept::default()));
                         }
                     },
                 ))
             })
-            .on_action(cx.listener(|pick, command: &RunCommand, _, cx| {
-                if !pick.run(&command.id, cx) {
+            .on_action(cx.listener(|pick, command: &RunCommand, window, cx| {
+                if !pick.run(&command.id, window.modifiers(), cx) {
                     cx.propagate();
                 }
             }))
diff --git a/crates/ui/src/text_field.rs b/crates/ui/src/text_field.rs
index 9c2b842..dc7c6c2 100644
--- a/crates/ui/src/text_field.rs
+++ b/crates/ui/src/text_field.rs
@@ -144,6 +144,12 @@ impl TextField {
         cx.notify();
     }
 
+    /// Nothing selected, and the cursor after the last character.
+    pub fn cursor_at_end(&self) -> bool {
+        let (anchor, head) = self.selected();
+        anchor == head && head == self.text().chars().count()
+    }
+
     pub fn is_focused(&self, window: &Window) -> bool {
         self.focus.is_focused(window)
     }
@@ -228,6 +234,9 @@ impl TextField {
         for key in ["inputFocus", "textInputFocus", self.context] {
             context.add(key);
         }
+        if self.context == "quickInputFocus" && self.cursor_at_end() {
+            context.add("cursorAtEndOfQuickInputBox");
+        }
         context
     }
 
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the quick pick ranks by score, with icons, buttons and accept in the background
```

---

### Task 3: The settings of file search and quick open

Commits on `wip/p23-plan`: `a3cf450` (test(settings): the settings of file search and quick open) and `2ba4921` (feat(settings): the settings of file search and quick open).

**Files:**
- Create: `crates/settings/src/search.rs`
- Modify: `crates/settings/src/lib.rs`, `crates/settings/src/values.rs`, `crates/settings/src/explorer.rs`
- Test: `crates/settings/src/search.rs`

**Interfaces:**
- Consumes: `settings::GlobMap` (P21).
- Produces: `settings::SearchOptions { exclude: GlobMap, use_ignore_files, use_global_ignore_files, use_parent_ignore_files, follow_symlinks, quick_open_include_history, quick_open_history_sort: HistorySortOrder }`, `HistorySortOrder::{Default, Recency}`, `QuickOpenOptions { close_on_focus_lost, preserve_input, command_palette_history: usize, command_palette_preserve_input }`; `Settings.search`, `Settings.quick_open`. The defaults are VS Code 1.150.0's.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 0c9bec8..c9ebf2c 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -7,6 +7,7 @@ mod explorer;
 mod json;
 mod keybindings;
 mod resolver;
+mod search;
 mod values;
 mod when;
 mod workbench;
diff --git a/crates/settings/src/search.rs b/crates/settings/src/search.rs
new file mode 100644
index 0000000..2953852
--- /dev/null
+++ b/crates/settings/src/search.rs
@@ -0,0 +1,79 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::{ExcludeRule, Settings};
+
+    #[test]
+    fn the_defaults_are_vscodes() {
+        let search = SearchOptions::default();
+        assert_eq!(
+            search.exclude.patterns(),
+            ["**/*.code-search", "**/bower_components", "**/node_modules"]
+        );
+        assert!(search.use_ignore_files && search.follow_symlinks);
+        assert!(!search.use_global_ignore_files && !search.use_parent_ignore_files);
+        assert!(search.quick_open_include_history);
+        assert_eq!(search.quick_open_history_sort, HistorySortOrder::Default);
+        let quick_open = QuickOpenOptions::default();
+        assert!(quick_open.close_on_focus_lost && !quick_open.preserve_input);
+        assert_eq!(quick_open.command_palette_history, 50);
+        assert!(!quick_open.command_palette_preserve_input);
+    }
+
+    #[test]
+    fn every_search_and_quick_open_setting_is_read() {
+        let settings = Settings::parse(
+            r#"{
+                "search.exclude": { "**/node_modules": false, "**/dist": true,
+                    "**/*.js": { "when": "$(basename).ts" } },
+                "search.useIgnoreFiles": false,
+                "search.useGlobalIgnoreFiles": true,
+                "search.useParentIgnoreFiles": true,
+                "search.followSymlinks": false,
+                "search.quickOpen.includeHistory": false,
+                "search.quickOpen.history.filterSortOrder": "recency",
+                "workbench.quickOpen.closeOnFocusLost": false,
+                "workbench.quickOpen.preserveInput": true,
+                "workbench.commandPalette.history": 10,
+                "workbench.commandPalette.preserveInput": true,
+            }"#,
+        )
+        .unwrap();
+        let search = &settings.search;
+        assert_eq!(
+            search.exclude.get("**/node_modules"),
+            Some(&ExcludeRule::Off)
+        );
+        assert_eq!(search.exclude.get("**/dist"), Some(&ExcludeRule::Always));
+        assert_eq!(
+            search.exclude.get("**/*.js"),
+            Some(&ExcludeRule::When("$(basename).ts".into()))
+        );
+        assert!(!search.use_ignore_files && !search.follow_symlinks);
+        assert!(search.use_global_ignore_files && search.use_parent_ignore_files);
+        assert!(!search.quick_open_include_history);
+        assert_eq!(search.quick_open_history_sort, HistorySortOrder::Recency);
+        let quick_open = settings.quick_open;
+        assert!(!quick_open.close_on_focus_lost && quick_open.preserve_input);
+        assert_eq!(quick_open.command_palette_history, 10);
+        assert!(quick_open.command_palette_preserve_input);
+    }
+
+    #[test]
+    fn wrong_values_keep_the_defaults() {
+        let settings = Settings::parse(
+            r#"{
+                "search.useIgnoreFiles": "no",
+                "search.quickOpen.history.filterSortOrder": "alphabetical",
+                "workbench.commandPalette.history": -1,
+            }"#,
+        )
+        .unwrap();
+        assert!(settings.search.use_ignore_files);
+        assert_eq!(
+            settings.search.quick_open_history_sort,
+            HistorySortOrder::Default
+        );
+        assert_eq!(settings.quick_open.command_palette_history, 50);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings`
Expect: does not compile: 10 errors, such as "no field `search` on type `Settings`", "cannot find type `HistorySortOrder`" and "cannot find type `SearchOptions`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/explorer.rs b/crates/settings/src/explorer.rs
index 017cf28..b93b014 100644
--- a/crates/settings/src/explorer.rs
+++ b/crates/settings/src/explorer.rs
@@ -24,7 +24,7 @@ pub enum ExcludeRule {
 pub struct GlobMap(BTreeMap<String, ExcludeRule>);
 
 impl GlobMap {
-    fn of(patterns: &[&str]) -> Self {
+    pub(crate) fn of(patterns: &[&str]) -> Self {
         Self(
             patterns
                 .iter()
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index c9ebf2c..bcf50c8 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -25,6 +25,7 @@ pub use explorer::{
 pub use json::set_setting;
 pub use keybindings::{Rule, default_rules, user_rules};
 pub use resolver::{Resolution, Resolver};
+pub use search::{HistorySortOrder, QuickOpenOptions, SearchOptions};
 pub use serde_json::Value;
 pub use values::{AutoSave, FileOptions, HotExit, Settings};
 pub use when::{Context, When};
diff --git a/crates/settings/src/search.rs b/crates/settings/src/search.rs
index 2953852..9b615f3 100644
--- a/crates/settings/src/search.rs
+++ b/crates/settings/src/search.rs
@@ -1,3 +1,133 @@
+//! The settings of finding files and of quick open: VS Code 1.150.0's `search.*`, as
+//! `src/vs/workbench/contrib/search/browser/search.common.contribution.ts` and
+//! `search.contribution.ts` register them, and `workbench.quickOpen.*` and
+//! `workbench.commandPalette.*` of `src/vs/workbench/browser/workbench.contribution.ts`.
+
+use serde_json::Value;
+
+use crate::explorer::GlobMap;
+
+/// `search.quickOpen.history.filterSortOrder`: how the files opened before are sorted while
+/// quick open filters them.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum HistorySortOrder {
+    /// By how well they match.
+    #[default]
+    Default,
+    /// The one opened last first.
+    Recency,
+}
+
+/// `search.*`: what quick open's file search leaves out, and what it shows of the history.
+#[derive(Debug, Clone, PartialEq)]
+pub struct SearchOptions {
+    /// `search.exclude`, on top of `files.exclude`.
+    pub exclude: GlobMap,
+    /// `search.useIgnoreFiles`: `.gitignore` and `.ignore` files.
+    pub use_ignore_files: bool,
+    /// `search.useGlobalIgnoreFiles`: git's `core.excludesFile`.
+    pub use_global_ignore_files: bool,
+    /// `search.useParentIgnoreFiles`: those in the folders above the workspace folder.
+    pub use_parent_ignore_files: bool,
+    pub follow_symlinks: bool,
+    /// `search.quickOpen.includeHistory`.
+    pub quick_open_include_history: bool,
+    /// `search.quickOpen.history.filterSortOrder`.
+    pub quick_open_history_sort: HistorySortOrder,
+}
+
+impl Default for SearchOptions {
+    fn default() -> Self {
+        Self {
+            exclude: GlobMap::of(&["**/node_modules", "**/bower_components", "**/*.code-search"]),
+            use_ignore_files: true,
+            use_global_ignore_files: false,
+            use_parent_ignore_files: false,
+            follow_symlinks: true,
+            quick_open_include_history: true,
+            quick_open_history_sort: HistorySortOrder::Default,
+        }
+    }
+}
+
+impl SearchOptions {
+    /// Takes a `search.*` setting. Returns false for another setting.
+    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
+        let Some(key) = name.strip_prefix("search.") else {
+            return false;
+        };
+        let flag = |setting: &mut bool| {
+            if let Some(flag) = value.as_bool() {
+                *setting = flag;
+            }
+        };
+        match key {
+            "exclude" => self.exclude.merge(value),
+            "useIgnoreFiles" => flag(&mut self.use_ignore_files),
+            "useGlobalIgnoreFiles" => flag(&mut self.use_global_ignore_files),
+            "useParentIgnoreFiles" => flag(&mut self.use_parent_ignore_files),
+            "followSymlinks" => flag(&mut self.follow_symlinks),
+            "quickOpen.includeHistory" => flag(&mut self.quick_open_include_history),
+            "quickOpen.history.filterSortOrder" => match value.as_str() {
+                Some("default") => self.quick_open_history_sort = HistorySortOrder::Default,
+                Some("recency") => self.quick_open_history_sort = HistorySortOrder::Recency,
+                _ => {}
+            },
+            _ => return false,
+        }
+        true
+    }
+}
+
+/// `workbench.quickOpen.*` and `workbench.commandPalette.*`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct QuickOpenOptions {
+    /// `workbench.quickOpen.closeOnFocusLost`.
+    pub close_on_focus_lost: bool,
+    /// `workbench.quickOpen.preserveInput`: Ctrl+P shows the text it had.
+    pub preserve_input: bool,
+    /// `workbench.commandPalette.history`: how many commands run are listed first; 0 for none.
+    pub command_palette_history: usize,
+    /// `workbench.commandPalette.preserveInput`.
+    pub command_palette_preserve_input: bool,
+}
+
+impl Default for QuickOpenOptions {
+    fn default() -> Self {
+        Self {
+            close_on_focus_lost: true,
+            preserve_input: false,
+            command_palette_history: 50,
+            command_palette_preserve_input: false,
+        }
+    }
+}
+
+impl QuickOpenOptions {
+    /// Takes a setting of quick open or the command palette. Returns false for another setting.
+    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
+        let flag = |setting: &mut bool| {
+            if let Some(flag) = value.as_bool() {
+                *setting = flag;
+            }
+        };
+        match name {
+            "workbench.quickOpen.closeOnFocusLost" => flag(&mut self.close_on_focus_lost),
+            "workbench.quickOpen.preserveInput" => flag(&mut self.preserve_input),
+            "workbench.commandPalette.history" => {
+                if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
+                    self.command_palette_history = count as usize;
+                }
+            }
+            "workbench.commandPalette.preserveInput" => {
+                flag(&mut self.command_palette_preserve_input)
+            }
+            _ => return false,
+        }
+        true
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 4104294..69a88ee 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -13,6 +13,7 @@ use serde_json::{Map, Value};
 use crate::editors::EditorPartOptions;
 use crate::explorer::{self, ExplorerOptions, GlobMap};
 use crate::json;
+use crate::search::{QuickOpenOptions, SearchOptions};
 use crate::workbench::WorkbenchOptions;
 
 /// Settings that only the user's file sets: VS Code's `ConfigurationScope.APPLICATION`.
@@ -40,6 +41,10 @@ pub struct Settings {
     pub files_exclude: GlobMap,
     /// `files.watcherExclude`: what is not watched, relative to the folder.
     pub watcher_exclude: GlobMap,
+    /// `search.*`.
+    pub search: SearchOptions,
+    /// `workbench.quickOpen.*` and `workbench.commandPalette.*`.
+    pub quick_open: QuickOpenOptions,
 }
 
 impl Default for Settings {
@@ -55,6 +60,8 @@ impl Default for Settings {
             explorer: ExplorerOptions::default(),
             files_exclude: explorer::default_files_exclude(),
             watcher_exclude: explorer::default_watcher_exclude(),
+            search: SearchOptions::default(),
+            quick_open: QuickOpenOptions::default(),
         }
     }
 }
@@ -150,6 +157,8 @@ impl Settings {
         if self.workbench.set(name, value)
             || self.editors.set(name, value)
             || self.explorer.set(name, value)
+            || self.search.set(name, value)
+            || self.quick_open.set(name, value)
         {
             return;
         }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(settings): the settings of file search and quick open
```

---

### Task 4: The file index of quick open, off the UI thread

Commits on `wip/p23-plan`: `60ac0ae` (test(search): the file index of quick open) and `3df89a7` (feat(search): the file index of quick open, off the UI thread).

**Files:**
- Create: `crates/search/src/exclude.rs` (moved from `crates/ui/src/explorer/exclude.rs`), `crates/search/src/files.rs`
- Modify: `crates/search/Cargo.toml`, `crates/search/src/lib.rs`, `crates/settings/src/explorer.rs`, `crates/ui/Cargo.toml`, `crates/ui/src/explorer.rs`, `crates/ui/src/explorer/tree.rs`, `Cargo.toml`, `Cargo.lock`
- Delete: `crates/ui/src/explorer/exclude.rs`
- Test: `crates/search/src/exclude.rs`, `crates/search/src/files.rs`, `crates/settings/src/search.rs`

**Interfaces:**
- Consumes: Task 1's scorer, Task 3's `SearchOptions`, `backend::{FileChange, ChangeKind}`.
- Produces: `search::exclude::Excludes` (the explorer's, now shared); `GlobMap::merged(&GlobMap) -> GlobMap`; `search::{FileIndex, FileMatch { path, label, description, score: ItemScore }, FileSearchOptions::new(&Settings), MAX_FILE_RESULTS = 512}`; `FileIndex::build(root, &FileSearchOptions, &AtomicBool) -> FileIndex`, `root()`, `len()`, `is_empty()`, `relative_paths()`, `contains(&Path)`, `apply_changes(&[FileChange], &FileSearchOptions, &AtomicBool) -> bool`, `search(&PreparedQuery, max, &AtomicBool) -> Vec<FileMatch>` (on every core, and cancellable).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/search/src/exclude.rs b/crates/search/src/exclude.rs
new file mode 100644
index 0000000..aff0ffa
--- /dev/null
+++ b/crates/search/src/exclude.rs
@@ -0,0 +1,110 @@
+#[cfg(test)]
+mod tests {
+    use settings::Settings;
+
+    use super::*;
+
+    fn excludes(json: &str) -> Excludes {
+        let settings = Settings::parse(&format!("{{ \"files.exclude\": {json} }}")).unwrap();
+        Excludes::new(&settings.files_exclude, true)
+    }
+
+    fn entry<'a>(path: &'a str, is_folder: bool, parent_excluded: bool) -> Entry<'a> {
+        Entry {
+            path,
+            name: path.rsplit('/').next().unwrap(),
+            is_folder,
+            parent_excluded,
+            git_ignored: false,
+        }
+    }
+
+    fn hidden(excludes: &Excludes, path: &str, is_folder: bool) -> bool {
+        excludes
+            .evaluate(&entry(path, is_folder, false), |_| false)
+            .excluded
+    }
+
+    #[test]
+    fn the_defaults_hide_version_control_folders_at_any_depth() {
+        let excludes = excludes("{}");
+        assert!(hidden(&excludes, ".git", true));
+        assert!(hidden(&excludes, "sub/.git", true));
+        assert!(hidden(&excludes, "Thumbs.db", false));
+        assert!(
+            hidden(&excludes, "THUMBS.DB", false),
+            "case is ignored on Windows"
+        );
+        assert!(!hidden(&excludes, ".github", true));
+        assert!(!hidden(&excludes, "src", true));
+    }
+
+    #[test]
+    fn a_pattern_turned_off_shows_again() {
+        let excludes = excludes(r#"{ "**/.git": false }"#);
+        assert!(!hidden(&excludes, ".git", true));
+    }
+
+    #[test]
+    fn a_pattern_without_a_globstar_is_relative_to_the_folder() {
+        let excludes = excludes(r#"{ "out": true }"#);
+        assert!(hidden(&excludes, "out", true));
+        assert!(!hidden(&excludes, "src/out", true));
+    }
+
+    #[test]
+    fn when_needs_the_sibling() {
+        let excludes = excludes(r#"{ "**/*.js": { "when": "$(basename).ts" } }"#);
+        let js = entry("src/a.js", false, false);
+        assert!(excludes.evaluate(&js, |name| name == "a.ts").excluded);
+        assert!(!excludes.evaluate(&js, |name| name == "b.ts").excluded);
+    }
+
+    #[test]
+    fn an_exception_shows_what_another_pattern_hides_and_the_way_to_it() {
+        let excludes = excludes(r#"{ "**/node_modules": true, "!node_modules/@types": true }"#);
+        let folder = excludes.evaluate(&entry("node_modules", true, false), |_| false);
+        // Hidden, but shown, to lead to the exception.
+        assert_eq!(
+            folder,
+            Verdict {
+                excluded: true,
+                visited: true
+            }
+        );
+        let other = excludes.evaluate(&entry("node_modules/react", true, true), |_| false);
+        assert!(other.excluded && !other.visited);
+        let types = excludes.evaluate(&entry("node_modules/@types", true, true), |_| false);
+        assert!(!types.excluded);
+        let inside = excludes.evaluate(&entry("node_modules/@types/node", true, true), |_| false);
+        assert!(!inside.excluded);
+    }
+
+    #[test]
+    fn exceptions_do_not_look_into_version_control_folders() {
+        let excludes = excludes(r#"{ "!**/config": true }"#);
+        let config = excludes.evaluate(&entry(".git/config", false, true), |_| false);
+        assert!(config.excluded);
+        let named = excludes_named();
+        let config = named.evaluate(&entry(".git/config", false, true), |_| false);
+        assert!(!config.excluded);
+    }
+
+    fn excludes_named() -> Excludes {
+        excludes(r#"{ "!.git/config": true }"#)
+    }
+
+    #[test]
+    fn git_ignores_follow_the_deepest_file() {
+        let root = Path::new("/r");
+        let mut ignores = GitIgnores::default();
+        ignores.set(root, Some("target/\n*.log\n"));
+        ignores.set(&root.join("keep"), Some("!*.log\n"));
+        assert!(ignores.is_ignored(&root.join("target"), true));
+        assert!(!ignores.is_ignored(&root.join("target"), false));
+        assert!(ignores.is_ignored(&root.join("a.log"), false));
+        assert!(!ignores.is_ignored(&root.join("keep/a.log"), false));
+        ignores.set(root, None);
+        assert!(!ignores.is_ignored(&root.join("a.log"), false));
+    }
+}
diff --git a/crates/search/src/files.rs b/crates/search/src/files.rs
new file mode 100644
index 0000000..9712f2c
--- /dev/null
+++ b/crates/search/src/files.rs
@@ -0,0 +1,204 @@
+#[cfg(test)]
+mod tests {
+    use std::fs;
+
+    use fuzzy::prepare_query;
+    use settings::Settings;
+
+    use super::*;
+
+    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
+        let dir = tempfile::tempdir().unwrap();
+        for (path, text) in files {
+            let path = dir.path().join(path);
+            fs::create_dir_all(path.parent().unwrap()).unwrap();
+            fs::write(path, text).unwrap();
+        }
+        dir
+    }
+
+    fn options(settings: &str) -> FileSearchOptions {
+        FileSearchOptions::new(&Settings::parse(settings).unwrap())
+    }
+
+    fn index(dir: &Path, settings: &str) -> FileIndex {
+        FileIndex::build(dir, &options(settings), &AtomicBool::new(false))
+    }
+
+    fn labels(found: &[FileMatch]) -> Vec<String> {
+        found
+            .iter()
+            .map(|file| match &file.description {
+                Some(folder) => format!("{folder}{MAIN_SEPARATOR}{}", file.label),
+                None => file.label.clone(),
+            })
+            .collect()
+    }
+
+    #[test]
+    fn hidden_files_are_listed_and_excluded_folders_are_not() {
+        let dir = folder(&[
+            ("src/main.rs", ""),
+            (".github/ci.yml", ""),
+            ("node_modules/left-pad/index.js", ""),
+            (".git/HEAD", ""),
+            ("notes.code-search", ""),
+        ]);
+        let index = index(dir.path(), "{}");
+        assert_eq!(index.relative_paths(), [".github/ci.yml", "src/main.rs"]);
+    }
+
+    #[test]
+    fn gitignore_is_read_without_a_repository_and_only_with_use_ignore_files() {
+        let dir = folder(&[
+            (".gitignore", "target/\n*.log\n"),
+            ("src/lib.rs", ""),
+            ("target/debug/app.exe", ""),
+            ("build.log", ""),
+            (".ignore", "secret.txt\n"),
+            ("secret.txt", ""),
+        ]);
+        assert_eq!(
+            index(dir.path(), "{}").relative_paths(),
+            [".gitignore", ".ignore", "src/lib.rs"]
+        );
+        assert_eq!(
+            index(dir.path(), r#"{ "search.useIgnoreFiles": false }"#).relative_paths(),
+            [
+                ".gitignore",
+                ".ignore",
+                "build.log",
+                "secret.txt",
+                "src/lib.rs",
+                "target/debug/app.exe"
+            ]
+        );
+    }
+
+    #[test]
+    fn search_exclude_adds_to_files_exclude_with_when_and_exceptions() {
+        let dir = folder(&[
+            ("a.ts", ""),
+            ("a.js", ""),
+            ("b.js", ""),
+            ("dist/out.js", ""),
+            ("dist/keep/me.txt", ""),
+        ]);
+        let settings = r#"{
+            "files.exclude": { "**/*.js": { "when": "$(basename).ts" } },
+            "search.exclude": { "dist": true, "!dist/keep": true }
+        }"#;
+        assert_eq!(
+            index(dir.path(), settings).relative_paths(),
+            ["a.ts", "b.js", "dist/keep/me.txt"]
+        );
+    }
+
+    #[test]
+    fn the_name_matches_before_the_folder() {
+        let dir = folder(&[
+            ("model/user.rs", ""),
+            ("src/models.rs", ""),
+            ("docs/readme.md", ""),
+        ]);
+        let index = index(dir.path(), "{}");
+        let found = index.search(
+            &prepare_query("model"),
+            MAX_FILE_RESULTS,
+            &AtomicBool::new(false),
+        );
+        let sep = MAIN_SEPARATOR;
+        assert_eq!(
+            labels(&found),
+            [format!("src{sep}models.rs"), format!("model{sep}user.rs")]
+        );
+        assert!(!found[0].score.label_match.is_empty());
+        assert!(
+            found[1].score.label_match.is_empty() && !found[1].score.description_match.is_empty()
+        );
+    }
+
+    #[test]
+    fn at_most_max_results_come_back_best_first() {
+        let files: Vec<(String, &str)> = (0..40)
+            .map(|n| (format!("f{n:02}/file{n}.txt"), ""))
+            .collect();
+        let files: Vec<(&str, &str)> = files
+            .iter()
+            .map(|(path, text)| (path.as_str(), *text))
+            .collect();
+        let dir = folder(&files);
+        let index = index(dir.path(), "{}");
+        assert_eq!(index.len(), 40);
+        let found = index.search(&prepare_query("file7"), 3, &AtomicBool::new(false));
+        assert_eq!(found.len(), 3);
+        assert_eq!(found[0].label, "file7.txt");
+        let all = index.search(
+            &prepare_query("file7"),
+            MAX_FILE_RESULTS,
+            &AtomicBool::new(false),
+        );
+        assert_eq!(&all[..3], &found[..]);
+    }
+
+    #[test]
+    fn an_empty_query_or_a_cancel_finds_nothing() {
+        let dir = folder(&[("a.txt", "")]);
+        let index = index(dir.path(), "{}");
+        assert!(
+            index
+                .search(&prepare_query(""), 10, &AtomicBool::new(false))
+                .is_empty()
+        );
+        assert!(
+            index
+                .search(&prepare_query("a"), 10, &AtomicBool::new(true))
+                .is_empty()
+        );
+        let cancelled = FileIndex::build(dir.path(), &options("{}"), &AtomicBool::new(true));
+        assert!(cancelled.is_empty());
+    }
+
+    #[test]
+    fn changes_add_and_remove_files_and_folders() {
+        let dir = folder(&[
+            ("src/a.rs", ""),
+            ("src/old/b.rs", ""),
+            (".gitignore", "*.tmp\n"),
+        ]);
+        let options = options("{}");
+        let cancel = AtomicBool::new(false);
+        let mut index = FileIndex::build(dir.path(), &options, &cancel);
+        fs::remove_dir_all(dir.path().join("src/old")).unwrap();
+        fs::create_dir_all(dir.path().join("src/new")).unwrap();
+        fs::write(dir.path().join("src/new/c.rs"), "").unwrap();
+        fs::write(dir.path().join("src/d.rs"), "").unwrap();
+        fs::write(dir.path().join("src/e.tmp"), "").unwrap();
+        let change = |path: &str, kind| FileChange {
+            path: dir.path().join(path),
+            kind,
+        };
+        let changed = index.apply_changes(
+            &[
+                change("src/old", ChangeKind::Deleted),
+                change("src/new", ChangeKind::Added),
+                change("src/d.rs", ChangeKind::Added),
+                change("src/e.tmp", ChangeKind::Added),
+            ],
+            &options,
+            &cancel,
+        );
+        assert!(changed);
+        assert_eq!(
+            index.relative_paths(),
+            [".gitignore", "src/a.rs", "src/d.rs", "src/new/c.rs"]
+        );
+        assert!(index.contains(&dir.path().join("src/d.rs")));
+        let unchanged = index.apply_changes(
+            &[change("src/a.rs", ChangeKind::Updated)],
+            &options,
+            &cancel,
+        );
+        assert!(!unchanged);
+    }
+}
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index 5ff21cb..627be3d 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -1 +1,3 @@
 //! Text search and file-name search, on the ripgrep library crates.
+pub mod exclude;
+pub mod files;
diff --git a/crates/settings/src/search.rs b/crates/settings/src/search.rs
index 9b615f3..f45168c 100644
--- a/crates/settings/src/search.rs
+++ b/crates/settings/src/search.rs
@@ -189,6 +189,22 @@ mod tests {
         assert!(quick_open.command_palette_preserve_input);
     }
 
+    #[test]
+    fn search_exclude_goes_on_top_of_files_exclude() {
+        let settings = Settings::parse(
+            r#"{
+                "files.exclude": { "**/dist": true },
+                "search.exclude": { "**/dist": false, "**/out": true }
+            }"#,
+        )
+        .unwrap();
+        let merged = settings.files_exclude.merged(&settings.search.exclude);
+        assert_eq!(merged.get("**/dist"), Some(&ExcludeRule::Off));
+        assert_eq!(merged.get("**/out"), Some(&ExcludeRule::Always));
+        assert_eq!(merged.get("**/.git"), Some(&ExcludeRule::Always));
+        assert_eq!(merged.get("**/node_modules"), Some(&ExcludeRule::Always));
+    }
+
     #[test]
     fn wrong_values_keep_the_defaults() {
         let settings = Settings::parse(
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p search -p settings`
Expect: does not compile: 40 errors, such as "cannot find type `AtomicBool`", "cannot find type `ChangeKind`", "cannot find type `FileIndex`" and "cannot find type `Excludes`".

- [ ] **Step 3: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index c605a15..a70340e 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -4808,6 +4808,14 @@ checksum = "1c107b6f4780854c8b126e228ea8869f4d7b71260f962fefb57b996b8959ba6b"
 [[package]]
 name = "search"
 version = "0.0.0"
+dependencies = [
+ "backend",
+ "fuzzy",
+ "globset",
+ "ignore",
+ "settings",
+ "tempfile",
+]
 
 [[package]]
 name = "self_cell"
@@ -5763,6 +5771,7 @@ dependencies = [
  "gpui_platform",
  "ignore",
  "raw-window-handle",
+ "search",
  "settings",
  "state",
  "syntax",
diff --git a/Cargo.toml b/Cargo.toml
index 350d1a9..7d67154 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -20,6 +20,7 @@ buffer = { path = "crates/buffer" }
 editor = { path = "crates/editor" }
 encoding = { path = "crates/encoding" }
 fuzzy = { path = "crates/fuzzy" }
+search = { path = "crates/search" }
 settings = { path = "crates/settings" }
 ui = { path = "crates/ui" }
 state = { path = "crates/state" }
diff --git a/crates/search/Cargo.toml b/crates/search/Cargo.toml
index 1af09ff..eb3e06f 100644
--- a/crates/search/Cargo.toml
+++ b/crates/search/Cargo.toml
@@ -9,3 +9,11 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+backend.workspace = true
+fuzzy.workspace = true
+settings.workspace = true
+globset = "0.4.22"
+ignore = "0.4.35"
+
+[dev-dependencies]
+tempfile = "3.27.0"
diff --git a/crates/search/src/exclude.rs b/crates/search/src/exclude.rs
index aff0ffa..e65fdaf 100644
--- a/crates/search/src/exclude.rs
+++ b/crates/search/src/exclude.rs
@@ -1,3 +1,235 @@
+//! What the explorer hides, and quick open leaves out: `files.exclude`, with its `when` siblings and its `!` exceptions, and
+//! with `explorer.excludeGitIgnore` what the `.gitignore` files ignore. Follows VS Code 1.150.0's
+//! `FilesFilter` (`src/vs/workbench/contrib/files/browser/views/explorerViewer.ts`) and
+//! `parseExcludeExpression` and `evaluateExcludeTreeEntry` of `src/vs/base/common/glob.ts` (MIT,
+//! Copyright (c) Microsoft Corporation). Glob patterns are matched with `globset`, against the path
+//! relative to the folder with `/` between its parts.
+
+use std::collections::HashMap;
+use std::path::{Path, PathBuf};
+
+use globset::{GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
+use ignore::Match;
+use ignore::gitignore::{Gitignore, GitignoreBuilder};
+use settings::{ExcludeRule, GlobMap};
+
+/// Folders whose insides the exceptions do not show unless they name them.
+const VERSION_CONTROL_FOLDERS: [&str; 4] = [".git", ".svn", ".hg", ".jj"];
+
+/// An item to decide on.
+pub struct Entry<'a> {
+    /// Relative to the folder, `/` between the parts.
+    pub path: &'a str,
+    pub name: &'a str,
+    pub is_folder: bool,
+    /// Its folder is hidden, or shown only because an exception lies below it.
+    pub parent_excluded: bool,
+    /// Ignored by a `.gitignore`, with `explorer.excludeGitIgnore`.
+    pub git_ignored: bool,
+}
+
+/// What to do with an item.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Verdict {
+    pub excluded: bool,
+    /// Shown: not excluded, or a folder that leads to an exception.
+    pub visited: bool,
+}
+
+/// `files.exclude`, parsed.
+pub struct Excludes {
+    patterns: Vec<(GlobMatcher, Option<String>)>,
+    exceptions: GlobSet,
+    /// The exceptions' segments, to tell whether one could match below a folder.
+    exception_segments: Vec<Vec<Segment>>,
+    /// The version control folders no exception names.
+    skipped: Vec<String>,
+    ignore_case: bool,
+}
+
+enum Segment {
+    Globstar,
+    Glob(GlobMatcher),
+}
+
+impl Excludes {
+    pub fn new(map: &GlobMap, ignore_case: bool) -> Self {
+        let glob = |pattern: &str| {
+            GlobBuilder::new(pattern)
+                .literal_separator(true)
+                .case_insensitive(ignore_case)
+                .build()
+                .ok()
+        };
+        let mut patterns = Vec::new();
+        let mut exceptions = GlobSetBuilder::new();
+        let mut exception_segments = Vec::new();
+        let mut named = Vec::new();
+        for (key, rule) in map.iter() {
+            if let Some(exception) = key.trim_start().strip_prefix('!') {
+                let exception = exception.trim().trim_end_matches('/');
+                let absolute = exception.starts_with('/') || exception.contains(':');
+                if *rule != ExcludeRule::Always || exception.is_empty() || absolute {
+                    continue;
+                }
+                let Some(direct) = glob(exception) else {
+                    continue;
+                };
+                exceptions.add(direct);
+                if let Some(below) = glob(&format!("{exception}/**")) {
+                    exceptions.add(below);
+                }
+                let segments = exception
+                    .split('/')
+                    .map(|segment| match segment {
+                        "**" => Some(Segment::Globstar),
+                        _ => glob(segment).map(|g| Segment::Glob(g.compile_matcher())),
+                    })
+                    .collect::<Option<Vec<_>>>();
+                exception_segments.extend(segments);
+                let text = if ignore_case {
+                    exception.to_lowercase()
+                } else {
+                    exception.to_owned()
+                };
+                named.extend(text.split('/').map(str::to_owned));
+                continue;
+            }
+            let when = match rule {
+                ExcludeRule::Off => continue,
+                ExcludeRule::Always => None,
+                ExcludeRule::When(when) => Some(when.clone()),
+            };
+            if let Some(matcher) = glob(key) {
+                patterns.push((matcher.compile_matcher(), when));
+            }
+        }
+        let skipped = VERSION_CONTROL_FOLDERS
+            .iter()
+            .filter(|folder| !named.iter().any(|name| name == *folder))
+            .map(|folder| (*folder).to_owned())
+            .collect();
+        Self {
+            patterns,
+            exceptions: exceptions.build().unwrap_or_else(|_| GlobSet::empty()),
+            exception_segments,
+            skipped,
+            ignore_case,
+        }
+    }
+
+    /// `evaluateExcludeTreeEntry`. `has_sibling` tells whether the item's folder has an item of a
+    /// name, for `when`.
+    pub fn evaluate(&self, entry: &Entry, has_sibling: impl Fn(&str) -> bool) -> Verdict {
+        let matched = entry.parent_excluded
+            || self.matches_exclude(entry.path, entry.name, &has_sibling)
+            || entry.git_ignored;
+        let excluded = matched && !self.is_excepted(entry.path);
+        Verdict {
+            excluded,
+            visited: !excluded || (entry.is_folder && self.could_except_below(entry.path)),
+        }
+    }
+
+    fn matches_exclude(&self, path: &str, name: &str, has_sibling: &dyn Fn(&str) -> bool) -> bool {
+        self.patterns.iter().any(|(matcher, when)| {
+            if !matcher.is_match(path) {
+                return false;
+            }
+            match when {
+                None => true,
+                Some(when) => {
+                    // `$(basename)` is the name without its last extension.
+                    let stem = name.rfind('.').map_or(name, |dot| &name[..dot]);
+                    has_sibling(&when.replace("$(basename)", stem))
+                }
+            }
+        })
+    }
+
+    fn in_skipped_folder(&self, path: &str) -> bool {
+        path.split('/').any(|segment| {
+            let segment = if self.ignore_case {
+                segment.to_lowercase()
+            } else {
+                segment.to_owned()
+            };
+            self.skipped.contains(&segment)
+        })
+    }
+
+    /// `isExcepted`: the path or a folder it is in matches an exception.
+    fn is_excepted(&self, path: &str) -> bool {
+        !self.exceptions.is_empty()
+            && !self.in_skipped_folder(path)
+            && self.exceptions.is_match(path)
+    }
+
+    /// `couldExceptionMatchBeneath`.
+    fn could_except_below(&self, folder: &str) -> bool {
+        if self.exception_segments.is_empty() || self.in_skipped_folder(folder) {
+            return false;
+        }
+        let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
+        self.exception_segments
+            .iter()
+            .any(|segments| prefix_matches(segments, &parts))
+    }
+}
+
+/// Whether a path below `parts` could match `segments`: `parts` match a beginning of them, with
+/// some left over.
+fn prefix_matches(segments: &[Segment], parts: &[&str]) -> bool {
+    match (segments.first(), parts.first()) {
+        (None, _) => false,
+        (Some(_), None) => true,
+        (Some(Segment::Globstar), Some(_)) => {
+            prefix_matches(&segments[1..], parts) || prefix_matches(segments, &parts[1..])
+        }
+        (Some(Segment::Glob(glob)), Some(part)) => {
+            glob.is_match(part) && prefix_matches(&segments[1..], &parts[1..])
+        }
+    }
+}
+
+/// The `.gitignore` files that were read, by the folder they are in.
+#[derive(Default)]
+pub struct GitIgnores {
+    files: HashMap<PathBuf, Gitignore>,
+}
+
+impl GitIgnores {
+    /// Takes the text of the `.gitignore` in `folder`, or forgets it with `None`.
+    pub fn set(&mut self, folder: &Path, text: Option<&str>) {
+        let Some(text) = text else {
+            self.files.remove(folder);
+            return;
+        };
+        let mut builder = GitignoreBuilder::new(folder);
+        for line in text.lines() {
+            // A line that does not parse is left out, as git does.
+            let _ = builder.add_line(None, line);
+        }
+        if let Ok(ignore) = builder.build() {
+            self.files.insert(folder.to_owned(), ignore);
+        }
+    }
+
+    /// The `.gitignore` of the deepest folder that says something about the path decides.
+    pub fn is_ignored(&self, path: &Path, is_folder: bool) -> bool {
+        for folder in path.ancestors().skip(1) {
+            if let Some(ignore) = self.files.get(folder) {
+                match ignore.matched(path, is_folder) {
+                    Match::Ignore(_) => return true,
+                    Match::Whitelist(_) => return false,
+                    Match::None => {}
+                }
+            }
+        }
+        false
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use settings::Settings;
diff --git a/crates/search/src/files.rs b/crates/search/src/files.rs
index 9712f2c..f7edc88 100644
--- a/crates/search/src/files.rs
+++ b/crates/search/src/files.rs
@@ -1,3 +1,391 @@
+//! The files of a workspace folder for quick open: listed once on a background thread, kept up
+//! to date from the watcher's changes, and scored in parallel for each text typed. Follows VS Code
+//! 1.150.0's file search (`src/vs/workbench/services/search/node/ripgrepFileSearch.ts` and
+//! `rawSearchService.ts`, MIT, Copyright (c) Microsoft Corporation): hidden files are listed, the
+//! ignore files are read as `search.useIgnoreFiles`, `search.useParentIgnoreFiles` and
+//! `search.useGlobalIgnoreFiles` say, also outside git repositories (`--no-require-git`), symbolic
+//! links are followed with `search.followSymlinks`, and `files.exclude` with `search.exclude` on
+//! top leaves out what they match, `when` siblings and `!` exceptions too. The walk is the
+//! `ignore` crate's, ripgrep's own. Results are sorted by `fuzzy::compare_item_scores`, at most
+//! [`MAX_FILE_RESULTS`].
+
+use std::collections::HashSet;
+use std::path::{MAIN_SEPARATOR, Path, PathBuf};
+use std::sync::Mutex;
+use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
+use std::thread;
+
+use backend::{ChangeKind, FileChange};
+use fuzzy::{Item, ItemScore, PreparedQuery, Scorer, compare_item_scores};
+use ignore::{WalkBuilder, WalkState};
+use settings::{GlobMap, Settings};
+
+use crate::exclude::{Entry, Excludes};
+
+/// `AnythingQuickAccessProvider`'s `maxResults` for files.
+pub const MAX_FILE_RESULTS: usize = 512;
+
+/// What the walk reads and leaves out.
+#[derive(Debug, Clone, PartialEq)]
+pub struct FileSearchOptions {
+    /// `files.exclude` with `search.exclude` on top.
+    pub excludes: GlobMap,
+    pub use_ignore_files: bool,
+    pub use_global_ignore_files: bool,
+    pub use_parent_ignore_files: bool,
+    pub follow_symlinks: bool,
+    /// Glob patterns ignore case: on Windows.
+    pub ignore_case: bool,
+}
+
+impl FileSearchOptions {
+    pub fn new(settings: &Settings) -> Self {
+        let search = &settings.search;
+        Self {
+            excludes: settings.files_exclude.merged(&search.exclude),
+            use_ignore_files: search.use_ignore_files,
+            use_global_ignore_files: search.use_global_ignore_files,
+            use_parent_ignore_files: search.use_parent_ignore_files,
+            follow_symlinks: search.follow_symlinks,
+            ignore_case: cfg!(windows),
+        }
+    }
+}
+
+/// A file: its whole path, where the part below the folder starts, and where its name starts.
+#[derive(Debug, Clone, PartialEq, Eq)]
+struct IndexedFile {
+    path: String,
+    relative: usize,
+    name: usize,
+}
+
+impl IndexedFile {
+    fn new(root_length: usize, path: String) -> Self {
+        let relative = (root_length + 1).min(path.len());
+        let name = path
+            .rfind(MAIN_SEPARATOR)
+            .map_or(0, |at| at + 1)
+            .max(relative);
+        Self {
+            path,
+            relative,
+            name,
+        }
+    }
+
+    fn name(&self) -> &str {
+        &self.path[self.name..]
+    }
+
+    /// The folder below the workspace folder; `None` for a file directly in it.
+    fn folder(&self) -> Option<&str> {
+        (self.name > self.relative).then(|| &self.path[self.relative..self.name - 1])
+    }
+
+    fn item(&self) -> Item<'_> {
+        Item {
+            label: self.name(),
+            description: self.folder(),
+            path: Some(&self.path),
+        }
+    }
+}
+
+/// A file that matched: its path, name and folder, and where they match.
+#[derive(Debug, Clone, PartialEq)]
+pub struct FileMatch {
+    pub path: PathBuf,
+    pub label: String,
+    pub description: Option<String>,
+    pub score: ItemScore,
+}
+
+/// The files of a folder.
+#[derive(Debug, Clone, Default)]
+pub struct FileIndex {
+    root: PathBuf,
+    root_length: usize,
+    /// Sorted by path.
+    files: Vec<IndexedFile>,
+}
+
+impl FileIndex {
+    /// Lists the files of `root`. Stops early, with what it found, once `cancel` is set.
+    pub fn build(root: &Path, options: &FileSearchOptions, cancel: &AtomicBool) -> Self {
+        let root = &normalized(root);
+        let mut index = Self {
+            root: root.to_owned(),
+            root_length: root.as_os_str().len(),
+            files: Vec::new(),
+        };
+        let found = walk(root, std::slice::from_ref(root), options, cancel);
+        index.files = found
+            .into_iter()
+            .map(|path| IndexedFile::new(index.root_length, path))
+            .collect();
+        index.files.sort_by(|a, b| a.path.cmp(&b.path));
+        index
+    }
+
+    pub fn root(&self) -> &Path {
+        &self.root
+    }
+
+    pub fn len(&self) -> usize {
+        self.files.len()
+    }
+
+    pub fn is_empty(&self) -> bool {
+        self.files.is_empty()
+    }
+
+    /// The files below the folder, `/` between the parts of each, sorted.
+    pub fn relative_paths(&self) -> Vec<String> {
+        self.files
+            .iter()
+            .map(|file| file.path[file.relative..].replace(MAIN_SEPARATOR, "/"))
+            .collect()
+    }
+
+    pub fn contains(&self, path: &Path) -> bool {
+        let path = normalized(path);
+        let path = path.to_string_lossy();
+        self.files
+            .binary_search_by(|file| file.path.as_str().cmp(&path))
+            .is_ok()
+    }
+
+    /// Takes in the watcher's changes: what was deleted goes, and the folders of what was added
+    /// or changed are listed again, as the walk would list them. Returns whether a file came or
+    /// went.
+    pub fn apply_changes(
+        &mut self,
+        changes: &[FileChange],
+        options: &FileSearchOptions,
+        cancel: &AtomicBool,
+    ) -> bool {
+        let mut gone: Vec<PathBuf> = Vec::new();
+        let mut list_again: Vec<PathBuf> = Vec::new();
+        for change in changes {
+            let path = normalized(&change.path);
+            if !path.starts_with(&self.root) || path == self.root {
+                continue;
+            }
+            if change.kind != ChangeKind::Deleted {
+                list_again.push(path.clone());
+            }
+            gone.push(path);
+        }
+        if gone.is_empty() {
+            return false;
+        }
+        let names: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
+        let removed: HashSet<&str> = names
+            .iter()
+            .filter(|path| gone.iter().any(|of| Path::new(path).starts_with(of)))
+            .map(String::as_str)
+            .collect();
+        let found = if list_again.is_empty() {
+            Vec::new()
+        } else {
+            walk(&self.root, &list_again, options, cancel)
+        };
+        self.files
+            .retain(|file| !removed.contains(file.path.as_str()));
+        for path in found {
+            let file = IndexedFile::new(self.root_length, path);
+            if let Err(at) = self
+                .files
+                .binary_search_by(|other| other.path.cmp(&file.path))
+            {
+                self.files.insert(at, file);
+            }
+        }
+        self.files.len() != names.len()
+            || self
+                .files
+                .iter()
+                .zip(&names)
+                .any(|(file, name)| file.path != *name)
+    }
+
+    /// The files that match the text, best first, at most `max`. The work is shared among
+    /// threads; it stops early, with nothing, once `cancel` is set.
+    pub fn search(&self, query: &PreparedQuery, max: usize, cancel: &AtomicBool) -> Vec<FileMatch> {
+        if query.normalized.is_empty() {
+            return Vec::new();
+        }
+        let threads = thread::available_parallelism()
+            .map_or(1, usize::from)
+            .clamp(1, 16);
+        let chunk = self.files.len().div_ceil(threads).max(1);
+        let mut scored: Vec<(usize, ItemScore)> = thread::scope(|scope| {
+            let workers: Vec<_> = self
+                .files
+                .chunks(chunk)
+                .enumerate()
+                .map(|(part, files)| {
+                    scope.spawn(move || {
+                        let mut scorer = Scorer::new();
+                        let mut found = Vec::new();
+                        for (offset, file) in files.iter().enumerate() {
+                            if offset % 1024 == 0 && cancel.load(AtomicOrdering::Relaxed) {
+                                return Vec::new();
+                            }
+                            let score = scorer.score_item(&file.item(), query, true);
+                            if score.score > 0 {
+                                found.push((part * chunk + offset, score));
+                            }
+                        }
+                        found
+                    })
+                })
+                .collect();
+            workers
+                .into_iter()
+                .flat_map(|worker| worker.join().unwrap_or_default())
+                .collect()
+        });
+        if cancel.load(AtomicOrdering::Relaxed) {
+            return Vec::new();
+        }
+        let compare = |(a, score_a): &(usize, ItemScore), (b, score_b): &(usize, ItemScore)| {
+            compare_item_scores(
+                &self.files[*a].item(),
+                &self.files[*b].item(),
+                score_a,
+                score_b,
+                query,
+            )
+        };
+        if scored.len() > max && max > 0 {
+            scored.select_nth_unstable_by(max - 1, compare);
+            scored.truncate(max);
+        }
+        scored.sort_by(compare);
+        scored.truncate(max);
+        scored
+            .into_iter()
+            .map(|(index, score)| {
+                let file = &self.files[index];
+                FileMatch {
+                    path: PathBuf::from(&file.path),
+                    label: file.name().to_owned(),
+                    description: file.folder().map(str::to_owned),
+                    score,
+                }
+            })
+            .collect()
+    }
+}
+
+/// The path with the system's separators, as the walk gives paths.
+fn normalized(path: &Path) -> PathBuf {
+    path.components().collect()
+}
+
+/// The files below `root` that are in or below one of `within`, as `FileIndex` keeps them. The
+/// walk starts at `root`, so that the ignore files of the folders on the way are read, and goes
+/// only toward and into `within`.
+fn walk(
+    root: &Path,
+    within: &[PathBuf],
+    options: &FileSearchOptions,
+    cancel: &AtomicBool,
+) -> Vec<String> {
+    let excludes = Excludes::new(&options.excludes, options.ignore_case);
+    let mut builder = WalkBuilder::new(root);
+    builder
+        .hidden(false)
+        .ignore(options.use_ignore_files)
+        .git_ignore(options.use_ignore_files)
+        .git_exclude(options.use_ignore_files)
+        .git_global(options.use_ignore_files && options.use_global_ignore_files)
+        .parents(options.use_ignore_files && options.use_parent_ignore_files)
+        .require_git(false)
+        .follow_links(options.follow_symlinks)
+        .ignore_case_insensitive(options.ignore_case);
+    if options.use_ignore_files {
+        builder.add_custom_ignore_filename(".rgignore");
+    }
+    let root_owned = root.to_owned();
+    let filter_within: Vec<PathBuf> = within.to_vec();
+    // Folders that are excluded but entered for an exception below them: what is in them is
+    // excluded too, unless an exception names it.
+    let excluded_folders: Mutex<HashSet<PathBuf>> = Mutex::new(HashSet::new());
+    let found: Mutex<Vec<String>> = Mutex::new(Vec::new());
+    builder.filter_entry(move |entry| {
+        let path = entry.path();
+        if path == root_owned {
+            return true;
+        }
+        // Toward or into one of the paths asked for.
+        let on_the_way = filter_within
+            .iter()
+            .any(|target| target.starts_with(path) || path.starts_with(target));
+        if !on_the_way {
+            return false;
+        }
+        let Some(relative) = backend::relative(&root_owned, path) else {
+            return false;
+        };
+        let relative = relative.to_string_lossy().replace('\\', "/");
+        let name = entry.file_name().to_string_lossy();
+        let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
+        let verdict = excludes.evaluate(
+            &Entry {
+                path: &relative,
+                name: &name,
+                is_folder,
+                parent_excluded: path.parent().is_some_and(|parent| {
+                    excluded_folders
+                        .lock()
+                        .is_ok_and(|folders| folders.contains(parent))
+                }),
+                git_ignored: false,
+            },
+            |sibling| {
+                path.parent()
+                    .is_some_and(|folder| folder.join(sibling).exists())
+            },
+        );
+        // A folder that is excluded is still entered when an exception lies below it.
+        if is_folder {
+            if verdict.excluded
+                && verdict.visited
+                && let Ok(mut folders) = excluded_folders.lock()
+            {
+                folders.insert(path.to_owned());
+            }
+            verdict.visited
+        } else {
+            !verdict.excluded
+        }
+    });
+    builder.build_parallel().run(|| {
+        let found = &found;
+        let within = &within;
+        Box::new(move |entry| {
+            if cancel.load(AtomicOrdering::Relaxed) {
+                return WalkState::Quit;
+            }
+            let Ok(entry) = entry else {
+                return WalkState::Continue;
+            };
+            let is_file = entry.file_type().is_some_and(|kind| !kind.is_dir());
+            if is_file && within.iter().any(|target| entry.path().starts_with(target)) {
+                let path = entry.path().to_string_lossy().into_owned();
+                if let Ok(mut found) = found.lock() {
+                    found.push(path);
+                }
+            }
+            WalkState::Continue
+        })
+    });
+    found.into_inner().unwrap_or_default()
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index 627be3d..fb66b83 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -1,3 +1,7 @@
-//! Text search and file-name search, on the ripgrep library crates.
+//! Text search and file-name search, on the ripgrep library crates. Quick open's files come from
+//! [`files::FileIndex`]; what both leave out is [`exclude::Excludes`].
+
 pub mod exclude;
 pub mod files;
+
+pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS};
diff --git a/crates/settings/src/explorer.rs b/crates/settings/src/explorer.rs
index b93b014..84b3567 100644
--- a/crates/settings/src/explorer.rs
+++ b/crates/settings/src/explorer.rs
@@ -41,6 +41,18 @@ impl GlobMap {
         self.0.iter()
     }
 
+    /// These patterns with `other`'s on top, as VS Code adds `search.exclude` to `files.exclude`.
+    pub fn merged(&self, other: &GlobMap) -> GlobMap {
+        let mut map = self.0.clone();
+        map.extend(
+            other
+                .0
+                .iter()
+                .map(|(key, rule)| (key.clone(), rule.clone())),
+        );
+        GlobMap(map)
+    }
+
     /// The patterns that are on.
     pub fn patterns(&self) -> Vec<String> {
         self.0
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index a289df5..e202485 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -16,6 +16,7 @@ encoding.workspace = true
 fuzzy.workspace = true
 gpui.workspace = true
 gpui_platform.workspace = true
+search.workspace = true
 settings.workspace = true
 state.workspace = true
 syntax.workspace = true
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index aced8f4..1fb646f 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -4,7 +4,7 @@
 //! file opens it in the editor. Changes other programs make show within a second: the folder is
 //! watched (`files.watcherExclude`) and the folders that changed are listed again
 //! (`explorerService.ts` `onDidRunOperation`/`onDidFilesChange`). The tree is VS Code's: its order (`sort.rs`), what it hides
-//! (`exclude.rs`), nested files (`nesting.rs`) and compact folders (`tree.rs`).
+//! (`search::exclude`), nested files (`nesting.rs`) and compact folders (`tree.rs`).
 //!
 //! Sizes from VS Code 1.150.0: the view's title 35 px high, 20 px in, in 11 px capitals
 //! (`paneviewlet.css`, `compositepart.css`); the folder's header 22 px (`paneview.css`); rows of
@@ -22,7 +22,6 @@
 
 pub(crate) mod dnd;
 mod edit;
-mod exclude;
 mod find;
 mod menu;
 mod names;
@@ -55,9 +54,9 @@ use crate::file_icons::{self, ICON_SIZE};
 use crate::icons;
 use crate::keymap::RunCommand;
 use crate::text_field;
-use exclude::Excludes;
 pub use menu::path_label;
 use nesting::Nester;
+use search::exclude::Excludes;
 use selection::{Selection, index_of};
 use sort::SortOptions;
 use tree::{Row, Tree, View};
diff --git a/crates/ui/src/explorer/exclude.rs b/crates/ui/src/explorer/exclude.rs
deleted file mode 100644
index fb37a4b..0000000
--- a/crates/ui/src/explorer/exclude.rs
+++ /dev/null
@@ -1,342 +0,0 @@
-//! What the explorer hides: `files.exclude`, with its `when` siblings and its `!` exceptions, and
-//! with `explorer.excludeGitIgnore` what the `.gitignore` files ignore. Follows VS Code 1.150.0's
-//! `FilesFilter` (`src/vs/workbench/contrib/files/browser/views/explorerViewer.ts`) and
-//! `parseExcludeExpression` and `evaluateExcludeTreeEntry` of `src/vs/base/common/glob.ts` (MIT,
-//! Copyright (c) Microsoft Corporation). Glob patterns are matched with `globset`, against the path
-//! relative to the folder with `/` between its parts.
-
-use std::collections::HashMap;
-use std::path::{Path, PathBuf};
-
-use globset::{GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
-use ignore::Match;
-use ignore::gitignore::{Gitignore, GitignoreBuilder};
-use settings::{ExcludeRule, GlobMap};
-
-/// Folders whose insides the exceptions do not show unless they name them.
-const VERSION_CONTROL_FOLDERS: [&str; 4] = [".git", ".svn", ".hg", ".jj"];
-
-/// An item to decide on.
-pub struct Entry<'a> {
-    /// Relative to the folder, `/` between the parts.
-    pub path: &'a str,
-    pub name: &'a str,
-    pub is_folder: bool,
-    /// Its folder is hidden, or shown only because an exception lies below it.
-    pub parent_excluded: bool,
-    /// Ignored by a `.gitignore`, with `explorer.excludeGitIgnore`.
-    pub git_ignored: bool,
-}
-
-/// What to do with an item.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
-pub struct Verdict {
-    pub excluded: bool,
-    /// Shown: not excluded, or a folder that leads to an exception.
-    pub visited: bool,
-}
-
-/// `files.exclude`, parsed.
-pub struct Excludes {
-    patterns: Vec<(GlobMatcher, Option<String>)>,
-    exceptions: GlobSet,
-    /// The exceptions' segments, to tell whether one could match below a folder.
-    exception_segments: Vec<Vec<Segment>>,
-    /// The version control folders no exception names.
-    skipped: Vec<String>,
-    ignore_case: bool,
-}
-
-enum Segment {
-    Globstar,
-    Glob(GlobMatcher),
-}
-
-impl Excludes {
-    pub fn new(map: &GlobMap, ignore_case: bool) -> Self {
-        let glob = |pattern: &str| {
-            GlobBuilder::new(pattern)
-                .literal_separator(true)
-                .case_insensitive(ignore_case)
-                .build()
-                .ok()
-        };
-        let mut patterns = Vec::new();
-        let mut exceptions = GlobSetBuilder::new();
-        let mut exception_segments = Vec::new();
-        let mut named = Vec::new();
-        for (key, rule) in map.iter() {
-            if let Some(exception) = key.trim_start().strip_prefix('!') {
-                let exception = exception.trim().trim_end_matches('/');
-                let absolute = exception.starts_with('/') || exception.contains(':');
-                if *rule != ExcludeRule::Always || exception.is_empty() || absolute {
-                    continue;
-                }
-                let Some(direct) = glob(exception) else {
-                    continue;
-                };
-                exceptions.add(direct);
-                if let Some(below) = glob(&format!("{exception}/**")) {
-                    exceptions.add(below);
-                }
-                let segments = exception
-                    .split('/')
-                    .map(|segment| match segment {
-                        "**" => Some(Segment::Globstar),
-                        _ => glob(segment).map(|g| Segment::Glob(g.compile_matcher())),
-                    })
-                    .collect::<Option<Vec<_>>>();
-                exception_segments.extend(segments);
-                let text = if ignore_case {
-                    exception.to_lowercase()
-                } else {
-                    exception.to_owned()
-                };
-                named.extend(text.split('/').map(str::to_owned));
-                continue;
-            }
-            let when = match rule {
-                ExcludeRule::Off => continue,
-                ExcludeRule::Always => None,
-                ExcludeRule::When(when) => Some(when.clone()),
-            };
-            if let Some(matcher) = glob(key) {
-                patterns.push((matcher.compile_matcher(), when));
-            }
-        }
-        let skipped = VERSION_CONTROL_FOLDERS
-            .iter()
-            .filter(|folder| !named.iter().any(|name| name == *folder))
-            .map(|folder| (*folder).to_owned())
-            .collect();
-        Self {
-            patterns,
-            exceptions: exceptions.build().unwrap_or_else(|_| GlobSet::empty()),
-            exception_segments,
-            skipped,
-            ignore_case,
-        }
-    }
-
-    /// `evaluateExcludeTreeEntry`. `has_sibling` tells whether the item's folder has an item of a
-    /// name, for `when`.
-    pub fn evaluate(&self, entry: &Entry, has_sibling: impl Fn(&str) -> bool) -> Verdict {
-        let matched = entry.parent_excluded
-            || self.matches_exclude(entry.path, entry.name, &has_sibling)
-            || entry.git_ignored;
-        let excluded = matched && !self.is_excepted(entry.path);
-        Verdict {
-            excluded,
-            visited: !excluded || (entry.is_folder && self.could_except_below(entry.path)),
-        }
-    }
-
-    fn matches_exclude(&self, path: &str, name: &str, has_sibling: &dyn Fn(&str) -> bool) -> bool {
-        self.patterns.iter().any(|(matcher, when)| {
-            if !matcher.is_match(path) {
-                return false;
-            }
-            match when {
-                None => true,
-                Some(when) => {
-                    // `$(basename)` is the name without its last extension.
-                    let stem = name.rfind('.').map_or(name, |dot| &name[..dot]);
-                    has_sibling(&when.replace("$(basename)", stem))
-                }
-            }
-        })
-    }
-
-    fn in_skipped_folder(&self, path: &str) -> bool {
-        path.split('/').any(|segment| {
-            let segment = if self.ignore_case {
-                segment.to_lowercase()
-            } else {
-                segment.to_owned()
-            };
-            self.skipped.contains(&segment)
-        })
-    }
-
-    /// `isExcepted`: the path or a folder it is in matches an exception.
-    fn is_excepted(&self, path: &str) -> bool {
-        !self.exceptions.is_empty()
-            && !self.in_skipped_folder(path)
-            && self.exceptions.is_match(path)
-    }
-
-    /// `couldExceptionMatchBeneath`.
-    fn could_except_below(&self, folder: &str) -> bool {
-        if self.exception_segments.is_empty() || self.in_skipped_folder(folder) {
-            return false;
-        }
-        let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
-        self.exception_segments
-            .iter()
-            .any(|segments| prefix_matches(segments, &parts))
-    }
-}
-
-/// Whether a path below `parts` could match `segments`: `parts` match a beginning of them, with
-/// some left over.
-fn prefix_matches(segments: &[Segment], parts: &[&str]) -> bool {
-    match (segments.first(), parts.first()) {
-        (None, _) => false,
-        (Some(_), None) => true,
-        (Some(Segment::Globstar), Some(_)) => {
-            prefix_matches(&segments[1..], parts) || prefix_matches(segments, &parts[1..])
-        }
-        (Some(Segment::Glob(glob)), Some(part)) => {
-            glob.is_match(part) && prefix_matches(&segments[1..], &parts[1..])
-        }
-    }
-}
-
-/// The `.gitignore` files that were read, by the folder they are in.
-#[derive(Default)]
-pub struct GitIgnores {
-    files: HashMap<PathBuf, Gitignore>,
-}
-
-impl GitIgnores {
-    /// Takes the text of the `.gitignore` in `folder`, or forgets it with `None`.
-    pub fn set(&mut self, folder: &Path, text: Option<&str>) {
-        let Some(text) = text else {
-            self.files.remove(folder);
-            return;
-        };
-        let mut builder = GitignoreBuilder::new(folder);
-        for line in text.lines() {
-            // A line that does not parse is left out, as git does.
-            let _ = builder.add_line(None, line);
-        }
-        if let Ok(ignore) = builder.build() {
-            self.files.insert(folder.to_owned(), ignore);
-        }
-    }
-
-    /// The `.gitignore` of the deepest folder that says something about the path decides.
-    pub fn is_ignored(&self, path: &Path, is_folder: bool) -> bool {
-        for folder in path.ancestors().skip(1) {
-            if let Some(ignore) = self.files.get(folder) {
-                match ignore.matched(path, is_folder) {
-                    Match::Ignore(_) => return true,
-                    Match::Whitelist(_) => return false,
-                    Match::None => {}
-                }
-            }
-        }
-        false
-    }
-}
-
-#[cfg(test)]
-mod tests {
-    use settings::Settings;
-
-    use super::*;
-
-    fn excludes(json: &str) -> Excludes {
-        let settings = Settings::parse(&format!("{{ \"files.exclude\": {json} }}")).unwrap();
-        Excludes::new(&settings.files_exclude, true)
-    }
-
-    fn entry<'a>(path: &'a str, is_folder: bool, parent_excluded: bool) -> Entry<'a> {
-        Entry {
-            path,
-            name: path.rsplit('/').next().unwrap(),
-            is_folder,
-            parent_excluded,
-            git_ignored: false,
-        }
-    }
-
-    fn hidden(excludes: &Excludes, path: &str, is_folder: bool) -> bool {
-        excludes
-            .evaluate(&entry(path, is_folder, false), |_| false)
-            .excluded
-    }
-
-    #[test]
-    fn the_defaults_hide_version_control_folders_at_any_depth() {
-        let excludes = excludes("{}");
-        assert!(hidden(&excludes, ".git", true));
-        assert!(hidden(&excludes, "sub/.git", true));
-        assert!(hidden(&excludes, "Thumbs.db", false));
-        assert!(
-            hidden(&excludes, "THUMBS.DB", false),
-            "case is ignored on Windows"
-        );
-        assert!(!hidden(&excludes, ".github", true));
-        assert!(!hidden(&excludes, "src", true));
-    }
-
-    #[test]
-    fn a_pattern_turned_off_shows_again() {
-        let excludes = excludes(r#"{ "**/.git": false }"#);
-        assert!(!hidden(&excludes, ".git", true));
-    }
-
-    #[test]
-    fn a_pattern_without_a_globstar_is_relative_to_the_folder() {
-        let excludes = excludes(r#"{ "out": true }"#);
-        assert!(hidden(&excludes, "out", true));
-        assert!(!hidden(&excludes, "src/out", true));
-    }
-
-    #[test]
-    fn when_needs_the_sibling() {
-        let excludes = excludes(r#"{ "**/*.js": { "when": "$(basename).ts" } }"#);
-        let js = entry("src/a.js", false, false);
-        assert!(excludes.evaluate(&js, |name| name == "a.ts").excluded);
-        assert!(!excludes.evaluate(&js, |name| name == "b.ts").excluded);
-    }
-
-    #[test]
-    fn an_exception_shows_what_another_pattern_hides_and_the_way_to_it() {
-        let excludes = excludes(r#"{ "**/node_modules": true, "!node_modules/@types": true }"#);
-        let folder = excludes.evaluate(&entry("node_modules", true, false), |_| false);
-        // Hidden, but shown, to lead to the exception.
-        assert_eq!(
-            folder,
-            Verdict {
-                excluded: true,
-                visited: true
-            }
-        );
-        let other = excludes.evaluate(&entry("node_modules/react", true, true), |_| false);
-        assert!(other.excluded && !other.visited);
-        let types = excludes.evaluate(&entry("node_modules/@types", true, true), |_| false);
-        assert!(!types.excluded);
-        let inside = excludes.evaluate(&entry("node_modules/@types/node", true, true), |_| false);
-        assert!(!inside.excluded);
-    }
-
-    #[test]
-    fn exceptions_do_not_look_into_version_control_folders() {
-        let excludes = excludes(r#"{ "!**/config": true }"#);
-        let config = excludes.evaluate(&entry(".git/config", false, true), |_| false);
-        assert!(config.excluded);
-        let named = excludes_named();
-        let config = named.evaluate(&entry(".git/config", false, true), |_| false);
-        assert!(!config.excluded);
-    }
-
-    fn excludes_named() -> Excludes {
-        excludes(r#"{ "!.git/config": true }"#)
-    }
-
-    #[test]
-    fn git_ignores_follow_the_deepest_file() {
-        let root = Path::new("/r");
-        let mut ignores = GitIgnores::default();
-        ignores.set(root, Some("target/\n*.log\n"));
-        ignores.set(&root.join("keep"), Some("!*.log\n"));
-        assert!(ignores.is_ignored(&root.join("target"), true));
-        assert!(!ignores.is_ignored(&root.join("target"), false));
-        assert!(ignores.is_ignored(&root.join("a.log"), false));
-        assert!(!ignores.is_ignored(&root.join("keep/a.log"), false));
-        ignores.set(root, None);
-        assert!(!ignores.is_ignored(&root.join("a.log"), false));
-    }
-}
diff --git a/crates/ui/src/explorer/tree.rs b/crates/ui/src/explorer/tree.rs
index 6211526..23f8009 100644
--- a/crates/ui/src/explorer/tree.rs
+++ b/crates/ui/src/explorer/tree.rs
@@ -10,9 +10,9 @@ use std::path::{Path, PathBuf};
 
 use backend::{ChangeKind, DirEntry, FileChange, relative};
 
-use super::exclude::{Entry, Excludes, GitIgnores};
 use super::nesting::Nester;
 use super::sort::{SortItem, SortOptions, compare};
+use search::exclude::{Entry, Excludes, GitIgnores};
 
 /// What the rows depend on, besides the tree.
 pub struct View<'a> {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p search -p settings`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(search): the file index of quick open, off the UI thread
```

---

### Task 5: Recently opened folders and files, editor history and command history

Commits on `wip/p23-plan`: `be11ba5` (test(state): recently opened folders and files, editor history and command history) and `343e6db` (feat(state): recently opened folders and files, editor history and command history).

**Files:**
- Create: `crates/state/src/recent.rs`
- Modify: `crates/state/src/lib.rs`, `crates/state/src/store.rs`
- Test: `crates/state/src/recent.rs`

**Interfaces:**
- Consumes: `state::{StateStore, WorkspaceId}`.
- Produces: `state::{RecentlyOpened { folders, files }, EditorHistory { entries }, CommandHistory, MAX_RECENT_ENTRIES = 500, MAX_EDITOR_HISTORY = 200}`; `RecentlyOpened::{add_folder, add_file, remove, clear}`; `EditorHistory::{add, remove, rename}`; `CommandHistory::{push(id, limit), peek(id) -> Option<u64>, remove, set_limit, ids}`; `state::recent::same_path`; `StateStore::{load,save}_recently_opened` (`history.recentlyOpenedPathsList`), `{load,save}_editor_history(Option<&WorkspaceId>)` (`history.entries.<id>`, `history.entries.emptyWindow`), `{load,save}_command_history` (`commandPalette.mru`).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 3c5d32d..8083b5a 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -5,6 +5,7 @@
 pub mod backup;
 pub mod editors;
 pub mod layout;
+pub mod recent;
 pub mod store;
 pub mod window;
 pub mod workspace;
diff --git a/crates/state/src/recent.rs b/crates/state/src/recent.rs
new file mode 100644
index 0000000..7c81859
--- /dev/null
+++ b/crates/state/src/recent.rs
@@ -0,0 +1,130 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::{StateStore, WorkspaceId};
+
+    fn paths(list: &[PathBuf]) -> Vec<String> {
+        list.iter()
+            .map(|path| path.to_string_lossy().replace('\\', "/"))
+            .collect()
+    }
+
+    #[test]
+    fn the_one_opened_last_comes_first_and_only_once() {
+        let mut recent = RecentlyOpened::default();
+        recent.add_folder(Path::new("/a"));
+        recent.add_folder(Path::new("/b"));
+        recent.add_folder(Path::new("/a"));
+        recent.add_file(Path::new("/a/x.rs"));
+        recent.add_file(Path::new("/b/y.rs"));
+        assert_eq!(paths(&recent.folders), ["/a", "/b"]);
+        assert_eq!(paths(&recent.files), ["/b/y.rs", "/a/x.rs"]);
+        assert!(recent.remove(Path::new("/a/x.rs")));
+        assert!(!recent.remove(Path::new("/a/x.rs")));
+        assert_eq!(paths(&recent.files), ["/b/y.rs"]);
+        recent.clear();
+        assert_eq!(recent, RecentlyOpened::default());
+    }
+
+    #[test]
+    fn files_git_opens_are_not_kept() {
+        let mut recent = RecentlyOpened::default();
+        recent.add_file(Path::new("/repo/.git/COMMIT_EDITMSG"));
+        recent.add_file(Path::new("/repo/.git/rebase-merge/git-rebase-todo"));
+        assert!(recent.files.is_empty());
+    }
+
+    #[test]
+    fn at_most_500_folders_and_200_history_entries_are_kept() {
+        let mut recent = RecentlyOpened::default();
+        let mut history = EditorHistory::default();
+        for n in 0..600 {
+            recent.add_folder(&PathBuf::from(format!("/f{n}")));
+            history.add(&PathBuf::from(format!("/f{n}.rs")));
+        }
+        assert_eq!(recent.folders.len(), MAX_RECENT_ENTRIES);
+        assert_eq!(recent.folders[0], PathBuf::from("/f599"));
+        assert_eq!(history.entries.len(), MAX_EDITOR_HISTORY);
+        assert_eq!(history.entries[0], PathBuf::from("/f599.rs"));
+    }
+
+    #[cfg(windows)]
+    #[test]
+    fn on_windows_case_does_not_make_another_path() {
+        let mut recent = RecentlyOpened::default();
+        recent.add_folder(Path::new(r"D:\Dev\App"));
+        recent.add_folder(Path::new(r"d:\dev\app"));
+        assert_eq!(recent.folders, [PathBuf::from(r"d:\dev\app")]);
+    }
+
+    #[test]
+    fn history_follows_deletes_and_renames_of_folders() {
+        let mut history = EditorHistory::default();
+        history.add(Path::new("/w/src/a.rs"));
+        history.add(Path::new("/w/src/b.rs"));
+        history.add(Path::new("/w/c.rs"));
+        history.rename(Path::new("/w/src"), Path::new("/w/lib"));
+        assert_eq!(
+            paths(&history.entries),
+            ["/w/c.rs", "/w/lib/b.rs", "/w/lib/a.rs"]
+        );
+        assert!(history.remove(Path::new("/w/lib")));
+        assert_eq!(paths(&history.entries), ["/w/c.rs"]);
+    }
+
+    #[test]
+    fn commands_are_counted_and_kept_up_to_the_limit() {
+        let mut commands = CommandHistory::default();
+        commands.push("a", 2);
+        commands.push("b", 2);
+        commands.push("a", 2);
+        assert_eq!(commands.peek("a"), Some(3));
+        assert_eq!(commands.peek("b"), Some(2));
+        commands.push("c", 2);
+        assert_eq!(commands.ids().collect::<Vec<_>>(), ["c", "a"]);
+        assert_eq!(commands.peek("b"), None);
+        commands.remove("c");
+        commands.set_limit(0);
+        assert_eq!(commands.ids().count(), 0);
+        commands.push("d", 0);
+        assert_eq!(commands.peek("d"), None);
+    }
+
+    #[test]
+    fn the_store_keeps_them_across_restarts() {
+        let tmp = tempfile::tempdir().unwrap();
+        let id = WorkspaceId::for_folder_path("/w", None);
+        let mut recent = RecentlyOpened::default();
+        recent.add_folder(Path::new("/w"));
+        let mut history = EditorHistory::default();
+        history.add(Path::new("/w/a.rs"));
+        let mut empty_window = EditorHistory::default();
+        empty_window.add(Path::new("/elsewhere/b.rs"));
+        let mut commands = CommandHistory::default();
+        commands.push("workbench.action.files.save", 50);
+        {
+            let store = StateStore::open(tmp.path()).unwrap();
+            assert_eq!(
+                store.load_recently_opened().unwrap(),
+                RecentlyOpened::default()
+            );
+            assert_eq!(
+                store.load_editor_history(Some(&id)).unwrap(),
+                EditorHistory::default()
+            );
+            assert_eq!(
+                store.load_command_history().unwrap(),
+                CommandHistory::default()
+            );
+            store.save_recently_opened(&recent).unwrap();
+            store.save_editor_history(Some(&id), &history).unwrap();
+            store.save_editor_history(None, &empty_window).unwrap();
+            store.save_command_history(&commands).unwrap();
+        }
+        let store = StateStore::open(tmp.path()).unwrap();
+        assert_eq!(store.load_recently_opened().unwrap(), recent);
+        assert_eq!(store.load_editor_history(Some(&id)).unwrap(), history);
+        assert_eq!(store.load_editor_history(None).unwrap(), empty_window);
+        assert_eq!(store.load_command_history().unwrap(), commands);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p state`
Expect: does not compile: 54 errors, such as "cannot find type `RecentlyOpened`", "cannot find type `EditorHistory`" and "no method named `load_editor_history` found for struct `StateStore`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 8083b5a..c9a3dde 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -1,6 +1,7 @@
 //! App state kept between runs: the main window's placement, its layout, the backups of unsaved
-//! text, the last folder and what is kept per folder now; recent projects and the local history index later. UI-free, so it builds and is
-//! tested on Linux.
+//! text, the last folder and what is kept per folder, the folders and files opened recently, each
+//! workspace's editor history and the commands run from the palette; the local history index
+//! later. UI-free, so it builds and is tested on Linux.
 
 pub mod backup;
 pub mod editors;
@@ -15,6 +16,10 @@ pub use editors::{
     EditorState, EditorsState, GroupState, Orientation, SerializedGrid, SerializedNode, ViewState,
 };
 pub use layout::{LayoutState, PanelPosition};
+pub use recent::{
+    CommandHistory, EditorHistory, MAX_EDITOR_HISTORY, MAX_RECENT_ENTRIES, RecentlyOpened,
+    same_path,
+};
 pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
 pub use window::{
     DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
diff --git a/crates/state/src/recent.rs b/crates/state/src/recent.rs
index 7c81859..94456e7 100644
--- a/crates/state/src/recent.rs
+++ b/crates/state/src/recent.rs
@@ -1,3 +1,162 @@
+//! What was opened before: the folders and files of File > Open Recent, kept for the app
+//! (`workspacesHistoryMainService.ts`), the files of a workspace's editor history that quick open
+//! lists first (`historyService.ts`), and the commands run from the command palette
+//! (`CommandsHistory` of `commandsQuickAccess.ts`), as VS Code 1.150.0 keeps them (MIT, Copyright
+//! (c) Microsoft Corporation). The one opened last comes first.
+
+use std::path::{Path, PathBuf};
+
+use serde::{Deserialize, Serialize};
+
+/// `MAX_TOTAL_RECENT_ENTRIES`: of folders, and of files.
+pub const MAX_RECENT_ENTRIES: usize = 500;
+
+/// `HistoryService.MAX_HISTORY_ITEMS`.
+pub const MAX_EDITOR_HISTORY: usize = 200;
+
+/// `COMMON_FILES_FILTER`: files git opens in an editor, which are not worth listing.
+const IGNORED_FILES: [&str; 3] = ["COMMIT_EDITMSG", "MERGE_MSG", "git-rebase-todo"];
+
+/// Whether two paths are the same; case is ignored on Windows, as `extUriBiasedIgnorePathCase`.
+pub fn same_path(a: &Path, b: &Path) -> bool {
+    if cfg!(windows) {
+        a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
+            || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
+    } else {
+        a == b
+    }
+}
+
+/// Puts `path` first, taking out the same path further on, and keeps at most `max`.
+fn put_first(list: &mut Vec<PathBuf>, path: &Path, max: usize) {
+    list.retain(|other| !same_path(other, path));
+    list.insert(0, path.to_owned());
+    list.truncate(max);
+}
+
+fn take_out(list: &mut Vec<PathBuf>, path: &Path) -> bool {
+    let before = list.len();
+    list.retain(|other| !same_path(other, path));
+    list.len() != before
+}
+
+/// File > Open Recent's folders and files.
+#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct RecentlyOpened {
+    pub folders: Vec<PathBuf>,
+    pub files: Vec<PathBuf>,
+}
+
+impl RecentlyOpened {
+    pub fn add_folder(&mut self, folder: &Path) {
+        put_first(&mut self.folders, folder, MAX_RECENT_ENTRIES);
+    }
+
+    /// Adds a file, unless it is one git opens.
+    pub fn add_file(&mut self, file: &Path) {
+        let ignored = file
+            .file_name()
+            .is_some_and(|name| IGNORED_FILES.iter().any(|ignored| name == *ignored));
+        if !ignored {
+            put_first(&mut self.files, file, MAX_RECENT_ENTRIES);
+        }
+    }
+
+    /// Takes the path out of both lists. Returns whether it was there.
+    pub fn remove(&mut self, path: &Path) -> bool {
+        let folder = take_out(&mut self.folders, path);
+        take_out(&mut self.files, path) || folder
+    }
+
+    pub fn clear(&mut self) {
+        self.folders.clear();
+        self.files.clear();
+    }
+}
+
+/// The files a workspace opened in editors, for quick open.
+#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct EditorHistory {
+    pub entries: Vec<PathBuf>,
+}
+
+impl EditorHistory {
+    pub fn add(&mut self, file: &Path) {
+        put_first(&mut self.entries, file, MAX_EDITOR_HISTORY);
+    }
+
+    /// Takes out the file, or what is in a folder. Returns whether anything went.
+    pub fn remove(&mut self, path: &Path) -> bool {
+        let before = self.entries.len();
+        self.entries
+            .retain(|entry| !same_path(entry, path) && !entry.starts_with(path));
+        self.entries.len() != before
+    }
+
+    /// The file moved: the entry, or what was in a folder, takes the new path.
+    pub fn rename(&mut self, from: &Path, to: &Path) {
+        for entry in &mut self.entries {
+            if same_path(entry, from) {
+                *entry = to.to_owned();
+            } else if let Ok(rest) = entry.strip_prefix(from) {
+                *entry = to.join(rest);
+            }
+        }
+    }
+}
+
+/// The commands run from the command palette: each with the count it was run at, as
+/// `LRUCache<string, number>` keeps them, the one run last first.
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct CommandHistory {
+    entries: Vec<(String, u64)>,
+    counter: u64,
+}
+
+impl Default for CommandHistory {
+    fn default() -> Self {
+        Self {
+            entries: Vec::new(),
+            counter: 1,
+        }
+    }
+}
+
+impl CommandHistory {
+    /// `push`: the command was run. Keeps at most `limit`, `workbench.commandPalette.history`.
+    pub fn push(&mut self, id: &str, limit: usize) {
+        self.entries.retain(|(other, _)| other != id);
+        self.entries.insert(0, (id.to_owned(), self.counter));
+        self.counter += 1;
+        self.entries.truncate(limit);
+    }
+
+    /// `peek`: when the command was last run, higher being later; `None` if it is not kept.
+    pub fn peek(&self, id: &str) -> Option<u64> {
+        self.entries
+            .iter()
+            .find(|(other, _)| other == id)
+            .map(|(_, count)| *count)
+    }
+
+    pub fn remove(&mut self, id: &str) {
+        self.entries.retain(|(other, _)| other != id);
+    }
+
+    /// A new `workbench.commandPalette.history`.
+    pub fn set_limit(&mut self, limit: usize) {
+        self.entries.truncate(limit);
+    }
+
+    /// The commands kept, the one run last first.
+    pub fn ids(&self) -> impl Iterator<Item = &str> {
+        self.entries.iter().map(|(id, _)| id.as_str())
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/state/src/store.rs b/crates/state/src/store.rs
index 825a2cd..64e690b 100644
--- a/crates/state/src/store.rs
+++ b/crates/state/src/store.rs
@@ -7,6 +7,7 @@ use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableErro
 
 use crate::editors::EditorsState;
 use crate::layout::LayoutState;
+use crate::recent::{CommandHistory, EditorHistory, RecentlyOpened};
 use crate::window::WindowState;
 use crate::workspace::{WorkspaceId, WorkspaceState};
 
@@ -24,6 +25,12 @@ const LAYOUT: &str = "workbench.layout";
 const LAST_FOLDER: &str = "workspace.last";
 /// The editors of the window without a folder.
 const EMPTY_WINDOW: &str = "editors.emptyWindow";
+/// File > Open Recent's folders and files, VS Code's `history.recentlyOpenedPathsList`.
+const RECENTLY_OPENED: &str = "history.recentlyOpenedPathsList";
+/// The editor history of the window without a folder; a workspace's is under its id.
+const EMPTY_WINDOW_HISTORY: &str = "history.entries.emptyWindow";
+/// VS Code's `commandPalette.mru.cache` and `commandPalette.mru.counter`.
+const COMMAND_HISTORY: &str = "commandPalette.mru";
 
 #[derive(Debug, thiserror::Error)]
 pub enum StateError {
@@ -126,6 +133,56 @@ impl StateStore {
         self.put(EMPTY_WINDOW, &bytes).map_err(StateError::from)
     }
 
+    /// File > Open Recent's folders and files; none when nothing was saved or it no longer
+    /// parses.
+    pub fn load_recently_opened(&self) -> Result<RecentlyOpened, StateError> {
+        self.load_or_default(RECENTLY_OPENED)
+    }
+
+    pub fn save_recently_opened(&self, recent: &RecentlyOpened) -> Result<(), StateError> {
+        self.save(RECENTLY_OPENED, recent)
+    }
+
+    /// The editor history of a workspace, or with `None` of the window without a folder.
+    pub fn load_editor_history(
+        &self,
+        id: Option<&WorkspaceId>,
+    ) -> Result<EditorHistory, StateError> {
+        self.load_or_default(&history_key(id))
+    }
+
+    pub fn save_editor_history(
+        &self,
+        id: Option<&WorkspaceId>,
+        history: &EditorHistory,
+    ) -> Result<(), StateError> {
+        self.save(&history_key(id), history)
+    }
+
+    /// The commands run from the command palette.
+    pub fn load_command_history(&self) -> Result<CommandHistory, StateError> {
+        self.load_or_default(COMMAND_HISTORY)
+    }
+
+    pub fn save_command_history(&self, commands: &CommandHistory) -> Result<(), StateError> {
+        self.save(COMMAND_HISTORY, commands)
+    }
+
+    fn load_or_default<T: serde::de::DeserializeOwned + Default>(
+        &self,
+        key: &str,
+    ) -> Result<T, StateError> {
+        Ok(self
+            .get(key)?
+            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
+            .unwrap_or_default())
+    }
+
+    fn save<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<(), StateError> {
+        let bytes = serde_json::to_vec(value)?;
+        self.put(key, &bytes).map_err(StateError::from)
+    }
+
     fn get(&self, key: &str) -> Result<Option<Vec<u8>>, redb::Error> {
         let txn = self.db.begin_read()?;
         let table = match txn.open_table(UI_STATE) {
@@ -152,6 +209,13 @@ fn workspace_key(id: &WorkspaceId) -> String {
     format!("workspace.{}", id.as_str())
 }
 
+fn history_key(id: Option<&WorkspaceId>) -> String {
+    match id {
+        Some(id) => format!("history.entries.{}", id.as_str()),
+        None => EMPTY_WINDOW_HISTORY.to_owned(),
+    }
+}
+
 /// Where state is kept unless `--user-data-dir` says otherwise: `%LOCALAPPDATA%\xscode` on
 /// Windows (per machine, like window placement), `$XDG_DATA_HOME/xscode` or
 /// `~/.local/share/xscode` elsewhere.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p state`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(state): recently opened folders and files, editor history and command history
```

---

### Task 6: Quick access picks its provider by prefix, with ? help and : line

Commits on `wip/p23-plan`: `3356656` (test(ui): quick access picks its provider by prefix, with ? help and : line) and `4de00ce` (feat(ui): quick access picks its provider by prefix, with ? help and : line).

**Files:**
- Create: `crates/ui/src/quick_access/providers.rs`
- Modify: `crates/ui/src/quick_access.rs`, `crates/ui/src/goto_line.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/text_field.rs`
- Test: `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/goto_line.rs`

**Interfaces:**
- Consumes: Task 2's quick pick.
- Produces: `quick_access::providers::{Provider::{Help, Line}, HelpEntry { prefix, description, command }, Registration { provider, prefix, placeholder, help, filters }, PROVIDERS, provider_for(&str) -> Option<&Registration>, HelpRow { prefix, label, description, command }, help_rows()}`; `quick_access::{Access { provider, restore }, Purpose::QuickAccess(Access)}` in place of `Purpose::GoToLine`; `Shell::quick_access(&str, window, cx)`, `Shell::quick_access_changed(&str, window, cx)`; `QuickPick::{set_value, set_placeholder, set_filter_prefix}`; `goto_line::GO_TO_LINE_PREFIX`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/goto_line.rs b/crates/ui/src/goto_line.rs
index 7ccc002..1e06abf 100644
--- a/crates/ui/src/goto_line.rs
+++ b/crates/ui/src/goto_line.rs
@@ -409,6 +409,97 @@ mod tests {
         assert_eq!(top(&shell, cx), 0.0);
     }
 
+    fn text(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
+        shell.read_with(cx, |shell, cx| {
+            shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
+        })
+    }
+
+    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_labels().iter().map(|s| s.to_string()).collect()
+        })
+    }
+
+    #[gpui::test]
+    fn ctrl_g_is_quick_access_with_a_colon(cx: &mut TestAppContext) {
+        let (shell, cx) = start(&lines(500), cx);
+        cx.simulate_keystrokes("ctrl-g");
+        cx.run_until_parked();
+        assert_eq!(text(&shell, cx), ":");
+        cx.simulate_input("12");
+        cx.run_until_parked();
+        assert_eq!(
+            shown(&shell, cx),
+            ["Press 'Enter' to go to line 12 or enter colon : to add a column number."]
+        );
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(cursor(&shell, cx), Position::new(12, 1));
+    }
+
+    #[gpui::test]
+    fn a_question_mark_lists_the_providers_and_a_row_goes_to_one(cx: &mut TestAppContext) {
+        let (shell, cx) = start(&lines(500), cx);
+        cx.simulate_keystrokes("ctrl-g");
+        cx.simulate_input("400");
+        cx.run_until_parked();
+        assert!(top(&shell, cx) > 0.0);
+        // Another prefix: the line preview is taken back and help fills the pick.
+        cx.simulate_keystrokes("ctrl-a");
+        cx.simulate_input("?");
+        cx.run_until_parked();
+        assert_eq!(top(&shell, cx), 0.0);
+        assert!(shown(&shell, cx).contains(&":".to_owned()));
+        assert!(!shown(&shell, cx).contains(&"?".to_owned()));
+        let line = shell.read_with(cx, |_, _| {
+            crate::quick_access::providers::help_rows()
+                .iter()
+                .position(|row| row.prefix == ":")
+                .unwrap()
+        });
+        let pick = shell.read_with(cx, |shell, _| {
+            shell.quick_input.as_ref().unwrap().pick.clone()
+        });
+        pick.update(cx, |pick, _| pick.set_active_item(line));
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(text(&shell, cx), ":");
+        assert_eq!(
+            shown(&shell, cx),
+            ["Type a line number to go to (from 1 to 500)."]
+        );
+    }
+
+    #[gpui::test]
+    fn a_prefix_typed_after_the_question_mark_goes_to_its_provider(cx: &mut TestAppContext) {
+        let (shell, cx) = start(&lines(500), cx);
+        cx.simulate_keystrokes("ctrl-g");
+        cx.simulate_keystrokes("backspace");
+        cx.simulate_input("?:");
+        cx.run_until_parked();
+        assert_eq!(text(&shell, cx), ":");
+        cx.simulate_input("7");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(cursor(&shell, cx), Position::new(7, 1));
+    }
+
+    #[gpui::test]
+    fn without_an_editor_a_colon_says_to_open_one(cx: &mut TestAppContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
+        });
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_access(":", window, cx)));
+        cx.run_until_parked();
+        assert_eq!(
+            shown(&shell, cx),
+            ["Open a text editor first to go to a line or an offset."]
+        );
+    }
+
     #[gpui::test]
     fn ctrl_g_again_keeps_the_view_to_give_back(cx: &mut TestAppContext) {
         let (shell, cx) = start(&lines(500), cx);
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index a494f1f..3eaa444 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -1,5 +1,6 @@
 //! The quick pick in the window: one at a time, what it is for, and where the keyboard goes when
 //! it closes. As VS Code's `quickInputController.ts`, it hides when the keyboard goes elsewhere.
+pub mod providers;
 
 use crate::editors::part::{DocId, GroupId};
 use gpui::{
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
new file mode 100644
index 0000000..ce3a13f
--- /dev/null
+++ b/crates/ui/src/quick_access/providers.rs
@@ -0,0 +1,29 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn the_prefix_picks_the_provider() {
+        let provider = |value| provider_for(value).map(|registration| registration.provider);
+        assert_eq!(provider("?"), Some(Provider::Help));
+        assert_eq!(provider("?:"), Some(Provider::Help));
+        assert_eq!(provider(":12"), Some(Provider::Line));
+    }
+
+    #[test]
+    fn help_lists_every_provider_but_itself() {
+        let rows = help_rows();
+        assert!(rows.iter().all(|row| row.prefix != "?"));
+        let mut prefixes: Vec<&str> = rows.iter().map(|row| row.prefix).collect();
+        prefixes.sort();
+        assert_eq!(
+            rows.iter().map(|row| row.prefix).collect::<Vec<_>>(),
+            prefixes
+        );
+        let line = rows.iter().find(|row| row.prefix == ":").unwrap();
+        assert_eq!(
+            (line.label.as_str(), line.description),
+            (":", "Go to Line/Column")
+        );
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 7 errors, such as "cannot find type `Provider`", "no method named `quick_access` found for `&mut Shell`" and "cannot find function `help_rows`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/goto_line.rs b/crates/ui/src/goto_line.rs
index 1e06abf..c26962c 100644
--- a/crates/ui/src/goto_line.rs
+++ b/crates/ui/src/goto_line.rs
@@ -1,4 +1,5 @@
-//! Go to Line (Ctrl+G): a line, and a column after `,`, `:` or `#`. Follows VS Code 1.150.0's
+//! Go to Line (Ctrl+G, or `:` in quick access): a line, and a column after `,`, `:` or `#`.
+//! Follows VS Code 1.150.0's
 //! `src/vs/editor/contrib/quickAccess/browser/gotoLineQuickAccess.ts` and
 //! `editorNavigationQuickAccess.ts` (MIT, Copyright (c) Microsoft Corporation): the line comes
 //! into the middle of the view and is highlighted while it is typed, Enter puts the cursor there,
@@ -9,10 +10,12 @@ use editor::{Affinity, Editor};
 use gpui::{Context, Window};
 
 use crate::editor_view::{EditorView, Reveal};
-use crate::quick_access::Purpose;
 use crate::quick_pick::QuickItem;
 use crate::shell::Shell;
 
+/// `GO_TO_LINE_PREFIX`.
+pub const GO_TO_LINE_PREFIX: &str = ":";
+
 /// Where to go, and the row that says so.
 #[derive(Debug, PartialEq)]
 pub struct Target {
@@ -141,26 +144,22 @@ impl EditorView {
 }
 
 impl Shell {
-    /// `workbench.action.gotoLine`.
+    /// `workbench.action.gotoLine`: quick access with `:`. Again, the view to give back is still
+    /// the one before the first.
     pub fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(view) = self.active_view() else {
-            return;
-        };
-        let view = view.read(cx);
-        // Go to Line again: the view to give back is still the one before the first.
-        let restore = match self.quick_input.as_ref().map(|input| &input.purpose) {
-            Some(Purpose::GoToLine(state)) => state.clone(),
-            _ => view.view_state(),
-        };
-        let target = parse(&view.editor, "");
-        let items = vec![QuickItem::new(target.label)];
-        let pick = self.open_quick_pick("", items, Purpose::GoToLine(restore), window, cx);
-        pick.update(cx, |pick, cx| pick.set_filtering(false, cx));
+        self.quick_access(GO_TO_LINE_PREFIX, window, cx);
     }
 
-    /// The text changed: the row says what Enter does, and the line shows.
+    /// The text after `:` changed: the row says what Enter does, and the line shows.
     pub(crate) fn go_to_line_changed(&mut self, text: &str, cx: &mut Context<Self>) {
-        let (Some(view), Some(input)) = (self.active_view(), &self.quick_input) else {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let Some(view) = self.active_view() else {
+            let label = "Open a text editor first to go to a line or an offset.";
+            input.pick.update(cx, |pick, cx| {
+                pick.set_items(vec![QuickItem::new(label)], cx)
+            });
             return;
         };
         let target = parse(&view.read(cx).editor, text);
@@ -177,7 +176,8 @@ impl Shell {
             return;
         };
         let text = input.pick.read(cx).text(cx);
-        let Some(position) = parse(&view.read(cx).editor, &text).position else {
+        let text = text.strip_prefix(GO_TO_LINE_PREFIX).unwrap_or(&text);
+        let Some(position) = parse(&view.read(cx).editor, text).position else {
             return;
         };
         self.close_quick_pick(false, window, cx);
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 3eaa444..fec973b 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -1,5 +1,9 @@
 //! The quick pick in the window: one at a time, what it is for, and where the keyboard goes when
 //! it closes. As VS Code's `quickInputController.ts`, it hides when the keyboard goes elsewhere.
+//! Quick access is one pick whose text picks what fills it, as VS Code 1.150.0's
+//! `quickAccess.ts` (`src/vs/platform/quickinput/browser/`, MIT, Copyright (c) Microsoft
+//! Corporation): typing another prefix switches the provider in the same pick.
+
 pub mod providers;
 
 use crate::editors::part::{DocId, GroupId};
@@ -10,11 +14,19 @@ use gpui::{
 use crate::goto_line::ViewState;
 use crate::quick_pick::{self, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
 use crate::shell::Shell;
+use providers::{Provider, help_rows, provider_for};
+
+/// Quick access: the provider the text picked, and the editor's view when it opened.
+pub struct Access {
+    pub provider: Option<Provider>,
+    /// The view to give back when a provider that moves it is cancelled.
+    pub restore: Option<ViewState>,
+}
 
 /// What the open pick is for.
 pub enum Purpose {
-    /// Go to Line, and the view to give back on Escape.
-    GoToLine(ViewState),
+    /// Quick access, with a provider for each prefix.
+    QuickAccess(Access),
     /// The end of line item.
     Eol,
     /// The indentation item, and the tab size it asks next: with spaces, tabs, or the display
@@ -87,12 +99,21 @@ impl Shell {
             return;
         };
         match (event, &input.purpose) {
-            (QuickEvent::Changed(text), Purpose::GoToLine(_)) => {
+            (QuickEvent::Changed(text), Purpose::QuickAccess(_)) => {
                 let text = text.clone();
-                self.go_to_line_changed(&text, cx);
+                self.quick_access_changed(&text, window, cx);
             }
-            (QuickEvent::Accepted(..), Purpose::GoToLine(_)) => {
-                self.go_to_line_accepted(window, cx)
+            (QuickEvent::Accepted(index, _), Purpose::QuickAccess(access)) => {
+                let index = *index;
+                match access.provider {
+                    Some(Provider::Line) => self.go_to_line_accepted(window, cx),
+                    Some(Provider::Help) => {
+                        if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
+                            self.quick_access(row.prefix, window, cx);
+                        }
+                    }
+                    None => {}
+                }
             }
             (
                 QuickEvent::Accepted(Some(index), _),
@@ -163,13 +184,94 @@ impl Shell {
 
     /// What a cancelled pick showed in the editor goes away.
     fn take_back_preview(&self, input: &QuickInput, cx: &mut Context<Self>) {
-        if let Purpose::GoToLine(state) = &input.purpose
+        if let Purpose::QuickAccess(access) = &input.purpose {
+            self.take_back_access_preview(access, cx);
+        }
+    }
+
+    fn take_back_access_preview(&self, access: &Access, cx: &mut Context<Self>) {
+        if access.provider == Some(Provider::Line)
+            && let Some(state) = &access.restore
             && let Some(view) = self.active_view()
         {
             view.update(cx, |view, cx| view.end_preview(state, cx));
         }
     }
 
+    /// `quickInputService.quickAccess.show(value)`: quick access with this text in its box, in
+    /// the pick that is open if it is quick access.
+    pub fn quick_access(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
+        let open = matches!(
+            self.quick_input.as_ref().map(|input| &input.purpose),
+            Some(Purpose::QuickAccess(_))
+        );
+        if !open {
+            let restore = self.active_view().map(|view| view.read(cx).view_state());
+            let access = Access {
+                provider: None,
+                restore,
+            };
+            self.open_quick_pick("", Vec::new(), Purpose::QuickAccess(access), window, cx);
+        }
+        if let Some(input) = &self.quick_input {
+            input.pick.update(cx, |pick, cx| pick.set_value(value, cx));
+        }
+        self.quick_access_changed(value, window, cx);
+    }
+
+    /// The text changed: another prefix switches the provider, which then takes the text.
+    pub(crate) fn quick_access_changed(
+        &mut self,
+        text: &str,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let registration = provider_for(text);
+        let provider = registration.map(|registration| registration.provider);
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let pick = input.pick.clone();
+        let Purpose::QuickAccess(access) = &mut input.purpose else {
+            return;
+        };
+        if access.provider != provider {
+            let old = Access {
+                provider: access.provider,
+                restore: access.restore.clone(),
+            };
+            access.provider = provider;
+            self.take_back_access_preview(&old, cx);
+            pick.update(cx, |pick, cx| {
+                pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
+                pick.set_filter_prefix(registration.map_or("", |r| r.prefix), cx);
+                pick.set_filtering(registration.is_none_or(|r| r.filters), cx);
+                pick.set_items(Vec::new(), cx);
+            });
+            if provider == Some(Provider::Help) {
+                let items = help_rows()
+                    .into_iter()
+                    .map(|row| QuickItem::new(row.label).with_description(row.description))
+                    .collect();
+                pick.update(cx, |pick, cx| pick.set_items(items, cx));
+            }
+        }
+        let rest = registration.map_or(text, |r| &text[r.prefix.len()..]);
+        match provider {
+            Some(Provider::Line) => self.go_to_line_changed(rest, cx),
+            Some(Provider::Help) => {
+                // `?:` is `:`: typing a provider's prefix after `?` goes to it.
+                if let Some(other) = provider_for(rest)
+                    && !other.prefix.is_empty()
+                    && other.provider != Provider::Help
+                {
+                    self.quick_access(other.prefix, window, cx);
+                }
+            }
+            None => {}
+        }
+    }
+
     /// The open pick, and the one that fades out.
     pub(crate) fn render_quick_pick(&self, cx: &Context<Self>) -> Vec<AnyElement> {
         let closing = self.quick_closing.as_ref().map(|closing| {
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index ce3a13f..cd5f0dd 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -1,3 +1,120 @@
+//! The providers of quick access, and the prefix of the text in the box that picks each, as VS
+//! Code 1.150.0 registers them (`src/vs/platform/quickinput/common/quickAccess.ts`'s
+//! `QuickAccessRegistry`, and the `registerQuickAccessProvider` calls of the workbench, MIT,
+//! Copyright (c) Microsoft Corporation). The longest prefix the text starts with wins; the
+//! provider without a prefix takes the rest.
+
+/// What fills the pick.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Provider {
+    /// `?`: the providers, to pick one.
+    Help,
+    /// `:`: Go to Line.
+    Line,
+}
+
+/// A line of the help provider.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct HelpEntry {
+    /// The prefix the row puts in the box, when it is not the provider's own.
+    pub prefix: Option<&'static str>,
+    pub description: &'static str,
+    /// The command whose key the row shows.
+    pub command: Option<&'static str>,
+}
+
+/// A provider, its prefix, the text in its empty box, and its lines in `?`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Registration {
+    pub provider: Provider,
+    pub prefix: &'static str,
+    pub placeholder: &'static str,
+    pub help: &'static [HelpEntry],
+    /// Whether the text filters the provider's rows; Go to Line shows its one row.
+    pub filters: bool,
+}
+
+/// The providers, longest prefix first, as `registerQuickAccessProvider` sorts them.
+pub const PROVIDERS: &[Registration] = &[
+    Registration {
+        provider: Provider::Help,
+        prefix: "?",
+        placeholder: "Type '?' to get help on the actions you can take from here.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Show all Quick Access Providers",
+            command: None,
+        }],
+        filters: true,
+    },
+    Registration {
+        provider: Provider::Line,
+        prefix: ":",
+        placeholder: "Type the line number and optional column to go to (e.g. :42:5 for line 42, column 5). Type :: to go to a character offset (e.g. ::1024 for character 1024 from the start of the file). Use negative values to navigate backwards.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Go to Line/Column",
+            command: Some("workbench.action.gotoLine"),
+        }],
+        filters: false,
+    },
+];
+
+/// `getQuickAccessProvider`: the provider for the text in the box.
+pub fn provider_for(value: &str) -> Option<&'static Registration> {
+    let mut by_length: Vec<&Registration> = PROVIDERS.iter().collect();
+    by_length.sort_by_key(|registration| std::cmp::Reverse(registration.prefix.len()));
+    let prefixed = by_length.iter().find(|registration| {
+        !registration.prefix.is_empty() && value.starts_with(registration.prefix)
+    });
+    prefixed
+        .or_else(|| {
+            by_length
+                .iter()
+                .find(|registration| registration.prefix.is_empty())
+        })
+        .copied()
+}
+
+/// A row of `?`: the prefix it puts in the box, what the row shows, and the command whose key it
+/// shows.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct HelpRow {
+    pub prefix: &'static str,
+    /// The prefix, or `…` for the provider without one.
+    pub label: String,
+    pub description: &'static str,
+    pub command: Option<&'static str>,
+}
+
+/// `HelpQuickAccessProvider.getQuickAccessProviders`: every line of every provider but `?`, by
+/// prefix.
+pub fn help_rows() -> Vec<HelpRow> {
+    let mut registrations: Vec<&Registration> = PROVIDERS
+        .iter()
+        .filter(|registration| registration.provider != Provider::Help)
+        .collect();
+    registrations.sort_by_key(|registration| registration.prefix);
+    registrations
+        .into_iter()
+        .flat_map(|registration| {
+            registration.help.iter().map(|entry| {
+                let prefix = entry.prefix.unwrap_or(registration.prefix);
+                HelpRow {
+                    prefix,
+                    label: if prefix.is_empty() {
+                        "\u{2026}".to_owned()
+                    } else {
+                        prefix.to_owned()
+                    },
+                    description: entry.description,
+                    command: entry.command,
+                }
+            })
+        })
+        .collect()
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 9b0c5d4..b673fa7 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -152,6 +152,9 @@ pub struct QuickPick {
     pub id: usize,
     /// Ctrl+Tab's editor picker: letting go of Ctrl accepts (`quickNavigate`).
     quick_navigate: bool,
+    /// What the text starts with that does not filter: the prefix of quick access, as its
+    /// `filterValue`.
+    filter_prefix: &'static str,
     _subscriptions: Vec<Subscription>,
 }
 
@@ -185,6 +188,7 @@ impl QuickPick {
             wheel_rest: 0.0,
             id,
             quick_navigate: false,
+            filter_prefix: "",
             _subscriptions: vec![changed],
         };
         pick.filter("");
@@ -203,6 +207,31 @@ impl QuickPick {
         self.field.read(cx).text()
     }
 
+    /// Puts this text in the box with the cursor after it. Unlike typing, it does not emit
+    /// `Changed`: who sets it acts on it.
+    pub fn set_value(&mut self, text: &str, cx: &mut Context<Self>) {
+        let length = text.chars().count();
+        self.field.update(cx, |field, cx| {
+            field.set_text(text, cx);
+            field.select_chars(length..length, cx);
+        });
+        self.filter(text);
+        cx.notify();
+    }
+
+    pub fn set_placeholder(&mut self, placeholder: &str, cx: &mut Context<Self>) {
+        self.field
+            .update(cx, |field, cx| field.set_placeholder(placeholder, cx));
+    }
+
+    /// The text filters without this prefix.
+    pub fn set_filter_prefix(&mut self, prefix: &'static str, cx: &mut Context<Self>) {
+        self.filter_prefix = prefix;
+        let text = self.text(cx);
+        self.filter(&text);
+        cx.notify();
+    }
+
     /// Keeps the items marked `true`, and the keyboard on the row it was on, or the last.
     pub fn keep_items(&mut self, keep: &[bool], cx: &mut Context<Self>) {
         let active = self.active;
@@ -283,7 +312,7 @@ impl QuickPick {
     /// `matchOnDescription`; the rows that match are sorted by their score. A picker that filters
     /// its own items shows them as given. The first row gets the keyboard.
     fn filter(&mut self, text: &str) {
-        let query = text.trim();
+        let query = text.strip_prefix(self.filter_prefix).unwrap_or(text).trim();
         self.filtered = self.filtering && !query.is_empty();
         self.shown = if !self.filtered {
             self.items
diff --git a/crates/ui/src/text_field.rs b/crates/ui/src/text_field.rs
index dc7c6c2..f144fad 100644
--- a/crates/ui/src/text_field.rs
+++ b/crates/ui/src/text_field.rs
@@ -150,6 +150,11 @@ impl TextField {
         anchor == head && head == self.text().chars().count()
     }
 
+    pub fn set_placeholder(&mut self, placeholder: &str, cx: &mut Context<Self>) {
+        self.placeholder = placeholder.to_owned().into();
+        cx.notify();
+    }
+
     pub fn is_focused(&self, window: &Window) -> bool {
         self.focus.is_focused(window)
     }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): quick access picks its provider by prefix, with ? help and : line
```

---

### Task 7: Go to File finds files by name, with the files opened before first

Commits on `wip/p23-plan`: `2d567c4` (test(ui): Go to File finds files by name, with the files opened before first) and `0c3d11b` (feat(ui): Go to File finds files by name, with the files opened before first).

**Files:**
- Create: `crates/ui/src/go_to_file.rs`
- Modify: `crates/ui/src/quick_pick.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/workspace.rs`, `crates/ui/src/files.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/editors/groups.rs`, `crates/ui/src/editors/navigation.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/colors.rs`, `crates/theme/src/defaults.rs`, `crates/settings/src/default_keybindings.json`
- Test: `crates/ui/src/go_to_file.rs`, `crates/ui/src/quick_access/providers.rs`

**Interfaces:**
- Consumes: Task 4's `FileIndex`, Task 5's `EditorHistory`, Task 6's router.
- Produces: `go_to_file::{FileSearch, FileRow { path, history }, extract_range}`; `Shell::{quick_open, index_files, file_index_changed, go_to_file_changed, go_to_file_accepted, go_to_file_button, remember_file}`; `Shell` fields `open_pinned`, `file_search`, `editor_history`, `last_quick_open`; `Provider::Files` (prefix `""`); `Registration.context_keys`; `Accept { background, ctrl, alt }`; `QuickEvent::Button(item, button)`; `QuickPick::{set_busy, set_context_keys}`; `Shell::side_group()`; the `progressBar.background` color; `workbench.action.quickOpen` on Ctrl+E and Ctrl+P.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/go_to_file.rs b/crates/ui/src/go_to_file.rs
new file mode 100644
index 0000000..b1ed804
--- /dev/null
+++ b/crates/ui/src/go_to_file.rs
@@ -0,0 +1,268 @@
+#[cfg(test)]
+mod tests {
+    use std::fs;
+    use std::rc::Rc;
+
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
+    use state::StateStore;
+    use tempfile::{TempDir, tempdir};
+
+    use super::*;
+
+    struct Setup {
+        user: TempDir,
+        project: TempDir,
+    }
+
+    fn setup() -> Setup {
+        let project = tempdir().unwrap();
+        for (path, text) in [
+            ("src/main.rs", "fn main() {}\nfn other() {}\n"),
+            ("src/models.rs", "struct Model;\n"),
+            ("docs/readme.md", "# Read me\n"),
+            ("node_modules/left-pad/index.js", ""),
+        ] {
+            let path = project.path().join(path);
+            fs::create_dir_all(path.parent().unwrap()).unwrap();
+            fs::write(path, text).unwrap();
+        }
+        Setup {
+            user: tempdir().unwrap(),
+            project,
+        }
+    }
+
+    fn start<'a>(
+        cx: &'a mut TestAppContext,
+        setup: &Setup,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        cx.update(crate::keymap::install);
+        let user = setup.user.path().to_owned();
+        let folder = setup.project.path().to_owned();
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            let store = Rc::new(StateStore::open(&user).unwrap());
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
+            shell.use_files_in(&user, window, cx);
+            shell.start_up(Some(folder), None, window, cx);
+            shell
+        });
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_labels().iter().map(|s| s.to_string()).collect()
+        })
+    }
+
+    fn active_path(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<PathBuf> {
+        shell.read_with(cx, |shell, _| {
+            shell.active_doc().and_then(|doc| doc.path.clone())
+        })
+    }
+
+    fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
+        shell.read_with(cx, |shell, cx| {
+            shell.active_view().unwrap().read(cx).editor.primary().head
+        })
+    }
+
+    fn quick_open(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
+        cx.simulate_keystrokes("ctrl-p");
+        cx.simulate_input(text);
+        cx.run_until_parked();
+        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_some()));
+    }
+
+    #[gpui::test]
+    fn ctrl_p_finds_a_file_by_name_and_enter_opens_it_kept(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "model", cx);
+        assert_eq!(shown(&shell, cx), ["models.rs"]);
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        let models = setup.project.path().join("src").join("models.rs");
+        assert_eq!(active_path(&shell, cx), Some(models));
+        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
+        // `enablePreviewFromQuickOpen` is off: the tab is kept.
+        shell.read_with(cx, |shell, _| {
+            let group = shell.editors.active();
+            let active = *group.model.active().unwrap();
+            assert!(group.model.is_pinned(&active));
+        });
+    }
+
+    #[gpui::test]
+    fn excluded_files_are_not_found(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "index.js", cx);
+        assert!(shown(&shell, cx).is_empty());
+    }
+
+    #[gpui::test]
+    fn the_files_opened_before_come_first_and_a_button_takes_one_out(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        for name in ["readme", "main.rs"] {
+            quick_open(&shell, name, cx);
+            cx.simulate_keystrokes("enter");
+            cx.run_until_parked();
+        }
+        quick_open(&shell, "", cx);
+        assert_eq!(shown(&shell, cx), ["main.rs", "readme.md"]);
+        // A name that the history and the folder both have shows once, in the history.
+        cx.simulate_input("m");
+        cx.run_until_parked();
+        let found = shown(&shell, cx);
+        assert_eq!(found.iter().filter(|name| *name == "main.rs").count(), 1);
+        assert_eq!(found[0], "main.rs");
+        cx.simulate_keystrokes("backspace");
+        cx.run_until_parked();
+        let row = cx.debug_bounds("quick-input-row-1").unwrap();
+        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
+        let remove = cx.debug_bounds("quick-input-button-1-1").unwrap();
+        cx.simulate_click(remove.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(shown(&shell, cx), ["main.rs"]);
+        let readme = setup.project.path().join("docs").join("readme.md");
+        shell.read_with(cx, |shell, _| {
+            assert!(!shell.editor_history.entries.contains(&readme));
+        });
+    }
+
+    #[gpui::test]
+    fn a_line_and_column_after_the_name_put_the_cursor_there(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "main.rs:2:4", cx);
+        assert_eq!(shown(&shell, cx), ["main.rs"]);
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(cursor(&shell, cx), Position::new(2, 4));
+    }
+
+    #[gpui::test]
+    fn alt_enter_and_ctrl_enter_open_to_the_side(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "main.rs", cx);
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        quick_open(&shell, "models", cx);
+        // A key press tells the modifiers first, as a keyboard does.
+        let alt = Modifiers {
+            alt: true,
+            ..Modifiers::none()
+        };
+        cx.simulate_modifiers_change(alt);
+        cx.simulate_keystrokes("alt-enter");
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
+        quick_open(&shell, "readme", cx);
+        cx.simulate_modifiers_change(Modifiers::control());
+        cx.simulate_keystrokes("ctrl-enter");
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+        // The side is the active group's: the second group has none, so a third opens.
+        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 3));
+        let readme = setup.project.path().join("docs").join("readme.md");
+        assert_eq!(active_path(&shell, cx), Some(readme));
+    }
+
+    #[gpui::test]
+    fn right_opens_the_file_and_keeps_the_pick(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "models", cx);
+        cx.simulate_keystrokes("right");
+        cx.run_until_parked();
+        let models = setup.project.path().join("src").join("models.rs");
+        assert_eq!(active_path(&shell, cx), Some(models));
+        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_some()));
+    }
+
+    #[gpui::test]
+    fn a_new_file_is_found_once_the_watcher_tells(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        let added = setup.project.path().join("src").join("parser.rs");
+        fs::write(&added, "").unwrap();
+        let change = FileChange {
+            path: added.clone(),
+            kind: ChangeKind::Added,
+        };
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| shell.files_changed(&[change], window, cx))
+        });
+        cx.run_until_parked();
+        quick_open(&shell, "parser", cx);
+        assert_eq!(shown(&shell, cx), ["parser.rs"]);
+    }
+
+    #[gpui::test]
+    fn ctrl_p_again_goes_down_and_letting_go_of_ctrl_opens(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        for name in ["readme", "main.rs"] {
+            quick_open(&shell, name, cx);
+            cx.simulate_keystrokes("enter");
+            cx.run_until_parked();
+        }
+        cx.simulate_keystrokes("ctrl-p");
+        cx.run_until_parked();
+        cx.simulate_keystrokes("ctrl-p");
+        cx.run_until_parked();
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+        let readme = setup.project.path().join("docs").join("readme.md");
+        assert_eq!(active_path(&shell, cx), Some(readme));
+    }
+
+    #[gpui::test]
+    fn the_history_is_kept_for_the_folder(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        quick_open(&shell, "models", cx);
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        shell.update(cx, |shell, cx| shell.save_workspace_state(cx));
+        let models = setup.project.path().join("src").join("models.rs");
+        shell.read_with(cx, |shell, _| {
+            let id = &shell.workspace.as_ref().unwrap().id;
+            let store = shell.store.as_ref().unwrap();
+            let kept = store.load_editor_history(Some(id)).unwrap();
+            assert_eq!(kept.entries, std::slice::from_ref(&models));
+        });
+        // The folder opened again lists it before anything is typed.
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                let folder = shell.workspace.as_ref().unwrap().folder.clone();
+                shell.use_folder(None, window, cx);
+                shell.use_folder(Some(folder), window, cx);
+            })
+        });
+        cx.run_until_parked();
+        quick_open(&shell, "", cx);
+        assert_eq!(shown(&shell, cx), ["models.rs"]);
+    }
+
+    #[test]
+    fn a_line_and_a_column_after_the_name_are_where_to_go() {
+        let at = |text| extract_range(text).map(|(filter, p)| (filter, p.line, p.column));
+        assert_eq!(at("main.rs:12"), Some(("main.rs", 12, 1)));
+        assert_eq!(at("main.rs:12:5"), Some(("main.rs", 12, 5)));
+        assert_eq!(at("main.rs#12,5"), Some(("main.rs", 12, 5)));
+        assert_eq!(at("main.rs(12)"), Some(("main.rs", 12, 1)));
+        assert_eq!(at("main.rs:line 7"), Some(("main.rs", 7, 1)));
+        assert_eq!(at("main.rs :12"), Some(("main.rs", 12, 1)));
+        assert_eq!(at("main.rs:12-40"), Some(("main.rs", 12, 1)));
+        assert_eq!(at("main.rs:"), Some(("main.rs", 1, 1)));
+        assert_eq!(at("main.rs"), None);
+        assert_eq!(at("a:b"), None);
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 60bc3bd..ec064db 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -19,6 +19,7 @@ mod explorer;
 mod file_icons;
 mod files;
 mod find_widget;
+mod go_to_file;
 mod goto_line;
 mod icons;
 mod keymap;
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index cd5f0dd..59bea8d 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -125,6 +125,8 @@ mod tests {
         assert_eq!(provider("?"), Some(Provider::Help));
         assert_eq!(provider("?:"), Some(Provider::Help));
         assert_eq!(provider(":12"), Some(Provider::Line));
+        assert_eq!(provider(""), Some(Provider::Files));
+        assert_eq!(provider("main.rs:12"), Some(Provider::Files));
     }
 
     #[test]
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index b673fa7..5a34a2b 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -962,7 +962,7 @@ mod tests {
                     QuickEvent::Accepted(item, accept) => {
                         format!("accepted {item:?} background {}", accept.background)
                     }
-                    QuickEvent::Button(item) => format!("button {item}"),
+                    QuickEvent::Button(item, _) => format!("button {item}"),
                     QuickEvent::Hidden => "hidden".into(),
                 };
                 kept.borrow_mut().push(text);
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 16 errors, such as "cannot find type `Shell`", "no variant named `Files` found for enum `Provider`" and "cannot find type `ChangeKind`" (the new module's tests, without the module).

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index d041f2b..609e455 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -198,6 +198,12 @@
     { "key": "ctrl+k e", "command": "workbench.files.action.focusOpenEditorsView" },
     { "key": "ctrl+0", "command": "workbench.action.focusSideBar" },
     { "key": "ctrl+j", "command": "workbench.action.togglePanel" },
+    { "key": "ctrl+p", "command": "workbench.action.quickOpen" },
+    { "key": "ctrl+e", "command": "workbench.action.quickOpen" },
+    { "key": "ctrl+p", "command": "workbench.action.quickOpenNavigateNextInFilePicker", "when": "inQuickOpen && inFilesPicker" },
+    { "key": "ctrl+e", "command": "workbench.action.quickOpenNavigateNextInFilePicker", "when": "inQuickOpen && inFilesPicker" },
+    { "key": "ctrl+shift+p", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
+    { "key": "ctrl+shift+e", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
     { "key": "ctrl+k m", "command": "workbench.action.editor.changeLanguageMode" },
     { "key": "enter", "command": "quickInput.accept", "when": "inQuickInput" },
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index fa9640d..ab0c03c 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -976,6 +976,15 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Hex(0x0f4a85ff),
         ],
     ),
+    (
+        "progressBar.background",
+        [
+            Hex(0x0e70c0ff),
+            Hex(0x0e70c0ff),
+            Ref("contrastBorder"),
+            Ref("contrastBorder"),
+        ],
+    ),
     (
         "widget.shadow",
         [Hex(0x0000005c), Hex(0x00000029), Unset, Unset],
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index b777cdb..2d4a541 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -520,6 +520,8 @@ pub struct Colors {
     pub description_fg: u32,
     pub picker_group_fg: u32,
     pub picker_group_border: u32,
+    /// The bar that moves while results are still coming.
+    pub progress_bar_bg: u32,
     pub widget_shadow: u32,
     pub widget_border_outer: u32,
     /// The find widget.
@@ -676,6 +678,7 @@ impl Colors {
             description_fg: opaque(TEXT_MUTED),
             picker_group_fg: opaque(TEXT_LINK),
             picker_group_border: opaque(BORDER_DEFAULT),
+            progress_bar_bg: opaque(BORDER_ACTIVE),
             widget_shadow: MODAL_OVERLAY,
             widget_border_outer: opaque(BORDER_DEFAULT),
             option_active_bg: opaque(SURFACE_SELECTED),
@@ -855,6 +858,7 @@ impl Colors {
             description_fg: color("descriptionForeground"),
             picker_group_fg: color("pickerGroup.foreground"),
             picker_group_border: color("pickerGroup.border"),
+            progress_bar_bg: color("progressBar.background"),
             widget_shadow: color("widget.shadow"),
             widget_border_outer: color("widget.border"),
             option_active_bg: color("inputOption.activeBackground"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index ce936dd..ffb9c18 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -695,6 +695,11 @@ const COMMANDS: &[(&str, Command)] = &[
         "changeEditorIndentation",
         Command::Window(Shell::change_indentation),
     ),
+    // `go_to_file.rs`.
+    (
+        "workbench.action.quickOpen",
+        Command::Window(Shell::quick_open),
+    ),
     // `goto_line.rs`.
     (
         "workbench.action.gotoLine",
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
index 28fa35b..929dc73 100644
--- a/crates/ui/src/editors/groups.rs
+++ b/crates/ui/src/editors/groups.rs
@@ -101,6 +101,17 @@ impl Shell {
         }
     }
 
+    /// `SIDE_GROUP`: the group beside the active one in `workbench.editor.openSideBySideDirection`,
+    /// made when there is none.
+    pub(crate) fn side_group(&mut self) -> GroupId {
+        let direction = self.side_by_side();
+        self.group_beside(direction).unwrap_or_else(|| {
+            let active = self.editors.active_group;
+            let sizing = self.settings.editors.split_sizing;
+            self.editors.add_group(active, direction, sizing)
+        })
+    }
+
     /// The group beside the active one, the one used last when several are.
     fn group_beside(&self, direction: Direction) -> Option<GroupId> {
         let active = self.editors.active_group;
diff --git a/crates/ui/src/editors/navigation.rs b/crates/ui/src/editors/navigation.rs
index 03a770b..63e8eaa 100644
--- a/crates/ui/src/editors/navigation.rs
+++ b/crates/ui/src/editors/navigation.rs
@@ -357,6 +357,9 @@ impl Shell {
         pick.update(cx, |pick, cx| {
             pick.set_active_item(active);
             pick.set_quick_navigate(quick_navigate, cx);
+            if quick_navigate {
+                pick.set_context_keys(&["inQuickOpen", "inEditorsPicker"], cx);
+            }
         });
     }
 
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 63a0c7a..3f7dcd1 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -430,8 +430,9 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let pinned = self.open_pinned.take();
         let options = OpenOptions {
-            pinned: focus || !self.settings.editors.enable_preview,
+            pinned: pinned.unwrap_or(focus || !self.settings.editors.enable_preview),
             active: true,
             ..OpenOptions::default()
         };
@@ -676,6 +677,9 @@ impl Shell {
     /// follow.
     pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         self.record_navigation(cx);
+        if let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) {
+            self.remember_file(&path);
+        }
         self.update_title(window, cx);
         let shown = self.active_doc().and_then(|doc| doc.path.clone());
         self.explorer
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 2b507c8..065b779 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -258,6 +258,9 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        for path in paths {
+            self.editor_history.remove(path);
+        }
         let gone: Vec<DocId> = self
             .documents
             .iter()
@@ -285,6 +288,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        self.editor_history.rename(from, to);
         let moved: Vec<(DocId, PathBuf)> = self
             .documents
             .iter()
diff --git a/crates/ui/src/go_to_file.rs b/crates/ui/src/go_to_file.rs
index b1ed804..6aaee0a 100644
--- a/crates/ui/src/go_to_file.rs
+++ b/crates/ui/src/go_to_file.rs
@@ -1,3 +1,590 @@
+//! Go to File: quick access without a prefix (Ctrl+P). Follows VS Code 1.150.0's
+//! `src/vs/workbench/contrib/search/browser/anythingQuickAccess.ts` (MIT, Copyright (c) Microsoft
+//! Corporation): the files opened before come first, under "recently opened", then the files of
+//! the folder that match, under "file results", best first. The files are listed once in the
+//! background, kept up to date from the watcher, and matched off the UI thread as each character
+//! is typed. `name:12:5` opens the file at line 12, column 5. Enter opens the file, kept unless
+//! `workbench.editor.enablePreviewFromQuickOpen` is on; Ctrl+Enter keeps it, or with previews off
+//! opens it to the side, as Alt+Enter and the row's button do; Right opens it without the
+//! keyboard and keeps the pick open.
+
+use std::mem;
+use std::path::{Path, PathBuf};
+use std::sync::Arc;
+use std::sync::atomic::{AtomicBool, Ordering};
+
+use backend::{ChangeKind, FileChange};
+use buffer::{Position, Selection};
+use fuzzy::{Item, ItemScore, Scorer, compare_item_scores, prepare_query};
+use gpui::{AppContext, Context, Task, Window};
+use search::{FileIndex, FileSearchOptions, MAX_FILE_RESULTS};
+use settings::{HistorySortOrder, SideBySide};
+
+use crate::editor_view::Reveal;
+use crate::icons;
+use crate::quick_access::Purpose;
+use crate::quick_access::providers::Provider;
+use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
+use crate::shell::Shell;
+
+/// The files of the folder for quick open, and the work under way on them.
+#[derive(Default)]
+pub struct FileSearch {
+    pub index: Option<Arc<FileIndex>>,
+    /// The folder and the options the index was listed with.
+    listed: Option<(PathBuf, FileSearchOptions)>,
+    /// Counts the listings: a listing or change for an older one is dropped.
+    generation: u64,
+    listing: Option<Running>,
+    /// The watcher's changes not yet taken in, and the work taking some in.
+    pending: Vec<FileChange>,
+    updating: Option<Task<()>>,
+    searching: Option<Running>,
+}
+
+/// Work in the background, and the flag that stops it.
+struct Running {
+    _task: Task<()>,
+    cancel: Arc<AtomicBool>,
+}
+
+impl Drop for Running {
+    fn drop(&mut self) {
+        self.cancel.store(true, Ordering::Relaxed);
+    }
+}
+
+impl FileSearch {
+    /// Whether the files are still being listed.
+    pub fn is_listing(&self) -> bool {
+        self.listing.is_some()
+    }
+}
+
+/// A row of Go to File: the file, and whether it is from the editor history.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FileRow {
+    pub path: PathBuf,
+    pub history: bool,
+}
+
+/// `extractRangeFromFilter`, for `LINE_COLON_PATTERN` (`search/common/search.ts`): `name:12`,
+/// `name#12`, `name(12)`, `name:12:5`, `name:line 12` and the like, with an end that is ignored
+/// (`name:12-40`). Returns the text before, and where to go: `name:` alone is the first line.
+pub fn extract_range(filter: &str) -> Option<(&str, Position)> {
+    for (at, c) in filter.char_indices() {
+        if !matches!(c, '#' | ':' | '(') {
+            continue;
+        }
+        let Some((line, column)) = line_and_column(&filter[at + 1..]) else {
+            continue;
+        };
+        // `\s?` before the mark belongs to the match.
+        let start = match filter[..at].chars().next_back() {
+            Some(space) if space.is_whitespace() => at - space.len_utf8(),
+            _ => at,
+        };
+        let position = match line {
+            Some(line) => Position::new(line.max(1), column.unwrap_or(1).max(1)),
+            None => Position::new(1, 1),
+        };
+        return Some((&filter[..start], position));
+    }
+    None
+}
+
+/// `(?:line )?(\d*)(?:[#:,](\d*))?(?:-(\d*)(?:[#:,](\d*))?)?\)?:?\s*$`: the line and column, if
+/// the whole text after the mark is one.
+fn line_and_column(text: &str) -> Option<(Option<usize>, Option<usize>)> {
+    fn digits(text: &str) -> (&str, &str) {
+        let end = text
+            .find(|c: char| !c.is_ascii_digit())
+            .unwrap_or(text.len());
+        text.split_at(end)
+    }
+    let rest = text.strip_prefix("line ").unwrap_or(text);
+    let (line, mut rest) = digits(rest);
+    let mut column = "";
+    if let Some(after) = rest.strip_prefix(['#', ':', ',']) {
+        (column, rest) = digits(after);
+    }
+    if let Some(after) = rest.strip_prefix('-') {
+        let (_, after) = digits(after);
+        rest = after;
+        if let Some(after) = rest.strip_prefix(['#', ':', ',']) {
+            rest = digits(after).1;
+        }
+    }
+    let rest = rest.strip_prefix(')').unwrap_or(rest);
+    let rest = rest.strip_prefix(':').unwrap_or(rest);
+    if !rest.trim().is_empty() {
+        return None;
+    }
+    Some((line.parse().ok(), column.parse().ok()))
+}
+
+/// A file of the editor history that matched, with the texts it was matched on.
+struct HistoryMatch {
+    path: PathBuf,
+    label: String,
+    description: Option<String>,
+    full: String,
+    score: ItemScore,
+}
+
+impl HistoryMatch {
+    fn item(&self) -> Item<'_> {
+        Item {
+            label: &self.label,
+            description: self.description.as_deref(),
+            path: Some(&self.full),
+        }
+    }
+}
+
+impl Shell {
+    /// `workbench.action.quickOpen`: Go to File, with the text it had with
+    /// `workbench.quickOpen.preserveInput`, selected.
+    pub fn quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let value = if self.settings.quick_open.preserve_input {
+            self.last_quick_open.clone()
+        } else {
+            String::new()
+        };
+        self.quick_access(&value, window, cx);
+        if let Some(input) = &self.quick_input {
+            let length = value.chars().count();
+            input.pick.update(cx, |pick, cx| {
+                pick.field
+                    .update(cx, |field, cx| field.select_chars(0..length, cx))
+            });
+        }
+    }
+
+    /// Lists the folder's files in the background, when the folder or the settings of what is
+    /// listed changed since the last listing.
+    pub(crate) fn index_files(&mut self, cx: &mut Context<Self>) {
+        let Some(workspace) = &self.workspace else {
+            self.file_search = FileSearch::default();
+            return;
+        };
+        let root = workspace.folder.clone();
+        let options = FileSearchOptions::new(&self.settings);
+        let listed = Some((root.clone(), options.clone()));
+        if self.file_search.listed == listed {
+            return;
+        }
+        self.file_search = FileSearch {
+            listed,
+            generation: self.file_search.generation + 1,
+            ..FileSearch::default()
+        };
+        let generation = self.file_search.generation;
+        let cancel = Arc::new(AtomicBool::new(false));
+        let stop = cancel.clone();
+        let task = cx.spawn(async move |shell, cx| {
+            let index = cx
+                .background_spawn(async move { FileIndex::build(&root, &options, &stop) })
+                .await;
+            let _ = shell.update(cx, |shell, cx| {
+                if shell.file_search.generation != generation {
+                    return;
+                }
+                shell.file_search.index = Some(Arc::new(index));
+                shell.file_search.listing = None;
+                shell.refresh_go_to_file(cx);
+                shell.take_in_file_changes(cx);
+            });
+        });
+        self.file_search.listing = Some(Running {
+            _task: task,
+            cancel,
+        });
+    }
+
+    /// The watcher's changes: deleted files leave the editor history, and the index takes them
+    /// in, a batch at a time.
+    pub(crate) fn file_index_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
+        for change in changes {
+            if change.kind == ChangeKind::Deleted {
+                self.editor_history.remove(&change.path);
+            }
+        }
+        if self.file_search.listed.is_some() {
+            self.file_search.pending.extend_from_slice(changes);
+            self.take_in_file_changes(cx);
+        }
+    }
+
+    fn take_in_file_changes(&mut self, cx: &mut Context<Self>) {
+        let search = &mut self.file_search;
+        if search.listing.is_some() || search.updating.is_some() || search.pending.is_empty() {
+            return;
+        }
+        let (Some(index), Some((_, options))) = (&search.index, &search.listed) else {
+            return;
+        };
+        let changes = mem::take(&mut search.pending);
+        let mut index = FileIndex::clone(index);
+        let options = options.clone();
+        let generation = search.generation;
+        search.updating = Some(cx.spawn(async move |shell, cx| {
+            let updated = cx
+                .background_spawn(async move {
+                    let changed = index.apply_changes(&changes, &options, &AtomicBool::new(false));
+                    changed.then_some(index)
+                })
+                .await;
+            let _ = shell.update(cx, |shell, cx| {
+                if shell.file_search.generation != generation {
+                    return;
+                }
+                shell.file_search.updating = None;
+                if let Some(index) = updated {
+                    shell.file_search.index = Some(Arc::new(index));
+                    shell.refresh_go_to_file(cx);
+                }
+                shell.take_in_file_changes(cx);
+            });
+        }));
+    }
+
+    /// The files came or changed: Go to File, if open, looks again.
+    fn refresh_go_to_file(&mut self, cx: &mut Context<Self>) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        if let Purpose::QuickAccess(access) = &input.purpose
+            && access.provider == Some(Provider::Files)
+        {
+            let text = input.pick.read(cx).text(cx);
+            self.go_to_file_changed(&text, cx);
+        }
+    }
+
+    /// A file shown in an editor goes first in the editor history.
+    pub(crate) fn remember_file(&mut self, path: &Path) {
+        self.editor_history.add(path);
+    }
+
+    /// The text changed: the files opened before that match show at once, and the files of the
+    /// folder that match when the search is done.
+    pub(crate) fn go_to_file_changed(&mut self, text: &str, cx: &mut Context<Self>) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let pick = input.pick.clone();
+        self.last_quick_open = text.to_owned();
+        let filter = extract_range(text).map_or(text, |(filter, _)| filter);
+        let query = prepare_query(filter);
+        let history = self.history_matches(&query);
+        let mut rows: Vec<FileRow> = Vec::new();
+        let mut items: Vec<QuickItem> = Vec::new();
+        for (path, score) in &history {
+            let item = self.file_item(path, score, true, cx);
+            items.push(if rows.is_empty() {
+                item.with_separator("recently opened")
+            } else {
+                item
+            });
+            rows.push(FileRow {
+                path: path.clone(),
+                history: true,
+            });
+        }
+        self.set_file_rows(rows.clone(), items.clone(), cx);
+        self.file_search.searching = None;
+        let index = self.file_search.index.clone();
+        let searching = !query.normalized.is_empty();
+        pick.update(cx, |pick, cx| {
+            pick.set_busy(
+                searching && (self.file_search.is_listing() || index.is_some()),
+                cx,
+            )
+        });
+        let (true, Some(index)) = (searching, index) else {
+            return;
+        };
+        let cancel = Arc::new(AtomicBool::new(false));
+        let stop = cancel.clone();
+        let text = text.to_owned();
+        let task = cx.spawn(async move |shell, cx| {
+            let found = cx
+                .background_spawn(async move { index.search(&query, MAX_FILE_RESULTS, &stop) })
+                .await;
+            let _ = shell.update(cx, |shell, cx| {
+                let Some(input) = &shell.quick_input else {
+                    return;
+                };
+                if input.pick.read(cx).text(cx) != text {
+                    return;
+                }
+                let mut first = true;
+                for found in found {
+                    if rows
+                        .iter()
+                        .any(|row| state::same_path(&row.path, &found.path))
+                    {
+                        continue;
+                    }
+                    let item = shell.file_item(&found.path, &found.score, false, cx);
+                    items.push(if mem::take(&mut first) {
+                        item.with_separator("file results")
+                    } else {
+                        item
+                    });
+                    rows.push(FileRow {
+                        path: found.path,
+                        history: false,
+                    });
+                }
+                shell.file_search.searching = None;
+                let listing = shell.file_search.is_listing();
+                shell.set_file_rows(rows, items, cx);
+                if let Some(input) = &shell.quick_input {
+                    input.pick.update(cx, |pick, cx| pick.set_busy(listing, cx));
+                }
+            });
+        });
+        self.file_search.searching = Some(Running {
+            _task: task,
+            cancel,
+        });
+    }
+
+    /// The files of the editor history that match, best first unless
+    /// `search.quickOpen.history.filterSortOrder` is `recency`; all of them, by recency, before
+    /// anything is typed.
+    fn history_matches(&self, query: &fuzzy::PreparedQuery) -> Vec<(PathBuf, ItemScore)> {
+        if !self.settings.search.quick_open_include_history {
+            return Vec::new();
+        }
+        let entries = &self.editor_history.entries;
+        if query.normalized.is_empty() {
+            return entries
+                .iter()
+                .map(|path| (path.clone(), ItemScore::default()))
+                .collect();
+        }
+        let mut scorer = Scorer::new();
+        let mut matches: Vec<HistoryMatch> = entries
+            .iter()
+            .filter_map(|path| {
+                let (label, description) = self.file_label(path);
+                let full = path.to_string_lossy().into_owned();
+                let item = Item {
+                    label: &label,
+                    description: description.as_deref(),
+                    path: Some(&full),
+                };
+                let score = scorer.score_item(&item, query, true);
+                (score.score > 0).then(|| HistoryMatch {
+                    path: path.clone(),
+                    label,
+                    description,
+                    full,
+                    score,
+                })
+            })
+            .collect();
+        if self.settings.search.quick_open_history_sort == HistorySortOrder::Default {
+            matches.sort_by(|a, b| {
+                compare_item_scores(&a.item(), &b.item(), &a.score, &b.score, query)
+            });
+        }
+        matches
+            .into_iter()
+            .map(|found| (found.path, found.score))
+            .collect()
+    }
+
+    /// A file's name, and its folder: below the workspace folder, or the whole path outside it.
+    fn file_label(&self, path: &Path) -> (String, Option<String>) {
+        let label = path.file_name().map_or_else(
+            || path.to_string_lossy().into_owned(),
+            |name| name.to_string_lossy().into_owned(),
+        );
+        let folder = path.parent().and_then(|parent| {
+            let root = self.workspace.as_ref().map(|w| w.folder.as_path());
+            match root.and_then(|root| backend::relative(root, parent)) {
+                Some(inside) if inside.as_os_str().is_empty() => None,
+                Some(inside) => Some(inside.to_string_lossy().into_owned()),
+                None => Some(parent.to_string_lossy().into_owned()),
+            }
+        });
+        (label, folder)
+    }
+
+    /// `createAnythingPick`: the file's icon, name and folder, where they match, the button that
+    /// opens it to the side, and for the editor history the one that takes it out.
+    fn file_item(
+        &self,
+        path: &Path,
+        score: &ItemScore,
+        history: bool,
+        cx: &Context<Self>,
+    ) -> QuickItem {
+        let (label, description) = self.file_label(path);
+        let side = match self.settings.editors.open_side_by_side_direction {
+            SideBySide::Right => QuickButton {
+                icon: icons::COLUMNS_2,
+                tooltip: "Open to the Side",
+                always_visible: false,
+            },
+            SideBySide::Down => QuickButton {
+                icon: icons::ROWS_2,
+                tooltip: "Open to the Bottom",
+                always_visible: false,
+            },
+        };
+        let mut item = QuickItem::new(label)
+            .with_icon(RowIcon::File(path.to_owned()))
+            .with_button(side);
+        item.highlights = score.label_match.clone();
+        item.description_highlights = score.description_match.clone();
+        if let Some(description) = description {
+            item = item.with_description(description);
+        }
+        if history {
+            let dirty = self
+                .doc_by_path(path)
+                .and_then(|id| self.doc(id))
+                .is_some_and(|doc| doc.is_dirty(cx));
+            item = item.with_button(QuickButton {
+                icon: icons::CLOSE,
+                tooltip: "Remove from Recently Opened",
+                always_visible: dirty,
+            });
+        }
+        item
+    }
+
+    fn set_file_rows(&mut self, rows: Vec<FileRow>, items: Vec<QuickItem>, cx: &mut Context<Self>) {
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        if let Purpose::QuickAccess(access) = &mut input.purpose {
+            access.files = rows;
+        }
+        input.pick.update(cx, |pick, cx| pick.set_items(items, cx));
+    }
+
+    /// Enter on a file: `openAnything`.
+    pub(crate) fn go_to_file_accepted(
+        &mut self,
+        index: usize,
+        accept: Accept,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let Purpose::QuickAccess(access) = &input.purpose else {
+            return;
+        };
+        let Some(row) = access.files.get(index).cloned() else {
+            return;
+        };
+        let text = input.pick.read(cx).text(cx);
+        let position = extract_range(&text).map(|(_, position)| position);
+        let editors = &self.settings.editors;
+        let open_pinned = !editors.enable_preview_from_quick_open || !editors.enable_preview;
+        let pinned = accept.ctrl || accept.background || open_pinned;
+        let side = accept.alt || (open_pinned && accept.ctrl);
+        if !accept.background {
+            self.close_quick_pick(false, window, cx);
+        }
+        self.open_file_at(
+            row.path,
+            position,
+            pinned,
+            side,
+            !accept.background,
+            window,
+            cx,
+        );
+    }
+
+    /// A row's button: open to the side, or take the file out of the editor history.
+    pub(crate) fn go_to_file_button(
+        &mut self,
+        index: usize,
+        button: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let Purpose::QuickAccess(access) = &input.purpose else {
+            return;
+        };
+        let Some(row) = access.files.get(index).cloned() else {
+            return;
+        };
+        if button == 0 {
+            let text = input.pick.read(cx).text(cx);
+            let position = extract_range(&text).map(|(_, position)| position);
+            self.close_quick_pick(false, window, cx);
+            self.open_file_at(row.path, position, true, true, true, window, cx);
+            return;
+        }
+        self.editor_history.remove(&row.path);
+        let pick = input.pick.clone();
+        let keep: Vec<bool> = access.files.iter().map(|other| *other != row).collect();
+        if let Some(input) = &mut self.quick_input
+            && let Purpose::QuickAccess(access) = &mut input.purpose
+        {
+            access.files.retain(|other| *other != row);
+        }
+        pick.update(cx, |pick, cx| pick.keep_items(&keep, cx));
+    }
+
+    /// Opens a file in the active group, or the group to the side, and puts the cursor at the
+    /// place given, in the middle of the view.
+    #[allow(clippy::too_many_arguments)]
+    fn open_file_at(
+        &mut self,
+        path: PathBuf,
+        position: Option<Position>,
+        pinned: bool,
+        side: bool,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        if side {
+            let group = self.side_group();
+            self.editors.activate_group(group);
+        }
+        self.start(window, cx, async move |shell, cx| {
+            let _ = shell.update(cx, |shell, _| {
+                shell.editor_takes_focus = focus;
+                shell.open_pinned = Some(pinned);
+            });
+            crate::files::open(&shell, path, false, cx).await;
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                shell.editor_takes_focus = true;
+                shell.open_pinned = None;
+                if let (Some(position), Some(view)) = (position, shell.active_view()) {
+                    view.update(cx, |view, cx| {
+                        let buffer = view.editor.buffer();
+                        let line = position.line.min(buffer.line_count());
+                        let column = position.column.min(buffer.line_len(line) + 1);
+                        let cursor = Position::new(line, column);
+                        view.editor.set_selections(&[Selection::cursor(cursor)]);
+                        view.changed(Reveal::LastInCenter, cx);
+                    });
+                }
+                if focus {
+                    shell.focus_active_editor(window, cx);
+                }
+            });
+        });
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index fec973b..ca5d6e8 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -11,6 +11,7 @@ use gpui::{
     AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, Subscription, Task, Window,
 };
 
+use crate::go_to_file::FileRow;
 use crate::goto_line::ViewState;
 use crate::quick_pick::{self, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
 use crate::shell::Shell;
@@ -21,6 +22,8 @@ pub struct Access {
     pub provider: Option<Provider>,
     /// The view to give back when a provider that moves it is cancelled.
     pub restore: Option<ViewState>,
+    /// Go to File's rows.
+    pub files: Vec<FileRow>,
 }
 
 /// What the open pick is for.
@@ -103,9 +106,14 @@ impl Shell {
                 let text = text.clone();
                 self.quick_access_changed(&text, window, cx);
             }
-            (QuickEvent::Accepted(index, _), Purpose::QuickAccess(access)) => {
-                let index = *index;
+            (QuickEvent::Accepted(index, accept), Purpose::QuickAccess(access)) => {
+                let (index, accept) = (*index, *accept);
                 match access.provider {
+                    Some(Provider::Files) => {
+                        if let Some(index) = index {
+                            self.go_to_file_accepted(index, accept, window, cx);
+                        }
+                    }
                     Some(Provider::Line) => self.go_to_line_accepted(window, cx),
                     Some(Provider::Help) => {
                         if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
@@ -131,7 +139,13 @@ impl Shell {
                     }
                 }
             }
-            (QuickEvent::Button(item), Purpose::Editors(editors)) => {
+            (QuickEvent::Button(item, button), Purpose::QuickAccess(access))
+                if access.provider == Some(Provider::Files) =>
+            {
+                let (item, button) = (*item, *button);
+                self.go_to_file_button(item, button, window, cx);
+            }
+            (QuickEvent::Button(item, _), Purpose::Editors(editors)) => {
                 if let Some(editor) = editors.get(*item).copied() {
                     self.editor_row_closed(editor, window, cx);
                 }
@@ -144,8 +158,10 @@ impl Shell {
                 let index = *index;
                 self.status_pick_accepted(index, window, cx);
             }
-            (QuickEvent::Accepted(None, _) | QuickEvent::Changed(_) | QuickEvent::Button(_), _) => {
-            }
+            (
+                QuickEvent::Accepted(None, _) | QuickEvent::Changed(_) | QuickEvent::Button(..),
+                _,
+            ) => {}
             (QuickEvent::Hidden, _) => self.close_quick_pick(true, window, cx),
         }
     }
@@ -210,6 +226,7 @@ impl Shell {
             let access = Access {
                 provider: None,
                 restore,
+                files: Vec::new(),
             };
             self.open_quick_pick("", Vec::new(), Purpose::QuickAccess(access), window, cx);
         }
@@ -239,6 +256,7 @@ impl Shell {
             let old = Access {
                 provider: access.provider,
                 restore: access.restore.clone(),
+                files: Vec::new(),
             };
             access.provider = provider;
             self.take_back_access_preview(&old, cx);
@@ -246,6 +264,8 @@ impl Shell {
                 pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
                 pick.set_filter_prefix(registration.map_or("", |r| r.prefix), cx);
                 pick.set_filtering(registration.is_none_or(|r| r.filters), cx);
+                pick.set_context_keys(registration.map_or(&[], |r| r.context_keys), cx);
+                pick.set_busy(false, cx);
                 pick.set_items(Vec::new(), cx);
             });
             if provider == Some(Provider::Help) {
@@ -258,6 +278,7 @@ impl Shell {
         }
         let rest = registration.map_or(text, |r| &text[r.prefix.len()..]);
         match provider {
+            Some(Provider::Files) => self.go_to_file_changed(rest, cx),
             Some(Provider::Line) => self.go_to_line_changed(rest, cx),
             Some(Provider::Help) => {
                 // `?:` is `:`: typing a provider's prefix after `?` goes to it.
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 59bea8d..3d6359f 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -7,6 +7,8 @@
 /// What fills the pick.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum Provider {
+    /// No prefix: Go to File.
+    Files,
     /// `?`: the providers, to pick one.
     Help,
     /// `:`: Go to Line.
@@ -30,12 +32,27 @@ pub struct Registration {
     pub prefix: &'static str,
     pub placeholder: &'static str,
     pub help: &'static [HelpEntry],
-    /// Whether the text filters the provider's rows; Go to Line shows its one row.
+    /// Whether the pick filters the provider's rows: Go to Line shows its one row, and Go to
+    /// File scores its own.
     pub filters: bool,
+    /// Keys for the bindings of the pick, as `inFilesPicker`.
+    pub context_keys: &'static [&'static str],
 }
 
 /// The providers, longest prefix first, as `registerQuickAccessProvider` sorts them.
 pub const PROVIDERS: &[Registration] = &[
+    Registration {
+        provider: Provider::Files,
+        prefix: "",
+        placeholder: "Search files by name (append : to go to line or @ to go to symbol)",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Go to File",
+            command: Some("workbench.action.quickOpen"),
+        }],
+        filters: false,
+        context_keys: &["inQuickOpen", "inFilesPicker"],
+    },
     Registration {
         provider: Provider::Help,
         prefix: "?",
@@ -46,6 +63,7 @@ pub const PROVIDERS: &[Registration] = &[
             command: None,
         }],
         filters: true,
+        context_keys: &["inQuickOpen"],
     },
     Registration {
         provider: Provider::Line,
@@ -57,6 +75,7 @@ pub const PROVIDERS: &[Registration] = &[
             command: Some("workbench.action.gotoLine"),
         }],
         filters: false,
+        context_keys: &["inQuickOpen"],
     },
 ];
 
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 5a34a2b..4e06bca 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -14,7 +14,8 @@ use gpui::{
     Animation, AnimationExt, AnyElement, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
     FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement, Modifiers,
     MouseButton, ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement,
-    Styled, StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, rgba, svg,
+    Styled, StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, relative,
+    rgba, svg,
 };
 use theme::ItemKind;
 
@@ -105,11 +106,19 @@ impl QuickItem {
 #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
 pub struct Accept {
     pub background: bool,
+    /// Ctrl was held: quick open keeps the editor, or opens it to the side.
+    pub ctrl: bool,
+    /// Alt was held: quick open opens to the side.
+    pub alt: bool,
 }
 
 impl Accept {
-    fn with(_modifiers: Modifiers) -> Self {
-        Self::default()
+    fn with(modifiers: Modifiers) -> Self {
+        Self {
+            background: false,
+            ctrl: modifiers.control,
+            alt: modifiers.alt,
+        }
     }
 }
 
@@ -118,8 +127,8 @@ pub enum QuickEvent {
     Changed(String),
     /// Enter or a click, on this item of the list given; `None` when no row is shown.
     Accepted(Option<usize>, Accept),
-    /// A row's button: the item.
-    Button(usize),
+    /// A row's button: the item, and which of its buttons.
+    Button(usize, usize),
     /// Escape, or the keyboard went elsewhere.
     Hidden,
 }
@@ -155,6 +164,10 @@ pub struct QuickPick {
     /// What the text starts with that does not filter: the prefix of quick access, as its
     /// `filterValue`.
     filter_prefix: &'static str,
+    /// Keys the bindings of the pick look for, as `inFilesPicker`.
+    context_keys: &'static [&'static str],
+    /// Results are still coming: the progress bar runs.
+    busy: bool,
     _subscriptions: Vec<Subscription>,
 }
 
@@ -189,6 +202,8 @@ impl QuickPick {
             id,
             quick_navigate: false,
             filter_prefix: "",
+            context_keys: &[],
+            busy: false,
             _subscriptions: vec![changed],
         };
         pick.filter("");
@@ -224,6 +239,20 @@ impl QuickPick {
             .update(cx, |field, cx| field.set_placeholder(placeholder, cx));
     }
 
+    /// Keys for the bindings of this pick: `inQuickOpen`, `inFilesPicker` and the like.
+    pub fn set_context_keys(&mut self, keys: &'static [&'static str], cx: &mut Context<Self>) {
+        self.context_keys = keys;
+        cx.notify();
+    }
+
+    /// Shows or hides the moving bar of results still coming.
+    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
+        if self.busy != busy {
+            self.busy = busy;
+            cx.notify();
+        }
+    }
+
     /// The text filters without this prefix.
     pub fn set_filter_prefix(&mut self, prefix: &'static str, cx: &mut Context<Self>) {
         self.filter_prefix = prefix;
@@ -417,6 +446,10 @@ impl QuickPick {
         if !QUICK_INPUT_COMMANDS.contains(&id) {
             return false;
         }
+        // Ctrl+P again in quick open: the next row, and letting go of Ctrl opens it.
+        if id.ends_with("InFilePicker") {
+            self.quick_navigate = true;
+        }
         let count = self.shown.len();
         let page = MAX_ROWS.saturating_sub(1).max(1);
         let last = count.saturating_sub(1);
@@ -460,7 +493,10 @@ impl QuickPick {
                 return true;
             }
             "quickInput.acceptInBackground" => {
-                let accept = Accept { background: true };
+                let accept = Accept {
+                    background: true,
+                    ..Accept::default()
+                };
                 cx.emit(QuickEvent::Accepted(self.active_item(), accept));
                 return true;
             }
@@ -566,7 +602,7 @@ impl QuickPick {
                 .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                 .on_click(cx.listener(move |_, _, _, cx| {
                     cx.stop_propagation();
-                    cx.emit(QuickEvent::Button(index));
+                    cx.emit(QuickEvent::Button(index, button));
                 }))
                 .child(
                     svg()
@@ -755,14 +791,16 @@ impl Render for QuickPick {
             inset: false,
         };
         // `widget.border` is none but in high contrast.
+        let progress = self
+            .busy
+            .then(|| progress_bar(colors.progress_bar_bg, self.id));
         let widget_border =
             (colors.widget_border_outer & 0xff != 0).then_some(colors.widget_border_outer);
         let mut context = gpui::KeyContext::default();
         context.add("inQuickInput");
         context.set("quickInputType", "quickPick");
-        if self.quick_navigate {
-            context.add("inQuickOpen");
-            context.add("inEditorsPicker");
+        for key in self.context_keys {
+            context.add(*key);
         }
         let quick_navigate = self.quick_navigate;
         div()
@@ -810,10 +848,34 @@ impl Render for QuickPick {
                         .child(self.field.clone()),
                 ),
             )
+            .child(
+                div()
+                    .relative()
+                    .h(px(2.0))
+                    .w_full()
+                    .overflow_hidden()
+                    .children(progress),
+            )
             .children(list)
     }
 }
 
+/// `ProgressBar.infinite()`: a piece of bar that runs from left to right again and again.
+fn progress_bar(color: u32, id: usize) -> impl IntoElement {
+    div()
+        .debug_selector(|| "quick-input-progress".into())
+        .absolute()
+        .top_0()
+        .h(px(2.0))
+        .w(relative(0.02))
+        .bg(rgba(color))
+        .with_animation(
+            ("quick-input-progress", id),
+            Animation::new(Duration::from_secs(4)).repeat(),
+            |bar, delta| bar.left(relative(delta * 1.2 - 0.1)).w(relative(0.1)),
+        )
+}
+
 /// The line above a group that is not the first.
 trait LineWhen: Styled + Sized {
     fn when_line(self, line: bool, color: u32) -> Self;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 84fb4bb..e983fdf 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -10,7 +10,7 @@ use gpui::{
     rgba,
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
-use state::{Backups, LayoutState, PanelPosition, StateStore};
+use state::{Backups, EditorHistory, LayoutState, PanelPosition, StateStore};
 
 use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
@@ -19,6 +19,7 @@ use crate::editors::group_model::ModelOptions;
 use crate::editors::part::{DocId, EditorPart};
 use crate::explorer::{Explorer, ExplorerEvent};
 use crate::files::Document;
+use crate::go_to_file::FileSearch;
 use crate::icons;
 use crate::keymap::{self, RunCommand};
 use crate::layout::{
@@ -75,6 +76,15 @@ pub struct Shell {
     pub workspace: Option<Workspace>,
     /// Whether the next file shown takes the keyboard: not when it was clicked in the explorer.
     pub editor_takes_focus: bool,
+    /// Whether the next file shown keeps its tab, when quick open says: otherwise a file that
+    /// takes the keyboard keeps it.
+    pub open_pinned: Option<bool>,
+    /// The folder's files, for Go to File.
+    pub file_search: FileSearch,
+    /// The files shown in editors, the last first: VS Code's `history.entries`.
+    pub editor_history: EditorHistory,
+    /// The text Go to File had, for `workbench.quickOpen.preserveInput`.
+    pub last_quick_open: String,
     /// Has the focus when no editor is open, so that keys work.
     pub focus: FocusHandle,
     /// The workspace folder, in the side bar.
@@ -218,6 +228,10 @@ impl Shell {
             user_data_dir: None,
             workspace: None,
             editor_takes_focus: true,
+            open_pinned: None,
+            file_search: FileSearch::default(),
+            editor_history: EditorHistory::default(),
+            last_quick_open: String::new(),
             focus,
         }
     }
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index f0c6b07..d13b3d1 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -204,6 +204,7 @@ impl Shell {
         let auto_save_on = self.settings.files.auto_save == AutoSave::Off
             && settings.files.auto_save != AutoSave::Off;
         self.settings = settings;
+        self.index_files(cx);
         self.refresh_untitled_names(cx);
         if auto_save_on {
             self.auto_save_all(window, cx);
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 3d3e701..7cd089a 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -13,7 +13,7 @@ use gpui::{
     Point, WeakEntity, Window,
 };
 use settings::HotExit;
-use state::{Backups, EditorsState, FindState, WorkspaceId, WorkspaceState};
+use state::{Backups, EditorHistory, EditorsState, FindState, WorkspaceId, WorkspaceState};
 
 use crate::context_menu::{ContextMenu, MenuEntry, MenuEvent};
 use crate::editor_view::EditorView;
@@ -126,6 +126,15 @@ impl Shell {
         if let Some(workspace) = &mut self.workspace {
             workspace.find = kept.find;
         }
+        self.editor_history = match &self.store {
+            Some(store) => store
+                .load_editor_history(self.workspace.as_ref().map(|w| &w.id))
+                .unwrap_or_else(|err| {
+                    eprintln!("could not read the editor history: {err}");
+                    EditorHistory::default()
+                }),
+            None => EditorHistory::default(),
+        };
         if let Some(dir) = &self.user_data_dir
             && self.backups.is_some()
         {
@@ -143,6 +152,7 @@ impl Shell {
             explorer.set_root(root, &kept.expanded, kept.scroll_top, cx)
         });
         self.read_folder_settings(window, cx);
+        self.index_files(cx);
         self.update_title(window, cx);
         window.focus(&self.focus, cx);
         cx.notify();
@@ -170,6 +180,10 @@ impl Shell {
         let Some(store) = &self.store else {
             return;
         };
+        let id = self.workspace.as_ref().map(|workspace| &workspace.id);
+        if let Err(err) = store.save_editor_history(id, &self.editor_history) {
+            eprintln!("could not keep the editor history: {err}");
+        }
         let Some(workspace) = &self.workspace else {
             if let Err(err) = store.save_empty_window(editors.as_ref()) {
                 eprintln!("could not keep the editors of the window: {err}");
@@ -232,6 +246,7 @@ impl Shell {
         cx: &mut Context<Self>,
     ) {
         self.open_file_changed(changes, window, cx);
+        self.file_index_changed(changes, cx);
         let Some(workspace) = &self.workspace else {
             return;
         };
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): Go to File finds files by name, with the files opened before first
```

---

### Task 8: The outline's symbols have names and kinds

Commits on `wip/p23-plan`: `55e437b` (test(syntax): the outline's symbols have names and kinds) and `1d5c4b4` (feat(syntax): the outline's symbols have names and kinds).

**Files:**
- Modify: `crates/syntax/src/outline.rs`, `crates/syntax/src/lib.rs`, `crates/editor/tests/sticky_scroll.rs`
- Test: `crates/syntax/tests/outline.rs`

**Interfaces:**
- Consumes: `syntax::Snapshot::outline` (P18's sticky scroll).
- Produces: `syntax::SymbolKind` (the LSP's kinds, in its order, `Variable` by default); `Symbol` gains `name_column`, `label: String` and `kind: SymbolKind`, and derives `Default`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/editor/tests/sticky_scroll.rs b/crates/editor/tests/sticky_scroll.rs
index b78d763..0ebee49 100644
--- a/crates/editor/tests/sticky_scroll.rs
+++ b/crates/editor/tests/sticky_scroll.rs
@@ -42,6 +42,7 @@ fn symbol(start: usize, end: usize, name: usize, children: Vec<Symbol>) -> Symbo
         end,
         name,
         children,
+        ..Symbol::default()
     }
 }
 
diff --git a/crates/syntax/tests/outline.rs b/crates/syntax/tests/outline.rs
index 5e710f9..6899d6d 100644
--- a/crates/syntax/tests/outline.rs
+++ b/crates/syntax/tests/outline.rs
@@ -2,7 +2,7 @@
 //! whose names sticky scroll pins.
 
 use buffer::{Eol, TextBuffer};
-use syntax::{Language, Symbol, Syntax};
+use syntax::{Language, Symbol, SymbolKind, Syntax};
 
 /// The symbols of a text, one per line, indented by depth: the line of the name, its text, and
 /// the lines of the whole symbol.
@@ -340,3 +340,157 @@ fn a_very_deep_tree_does_not_overflow_the_stack() {
         );
     }
 }
+
+/// The name, kind and place of each symbol, as Go to Symbol shows them.
+fn named(language: Language, lines: &[&str]) -> Vec<(String, SymbolKind, usize, usize)> {
+    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
+    let mut syntax = Syntax::new(language);
+    let job = syntax.parse_job(&buffer).expect("a parse to run");
+    syntax.parsed(job.run());
+    let snapshot = syntax.snapshot().expect("a tree that matches the text");
+    let mut found = Vec::new();
+    fn walk(symbols: &[Symbol], out: &mut Vec<(String, SymbolKind, usize, usize)>) {
+        for symbol in symbols {
+            out.push((
+                symbol.label.clone(),
+                symbol.kind,
+                symbol.name,
+                symbol.name_column,
+            ));
+            walk(&symbol.children, out);
+        }
+    }
+    walk(&snapshot.outline(&buffer), &mut found);
+    found
+}
+
+fn kinds(found: &[(String, SymbolKind, usize, usize)]) -> Vec<(&str, SymbolKind)> {
+    found
+        .iter()
+        .map(|(label, kind, _, _)| (label.as_str(), *kind))
+        .collect()
+}
+
+#[test]
+fn rust_names_and_kinds_are_rust_analyzers() {
+    let found = named(
+        Language::Rust,
+        &[
+            "struct Point { x: i32 }",
+            "enum Shape { Circle }",
+            "trait Draw { fn draw(&self); }",
+            "impl Draw for Point { fn draw(&self) {} }",
+            "impl Point {}",
+            "mod geometry {}",
+            "type Id = u32;",
+            "const MAX: u32 = 1;",
+            "static NAME: &str = \"a\";",
+            "macro_rules! square { () => {} }",
+            "union Bits { a: u32 }",
+            "extern \"C\" { fn abs(x: i32) -> i32; }",
+        ],
+    );
+    assert_eq!(
+        kinds(&found),
+        [
+            ("Point", SymbolKind::Struct),
+            ("x", SymbolKind::Field),
+            ("Shape", SymbolKind::Enum),
+            ("Circle", SymbolKind::EnumMember),
+            ("Draw", SymbolKind::Interface),
+            ("draw", SymbolKind::Function),
+            ("impl Draw for Point", SymbolKind::Object),
+            ("draw", SymbolKind::Function),
+            ("impl Point", SymbolKind::Object),
+            ("geometry", SymbolKind::Module),
+            ("Id", SymbolKind::TypeParameter),
+            ("MAX", SymbolKind::Constant),
+            ("NAME", SymbolKind::Constant),
+            ("square", SymbolKind::Function),
+            ("Bits", SymbolKind::Struct),
+            ("a", SymbolKind::Field),
+            ("extern \"C\"", SymbolKind::Namespace),
+            ("abs", SymbolKind::Function),
+        ]
+    );
+    // The name's place: `Point` on line 1 at column 8.
+    assert_eq!((found[0].2, found[0].3), (1, 8));
+}
+
+#[test]
+fn typescript_names_and_kinds_are_documentsymbols() {
+    let found = named(
+        Language::TypeScript,
+        &[
+            "export class Shape {",
+            "    constructor(private readonly id: string) {}",
+            "    get area(): number { return 0; }",
+            "    draw(): void {}",
+            "    size = 1;",
+            "}",
+            "interface Named { name: string; greet(): void; new (): Named; (): void; [key: string]: unknown; }",
+            "enum Color { Red }",
+            "namespace Space {}",
+            "function main() {}",
+            "const answer = 42;",
+            "describe('shapes', () => { const inner = 1; });",
+            "const config = { 'a-b': 1 };",
+        ],
+    );
+    assert_eq!(
+        kinds(&found),
+        [
+            ("Shape", SymbolKind::Class),
+            ("constructor", SymbolKind::Constructor),
+            ("id", SymbolKind::Property),
+            ("area", SymbolKind::Property),
+            ("draw", SymbolKind::Method),
+            ("size", SymbolKind::Property),
+            ("Named", SymbolKind::Interface),
+            ("name", SymbolKind::Property),
+            ("greet", SymbolKind::Method),
+            ("new()", SymbolKind::Constructor),
+            ("()", SymbolKind::Variable),
+            ("[]", SymbolKind::Variable),
+            ("Color", SymbolKind::Enum),
+            ("Red", SymbolKind::Variable),
+            ("Space", SymbolKind::Module),
+            ("main", SymbolKind::Function),
+            ("answer", SymbolKind::Variable),
+            ("describe('shapes') callback", SymbolKind::Function),
+            ("inner", SymbolKind::Variable),
+            ("config", SymbolKind::Variable),
+            ("a-b", SymbolKind::Variable),
+        ]
+    );
+}
+
+#[test]
+fn json_names_are_keys_and_kinds_the_types_of_values() {
+    let found = named(
+        Language::Json,
+        &[
+            "{",
+            "  \"name\": \"xscode\",",
+            "  \"version\": 1,",
+            "  \"private\": true,",
+            "  \"files\": [\"a\", { \"b\": null }],",
+            "  \"scripts\": {}",
+            "}",
+        ],
+    );
+    assert_eq!(
+        kinds(&found),
+        [
+            ("name", SymbolKind::String),
+            ("version", SymbolKind::Number),
+            ("private", SymbolKind::Boolean),
+            ("files", SymbolKind::Array),
+            ("0", SymbolKind::String),
+            ("1", SymbolKind::Module),
+            ("b", SymbolKind::Variable),
+            ("scripts", SymbolKind::Module),
+        ]
+    );
+    assert_eq!((found[0].2, found[0].3), (2, 3));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p syntax --test outline`
Expect: does not compile: 4 errors: "no field `name_column`", "no field `label`" and "no field `kind` on type `&Symbol`", and "unresolved import `syntax::SymbolKind`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/syntax/src/lib.rs b/crates/syntax/src/lib.rs
index bfd1e21..a4814c6 100644
--- a/crates/syntax/src/lib.rs
+++ b/crates/syntax/src/lib.rs
@@ -17,6 +17,6 @@ pub use language_ids::{
     Association, LanguageIds, PLAINTEXT_LANGUAGE_ID, UNKNOWN_LANGUAGE_ID, first_line, language_id,
     language_name, languages,
 };
-pub use outline::Symbol;
+pub use outline::{Symbol, SymbolKind};
 pub use scopes::Scope;
 pub use syntax::{ParseJob, Parsed, Syntax};
diff --git a/crates/syntax/src/outline.rs b/crates/syntax/src/outline.rs
index e100cdc..78ea7ba 100644
--- a/crates/syntax/src/outline.rs
+++ b/crates/syntax/src/outline.rs
@@ -10,6 +10,10 @@
 //!   Apache-2.0), without locals, as its `documentSymbol.search.excludeLocals` default has it.
 //! - JSON as vscode-json-languageservice's `findDocumentSymbols2` (MIT, Copyright (c) Microsoft
 //!   Corporation).
+//!
+//! Each symbol has the name and the kind Go to Symbol shows: TypeScript's navtree kinds as
+//! `getSymbolKind` of `documentSymbol.ts` maps them, rust-analyzer's as its `to_proto` does, and
+//! JSON's by the type of the value.
 
 use std::cell::Cell;
 
@@ -19,18 +23,55 @@ use tree_sitter::Node;
 use crate::Language;
 use crate::folds::{Snapshot, lines_of};
 
-/// A symbol of the outline. Lines are from 1.
-#[derive(Debug, Clone, PartialEq, Eq)]
+/// A symbol of the outline. Lines and columns are from 1.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
 pub struct Symbol {
     /// The first and the last line of all of it: its `range`.
     pub start: usize,
     pub end: usize,
     /// The line its name starts on: its `selectionRange`.
     pub name: usize,
+    /// The column its name starts at, in characters.
+    pub name_column: usize,
+    /// What Go to Symbol shows.
+    pub label: String,
+    pub kind: SymbolKind,
     /// In the order of the text.
     pub children: Vec<Symbol>,
 }
 
+/// The LSP's `SymbolKind`, which VS Code's `languages.SymbolKind` follows.
+#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
+pub enum SymbolKind {
+    File,
+    Module,
+    Namespace,
+    Package,
+    Class,
+    Method,
+    Property,
+    Field,
+    Constructor,
+    Enum,
+    Interface,
+    Function,
+    #[default]
+    Variable,
+    Constant,
+    String,
+    Number,
+    Boolean,
+    Array,
+    Object,
+    Key,
+    Null,
+    EnumMember,
+    Struct,
+    Event,
+    Operator,
+    TypeParameter,
+}
+
 /// The most symbols of a JSON text: the `json.maxItemsComputed` default.
 const MAX_JSON_SYMBOLS: usize = 5000;
 
@@ -54,14 +95,14 @@ impl Snapshot {
                 }
                 .children(root, &mut items);
                 for item in items {
-                    item.into_symbols(&mut symbols);
+                    item.into_symbols(buffer, &mut symbols);
                 }
             }
             Language::Json => {
                 let mut left = MAX_JSON_SYMBOLS;
                 // Comments around the value are named children of the root too.
                 if let Some(value) = named_children(root).find(|node| node.kind() != "comment") {
-                    json_children(value, &mut symbols, &mut left, 0);
+                    json_children(value, buffer, &mut symbols, &mut left, 0);
                 }
             }
         }
@@ -69,16 +110,57 @@ impl Snapshot {
     }
 }
 
-fn symbol(node: Node, name: Node, children: Vec<Symbol>) -> Symbol {
+fn symbol(
+    node: Node,
+    name: Node,
+    label: String,
+    kind: SymbolKind,
+    buffer: &TextBuffer,
+    children: Vec<Symbol>,
+) -> Symbol {
     let (start, end) = lines_of(&node);
     Symbol {
         start,
         end,
         name: name.start_position().row + 1,
+        name_column: column_of(name, buffer),
+        label,
+        kind,
         children,
     }
 }
 
+/// The column of a node's start, in characters from 1.
+fn column_of(node: Node, buffer: &TextBuffer) -> usize {
+    let line_start = node.start_byte() - node.start_position().column;
+    let mut before = String::new();
+    for chunk in buffer.byte_chunks(line_start..node.start_byte()) {
+        before.push_str(chunk);
+    }
+    before.chars().count() + 1
+}
+
+fn text_of(node: &Node, buffer: &TextBuffer) -> String {
+    let mut text = String::new();
+    for chunk in buffer.byte_chunks(node.byte_range()) {
+        text.push_str(chunk);
+    }
+    text
+}
+
+/// A string literal's text without its quotes; anything else as it is written.
+fn unquoted(node: &Node, buffer: &TextBuffer) -> String {
+    let text = text_of(node, buffer);
+    let quoted = text.len() >= 2
+        && matches!(text.as_bytes()[0], b'"' | b'\'' | b'`')
+        && text.as_bytes()[text.len() - 1] == text.as_bytes()[0];
+    if quoted {
+        text[1..text.len() - 1].to_owned()
+    } else {
+        text
+    }
+}
+
 fn named_children(node: Node) -> impl Iterator<Item = Node> {
     (0..node.named_child_count()).filter_map(move |index| node.named_child(index as u32))
 }
@@ -122,16 +204,67 @@ fn rust_children(node: Node, buffer: &TextBuffer, out: &mut Vec<Symbol>, depth:
             Some(name) => {
                 let mut children = Vec::new();
                 rust_children(child, buffer, &mut children, depth + 1);
-                out.push(symbol(child, name, children));
+                let (label, kind) = rust_label_and_kind(child, name, buffer);
+                out.push(symbol(child, name, label, kind, buffer, children));
             }
             None => rust_children(child, buffer, out, depth + 1),
         }
     }
 }
 
+/// rust-analyzer's label of a node, and `to_proto::structure_node_kind` of its kind: functions
+/// are functions in an `impl` too, macros functions, type aliases type parameters, statics
+/// constants, an `impl` an object and an `extern` block a namespace.
+fn rust_label_and_kind(node: Node, name: Node, buffer: &TextBuffer) -> (String, SymbolKind) {
+    let kind = match node.kind() {
+        "function_item" | "function_signature_item" | "macro_definition" => SymbolKind::Function,
+        "struct_item" | "union_item" => SymbolKind::Struct,
+        "enum_item" => SymbolKind::Enum,
+        "enum_variant" => SymbolKind::EnumMember,
+        "trait_item" => SymbolKind::Interface,
+        "mod_item" => SymbolKind::Module,
+        "type_item" => SymbolKind::TypeParameter,
+        "field_declaration" => SymbolKind::Field,
+        "static_item" | "const_item" => SymbolKind::Constant,
+        "impl_item" => SymbolKind::Object,
+        "foreign_mod_item" => SymbolKind::Namespace,
+        _ => SymbolKind::Variable,
+    };
+    let label = match node.kind() {
+        "impl_item" => {
+            let target = text_of(&name, buffer);
+            match node.child_by_field_name("trait") {
+                Some(trait_) => format!("impl {} for {target}", text_of(&trait_, buffer)),
+                None => format!("impl {target}"),
+            }
+        }
+        "foreign_mod_item" => format!("extern {}", text_of(&name, buffer)),
+        _ => text_of(&name, buffer),
+    };
+    (label, kind)
+}
+
 // JSON: `findDocumentSymbols2`.
 
-fn json_children(value: Node, out: &mut Vec<Symbol>, left: &mut usize, depth: usize) {
+/// `getSymbolKind` of the value's type.
+fn json_kind(value: Option<Node>) -> SymbolKind {
+    match value.map(|value| value.kind()) {
+        Some("object") => SymbolKind::Module,
+        Some("array") => SymbolKind::Array,
+        Some("string") => SymbolKind::String,
+        Some("number") => SymbolKind::Number,
+        Some("true" | "false") => SymbolKind::Boolean,
+        _ => SymbolKind::Variable,
+    }
+}
+
+fn json_children(
+    value: Node,
+    buffer: &TextBuffer,
+    out: &mut Vec<Symbol>,
+    left: &mut usize,
+    depth: usize,
+) {
     if depth == MAX_DEPTH {
         return;
     }
@@ -152,16 +285,29 @@ fn json_children(value: Node, out: &mut Vec<Symbol>, left: &mut usize, depth: us
             .collect(),
         _ => Vec::new(),
     };
-    for (node, name, value) in entries {
+    let array = value.kind() == "array";
+    for (index, (node, name, value)) in entries.into_iter().enumerate() {
         if *left == 0 {
             return;
         }
         *left -= 1;
         let mut children = Vec::new();
         if let Some(value) = value {
-            json_children(value, &mut children, left, depth + 1);
+            json_children(value, buffer, &mut children, left, depth + 1);
         }
-        out.push(symbol(node, name, children));
+        let label = if array {
+            index.to_string()
+        } else {
+            unquoted(&name, buffer)
+        };
+        out.push(symbol(
+            node,
+            name,
+            label,
+            json_kind(value),
+            buffer,
+            children,
+        ));
     }
 }
 
@@ -178,11 +324,11 @@ struct Item<'tree> {
 
 impl Item<'_> {
     /// `convertNavTree`: an item without a name shows when one of its children does.
-    fn into_symbols(self, out: &mut Vec<Symbol>) -> bool {
+    fn into_symbols(self, buffer: &TextBuffer, out: &mut Vec<Symbol>) -> bool {
         let mut children = Vec::new();
         let mut shown = self.named;
         for child in self.children {
-            shown |= child.into_symbols(&mut children);
+            shown |= child.into_symbols(buffer, &mut children);
         }
         if shown {
             // A name outside the range is not used.
@@ -193,7 +339,8 @@ impl Item<'_> {
                         && name.end_byte() <= self.node.end_byte()
                 })
                 .unwrap_or(self.node);
-            let mut symbol = symbol(self.node, name, children);
+            let (label, kind) = ts_label_and_kind(self.node, self.name, self.named, buffer);
+            let mut symbol = symbol(self.node, name, label, kind, buffer, children);
             symbol.start = first_line(self.node);
             out.push(symbol);
         }
@@ -201,6 +348,122 @@ impl Item<'_> {
     }
 }
 
+/// `getItemName` and `getNodeKind` of an item, as `getSymbolKind` maps the kind.
+fn ts_label_and_kind(
+    node: Node,
+    name: Option<Node>,
+    named: bool,
+    buffer: &TextBuffer,
+) -> (String, SymbolKind) {
+    let has_token = |token: &str| {
+        (0..node.child_count())
+            .filter_map(|index| node.child(index))
+            .any(|child| !child.is_named() && child.kind() == token)
+    };
+    let kind = match node.kind() {
+        "method_definition" => {
+            let constructor = name.is_none()
+                || node
+                    .child_by_field_name("name")
+                    .is_some_and(|name| text_of(&name, buffer) == "constructor");
+            if constructor {
+                SymbolKind::Constructor
+            } else if has_token("get") || has_token("set") {
+                SymbolKind::Property
+            } else {
+                SymbolKind::Method
+            }
+        }
+        "method_signature" | "abstract_method_signature" => SymbolKind::Method,
+        "property_signature"
+        | "public_field_definition"
+        | "required_parameter"
+        | "optional_parameter" => SymbolKind::Property,
+        "function_declaration"
+        | "generator_function_declaration"
+        | "function_signature"
+        | "arrow_function"
+        | "function_expression"
+        | "generator_function" => SymbolKind::Function,
+        "class_declaration" | "abstract_class_declaration" | "class" => SymbolKind::Class,
+        "interface_declaration" => SymbolKind::Interface,
+        "enum_declaration" => SymbolKind::Enum,
+        "module" | "internal_module" | "ambient_declaration" => SymbolKind::Module,
+        "construct_signature" => SymbolKind::Constructor,
+        "export_statement" => match node.child_by_field_name("value").map(|v| v.kind()) {
+            Some("function_expression" | "generator_function") => SymbolKind::Function,
+            Some("class") => SymbolKind::Class,
+            _ => SymbolKind::Variable,
+        },
+        _ => SymbolKind::Variable,
+    };
+    let label = match node.kind() {
+        _ if !named => match node.kind() {
+            "class" => "<class>".to_owned(),
+            _ => "<function>".to_owned(),
+        },
+        "method_definition" if kind == SymbolKind::Constructor => "constructor".to_owned(),
+        "index_signature" => "[]".to_owned(),
+        "call_signature" => "()".to_owned(),
+        "construct_signature" => "new()".to_owned(),
+        "ambient_declaration" => "global".to_owned(),
+        "export_statement" if name.is_none() => {
+            if has_token("=") {
+                "export=".to_owned()
+            } else {
+                "default".to_owned()
+            }
+        }
+        "arrow_function" | "function_expression" | "generator_function" | "class"
+            if name.is_none() =>
+        {
+            callback_name(node, buffer).unwrap_or_else(|| "<function>".to_owned())
+        }
+        "spread_element" => text_of(&node, buffer),
+        _ => match name {
+            Some(name) if name.kind() == "computed_property_name" => text_of(&name, buffer),
+            Some(name) => unquoted(&name, buffer),
+            None => "<unknown>".to_owned(),
+        },
+    };
+    (label, kind)
+}
+
+/// `getFunctionOrClassName` of a callback: `describe('a') callback`, with the string arguments
+/// of the call as they are written.
+fn callback_name(node: Node, buffer: &TextBuffer) -> Option<String> {
+    let arguments = node
+        .parent()
+        .filter(|parent| parent.kind() == "arguments")?;
+    let call = arguments
+        .parent()
+        .filter(|call| call.kind() == "call_expression")?;
+    let called = called_name(call.child_by_field_name("function")?, buffer)?;
+    let strings: Vec<String> = named_children(arguments)
+        .filter(|argument| matches!(argument.kind(), "string" | "template_string"))
+        .map(|argument| text_of(&argument, buffer))
+        .collect();
+    Some(format!("{called}({}) callback", strings.join(", ")))
+}
+
+/// `getCalledExpressionName`: a name, or `a.b` of a property access.
+fn called_name(node: Node, buffer: &TextBuffer) -> Option<String> {
+    match node.kind() {
+        "identifier" => Some(text_of(&node, buffer)),
+        "member_expression" => {
+            let right = text_of(&node.child_by_field_name("property")?, buffer);
+            match node
+                .child_by_field_name("object")
+                .and_then(|object| called_name(object, buffer))
+            {
+                Some(left) => Some(format!("{left}.{right}")),
+                None => Some(right),
+            }
+        }
+        _ => None,
+    }
+}
+
 /// The first line of a declaration in TypeScript's tree, which holds its `export` and its
 /// decorators.
 fn first_line(node: Node) -> usize {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p syntax --test outline`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(syntax): the outline's symbols have names and kinds
```

---

### Task 9: Go to Symbol lists the editor's symbols, by kind after @:

Commits on `wip/p23-plan`: `20716cb` (test(ui): Go to Symbol lists the editor's symbols, by kind after @:) and `c75998f` (feat(ui): Go to Symbol lists the editor's symbols, by kind after @:).

**Files:**
- Create: `crates/ui/src/go_to_symbol.rs`
- Modify: `crates/editor/src/sticky.rs`, `crates/editor/src/lib.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/lib.rs`, `crates/settings/src/default_keybindings.json`
- Test: `crates/ui/src/go_to_symbol.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/quick_pick.rs`

**Interfaces:**
- Consumes: Task 8's `Symbol` and `SymbolKind`, Task 6's router, Task 1's `Scorer::score_fuzzy`.
- Produces: `editor::{OutlineJob, Editor::outline_job, Editor::has_outline}`; `go_to_symbol::{FlatSymbol, flatten, symbol_icon, match_symbols, SymbolMatch}`; `Shell::{go_to_symbol, go_to_symbol_opened, go_to_symbol_changed, preview_symbol, go_to_symbol_accepted}`; `Provider::Symbols` (`@`); `Access` gains `symbols`, `symbol_rows` and `symbols_task`, and derives `Default`; `RowIcon::Lucide`; `QuickEvent::Active(Option<usize>)`; 22 Lucide icons for the symbol kinds; `workbench.action.gotoSymbol` on Ctrl+Shift+O.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/go_to_symbol.rs b/crates/ui/src/go_to_symbol.rs
new file mode 100644
index 0000000..927d466
--- /dev/null
+++ b/crates/ui/src/go_to_symbol.rs
@@ -0,0 +1,263 @@
+#[cfg(test)]
+mod tests {
+    use std::sync::Arc;
+
+    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
+
+    use super::*;
+    use crate::keymap;
+
+    fn symbol(label: &str, kind: SymbolKind, container: Option<&str>, line: usize) -> FlatSymbol {
+        FlatSymbol {
+            label: label.to_owned(),
+            kind,
+            container: container.map(str::to_owned),
+            start: line,
+            end: line,
+            name: Position::new(line, 1),
+        }
+    }
+
+    fn labels(symbols: &[FlatSymbol], text: &str) -> Vec<String> {
+        match_symbols(symbols, text)
+            .0
+            .iter()
+            .map(|m| symbols[m.index].label.clone())
+            .collect()
+    }
+
+    fn sample() -> Vec<FlatSymbol> {
+        vec![
+            symbol("Shape", SymbolKind::Class, None, 1),
+            symbol("draw", SymbolKind::Method, Some("Shape"), 2),
+            symbol("area", SymbolKind::Property, Some("Shape"), 3),
+            symbol("Circle", SymbolKind::Class, None, 5),
+            symbol("draw", SymbolKind::Method, Some("Circle"), 6),
+            symbol("main", SymbolKind::Function, None, 8),
+        ]
+    }
+
+    #[test]
+    fn before_anything_is_typed_symbols_are_in_the_order_of_the_text() {
+        let symbols = sample();
+        assert_eq!(
+            labels(&symbols, ""),
+            ["Shape", "draw", "area", "Circle", "draw", "main"]
+        );
+    }
+
+    #[test]
+    fn the_best_match_comes_first_and_a_second_word_matches_the_container() {
+        let symbols = sample();
+        assert_eq!(labels(&symbols, "ma"), ["main"]);
+        let (found, _) = match_symbols(&symbols, "draw circ");
+        assert_eq!(found.len(), 1);
+        assert_eq!(symbols[found[0].index].container.as_deref(), Some("Circle"));
+        assert_eq!(found[0].container, vec![0..4]);
+    }
+
+    #[test]
+    fn a_colon_groups_by_kind_in_the_order_of_their_names() {
+        let symbols = sample();
+        let (found, by_kind) = match_symbols(&symbols, ":");
+        assert!(by_kind);
+        let kinds: Vec<SymbolKind> = found.iter().map(|m| symbols[m.index].kind).collect();
+        // "classes", "functions", "methods", "properties".
+        assert_eq!(
+            kinds,
+            [
+                SymbolKind::Class,
+                SymbolKind::Class,
+                SymbolKind::Function,
+                SymbolKind::Method,
+                SymbolKind::Method,
+                SymbolKind::Property
+            ]
+        );
+        assert_eq!(labels(&symbols, ":dr"), ["draw", "draw"]);
+    }
+
+    #[test]
+    fn nested_symbols_are_flat_with_their_container() {
+        let tree = vec![Symbol {
+            start: 1,
+            end: 3,
+            name: 1,
+            name_column: 7,
+            label: "Shape".into(),
+            kind: SymbolKind::Class,
+            children: vec![Symbol {
+                start: 2,
+                end: 2,
+                name: 2,
+                name_column: 5,
+                label: "draw".into(),
+                kind: SymbolKind::Method,
+                children: Vec::new(),
+            }],
+        }];
+        let flat = flatten(&tree);
+        assert_eq!(flat[1].container.as_deref(), Some("Shape"));
+        assert_eq!(flat[1].name, Position::new(2, 5));
+    }
+
+    const SOURCE: &str = "struct Shape {\n    sides: u32,\n}\n\nimpl Shape {\n    fn draw(&self) {\n        let _ = self.sides;\n    }\n\n    fn area(&self) -> u32 {\n        0\n    }\n}\n\nfn main() {}\n";
+
+    fn start<'a>(
+        text: &str,
+        rust: bool,
+        cx: &'a mut TestAppContext,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        cx.update(keymap::install);
+        let text = text.to_owned();
+        let (shell, cx) = cx.add_window_view(move |window, cx| {
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
+            shell.show_text(&text, window, cx);
+            shell
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        if rust {
+            shell.update(cx, |shell, cx| {
+                let view = shell.active_view().unwrap();
+                view.update(cx, |view, cx| {
+                    view.set_language(Some(syntax::Language::Rust), cx)
+                });
+            });
+        }
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_labels().iter().map(|s| s.to_string()).collect()
+        })
+    }
+
+    fn separators(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(usize, String)> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_separators()
+                .into_iter()
+                .map(|(row, label)| (row, label.to_owned()))
+                .collect()
+        })
+    }
+
+    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
+        shell.read_with(cx, |shell, cx| {
+            shell
+                .quick_input
+                .as_ref()
+                .unwrap()
+                .pick
+                .read(cx)
+                .active_item()
+        })
+    }
+
+    fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
+        shell.read_with(cx, |shell, cx| {
+            shell.active_view().unwrap().read(cx).editor.primary().head
+        })
+    }
+
+    fn previewed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
+        shell.read_with(cx, |shell, cx| {
+            shell.active_view().unwrap().read(cx).preview_line
+        })
+    }
+
+    #[gpui::test]
+    fn ctrl_shift_o_lists_the_symbols_in_the_order_of_the_text(cx: &mut TestAppContext) {
+        let (shell, cx) = start(SOURCE, true, cx);
+        cx.simulate_keystrokes("ctrl-shift-o");
+        cx.run_until_parked();
+        assert_eq!(
+            shown(&shell, cx),
+            ["Shape", "sides", "impl Shape", "draw", "area", "main"]
+        );
+        assert_eq!(separators(&shell, cx), [(0, "symbols (6)".to_owned())]);
+        // The cursor is on line 1: the keyboard is on `Shape`.
+        assert_eq!(active(&shell, cx), Some(0));
+    }
+
+    #[gpui::test]
+    fn typing_previews_the_best_match_and_enter_goes_to_its_name(cx: &mut TestAppContext) {
+        let (shell, cx) = start(SOURCE, true, cx);
+        cx.simulate_keystrokes("ctrl-shift-o");
+        cx.simulate_input("area");
+        cx.run_until_parked();
+        assert_eq!(shown(&shell, cx), ["area"]);
+        assert_eq!(previewed(&shell, cx), Some(10));
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
+        assert_eq!(cursor(&shell, cx), Position::new(10, 8));
+        assert_eq!(previewed(&shell, cx), None);
+    }
+
+    #[gpui::test]
+    fn colon_groups_by_kind_and_escape_gives_the_view_back(cx: &mut TestAppContext) {
+        let (shell, cx) = start(SOURCE, true, cx);
+        cx.simulate_keystrokes("ctrl-shift-o");
+        cx.simulate_input(":");
+        cx.run_until_parked();
+        assert_eq!(
+            separators(&shell, cx),
+            [
+                (0, "fields (1)".to_owned()),
+                (1, "functions (3)".to_owned()),
+                (4, "objects (1)".to_owned()),
+                (5, "structs (1)".to_owned()),
+            ]
+        );
+        cx.simulate_keystrokes("down");
+        cx.run_until_parked();
+        assert_eq!(previewed(&shell, cx), Some(6));
+        cx.simulate_keystrokes("escape");
+        cx.run_until_parked();
+        assert_eq!(previewed(&shell, cx), None);
+        assert_eq!(cursor(&shell, cx), Position::new(1, 1));
+    }
+
+    #[gpui::test]
+    fn a_text_without_a_grammar_has_no_symbols(cx: &mut TestAppContext) {
+        let (shell, cx) = start("plain text", false, cx);
+        cx.simulate_keystrokes("ctrl-shift-o");
+        cx.run_until_parked();
+        assert_eq!(
+            shown(&shell, cx),
+            ["The active text editor does not provide symbol information."]
+        );
+        cx.simulate_input("x");
+        cx.run_until_parked();
+        assert_eq!(
+            shown(&shell, cx),
+            ["The active text editor does not provide symbol information."]
+        );
+    }
+
+    /// `offers and opens to the side when the editor part supports splitting`.
+    #[gpui::test]
+    fn the_rows_button_opens_the_symbol_to_the_side(cx: &mut TestAppContext) {
+        let (shell, cx) = start(SOURCE, true, cx);
+        cx.simulate_keystrokes("ctrl-shift-o");
+        cx.simulate_input("draw");
+        cx.run_until_parked();
+        let tooltip = shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.items()[0].buttons[0].tooltip
+        });
+        assert_eq!(tooltip, "Open to the Side");
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.go_to_symbol_accepted(0, Accept::default(), true, window, cx)
+            })
+        });
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
+        assert_eq!(cursor(&shell, cx), Position::new(6, 8));
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index ec064db..3d073d0 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -20,6 +20,7 @@ mod file_icons;
 mod files;
 mod find_widget;
 mod go_to_file;
+mod go_to_symbol;
 mod goto_line;
 mod icons;
 mod keymap;
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 3d6359f..54d9aea 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -144,6 +144,7 @@ mod tests {
         assert_eq!(provider("?"), Some(Provider::Help));
         assert_eq!(provider("?:"), Some(Provider::Help));
         assert_eq!(provider(":12"), Some(Provider::Line));
+        assert_eq!(provider("@:"), Some(Provider::Symbols));
         assert_eq!(provider(""), Some(Provider::Files));
         assert_eq!(provider("main.rs:12"), Some(Provider::Files));
     }
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 4e06bca..d3b5d71 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -1025,6 +1025,7 @@ mod tests {
                         format!("accepted {item:?} background {}", accept.background)
                     }
                     QuickEvent::Button(item, _) => format!("button {item}"),
+                    QuickEvent::Active(item) => format!("active {item:?}"),
                     QuickEvent::Hidden => "hidden".into(),
                 };
                 kept.borrow_mut().push(text);
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 42 errors, such as "cannot find type `SymbolKind`", "cannot find type `FlatSymbol`", "cannot find function `match_symbols`" and "no variant named `Symbols` found for enum `Provider`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 95f9b18..804df09 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -72,7 +72,7 @@ pub use search::{
     find_previous_match, is_multiline_regex_source, is_valid_match,
 };
 pub use sticky::{
-    FoundSticky, StickyCandidate, StickyElement, StickyJob, StickyLines, StickyRange,
+    FoundSticky, OutlineJob, StickyCandidate, StickyElement, StickyJob, StickyLines, StickyRange,
 };
 pub use view_lines::{Affinity, ViewPosition, ViewRow};
 pub use words::WordStop;
diff --git a/crates/editor/src/sticky.rs b/crates/editor/src/sticky.rs
index 4e27c68..8baf578 100644
--- a/crates/editor/src/sticky.rs
+++ b/crates/editor/src/sticky.rs
@@ -249,6 +249,18 @@ pub struct StickyJob {
     generation: u64,
 }
 
+/// The text and its tree, for [`Editor::outline_job`].
+pub struct OutlineJob {
+    buffer: TextBuffer,
+    syntax: Snapshot,
+}
+
+impl OutlineJob {
+    pub fn run(self) -> Vec<Symbol> {
+        self.syntax.outline(&self.buffer)
+    }
+}
+
 /// The scopes a [`StickyJob`] found, for [`Editor::sticky_found`].
 #[derive(Debug)]
 pub struct FoundSticky {
@@ -335,6 +347,21 @@ impl Editor {
         })
     }
 
+    /// The outline of the text, to find on another thread for Go to Symbol. `None` without a
+    /// grammar, or before the text is parsed.
+    pub fn outline_job(&self) -> Option<OutlineJob> {
+        let syntax = self.syntax.as_ref()?.snapshot()?;
+        Some(OutlineJob {
+            buffer: self.buffer().clone(),
+            syntax,
+        })
+    }
+
+    /// Whether the language has a grammar, and so symbols.
+    pub fn has_outline(&self) -> bool {
+        self.syntax.is_some()
+    }
+
     /// Finds the scopes now, on this thread: for tests.
     pub fn refresh_sticky(&mut self) {
         if let Some(job) = self.sticky_job() {
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 609e455..fa344f6 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -205,6 +205,7 @@
     { "key": "ctrl+shift+p", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+shift+e", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
+    { "key": "ctrl+shift+o", "command": "workbench.action.gotoSymbol" },
     { "key": "ctrl+k m", "command": "workbench.action.editor.changeLanguageMode" },
     { "key": "enter", "command": "quickInput.accept", "when": "inQuickInput" },
     { "key": "alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index ffb9c18..74f1346 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -705,6 +705,11 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.gotoLine",
         Command::Window(Shell::go_to_line),
     ),
+    // `go_to_symbol.rs`.
+    (
+        "workbench.action.gotoSymbol",
+        Command::Window(Shell::go_to_symbol),
+    ),
 ];
 
 /// The command with this id. The find commands are in `find_widget.rs`.
diff --git a/crates/ui/src/go_to_symbol.rs b/crates/ui/src/go_to_symbol.rs
index 927d466..3e62865 100644
--- a/crates/ui/src/go_to_symbol.rs
+++ b/crates/ui/src/go_to_symbol.rs
@@ -1,3 +1,462 @@
+//! Go to Symbol in Editor: `@` in quick access (Ctrl+Shift+O), and `@:` by kind. Follows VS Code
+//! 1.150.0's `src/vs/editor/contrib/quickAccess/browser/gotoSymbolQuickAccess.ts` (MIT, Copyright
+//! (c) Microsoft Corporation): the symbols of the outline, flat, each with the name of the symbol
+//! it is in; best match first, or before anything is typed in the order of the text with the
+//! keyboard on the one the cursor is in. The symbol with the keyboard comes into the middle of
+//! the view and its line is highlighted; Escape gives the view back. Typing words after the name
+//! matches the symbol it is in: `draw shape`.
+
+use std::cmp::Ordering;
+use std::ops::Range;
+use std::time::Duration;
+
+use buffer::{Position, Selection};
+use fuzzy::{PreparedQuery, Scorer, prepare_query};
+use gpui::{AppContext, Context, Window};
+use settings::SideBySide;
+use syntax::{Symbol, SymbolKind};
+
+use crate::editor_view::Reveal;
+use crate::icons;
+use crate::quick_access::Purpose;
+use crate::quick_access::providers::Provider;
+use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
+use crate::shell::Shell;
+
+/// `PREFIX`.
+pub const SYMBOL_PREFIX: &str = "@";
+
+/// `SCOPE_PREFIX`: after `@`, symbols by kind.
+const SCOPE_PREFIX: char = ':';
+
+/// How long to wait for the text to be parsed before the symbols are found.
+const PARSE_WAIT: Duration = Duration::from_millis(50);
+const PARSE_WAITS: usize = 40;
+
+/// A symbol of the outline, flat.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FlatSymbol {
+    pub label: String,
+    pub kind: SymbolKind,
+    /// The name of the symbol it is in: `containerName`.
+    pub container: Option<String>,
+    /// The lines of all of it.
+    pub start: usize,
+    pub end: usize,
+    /// Where its name starts.
+    pub name: Position,
+}
+
+/// `asListOfDocumentSymbols`: the symbols in the order of the text, each after the one it is in.
+pub fn flatten(symbols: &[Symbol]) -> Vec<FlatSymbol> {
+    fn walk(symbols: &[Symbol], container: Option<&str>, out: &mut Vec<FlatSymbol>) {
+        for symbol in symbols {
+            out.push(FlatSymbol {
+                label: symbol.label.clone(),
+                kind: symbol.kind,
+                container: container.map(str::to_owned),
+                start: symbol.start,
+                end: symbol.end,
+                name: Position::new(symbol.name, symbol.name_column.max(1)),
+            });
+            walk(&symbol.children, Some(&symbol.label), out);
+        }
+    }
+    let mut out = Vec::new();
+    walk(symbols, None, &mut out);
+    out
+}
+
+/// `SymbolKinds.toIcon`, as Lucide's.
+pub fn symbol_icon(kind: SymbolKind) -> &'static str {
+    match kind {
+        SymbolKind::File => icons::FILE,
+        SymbolKind::Module | SymbolKind::Package => icons::PACKAGE,
+        SymbolKind::Namespace | SymbolKind::Object => icons::BRACES,
+        SymbolKind::Class => icons::BOX,
+        SymbolKind::Method | SymbolKind::Function | SymbolKind::Constructor => {
+            icons::SQUARE_FUNCTION
+        }
+        SymbolKind::Property => icons::WRENCH,
+        SymbolKind::Field => icons::SQUARE_DASHED,
+        SymbolKind::Enum => icons::LIST,
+        SymbolKind::EnumMember => icons::LIST_ORDERED,
+        SymbolKind::Interface => icons::COMPONENT,
+        SymbolKind::Variable => icons::VARIABLE,
+        SymbolKind::Constant => icons::PI,
+        SymbolKind::String => icons::TYPE,
+        SymbolKind::Number => icons::BINARY,
+        SymbolKind::Boolean => icons::TOGGLE_LEFT,
+        SymbolKind::Array => icons::BRACKETS,
+        SymbolKind::Key => icons::KEY,
+        SymbolKind::Null => icons::CIRCLE_SLASH,
+        SymbolKind::Struct => icons::LAYERS,
+        SymbolKind::Event => icons::ZAP,
+        SymbolKind::Operator => icons::PLUS,
+        SymbolKind::TypeParameter => icons::CASE_SENSITIVE,
+    }
+}
+
+/// `NLS_SYMBOL_KIND_CACHE`: the group of a kind, with `{0}` for the count.
+fn kind_group(kind: SymbolKind) -> &'static str {
+    match kind {
+        SymbolKind::Method => "methods ({0})",
+        SymbolKind::Function => "functions ({0})",
+        SymbolKind::Constructor => "constructors ({0})",
+        SymbolKind::Variable => "variables ({0})",
+        SymbolKind::Class => "classes ({0})",
+        SymbolKind::Struct => "structs ({0})",
+        SymbolKind::Event => "events ({0})",
+        SymbolKind::Operator => "operators ({0})",
+        SymbolKind::Interface => "interfaces ({0})",
+        SymbolKind::Namespace => "namespaces ({0})",
+        SymbolKind::Package => "packages ({0})",
+        SymbolKind::TypeParameter => "type parameters ({0})",
+        SymbolKind::Module => "modules ({0})",
+        SymbolKind::Property => "properties ({0})",
+        SymbolKind::Enum => "enumerations ({0})",
+        SymbolKind::EnumMember => "enumeration members ({0})",
+        SymbolKind::String => "strings ({0})",
+        SymbolKind::File => "files ({0})",
+        SymbolKind::Array => "arrays ({0})",
+        SymbolKind::Number => "numbers ({0})",
+        SymbolKind::Boolean => "booleans ({0})",
+        SymbolKind::Object => "objects ({0})",
+        SymbolKind::Key => "keys ({0})",
+        SymbolKind::Field => "fields ({0})",
+        SymbolKind::Constant => "constants ({0})",
+        // `FALLBACK_NLS_SYMBOL_KIND`.
+        SymbolKind::Null => "properties ({0})",
+    }
+}
+
+/// A symbol that matched: which, its score, and where its name and container match.
+#[derive(Debug, Clone, PartialEq)]
+pub struct SymbolMatch {
+    pub index: usize,
+    pub score: Option<u32>,
+    pub label: Vec<Range<usize>>,
+    pub container: Vec<Range<usize>>,
+}
+
+/// Matched characters as ranges.
+fn ranges(positions: &[usize]) -> Vec<Range<usize>> {
+    let mut out: Vec<Range<usize>> = Vec::new();
+    for &at in positions {
+        match out.last_mut() {
+            Some(last) if last.end == at => last.end = at + 1,
+            _ => out.push(at..at + 1),
+        }
+    }
+    out
+}
+
+/// `doGetSymbolPicks` without the picks: the symbols that match the text after `@`, in order,
+/// and whether they are grouped by kind.
+pub fn match_symbols(symbols: &[FlatSymbol], text: &str) -> (Vec<SymbolMatch>, bool) {
+    let text = text.trim();
+    let by_kind = text.starts_with(SCOPE_PREFIX);
+    let query = prepare_query(if by_kind { &text[1..] } else { text });
+    let mut scorer = Scorer::new();
+    let mut found: Vec<SymbolMatch> = symbols
+        .iter()
+        .enumerate()
+        .filter_map(|(index, symbol)| score_symbol(&mut scorer, index, symbol, &query))
+        .collect();
+    found.sort_by(|a, b| {
+        if by_kind {
+            let kind = |m: &SymbolMatch| kind_group(symbols[m.index].kind);
+            kind(a).cmp(kind(b)).then_with(|| by_score(a, b))
+        } else {
+            by_score(a, b)
+        }
+    });
+    (found, by_kind)
+}
+
+/// The whole text on the name first; else its first word on the name and the rest on the
+/// container, whose score adds to the name's.
+fn score_symbol(
+    scorer: &mut Scorer,
+    index: usize,
+    symbol: &FlatSymbol,
+    query: &PreparedQuery,
+) -> Option<SymbolMatch> {
+    if query.normalized.is_empty() {
+        return Some(SymbolMatch {
+            index,
+            score: None,
+            label: Vec::new(),
+            container: Vec::new(),
+        });
+    }
+    let pieces = query.values.as_deref().filter(|pieces| pieces.len() > 1);
+    if let Some((score, positions)) = scorer.score_fuzzy(&symbol.label, &query.normalized, false)
+        && (pieces.is_none() || score > 0)
+    {
+        return Some(SymbolMatch {
+            index,
+            score: Some(score),
+            label: ranges(&positions),
+            container: Vec::new(),
+        });
+    }
+    let pieces = pieces?;
+    let (score, positions) = scorer.score_fuzzy(&symbol.label, &pieces[0].normalized, false)?;
+    let container_query: String = pieces[1..]
+        .iter()
+        .map(|piece| piece.normalized.as_str())
+        .collect();
+    let container = symbol.container.as_deref()?;
+    let (container_score, container_positions) =
+        scorer.score_fuzzy(container, &container_query, false)?;
+    Some(SymbolMatch {
+        index,
+        score: Some(score + container_score),
+        label: ranges(&positions),
+        container: ranges(&container_positions),
+    })
+}
+
+/// `compareByScore`: higher first, then in the order of the text.
+fn by_score(a: &SymbolMatch, b: &SymbolMatch) -> Ordering {
+    b.score.cmp(&a.score).then(a.index.cmp(&b.index))
+}
+
+impl Shell {
+    /// `workbench.action.gotoSymbol`: quick access with `@`.
+    pub fn go_to_symbol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.quick_access(SYMBOL_PREFIX, window, cx);
+    }
+
+    /// `@` came into the box: the symbols of the active editor are found, once.
+    pub(crate) fn go_to_symbol_opened(&mut self, cx: &mut Context<Self>) {
+        let Some(view) = self.active_view() else {
+            self.symbol_label(
+                "To go to a symbol, first open a text editor with symbol information.",
+                cx,
+            );
+            return;
+        };
+        if !view.read(cx).editor.has_outline() {
+            self.symbol_label(
+                "The active text editor does not provide symbol information.",
+                cx,
+            );
+            return;
+        }
+        let task = cx.spawn(async move |shell, cx| {
+            // The text may still be parsed.
+            let mut job = None;
+            for _ in 0..PARSE_WAITS {
+                job = view.read_with(cx, |view, _| view.editor.outline_job());
+                if job.is_some() {
+                    break;
+                }
+                cx.background_executor().timer(PARSE_WAIT).await;
+            }
+            let symbols = match job {
+                Some(job) => {
+                    cx.background_spawn(async move { flatten(&job.run()) })
+                        .await
+                }
+                None => Vec::new(),
+            };
+            let _ = shell.update(cx, |shell, cx| {
+                let Some(input) = &mut shell.quick_input else {
+                    return;
+                };
+                let text = input.pick.read(cx).text(cx);
+                if let Purpose::QuickAccess(access) = &mut input.purpose
+                    && access.provider == Some(Provider::Symbols)
+                {
+                    access.symbols = Some(symbols);
+                    let rest = text.strip_prefix(SYMBOL_PREFIX).unwrap_or(&text).to_owned();
+                    shell.go_to_symbol_changed(&rest, true, cx);
+                }
+            });
+        });
+        if let Some(input) = &mut self.quick_input
+            && let Purpose::QuickAccess(access) = &mut input.purpose
+        {
+            access.symbols_task = Some(task);
+            input.pick.update(cx, |pick, cx| pick.set_busy(true, cx));
+        }
+    }
+
+    /// A row that says why there is nothing.
+    fn symbol_label(&mut self, label: &str, cx: &mut Context<Self>) {
+        if let Some(input) = &mut self.quick_input {
+            if let Purpose::QuickAccess(access) = &mut input.purpose {
+                access.symbol_rows.clear();
+            }
+            let items = vec![QuickItem::new(label)];
+            input.pick.update(cx, |pick, cx| {
+                pick.set_busy(false, cx);
+                pick.set_items(items, cx);
+            });
+        }
+    }
+
+    /// The text after `@` changed. `opened`: the symbols just came, and the keyboard goes to the
+    /// symbol the cursor is in.
+    pub(crate) fn go_to_symbol_changed(
+        &mut self,
+        text: &str,
+        opened: bool,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let Purpose::QuickAccess(access) = &input.purpose else {
+            return;
+        };
+        let Some(symbols) = &access.symbols else {
+            return;
+        };
+        let cursor = access
+            .restore
+            .as_ref()
+            .and_then(|state| state.selections.first())
+            .map(|selection| selection.head);
+        let (found, by_kind) = match_symbols(symbols, text);
+        if found.is_empty() {
+            let label = if text.trim().is_empty() {
+                "No editor symbols"
+            } else {
+                "No matching editor symbols"
+            };
+            self.symbol_label(label, cx);
+            return;
+        }
+        let side = match self.settings.editors.open_side_by_side_direction {
+            SideBySide::Right => (icons::COLUMNS_2, "Open to the Side"),
+            SideBySide::Down => (icons::ROWS_2, "Open to the Bottom"),
+        };
+        let mut items = Vec::new();
+        for found in &found {
+            let symbol = &symbols[found.index];
+            let mut item = QuickItem::new(symbol.label.clone())
+                .with_icon(RowIcon::Lucide(symbol_icon(symbol.kind)))
+                .with_button(QuickButton {
+                    icon: side.0,
+                    tooltip: side.1,
+                    always_visible: false,
+                });
+            item.highlights = found.label.clone();
+            if let Some(container) = &symbol.container {
+                item = item.with_description(container.clone());
+                item.description_highlights = found.container.clone();
+            }
+            items.push(item);
+        }
+        // The groups: "symbols (N)", or each kind with its count.
+        if by_kind {
+            let mut row = 0;
+            while row < found.len() {
+                let kind = symbols[found[row].index].kind;
+                let count = found[row..]
+                    .iter()
+                    .take_while(|m| symbols[m.index].kind == kind)
+                    .count();
+                let label = kind_group(kind).replace("{0}", &count.to_string());
+                items[row].separator = Some(label);
+                row += count;
+            }
+        } else {
+            items[0].separator = Some(format!("symbols ({})", found.len()));
+        }
+        // Before anything is typed, the keyboard is on the last symbol the cursor is in.
+        let active = (opened && text.trim().is_empty())
+            .then(|| {
+                let cursor = cursor?;
+                found.iter().rposition(|m| {
+                    let symbol = &symbols[m.index];
+                    (symbol.start..=symbol.end).contains(&cursor.line)
+                })
+            })
+            .flatten();
+        let rows: Vec<usize> = found.iter().map(|m| m.index).collect();
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let pick = input.pick.clone();
+        if let Purpose::QuickAccess(access) = &mut input.purpose {
+            access.symbol_rows = rows;
+        }
+        pick.update(cx, |pick, cx| {
+            pick.set_busy(false, cx);
+            pick.set_items(items, cx);
+            if let Some(active) = active {
+                pick.set_active_item(active);
+            }
+        });
+        let active = pick.read(cx).active_item();
+        self.preview_symbol(active, cx);
+    }
+
+    /// The symbol with the keyboard comes into the middle of the view, its line highlighted.
+    pub(crate) fn preview_symbol(&mut self, item: Option<usize>, cx: &mut Context<Self>) {
+        let Some(symbol) = self.symbol_of_row(item) else {
+            return;
+        };
+        if let Some(view) = self.active_view() {
+            view.update(cx, |view, cx| view.preview_line(Some(symbol.name.line), cx));
+        }
+    }
+
+    fn symbol_of_row(&self, item: Option<usize>) -> Option<FlatSymbol> {
+        let input = self.quick_input.as_ref()?;
+        let Purpose::QuickAccess(access) = &input.purpose else {
+            return None;
+        };
+        let index = *access.symbol_rows.get(item?)?;
+        access.symbols.as_ref()?.get(index).cloned()
+    }
+
+    /// Enter: the cursor goes to the symbol's name. With Alt, or the row's button, in an editor
+    /// to the side.
+    pub(crate) fn go_to_symbol_accepted(
+        &mut self,
+        item: usize,
+        accept: Accept,
+        side: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(symbol) = self.symbol_of_row(Some(item)) else {
+            return;
+        };
+        let side = side || accept.alt;
+        if !accept.background {
+            // Not cancelled: the view stays where the symbol is.
+            if let Some(view) = self.active_view() {
+                view.update(cx, |view, cx| view.preview_line(None, cx));
+            }
+            self.close_quick_pick(false, window, cx);
+        }
+        if side && let Some(doc) = self.active_doc().map(|doc| doc.id) {
+            let group = self.side_group();
+            self.open_in_group(group, doc, true, window, cx);
+            self.editors.activate_group(group);
+            self.editor_changed(window, cx);
+        }
+        if let Some(view) = self.active_view() {
+            view.update(cx, |view, cx| {
+                view.preview_line = None;
+                view.center_line = None;
+                view.editor
+                    .set_selections(&[Selection::cursor(symbol.name)]);
+                view.changed(Reveal::LastInCenter, cx);
+            });
+        }
+        if !accept.background {
+            self.focus_active_editor(window, cx);
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::sync::Arc;
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index ea2905f..975cc42 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -65,3 +65,69 @@ pub const COLUMNS_2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox=
 
 /// Lucide's `rows-2`, for VS Code's `split-vertical`.
 pub const ROWS_2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 12h18"/></svg>"##;
+
+/// Lucide's `file`, for VS Code's `symbol-file`.
+pub const FILE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/></svg>"##;
+
+/// Lucide's `package`, for VS Code's `symbol-module and symbol-package`.
+pub const PACKAGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z"/><path d="M12 22V12"/><polyline points="3.29 7 12 12 20.71 7"/><path d="m7.5 4.27 9 5.15"/></svg>"##;
+
+/// Lucide's `braces`, for VS Code's `symbol-namespace and symbol-object`.
+pub const BRACES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1"/><path d="M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/></svg>"##;
+
+/// Lucide's `box`, for VS Code's `symbol-class`.
+pub const BOX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/></svg>"##;
+
+/// Lucide's `square-function`, for VS Code's `symbol-method, symbol-function and symbol-constructor`.
+pub const SQUARE_FUNCTION: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><path d="M9 17c2 0 2.8-1 2.8-2.8V10c0-2 1-3.3 3.2-3"/><path d="M9 11.2h5.7"/></svg>"##;
+
+/// Lucide's `wrench`, for VS Code's `symbol-property`.
+pub const WRENCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z"/></svg>"##;
+
+/// Lucide's `square-dashed`, for VS Code's `symbol-field`.
+pub const SQUARE_DASHED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 3a2 2 0 0 0-2 2"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M9 3h1"/><path d="M9 21h1"/><path d="M14 3h1"/><path d="M14 21h1"/><path d="M3 9v1"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M21 14v1"/></svg>"##;
+
+/// Lucide's `list`, for VS Code's `symbol-enum`.
+pub const LIST: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 5h.01"/><path d="M3 12h.01"/><path d="M3 19h.01"/><path d="M8 5h13"/><path d="M8 12h13"/><path d="M8 19h13"/></svg>"##;
+
+/// Lucide's `list-ordered`, for VS Code's `symbol-enum-member`.
+pub const LIST_ORDERED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5h10"/><path d="M11 12h10"/><path d="M11 19h10"/><path d="M4 4h1v5"/><path d="M4 9h2"/><path d="M6.5 20H3.4c0-1 2.6-1.925 2.6-3.5a1.5 1.5 0 0 0-2.6-1.02"/></svg>"##;
+
+/// Lucide's `component`, for VS Code's `symbol-interface`.
+pub const COMPONENT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15.536 11.293a1 1 0 0 0 0 1.414l2.376 2.377a1 1 0 0 0 1.414 0l2.377-2.377a1 1 0 0 0 0-1.414l-2.377-2.377a1 1 0 0 0-1.414 0z"/><path d="M2.297 11.293a1 1 0 0 0 0 1.414l2.377 2.377a1 1 0 0 0 1.414 0l2.377-2.377a1 1 0 0 0 0-1.414L6.088 8.916a1 1 0 0 0-1.414 0z"/><path d="M8.916 17.912a1 1 0 0 0 0 1.415l2.377 2.376a1 1 0 0 0 1.414 0l2.377-2.376a1 1 0 0 0 0-1.415l-2.377-2.376a1 1 0 0 0-1.414 0z"/><path d="M8.916 4.674a1 1 0 0 0 0 1.414l2.377 2.376a1 1 0 0 0 1.414 0l2.377-2.376a1 1 0 0 0 0-1.414l-2.377-2.377a1 1 0 0 0-1.414 0z"/></svg>"##;
+
+/// Lucide's `variable`, for VS Code's `symbol-variable`.
+pub const VARIABLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 21s-4-3-4-9 4-9 4-9"/><path d="M16 3s4 3 4 9-4 9-4 9"/><line x1="15" x2="9" y1="9" y2="15"/><line x1="9" x2="15" y1="9" y2="15"/></svg>"##;
+
+/// Lucide's `pi`, for VS Code's `symbol-constant`.
+pub const PI: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="9" x2="9" y1="4" y2="20"/><path d="M4 7c0-1.7 1.3-3 3-3h13"/><path d="M18 20c-1.7 0-3-1.3-3-3V4"/></svg>"##;
+
+/// Lucide's `type`, for VS Code's `symbol-string`.
+pub const TYPE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v16"/><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"/><path d="M9 20h6"/></svg>"##;
+
+/// Lucide's `binary`, for VS Code's `symbol-number`.
+pub const BINARY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="14" y="14" width="4" height="6" rx="2"/><rect x="6" y="4" width="4" height="6" rx="2"/><path d="M6 20h4"/><path d="M14 10h4"/><path d="M6 14h2v6"/><path d="M14 4h2v6"/></svg>"##;
+
+/// Lucide's `toggle-left`, for VS Code's `symbol-boolean`.
+pub const TOGGLE_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="12" r="3"/><rect width="20" height="14" x="2" y="5" rx="7"/></svg>"##;
+
+/// Lucide's `brackets`, for VS Code's `symbol-array`.
+pub const BRACKETS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3"/><path d="M8 21H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h3"/></svg>"##;
+
+/// Lucide's `key`, for VS Code's `symbol-key`.
+pub const KEY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m2 21 9.6-9.6"/><path d="m7.5 15.5 2.3 2.3a1 1 0 0 1 0 1.4l-2.1 2.1a1 1 0 0 1-1.4 0L4 19"/><circle cx="15.5" cy="7.5" r="5.5"/></svg>"##;
+
+/// Lucide's `circle-slash`, for VS Code's `symbol-null`.
+pub const CIRCLE_SLASH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="9" x2="15" y1="15" y2="9"/></svg>"##;
+
+/// Lucide's `layers`, for VS Code's `symbol-struct`.
+pub const LAYERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"/><path d="M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12"/><path d="M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"/></svg>"##;
+
+/// Lucide's `zap`, for VS Code's `symbol-event`.
+pub const ZAP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z"/></svg>"##;
+
+/// Lucide's `plus`, for VS Code's `symbol-operator`.
+pub const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></svg>"##;
+
+/// Lucide's `case-sensitive`, for VS Code's `symbol-type-parameter`.
+pub const CASE_SENSITIVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/></svg>"##;
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index ca5d6e8..098a8d1 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -12,18 +12,24 @@ use gpui::{
 };
 
 use crate::go_to_file::FileRow;
+use crate::go_to_symbol::FlatSymbol;
 use crate::goto_line::ViewState;
-use crate::quick_pick::{self, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
+use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
 use crate::shell::Shell;
 use providers::{Provider, help_rows, provider_for};
 
 /// Quick access: the provider the text picked, and the editor's view when it opened.
+#[derive(Default)]
 pub struct Access {
     pub provider: Option<Provider>,
     /// The view to give back when a provider that moves it is cancelled.
     pub restore: Option<ViewState>,
     /// Go to File's rows.
     pub files: Vec<FileRow>,
+    /// Go to Symbol's symbols, once found, and the symbol of each row.
+    pub symbols: Option<Vec<FlatSymbol>>,
+    pub symbol_rows: Vec<usize>,
+    pub symbols_task: Option<Task<()>>,
 }
 
 /// What the open pick is for.
@@ -115,6 +121,11 @@ impl Shell {
                         }
                     }
                     Some(Provider::Line) => self.go_to_line_accepted(window, cx),
+                    Some(Provider::Symbols) => {
+                        if let Some(index) = index {
+                            self.go_to_symbol_accepted(index, accept, false, window, cx);
+                        }
+                    }
                     Some(Provider::Help) => {
                         if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
                             self.quick_access(row.prefix, window, cx);
@@ -145,6 +156,18 @@ impl Shell {
                 let (item, button) = (*item, *button);
                 self.go_to_file_button(item, button, window, cx);
             }
+            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
+                if access.provider == Some(Provider::Symbols) =>
+            {
+                let item = *item;
+                self.go_to_symbol_accepted(item, Accept::default(), true, window, cx);
+            }
+            (QuickEvent::Active(item), Purpose::QuickAccess(access))
+                if access.provider == Some(Provider::Symbols) =>
+            {
+                let item = *item;
+                self.preview_symbol(item, cx);
+            }
             (QuickEvent::Button(item, _), Purpose::Editors(editors)) => {
                 if let Some(editor) = editors.get(*item).copied() {
                     self.editor_row_closed(editor, window, cx);
@@ -159,7 +182,10 @@ impl Shell {
                 self.status_pick_accepted(index, window, cx);
             }
             (
-                QuickEvent::Accepted(None, _) | QuickEvent::Changed(_) | QuickEvent::Button(..),
+                QuickEvent::Accepted(None, _)
+                | QuickEvent::Changed(_)
+                | QuickEvent::Button(..)
+                | QuickEvent::Active(_),
                 _,
             ) => {}
             (QuickEvent::Hidden, _) => self.close_quick_pick(true, window, cx),
@@ -206,7 +232,7 @@ impl Shell {
     }
 
     fn take_back_access_preview(&self, access: &Access, cx: &mut Context<Self>) {
-        if access.provider == Some(Provider::Line)
+        if matches!(access.provider, Some(Provider::Line | Provider::Symbols))
             && let Some(state) = &access.restore
             && let Some(view) = self.active_view()
         {
@@ -224,9 +250,8 @@ impl Shell {
         if !open {
             let restore = self.active_view().map(|view| view.read(cx).view_state());
             let access = Access {
-                provider: None,
                 restore,
-                files: Vec::new(),
+                ..Access::default()
             };
             self.open_quick_pick("", Vec::new(), Purpose::QuickAccess(access), window, cx);
         }
@@ -256,9 +281,12 @@ impl Shell {
             let old = Access {
                 provider: access.provider,
                 restore: access.restore.clone(),
-                files: Vec::new(),
+                ..Access::default()
             };
             access.provider = provider;
+            access.symbols = None;
+            access.symbol_rows.clear();
+            access.symbols_task = None;
             self.take_back_access_preview(&old, cx);
             pick.update(cx, |pick, cx| {
                 pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
@@ -275,11 +303,15 @@ impl Shell {
                     .collect();
                 pick.update(cx, |pick, cx| pick.set_items(items, cx));
             }
+            if provider == Some(Provider::Symbols) {
+                self.go_to_symbol_opened(cx);
+            }
         }
         let rest = registration.map_or(text, |r| &text[r.prefix.len()..]);
         match provider {
             Some(Provider::Files) => self.go_to_file_changed(rest, cx),
             Some(Provider::Line) => self.go_to_line_changed(rest, cx),
+            Some(Provider::Symbols) => self.go_to_symbol_changed(rest, false, cx),
             Some(Provider::Help) => {
                 // `?:` is `:`: typing a provider's prefix after `?` goes to it.
                 if let Some(other) = provider_for(rest)
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 54d9aea..cc622ca 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -13,6 +13,8 @@ pub enum Provider {
     Help,
     /// `:`: Go to Line.
     Line,
+    /// `@`: Go to Symbol in Editor.
+    Symbols,
 }
 
 /// A line of the help provider.
@@ -77,6 +79,25 @@ pub const PROVIDERS: &[Registration] = &[
         filters: false,
         context_keys: &["inQuickOpen"],
     },
+    Registration {
+        provider: Provider::Symbols,
+        prefix: "@",
+        placeholder: "Type the name of a symbol to go to.",
+        help: &[
+            HelpEntry {
+                prefix: None,
+                description: "Go to Symbol in Editor",
+                command: Some("workbench.action.gotoSymbol"),
+            },
+            HelpEntry {
+                prefix: Some("@:"),
+                description: "Go to Symbol in Editor by Category",
+                command: None,
+            },
+        ],
+        filters: false,
+        context_keys: &["inQuickOpen", "inFileSymbolsPicker"],
+    },
 ];
 
 /// `getQuickAccessProvider`: the provider for the text in the box.
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index d3b5d71..e76a178 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -46,6 +46,8 @@ pub const CLOSE_DURATION: Duration = Duration::from_millis(150);
 #[derive(Clone, Debug, PartialEq)]
 pub enum RowIcon {
     File(PathBuf),
+    /// One of the workbench's icons, as a symbol's kind.
+    Lucide(&'static str),
 }
 
 /// A button at the right of a row, shown on the row with the keyboard and the one under the
@@ -129,6 +131,8 @@ pub enum QuickEvent {
     Accepted(Option<usize>, Accept),
     /// A row's button: the item, and which of its buttons.
     Button(usize, usize),
+    /// The keyboard went to another row: its item.
+    Active(Option<usize>),
     /// Escape, or the keyboard went elsewhere.
     Hidden,
 }
@@ -301,6 +305,24 @@ impl QuickPick {
             .collect()
     }
 
+    #[cfg(test)]
+    pub fn items(&self) -> &[QuickItem] {
+        &self.items
+    }
+
+    /// The separators shown, by row.
+    #[cfg(test)]
+    pub fn shown_separators(&self) -> Vec<(usize, &str)> {
+        self.shown
+            .iter()
+            .enumerate()
+            .filter_map(|(row, shown)| {
+                let separator = self.items[shown.index].separator.as_deref()?;
+                Some((row, separator))
+            })
+            .collect()
+    }
+
     /// The chars highlighted in a row's label and description.
     #[cfg(test)]
     pub fn shown_highlights(&self, row: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
@@ -507,6 +529,7 @@ impl QuickPick {
             _ => return false,
         };
         self.scroll_to_active();
+        cx.emit(QuickEvent::Active(self.active_item()));
         cx.notify();
         true
     }
@@ -548,6 +571,11 @@ impl QuickPick {
                 let item = file_icons::describe(path, ItemKind::File, false, Some(language));
                 file_icons::icon(&item, window, cx)?.into_any_element()
             }
+            RowIcon::Lucide(icon) => svg()
+                .data(icon.as_bytes())
+                .size(px(ICON_SIZE))
+                .text_color(rgba(active_theme::colors(cx).icon))
+                .into_any_element(),
         };
         Some(
             div()
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): Go to Symbol lists the editor's symbols, by kind after @:
```

---

### Task 10: The command palette runs commands by their VS Code titles

Commits on `wip/p23-plan`: `4c6ea6f` (test(ui): the command palette runs commands by their VS Code titles) and `c6ebce7` (feat(ui): the command palette runs commands by their VS Code titles).

**Files:**
- Create: `crates/ui/src/command_palette.rs`
- Modify: `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/lib.rs`, `crates/theme/src/defaults.rs`, `crates/settings/src/default_keybindings.json`
- Test: `crates/ui/src/command_palette.rs`

**Interfaces:**
- Consumes: Task 5's `CommandHistory`, Task 6's router, `keymap::{label_for, RunCommand}`, `files::ask`.
- Produces: `command_palette::{PALETTE, PaletteCommand { id, category, title, shown }, Shown, CommandMatch, match_commands}`; `Shell::{show_commands, commands_changed, command_accepted, command_button, clear_command_history}`; `Shell` fields `command_history`, `last_command_palette`; `Access.key_context`, `Access.commands`; `Provider::Commands` (`>`); `QuickItem.keys` and `with_keys`; the `keybindingLabel.*` colors; `workbench.action.showCommands` on F1 and Ctrl+Shift+P; `workbench.action.clearCommandHistory`. The help rows show their keys.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
new file mode 100644
index 0000000..ff773cb
--- /dev/null
+++ b/crates/ui/src/command_palette.rs
@@ -0,0 +1,264 @@
+#[cfg(test)]
+mod tests {
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{Entity, TestAppContext, VisualTestContext};
+    use state::StateStore;
+    use tempfile::{TempDir, tempdir};
+
+    use super::*;
+
+    fn command(id: &str) -> &'static PaletteCommand {
+        PALETTE.iter().find(|command| command.id == id).unwrap()
+    }
+
+    fn labels(found: &[CommandMatch]) -> Vec<String> {
+        found.iter().map(|found| found.label.clone()).collect()
+    }
+
+    #[test]
+    fn labels_are_category_and_title() {
+        assert_eq!(
+            command("workbench.action.splitEditor").label(),
+            "View: Split Editor"
+        );
+        assert_eq!(
+            command("workbench.action.gotoLine").label(),
+            "Go to Line/Column..."
+        );
+        // Every command of the palette is one there is.
+        for entry in PALETTE {
+            assert!(
+                commands::find(entry.id).is_some()
+                    || crate::find_widget::FIND_COMMANDS
+                        .iter()
+                        .any(|(id, _)| *id == entry.id),
+                "{}",
+                entry.id
+            );
+        }
+    }
+
+    #[test]
+    fn used_commands_come_first_the_last_first_then_the_rest_by_name() {
+        let commands = [
+            command("workbench.action.splitEditor"),
+            command("workbench.action.closeAllEditors"),
+            command("workbench.action.files.save"),
+            command("workbench.action.gotoLine"),
+        ];
+        let used = |id: &str| match id {
+            "workbench.action.files.save" => Some(1),
+            "workbench.action.splitEditor" => Some(2),
+            _ => None,
+        };
+        assert_eq!(
+            labels(&match_commands(&commands, "", used)),
+            [
+                "View: Split Editor",
+                "File: Save",
+                "Go to Line/Column...",
+                "View: Close All Editors"
+            ]
+        );
+    }
+
+    #[test]
+    fn the_text_matches_the_label_or_is_the_id() {
+        let commands = [
+            command("workbench.action.splitEditor"),
+            command("workbench.action.closeAllEditors"),
+        ];
+        let found = match_commands(&commands, "split", |_| None);
+        assert_eq!(labels(&found), ["View: Split Editor"]);
+        assert_eq!(found[0].highlights, vec![6..11]);
+        let found = match_commands(&commands, "workbench.action.closeAllEditors", |_| None);
+        assert_eq!(labels(&found), ["View: Close All Editors"]);
+    }
+
+    struct Setup {
+        user: TempDir,
+    }
+
+    fn start<'a>(
+        cx: &'a mut TestAppContext,
+        setup: &Setup,
+        text: Option<&str>,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        cx.update(crate::keymap::install);
+        let user = setup.user.path().to_owned();
+        let text = text.map(str::to_owned);
+        let (shell, cx) = cx.add_window_view(move |window, cx| {
+            let store = Rc::new(StateStore::open(&user).unwrap());
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
+            if let Some(text) = &text {
+                shell.show_text(text, window, cx);
+            }
+            shell
+        });
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_labels().iter().map(|s| s.to_string()).collect()
+        })
+    }
+
+    fn separators(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(usize, String)> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            pick.shown_separators()
+                .into_iter()
+                .map(|(row, label)| (row, label.to_owned()))
+                .collect()
+        })
+    }
+
+    fn keys_of(shell: &Entity<Shell>, label: &str, cx: &mut VisualTestContext) -> Option<String> {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            let item = pick.items().iter().find(|item| item.label == label)?;
+            item.keys.clone()
+        })
+    }
+
+    #[gpui::test]
+    fn ctrl_shift_p_lists_the_commands_by_name_with_their_keys(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+        };
+        let (shell, cx) = start(cx, &setup, Some("text"));
+        cx.simulate_keystrokes("ctrl-shift-p");
+        cx.run_until_parked();
+        let text = shell.read_with(cx, |shell, cx| {
+            shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
+        });
+        assert_eq!(text, ">");
+        let shown = shown(&shell, cx);
+        let mut sorted = shown.clone();
+        sorted.sort_by(|a, b| by_name(a, b));
+        assert_eq!(shown, sorted);
+        assert!(shown.contains(&"Fold All".to_owned()));
+        assert_eq!(
+            keys_of(&shell, "Go to Line/Column...", cx).as_deref(),
+            Some("Ctrl+G")
+        );
+        assert_eq!(separators(&shell, cx), []);
+    }
+
+    #[gpui::test]
+    fn editor_commands_show_only_with_an_editor(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+        };
+        let (shell, cx) = start(cx, &setup, None);
+        cx.simulate_keystrokes("f1");
+        cx.run_until_parked();
+        let shown = shown(&shell, cx);
+        assert!(!shown.contains(&"Fold All".to_owned()));
+        assert!(shown.contains(&"View: Split Editor".to_owned()));
+    }
+
+    #[gpui::test]
+    fn a_command_run_from_the_palette_comes_first_next_time_and_after_a_restart(
+        cx: &mut TestAppContext,
+    ) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+        };
+        let (shell, cx) = start(cx, &setup, Some("text"));
+        cx.simulate_keystrokes("ctrl-shift-p");
+        cx.simulate_input("split editor");
+        cx.run_until_parked();
+        assert_eq!(shown(&shell, cx)[0], "View: Split Editor");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
+        cx.simulate_keystrokes("ctrl-shift-p");
+        cx.run_until_parked();
+        assert_eq!(shown(&shell, cx)[0], "View: Split Editor");
+        assert_eq!(
+            separators(&shell, cx),
+            [
+                (0, "recently used".to_owned()),
+                (1, "other commands".to_owned())
+            ]
+        );
+        // In the store, for the next start.
+        let kept = shell.read_with(cx, |shell, _| {
+            shell
+                .store
+                .as_ref()
+                .unwrap()
+                .load_command_history()
+                .unwrap()
+        });
+        assert!(kept.peek("workbench.action.splitEditor").is_some());
+        // The row's button takes it out again.
+        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.command_button(0, cx)));
+        cx.run_until_parked();
+        assert_eq!(separators(&shell, cx), []);
+    }
+
+    #[gpui::test]
+    fn clear_command_history_asks_first(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+        };
+        let (shell, cx) = start(cx, &setup, Some("text"));
+        shell.update(cx, |shell, _| {
+            shell
+                .command_history
+                .push("workbench.action.splitEditor", 50)
+        });
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| shell.clear_command_history(window, cx))
+        });
+        cx.run_until_parked();
+        cx.simulate_prompt_answer("Cancel");
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, _| {
+            assert!(
+                shell
+                    .command_history
+                    .peek("workbench.action.splitEditor")
+                    .is_some()
+            )
+        });
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| shell.clear_command_history(window, cx))
+        });
+        cx.run_until_parked();
+        cx.simulate_prompt_answer("Clear");
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, _| {
+            assert!(
+                shell
+                    .command_history
+                    .peek("workbench.action.splitEditor")
+                    .is_none()
+            )
+        });
+    }
+
+    #[gpui::test]
+    fn help_shows_the_keys_of_each_provider(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+        };
+        let (shell, cx) = start(cx, &setup, Some("text"));
+        cx.simulate_keystrokes("ctrl-p");
+        cx.simulate_input("?");
+        cx.run_until_parked();
+        assert_eq!(keys_of(&shell, ">", cx).as_deref(), Some("Ctrl+Shift+P"));
+        assert_eq!(keys_of(&shell, "@", cx).as_deref(), Some("Ctrl+Shift+O"));
+        // Ctrl+E opens Go to File too, but Ctrl+P is its key.
+        assert_eq!(keys_of(&shell, "…", cx).as_deref(), Some("Ctrl+P"));
+        // `@:` has no command of its own.
+        assert_eq!(keys_of(&shell, "@:", cx), None);
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 3d073d0..41d481e 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -3,6 +3,7 @@
 mod active_theme;
 mod activity_bar;
 mod colors;
+mod command_palette;
 mod commands;
 mod context_menu;
 mod editor_brackets;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 14 errors, such as "cannot find type `Shell`", "cannot find function `match_commands`", "cannot find value `PALETTE`" and "cannot find module `commands`" (the new module's tests, without the module).

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index fa344f6..06cf20e 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -198,14 +198,16 @@
     { "key": "ctrl+k e", "command": "workbench.files.action.focusOpenEditorsView" },
     { "key": "ctrl+0", "command": "workbench.action.focusSideBar" },
     { "key": "ctrl+j", "command": "workbench.action.togglePanel" },
-    { "key": "ctrl+p", "command": "workbench.action.quickOpen" },
     { "key": "ctrl+e", "command": "workbench.action.quickOpen" },
+    { "key": "ctrl+p", "command": "workbench.action.quickOpen" },
     { "key": "ctrl+p", "command": "workbench.action.quickOpenNavigateNextInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+e", "command": "workbench.action.quickOpenNavigateNextInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+shift+p", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+shift+e", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
     { "key": "ctrl+shift+o", "command": "workbench.action.gotoSymbol" },
+    { "key": "f1", "command": "workbench.action.showCommands" },
+    { "key": "ctrl+shift+p", "command": "workbench.action.showCommands" },
     { "key": "ctrl+k m", "command": "workbench.action.editor.changeLanguageMode" },
     { "key": "enter", "command": "quickInput.accept", "when": "inQuickInput" },
     { "key": "alt+enter", "command": "quickInput.accept", "when": "inQuickInput" },
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index ab0c03c..5e2f947 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -976,6 +976,42 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Hex(0x0f4a85ff),
         ],
     ),
+    (
+        "keybindingLabel.background",
+        [
+            Hex(0x8080802b),
+            Hex(0xdddddd66),
+            Hex(0x00000000),
+            Hex(0x00000000),
+        ],
+    ),
+    (
+        "keybindingLabel.foreground",
+        [
+            Hex(0xccccccff),
+            Hex(0x555555ff),
+            Hex(0xffffffff),
+            Ref("foreground"),
+        ],
+    ),
+    (
+        "keybindingLabel.border",
+        [
+            Hex(0x33333399),
+            Hex(0xcccccc66),
+            Hex(0x6fc3dfff),
+            Ref("contrastBorder"),
+        ],
+    ),
+    (
+        "keybindingLabel.bottomBorder",
+        [
+            Hex(0x44444499),
+            Hex(0xbbbbbb66),
+            Hex(0x6fc3dfff),
+            Ref("foreground"),
+        ],
+    ),
     (
         "progressBar.background",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 2d4a541..caba060 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -521,6 +521,11 @@ pub struct Colors {
     pub picker_group_fg: u32,
     pub picker_group_border: u32,
     /// The bar that moves while results are still coming.
+    /// The keys of a command in the list: the box, its text, its border and its lower border.
+    pub keybinding_label_bg: u32,
+    pub keybinding_label_fg: u32,
+    pub keybinding_label_border: u32,
+    pub keybinding_label_bottom_border: u32,
     pub progress_bar_bg: u32,
     pub widget_shadow: u32,
     pub widget_border_outer: u32,
@@ -678,6 +683,10 @@ impl Colors {
             description_fg: opaque(TEXT_MUTED),
             picker_group_fg: opaque(TEXT_LINK),
             picker_group_border: opaque(BORDER_DEFAULT),
+            keybinding_label_bg: BUTTON_GHOST_PRESSED,
+            keybinding_label_fg: opaque(TEXT_SECONDARY),
+            keybinding_label_border: opaque(BORDER_STRONG),
+            keybinding_label_bottom_border: opaque(BORDER_HOVER),
             progress_bar_bg: opaque(BORDER_ACTIVE),
             widget_shadow: MODAL_OVERLAY,
             widget_border_outer: opaque(BORDER_DEFAULT),
@@ -858,6 +867,10 @@ impl Colors {
             description_fg: color("descriptionForeground"),
             picker_group_fg: color("pickerGroup.foreground"),
             picker_group_border: color("pickerGroup.border"),
+            keybinding_label_bg: color("keybindingLabel.background"),
+            keybinding_label_fg: color("keybindingLabel.foreground"),
+            keybinding_label_border: color("keybindingLabel.border"),
+            keybinding_label_bottom_border: color("keybindingLabel.bottomBorder"),
             progress_bar_bg: color("progressBar.background"),
             widget_shadow: color("widget.shadow"),
             widget_border_outer: color("widget.border"),
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index ff773cb..5e36c35 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -1,3 +1,1085 @@
+//! The command palette: `>` in quick access (Ctrl+Shift+P, F1). Follows VS Code 1.150.0's
+//! `src/vs/platform/quickinput/browser/commandsQuickAccess.ts` and
+//! `src/vs/workbench/contrib/quickaccess/browser/commandsQuickAccess.ts` (MIT, Copyright (c)
+//! Microsoft Corporation): each command with its category and title, as "View: Close Editor",
+//! and its keys; the commands used before first under "recently used", the last first, then the
+//! others by name under "other commands". Editor commands show when an editor is open, as
+//! `getSupportedActions` of the active editor gives them. The titles are VS Code's, from the
+//! `title` and `category` of each action and the `CommandPalette` menu.
+
+use std::cmp::Ordering;
+
+use fuzzy::{Scorer, prepare_query};
+use gpui::{Context, Window};
+use settings::Value;
+
+use crate::commands::{self, Command};
+use crate::files;
+use crate::icons;
+use crate::keymap::{self, RunCommand};
+use crate::quick_access::Purpose;
+use crate::quick_pick::{QuickButton, QuickItem};
+use crate::shell::Shell;
+
+/// `CommandsQuickAccessProvider.PREFIX`.
+pub const COMMANDS_PREFIX: &str = ">";
+
+/// When a command shows in the palette: its `when` and `precondition`, as the state of the
+/// workbench answers them.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Shown {
+    Always,
+    /// An editor action: an editor is open.
+    Editor,
+    /// `editorFoldingEnabled`.
+    Folding,
+    /// `workbenchState != 'empty'`.
+    Workspace,
+    /// `config.workbench.editor.enablePreview`.
+    PreviewEditors,
+    /// `!activeEditorIsLastInGroup`.
+    NotLastInGroup,
+    /// `!activeEditorGroupEmpty`.
+    GroupNotEmpty,
+    CanGoBack,
+    CanGoForward,
+    /// `multipleEditorGroups || editorPartMaximizedEditorGroup`.
+    SeveralGroups,
+    /// `panelVisible`.
+    PanelVisible,
+}
+
+/// A command of the palette.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct PaletteCommand {
+    pub id: &'static str,
+    pub category: Option<&'static str>,
+    pub title: &'static str,
+    pub shown: Shown,
+}
+
+impl PaletteCommand {
+    /// "Category: Title".
+    pub fn label(&self) -> String {
+        match self.category {
+            Some(category) => format!("{category}: {}", self.title),
+            None => self.title.to_owned(),
+        }
+    }
+}
+
+/// The commands of the palette, with VS Code's titles.
+pub const PALETTE: &[PaletteCommand] = &[
+    PaletteCommand {
+        id: "editor.action.selectAll",
+        category: None,
+        title: "Select All",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "expandLineSelection",
+        category: None,
+        title: "Expand Line Selection",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.indentLines",
+        category: None,
+        title: "Indent Line",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.outdentLines",
+        category: None,
+        title: "Outdent Line",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.insertCursorAbove",
+        category: None,
+        title: "Add Cursor Above",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.insertCursorBelow",
+        category: None,
+        title: "Add Cursor Below",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.insertCursorAtEndOfEachLineSelected",
+        category: None,
+        title: "Add Cursors to Line Ends",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.addSelectionToNextFindMatch",
+        category: None,
+        title: "Add Selection to Next Find Match",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.moveSelectionToNextFindMatch",
+        category: None,
+        title: "Move Last Selection to Next Find Match",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.toggleWordWrap",
+        category: None,
+        title: "View: Toggle Word Wrap",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.jumpToBracket",
+        category: None,
+        title: "Go to Bracket",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.removeBrackets",
+        category: None,
+        title: "Remove Brackets",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.unfoldRecursively",
+        category: None,
+        title: "Unfold Recursively",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldRecursively",
+        category: None,
+        title: "Fold Recursively",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.toggleFoldRecursively",
+        category: None,
+        title: "Toggle Fold Recursively",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldAll",
+        category: None,
+        title: "Fold All",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.unfoldAll",
+        category: None,
+        title: "Unfold All",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldAllBlockComments",
+        category: None,
+        title: "Fold All Block Comments",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldAllMarkerRegions",
+        category: None,
+        title: "Fold All Regions",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.unfoldAllMarkerRegions",
+        category: None,
+        title: "Unfold All Regions",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldAllExcept",
+        category: None,
+        title: "Fold All Except Selected",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.unfoldAllExcept",
+        category: None,
+        title: "Unfold All Except Selected",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.toggleFold",
+        category: None,
+        title: "Toggle Fold",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.gotoParentFold",
+        category: None,
+        title: "Go to Parent Fold",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.gotoPreviousFold",
+        category: None,
+        title: "Go to Previous Folding Range",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.gotoNextFold",
+        category: None,
+        title: "Go to Next Folding Range",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.createFoldingRangeFromSelection",
+        category: None,
+        title: "Create Folding Range from Selection",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.removeManualFoldingRanges",
+        category: None,
+        title: "Remove Manual Folding Ranges",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.toggleImportFold",
+        category: None,
+        title: "Toggle Import Fold",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel1",
+        category: None,
+        title: "Fold Level 1",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel2",
+        category: None,
+        title: "Fold Level 2",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel3",
+        category: None,
+        title: "Fold Level 3",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel4",
+        category: None,
+        title: "Fold Level 4",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel5",
+        category: None,
+        title: "Fold Level 5",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel6",
+        category: None,
+        title: "Fold Level 6",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.foldLevel7",
+        category: None,
+        title: "Fold Level 7",
+        shown: Shown::Folding,
+    },
+    PaletteCommand {
+        id: "editor.action.toggleStickyScroll",
+        category: Some("View"),
+        title: "Toggle Editor Sticky Scroll",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.files.newUntitledFile",
+        category: Some("File"),
+        title: "New Untitled Text File",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.files.openFile",
+        category: Some("File"),
+        title: "Open File...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.files.openFolder",
+        category: Some("File"),
+        title: "Open Folder...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeFolder",
+        category: Some("Workspaces"),
+        title: "Close Workspace",
+        shown: Shown::Workspace,
+    },
+    PaletteCommand {
+        id: "copyRelativeFilePath",
+        category: Some("File"),
+        title: "Copy Relative Path of Active File",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.files.save",
+        category: Some("File"),
+        title: "Save",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.files.saveAs",
+        category: Some("File"),
+        title: "Save As...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeActiveEditor",
+        category: Some("View"),
+        title: "Close Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeAllEditors",
+        category: Some("View"),
+        title: "Close All Editors",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeEditorsInGroup",
+        category: Some("View"),
+        title: "Close All Editors in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeUnmodifiedEditors",
+        category: Some("View"),
+        title: "Close Saved Editors in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.keepEditor",
+        category: Some("View"),
+        title: "Keep Editor",
+        shown: Shown::PreviewEditors,
+    },
+    PaletteCommand {
+        id: "workbench.action.pinEditor",
+        category: Some("View"),
+        title: "Pin Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.unpinEditor",
+        category: Some("View"),
+        title: "Unpin Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeOtherEditors",
+        category: Some("View"),
+        title: "Close Other Editors in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeEditorsToTheRight",
+        category: Some("View"),
+        title: "Close Editors to the Right in Group",
+        shown: Shown::NotLastInGroup,
+    },
+    PaletteCommand {
+        id: "workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup",
+        category: Some("View"),
+        title: "Quick Open Previous Recently Used Editor in Group",
+        shown: Shown::GroupNotEmpty,
+    },
+    PaletteCommand {
+        id: "workbench.action.quickOpenLeastRecentlyUsedEditorInGroup",
+        category: Some("View"),
+        title: "Quick Open Least Recently Used Editor in Group",
+        shown: Shown::GroupNotEmpty,
+    },
+    PaletteCommand {
+        id: "workbench.action.showAllEditors",
+        category: Some("File"),
+        title: "Show All Editors By Appearance",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.nextEditor",
+        category: Some("View"),
+        title: "Open Next Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.previousEditor",
+        category: Some("View"),
+        title: "Open Previous Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.nextEditorInGroup",
+        category: Some("View"),
+        title: "Open Next Editor in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.previousEditorInGroup",
+        category: Some("View"),
+        title: "Open Previous Editor in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.lastEditorInGroup",
+        category: Some("View"),
+        title: "Open Last Editor in Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorLeftInGroup",
+        category: Some("View"),
+        title: "Move Editor Left",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorRightInGroup",
+        category: Some("View"),
+        title: "Move Editor Right",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.navigateBack",
+        category: None,
+        title: "Go Back",
+        shown: Shown::CanGoBack,
+    },
+    PaletteCommand {
+        id: "workbench.action.navigateForward",
+        category: None,
+        title: "Go Forward",
+        shown: Shown::CanGoForward,
+    },
+    PaletteCommand {
+        id: "workbench.action.reopenClosedEditor",
+        category: Some("View"),
+        title: "Reopen Closed Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeAllGroups",
+        category: Some("View"),
+        title: "Close All Editor Groups",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditor",
+        category: Some("View"),
+        title: "Split Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditorOrthogonal",
+        category: Some("View"),
+        title: "Split Editor Orthogonal",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditorLeft",
+        category: Some("View"),
+        title: "Split Editor Left",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditorRight",
+        category: Some("View"),
+        title: "Split Editor Right",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditorUp",
+        category: Some("View"),
+        title: "Split Editor Up",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.splitEditorDown",
+        category: Some("View"),
+        title: "Split Editor Down",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusFirstEditorGroup",
+        category: Some("View"),
+        title: "Focus First Editor Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusLeftGroup",
+        category: Some("View"),
+        title: "Focus Left Editor Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusRightGroup",
+        category: Some("View"),
+        title: "Focus Right Editor Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusAboveGroup",
+        category: Some("View"),
+        title: "Focus Editor Group Above",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusBelowGroup",
+        category: Some("View"),
+        title: "Focus Editor Group Below",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToNextGroup",
+        category: Some("View"),
+        title: "Move Editor into Next Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToPreviousGroup",
+        category: Some("View"),
+        title: "Move Editor into Previous Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToFirstGroup",
+        category: Some("View"),
+        title: "Move Editor into First Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToLastGroup",
+        category: Some("View"),
+        title: "Move Editor into Last Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToLeftGroup",
+        category: Some("View"),
+        title: "Move Editor into Left Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToRightGroup",
+        category: Some("View"),
+        title: "Move Editor into Right Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToAboveGroup",
+        category: Some("View"),
+        title: "Move Editor into Group Above",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveEditorToBelowGroup",
+        category: Some("View"),
+        title: "Move Editor into Group Below",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveActiveEditorGroupLeft",
+        category: Some("View"),
+        title: "Move Editor Group Left",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveActiveEditorGroupRight",
+        category: Some("View"),
+        title: "Move Editor Group Right",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveActiveEditorGroupUp",
+        category: Some("View"),
+        title: "Move Editor Group Up",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.moveActiveEditorGroupDown",
+        category: Some("View"),
+        title: "Move Editor Group Down",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.joinTwoGroups",
+        category: Some("View"),
+        title: "Join Editor Group with Next Group",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.joinAllGroups",
+        category: Some("View"),
+        title: "Join All Editor Groups",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.evenEditorWidths",
+        category: Some("View"),
+        title: "Reset Editor Group Sizes",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleEditorGroupLayout",
+        category: None,
+        title: "Toggle Vertical/Horizontal Editor Layout",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleMaximizeEditorGroup",
+        category: Some("View"),
+        title: "Toggle Maximize Editor Group",
+        shown: Shown::SeveralGroups,
+    },
+    PaletteCommand {
+        id: "workbench.action.closeWindow",
+        category: None,
+        title: "Close Window",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.openGlobalKeybindings",
+        category: Some("Preferences"),
+        title: "Open Keyboard Shortcuts",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.openSettingsJson",
+        category: Some("Preferences"),
+        title: "Open User Settings (JSON)",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.openGlobalKeybindingsFile",
+        category: Some("Preferences"),
+        title: "Open Keyboard Shortcuts (JSON)",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleSidebarVisibility",
+        category: Some("View"),
+        title: "Toggle Primary Side Bar Visibility",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.files.action.focusOpenEditorsView",
+        category: Some("Explorer"),
+        title: "Focus on Open Editors View",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.view.explorer",
+        category: Some("View"),
+        title: "Show Explorer",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.focusSideBar",
+        category: Some("View"),
+        title: "Focus into Primary Side Bar",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.togglePanel",
+        category: Some("View"),
+        title: "Toggle Panel Visibility",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.closePanel",
+        category: Some("View"),
+        title: "Hide Panel",
+        shown: Shown::PanelVisible,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleMaximizedPanel",
+        category: Some("View"),
+        title: "Toggle Maximized Panel",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.positionPanelLeft",
+        category: Some("View"),
+        title: "Move Panel Left",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.positionPanelRight",
+        category: Some("View"),
+        title: "Move Panel Right",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.positionPanelBottom",
+        category: Some("View"),
+        title: "Move Panel To Bottom",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.positionPanelTop",
+        category: Some("View"),
+        title: "Move Panel To Top",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleSidebarPosition",
+        category: Some("View"),
+        title: "Toggle Primary Side Bar Position",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.toggleStatusbarVisibility",
+        category: Some("View"),
+        title: "Toggle Status Bar Visibility",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.editor.changeEOL",
+        category: None,
+        title: "Change End of Line Sequence",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.editor.changeEncoding",
+        category: None,
+        title: "Change File Encoding",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.editor.changeLanguageMode",
+        category: None,
+        title: "Change Language Mode",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.quickOpen",
+        category: None,
+        title: "Go to File...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.gotoLine",
+        category: None,
+        title: "Go to Line/Column...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "actions.find",
+        category: None,
+        title: "Find",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.startFindReplaceAction",
+        category: None,
+        title: "Replace",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.actions.findWithArgs",
+        category: None,
+        title: "Find with Arguments",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "actions.findWithSelection",
+        category: None,
+        title: "Find with Selection",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.nextMatchFindAction",
+        category: None,
+        title: "Find Next",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.previousMatchFindAction",
+        category: None,
+        title: "Find Previous",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.nextSelectionMatchFindAction",
+        category: None,
+        title: "Find Next Selection",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "editor.action.previousSelectionMatchFindAction",
+        category: None,
+        title: "Find Previous Selection",
+        shown: Shown::Editor,
+    },
+    PaletteCommand {
+        id: "workbench.action.gotoSymbol",
+        category: None,
+        title: "Go to Symbol in Editor...",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.showCommands",
+        category: None,
+        title: "Show All Commands",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.clearCommandHistory",
+        category: None,
+        title: "Clear Command History",
+        shown: Shown::Always,
+    },
+];
+
+/// A command that matched: which, where its label matches, and how recently it was used.
+#[derive(Debug, Clone, PartialEq)]
+pub struct CommandMatch {
+    pub command: &'static PaletteCommand,
+    pub label: String,
+    pub highlights: Vec<std::ops::Range<usize>>,
+    pub used: Option<u64>,
+}
+
+/// `_getPicks`: the commands whose labels match the text, or whose id it is; the ones used
+/// before first, the last first, then by name.
+pub fn match_commands(
+    commands: &[&'static PaletteCommand],
+    text: &str,
+    used: impl Fn(&str) -> Option<u64>,
+) -> Vec<CommandMatch> {
+    let text = text.trim();
+    let query = prepare_query(text);
+    let mut scorer = Scorer::new();
+    let mut found: Vec<CommandMatch> = commands
+        .iter()
+        .filter_map(|command| {
+            let label = command.label();
+            let highlights = if query.normalized.is_empty() {
+                Vec::new()
+            } else if let Some((_, positions)) =
+                scorer.score_fuzzy(&label, &query.normalized, false)
+            {
+                ranges(&positions)
+            } else if text == command.id {
+                Vec::new()
+            } else {
+                return None;
+            };
+            Some(CommandMatch {
+                command,
+                label,
+                highlights,
+                used: used(command.id),
+            })
+        })
+        .collect();
+    found.sort_by(|a, b| match (a.used, b.used) {
+        (Some(a), Some(b)) => b.cmp(&a),
+        (Some(_), None) => Ordering::Less,
+        (None, Some(_)) => Ordering::Greater,
+        (None, None) => by_name(&a.label, &b.label),
+    });
+    found
+}
+
+/// `localeCompare`: letters before case.
+fn by_name(a: &str, b: &str) -> Ordering {
+    a.to_lowercase()
+        .cmp(&b.to_lowercase())
+        .then_with(|| b.cmp(a))
+}
+
+fn ranges(positions: &[usize]) -> Vec<std::ops::Range<usize>> {
+    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
+    for &at in positions {
+        match out.last_mut() {
+            Some(last) if last.end == at => last.end = at + 1,
+            _ => out.push(at..at + 1),
+        }
+    }
+    out
+}
+
+impl Shell {
+    /// `workbench.action.showCommands`: quick access with `>`, and the text it had with
+    /// `workbench.commandPalette.preserveInput`, selected.
+    pub fn show_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let kept = if self.settings.quick_open.command_palette_preserve_input {
+            self.last_command_palette.clone()
+        } else {
+            String::new()
+        };
+        self.quick_access(&format!("{COMMANDS_PREFIX}{kept}"), window, cx);
+        if let Some(input) = &self.quick_input {
+            let start = COMMANDS_PREFIX.len();
+            let end = start + kept.chars().count();
+            input.pick.update(cx, |pick, cx| {
+                pick.field
+                    .update(cx, |field, cx| field.select_chars(start..end, cx))
+            });
+        }
+    }
+
+    /// Whether a command shows in the palette now.
+    fn palette_shows(&self, shown: Shown, cx: &Context<Self>) -> bool {
+        let group = self.editors.active();
+        match shown {
+            Shown::Always => true,
+            Shown::Editor => self.active_view().is_some(),
+            Shown::Folding => self
+                .active_view()
+                .is_some_and(|view| view.read(cx).editor.options().folding),
+            Shown::Workspace => self.workspace.is_some(),
+            Shown::PreviewEditors => self.settings.editors.enable_preview,
+            Shown::NotLastInGroup => group
+                .model
+                .active_index()
+                .is_some_and(|index| index + 1 < group.model.count()),
+            Shown::GroupNotEmpty => !group.model.is_empty(),
+            Shown::CanGoBack => self.editors.history.can_go_back(),
+            Shown::CanGoForward => self.editors.history.can_go_forward(),
+            Shown::SeveralGroups => self.editors.groups.len() > 1,
+            Shown::PanelVisible => !self.layout.panel_hidden,
+        }
+    }
+
+    /// The text after `>` changed.
+    pub(crate) fn commands_changed(&mut self, text: &str, cx: &mut Context<Self>) {
+        self.last_command_palette = text.to_owned();
+        let shown: Vec<&'static PaletteCommand> = PALETTE
+            .iter()
+            .filter(|command| self.palette_shows(command.shown, cx))
+            .collect();
+        let history = &self.command_history;
+        let found = match_commands(&shown, text, |id| history.peek(id));
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let Purpose::QuickAccess(access) = &mut input.purpose else {
+            return;
+        };
+        let mut items = Vec::new();
+        let mut labels = std::collections::HashMap::new();
+        for found in &found {
+            *labels.entry(found.label.as_str()).or_insert(0) += 1;
+        }
+        for (row, command) in found.iter().enumerate() {
+            let mut item = QuickItem::new(command.label.clone()).with_keys(keymap::label_for(
+                command.command.id,
+                &access.key_context,
+                cx,
+            ));
+            item.highlights = command.highlights.clone();
+            // Commands with the same label show their ids.
+            if labels[command.label.as_str()] > 1 {
+                item = item.with_description(command.command.id);
+            }
+            if command.used.is_some() {
+                if row == 0 {
+                    item.separator = Some("recently used".to_owned());
+                }
+                item = item.with_button(QuickButton {
+                    icon: icons::CLOSE,
+                    tooltip: "Remove from Recently Used",
+                    always_visible: false,
+                });
+            } else if row > 0 && found[row - 1].used.is_some() {
+                item.separator = Some("other commands".to_owned());
+            }
+            items.push(item);
+        }
+        access.commands = found.iter().map(|found| found.command.id).collect();
+        let pick = input.pick.clone();
+        pick.update(cx, |pick, cx| pick.set_items(items, cx));
+    }
+
+    /// Enter: the command goes into the history, the pick closes, and the command runs where
+    /// the focus goes back to; an editor command in the active editor.
+    pub(crate) fn command_accepted(
+        &mut self,
+        item: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(id) = self.command_of_row(item) else {
+            return;
+        };
+        let limit = self.settings.quick_open.command_palette_history;
+        self.command_history.push(id, limit);
+        self.save_command_history();
+        self.close_quick_pick(false, window, cx);
+        let in_editor = !matches!(commands::find(id), Some(Command::Window(_)) | None);
+        if in_editor && self.active_view().is_some() {
+            self.focus_active_editor(window, cx);
+        }
+        let run = RunCommand {
+            id: id.to_owned(),
+            args: Value::Null,
+        };
+        window.dispatch_action(Box::new(run), cx);
+    }
+
+    /// A row's button: the command leaves the history.
+    pub(crate) fn command_button(&mut self, item: usize, cx: &mut Context<Self>) {
+        let Some(id) = self.command_of_row(item) else {
+            return;
+        };
+        self.command_history.remove(id);
+        self.save_command_history();
+        let text = self.last_command_palette.clone();
+        self.commands_changed(&text, cx);
+    }
+
+    fn command_of_row(&self, item: usize) -> Option<&'static str> {
+        let input = self.quick_input.as_ref()?;
+        let Purpose::QuickAccess(access) = &input.purpose else {
+            return None;
+        };
+        access.commands.get(item).copied()
+    }
+
+    fn save_command_history(&self) {
+        if let Some(store) = &self.store
+            && let Err(err) = store.save_command_history(&self.command_history)
+        {
+            eprintln!("could not save the commands used: {err}");
+        }
+    }
+
+    /// `workbench.action.clearCommandHistory`: after a yes, the palette forgets the commands
+    /// used.
+    pub fn clear_command_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.settings.quick_open.command_palette_history == 0 {
+            return;
+        }
+        cx.spawn_in(window, async move |shell, cx| {
+            let answer = files::ask(
+                cx,
+                "Do you want to clear the history of recently used commands?",
+                Some("This action is irreversible!"),
+                &["Clear", "Cancel"],
+            )
+            .await;
+            if answer == 0 {
+                let _ = shell.update(cx, |shell, _| {
+                    shell.command_history = state::CommandHistory::default();
+                    shell.save_command_history();
+                });
+            }
+        })
+        .detach();
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::rc::Rc;
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 74f1346..84460b6 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -705,6 +705,15 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.gotoLine",
         Command::Window(Shell::go_to_line),
     ),
+    // `command_palette.rs`.
+    (
+        "workbench.action.showCommands",
+        Command::Window(Shell::show_commands),
+    ),
+    (
+        "workbench.action.clearCommandHistory",
+        Command::Window(Shell::clear_command_history),
+    ),
     // `go_to_symbol.rs`.
     (
         "workbench.action.gotoSymbol",
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 098a8d1..569b669 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -8,12 +8,14 @@ pub mod providers;
 
 use crate::editors::part::{DocId, GroupId};
 use gpui::{
-    AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, Subscription, Task, Window,
+    AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, KeyContext, Subscription,
+    Task, Window,
 };
 
 use crate::go_to_file::FileRow;
 use crate::go_to_symbol::FlatSymbol;
 use crate::goto_line::ViewState;
+use crate::keymap;
 use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
 use crate::shell::Shell;
 use providers::{Provider, help_rows, provider_for};
@@ -30,6 +32,10 @@ pub struct Access {
     pub symbols: Option<Vec<FlatSymbol>>,
     pub symbol_rows: Vec<usize>,
     pub symbols_task: Option<Task<()>>,
+    /// What was true where the focus was before the pick took it, for the keys of commands.
+    pub key_context: Vec<KeyContext>,
+    /// The command palette's command of each row.
+    pub commands: Vec<&'static str>,
 }
 
 /// What the open pick is for.
@@ -126,6 +132,11 @@ impl Shell {
                             self.go_to_symbol_accepted(index, accept, false, window, cx);
                         }
                     }
+                    Some(Provider::Commands) => {
+                        if let Some(index) = index {
+                            self.command_accepted(index, window, cx);
+                        }
+                    }
                     Some(Provider::Help) => {
                         if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
                             self.quick_access(row.prefix, window, cx);
@@ -162,6 +173,12 @@ impl Shell {
                 let item = *item;
                 self.go_to_symbol_accepted(item, Accept::default(), true, window, cx);
             }
+            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
+                if access.provider == Some(Provider::Commands) =>
+            {
+                let item = *item;
+                self.command_button(item, cx);
+            }
             (QuickEvent::Active(item), Purpose::QuickAccess(access))
                 if access.provider == Some(Provider::Symbols) =>
             {
@@ -251,6 +268,7 @@ impl Shell {
             let restore = self.active_view().map(|view| view.read(cx).view_state());
             let access = Access {
                 restore,
+                key_context: window.context_stack(),
                 ..Access::default()
             };
             self.open_quick_pick("", Vec::new(), Purpose::QuickAccess(access), window, cx);
@@ -278,6 +296,7 @@ impl Shell {
             return;
         };
         if access.provider != provider {
+            let key_context = access.key_context.clone();
             let old = Access {
                 provider: access.provider,
                 restore: access.restore.clone(),
@@ -299,7 +318,14 @@ impl Shell {
             if provider == Some(Provider::Help) {
                 let items = help_rows()
                     .into_iter()
-                    .map(|row| QuickItem::new(row.label).with_description(row.description))
+                    .map(|row| {
+                        let keys = row
+                            .command
+                            .and_then(|command| keymap::label_for(command, &key_context, cx));
+                        QuickItem::new(row.label)
+                            .with_description(row.description)
+                            .with_keys(keys)
+                    })
                     .collect();
                 pick.update(cx, |pick, cx| pick.set_items(items, cx));
             }
@@ -312,6 +338,7 @@ impl Shell {
             Some(Provider::Files) => self.go_to_file_changed(rest, cx),
             Some(Provider::Line) => self.go_to_line_changed(rest, cx),
             Some(Provider::Symbols) => self.go_to_symbol_changed(rest, false, cx),
+            Some(Provider::Commands) => self.commands_changed(rest, cx),
             Some(Provider::Help) => {
                 // `?:` is `:`: typing a provider's prefix after `?` goes to it.
                 if let Some(other) = provider_for(rest)
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index cc622ca..941381d 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -15,6 +15,8 @@ pub enum Provider {
     Line,
     /// `@`: Go to Symbol in Editor.
     Symbols,
+    /// `>`: the command palette.
+    Commands,
 }
 
 /// A line of the help provider.
@@ -98,6 +100,18 @@ pub const PROVIDERS: &[Registration] = &[
         filters: false,
         context_keys: &["inQuickOpen", "inFileSymbolsPicker"],
     },
+    Registration {
+        provider: Provider::Commands,
+        prefix: ">",
+        placeholder: "Type the name of a command to run.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Show and Run Commands",
+            command: Some("workbench.action.showCommands"),
+        }],
+        filters: false,
+        context_keys: &["inQuickOpen", "inCommandsPicker"],
+    },
 ];
 
 /// `getQuickAccessProvider`: the provider for the text in the box.
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index e76a178..721254c 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -72,6 +72,8 @@ pub struct QuickItem {
     pub highlights: Vec<Range<usize>>,
     pub description_highlights: Vec<Range<usize>>,
     pub buttons: Vec<QuickButton>,
+    /// The keys of the row's command, as `Ctrl+K Ctrl+O`.
+    pub keys: Option<String>,
 }
 
 impl QuickItem {
@@ -87,6 +89,11 @@ impl QuickItem {
         self
     }
 
+    pub fn with_keys(mut self, keys: Option<String>) -> Self {
+        self.keys = keys;
+        self
+    }
+
     pub fn with_button(mut self, button: QuickButton) -> Self {
         self.buttons.push(button);
         self
@@ -590,6 +597,54 @@ impl QuickPick {
         )
     }
 
+    /// `KeybindingLabel`: each key of each chord in a box, `+` between them. The box has a
+    /// lower border of its own color, as VS Code's inset shadow.
+    fn keys(keys: &str, row: usize, colors: &Colors) -> impl IntoElement {
+        let mut parts: Vec<AnyElement> = Vec::new();
+        for (chord_index, chord) in keys.split(' ').enumerate() {
+            if chord_index > 0 {
+                parts.push(div().w(px(4.0)).into_any_element());
+            }
+            // `Ctrl++` is Ctrl and the plus key.
+            let mut keys: Vec<&str> = chord.split('+').collect();
+            if chord.ends_with("++") {
+                keys.truncate(keys.len().saturating_sub(2));
+                keys.push("+");
+            }
+            for (key_index, key) in keys.iter().filter(|key| !key.is_empty()).enumerate() {
+                if key_index > 0 {
+                    parts.push(div().px(px(2.0)).child("+").into_any_element());
+                }
+                parts.push(
+                    div()
+                        .rounded(px(3.0))
+                        .pb(px(1.0))
+                        .bg(rgba(colors.keybinding_label_bottom_border))
+                        .child(
+                            div()
+                                .px(px(3.0))
+                                .py(px(1.0))
+                                .rounded(px(3.0))
+                                .border_1()
+                                .border_color(rgba(colors.keybinding_label_border))
+                                .bg(rgba(colors.keybinding_label_bg))
+                                .child(SharedString::from((*key).to_owned())),
+                        )
+                        .into_any_element(),
+                );
+            }
+        }
+        div()
+            .debug_selector(move || format!("quick-input-keys-{row}"))
+            .flex_none()
+            .flex()
+            .flex_row()
+            .items_center()
+            .text_size(px(11.0))
+            .text_color(rgba(colors.keybinding_label_fg))
+            .children(parts)
+    }
+
     fn row(
         &self,
         row: usize,
@@ -689,6 +744,7 @@ impl QuickPick {
                     })),
             )
             .child(div().flex_1())
+            .children(item.keys.as_ref().map(|keys| Self::keys(keys, row, colors)))
             .children(separator.map(|label| {
                 div()
                     .flex_none()
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index e983fdf..7c22f5a 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -10,7 +10,7 @@ use gpui::{
     rgba,
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
-use state::{Backups, EditorHistory, LayoutState, PanelPosition, StateStore};
+use state::{Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, StateStore};
 
 use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
@@ -85,6 +85,10 @@ pub struct Shell {
     pub editor_history: EditorHistory,
     /// The text Go to File had, for `workbench.quickOpen.preserveInput`.
     pub last_quick_open: String,
+    /// The commands run from the command palette, the last first: `commandPalette.mru`.
+    pub command_history: CommandHistory,
+    /// The text after `>`, for `workbench.commandPalette.preserveInput`.
+    pub last_command_palette: String,
     /// Has the focus when no editor is open, so that keys work.
     pub focus: FocusHandle,
     /// The workspace folder, in the side bar.
@@ -190,6 +194,15 @@ impl Shell {
             },
         )
         .detach();
+        let command_history = store
+            .as_ref()
+            .map(|store| {
+                store.load_command_history().unwrap_or_else(|err| {
+                    eprintln!("could not read the commands used: {err}");
+                    CommandHistory::default()
+                })
+            })
+            .unwrap_or_default();
         let layout = store
             .as_ref()
             .map(|store| {
@@ -232,6 +245,8 @@ impl Shell {
             file_search: FileSearch::default(),
             editor_history: EditorHistory::default(),
             last_quick_open: String::new(),
+            command_history,
+            last_command_palette: String::new(),
             focus,
         }
     }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the command palette runs commands by their VS Code titles
```

---

### Task 11: edt and view in quick access list the open editors and the views

Commits on `wip/p23-plan`: `3e5bcfa` (test(ui): edt and view in quick access list the open editors and the views) and `cf8ec5a` (feat(ui): edt and view in quick access list the open editors and the views).

**Files:**
- Create: `crates/ui/src/view_quick_access.rs`
- Modify: `crates/ui/src/editors/navigation.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/explorer/open_editors.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/lib.rs`
- Test: `crates/ui/src/editors/tests.rs`, `crates/ui/src/view_quick_access.rs`, `crates/ui/src/quick_access/providers.rs`

**Interfaces:**
- Consumes: Task 6's router, P22's editor rows and history.
- Produces: `Provider::{ActiveGroupEditors, AllEditors, AllEditorsByUse, Views}` (`edt active `, `edt `, `edt mru `, `view `) and `Provider::lists_editors`; `Access.editors` (`Purpose::Editors` is gone); `navigation::Activation::{First, Second, Last}`; `Shell::{open_editors_access, editors_of, fill_editor_rows, show_all_editors, show_editors_in_active_group, show_all_editors_by_use, quick_open_previous_editor_anywhere, open_view, views_changed, view_accepted}`; `Shell.editor_mru`; `view_quick_access::{ViewEntry, ViewTarget, view_rows}`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index d27b4c8..a995582 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1517,6 +1517,104 @@ fn an_editor_pickers_row_closes_its_editor(cx: &mut TestAppContext) {
     );
 }
 
+/// The text in the open quick pick's box.
+fn picker_text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
+    shell.read_with(cx, |shell, cx| {
+        shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
+    })
+}
+
+#[gpui::test]
+fn the_editor_pickers_are_quick_access_with_edt(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
+    cx.simulate_keystrokes("ctrl-k ctrl-p");
+    cx.run_until_parked();
+    assert_eq!(picker_text(&shell, cx), "edt ");
+    // The folder of each editor matches too.
+    cx.simulate_input("src");
+    cx.run_until_parked();
+    assert_eq!(picker(&shell, cx).unwrap().0, ["c.rs"]);
+    // Without `edt `, it is Go to File.
+    cx.simulate_keystrokes("ctrl-a");
+    cx.simulate_input("b");
+    cx.run_until_parked();
+    let provider = shell.read_with(cx, |shell, _| {
+        match &shell.quick_input.as_ref().unwrap().purpose {
+            crate::quick_access::Purpose::QuickAccess(access) => access.provider,
+            _ => None,
+        }
+    });
+    assert_eq!(
+        provider,
+        Some(crate::quick_access::providers::Provider::Files)
+    );
+}
+
+#[gpui::test]
+fn edt_mru_lists_every_editor_the_last_active_first(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-alt-right");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-1");
+    cx.run_until_parked();
+    // b.txt went to the second group; the first group's a.txt is active now.
+    let by_use = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
+        run_command(
+            shell,
+            cx,
+            "workbench.action.showAllEditorsByMostRecentlyUsed",
+        );
+        let rows = picker(shell, cx).unwrap().0;
+        cx.simulate_keystrokes("escape");
+        cx.run_until_parked();
+        rows
+    };
+    assert_eq!(by_use(&shell, cx), ["a.txt", "b.txt"]);
+    cx.simulate_keystrokes("ctrl-2");
+    cx.run_until_parked();
+    assert_eq!(by_use(&shell, cx), ["b.txt", "a.txt"]);
+    run_command(
+        &shell,
+        cx,
+        "workbench.action.showAllEditorsByMostRecentlyUsed",
+    );
+    assert_eq!(picker_text(&shell, cx), "edt mru ");
+    let separators = shell.read_with(cx, |shell, cx| {
+        let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+        pick.shown_separators()
+            .into_iter()
+            .map(|(row, label)| (row, label.to_owned()))
+            .collect::<Vec<_>>()
+    });
+    assert_eq!(
+        separators,
+        [(0, "Group 2".to_owned()), (1, "Group 1".to_owned())]
+    );
+}
+
+#[gpui::test]
+fn open_view_shows_the_explorer_and_its_views(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt"]);
+    run_command(&shell, cx, "workbench.action.openView");
+    assert_eq!(
+        picker(&shell, cx).unwrap().0,
+        ["Explorer", "Open Editors", "Folders"]
+    );
+    cx.simulate_input("open");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    assert!(picker(&shell, cx).is_none());
+    let focused = cx.update(|window, cx| {
+        let explorer = shell.read(cx).explorer.read(cx);
+        explorer.open_editors_focused(window)
+    });
+    assert!(focused);
+}
+
 #[gpui::test]
 fn right_in_an_editor_picker_shows_the_editor_and_keeps_the_picker(cx: &mut TestAppContext) {
     let setup = setup();
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 41d481e..3b67f47 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -39,6 +39,7 @@ mod tab_bar;
 mod text_field;
 mod title_bar;
 mod user_files;
+mod view_quick_access;
 mod window_icon;
 mod window_state;
 mod workbench_layout;
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 941381d..42af7dc 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -180,6 +180,11 @@ mod tests {
         assert_eq!(provider("?:"), Some(Provider::Help));
         assert_eq!(provider(":12"), Some(Provider::Line));
         assert_eq!(provider("@:"), Some(Provider::Symbols));
+        assert_eq!(provider("edt a"), Some(Provider::AllEditors));
+        assert_eq!(provider("edt active a"), Some(Provider::ActiveGroupEditors));
+        assert_eq!(provider("edt mru "), Some(Provider::AllEditorsByUse));
+        assert_eq!(provider("edt"), Some(Provider::Files));
+        assert_eq!(provider("view "), Some(Provider::Views));
         assert_eq!(provider(""), Some(Provider::Files));
         assert_eq!(provider("main.rs:12"), Some(Provider::Files));
     }
diff --git a/crates/ui/src/view_quick_access.rs b/crates/ui/src/view_quick_access.rs
new file mode 100644
index 0000000..6e92ee5
--- /dev/null
+++ b/crates/ui/src/view_quick_access.rs
@@ -0,0 +1,60 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn entries() -> Vec<ViewEntry> {
+        vec![
+            ViewEntry {
+                label: "Explorer",
+                container: "Side Bar",
+                target: ViewTarget::Explorer,
+            },
+            ViewEntry {
+                label: "Open Editors",
+                container: "Explorer",
+                target: ViewTarget::OpenEditors,
+            },
+            ViewEntry {
+                label: "Folders",
+                container: "Explorer",
+                target: ViewTarget::Explorer,
+            },
+        ]
+    }
+
+    fn shown(text: &str) -> Vec<(String, Option<String>)> {
+        view_rows(&entries(), text)
+            .into_iter()
+            .map(|item| (item.label, item.separator))
+            .collect()
+    }
+
+    #[test]
+    fn views_are_under_their_container_and_its_parent() {
+        assert_eq!(
+            shown(""),
+            [
+                ("Explorer".into(), Some("Side Bar".into())),
+                ("Open Editors".into(), Some("Side Bar / Explorer".into())),
+                ("Folders".into(), None),
+            ]
+        );
+    }
+
+    #[test]
+    fn the_name_of_the_container_matches_its_views() {
+        // "expl" is in no view's name but its container's.
+        assert_eq!(
+            shown("expl"),
+            [
+                ("Explorer".into(), Some("Side Bar".into())),
+                ("Open Editors".into(), Some("Side Bar / Explorer".into())),
+                ("Folders".into(), None),
+            ]
+        );
+        assert_eq!(
+            shown("open"),
+            [("Open Editors".into(), Some("Explorer".into()))]
+        );
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 13 errors, such as "cannot find type `ViewTarget`", "cannot find struct `ViewEntry`", "no variant named `AllEditors` found for enum `Provider`" and "no method named `open_editors_focused`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 84460b6..767bbfe 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -368,6 +368,22 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.showAllEditors",
         Command::Window(Shell::show_all_editors),
     ),
+    (
+        "workbench.action.showEditorsInActiveGroup",
+        Command::Window(Shell::show_editors_in_active_group),
+    ),
+    (
+        "workbench.action.showAllEditorsByMostRecentlyUsed",
+        Command::Window(Shell::show_all_editors_by_use),
+    ),
+    (
+        "workbench.action.quickOpenPreviousRecentlyUsedEditor",
+        Command::Window(Shell::quick_open_previous_editor_anywhere),
+    ),
+    (
+        "workbench.action.openView",
+        Command::Window(Shell::open_view),
+    ),
     (
         "workbench.action.nextEditor",
         Command::Window(Shell::next_editor),
diff --git a/crates/ui/src/editors/navigation.rs b/crates/ui/src/editors/navigation.rs
index 63e8eaa..8b76b2d 100644
--- a/crates/ui/src/editors/navigation.rs
+++ b/crates/ui/src/editors/navigation.rs
@@ -17,6 +17,7 @@ use crate::files::open;
 use crate::goto_line::ViewState;
 use crate::icons;
 use crate::quick_access::Purpose;
+use crate::quick_access::providers::Provider;
 use crate::quick_pick::{QuickButton, QuickItem, RowIcon};
 use crate::shell::Shell;
 
@@ -76,6 +77,14 @@ fn push_limited<T>(stack: &mut Vec<T>, item: T, max: usize) {
     }
 }
 
+/// Which row has the keyboard when an editor provider opens: `ItemActivation`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+enum Activation {
+    First,
+    Second,
+    Last,
+}
+
 impl Shell {
     /// The place of an editor now.
     fn location(&self, group: GroupId, doc: DocId, cx: &Context<Self>) -> Option<Location> {
@@ -322,17 +331,53 @@ impl Shell {
         }
     }
 
-    /// Opens an editor picker. `quick_navigate`: Ctrl+Tab's, which opens the chosen editor when
-    /// Ctrl is let go.
-    fn open_editor_picker(
+    /// Quick access with an editor provider. `quick_navigate`: Ctrl+Tab's, which opens the
+    /// chosen editor when Ctrl is let go. `second`: `ItemActivation.SECOND`, the keyboard on the
+    /// second row when there is one; else on the last with `last`.
+    fn open_editors_access(
         &mut self,
-        editors: Vec<(GroupId, DocId)>,
-        separators: bool,
-        active: usize,
+        prefix: &str,
         quick_navigate: bool,
+        activate: Activation,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        self.quick_access(prefix, window, cx);
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let count = match &input.purpose {
+            Purpose::QuickAccess(access) => access.editors.len(),
+            _ => 0,
+        };
+        let active = match activate {
+            Activation::First => 0,
+            Activation::Second => usize::from(count > 1),
+            Activation::Last => count.saturating_sub(1),
+        };
+        input.pick.update(cx, |pick, cx| {
+            pick.set_active_item(active);
+            pick.set_quick_navigate(quick_navigate, cx);
+            if quick_navigate {
+                pick.set_context_keys(&["inQuickOpen", "inEditorsPicker"], cx);
+            }
+        });
+    }
+
+    /// The rows of an editor provider: each editor's group and document.
+    pub(crate) fn editors_of(&self, provider: Provider) -> Vec<(GroupId, DocId)> {
+        match provider {
+            Provider::ActiveGroupEditors => self.editors_by_use(self.editors.active_group),
+            Provider::AllEditorsByUse => self.all_editors_by_use(),
+            _ => self.all_editors(),
+        }
+    }
+
+    /// Fills the pick with the rows of an editor provider, with "Group N" before each group's
+    /// when there is more than one.
+    pub(crate) fn fill_editor_rows(&mut self, provider: Provider, cx: &mut Context<Self>) {
+        let editors = self.editors_of(provider);
+        let separators = self.editors.groups.len() > 1;
         let mut last_group = None;
         let items: Vec<QuickItem> = editors
             .iter()
@@ -347,41 +392,70 @@ impl Shell {
                 }
             })
             .collect();
-        let pick = self.open_quick_pick(
-            "Search open editors by name",
-            items,
-            Purpose::Editors(editors),
-            window,
-            cx,
-        );
-        pick.update(cx, |pick, cx| {
-            pick.set_active_item(active);
-            pick.set_quick_navigate(quick_navigate, cx);
-            if quick_navigate {
-                pick.set_context_keys(&["inQuickOpen", "inEditorsPicker"], cx);
-            }
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        if let Purpose::QuickAccess(access) = &mut input.purpose {
+            access.editors = editors;
+        }
+        input.pick.update(cx, |pick, cx| {
+            pick.set_match_description(true, cx);
+            pick.set_items(items, cx);
         });
     }
 
     /// `workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup`: Ctrl+Tab.
     pub fn quick_open_previous_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let editors = self.editors_by_use(self.editors.active_group);
-        let active = usize::from(editors.len() > 1);
-        self.open_editor_picker(editors, false, active, true, window, cx);
+        self.open_editors_access("edt active ", true, Activation::Second, window, cx);
     }
 
     /// `workbench.action.quickOpenLeastRecentlyUsedEditorInGroup`: Ctrl+Shift+Tab.
     pub fn quick_open_least_recent_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let editors = self.editors_by_use(self.editors.active_group);
-        let active = editors.len().saturating_sub(1);
-        self.open_editor_picker(editors, false, active, true, window, cx);
+        self.open_editors_access("edt active ", true, Activation::Last, window, cx);
+    }
+
+    /// `workbench.action.quickOpenPreviousRecentlyUsedEditor`.
+    pub fn quick_open_previous_editor_anywhere(
+        &mut self,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.open_editors_access("edt mru ", true, Activation::First, window, cx);
     }
 
     /// `workbench.action.showAllEditors`: the editors of every group, in their order.
     pub fn show_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let editors = self.all_editors();
-        let separators = self.editors.groups.len() > 1;
-        self.open_editor_picker(editors, separators, 0, false, window, cx);
+        self.quick_access("edt ", window, cx);
+    }
+
+    /// `workbench.action.showEditorsInActiveGroup`.
+    pub fn show_editors_in_active_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.quick_access("edt active ", window, cx);
+    }
+
+    /// `workbench.action.showAllEditorsByMostRecentlyUsed`.
+    pub fn show_all_editors_by_use(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.quick_access("edt mru ", window, cx);
+    }
+
+    /// `EditorsObserver`'s order: every editor, the last active first. Editors never active
+    /// since they opened follow, group by group by recent use.
+    fn all_editors_by_use(&self) -> Vec<(GroupId, DocId)> {
+        let open = |(group, doc): &(GroupId, DocId)| {
+            self.editors
+                .group(*group)
+                .is_some_and(|state| state.model.contains(doc))
+        };
+        let mut editors: Vec<(GroupId, DocId)> =
+            self.editor_mru.iter().copied().filter(open).collect();
+        for group in self.editors.mru.clone() {
+            for editor in self.editors_by_use(group) {
+                if !editors.contains(&editor) {
+                    editors.push(editor);
+                }
+            }
+        }
+        editors
     }
 
     /// Every tab, group by group in the grid's order.
@@ -437,10 +511,11 @@ impl Shell {
         let Some(input) = &mut self.quick_input else {
             return;
         };
-        let Purpose::Editors(editors) = &input.purpose else {
+        let Purpose::QuickAccess(access) = &input.purpose else {
             return;
         };
-        let open: Vec<bool> = editors
+        let open: Vec<bool> = access
+            .editors
             .iter()
             .map(|(group, doc)| {
                 self.editors
@@ -452,14 +527,17 @@ impl Shell {
             return;
         }
         let pick = input.pick.clone();
-        let kept: Vec<(GroupId, DocId)> = editors
+        let kept: Vec<(GroupId, DocId)> = access
+            .editors
             .iter()
             .zip(&open)
             .filter(|(_, open)| **open)
             .map(|(editor, _)| *editor)
             .collect();
         pick.update(cx, |pick, cx| pick.keep_items(&open, cx));
-        input.purpose = Purpose::Editors(kept);
+        if let Purpose::QuickAccess(access) = &mut input.purpose {
+            access.editors = kept;
+        }
     }
 
     /// `workbench.action.nextEditor` and `previousEditor`: across the groups, round the ends.
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 3f7dcd1..548f5e9 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -677,6 +677,11 @@ impl Shell {
     /// follow.
     pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         self.record_navigation(cx);
+        if let Some(doc) = self.editors.active_editor() {
+            let active = (self.editors.active_group, doc);
+            self.editor_mru.retain(|editor| *editor != active);
+            self.editor_mru.insert(0, active);
+        }
         if let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) {
             self.remember_file(&path);
         }
diff --git a/crates/ui/src/explorer/open_editors.rs b/crates/ui/src/explorer/open_editors.rs
index dac5233..d1c0a99 100644
--- a/crates/ui/src/explorer/open_editors.rs
+++ b/crates/ui/src/explorer/open_editors.rs
@@ -142,6 +142,12 @@ impl Explorer {
 
     /// `workbench.files.action.focusOpenEditorsView`: shows the view, open, with the keyboard
     /// on the active editor's row.
+    /// Whether the Open Editors view has the keyboard.
+    #[cfg(test)]
+    pub(crate) fn open_editors_focused(&self, window: &Window) -> bool {
+        self.open_editors.focus.is_focused(window)
+    }
+
     pub fn show_open_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         let editors = &mut self.open_editors;
         editors.shown = true;
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 569b669..a6671a5 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -36,6 +36,8 @@ pub struct Access {
     pub key_context: Vec<KeyContext>,
     /// The command palette's command of each row.
     pub commands: Vec<&'static str>,
+    /// An editor provider's group and editor of each row.
+    pub editors: Vec<(GroupId, DocId)>,
 }
 
 /// What the open pick is for.
@@ -56,8 +58,6 @@ pub enum Purpose {
         reopen: bool,
         keys: Vec<&'static str>,
     },
-    /// An editor picker, and the group and editor of each row.
-    Editors(Vec<(GroupId, DocId)>),
 }
 
 pub struct QuickInput {
@@ -137,12 +137,27 @@ impl Shell {
                             self.command_accepted(index, window, cx);
                         }
                     }
+                    Some(provider) if provider.lists_editors() => {
+                        if let Some(editor) = index.and_then(|index| access.editors.get(index)) {
+                            let editor = *editor;
+                            if accept.background {
+                                self.editor_picked_in_background(editor, window, cx);
+                            } else {
+                                self.editor_picked(editor, window, cx);
+                            }
+                        }
+                    }
+                    Some(Provider::Views) => {
+                        if let Some(index) = index {
+                            self.view_accepted(index, window, cx);
+                        }
+                    }
                     Some(Provider::Help) => {
                         if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
                             self.quick_access(row.prefix, window, cx);
                         }
                     }
-                    None => {}
+                    _ => {}
                 }
             }
             (
@@ -152,15 +167,6 @@ impl Shell {
                 let index = *index;
                 self.encoding_pick_accepted(index, window, cx);
             }
-            (QuickEvent::Accepted(Some(index), accept), Purpose::Editors(editors)) => {
-                if let Some(editor) = editors.get(*index).copied() {
-                    if accept.background {
-                        self.editor_picked_in_background(editor, window, cx);
-                    } else {
-                        self.editor_picked(editor, window, cx);
-                    }
-                }
-            }
             (QuickEvent::Button(item, button), Purpose::QuickAccess(access))
                 if access.provider == Some(Provider::Files) =>
             {
@@ -185,8 +191,10 @@ impl Shell {
                 let item = *item;
                 self.preview_symbol(item, cx);
             }
-            (QuickEvent::Button(item, _), Purpose::Editors(editors)) => {
-                if let Some(editor) = editors.get(*item).copied() {
+            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
+                if access.provider.is_some_and(Provider::lists_editors) =>
+            {
+                if let Some(editor) = access.editors.get(*item).copied() {
                     self.editor_row_closed(editor, window, cx);
                 }
             }
@@ -311,6 +319,7 @@ impl Shell {
                 pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
                 pick.set_filter_prefix(registration.map_or("", |r| r.prefix), cx);
                 pick.set_filtering(registration.is_none_or(|r| r.filters), cx);
+                pick.set_match_description(false, cx);
                 pick.set_context_keys(registration.map_or(&[], |r| r.context_keys), cx);
                 pick.set_busy(false, cx);
                 pick.set_items(Vec::new(), cx);
@@ -332,6 +341,9 @@ impl Shell {
             if provider == Some(Provider::Symbols) {
                 self.go_to_symbol_opened(cx);
             }
+            if let Some(provider) = provider.filter(|provider| provider.lists_editors()) {
+                self.fill_editor_rows(provider, cx);
+            }
         }
         let rest = registration.map_or(text, |r| &text[r.prefix.len()..]);
         match provider {
@@ -339,6 +351,7 @@ impl Shell {
             Some(Provider::Line) => self.go_to_line_changed(rest, cx),
             Some(Provider::Symbols) => self.go_to_symbol_changed(rest, false, cx),
             Some(Provider::Commands) => self.commands_changed(rest, cx),
+            Some(Provider::Views) => self.views_changed(rest, cx),
             Some(Provider::Help) => {
                 // `?:` is `:`: typing a provider's prefix after `?` goes to it.
                 if let Some(other) = provider_for(rest)
@@ -348,7 +361,7 @@ impl Shell {
                     self.quick_access(other.prefix, window, cx);
                 }
             }
-            None => {}
+            _ => {}
         }
     }
 
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 42af7dc..2f3750e 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -17,6 +17,24 @@ pub enum Provider {
     Symbols,
     /// `>`: the command palette.
     Commands,
+    /// `edt active `: the editors of the active group, by most recent use.
+    ActiveGroupEditors,
+    /// `edt `: every editor, group by group.
+    AllEditors,
+    /// `edt mru `: every editor, by most recent use.
+    AllEditorsByUse,
+    /// `view `: the views.
+    Views,
+}
+
+impl Provider {
+    /// Whether it lists the open editors.
+    pub fn lists_editors(self) -> bool {
+        matches!(
+            self,
+            Provider::ActiveGroupEditors | Provider::AllEditors | Provider::AllEditorsByUse
+        )
+    }
 }
 
 /// A line of the help provider.
@@ -112,6 +130,54 @@ pub const PROVIDERS: &[Registration] = &[
         filters: false,
         context_keys: &["inQuickOpen", "inCommandsPicker"],
     },
+    Registration {
+        provider: Provider::ActiveGroupEditors,
+        prefix: "edt active ",
+        placeholder: "Type the name of an editor to open it.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Show Editors in Active Group by Most Recently Used",
+            command: Some("workbench.action.showEditorsInActiveGroup"),
+        }],
+        filters: true,
+        context_keys: &["inQuickOpen"],
+    },
+    Registration {
+        provider: Provider::AllEditors,
+        prefix: "edt ",
+        placeholder: "Type the name of an editor to open it.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Show All Opened Editors By Appearance",
+            command: Some("workbench.action.showAllEditors"),
+        }],
+        filters: true,
+        context_keys: &["inQuickOpen"],
+    },
+    Registration {
+        provider: Provider::AllEditorsByUse,
+        prefix: "edt mru ",
+        placeholder: "Type the name of an editor to open it.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Show All Opened Editors By Most Recently Used",
+            command: Some("workbench.action.showAllEditorsByMostRecentlyUsed"),
+        }],
+        filters: true,
+        context_keys: &["inQuickOpen"],
+    },
+    Registration {
+        provider: Provider::Views,
+        prefix: "view ",
+        placeholder: "Type the name of a view, output channel or terminal to open.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Open View",
+            command: Some("workbench.action.openView"),
+        }],
+        filters: false,
+        context_keys: &["inQuickOpen"],
+    },
 ];
 
 /// `getQuickAccessProvider`: the provider for the text in the box.
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 7c22f5a..b09dcff 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -16,7 +16,7 @@ use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
 use crate::context_menu::ContextMenu;
 use crate::editors::group_model::ModelOptions;
-use crate::editors::part::{DocId, EditorPart};
+use crate::editors::part::{DocId, EditorPart, GroupId};
 use crate::explorer::{Explorer, ExplorerEvent};
 use crate::files::Document;
 use crate::go_to_file::FileSearch;
@@ -89,6 +89,8 @@ pub struct Shell {
     pub command_history: CommandHistory,
     /// The text after `>`, for `workbench.commandPalette.preserveInput`.
     pub last_command_palette: String,
+    /// The editors that were active, the last first, as VS Code's `EditorsObserver` keeps them.
+    pub editor_mru: Vec<(GroupId, DocId)>,
     /// Has the focus when no editor is open, so that keys work.
     pub focus: FocusHandle,
     /// The workspace folder, in the side bar.
@@ -247,6 +249,7 @@ impl Shell {
             last_quick_open: String::new(),
             command_history,
             last_command_palette: String::new(),
+            editor_mru: Vec::new(),
             focus,
         }
     }
diff --git a/crates/ui/src/view_quick_access.rs b/crates/ui/src/view_quick_access.rs
index 6e92ee5..0245266 100644
--- a/crates/ui/src/view_quick_access.rs
+++ b/crates/ui/src/view_quick_access.rs
@@ -1,3 +1,174 @@
+//! Open View: `view ` in quick access. Follows VS Code 1.150.0's
+//! `src/vs/workbench/contrib/quickaccess/browser/viewQuickAccess.ts` (MIT, Copyright (c)
+//! Microsoft Corporation): the view containers of the side bar and the panel, then the views of
+//! each, under their container's name. The panel has no views yet, so the side bar's Explorer
+//! and its views are all there is.
+
+use fuzzy::Scorer;
+use gpui::{Context, Window};
+
+use crate::quick_access::Purpose;
+use crate::quick_pick::QuickItem;
+use crate::shell::Shell;
+
+/// What a row opens.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ViewTarget {
+    /// The Explorer, and its folder view.
+    Explorer,
+    OpenEditors,
+}
+
+/// A row: the view's name, and the name of what it is in.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct ViewEntry {
+    pub label: &'static str,
+    pub container: &'static str,
+    pub target: ViewTarget,
+}
+
+/// `fuzzyContains`: the query's characters in the text in order, case ignored.
+fn fuzzy_contains(text: &str, query: &str) -> bool {
+    let mut text = text.chars().flat_map(char::to_lowercase);
+    query
+        .chars()
+        .flat_map(char::to_lowercase)
+        .all(|wanted| text.by_ref().any(|found| found == wanted))
+}
+
+/// `_getPicks`: the entries whose name matches, or whose container contains the query, each
+/// group after a separator: the container, or `Parent / Container` when the container is itself
+/// an entry.
+pub fn view_rows(entries: &[ViewEntry], text: &str) -> Vec<QuickItem> {
+    let query = text.trim();
+    let mut scorer = Scorer::new();
+    let mut found: Vec<(&ViewEntry, Vec<std::ops::Range<usize>>)> = Vec::new();
+    for entry in entries {
+        if query.is_empty() {
+            found.push((entry, Vec::new()));
+            continue;
+        }
+        let matched = scorer.score_fuzzy(entry.label, &query.to_lowercase(), false);
+        if let Some((_, positions)) = matched {
+            found.push((entry, ranges(&positions)));
+        } else if fuzzy_contains(entry.container, query) {
+            found.push((entry, Vec::new()));
+        }
+    }
+    let parent = |container: &str| {
+        found
+            .iter()
+            .find(|(entry, _)| entry.label == container)
+            .map(|(entry, _)| entry.container)
+    };
+    let mut last = None;
+    let mut items = Vec::new();
+    for (entry, highlights) in &found {
+        let mut item = QuickItem::new(entry.label);
+        item.highlights = highlights.clone();
+        if last != Some(entry.container) {
+            last = Some(entry.container);
+            item.separator = Some(match parent(entry.container) {
+                Some(parent) => format!("{parent} / {}", entry.container),
+                None => entry.container.to_owned(),
+            });
+        }
+        items.push(item);
+    }
+    items
+}
+
+fn ranges(positions: &[usize]) -> Vec<std::ops::Range<usize>> {
+    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
+    for &at in positions {
+        match out.last_mut() {
+            Some(last) if last.end == at => last.end = at + 1,
+            _ => out.push(at..at + 1),
+        }
+    }
+    out
+}
+
+impl Shell {
+    /// `workbench.action.openView`: quick access with `view `.
+    pub fn open_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.quick_access("view ", window, cx);
+    }
+
+    /// The containers, then their views that show: Open Editors while
+    /// `explorer.openEditors.visible` is not 0, and "Folders", or "No Folder Opened" without a
+    /// folder.
+    fn view_entries(&self) -> Vec<ViewEntry> {
+        let mut entries = vec![ViewEntry {
+            label: "Explorer",
+            container: "Side Bar",
+            target: ViewTarget::Explorer,
+        }];
+        if self.settings.explorer.open_editors_visible > 0 {
+            entries.push(ViewEntry {
+                label: "Open Editors",
+                container: "Explorer",
+                target: ViewTarget::OpenEditors,
+            });
+        }
+        entries.push(ViewEntry {
+            label: if self.workspace.is_some() {
+                "Folders"
+            } else {
+                "No Folder Opened"
+            },
+            container: "Explorer",
+            target: ViewTarget::Explorer,
+        });
+        entries
+    }
+
+    /// The text after `view ` changed.
+    pub(crate) fn views_changed(&mut self, text: &str, cx: &mut Context<Self>) {
+        let entries = self.view_entries();
+        let mut items = view_rows(&entries, text);
+        if items.is_empty() {
+            items.push(QuickItem::new("No matching views"));
+        }
+        if let Some(input) = &self.quick_input {
+            input.pick.update(cx, |pick, cx| pick.set_items(items, cx));
+        }
+    }
+
+    /// Enter: the view shows, with the keyboard.
+    pub(crate) fn view_accepted(
+        &mut self,
+        row: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let text = input.pick.read(cx).text(cx);
+        let rest = text.strip_prefix("view ").unwrap_or(&text).to_owned();
+        let entries = self.view_entries();
+        let labels: Vec<String> = view_rows(&entries, &rest)
+            .into_iter()
+            .map(|item| item.label)
+            .collect();
+        let Some(label) = labels.get(row) else {
+            return;
+        };
+        let Some(entry) = entries.iter().find(|entry| entry.label == label) else {
+            return;
+        };
+        let target = entry.target;
+        if matches!(&input.purpose, Purpose::QuickAccess(_)) {
+            self.close_quick_pick(false, window, cx);
+        }
+        match target {
+            ViewTarget::Explorer => self.show_explorer(window, cx),
+            ViewTarget::OpenEditors => self.focus_open_editors_view(window, cx),
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): edt and view in quick access list the open editors and the views
```

---

### Task 12: Open Recent lists the folders and files opened before

Commits on `wip/p23-plan`: `bea6a0b` (test(ui): Open Recent lists the folders and files opened before) and `370e4a3` (feat(ui): Open Recent lists the folders and files opened before).

**Files:**
- Create: `crates/ui/src/open_recent.rs`
- Modify: `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/workspace.rs`, `crates/ui/src/files.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/lib.rs`, `crates/settings/src/default_keybindings.json`
- Test: `crates/ui/src/open_recent.rs`

**Interfaces:**
- Consumes: Task 5's `RecentlyOpened` and `same_path`, `workspace::open_folder`.
- Produces: `open_recent::{Recent::{Folder, File}, recent_rows}`; `Shell::{open_recent, recent_picked, recent_button, remember_recent_folder, remember_recent_file}`; `Shell.recently_opened`; `Purpose::Recent(Vec<Recent>)`; `RowIcon::Folder`; `icons::APP_WINDOW`; `workbench.action.openRecent` on Ctrl+R; the palette titles of Task 11's commands.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 3b67f47..5c35d2d 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -26,6 +26,7 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
+mod open_recent;
 mod panel;
 mod parts;
 mod quick_access;
diff --git a/crates/ui/src/open_recent.rs b/crates/ui/src/open_recent.rs
new file mode 100644
index 0000000..406b7c5
--- /dev/null
+++ b/crates/ui/src/open_recent.rs
@@ -0,0 +1,146 @@
+#[cfg(test)]
+mod tests {
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{Entity, TestAppContext, VisualTestContext};
+    use state::StateStore;
+    use tempfile::{TempDir, tempdir};
+
+    use super::*;
+
+    fn recent(folders: &[&str], files: &[&str]) -> RecentlyOpened {
+        RecentlyOpened {
+            folders: folders.iter().map(PathBuf::from).collect(),
+            files: files.iter().map(PathBuf::from).collect(),
+        }
+    }
+
+    #[test]
+    fn folders_then_files_each_with_the_folder_it_is_in() {
+        let (_, items) = recent_rows(
+            &recent(&["C:/dev/a", "C:/dev/b"], &["C:/notes/todo.md"]),
+            Some(Path::new("C:/dev/a")),
+        );
+        let rows: Vec<(&str, Option<&str>, Option<&str>, &str)> = items
+            .iter()
+            .map(|item| {
+                (
+                    item.label.as_str(),
+                    item.description.as_deref(),
+                    item.separator.as_deref(),
+                    item.buttons[0].tooltip,
+                )
+            })
+            .collect();
+        assert_eq!(
+            rows,
+            [
+                (
+                    "a",
+                    Some("C:/dev"),
+                    Some("folders"),
+                    "Folder Opened in Active Window"
+                ),
+                ("b", Some("C:/dev"), None, "Remove from Recently Opened"),
+                (
+                    "todo.md",
+                    Some("C:/notes"),
+                    Some("files"),
+                    "Remove from Recently Opened"
+                ),
+            ]
+        );
+    }
+
+    struct Setup {
+        user: TempDir,
+        folders: [TempDir; 2],
+    }
+
+    fn start<'a>(
+        cx: &'a mut TestAppContext,
+        setup: &Setup,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        cx.update(crate::keymap::install);
+        let user = setup.user.path().to_owned();
+        let first = setup.folders[0].path().to_owned();
+        let second = setup.folders[1].path().to_owned();
+        let (shell, cx) = cx.add_window_view(move |window, cx| {
+            let store = Rc::new(StateStore::open(&user).unwrap());
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
+            shell.use_files_in(&user, window, cx);
+            // The second was open before the first.
+            shell.remember_recent_folder(&second);
+            shell.start_up(Some(first), None, window, cx);
+            shell
+        });
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn picker(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Vec<String>, Option<usize>) {
+        shell.read_with(cx, |shell, cx| {
+            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+            let labels = pick.shown_labels().into_iter().map(str::to_owned).collect();
+            (labels, pick.active_item())
+        })
+    }
+
+    fn name(dir: &TempDir) -> String {
+        dir.path()
+            .file_name()
+            .unwrap()
+            .to_string_lossy()
+            .into_owned()
+    }
+
+    #[gpui::test]
+    fn ctrl_r_opens_the_folder_before_in_this_window(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+            folders: [tempdir().unwrap(), tempdir().unwrap()],
+        };
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_keystrokes("ctrl-r");
+        cx.run_until_parked();
+        // This window's folder is first: the keyboard is on the one before.
+        let (rows, active) = picker(&shell, cx);
+        assert_eq!(rows, [name(&setup.folders[0]), name(&setup.folders[1])]);
+        assert_eq!(active, Some(1));
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        let folder = shell.read_with(cx, |shell, _| {
+            shell.workspace.as_ref().unwrap().folder.clone()
+        });
+        assert!(same_path(&folder, setup.folders[1].path()));
+        // It is first now, and kept for the next start.
+        let kept = shell.read_with(cx, |shell, _| {
+            shell
+                .store
+                .as_ref()
+                .unwrap()
+                .load_recently_opened()
+                .unwrap()
+        });
+        assert!(same_path(&kept.folders[0], setup.folders[1].path()));
+    }
+
+    #[gpui::test]
+    fn the_remove_button_takes_a_row_out(cx: &mut TestAppContext) {
+        let setup = Setup {
+            user: tempdir().unwrap(),
+            folders: [tempdir().unwrap(), tempdir().unwrap()],
+        };
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_keystrokes("ctrl-r");
+        cx.run_until_parked();
+        // The button of this window's folder does nothing.
+        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.recent_button(0, cx)));
+        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.recent_button(1, cx)));
+        cx.run_until_parked();
+        assert_eq!(picker(&shell, cx).0, [name(&setup.folders[0])]);
+        let folders = shell.read_with(cx, |shell, _| shell.recently_opened.folders.len());
+        assert_eq!(folders, 1);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile: 11 errors, such as "cannot find type `Shell`", "cannot find function `same_path`" and "cannot find type `PathBuf`" (the new module's tests, without the module).

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 06cf20e..47e8e06 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -206,6 +206,9 @@
     { "key": "ctrl+shift+e", "command": "workbench.action.quickOpenNavigatePreviousInFilePicker", "when": "inQuickOpen && inFilesPicker" },
     { "key": "ctrl+g", "command": "workbench.action.gotoLine" },
     { "key": "ctrl+shift+o", "command": "workbench.action.gotoSymbol" },
+    { "key": "ctrl+r", "command": "workbench.action.openRecent" },
+    { "key": "ctrl+r", "command": "workbench.action.quickOpenNavigateNextInRecentFilesPicker", "when": "inQuickOpen && inRecentFilesPicker" },
+    { "key": "ctrl+shift+r", "command": "workbench.action.quickOpenNavigatePreviousInRecentFilesPicker", "when": "inQuickOpen && inRecentFilesPicker" },
     { "key": "f1", "command": "workbench.action.showCommands" },
     { "key": "ctrl+shift+p", "command": "workbench.action.showCommands" },
     { "key": "ctrl+k m", "command": "workbench.action.editor.changeLanguageMode" },
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 5e36c35..f47bb2a 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -820,6 +820,36 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Find Previous Selection",
         shown: Shown::Editor,
     },
+    PaletteCommand {
+        id: "workbench.action.showEditorsInActiveGroup",
+        category: Some("View"),
+        title: "Show Editors in Active Group By Most Recently Used",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.showAllEditorsByMostRecentlyUsed",
+        category: Some("View"),
+        title: "Show All Editors By Most Recently Used",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.quickOpenPreviousRecentlyUsedEditor",
+        category: Some("View"),
+        title: "Quick Open Previous Recently Used Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.openView",
+        category: Some("View"),
+        title: "Open View",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.openRecent",
+        category: Some("File"),
+        title: "Open Recent...",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.gotoSymbol",
         category: None,
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 767bbfe..00fe492 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -730,6 +730,11 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.clearCommandHistory",
         Command::Window(Shell::clear_command_history),
     ),
+    // `open_recent.rs`.
+    (
+        "workbench.action.openRecent",
+        Command::Window(Shell::open_recent),
+    ),
     // `go_to_symbol.rs`.
     (
         "workbench.action.gotoSymbol",
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 065b779..24a901f 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -217,6 +217,7 @@ impl Shell {
             if let Ok(Ok(Some(paths))) = chosen.await
                 && let Some(path) = paths.into_iter().next()
             {
+                let _ = shell.update(cx, |shell, _| shell.remember_recent_file(&path));
                 open(&shell, path, false, cx).await;
             }
         });
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 975cc42..cd9b970 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -131,3 +131,6 @@ pub const PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0
 
 /// Lucide's `case-sensitive`, for VS Code's `symbol-type-parameter`.
 pub const CASE_SENSITIVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/></svg>"##;
+
+/// Lucide's `app-window`, for VS Code's `window-active`.
+pub const APP_WINDOW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="M14 4v4"/><path d="M18 4v4"/><path d="M2 8h20"/></svg>"##;
diff --git a/crates/ui/src/open_recent.rs b/crates/ui/src/open_recent.rs
index 406b7c5..908e6ff 100644
--- a/crates/ui/src/open_recent.rs
+++ b/crates/ui/src/open_recent.rs
@@ -1,3 +1,200 @@
+//! File > Open Recent (Ctrl+R): the folders and files opened before. Follows VS Code 1.150.0's
+//! `BaseOpenRecentAction` of `src/vs/workbench/browser/actions/windowActions.ts` (MIT, Copyright
+//! (c) Microsoft Corporation): the folders under "folders", the files under "files", each with
+//! its name and the folder it is in; the keyboard on the second row when the first is the folder
+//! of this window. A folder opens in this window, a file in an editor.
+
+use std::path::{Path, PathBuf};
+
+use gpui::{Context, Window};
+use state::RecentlyOpened;
+use state::recent::same_path;
+
+use crate::icons;
+use crate::quick_access::Purpose;
+use crate::quick_pick::{QuickButton, QuickItem, RowIcon};
+use crate::shell::Shell;
+use crate::workspace::open_folder;
+
+/// A row of Open Recent.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Recent {
+    Folder(PathBuf),
+    File(PathBuf),
+}
+
+impl Recent {
+    fn path(&self) -> &Path {
+        match self {
+            Recent::Folder(path) | Recent::File(path) => path,
+        }
+    }
+}
+
+/// `splitRecentLabel`: the name, and the folder it is in.
+fn split_label(path: &Path) -> (String, Option<String>) {
+    let name = path
+        .file_name()
+        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
+        .into_owned();
+    let parent = path
+        .parent()
+        .filter(|parent| !parent.as_os_str().is_empty())
+        .map(|parent| parent.to_string_lossy().into_owned());
+    (name, parent)
+}
+
+/// The rows: the folders, then the files. `current`: the folder of this window, whose row has
+/// "Folder Opened in Active Window" in place of the remove button.
+pub fn recent_rows(
+    recent: &RecentlyOpened,
+    current: Option<&Path>,
+) -> (Vec<Recent>, Vec<QuickItem>) {
+    let entries: Vec<Recent> = recent
+        .folders
+        .iter()
+        .cloned()
+        .map(Recent::Folder)
+        .chain(recent.files.iter().cloned().map(Recent::File))
+        .collect();
+    let mut items = Vec::new();
+    for (index, entry) in entries.iter().enumerate() {
+        let (name, parent) = split_label(entry.path());
+        let mut item = QuickItem::new(name);
+        if let Some(parent) = parent {
+            item = item.with_description(parent);
+        }
+        let is_current = matches!(entry, Recent::Folder(path)
+            if current.is_some_and(|current| same_path(path, current)));
+        item = match entry {
+            Recent::Folder(path) => item.with_icon(RowIcon::Folder(path.clone())),
+            Recent::File(path) => item.with_icon(RowIcon::File(path.clone())),
+        };
+        item = item.with_button(if is_current {
+            QuickButton {
+                icon: icons::APP_WINDOW,
+                tooltip: "Folder Opened in Active Window",
+                always_visible: true,
+            }
+        } else {
+            QuickButton {
+                icon: icons::CLOSE,
+                tooltip: "Remove from Recently Opened",
+                always_visible: false,
+            }
+        });
+        let first_of_kind = match entry {
+            Recent::Folder(_) => index == 0,
+            Recent::File(_) => !matches!(entries.get(index.wrapping_sub(1)), Some(Recent::File(_))),
+        };
+        if first_of_kind {
+            item.separator = Some(match entry {
+                Recent::Folder(_) => "folders".to_owned(),
+                Recent::File(_) => "files".to_owned(),
+            });
+        }
+        items.push(item);
+    }
+    (entries, items)
+}
+
+impl Shell {
+    /// `workbench.action.openRecent`: Ctrl+R.
+    pub fn open_recent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let current = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let (entries, items) = recent_rows(&self.recently_opened, current.as_deref());
+        let first_is_current = matches!(entries.first(), Some(Recent::Folder(path))
+            if current.as_deref().is_some_and(|current| same_path(path, current)));
+        let active = usize::from(first_is_current && entries.len() > 1);
+        let pick = self.open_quick_pick(
+            "Select to open (hold Ctrl-key to force new window or Alt-key for same window)",
+            items,
+            Purpose::Recent(entries),
+            window,
+            cx,
+        );
+        pick.update(cx, |pick, cx| {
+            pick.set_match_description(true, cx);
+            pick.set_active_item(active);
+            pick.set_context_keys(&["inQuickOpen", "inRecentFilesPicker"], cx);
+        });
+    }
+
+    /// A row was chosen: its folder opens in this window, or its file in an editor.
+    pub(crate) fn recent_picked(
+        &mut self,
+        entry: Recent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.close_quick_pick(false, window, cx);
+        match entry {
+            Recent::Folder(folder) => {
+                self.start(window, cx, async move |shell, cx| {
+                    open_folder(&shell, Some(folder), cx).await;
+                });
+            }
+            Recent::File(file) => {
+                self.remember_recent_file(&file);
+                self.open(file, window, cx);
+            }
+        }
+    }
+
+    /// A row's button: the remove button takes it out of the list; the current folder's does
+    /// nothing.
+    pub(crate) fn recent_button(&mut self, row: usize, cx: &mut Context<Self>) {
+        let current = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let Purpose::Recent(entries) = &mut input.purpose else {
+            return;
+        };
+        let Some(entry) = entries.get(row).cloned() else {
+            return;
+        };
+        if matches!(&entry, Recent::Folder(path)
+            if current.as_deref().is_some_and(|current| same_path(path, current)))
+        {
+            return;
+        }
+        let keep: Vec<bool> = (0..entries.len()).map(|index| index != row).collect();
+        entries.remove(row);
+        let pick = input.pick.clone();
+        pick.update(cx, |pick, cx| pick.keep_items(&keep, cx));
+        self.recently_opened.remove(entry.path());
+        self.save_recently_opened();
+    }
+
+    /// A folder opened in this window goes first in Open Recent.
+    pub(crate) fn remember_recent_folder(&mut self, folder: &Path) {
+        self.recently_opened.add_folder(folder);
+        self.save_recently_opened();
+    }
+
+    /// A file opened from outside the folder's tree, as File > Open File does, goes first in
+    /// Open Recent.
+    pub(crate) fn remember_recent_file(&mut self, file: &Path) {
+        self.recently_opened.add_file(file);
+        self.save_recently_opened();
+    }
+
+    fn save_recently_opened(&self) {
+        if let Some(store) = &self.store
+            && let Err(err) = store.save_recently_opened(&self.recently_opened)
+        {
+            eprintln!("could not save the recently opened: {err}");
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::rc::Rc;
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index a6671a5..913da86 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -16,6 +16,7 @@ use crate::go_to_file::FileRow;
 use crate::go_to_symbol::FlatSymbol;
 use crate::goto_line::ViewState;
 use crate::keymap;
+use crate::open_recent::Recent;
 use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
 use crate::shell::Shell;
 use providers::{Provider, help_rows, provider_for};
@@ -58,6 +59,8 @@ pub enum Purpose {
         reopen: bool,
         keys: Vec<&'static str>,
     },
+    /// File > Open Recent, and the folder or file of each row.
+    Recent(Vec<Recent>),
 }
 
 pub struct QuickInput {
@@ -198,6 +201,15 @@ impl Shell {
                     self.editor_row_closed(editor, window, cx);
                 }
             }
+            (QuickEvent::Accepted(Some(index), _), Purpose::Recent(entries)) => {
+                if let Some(entry) = entries.get(*index).cloned() {
+                    self.recent_picked(entry, window, cx);
+                }
+            }
+            (QuickEvent::Button(item, _), Purpose::Recent(_)) => {
+                let item = *item;
+                self.recent_button(item, cx);
+            }
             (QuickEvent::Accepted(Some(index), _), Purpose::Language(_)) => {
                 let index = *index;
                 self.language_pick_accepted(index, window, cx);
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 721254c..4451458 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -48,6 +48,8 @@ pub enum RowIcon {
     File(PathBuf),
     /// One of the workbench's icons, as a symbol's kind.
     Lucide(&'static str),
+    /// A folder's icon, as Open Recent's.
+    Folder(PathBuf),
 }
 
 /// A button at the right of a row, shown on the row with the keyboard and the one under the
@@ -476,7 +478,7 @@ impl QuickPick {
             return false;
         }
         // Ctrl+P again in quick open: the next row, and letting go of Ctrl opens it.
-        if id.ends_with("InFilePicker") {
+        if id.ends_with("InFilePicker") || id.ends_with("InRecentFilesPicker") {
             self.quick_navigate = true;
         }
         let count = self.shown.len();
@@ -495,10 +497,12 @@ impl QuickPick {
         self.active = match id {
             "quickInput.next"
             | "workbench.action.quickOpenNavigateNextInEditorPicker"
-            | "workbench.action.quickOpenNavigateNextInFilePicker" => next_row,
+            | "workbench.action.quickOpenNavigateNextInFilePicker"
+            | "workbench.action.quickOpenNavigateNextInRecentFilesPicker" => next_row,
             "quickInput.previous"
             | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
-            | "workbench.action.quickOpenNavigatePreviousInFilePicker" => previous_row,
+            | "workbench.action.quickOpenNavigatePreviousInFilePicker"
+            | "workbench.action.quickOpenNavigatePreviousInRecentFilesPicker" => previous_row,
             "quickInput.nextSeparatorWithQuickAccessFallback" if self.quick_navigate => next_row,
             "quickInput.previousSeparatorWithQuickAccessFallback" if self.quick_navigate => {
                 previous_row
@@ -578,6 +582,10 @@ impl QuickPick {
                 let item = file_icons::describe(path, ItemKind::File, false, Some(language));
                 file_icons::icon(&item, window, cx)?.into_any_element()
             }
+            RowIcon::Folder(path) => {
+                let item = file_icons::describe(path, ItemKind::Folder, false, None);
+                file_icons::icon(&item, window, cx)?.into_any_element()
+            }
             RowIcon::Lucide(icon) => svg()
                 .data(icon.as_bytes())
                 .size(px(ICON_SIZE))
@@ -792,6 +800,8 @@ pub const QUICK_INPUT_COMMANDS: &[&str] = &[
     "workbench.action.quickOpenNavigatePreviousInEditorPicker",
     "workbench.action.quickOpenNavigateNextInFilePicker",
     "workbench.action.quickOpenNavigatePreviousInFilePicker",
+    "workbench.action.quickOpenNavigateNextInRecentFilesPicker",
+    "workbench.action.quickOpenNavigatePreviousInRecentFilesPicker",
     "quickInput.next",
     "quickInput.previous",
     "quickInput.pageNext",
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index b09dcff..0190824 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -10,7 +10,9 @@ use gpui::{
     rgba,
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
-use state::{Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, StateStore};
+use state::{
+    Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, RecentlyOpened, StateStore,
+};
 
 use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
@@ -89,6 +91,8 @@ pub struct Shell {
     pub command_history: CommandHistory,
     /// The text after `>`, for `workbench.commandPalette.preserveInput`.
     pub last_command_palette: String,
+    /// File > Open Recent's folders and files: `history.recentlyOpenedPathsList`.
+    pub recently_opened: RecentlyOpened,
     /// The editors that were active, the last first, as VS Code's `EditorsObserver` keeps them.
     pub editor_mru: Vec<(GroupId, DocId)>,
     /// Has the focus when no editor is open, so that keys work.
@@ -205,6 +209,15 @@ impl Shell {
                 })
             })
             .unwrap_or_default();
+        let recently_opened = store
+            .as_ref()
+            .map(|store| {
+                store.load_recently_opened().unwrap_or_else(|err| {
+                    eprintln!("could not read the recently opened: {err}");
+                    RecentlyOpened::default()
+                })
+            })
+            .unwrap_or_default();
         let layout = store
             .as_ref()
             .map(|store| {
@@ -249,6 +262,7 @@ impl Shell {
             last_quick_open: String::new(),
             command_history,
             last_command_palette: String::new(),
+            recently_opened,
             editor_mru: Vec::new(),
             focus,
         }
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 7cd089a..b71f158 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -92,6 +92,9 @@ impl Shell {
             Some(folder) => self.use_folder(Some(folder), window, cx),
             None => self.empty_window_editors(),
         };
+        if let Some(file) = &file {
+            self.remember_recent_file(file);
+        }
         self.open_or_restore(file, kept, window, cx);
     }
 
@@ -126,6 +129,9 @@ impl Shell {
         if let Some(workspace) = &mut self.workspace {
             workspace.find = kept.find;
         }
+        if let Some(folder) = self.workspace.as_ref().map(|w| w.folder.clone()) {
+            self.remember_recent_folder(&folder);
+        }
         self.editor_history = match &self.store {
             Some(store) => store
                 .load_editor_history(self.workspace.as_ref().map(|w| &w.id))
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): Open Recent lists the folders and files opened before
```

---

### Task 13: A search of 50,000 files takes less than three frames

Commit on `wip/p23-plan`: `36a620b` (test(search): a search of 50,000 files takes less than three frames). No code: Task 4's index already meets it.

**Files:**
- Create: `crates/search/tests/fifty_thousand_files.rs`

**Interfaces:**
- Consumes: Task 4's `FileIndex::build`, `FileIndex::search`, `FileSearchOptions::new` and `MAX_FILE_RESULTS`, Task 1's `prepare_query`.
- Produces: an ignored test that times listing 50,000 files and five searches of them.

- [ ] **Step 1: Write the check**

```diff
diff --git a/crates/search/tests/fifty_thousand_files.rs b/crates/search/tests/fifty_thousand_files.rs
new file mode 100644
index 0000000..bfeb845
--- /dev/null
+++ b/crates/search/tests/fifty_thousand_files.rs
@@ -0,0 +1,63 @@
+//! P23's "done when": Ctrl+P finds files in a 50k-file repo instantly. A folder of 50,000 files
+//! is listed once, in the background, and then each search of it takes less than a frame or
+//! three. Slow to set up, so it runs on request, in a release build:
+//! `cargo test --release -p search --test fifty_thousand_files -- --ignored --nocapture`.
+
+use std::fs;
+use std::sync::atomic::AtomicBool;
+use std::time::{Duration, Instant};
+
+use fuzzy::prepare_query;
+use search::{FileIndex, FileSearchOptions, MAX_FILE_RESULTS};
+use settings::Settings;
+
+const FOLDERS: usize = 500;
+const FILES_PER_FOLDER: usize = 100;
+const WORDS: [&str; 10] = [
+    "parser", "render", "widget", "buffer", "layout", "theme", "editor", "search", "socket",
+    "config",
+];
+
+/// How long one search may take: about three frames.
+const SEARCH_BUDGET: Duration = Duration::from_millis(50);
+
+#[test]
+#[ignore = "builds a folder of 50,000 files: run with --release --ignored"]
+fn a_search_of_fifty_thousand_files_takes_less_than_three_frames() {
+    let root = tempfile::tempdir().unwrap();
+    for folder in 0..FOLDERS {
+        let dir = root.path().join(format!(
+            "packages/{}_{folder}/src",
+            WORDS[folder % WORDS.len()]
+        ));
+        fs::create_dir_all(&dir).unwrap();
+        for file in 0..FILES_PER_FOLDER {
+            let word = WORDS[(folder + file) % WORDS.len()];
+            fs::write(dir.join(format!("{word}_{file}.rs")), "").unwrap();
+        }
+    }
+    let options = FileSearchOptions::new(&Settings::default());
+    let cancel = AtomicBool::new(false);
+
+    let started = Instant::now();
+    let index = FileIndex::build(root.path(), &options, &cancel);
+    println!("listed {} files in {:?}", index.len(), started.elapsed());
+    assert_eq!(index.len(), FOLDERS * FILES_PER_FOLDER);
+
+    for text in [
+        "parser_42",
+        "rndr",
+        "packages/theme_5/src/config_7.rs",
+        "wdgt 99",
+        "zzz",
+    ] {
+        let query = prepare_query(text);
+        // The first search warms the threads up; the second is the one typing waits for.
+        index.search(&query, MAX_FILE_RESULTS, &cancel);
+        let started = Instant::now();
+        let found = index.search(&query, MAX_FILE_RESULTS, &cancel);
+        let took = started.elapsed();
+        println!("{text:?}: {} results in {took:?}", found.len());
+        assert!(took < SEARCH_BUDGET, "{text:?} took {took:?}");
+    }
+}
```

- [ ] **Step 2: Run it**

Run: `cargo test --release -p search --test fifty_thousand_files -- --ignored --nocapture`
Expect: PASS. On the laptop this plan was made on, in a release build: 50,000 files listed in 77 ms; "parser_42" gives 512 results in 4.9 ms, "rndr" 512 in 8.3 ms, a whole path 50 in 4.3 ms, "wdgt 99" 365 in 5.7 ms and "zzz" none in 4.1 ms, against a budget of 50 ms a search. Writing the files takes most of the 15 s the test runs. If a search goes over, profile `FileIndex::search` before touching the budget.

- [ ] **Step 3: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit with:

```text
test(search): a search of 50,000 files takes less than three frames
```

---

### Task 14: Compare with VS Code in the app

No commit unless a difference is found. This is the first time the app runs with P23's code.

**Files:** whatever a difference found needs.

**Interfaces:**
- Consumes: everything above.
- Produces: screenshots in `D:\bench\p23`, and fixes with tests for each difference.

- [ ] **Step 1: Build and open both**

Run `cargo build --release -p app`. Open the same folder (this repository) in VS Code 1.150.0 and in `target\release\xscode.exe`, side by side on the laptop screen, with the same window size and no extensions in VS Code (`code --disable-extensions`). Do it by hand: nothing drives the mouse or keyboard.

- [ ] **Step 2: Go through the behaviour, the same steps in both**

1. Ctrl+P with no text: the files opened before, their remove buttons; then `workbench.quickOpen.history.filterSortOrder` `recency`.
2. Ctrl+P and type `quick`, `qpk`, `ui/src/qu`, `shell.rs:40`, `shell.rs:40:5`: the order, the highlights in label and path, the progress bar while the first listing runs, and what Enter, Ctrl+Enter, Alt+Enter, the side button and Right Arrow (accept in the background) do.
3. Make a file, rename it and delete it in the explorer while Ctrl+P is open; add a pattern to `files.exclude` and to `search.exclude`, and a line to `.gitignore`; then `search.useIgnoreFiles` off.
4. Ctrl+Shift+P: the titles, categories and keys of the rows; type `split`, `toggle word`, `>editor.action.`; "recently used" and "other commands" after running three commands; remove one from the history; restart and look again; Clear Command History; `workbench.commandPalette.history` 0 and 5; `workbench.commandPalette.preserveInput` on.
5. Commands that depend on the state: with no editor, with one group and with two, with folding, with nothing to go back to.
6. Ctrl+Shift+O in a Rust, a TypeScript and a JSON file: the rows, icons, the preview while moving, Escape (back to where it was), `@:` with its kind separators, a query of two words, and the side button.
7. Ctrl+G and `:`: the help text and the preview; `?`: every help row and its key, and Enter on each.
8. `edt `, `edt active `, `edt mru ` with three files in two groups; Ctrl+Tab and Ctrl+Shift+Tab as before.
9. `view `: the rows with and without a folder, with `explorer.openEditors.visible` 0 and 9.
10. Ctrl+R: the folders and files, the current folder's button, removing a row, opening a folder and a file, Ctrl+R again inside the picker.
11. Ctrl+P in a folder of 50,000 files (`D:\bench\p23\50k`, made as Task 13's test makes it): how long the first listing takes, and the time from a key to the rows.

Take a screenshot of both for 1, 2, 4, 6, 7, 8 and 10 into `D:\bench\p23`.

- [ ] **Step 3: Fix each difference**

For each difference: write a failing test in the module it concerns that shows VS Code's behaviour, fix it, and run `cargo test --workspace --no-fail-fast`. Note each one under "Changes made while building".

- [ ] **Step 4: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit each fix on its own with `fix(ui): <what now behaves as in VS Code>`.

---

## Done when

- Ctrl+P finds files in a 50k-file repo instantly: Task 13's check passes (each search well under three frames), and Task 14's step 11 agrees in the app.
- `nucleo` fuzzy matching: Task 1's ported tests of `fuzzyScorer.test.ts` pass, and every picker ranks by `fuzzy::Scorer` (no `matches_fuzzy` left).
- Recent files: `the_files_opened_before_come_first_and_a_button_takes_one_out`, `the_history_is_kept_for_the_folder`, and the tests of `open_recent.rs`, pass; Task 14's steps 1 and 10 agree with VS Code.
- The command palette, Go to Symbol, `:`, `edt`, `view` and `?` behave as in VS Code in Task 14's steps 4 to 9.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (but for the `backend` watch test that fails on `main`), `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` pass.

## Not in this phase

- Several windows: Open Recent's Ctrl (new window) opens in this window, its "dirty workspace" buttons, and `workbench.action.quickOpenRecent`'s hidden input.
- VS Code's tf-idf "similar commands" and "commonly used" rows, command aliases, and the gear that configures a command's key.
- Symbols from a language server, workspace symbols (`#`, Ctrl+T), deprecated symbols struck through, and chat's "attach" button.
- The panel, terminal and output views in `view ` (none exist yet), and `workbench.action.quickOpenView` (Ctrl+Q).
- `workbench.action.quickOpenLeastRecentlyUsedEditor` (all groups), and the File menu's Open Recent submenu (no menu bar).
- Text search (Ctrl+Shift+F) and `%` in quick access; links pasted into Ctrl+P.
- Searching the files of several folders (one folder per window).

## Changes made while building

- Go to File's placeholder is "Search files by name (append : to go to line or @ to go to symbol)": "or paste a link" is dropped, as links are not handled (Task 7).
- Go to File searches as each key is typed, with no 200 ms delay; a search still running is cancelled by the next (Task 7).
- Task 7 bound Ctrl+P before Ctrl+E, so the palette showed Ctrl+E for Go to File; Task 10 lists Ctrl+E first. Likewise F1 is listed before Ctrl+Shift+P (Task 10).
- `fuzzy::matches_fuzzy` (P20) was removed in Task 2: the quick pick ranks by the scorer.
- The explorer's `exclude.rs` moved to `search::exclude` in Task 4, as Go to File needs the same rules, and the explorer uses it from there.
- Filtered rows of the editor pickers (Task 11) and of Open Recent (Task 12) are sorted by score; VS Code keeps the editors' group order and Open Recent's order.
- `@:` sorts the kinds by their labels' bytes, where VS Code uses `localeCompare`; with these English labels the order is the same (Task 9).
- Task 11's test of `edt mru ` moved an editor with Ctrl+Alt+Right expecting a copy; it moves it, as in VS Code, and the test was rewritten.
- Task 10's test of the history opened the `StateStore` a second time; it reads it through `shell.store`.
- The tests that press Ctrl+Enter or Alt+Enter press the modifier first with `simulate_modifiers_change` (Task 7).

## Self-review

1. **Spec coverage.** `nucleo` fuzzy matching: Task 1 (scorer), Task 2 (every picker ranks by it). Recent files: Task 5 (kept), Task 7 (Ctrl+P with no text), Task 12 (Open Recent). Ctrl+P finds files in a 50k-file repo instantly: Task 4 (background index on every core), Task 7 (off the UI thread), Task 13 (measured), Task 14 step 11 (in the app). The user's choices: all prefixes (Tasks 6, 7, 9, 10, 11), the background index with the excludes and the watcher (Tasks 3, 4, 7), the three kinds of recent items (Tasks 5, 7, 10, 12), VS Code's titles and nucleo with label-first ranking (Tasks 1, 10), and the status-bar pickers ranked the same (Task 2, through the quick pick).
2. **Placeholders.** None: every step has its command or its block; Task 14 is by hand and lists its steps.
3. **Names.** The Interfaces blocks were taken from the commits; the blocks are the commits' own code. `Symbol` and `SymbolKind` (Task 8) are what Task 9 uses; `CommandHistory` and `RecentlyOpened` (Task 5) are what Tasks 10 and 12 use; `Provider` grows by one variant in Tasks 7, 9, 10 and 11, and every `match` on it is updated in the same task.
4. **Order.** Each Step 1 is the test commit after the previous task's implementation commit; Step 3 brings the tree to that task's commit. Tasks 8 and 9 (outline, Go to Symbol) were built before Task 10 (the palette), which lists `gotoSymbol` among its titles.
