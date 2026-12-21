# P24 Global Search Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** VS Code's search across files, in-process on ripgrep's crates: the Search view in the side bar (Ctrl+Shift+F, Ctrl+Shift+H) with its toggles, files to include and exclude, history, results as a list or a tree and replace across files; the Search editor (`.code-search`); and `%` in quick access. Results stream in as they are found, and searching a large repo never blocks the UI.

**Architecture:** `search` compiles the query as ripgrep would (`grep-regex`, with `grep-pcre2` where the Rust engine cannot: lookaround and backreferences), walks the folder with the `ignore` crate on every core and hands each file's matches to a callback as it finds them; open editors are searched in their unsaved text. A replacement is worked out as VS Code's `ReplacePattern` does, with `regress` running the query as JavaScript would. In `ui`, `search_view/` is the view: `results.rs` (the model, in VS Code's order), `run.rs` (the search on the background executor, its files taken in every 100 ms), `list.rs` (the rows), `replace.rs` and `history.rs`. `search_editor.rs` is the Search editor, whose inputs are a `SearchView` in editor mode over an ordinary text document, and `quick_text_search.rs` is `%`.

**Tech stack:** Rust 1.100.1, edition 2024, GPUI 0.3.0. New in `search`: `grep-searcher` 0.1.18, `grep-regex` 0.1.15, `grep-matcher` 0.1.10, `grep-pcre2` 0.1.11 (ripgrep's, Unlicense/MIT; PCRE2 BSD), `encoding_rs` 0.8, `regex-syntax` 0.8, `regress` 0.12 (MIT/Apache-2.0); `regex` 1 for its tests. New in `ui`: `futures` 0.3 (already in the lock). VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P24 row ("ripgrep crates in-process, streamed results, replace across files" / "Searching a large repo never blocks the UI").

**This plan is a hypothesis.** It was built and tested headless, not tried in the app (see the decisions). Task 16 compares it with VS Code, and where the app and VS Code differ, VS Code is right and the plan is wrong: fix the code, and note the change under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **Where search shows** | The user chose all three of VS Code's: the Search view in the side bar, the Search editor (`.code-search`, `search.action.openNewEditor`, Alt+Enter from the view), and `%` in quick access (`workbench.action.quickTextSearch`). |
| **Replace preview** | The user chose the inline preview only: a match shows the text struck through on `diffEditor.removedTextBackground` and the replacement on `diffEditor.insertedTextBackground` in the results. Clicking a match does not open a diff editor (VS Code's `search.action.replace` preview); it opens the file. |
| **Regular expressions** | The user chose ripgrep's `--engine auto`: `grep-regex` (Rust's engine) first, and `grep-pcre2` when the pattern needs what only PCRE2 has (lookaround, backreferences), as VS Code's `ripgrepTextSearchEngine.ts` asks ripgrep for. |
| **How this plan was made** | The user chose P22's and P23's way: built and tested on `wip/p24-plan`, a test commit and an implementation commit per task, the blocks generated from those commits. Nothing was launched while it was written: GPUI's headless test windows only. The last task compares it with VS Code in the app. |
| **Streaming** | The search runs on GPUI's background executor and its walker's threads add each file's matches to a shared batch; the window takes the batch every 100 ms and when the search ends. The threads never wake the window: that tied the window to their pace, and GPUI's test scheduler refuses it. |
| **Open editors** | Searched in their unsaved text with the same matcher, in place of their files on disk (VS Code searches them with the editor model's `findMatches`). Untitled editors are searched too, under their `Untitled-N` name; a Search editor's own text is not. |
| **Encodings** | There is no `files.encoding` setting yet: a file with a UTF-16 BOM is read as UTF-16, the rest as UTF-8, invalid bytes replaced. |
| **Keys** | Each task adds the keys of the commands it adds, as VS Code 1.150.0 binds them on Windows, at the end of `default_keybindings.json`. |
| **What is kept** | Per workspace in `state`: the Search view's inputs, toggles and history (`SearchState` in `WorkspaceState`), and which view the side bar shows (`LayoutState.side_bar_view`). A Search editor is kept only when saved to a `.code-search` file. |

## VS Code tests ported

From VS Code 1.150.0: `ripgrepTextSearchEngineUtils.test.ts` (the regex fixes and unicode escapes, in `search/src/query.rs`); `queryBuilder.test.ts`, "parseSearchPaths" and `fixPath` (in `search/src/paths.rs`); `search.test.ts`, "TextSearchResult" (the previews, in `search/src/text.rs`); `replace.test.ts` (in `search/src/replace.rs`); `searchResult.test.ts`, `searchViewlet.test.ts` ("Comparer", "Advanced Comparer") and `searchModel.test.ts`'s `getReplaceString` cases (in `ui/src/search_view/results.rs`, lines and columns from 0); `history.test.ts`, "History Navigator" (in `ui/src/search_view/history.rs`). Not ported: `searchView.test.ts`, `searchWidget.test.ts`, `searchActions.test.ts` and `textSearchQuickAccess.test.ts`, which test the DOM and the workbench's services: their behaviour is tested through the shell; `searchEditorModel.test.ts`, which tests a model the Search editor here does not have (its text is an ordinary document); `searchNotebookHelpers.test.ts` and `searchChatContext.test.ts`, for notebooks and chat.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `search`, `settings`, `state`, `editor`, `theme` and the other crates stay UI-free and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", naming the file it follows.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, with VS Code's default added to `crates/theme/src/defaults.rs` as `[dark, light, hcDark, hcLight]`.
- Every icon is a Lucide icon (`crates/ui/src/icons.rs`, ISC, from `lucide-static` 1.94.0). No codicons.
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window.
- In a GPUI test, the search's threads must not wake the window: share a batch and take it on a timer (Task 9). An element that is `invisible()` has no debug bounds, and toggling `display: none` through `group_hover` panics ("must call prepaint before paint"): hide row actions with `absolute` and visibility.
- Editor positions (`buffer::Position`, `Range`) count lines and columns from 1; `search::TextRange` counts them from 0. Convert where a match opens.
- After changing `default_keybindings.json`, `touch` it before running tests if the target directory is shared: a stale build of the `settings` crate can keep the old keys.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; Step 3 gives the rest.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Screenshots and anything measured stay in `D:\bench`. P24 is not the last phase of M3, so there is no benchmark run.
- Every window a check opens goes on the laptop screen (the leftmost), with no visible console window.
- Commands are PowerShell 7 from `D:\dev\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, with `wip/p24-plan`, and prune.

## Starting state (checked 2026-12-21)

| Need | State |
| --- | --- |
| `main` | At `2183cff` (P23). Work on `feat/p24-global-search`. |
| `crates/search` | P23's file index (`files::FileIndex`, `FileSearchOptions`) and excludes (`exclude::Excludes`); no text search. |
| `crates/settings` | `settings::search` has P23's settings of file search and quick open; none of the Search view or Search editor. |
| `crates/state` | `LayoutState` has no side bar view; `WorkspaceState` keeps no search. |
| `crates/ui` | The activity bar's Search icon does nothing; the side bar shows only the explorer. Quick access (P23) has no `%`. |
| This plan | Its code was built and tested on a scratch branch (`wip/p24-plan`), a test commit and an implementation commit per task, and the blocks below were generated from those commits. Each Step 2 gives what the run of that task's test commit said. At the last commit 646 `ui` tests and the rest of the workspace's passed except `backend --test watch excluded_paths_are_not_reported`, which fails on `main` too (an event for `.git/objects`); clippy, `cargo fmt --check`, `cargo deny` and the GPUI boundary check were clean. Not tried in the app: see Task 16. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/search/src/query.rs` (new) | `TextQuery`, `TextMatcher` (Rust engine or PCRE2), VS Code's regex fixes |
| `crates/search/src/paths.rs` (new) | "files to include" and "files to exclude": `parse_search_paths`, `SearchPaths`, `Globs` |
| `crates/search/src/text.rs` (new), `files.rs` | `search_text`: the walk, the searcher, previews, context lines, open editors, the result limit, cancelling |
| `crates/search/src/replace.rs` (new) | `ReplacePattern`: what a match becomes, case preserved |
| `crates/settings/src/search.rs` | `SearchOptions` gains the view's and the editor's settings (`search.*`, `search.searchEditor.*`) |
| `crates/state/src/layout.rs`, `workspace.rs` | The side bar's view; the Search view's state and history per workspace |
| `crates/ui/src/search_view.rs` (new) | The Search view: its inputs, toggles, messages, commands, and its editor mode for the Search editor |
| `crates/ui/src/search_view/results.rs` (new) | `SearchResults`: files and matches in VS Code's order, rows as list or tree, previews |
| `crates/ui/src/search_view/history.rs`, `message.rs`, `run.rs`, `list.rs`, `replace.rs` (new) | History; the line under the inputs; running and streaming a search; the results list; replace and dismiss |
| `crates/ui/src/search_editor.rs` (new) | The Search editor: serializing results, `.code-search` files, context lines, going to a match |
| `crates/ui/src/quick_text_search.rs` (new) | `%` in quick access |
| `crates/ui/src/quick_pick.rs`, `quick_access.rs`, `quick_access/providers.rs` | Header rows in the quick pick; the `%` provider |
| `crates/ui/src/files.rs`, `editor_view.rs`, `editors/area.rs` | Saving and opening `.code-search` files; a Search editor's marked matches and inputs |
| `crates/ui/src/activity_bar.rs`, `workbench_layout.rs`, `shell.rs`, `commands.rs`, `command_palette.rs`, `crates/settings/src/default_keybindings.json` | The side bar's views, the shell's fields, the commands, their titles and keys |
| `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `icons.rs` | `search.resultsInfoForeground`, `textLink.foreground`, `diffEditor.*TextBackground`, `searchEditor.findMatchBackground`; Lucide icons of the view |

---

### Task 1: The text query compiles as ripgrep's would

Commits on `wip/p24-plan`: `41e4c8d` (test(search): the text query compiles as ripgrep's would) and `1275bf0` (feat(search): the text query compiles as ripgrep's would).

**Files:**
- Create: `crates/search/src/query.rs`
- Modify: `Cargo.lock`, `crates/search/Cargo.toml`, `crates/search/src/lib.rs`
- Test: `crates/search/src/query.rs`

**Interfaces:**
- Consumes: New in `search`: ripgrep's `grep-searcher` 0.1.18, `grep-regex` 0.1.15, `grep-matcher` 0.1.10 and `grep-pcre2` 0.1.11 (Unlicense/MIT; PCRE2 itself BSD), `encoding_rs` 0.8 and `regex-syntax` 0.8; `regex` 1 for the tests.
- Produces: in `crates/search/src/lib.rs`: `mod query`; in `crates/search/src/query.rs`: `struct TextQuery`, `TextQuery::new()`, `is_multiline_regex_source()`, `struct QueryError`, `enum TextMatcher`, `TextMatcher::new()`, `TextMatcher::is_pcre2()`, `escape_regex()`, `unicode_escapes_to_pcre2()`, `fix_newline()`, `fix_regex_newline()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index a70340e..24c12f8 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -625,6 +625,7 @@ source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "a680398c10c7bc0488067c4612226ea905a85f607134b69f3068d505d58c4214"
 dependencies = [
  "memchr",
+ "regex-automata",
  "serde_core",
 ]
 
@@ -1350,6 +1351,15 @@ dependencies = [
  "simdutf8",
 ]
 
+[[package]]
+name = "encoding_rs_io"
+version = "0.1.8"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "fba3fe847045ecff794b9c138293a80db914678c453ad63fbf0c6a9eb6e00b22"
+dependencies = [
+ "encoding_rs",
+]
+
 [[package]]
 name = "endi"
 version = "1.1.1"
@@ -2315,6 +2325,54 @@ dependencies = [
  "which",
 ]
 
+[[package]]
+name = "grep-matcher"
+version = "0.1.10"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "2749f3ee57cd8e3ec525b1e7767303128ee83bd19b3ea2e878e3be793f6484c3"
+dependencies = [
+ "memchr",
+]
+
+[[package]]
+name = "grep-pcre2"
+version = "0.1.11"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "f210ac28798ad325aeafa0b6021e95940b1c7c707f1149433a3cf64a2820b97d"
+dependencies = [
+ "grep-matcher",
+ "log",
+ "pcre2",
+]
+
+[[package]]
+name = "grep-regex"
+version = "0.1.15"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "a0697a1fa79c8bcd1c86afa18d7361963e80bc47f0b6e75c24d420ad3aadcc07"
+dependencies = [
+ "bstr",
+ "grep-matcher",
+ "log",
+ "regex-automata",
+ "regex-syntax",
+]
+
+[[package]]
+name = "grep-searcher"
+version = "0.1.18"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "10863a5777b86c61ef2b19bd5f34b9983d5093af1758c7f88036e88c3134bf28"
+dependencies = [
+ "bstr",
+ "encoding_rs",
+ "encoding_rs_io",
+ "grep-matcher",
+ "log",
+ "memchr",
+ "memmap2",
+]
+
 [[package]]
 name = "half"
 version = "2.7.1"
@@ -3981,6 +4039,28 @@ dependencies = [
  "hmac",
 ]
 
+[[package]]
+name = "pcre2"
+version = "0.2.11"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "9e970b0fcce0c7ee6ef662744ff711f21ccd6f11b7cf03cd187a80e89797fc67"
+dependencies = [
+ "libc",
+ "log",
+ "pcre2-sys",
+]
+
+[[package]]
+name = "pcre2-sys"
+version = "0.2.10"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "18b9073c1a2549bd409bf4a32c94d903bb1a09bf845bc306ae148897fa0760a4"
+dependencies = [
+ "cc",
+ "libc",
+ "pkg-config",
+]
+
 [[package]]
 name = "percent-encoding"
 version = "2.3.2"
@@ -4810,9 +4890,16 @@ name = "search"
 version = "0.0.0"
 dependencies = [
  "backend",
+ "encoding_rs",
  "fuzzy",
  "globset",
+ "grep-matcher",
+ "grep-pcre2",
+ "grep-regex",
+ "grep-searcher",
  "ignore",
+ "regex",
+ "regex-syntax",
  "settings",
  "tempfile",
 ]
diff --git a/crates/search/Cargo.toml b/crates/search/Cargo.toml
index eb3e06f..dde3506 100644
--- a/crates/search/Cargo.toml
+++ b/crates/search/Cargo.toml
@@ -14,6 +14,13 @@ fuzzy.workspace = true
 settings.workspace = true
 globset = "0.4.22"
 ignore = "0.4.35"
+grep-searcher = "0.1.18"
+grep-regex = "0.1.15"
+grep-matcher = "0.1.10"
+grep-pcre2 = "0.1.11"
+encoding_rs = "0.8.44"
+regex-syntax = "0.8.12"
 
 [dev-dependencies]
+regex = "1.13.2"
 tempfile = "3.27.0"
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index fb66b83..48cf558 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -3,5 +3,7 @@
 
 pub mod exclude;
 pub mod files;
+pub mod query;
 
 pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS};
+pub use query::{QueryError, TextMatcher, TextQuery};
diff --git a/crates/search/src/query.rs b/crates/search/src/query.rs
new file mode 100644
index 0000000..9cd8b32
--- /dev/null
+++ b/crates/search/src/query.rs
@@ -0,0 +1,195 @@
+//! What to search for in the files' text, made into a matcher as VS Code 1.150.0 has ripgrep make
+//! it (`src/vs/workbench/services/search/node/ripgrepTextSearchEngine.ts`, `getRgArgs`, MIT,
+//! Copyright (c) Microsoft Corporation): `--crlf`, `--ignore-case` or `--case-sensitive`,
+//! `--fixed-strings` for plain text, a whole word through `createRegExp`
+//! (`src/vs/base/common/strings.ts`), `--multiline` when the text or pattern spans lines, and
+//! `--engine auto` for a regular expression: Rust's `regex` first, PCRE2 when that cannot take
+//! the pattern (look-around, backreferences). `fixRegexNewline`, `fixNewline` and
+//! `unicodeEscapesToPCRE2` are ported from the same file.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    // From `ripgrepTextSearchEngineUtils.test.ts`.
+
+    #[test]
+    fn unicode_escapes_to_pcre2_as_vs_code() {
+        let cases = [
+            ("\\u1234", "\\x{1234}"),
+            ("\\u1234\\u0001", "\\x{1234}\\x{0001}"),
+            ("foo\\u1234bar", "foo\\x{1234}bar"),
+            ("\\\\\\u1234", "\\\\\\x{1234}"),
+            ("foo\\\\\\u1234", "foo\\\\\\x{1234}"),
+            ("\\u{1234}", "\\x{1234}"),
+            ("\\u{1234}\\u{0001}", "\\x{1234}\\x{0001}"),
+            ("foo\\u{1234}bar", "foo\\x{1234}bar"),
+            ("[\\u00A0-\\u00FF]", "[\\x{00A0}-\\x{00FF}]"),
+            ("foo\\u{123456}7bar", "foo\\u{123456}7bar"),
+            ("\\u123", "\\u123"),
+            ("foo", "foo"),
+            ("", ""),
+        ];
+        for (input, expected) in cases {
+            assert_eq!(unicode_escapes_to_pcre2(input), expected, "{input}");
+        }
+    }
+
+    #[test]
+    fn fix_regex_newline_src() {
+        let cases = [
+            ("foo", "foo"),
+            ("invalid(", "invalid("),
+            ("fo\\no", "fo\\r?\\no"),
+            ("f\\no\\no", "f\\r?\\no\\r?\\no"),
+            ("f[a-z\\n1]", "f(?:[a-z1]|\\r?\\n)"),
+            ("f[\\n-a]", "f[\\n-a]"),
+            ("(?<=\\n)\\w", "(?<=\\n)\\w"),
+            ("fo\\n+o", "fo(?:\\r?\\n)+o"),
+            ("fo[^\\n]o", "fo(?!\\r?\\n)o"),
+            ("fo[^\\na-z]o", "fo(?!\\r?\\n|[a-z])o"),
+            ("foo[^\\n]+o", "foo.+o"),
+            ("foo[^\\nzq]+o", "foo[^zq]+o"),
+            // preserves quantifiers, #137899
+            ("fo[^\\S\\n]*o", "fo[^\\S]*o"),
+            ("fo[^\\S\\n]{3,}o", "fo[^\\S]{3,}o"),
+        ];
+        for (input, expected) in cases {
+            assert_eq!(fix_regex_newline(input), expected, "{input}");
+        }
+    }
+
+    #[test]
+    fn fix_regex_newline_re() {
+        let cases = [
+            ("foo", "foo", true),
+            ("foo\\n", "foo\r\n", true),
+            ("foo\\n\\n", "foo\n\n", true),
+            ("foo\\n\\n", "foo\r\n\r\n", true),
+            ("foo\\n", "foo\n", true),
+            ("foo\\nabc", "foo\r\nabc", true),
+            ("foo\\nabc", "foo\nabc", true),
+            ("foo\\r\\n", "foo\r\n", true),
+            ("foo\\n+abc", "foo\r\nabc", true),
+            ("foo\\n+abc", "foo\n\n\nabc", true),
+            ("foo\\n+abc", "foo\r\n\r\n\r\nabc", true),
+            ("foo[\\n-9]+abc", "foo1abc", true),
+        ];
+        for (input, text, should_match) in cases {
+            let fixed = fix_regex_newline(input);
+            let regex = regex::Regex::new(&fixed).unwrap();
+            assert_eq!(
+                regex.is_match(text),
+                should_match,
+                "{input} => {fixed}, {text:?}"
+            );
+        }
+    }
+
+    #[test]
+    fn fix_newline_matching() {
+        let cases = [
+            ("foo", "foo", true),
+            ("foo\n", "foo\r\n", true),
+            ("foo\n", "foo\n", true),
+            ("foo\nabc", "foo\r\nabc", true),
+            ("foo\nabc", "foo\nabc", true),
+            ("foo\r\n", "foo\r\n", true),
+            ("foo\nbarc", "foobar", false),
+            ("foobar", "foo\nbar", false),
+        ];
+        for (input, text, should_match) in cases {
+            let fixed = fix_newline(input);
+            let regex = regex::Regex::new(&fixed).unwrap();
+            assert_eq!(
+                regex.is_match(text),
+                should_match,
+                "{input:?} => {fixed}, {text:?}"
+            );
+        }
+    }
+
+    // The rest is this crate's.
+
+    fn finds(query: &TextQuery, text: &str) -> Vec<String> {
+        let matcher = TextMatcher::new(query).unwrap();
+        let mut found = Vec::new();
+        matcher
+            .find_iter(text.as_bytes(), |m| {
+                found.push(text[m.start()..m.end()].to_owned());
+                true
+            })
+            .unwrap();
+        found
+    }
+
+    #[test]
+    fn plain_text_is_found_as_it_is_and_ignores_case_unless_asked() {
+        let query = TextQuery::new("a.b", false, false, false, false);
+        assert_eq!(finds(&query, "a.b axb A.B"), ["a.b", "A.B"]);
+        let query = TextQuery::new("a.b", false, true, false, false);
+        assert_eq!(finds(&query, "a.b axb A.B"), ["a.b"]);
+    }
+
+    #[test]
+    fn smart_case_matches_case_only_with_a_capital() {
+        assert!(!TextQuery::new("foo", false, false, false, true).is_case_sensitive);
+        assert!(TextQuery::new("Foo", false, false, false, true).is_case_sensitive);
+        // An escape is not a capital.
+        assert!(!TextQuery::new("\\Wfoo", true, false, false, true).is_case_sensitive);
+        assert!(!TextQuery::new("Foo", false, false, false, false).is_case_sensitive);
+    }
+
+    #[test]
+    fn a_whole_word_has_boundaries_where_it_starts_and_ends_with_a_word_character() {
+        let query = TextQuery::new("foo", false, false, true, false);
+        assert_eq!(finds(&query, "foo food foo_ (foo)"), ["foo", "foo"]);
+        assert_eq!(whole_word_source("-foo", false), "-foo\\b");
+        assert_eq!(whole_word_source("a.b", false), "\\ba\\.b\\b");
+    }
+
+    #[test]
+    fn a_regex_that_rust_cannot_take_goes_to_pcre2() {
+        let query = TextQuery::new("(?<=a)b", true, true, false, false);
+        let matcher = TextMatcher::new(&query).unwrap();
+        assert!(matcher.is_pcre2());
+        assert_eq!(finds(&query, "ab cb ab"), ["b", "b"]);
+        let query = TextQuery::new("(a)\\1", true, true, false, false);
+        assert_eq!(finds(&query, "ab aa"), ["aa"]);
+        assert!(
+            !TextMatcher::new(&TextQuery::new("a+", true, true, false, false))
+                .unwrap()
+                .is_pcre2()
+        );
+    }
+
+    #[test]
+    fn a_broken_regex_says_why() {
+        let query = TextQuery::new("a(", true, true, false, false);
+        let err = TextMatcher::new(&query).unwrap_err();
+        assert!(err.0.contains("unclosed group"), "{err}");
+    }
+
+    #[test]
+    fn a_line_break_makes_the_query_multiline_and_matches_crlf() {
+        let query = TextQuery::new("a\\nb", true, true, false, false);
+        assert!(query.is_multiline);
+        assert_eq!(finds(&query, "a\r\nb a\nb"), ["a\r\nb", "a\nb"]);
+        let query = TextQuery::new("a\nb", false, true, false, false);
+        assert!(query.is_multiline);
+        assert_eq!(finds(&query, "a\r\nb"), ["a\r\nb"]);
+        assert!(!TextQuery::new("a\\.b", true, true, false, false).is_multiline);
+    }
+
+    #[test]
+    fn two_dashes_are_text() {
+        let query = TextQuery::new("--", false, true, false, false);
+        assert_eq!(finds(&query, "a -- b"), ["--"]);
+    }
+
+    #[test]
+    fn dollar_matches_before_crlf() {
+        let query = TextQuery::new("b$", true, true, false, false);
+        assert_eq!(finds(&query, "ab\r\ncd"), ["b"]);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p search`.
Expect: does not compile: "unresolved imports `query::QueryError`, `query::TextMatcher`, `query::TextQuery`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/search/src/query.rs b/crates/search/src/query.rs
index 9cd8b32..0e37d31 100644
--- a/crates/search/src/query.rs
+++ b/crates/search/src/query.rs
@@ -7,6 +7,411 @@
 //! the pattern (look-around, backreferences). `fixRegexNewline`, `fixNewline` and
 //! `unicodeEscapesToPCRE2` are ported from the same file.
 
+use std::fmt;
+
+use grep_matcher::{ByteSet, LineMatchKind, LineTerminator, Match, Matcher, NoCaptures, NoError};
+use regex_syntax::ast::{self, Ast, ClassSet, ClassSetItem, LiteralKind, SpecialLiteralKind};
+
+/// What the search view asks for: the text and its three toggles.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct TextQuery {
+    pub pattern: String,
+    pub is_regex: bool,
+    pub is_case_sensitive: bool,
+    pub is_word_match: bool,
+    /// The pattern can match across lines: `queryBuilder.ts` sets it for a regular expression
+    /// that names a line break, or text that holds one.
+    pub is_multiline: bool,
+}
+
+impl TextQuery {
+    /// A query as `QueryBuilder.text` makes it: `is_multiline` from the pattern, and with
+    /// `search.smartCase` a pattern without capitals ignores case.
+    pub fn new(
+        pattern: &str,
+        is_regex: bool,
+        match_case: bool,
+        whole_word: bool,
+        smart_case: bool,
+    ) -> Self {
+        let is_case_sensitive = if smart_case && !match_case {
+            if is_regex {
+                regex_has_capital(pattern)
+            } else {
+                pattern.chars().any(char::is_uppercase)
+            }
+        } else {
+            match_case
+        };
+        let is_multiline = if is_regex {
+            is_multiline_regex_source(pattern)
+        } else {
+            pattern.contains('\n')
+        };
+        Self {
+            pattern: pattern.to_owned(),
+            is_regex,
+            is_case_sensitive,
+            is_word_match: whole_word,
+            is_multiline,
+        }
+    }
+}
+
+/// `strings.isMultilineRegexSource`: the pattern names `\n`, `\r` or `\W`.
+pub fn is_multiline_regex_source(search: &str) -> bool {
+    if search.is_empty() {
+        return false;
+    }
+    let chars: Vec<char> = search.chars().collect();
+    let mut i = 0;
+    while i < chars.len() {
+        if chars[i] == '\n' {
+            return true;
+        }
+        if chars[i] == '\\' {
+            i += 1;
+            if i >= chars.len() {
+                break;
+            }
+            if matches!(chars[i], 'n' | 'r' | 'W') {
+                return true;
+            }
+        }
+        i += 1;
+    }
+    false
+}
+
+/// `strings.containsUppercaseCharacter(pattern, true)`: a capital outside an escape.
+fn regex_has_capital(pattern: &str) -> bool {
+    let mut chars = pattern.chars();
+    while let Some(c) = chars.next() {
+        if c == '\\' {
+            chars.next();
+        } else if c.is_uppercase() {
+            return true;
+        }
+    }
+    false
+}
+
+/// Why a query could not be searched for.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct QueryError(pub String);
+
+impl fmt::Display for QueryError {
+    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
+        f.write_str(&self.0)
+    }
+}
+
+impl std::error::Error for QueryError {}
+
+/// The compiled query: Rust's regex engine, or PCRE2 for what it cannot take.
+#[derive(Debug, Clone)]
+pub enum TextMatcher {
+    Rust(grep_regex::RegexMatcher),
+    Pcre2(grep_pcre2::RegexMatcher),
+}
+
+impl TextMatcher {
+    /// Compiles the query as `getRgArgs` has ripgrep do it.
+    pub fn new(query: &TextQuery) -> Result<Self, QueryError> {
+        let mut pattern = query.pattern.clone();
+        let mut is_regex = query.is_regex;
+        // ripgrep takes `--` for its separator; VS Code searches for it as a regular expression.
+        if pattern == "--" {
+            is_regex = true;
+            pattern = "\\-\\-".to_owned();
+        }
+        if query.is_multiline && !is_regex {
+            pattern = escape_regex(&pattern);
+            is_regex = true;
+        }
+        if is_regex {
+            pattern = unicode_escapes_to_pcre2(&pattern);
+        }
+        let fixed_strings;
+        if query.is_word_match {
+            pattern = whole_word_source(&pattern, is_regex);
+            fixed_strings = false;
+        } else if is_regex {
+            pattern = fix_newline(&fix_regex_newline(&pattern));
+            fixed_strings = false;
+        } else {
+            fixed_strings = true;
+        }
+        let mut rust = grep_regex::RegexMatcherBuilder::new();
+        rust.case_insensitive(!query.is_case_sensitive)
+            .multi_line(true)
+            .crlf(true)
+            .fixed_strings(fixed_strings);
+        if !query.is_multiline {
+            rust.line_terminator(Some(b'\n'));
+        }
+        let rust_error = match rust.build(&pattern) {
+            Ok(matcher) => return Ok(Self::Rust(matcher)),
+            Err(err) => err,
+        };
+        if fixed_strings {
+            return Err(QueryError(rust_error.to_string()));
+        }
+        let mut pcre2 = grep_pcre2::RegexMatcherBuilder::new();
+        pcre2
+            .caseless(!query.is_case_sensitive)
+            .multi_line(true)
+            .crlf(true)
+            .utf(true)
+            .ucp(true)
+            .jit_if_available(true);
+        pcre2
+            .build(&pattern)
+            .map(Self::Pcre2)
+            // The first engine's message: it is the one ripgrep shows when both fail.
+            .map_err(|_| QueryError(rust_error.to_string()))
+    }
+
+    /// Whether PCRE2 took the pattern.
+    pub fn is_pcre2(&self) -> bool {
+        matches!(self, Self::Pcre2(_))
+    }
+}
+
+impl Matcher for TextMatcher {
+    type Captures = NoCaptures;
+    type Error = NoError;
+
+    fn find_at(&self, haystack: &[u8], at: usize) -> Result<Option<Match>, NoError> {
+        Ok(match self {
+            Self::Rust(matcher) => matcher.find_at(haystack, at).unwrap_or(None),
+            Self::Pcre2(matcher) => matcher.find_at(haystack, at).unwrap_or(None),
+        })
+    }
+
+    fn new_captures(&self) -> Result<NoCaptures, NoError> {
+        Ok(NoCaptures::new())
+    }
+
+    fn non_matching_bytes(&self) -> Option<&ByteSet> {
+        match self {
+            Self::Rust(matcher) => matcher.non_matching_bytes(),
+            Self::Pcre2(matcher) => matcher.non_matching_bytes(),
+        }
+    }
+
+    fn line_terminator(&self) -> Option<LineTerminator> {
+        match self {
+            Self::Rust(matcher) => matcher.line_terminator(),
+            Self::Pcre2(matcher) => matcher.line_terminator(),
+        }
+    }
+
+    fn find_candidate_line(&self, haystack: &[u8]) -> Result<Option<LineMatchKind>, NoError> {
+        Ok(match self {
+            Self::Rust(matcher) => matcher.find_candidate_line(haystack).unwrap_or(None),
+            Self::Pcre2(matcher) => matcher.find_candidate_line(haystack).unwrap_or(None),
+        })
+    }
+}
+
+/// `strings.escapeRegExpCharacters`.
+pub fn escape_regex(value: &str) -> String {
+    let mut escaped = String::with_capacity(value.len());
+    for c in value.chars() {
+        if "\\{}*+?|^$.[]()".contains(c) {
+            escaped.push('\\');
+        }
+        escaped.push(c);
+    }
+    escaped
+}
+
+/// `createRegExp(pattern, isRegex, { wholeWord: true }).source`: `\b` on each side that starts
+/// or ends with a word character.
+fn whole_word_source(pattern: &str, is_regex: bool) -> String {
+    let mut source = if is_regex {
+        pattern.to_owned()
+    } else {
+        escape_regex(pattern)
+    };
+    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
+    if is_word(source.chars().next()) {
+        source.insert_str(0, "\\b");
+    }
+    if is_word(source.chars().last()) {
+        source.push_str("\\b");
+    }
+    source
+}
+
+/// `unicodeEscapesToPCRE2`: `\u1234` and `\u{1234}` become `\x{1234}`, which both engines take.
+pub fn unicode_escapes_to_pcre2(pattern: &str) -> String {
+    let chars: Vec<char> = pattern.chars().collect();
+    let mut out = String::with_capacity(pattern.len());
+    let mut i = 0;
+    while i < chars.len() {
+        if chars[i] != '\\' {
+            out.push(chars[i]);
+            i += 1;
+            continue;
+        }
+        // A backslash: `\\` stays as it is, `\u` with four hex digits (or four in braces) turns.
+        let Some(&next) = chars.get(i + 1) else {
+            out.push('\\');
+            break;
+        };
+        if next == 'u' || next == 'U' {
+            let hex = |from: usize| -> Option<String> {
+                let digits: String = chars.get(from..from + 4)?.iter().collect();
+                digits
+                    .chars()
+                    .all(|c| c.is_ascii_alphanumeric())
+                    .then_some(digits)
+            };
+            if let Some(digits) = hex(i + 2) {
+                out.push_str(&format!("\\x{{{digits}}}"));
+                i += 6;
+                continue;
+            }
+            if chars.get(i + 2) == Some(&'{')
+                && let Some(digits) = hex(i + 3)
+                && chars.get(i + 7) == Some(&'}')
+            {
+                out.push_str(&format!("\\x{{{digits}}}"));
+                i += 8;
+                continue;
+            }
+        }
+        out.push('\\');
+        out.push(next);
+        i += 2;
+    }
+    out
+}
+
+/// `fixNewline`: a line break in the text matches `\r\n` too.
+pub fn fix_newline(pattern: &str) -> String {
+    pattern.replace('\n', "\\r?\\n")
+}
+
+/// `fixRegexNewline`: each `\n` of a regular expression matches `\r\n` too, with the care that a
+/// character class and a quantifier need. A pattern that does not parse is left as it is, as is a
+/// `\n` in a lookbehind (which `regex-syntax` does not parse either).
+pub fn fix_regex_newline(pattern: &str) -> String {
+    let Ok(ast) = ast::parse::Parser::new().parse(pattern) else {
+        return pattern.to_owned();
+    };
+    let mut edits: Vec<(usize, usize, String)> = Vec::new();
+    collect_newline_fixes(pattern, &ast, false, &mut edits);
+    edits.sort_by_key(|edit| edit.0);
+    let mut output = String::with_capacity(pattern.len() + 8 * edits.len());
+    let mut emitted = 0;
+    for (start, end, text) in edits {
+        if start < emitted {
+            continue;
+        }
+        output.push_str(&pattern[emitted..start]);
+        output.push_str(&text);
+        emitted = end;
+    }
+    output.push_str(&pattern[emitted..]);
+    output
+}
+
+fn is_line_feed(kind: &LiteralKind) -> bool {
+    matches!(kind, LiteralKind::Special(SpecialLiteralKind::LineFeed))
+}
+
+/// Walks the pattern. `quantified`: the node is the operand of a quantifier.
+fn collect_newline_fixes(
+    pattern: &str,
+    node: &Ast,
+    quantified: bool,
+    edits: &mut Vec<(usize, usize, String)>,
+) {
+    match node {
+        Ast::Literal(literal) if is_line_feed(&literal.kind) => {
+            let text = if quantified { "(?:\\r?\\n)" } else { "\\r?\\n" };
+            edits.push((
+                literal.span.start.offset,
+                literal.span.end.offset,
+                text.into(),
+            ));
+        }
+        Ast::ClassBracketed(class) => {
+            let ClassSet::Item(ClassSetItem::Union(union)) = &class.kind else {
+                if let ClassSet::Item(ClassSetItem::Literal(literal)) = &class.kind
+                    && is_line_feed(&literal.kind)
+                {
+                    fix_class(pattern, class, literal, quantified, edits);
+                }
+                return;
+            };
+            let line_feed = union.items.iter().find_map(|item| match item {
+                ClassSetItem::Literal(literal) if is_line_feed(&literal.kind) => Some(literal),
+                _ => None,
+            });
+            if let Some(literal) = line_feed {
+                fix_class(pattern, class, literal, quantified, edits);
+            }
+        }
+        Ast::Repetition(repetition) => {
+            collect_newline_fixes(pattern, &repetition.ast, true, edits);
+        }
+        // A group passes on whether it is quantified: VS Code looks at the nearest quantifier.
+        Ast::Group(group) => collect_newline_fixes(pattern, &group.ast, quantified, edits),
+        Ast::Concat(concat) => {
+            for ast in &concat.asts {
+                collect_newline_fixes(pattern, ast, quantified, edits);
+            }
+        }
+        Ast::Alternation(alternation) => {
+            for ast in &alternation.asts {
+                collect_newline_fixes(pattern, ast, quantified, edits);
+            }
+        }
+        _ => {}
+    }
+}
+
+/// A `\n` in a bracket expression: `[a-z\n]` becomes `(?:[a-z]|\r?\n)`, `[^a-z\n]` becomes
+/// `(?!\r?\n|[a-z])`, or `[^a-z]` (`.` when nothing is left) when quantified.
+fn fix_class(
+    pattern: &str,
+    class: &ast::ClassBracketed,
+    literal: &ast::Literal,
+    quantified: bool,
+    edits: &mut Vec<(usize, usize, String)>,
+) {
+    let (start, end) = (class.span.start.offset, class.span.end.offset);
+    let (char_start, char_end) = (literal.span.start.offset, literal.span.end.offset);
+    let open = if class.negated { 2 } else { 1 };
+    let other = format!(
+        "{}{}",
+        &pattern[start + open..char_start],
+        &pattern[char_end..end - 1]
+    );
+    let text = if class.negated {
+        if quantified {
+            if other.is_empty() {
+                ".".to_owned()
+            } else {
+                format!("[^{other}]")
+            }
+        } else if other.is_empty() {
+            "(?!\\r?\\n)".to_owned()
+        } else {
+            format!("(?!\\r?\\n|[{other}])")
+        }
+    } else if other.is_empty() {
+        "\\r?\\n".to_owned()
+    } else {
+        format!("(?:[{other}]|\\r?\\n)")
+    };
+    edits.push((start, end, text));
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p search`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(search): the text query compiles as ripgrep's would
```

---

### Task 2: Files to include and exclude are read as VS Code reads them

Commits on `wip/p24-plan`: `add5e74` (test(search): files to include and exclude are read as VS Code reads them) and `8bb1a94` (feat(search): files to include and exclude are read as VS Code reads them).

**Files:**
- Create: `crates/search/src/paths.rs`
- Modify: `crates/search/src/lib.rs`
- Test: `crates/search/src/paths.rs`

**Interfaces:**
- Consumes: P23's `search::exclude` (`files.exclude`/`search.exclude` globs) and `globset`.
- Produces: in `crates/search/src/lib.rs`: `mod paths`; in `crates/search/src/paths.rs`: `struct SearchPath`, `struct SearchPaths`, `SearchPaths::is_empty()`, `parse_search_paths()`, `split_glob_aware()`, `struct Globs`, `Globs::new()`, `Globs::is_empty()`, `Globs::is_match()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index 48cf558..c22d41c 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -3,7 +3,9 @@
 
 pub mod exclude;
 pub mod files;
+pub mod paths;
 pub mod query;
 
 pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS};
+pub use paths::{Globs, SearchPath, SearchPaths, parse_search_paths};
 pub use query::{QueryError, TextMatcher, TextQuery};
diff --git a/crates/search/src/paths.rs b/crates/search/src/paths.rs
new file mode 100644
index 0000000..41739e6
--- /dev/null
+++ b/crates/search/src/paths.rs
@@ -0,0 +1,171 @@
+//! The search view's "files to include" and "files to exclude", read as VS Code 1.150.0's
+//! `QueryBuilder` reads them for a window with one folder
+//! (`src/vs/workbench/services/search/common/queryBuilder.ts`, `parseSearchPaths` and the
+//! functions it calls, MIT, Copyright (c) Microsoft Corporation): comma-separated, a segment that
+//! starts with `./`, `../` or is absolute is a search path (a folder to search, with the glob after
+//! it), any other is a glob anywhere (`a` is `**/a` and `**/a/**`, `.js` is `*.js`).
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn sorted(mut patterns: Vec<String>) -> Vec<String> {
+        patterns.sort();
+        patterns
+    }
+
+    fn strings(patterns: &[&str]) -> Vec<String> {
+        sorted(patterns.iter().map(|p| p.to_string()).collect())
+    }
+
+    /// `fixPath` of `queryBuilder.test.ts`: a drive on Windows.
+    fn fix_path(path: &str) -> String {
+        if cfg!(windows) {
+            format!("c:{}", path.replace('/', "\\"))
+        } else {
+            path.to_owned()
+        }
+    }
+
+    fn uri(path: &str) -> PathBuf {
+        PathBuf::from(fix_path(path))
+    }
+
+    fn root() -> PathBuf {
+        uri("/foo/root")
+    }
+
+    fn search_paths(text: &str) -> Vec<(PathBuf, Vec<String>)> {
+        parse_search_paths(text, Some(&root()), None)
+            .search_paths
+            .into_iter()
+            .map(|path| (path.path, sorted(path.patterns)))
+            .collect()
+    }
+
+    // From `queryBuilder.test.ts`, "parseSearchPaths 1".
+
+    #[test]
+    fn simple_includes() {
+        let cases: [(&str, &[&str]); 6] = [
+            ("a", &["**/a/**", "**/a"]),
+            ("a/b", &["**/a/b", "**/a/b/**"]),
+            ("a/b,  c", &["**/a/b", "**/c", "**/a/b/**", "**/c/**"]),
+            ("a,.txt", &["**/a", "**/a/**", "**/*.txt", "**/*.txt/**"]),
+            ("a,,,b", &["**/a", "**/a/**", "**/b", "**/b/**"]),
+            ("**/a,b/**", &["**/a", "**/a/**", "**/b/**"]),
+        ];
+        for (text, expected) in cases {
+            let info = parse_search_paths(text, Some(&root()), None);
+            assert_eq!(sorted(info.patterns), strings(expected), "{text}");
+            assert!(info.search_paths.is_empty(), "{text}");
+        }
+    }
+
+    #[test]
+    fn absolute_includes() {
+        let with_globs = |path: &str, globs: &[&str]| (uri(path), strings(globs));
+        assert_eq!(
+            search_paths(&fix_path("/foo/bar")),
+            [with_globs("/foo/bar", &[])]
+        );
+        let info = parse_search_paths(&format!("{},a", fix_path("/foo/bar")), None, None);
+        assert_eq!(info.search_paths.len(), 1);
+        assert_eq!(sorted(info.patterns), strings(&["**/a", "**/a/**"]));
+        assert_eq!(
+            search_paths(&format!("{},{}", fix_path("/foo/bar"), fix_path("/1/2"))),
+            [with_globs("/foo/bar", &[]), with_globs("/1/2", &[])]
+        );
+        assert_eq!(
+            search_paths(&format!(
+                "{},{}",
+                fix_path("/foo/bar"),
+                fix_path("/foo/../foo/bar/fooar/..")
+            )),
+            [with_globs("/foo/bar", &[])]
+        );
+        assert_eq!(
+            search_paths(&fix_path("/foo/bar/**/*.ts")),
+            [with_globs("/foo/bar", &["**/*.ts", "**/*.ts/**"])]
+        );
+        assert_eq!(
+            search_paths(&fix_path("/foo/bar/*a/b/c")),
+            [with_globs("/foo/bar", &["*a/b/c", "*a/b/c/**"])]
+        );
+        assert_eq!(
+            search_paths(&fix_path("/*a/b/c")),
+            [with_globs("/", &["*a/b/c", "*a/b/c/**"])]
+        );
+        assert_eq!(
+            search_paths(&fix_path("/foo/{b,c}ar")),
+            [with_globs("/foo", &["{b,c}ar", "{b,c}ar/**"])]
+        );
+    }
+
+    #[test]
+    fn relative_includes_with_a_single_root_folder() {
+        let in_root = |globs: &[&str]| (root(), strings(globs));
+        assert_eq!(search_paths("./a"), [in_root(&["a", "a/**"])]);
+        assert_eq!(search_paths("./a/"), [in_root(&["a", "a/**"])]);
+        assert_eq!(
+            search_paths("./a/*b/c"),
+            [in_root(&["a/*b/c", "a/*b/c/**"])]
+        );
+        assert_eq!(
+            search_paths(&format!("./a/*b/c, {}", fix_path("/project/foo"))),
+            [
+                in_root(&["a/*b/c", "a/*b/c/**"]),
+                (uri("/project/foo"), Vec::new())
+            ]
+        );
+        assert_eq!(
+            search_paths("./a/b/,./c/d"),
+            [in_root(&["a/b", "a/b/**", "c/d", "c/d/**"])]
+        );
+        assert_eq!(search_paths("../"), [(uri("/foo"), Vec::new())]);
+        assert_eq!(search_paths(".."), [(uri("/foo"), Vec::new())]);
+        assert_eq!(search_paths("..\\bar"), [(uri("/foo/bar"), Vec::new())]);
+    }
+
+    // "parseSearchPaths 2", which VS Code skips on Windows; here with a home given.
+
+    #[test]
+    fn includes_with_tilde() {
+        let home = uri("/home/me");
+        let info = parse_search_paths("~/foo/bar, a", None, Some(&home));
+        assert_eq!(info.search_paths.len(), 1);
+        assert_eq!(info.search_paths[0].path, uri("/home/me/foo/bar"));
+        assert_eq!(sorted(info.patterns), strings(&["**/a", "**/a/**"]));
+        let info = parse_search_paths(&fix_path("/foo/~/bar"), None, Some(&home));
+        assert_eq!(info.search_paths[0].path, uri("/foo/~/bar"));
+    }
+
+    // This crate's.
+
+    #[test]
+    fn commas_in_braces_do_not_split() {
+        let info = parse_search_paths("*.{ts,js}, b", Some(&root()), None);
+        assert_eq!(
+            sorted(info.patterns),
+            strings(&["**/*.{ts,js}", "**/*.{ts,js}/**", "**/b", "**/b/**"])
+        );
+    }
+
+    #[test]
+    fn a_relative_search_path_needs_a_folder() {
+        assert!(parse_search_paths("./a", None, None).is_empty());
+    }
+
+    #[test]
+    fn globs_match_relative_paths_ignoring_case_when_asked() {
+        let info = parse_search_paths("src, .md", Some(&root()), None);
+        let globs = Globs::new(&info.patterns, true);
+        assert!(globs.is_match("src/main.rs"));
+        assert!(globs.is_match("crates/a/SRC/lib.rs"));
+        assert!(globs.is_match("README.MD"));
+        assert!(!globs.is_match("crates/a/lib.rs"));
+        let globs = Globs::new(&info.patterns, false);
+        assert!(!globs.is_match("README.MD"));
+        assert!(Globs::new(&[], false).is_empty());
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p search`.
Expect: does not compile: 16 errors, such as "cannot find function `parse_search_paths`", "cannot find type `Globs`" and "unresolved imports `paths::SearchPath`, `paths::SearchPaths`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/search/src/paths.rs b/crates/search/src/paths.rs
index 41739e6..ccc2fae 100644
--- a/crates/search/src/paths.rs
+++ b/crates/search/src/paths.rs
@@ -5,6 +5,245 @@
 //! starts with `./`, `../` or is absolute is a search path (a folder to search, with the glob after
 //! it), any other is a glob anywhere (`a` is `**/a` and `**/a/**`, `.js` is `*.js`).
 
+use std::path::{Component, Path, PathBuf};
+
+use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
+
+/// A folder to search, and the globs below it that a file must match (none: every file).
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct SearchPath {
+    pub path: PathBuf,
+    pub patterns: Vec<String>,
+}
+
+/// `ISearchPathsInfo`: the search paths, and the globs that hold anywhere.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct SearchPaths {
+    pub search_paths: Vec<SearchPath>,
+    pub patterns: Vec<String>,
+}
+
+impl SearchPaths {
+    pub fn is_empty(&self) -> bool {
+        self.search_paths.is_empty() && self.patterns.is_empty()
+    }
+}
+
+/// `parseSearchPaths` after `normalizeSlashes`. `folder` is the folder open in the window, and
+/// `home` the user's home for `~/`. A relative search path with no folder open is left out, as
+/// VS Code leaves it out with no workspace.
+pub fn parse_search_paths(text: &str, folder: Option<&Path>, home: Option<&Path>) -> SearchPaths {
+    let text = text.replace('\\', "/");
+    let mut info = SearchPaths::default();
+    let mut search_paths: Vec<SearchPath> = Vec::new();
+    for segment in split_glob_aware(&text, ',') {
+        let segment = segment.trim();
+        if segment.is_empty() {
+            continue;
+        }
+        let segment = untildify(segment, home);
+        if is_search_path(&segment) {
+            for (path, pattern) in expand_search_path(&segment, folder) {
+                match search_paths.iter_mut().find(|found| found.path == path) {
+                    Some(found) => found.patterns.extend(pattern),
+                    None => search_paths.push(SearchPath {
+                        path,
+                        patterns: pattern.into_iter().collect(),
+                    }),
+                }
+            }
+        } else {
+            let mut pattern = segment.trim_end_matches('/').to_owned();
+            if pattern.starts_with('.') {
+                // ".js" is "*.js".
+                pattern.insert(0, '*');
+            }
+            for glob in expand_global_glob(&pattern) {
+                if !info.patterns.contains(&glob) {
+                    info.patterns.push(glob);
+                }
+            }
+        }
+    }
+    info.search_paths = search_paths;
+    info
+}
+
+/// `path.isAbsolute(segment) || /^\.\.?([\/\\]|$)/.test(segment)`.
+fn is_search_path(segment: &str) -> bool {
+    is_absolute(segment)
+        || segment == "."
+        || segment == ".."
+        || segment.starts_with("./")
+        || segment.starts_with("../")
+}
+
+/// Node's `path.isAbsolute` on the platform: a leading slash, or on Windows a drive too.
+fn is_absolute(path: &str) -> bool {
+    if path.starts_with('/') {
+        return true;
+    }
+    if cfg!(windows) {
+        let bytes = path.as_bytes();
+        return bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
+    }
+    false
+}
+
+/// `untildify`: `~/` and `~` alone name the home folder.
+fn untildify(segment: &str, home: Option<&Path>) -> String {
+    let Some(home) = home else {
+        return segment.to_owned();
+    };
+    let home = home.to_string_lossy().replace('\\', "/");
+    if segment == "~" {
+        home
+    } else if let Some(rest) = segment.strip_prefix("~/") {
+        format!("{}/{rest}", home.trim_end_matches('/'))
+    } else {
+        segment.to_owned()
+    }
+}
+
+/// `expandSearchPathPatterns` for one search path: the folders it names, each with its glob, the
+/// glob also with `/**` after it.
+fn expand_search_path(segment: &str, folder: Option<&Path>) -> Vec<(PathBuf, Option<String>)> {
+    let (path_portion, glob_portion) = split_glob_from_path(segment);
+    let glob_portion = glob_portion.map(|glob| normalize_glob_pattern(&glob));
+    let (path, pattern) = if is_absolute(&path_portion) {
+        (normalize(Path::new(&path_portion)), None)
+    } else {
+        let Some(folder) = folder else {
+            return Vec::new();
+        };
+        if path_portion == ".." || path_portion.starts_with("../") {
+            (normalize(&folder.join(&path_portion)), None)
+        } else {
+            let pattern = normalize_glob_pattern(&path_portion);
+            let pattern = (!pattern.is_empty() && pattern != ".").then_some(pattern);
+            (folder.to_owned(), pattern)
+        }
+    };
+    let pattern = match (pattern, glob_portion) {
+        (Some(pattern), Some(glob)) => Some(format!("{pattern}/{glob}")),
+        (pattern, glob) => pattern.or(glob),
+    };
+    match pattern {
+        Some(pattern) if !pattern.ends_with("**") => {
+            let below = format!("{pattern}/**");
+            vec![(path.clone(), Some(pattern)), (path, Some(below))]
+        }
+        pattern => vec![(path, pattern)],
+    }
+}
+
+/// `splitGlobFromPath`: the folders before the first glob character, and the rest.
+fn split_glob_from_path(search_path: &str) -> (String, Option<String>) {
+    if let Some(glob_at) = search_path.find(['*', '{', '}', '(', ')', '[', ']', '?'])
+        && let Some(slash) = search_path[..glob_at].rfind(['/', '\\'])
+    {
+        let mut path_portion = search_path[..slash].to_owned();
+        if !path_portion.contains(['/', '\\']) {
+            // The only slash: "", "C:" or "." with a slash after it.
+            path_portion.push('/');
+        }
+        return (path_portion, Some(search_path[slash + 1..].to_owned()));
+    }
+    (search_path.to_owned(), None)
+}
+
+/// `normalizeGlobPattern`: no leading `./`, no trailing slashes.
+fn normalize_glob_pattern(pattern: &str) -> String {
+    let pattern = pattern.replace('\\', "/");
+    let pattern = pattern.strip_prefix("./").unwrap_or(&pattern);
+    pattern.trim_end_matches('/').to_owned()
+}
+
+/// `expandGlobalGlob`: a glob anywhere, and anything below what it matches.
+fn expand_global_glob(pattern: &str) -> Vec<String> {
+    [format!("**/{pattern}/**"), format!("**/{pattern}")]
+        .into_iter()
+        .map(|glob| glob.replace("**/**", "**"))
+        .collect()
+}
+
+/// `glob.splitGlobAware`: splits at `separator` outside braces and brackets.
+pub fn split_glob_aware(pattern: &str, separator: char) -> Vec<String> {
+    let mut segments = Vec::new();
+    let mut current = String::new();
+    let (mut in_braces, mut in_brackets) = (false, false);
+    for c in pattern.chars() {
+        match c {
+            c if c == separator && !in_braces && !in_brackets => {
+                segments.push(std::mem::take(&mut current));
+                continue;
+            }
+            '{' => in_braces = true,
+            '}' => in_braces = false,
+            '[' => in_brackets = true,
+            ']' => in_brackets = false,
+            _ => {}
+        }
+        current.push(c);
+    }
+    segments.push(current);
+    segments
+}
+
+/// `path.normalize`: `.` and `..` resolved without touching the disk.
+fn normalize(path: &Path) -> PathBuf {
+    let mut out = PathBuf::new();
+    for component in path.components() {
+        match component {
+            Component::CurDir => {}
+            Component::ParentDir => {
+                if !out.pop() {
+                    out.push("..");
+                }
+            }
+            other => out.push(other.as_os_str()),
+        }
+    }
+    out
+}
+
+/// Globs matched against a path relative to the folder searched, `/` between its parts. Case is
+/// ignored on Windows, as `ignoreGlobCase` has it there.
+#[derive(Debug, Clone)]
+pub struct Globs {
+    set: GlobSet,
+    count: usize,
+}
+
+impl Globs {
+    pub fn new(patterns: &[String], ignore_case: bool) -> Self {
+        let mut builder = GlobSetBuilder::new();
+        let mut count = 0;
+        for pattern in patterns {
+            if let Ok(glob) = GlobBuilder::new(pattern)
+                .literal_separator(true)
+                .case_insensitive(ignore_case)
+                .build()
+            {
+                builder.add(glob);
+                count += 1;
+            }
+        }
+        Self {
+            set: builder.build().unwrap_or_else(|_| GlobSet::empty()),
+            count,
+        }
+    }
+
+    pub fn is_empty(&self) -> bool {
+        self.count == 0
+    }
+
+    pub fn is_match(&self, relative: &str) -> bool {
+        self.set.is_match(relative)
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p search`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(search): files to include and exclude are read as VS Code reads them
```

---

### Task 3: Text search streams each file's matches as it finds them

Commits on `wip/p24-plan`: `ebe8da4` (test(search): text search streams each file's matches as it finds them) and `0c55e27` (feat(search): text search streams each file's matches as it finds them).

**Files:**
- Create: `crates/search/src/text.rs`
- Modify: `crates/search/src/files.rs`, `crates/search/src/lib.rs`, `crates/search/src/query.rs`
- Test: `crates/search/src/text.rs`

**Interfaces:**
- Consumes: Task 1's `TextQuery` and `TextMatcher`; Task 2's `SearchPaths` and `parse_search_paths`; P23's `FileSearchOptions` and the `ignore` walker of `search::files`.
- Produces: in `crates/search/src/files.rs`: `walk_files()`; in `crates/search/src/lib.rs`: `mod text`; in `crates/search/src/text.rs`: `const DEFAULT_MAX_RESULTS`, `struct TextRange`, `TextRange::new()`, `TextRange::one_line()`, `struct RangeLocation`, `struct PreviewOptions`, `PreviewOptions::for_view()`, `struct TextSearchMatch`, `TextSearchMatch::new()`, `struct ContextLine`, `struct FileResult`, `FileResult::count()`, `struct OpenText`, `struct TextSearch`, `TextSearch::new()`, `struct SearchSummary`, `search_text()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index c22d41c..a353630 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -5,7 +5,12 @@ pub mod exclude;
 pub mod files;
 pub mod paths;
 pub mod query;
+pub mod text;
 
-pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS};
+pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS, walk_files};
 pub use paths::{Globs, SearchPath, SearchPaths, parse_search_paths};
 pub use query::{QueryError, TextMatcher, TextQuery};
+pub use text::{
+    ContextLine, DEFAULT_MAX_RESULTS, FileResult, OpenText, PreviewOptions, RangeLocation,
+    SearchSummary, TextRange, TextSearch, TextSearchMatch, search_text,
+};
diff --git a/crates/search/src/text.rs b/crates/search/src/text.rs
new file mode 100644
index 0000000..adbb687
--- /dev/null
+++ b/crates/search/src/text.rs
@@ -0,0 +1,354 @@
+//! Text search: the files of the folder (or the search paths) walked on every core and each
+//! searched with ripgrep's searcher, the files that match streamed back as they are found. Follows
+//! VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation): `searchService.ts`
+//! (`textSearchSplitSyncAsync`: the open editors' text is searched first and stands in for what
+//! is on disk), `ripgrepTextSearchEngine.ts` (what is searched and how a match becomes a result,
+//! `--max-count`, binary files skipped) and `search.ts` (`TextSearchMatch`: the preview of a match
+//! on one long line, `DEFAULT_MAX_SEARCH_RESULTS`). Lines are counted from 0 and columns in
+//! characters, as the editor counts them.
+
+#[cfg(test)]
+mod tests {
+    use std::fs;
+
+    use settings::Settings;
+
+    use super::*;
+    use crate::paths::parse_search_paths;
+
+    // From `search.test.ts`, "TextSearchResult".
+
+    fn one_line(text: &str, result: &TextSearchMatch) {
+        assert_eq!(result.ranges.len(), 1);
+        let preview = result.ranges[0].preview;
+        // `substring`, which stops at the end.
+        let chars: Vec<char> = result.preview_text.chars().collect();
+        let end = preview.end_column.min(chars.len());
+        let found: String = chars[preview.start_column.min(end)..end].iter().collect();
+        assert_eq!(found, text);
+    }
+
+    const OPTIONS_1: PreviewOptions = PreviewOptions {
+        match_lines: 1,
+        chars_per_line: 100,
+    };
+
+    #[test]
+    fn empty_without_and_with_preview_options() {
+        let range = TextRange::one_line(5, 0, 0);
+        for options in [None, Some(OPTIONS_1)] {
+            let result = TextSearchMatch::new("", &[range], options);
+            assert_eq!(result.ranges[0].source, range);
+            one_line("", &result);
+        }
+    }
+
+    #[test]
+    fn short_without_and_with_preview_options() {
+        let range = TextRange::one_line(5, 4, 7);
+        for options in [None, Some(OPTIONS_1)] {
+            let result = TextSearchMatch::new("foo bar", &[range], options);
+            assert_eq!(result.ranges[0].source, range);
+            one_line("bar", &result);
+        }
+    }
+
+    #[test]
+    fn leading_trailing_and_middle() {
+        let range = TextRange::one_line(5, 25, 28);
+        let result = TextSearchMatch::new("long text very long text foo", &[range], Some(OPTIONS_1));
+        one_line("foo", &result);
+        let long = "long text very long text long text very long text long text very long text long text very long text long text very long text";
+        let result = TextSearchMatch::new(
+            &format!("foo {long}"),
+            &[TextRange::one_line(5, 0, 3)],
+            Some(OPTIONS_1),
+        );
+        one_line("foo", &result);
+        let result = TextSearchMatch::new(
+            "long text very long text long foo text very long text long text very long text long text very long text long text very long text",
+            &[TextRange::one_line(5, 30, 33)],
+            Some(OPTIONS_1),
+        );
+        one_line("foo", &result);
+    }
+
+    #[test]
+    fn truncating_match() {
+        let options = PreviewOptions {
+            match_lines: 1,
+            chars_per_line: 1,
+        };
+        let result = TextSearchMatch::new("foo bar", &[TextRange::one_line(0, 4, 7)], Some(options));
+        one_line("b", &result);
+    }
+
+    #[test]
+    fn one_line_of_multiline_match() {
+        let options = PreviewOptions {
+            match_lines: 1,
+            chars_per_line: 10_000,
+        };
+        let range = TextRange::new(5, 4, 6, 3);
+        let result = TextSearchMatch::new("foo bar\nfoo bar", &[range], Some(options));
+        assert_eq!(result.ranges[0].source, range);
+        assert_eq!(result.preview_text, "foo bar\nfoo bar");
+        assert_eq!(result.ranges[0].preview, TextRange::new(0, 4, 1, 3));
+    }
+
+    #[test]
+    fn compacts_multiple_ranges_on_long_lines() {
+        let options = PreviewOptions {
+            match_lines: 1,
+            chars_per_line: 10,
+        };
+        let ranges = [
+            TextRange::one_line(5, 4, 7),
+            TextRange::one_line(5, 133, 136),
+            TextRange::one_line(5, 141, 144),
+        ];
+        let digits = "1234567890".repeat(12);
+        let result = TextSearchMatch::new(
+            &format!("foo bar {digits} foo bar baz bar"),
+            &ranges,
+            Some(options),
+        );
+        let previews: Vec<TextRange> = result.ranges.iter().map(|r| r.preview).collect();
+        assert_eq!(
+            previews,
+            [
+                TextRange::one_line(0, 4, 7),
+                TextRange::one_line(0, 42, 45),
+                TextRange::one_line(0, 50, 53)
+            ]
+        );
+        assert_eq!(
+            result.preview_text,
+            "foo bar 123456⟪ 117 characters skipped ⟫o bar baz bar"
+        );
+    }
+
+    #[test]
+    fn trims_line_endings() {
+        let range = TextRange::one_line(5, 3, 5);
+        let options = Some(PreviewOptions {
+            match_lines: 1,
+            chars_per_line: 10_000,
+        });
+        assert_eq!(TextSearchMatch::new("foo bar\n", &[range], options).preview_text, "foo bar");
+        assert_eq!(TextSearchMatch::new("foo bar\r\n", &[range], options).preview_text, "foo bar");
+    }
+
+    // The search itself.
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
+    fn search_in(dir: &Path, pattern: &str) -> TextSearch {
+        let query = TextQuery::new(pattern, false, false, false, false);
+        TextSearch::new(
+            query,
+            Some(dir.to_owned()),
+            FileSearchOptions::new(&Settings::default()),
+        )
+    }
+
+    /// Runs a search: the results by path relative to the folder, and the summary.
+    fn run(search: &TextSearch, open: &[OpenText]) -> (Vec<(String, FileResult)>, SearchSummary) {
+        let found = Mutex::new(Vec::new());
+        let cancel = AtomicBool::new(false);
+        let summary = search_text(search, open, &cancel, &|result| {
+            found.lock().unwrap().push(result);
+        })
+        .unwrap();
+        let folder = search.folder.clone().unwrap_or_default();
+        let mut found: Vec<(String, FileResult)> = found
+            .into_inner()
+            .unwrap()
+            .into_iter()
+            .map(|result| {
+                let name = result
+                    .path
+                    .strip_prefix(&folder)
+                    .unwrap_or(&result.path)
+                    .to_string_lossy()
+                    .replace('\\', "/");
+                (name, result)
+            })
+            .collect();
+        found.sort_by(|a, b| a.0.cmp(&b.0));
+        (found, summary)
+    }
+
+    fn names(found: &[(String, FileResult)]) -> Vec<&str> {
+        found.iter().map(|(name, _)| name.as_str()).collect()
+    }
+
+    #[test]
+    fn each_line_that_matches_is_a_match_with_its_ranges() {
+        let dir = folder(&[("a.txt", "one foo two foo\nnone\r\nFOO end\r\n"), ("b.txt", "nothing")]);
+        let (found, summary) = run(&search_in(dir.path(), "foo"), &[]);
+        assert_eq!(names(&found), ["a.txt"]);
+        let matches = &found[0].1.matches;
+        assert_eq!(matches.len(), 2);
+        assert_eq!(matches[0].preview_text, "one foo two foo");
+        let sources: Vec<TextRange> = matches[0].ranges.iter().map(|r| r.source).collect();
+        assert_eq!(sources, [TextRange::one_line(0, 4, 7), TextRange::one_line(0, 12, 15)]);
+        assert_eq!(matches[1].preview_text, "FOO end");
+        assert_eq!(matches[1].ranges[0].source, TextRange::one_line(2, 0, 3));
+        assert_eq!(summary.matches, 3);
+        assert_eq!(summary.files, 1);
+        assert!(!summary.limit_hit);
+    }
+
+    #[test]
+    fn columns_count_characters() {
+        let dir = folder(&[("a.txt", "héllo wörld foo")]);
+        let (found, _) = run(&search_in(dir.path(), "foo"), &[]);
+        assert_eq!(found[0].1.matches[0].ranges[0].source, TextRange::one_line(0, 12, 15));
+    }
+
+    #[test]
+    fn a_match_can_span_lines() {
+        let dir = folder(&[("a.txt", "x\r\nend\r\nstart y\r\n")]);
+        let mut search = search_in(dir.path(), "end\\nstart");
+        search.query = TextQuery::new("end\\nstart", true, false, false, false);
+        let (found, _) = run(&search, &[]);
+        let matched = &found[0].1.matches[0];
+        assert_eq!(matched.ranges[0].source, TextRange::new(1, 0, 2, 5));
+        assert_eq!(matched.preview_text, "end\r\nstart y");
+    }
+
+    #[test]
+    fn ignored_and_excluded_files_are_left_out_unless_asked() {
+        let dir = folder(&[
+            (".gitignore", "built/\n"),
+            ("built/a.txt", "foo"),
+            ("node_modules/m/a.txt", "foo"),
+            ("src/a.txt", "foo"),
+            (".hidden/a.txt", "foo"),
+        ]);
+        let search = search_in(dir.path(), "foo");
+        assert_eq!(names(&run(&search, &[]).0), [".hidden/a.txt", "src/a.txt"]);
+        let mut all = search.clone();
+        all.use_excludes_and_ignore_files = false;
+        assert_eq!(
+            names(&run(&all, &[]).0),
+            [".hidden/a.txt", "built/a.txt", "node_modules/m/a.txt", "src/a.txt"]
+        );
+    }
+
+    #[test]
+    fn files_to_include_and_exclude_narrow_the_search() {
+        let dir = folder(&[
+            ("src/a.rs", "foo"),
+            ("src/b.ts", "foo"),
+            ("src/deep/c.rs", "foo"),
+            ("docs/d.rs", "foo"),
+        ]);
+        let mut search = search_in(dir.path(), "foo");
+        search.includes = parse_search_paths("*.rs", Some(dir.path()), None);
+        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs", "src/deep/c.rs"]);
+        search.excludes = parse_search_paths("deep", Some(dir.path()), None);
+        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs"]);
+        search.includes = parse_search_paths("./src", Some(dir.path()), None);
+        search.excludes = parse_search_paths("./src/deep", Some(dir.path()), None);
+        assert_eq!(names(&run(&search, &[]).0), ["src/a.rs", "src/b.ts"]);
+    }
+
+    #[test]
+    fn binary_files_are_skipped() {
+        let dir = folder(&[("a.bin", "foo\0bar"), ("b.txt", "foo")]);
+        assert_eq!(names(&run(&search_in(dir.path(), "foo"), &[]).0), ["b.txt"]);
+    }
+
+    #[test]
+    fn an_open_editors_text_stands_in_for_its_file() {
+        let dir = folder(&[("a.txt", "foo"), ("b.txt", "bar")]);
+        let open = [
+            OpenText {
+                path: dir.path().join("a.txt"),
+                text: "changed".into(),
+            },
+            OpenText {
+                path: dir.path().join("b.txt"),
+                text: "now foo".into(),
+            },
+            OpenText {
+                path: PathBuf::from("Untitled-1"),
+                text: "foo untitled".into(),
+            },
+        ];
+        let (found, _) = run(&search_in(dir.path(), "foo"), &open);
+        assert_eq!(names(&found), ["Untitled-1", "b.txt"]);
+        assert_eq!(found[1].1.matches[0].preview_text, "now foo");
+
+        let mut only_open = search_in(dir.path(), "foo");
+        only_open.only_open_editors = true;
+        let open = [OpenText {
+            path: dir.path().join("b.txt"),
+            text: "foo".into(),
+        }];
+        assert_eq!(names(&run(&only_open, &open).0), ["b.txt"]);
+    }
+
+    #[test]
+    fn the_search_stops_at_max_results() {
+        let dir = folder(&[("a.txt", "foo foo\nfoo\n"), ("b.txt", "foo foo foo")]);
+        let mut search = search_in(dir.path(), "foo");
+        search.max_results = Some(4);
+        let (found, summary) = run(&search, &[]);
+        let total: usize = found.iter().map(|(_, result)| result.count()).sum();
+        assert_eq!(total, 4);
+        assert!(summary.limit_hit);
+        assert_eq!(summary.matches, 4);
+        search.max_results = Some(6);
+        let (_, summary) = run(&search, &[]);
+        assert!(!summary.limit_hit);
+    }
+
+    #[test]
+    fn a_cancelled_search_reports_nothing_more() {
+        let dir = folder(&[("a.txt", "foo")]);
+        let search = search_in(dir.path(), "foo");
+        let cancel = AtomicBool::new(true);
+        let found = AtomicUsize::new(0);
+        let summary = search_text(&search, &[], &cancel, &|_| {
+            found.fetch_add(1, Ordering::Relaxed);
+        })
+        .unwrap();
+        assert!(summary.cancelled);
+        assert_eq!(found.load(Ordering::Relaxed), 0);
+    }
+
+    #[test]
+    fn context_lines_come_with_the_matches() {
+        let dir = folder(&[("a.txt", "one\ntwo\nfoo\nfour\nfive\n")]);
+        let mut search = search_in(dir.path(), "foo");
+        search.context_lines = 1;
+        let (found, _) = run(&search, &[]);
+        let context: Vec<(usize, &str)> = found[0]
+            .1
+            .context
+            .iter()
+            .map(|line| (line.line, line.text.as_str()))
+            .collect();
+        assert_eq!(context, [(1, "two"), (3, "four")]);
+    }
+
+    #[test]
+    fn a_broken_regex_is_an_error() {
+        let dir = folder(&[]);
+        let mut search = search_in(dir.path(), "a(");
+        search.query = TextQuery::new("a(", true, false, false, false);
+        let cancel = AtomicBool::new(false);
+        assert!(search_text(&search, &[], &cancel, &|_| {}).is_err());
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p search`.
Expect: does not compile: 69 errors, such as "cannot find function `search_text`", "cannot find type `TextSearch`", "cannot find struct `OpenText`" and "unresolved import `files::walk_files`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/search/src/files.rs b/crates/search/src/files.rs
index f7edc88..9051cf3 100644
--- a/crates/search/src/files.rs
+++ b/crates/search/src/files.rs
@@ -36,6 +36,8 @@ pub struct FileSearchOptions {
     pub follow_symlinks: bool,
     /// Glob patterns ignore case: on Windows.
     pub ignore_case: bool,
+    /// `search.ripgrep.maxThreads`: how many threads walk and search; `None` for one a core.
+    pub threads: Option<usize>,
 }
 
 impl FileSearchOptions {
@@ -48,6 +50,7 @@ impl FileSearchOptions {
             use_parent_ignore_files: search.use_parent_ignore_files,
             follow_symlinks: search.follow_symlinks,
             ignore_case: cfg!(windows),
+            threads: None,
         }
     }
 }
@@ -285,15 +288,33 @@ fn normalized(path: &Path) -> PathBuf {
     path.components().collect()
 }
 
-/// The files below `root` that are in or below one of `within`, as `FileIndex` keeps them. The
-/// walk starts at `root`, so that the ignore files of the folders on the way are read, and goes
-/// only toward and into `within`.
+/// The files below `root` that are in or below one of `within`, as `FileIndex` keeps them.
 fn walk(
     root: &Path,
     within: &[PathBuf],
     options: &FileSearchOptions,
     cancel: &AtomicBool,
 ) -> Vec<String> {
+    let found: Mutex<Vec<String>> = Mutex::new(Vec::new());
+    walk_files(root, within, options, cancel, &|path| {
+        if let Ok(mut found) = found.lock() {
+            found.push(path.to_string_lossy().into_owned());
+        }
+    });
+    found.into_inner().unwrap_or_default()
+}
+
+/// Calls `on_file`, on the walk's threads, with each file below `root` that is in or below one of
+/// `within` and that the options do not leave out. The walk starts at `root`, so that the ignore
+/// files of the folders on the way are read, and goes only toward and into `within`. It stops once
+/// `cancel` is set.
+pub fn walk_files(
+    root: &Path,
+    within: &[PathBuf],
+    options: &FileSearchOptions,
+    cancel: &AtomicBool,
+    on_file: &(dyn Fn(&Path) + Sync),
+) {
     let excludes = Excludes::new(&options.excludes, options.ignore_case);
     let mut builder = WalkBuilder::new(root);
     builder
@@ -314,7 +335,6 @@ fn walk(
     // Folders that are excluded but entered for an exception below them: what is in them is
     // excluded too, unless an exception names it.
     let excluded_folders: Mutex<HashSet<PathBuf>> = Mutex::new(HashSet::new());
-    let found: Mutex<Vec<String>> = Mutex::new(Vec::new());
     builder.filter_entry(move |entry| {
         let path = entry.path();
         if path == root_owned {
@@ -363,8 +383,10 @@ fn walk(
             !verdict.excluded
         }
     });
+    if let Some(threads) = options.threads {
+        builder.threads(threads);
+    }
     builder.build_parallel().run(|| {
-        let found = &found;
         let within = &within;
         Box::new(move |entry| {
             if cancel.load(AtomicOrdering::Relaxed) {
@@ -375,15 +397,11 @@ fn walk(
             };
             let is_file = entry.file_type().is_some_and(|kind| !kind.is_dir());
             if is_file && within.iter().any(|target| entry.path().starts_with(target)) {
-                let path = entry.path().to_string_lossy().into_owned();
-                if let Ok(mut found) = found.lock() {
-                    found.push(path);
-                }
+                on_file(entry.path());
             }
             WalkState::Continue
         })
     });
-    found.into_inner().unwrap_or_default()
 }
 
 #[cfg(test)]
diff --git a/crates/search/src/query.rs b/crates/search/src/query.rs
index 0e37d31..73148d4 100644
--- a/crates/search/src/query.rs
+++ b/crates/search/src/query.rs
@@ -145,10 +145,13 @@ impl TextMatcher {
         let mut rust = grep_regex::RegexMatcherBuilder::new();
         rust.case_insensitive(!query.is_case_sensitive)
             .multi_line(true)
-            .crlf(true)
             .fixed_strings(fixed_strings);
-        if !query.is_multiline {
-            rust.line_terminator(Some(b'\n'));
+        // `crlf` sets the line terminator to `\r\n`, which the searcher is given too; a search
+        // over several lines has none.
+        if query.is_multiline {
+            rust.crlf(true).line_terminator(None);
+        } else {
+            rust.crlf(true);
         }
         let rust_error = match rust.build(&pattern) {
             Ok(matcher) => return Ok(Self::Rust(matcher)),
diff --git a/crates/search/src/text.rs b/crates/search/src/text.rs
index adbb687..c6a3815 100644
--- a/crates/search/src/text.rs
+++ b/crates/search/src/text.rs
@@ -7,6 +7,642 @@
 //! on one long line, `DEFAULT_MAX_SEARCH_RESULTS`). Lines are counted from 0 and columns in
 //! characters, as the editor counts them.
 
+use std::collections::HashSet;
+use std::path::{Path, PathBuf};
+use std::sync::Mutex;
+use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
+
+use grep_matcher::{LineTerminator, Matcher};
+use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
+use settings::GlobMap;
+
+use crate::files::{FileSearchOptions, walk_files};
+use crate::paths::{Globs, SearchPaths};
+use crate::query::{QueryError, TextMatcher, TextQuery};
+
+/// `DEFAULT_MAX_SEARCH_RESULTS`, `search.maxResults`'s default.
+pub const DEFAULT_MAX_RESULTS: usize = 20_000;
+
+const ELIDED_PREFIX: &str = "⟪ ";
+const ELIDED_SUFFIX: &str = " characters skipped ⟫";
+/// `SEARCH_ELIDED_MIN_LEN`.
+const ELIDED_MIN_LEN: usize = (2 + 21 + 5) * 2;
+
+/// Where a match is: lines from 0, columns in characters.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub struct TextRange {
+    pub start_line: usize,
+    pub start_column: usize,
+    pub end_line: usize,
+    pub end_column: usize,
+}
+
+impl TextRange {
+    pub fn new(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Self {
+        Self {
+            start_line,
+            start_column,
+            end_line,
+            end_column,
+        }
+    }
+
+    /// `OneLineRange`.
+    pub fn one_line(line: usize, start_column: usize, end_column: usize) -> Self {
+        Self::new(line, start_column, line, end_column)
+    }
+}
+
+/// A match in the file, and where it is in the preview text.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct RangeLocation {
+    pub source: TextRange,
+    pub preview: TextRange,
+}
+
+/// `ITextSearchPreviewOptions`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct PreviewOptions {
+    pub match_lines: usize,
+    pub chars_per_line: usize,
+}
+
+impl PreviewOptions {
+    /// What the search view asks for: one line, 10,000 characters for a regular expression (so
+    /// that `$1` in a replacement can be worked out), 1,000 for text.
+    pub fn for_view(is_regex: bool) -> Self {
+        Self {
+            match_lines: 1,
+            chars_per_line: if is_regex { 10_000 } else { 1_000 },
+        }
+    }
+}
+
+/// `TextSearchMatch`: one line (or the lines of a match over several), with its matches.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct TextSearchMatch {
+    pub preview_text: String,
+    pub ranges: Vec<RangeLocation>,
+}
+
+impl TextSearchMatch {
+    /// `new TextSearchMatch(text, ranges, previewOptions)`. With one line of preview asked for and
+    /// all ranges on one line, the line is cut to the matches, with what is skipped between them
+    /// said in the text.
+    pub fn new(text: &str, ranges: &[TextRange], preview: Option<PreviewOptions>) -> Self {
+        let single_line = ranges.iter().all(|range| {
+            range.start_line == ranges[0].start_line && range.end_line == range.start_line
+        });
+        match preview {
+            Some(options) if options.match_lines == 1 && single_line && !ranges.is_empty() => {
+                let text: Vec<char> = n_lines(text, 1).chars().collect();
+                let slice = |from: usize, to: usize| -> String {
+                    text[from.min(text.len())..to.min(text.len())]
+                        .iter()
+                        .collect()
+                };
+                let mut result = String::new();
+                let (mut shift, mut last_end) = (0isize, 0usize);
+                let leading = options.chars_per_line / 5;
+                let mut locations = Vec::with_capacity(ranges.len());
+                for range in ranges {
+                    let preview_start = range.start_column.saturating_sub(leading);
+                    let preview_end = range.start_column + options.chars_per_line;
+                    if preview_start > last_end + leading + ELIDED_MIN_LEN {
+                        let elision =
+                            format!("{ELIDED_PREFIX}{}{ELIDED_SUFFIX}", preview_start - last_end);
+                        result.push_str(&elision);
+                        result.push_str(&slice(preview_start, preview_end));
+                        shift +=
+                            preview_start as isize - (last_end + elision.chars().count()) as isize;
+                    } else {
+                        result.push_str(&slice(last_end, preview_end));
+                    }
+                    last_end = preview_end;
+                    let column = |column: usize| (column as isize - shift).max(0) as usize;
+                    locations.push(RangeLocation {
+                        source: *range,
+                        preview: TextRange::one_line(
+                            0,
+                            column(range.start_column),
+                            column(range.end_column),
+                        ),
+                    });
+                }
+                Self {
+                    preview_text: result,
+                    ranges: locations,
+                }
+            }
+            _ => {
+                let first = ranges.first().map_or(0, |range| range.start_line);
+                Self {
+                    preview_text: text.to_owned(),
+                    ranges: ranges
+                        .iter()
+                        .map(|range| RangeLocation {
+                            source: *range,
+                            preview: TextRange::new(
+                                range.start_line - first,
+                                range.start_column,
+                                range.end_line - first,
+                                range.end_column,
+                            ),
+                        })
+                        .collect(),
+                }
+            }
+        }
+    }
+}
+
+/// `getNLines`: the first `n` lines, without their line break.
+fn n_lines(text: &str, n: usize) -> &str {
+    if n == 0 {
+        return "";
+    }
+    let mut end = None;
+    let mut left = n;
+    for (at, _) in text.match_indices('\n') {
+        left -= 1;
+        if left == 0 {
+            end = Some(at);
+            break;
+        }
+    }
+    match end {
+        None => text,
+        Some(at) => text[..at].strip_suffix('\r').unwrap_or(&text[..at]),
+    }
+}
+
+/// A line shown around the matches: `ITextSearchContext`.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct ContextLine {
+    pub line: usize,
+    pub text: String,
+}
+
+/// The matches in one file.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FileResult {
+    pub path: PathBuf,
+    pub matches: Vec<TextSearchMatch>,
+    pub context: Vec<ContextLine>,
+}
+
+impl FileResult {
+    /// How many matches: each range counts.
+    pub fn count(&self) -> usize {
+        self.matches.iter().map(|m| m.ranges.len()).sum()
+    }
+}
+
+/// An editor's text, searched in place of its file on disk. Untitled text has a path of its own
+/// that is no file.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct OpenText {
+    pub path: PathBuf,
+    pub text: String,
+}
+
+/// What to search for and where.
+#[derive(Debug, Clone)]
+pub struct TextSearch {
+    pub query: TextQuery,
+    /// The folder open in the window, `None` for none: then only the open editors are searched.
+    pub folder: Option<PathBuf>,
+    /// "files to include".
+    pub includes: SearchPaths,
+    /// "files to exclude".
+    pub excludes: SearchPaths,
+    /// The search view's "Use Exclude Settings and Ignore Files".
+    pub use_excludes_and_ignore_files: bool,
+    /// "Search Only in Open Editors".
+    pub only_open_editors: bool,
+    /// `files.exclude`, `search.exclude` and the ignore-file settings.
+    pub files: FileSearchOptions,
+    /// `search.maxResults`; `None` for no limit.
+    pub max_results: Option<usize>,
+    pub preview: PreviewOptions,
+    /// Lines shown before and after each match: the search editor's context lines.
+    pub context_lines: usize,
+}
+
+impl TextSearch {
+    /// A search of `folder` with the view's defaults.
+    pub fn new(query: TextQuery, folder: Option<PathBuf>, files: FileSearchOptions) -> Self {
+        let preview = PreviewOptions::for_view(query.is_regex);
+        Self {
+            query,
+            folder,
+            includes: SearchPaths::default(),
+            excludes: SearchPaths::default(),
+            use_excludes_and_ignore_files: true,
+            only_open_editors: false,
+            files,
+            max_results: Some(DEFAULT_MAX_RESULTS),
+            preview,
+            context_lines: 0,
+        }
+    }
+}
+
+/// How a search ended.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub struct SearchSummary {
+    /// `search.maxResults` was reached: there may be more.
+    pub limit_hit: bool,
+    /// It was cancelled.
+    pub cancelled: bool,
+    pub files: usize,
+    pub matches: usize,
+}
+
+/// Which files the includes and excludes let through, relative to the folder searched.
+struct Filter {
+    folder: Option<PathBuf>,
+    /// The folders to search, with the globs below each that a file must match.
+    roots: Vec<(PathBuf, Globs)>,
+    include_anywhere: Globs,
+    exclude_anywhere: Globs,
+    /// Folders excluded whole, and folders with globs excluded below them.
+    exclude_roots: Vec<(PathBuf, Globs)>,
+    ignore_case: bool,
+}
+
+impl Filter {
+    fn new(search: &TextSearch) -> Self {
+        let ignore_case = search.files.ignore_case;
+        let roots = if search.includes.search_paths.is_empty() {
+            search
+                .folder
+                .iter()
+                .map(|folder| (folder.clone(), Globs::new(&[], ignore_case)))
+                .collect()
+        } else {
+            search
+                .includes
+                .search_paths
+                .iter()
+                .map(|path| (path.path.clone(), Globs::new(&path.patterns, ignore_case)))
+                .collect()
+        };
+        Self {
+            folder: search.folder.clone(),
+            roots,
+            include_anywhere: Globs::new(&search.includes.patterns, ignore_case),
+            exclude_anywhere: Globs::new(&search.excludes.patterns, ignore_case),
+            exclude_roots: search
+                .excludes
+                .search_paths
+                .iter()
+                .map(|path| (path.path.clone(), Globs::new(&path.patterns, ignore_case)))
+                .collect(),
+            ignore_case,
+        }
+    }
+
+    /// The path below `base`, `/` between its parts.
+    fn relative(&self, base: &Path, path: &Path) -> Option<String> {
+        if self.ignore_case {
+            let base = base.to_string_lossy().to_lowercase().replace('\\', "/");
+            let full = path.to_string_lossy().replace('\\', "/");
+            let lower = full.to_lowercase();
+            let rest = lower.strip_prefix(base.trim_end_matches('/'))?;
+            if !(rest.is_empty() || rest.starts_with('/')) {
+                return None;
+            }
+            let at = full.len() - rest.len();
+            Some(full[at..].trim_start_matches('/').to_owned())
+        } else {
+            let rest = path.strip_prefix(base).ok()?;
+            Some(rest.to_string_lossy().replace('\\', "/"))
+        }
+    }
+
+    fn allows(&self, path: &Path) -> bool {
+        let included = self.roots.iter().any(|(root, globs)| {
+            let Some(relative) = self.relative(root, path) else {
+                return false;
+            };
+            if globs.is_empty() && self.include_anywhere.is_empty() {
+                return true;
+            }
+            globs.is_match(&relative) || self.include_anywhere.is_match(&relative)
+        });
+        // Untitled text and files outside the folder are taken when no search path is named.
+        let included = included
+            || (self
+                .roots
+                .iter()
+                .all(|(root, _)| Some(root) == self.folder.as_ref())
+                && self
+                    .folder
+                    .as_ref()
+                    .is_none_or(|folder| self.relative(folder, path).is_none())
+                && (self.include_anywhere.is_empty()
+                    || self
+                        .include_anywhere
+                        .is_match(&path.to_string_lossy().replace('\\', "/"))));
+        if !included {
+            return false;
+        }
+        let base = self.folder.as_deref();
+        let relative = base
+            .and_then(|folder| self.relative(folder, path))
+            .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"));
+        if self.exclude_anywhere.is_match(&relative) {
+            return false;
+        }
+        !self.exclude_roots.iter().any(|(root, globs)| {
+            self.relative(root, path)
+                .is_some_and(|below| globs.is_empty() || globs.is_match(&below))
+        })
+    }
+}
+
+/// Searches, calling `on_file` for each file that matches as soon as it is searched, from the
+/// threads that search. The open editors' text is searched first, and their files on disk are
+/// not. Returns once all files are searched, `search.maxResults` matches were found or `cancel`
+/// is set.
+pub fn search_text(
+    search: &TextSearch,
+    open: &[OpenText],
+    cancel: &AtomicBool,
+    on_file: &(dyn Fn(FileResult) + Sync),
+) -> Result<SearchSummary, QueryError> {
+    let matcher = TextMatcher::new(&search.query)?;
+    let filter = Filter::new(search);
+    let state = State {
+        search,
+        matcher: &matcher,
+        cancel,
+        on_file,
+        stop: AtomicBool::new(false),
+        limit_hit: AtomicBool::new(false),
+        matches: AtomicUsize::new(0),
+        files: AtomicUsize::new(0),
+        searchers: Mutex::new(Vec::new()),
+    };
+    let key = |path: &Path| {
+        let text = path.to_string_lossy().replace('\\', "/");
+        if search.files.ignore_case {
+            text.to_lowercase()
+        } else {
+            text
+        }
+    };
+    let mut skip = HashSet::new();
+    for text in open {
+        skip.insert(key(&text.path));
+        if !state.running() || !filter.allows(&text.path) {
+            continue;
+        }
+        state.search_bytes(&text.path, text.text.as_bytes());
+    }
+    if !search.only_open_editors && search.folder.is_some() {
+        let mut options = search.files.clone();
+        if !search.use_excludes_and_ignore_files {
+            options.excludes = GlobMap::default();
+            options.use_ignore_files = false;
+            options.use_global_ignore_files = false;
+            options.use_parent_ignore_files = false;
+        }
+        for (root, _) in &filter.roots {
+            if !state.running() {
+                break;
+            }
+            // The walk starts at the folder when the root is in it, so that its ignore files count.
+            let start = search
+                .folder
+                .as_ref()
+                .filter(|folder| root.starts_with(folder))
+                .unwrap_or(root);
+            walk_files(
+                start,
+                std::slice::from_ref(root),
+                &options,
+                &state.stop,
+                &|path| {
+                    if !state.running() {
+                        state.stop.store(true, Ordering::Relaxed);
+                        return;
+                    }
+                    if skip.contains(&key(path)) || !filter.allows(path) {
+                        return;
+                    }
+                    state.search_file(path);
+                },
+            );
+        }
+    }
+    Ok(SearchSummary {
+        limit_hit: state.limit_hit.load(Ordering::Relaxed),
+        cancelled: cancel.load(Ordering::Relaxed),
+        files: state.files.load(Ordering::Relaxed),
+        matches: state.matches.load(Ordering::Relaxed),
+    })
+}
+
+/// What the threads share while searching.
+struct State<'a> {
+    search: &'a TextSearch,
+    matcher: &'a TextMatcher,
+    cancel: &'a AtomicBool,
+    on_file: &'a (dyn Fn(FileResult) + Sync),
+    /// Set once the limit is reached or the search is cancelled: the walk stops.
+    stop: AtomicBool,
+    limit_hit: AtomicBool,
+    matches: AtomicUsize,
+    files: AtomicUsize,
+    /// Searchers to reuse: each keeps its buffers.
+    searchers: Mutex<Vec<Searcher>>,
+}
+
+impl State<'_> {
+    fn running(&self) -> bool {
+        !self.cancel.load(Ordering::Relaxed) && !self.stop.load(Ordering::Relaxed)
+    }
+
+    fn searcher(&self) -> Searcher {
+        if let Some(searcher) = self.searchers.lock().ok().and_then(|mut found| found.pop()) {
+            return searcher;
+        }
+        let context = self.search.context_lines;
+        SearcherBuilder::new()
+            .line_number(true)
+            .multi_line(self.search.query.is_multiline)
+            .line_terminator(LineTerminator::crlf())
+            .binary_detection(BinaryDetection::quit(0))
+            .before_context(context)
+            .after_context(context)
+            .build()
+    }
+
+    fn give_back(&self, searcher: Searcher) {
+        if let Ok(mut found) = self.searchers.lock() {
+            found.push(searcher);
+        }
+    }
+
+    fn search_file(&self, path: &Path) {
+        let mut searcher = self.searcher();
+        let mut sink = Collect::new(self);
+        // A file that cannot be read is left out, as ripgrep leaves it out.
+        let _ = searcher.search_path(self.matcher, path, &mut sink);
+        self.give_back(searcher);
+        self.report(path, sink);
+    }
+
+    fn search_bytes(&self, path: &Path, bytes: &[u8]) {
+        let mut searcher = self.searcher();
+        let mut sink = Collect::new(self);
+        let _ = searcher.search_slice(self.matcher, bytes, &mut sink);
+        self.give_back(searcher);
+        self.report(path, sink);
+    }
+
+    /// Sends what a file had, cut to what is left of the limit.
+    fn report(&self, path: &Path, sink: Collect) {
+        if sink.binary || sink.matches.is_empty() || !self.running() {
+            return;
+        }
+        let mut result = FileResult {
+            path: path.to_owned(),
+            matches: sink.matches,
+            context: sink.context,
+        };
+        let count = result.count();
+        if let Some(max) = self.search.max_results {
+            let before = self.matches.fetch_add(count, Ordering::SeqCst);
+            if before >= max {
+                self.limit_hit.store(true, Ordering::Relaxed);
+                self.stop.store(true, Ordering::Relaxed);
+                return;
+            }
+            if before + count >= max {
+                let mut left = max - before;
+                result.matches.retain_mut(|found| {
+                    if left == 0 {
+                        return false;
+                    }
+                    found.ranges.truncate(left);
+                    left -= found.ranges.len();
+                    true
+                });
+                self.limit_hit
+                    .store(before + count > max, Ordering::Relaxed);
+                if before + count > max {
+                    self.matches.store(max, Ordering::SeqCst);
+                }
+                self.stop.store(true, Ordering::Relaxed);
+            }
+        } else {
+            self.matches.fetch_add(count, Ordering::SeqCst);
+        }
+        self.files.fetch_add(1, Ordering::Relaxed);
+        (self.on_file)(result);
+    }
+}
+
+/// Collects one file's matches and context lines.
+struct Collect<'a> {
+    state: &'a State<'a>,
+    matches: Vec<TextSearchMatch>,
+    context: Vec<ContextLine>,
+    binary: bool,
+}
+
+impl<'a> Collect<'a> {
+    fn new(state: &'a State<'a>) -> Self {
+        Self {
+            state,
+            matches: Vec::new(),
+            context: Vec::new(),
+            binary: false,
+        }
+    }
+}
+
+/// The text of matched or context lines, without the last line break.
+fn lines_text(bytes: &[u8]) -> String {
+    let text = String::from_utf8_lossy(bytes);
+    let text = text.strip_suffix('\n').unwrap_or(&text);
+    text.strip_suffix('\r').unwrap_or(text).to_owned()
+}
+
+impl Sink for Collect<'_> {
+    type Error = std::io::Error;
+
+    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, Self::Error> {
+        if !self.state.running() {
+            return Ok(false);
+        }
+        let bytes = found.bytes();
+        let first_line = found.line_number().unwrap_or(1).saturating_sub(1) as usize;
+        let mut ranges = Vec::new();
+        // Where each match is, as ripgrep's `--json` gives its submatches.
+        // An empty match after the last line's break is not one: ripgrep's printer drops it.
+        let text_end = bytes.len()
+            - usize::from(bytes.ends_with(b"\n"))
+            - usize::from(bytes.ends_with(b"\r\n"));
+        let _ = self.state.matcher.find_iter(bytes, |m| {
+            if m.is_empty() && m.start() > text_end {
+                return true;
+            }
+            let (line, column) = position(bytes, m.start());
+            let (end_line, end_column) = position(bytes, m.end());
+            ranges.push(TextRange::new(
+                first_line + line,
+                column,
+                first_line + end_line,
+                end_column,
+            ));
+            true
+        });
+        if ranges.is_empty() {
+            return Ok(true);
+        }
+        let text = lines_text(bytes);
+        self.matches.push(TextSearchMatch::new(
+            &text,
+            &ranges,
+            Some(self.state.search.preview),
+        ));
+        Ok(true)
+    }
+
+    fn context(&mut self, _: &Searcher, context: &SinkContext<'_>) -> Result<bool, Self::Error> {
+        let line = context.line_number().unwrap_or(1).saturating_sub(1) as usize;
+        self.context.push(ContextLine {
+            line,
+            text: lines_text(context.bytes()),
+        });
+        Ok(true)
+    }
+
+    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, Self::Error> {
+        self.binary = true;
+        Ok(false)
+    }
+}
+
+/// The line (from the first of `bytes`) and character column of a byte offset.
+fn position(bytes: &[u8], offset: usize) -> (usize, usize) {
+    let offset = offset.min(bytes.len());
+    let before = &bytes[..offset];
+    let line = before.iter().filter(|&&b| b == b'\n').count();
+    let line_start = before
+        .iter()
+        .rposition(|&b| b == b'\n')
+        .map_or(0, |at| at + 1);
+    let column = String::from_utf8_lossy(&before[line_start..])
+        .chars()
+        .count();
+    (line, column)
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
@@ -56,7 +692,8 @@ mod tests {
     #[test]
     fn leading_trailing_and_middle() {
         let range = TextRange::one_line(5, 25, 28);
-        let result = TextSearchMatch::new("long text very long text foo", &[range], Some(OPTIONS_1));
+        let result =
+            TextSearchMatch::new("long text very long text foo", &[range], Some(OPTIONS_1));
         one_line("foo", &result);
         let long = "long text very long text long text very long text long text very long text long text very long text long text very long text";
         let result = TextSearchMatch::new(
@@ -79,7 +716,8 @@ mod tests {
             match_lines: 1,
             chars_per_line: 1,
         };
-        let result = TextSearchMatch::new("foo bar", &[TextRange::one_line(0, 4, 7)], Some(options));
+        let result =
+            TextSearchMatch::new("foo bar", &[TextRange::one_line(0, 4, 7)], Some(options));
         one_line("b", &result);
     }
 
@@ -135,8 +773,14 @@ mod tests {
             match_lines: 1,
             chars_per_line: 10_000,
         });
-        assert_eq!(TextSearchMatch::new("foo bar\n", &[range], options).preview_text, "foo bar");
-        assert_eq!(TextSearchMatch::new("foo bar\r\n", &[range], options).preview_text, "foo bar");
+        assert_eq!(
+            TextSearchMatch::new("foo bar\n", &[range], options).preview_text,
+            "foo bar"
+        );
+        assert_eq!(
+            TextSearchMatch::new("foo bar\r\n", &[range], options).preview_text,
+            "foo bar"
+        );
     }
 
     // The search itself.
@@ -193,14 +837,20 @@ mod tests {
 
     #[test]
     fn each_line_that_matches_is_a_match_with_its_ranges() {
-        let dir = folder(&[("a.txt", "one foo two foo\nnone\r\nFOO end\r\n"), ("b.txt", "nothing")]);
+        let dir = folder(&[
+            ("a.txt", "one foo two foo\nnone\r\nFOO end\r\n"),
+            ("b.txt", "nothing"),
+        ]);
         let (found, summary) = run(&search_in(dir.path(), "foo"), &[]);
         assert_eq!(names(&found), ["a.txt"]);
         let matches = &found[0].1.matches;
         assert_eq!(matches.len(), 2);
         assert_eq!(matches[0].preview_text, "one foo two foo");
         let sources: Vec<TextRange> = matches[0].ranges.iter().map(|r| r.source).collect();
-        assert_eq!(sources, [TextRange::one_line(0, 4, 7), TextRange::one_line(0, 12, 15)]);
+        assert_eq!(
+            sources,
+            [TextRange::one_line(0, 4, 7), TextRange::one_line(0, 12, 15)]
+        );
         assert_eq!(matches[1].preview_text, "FOO end");
         assert_eq!(matches[1].ranges[0].source, TextRange::one_line(2, 0, 3));
         assert_eq!(summary.matches, 3);
@@ -212,7 +862,10 @@ mod tests {
     fn columns_count_characters() {
         let dir = folder(&[("a.txt", "héllo wörld foo")]);
         let (found, _) = run(&search_in(dir.path(), "foo"), &[]);
-        assert_eq!(found[0].1.matches[0].ranges[0].source, TextRange::one_line(0, 12, 15));
+        assert_eq!(
+            found[0].1.matches[0].ranges[0].source,
+            TextRange::one_line(0, 12, 15)
+        );
     }
 
     #[test]
@@ -241,7 +894,12 @@ mod tests {
         all.use_excludes_and_ignore_files = false;
         assert_eq!(
             names(&run(&all, &[]).0),
-            [".hidden/a.txt", "built/a.txt", "node_modules/m/a.txt", "src/a.txt"]
+            [
+                ".hidden/a.txt",
+                "built/a.txt",
+                "node_modules/m/a.txt",
+                "src/a.txt"
+            ]
         );
     }
 
@@ -255,7 +913,10 @@ mod tests {
         ]);
         let mut search = search_in(dir.path(), "foo");
         search.includes = parse_search_paths("*.rs", Some(dir.path()), None);
-        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs", "src/deep/c.rs"]);
+        assert_eq!(
+            names(&run(&search, &[]).0),
+            ["docs/d.rs", "src/a.rs", "src/deep/c.rs"]
+        );
         search.excludes = parse_search_paths("deep", Some(dir.path()), None);
         assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs"]);
         search.includes = parse_search_paths("./src", Some(dir.path()), None);
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p search`.
Expect: PASS. It also fixes Task 1's matcher: `crlf(true)` now comes after `line_terminator`, which it sets.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(search): text search streams each file's matches as it finds them
```

---

### Task 4: A replacement is worked out as VS Code's ReplacePattern does

Commits on `wip/p24-plan`: `a3d8099` (test(search): a replacement is worked out as VS Code's ReplacePattern does) and `49e5046` (feat(search): a replacement is worked out as VS Code's ReplacePattern does).

**Files:**
- Create: `crates/search/src/replace.rs`
- Modify: `Cargo.lock`, `crates/search/Cargo.toml`, `crates/search/src/lib.rs`, `crates/search/src/query.rs`
- Test: `crates/search/src/replace.rs`

**Interfaces:**
- Consumes: Task 1's `TextQuery`. New in `search`: `regress` 0.12 (MIT/Apache-2.0), JavaScript's regular expressions, for a replacement worked out with VS Code's own semantics.
- Produces: in `crates/search/src/lib.rs`: `mod replace`; in `crates/search/src/query.rs`: `whole_word_source()`; in `crates/search/src/replace.rs`: `struct ReplacePattern`, `ReplacePattern::new()`, `ReplacePattern::with_regex()`, `ReplacePattern::pattern()`, `ReplacePattern::has_parameters()`, `ReplacePattern::replace_string()`, `create_regexp()`, `with_case_preserved()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/search/src/lib.rs b/crates/search/src/lib.rs
index a353630..55614a3 100644
--- a/crates/search/src/lib.rs
+++ b/crates/search/src/lib.rs
@@ -5,11 +5,13 @@ pub mod exclude;
 pub mod files;
 pub mod paths;
 pub mod query;
+pub mod replace;
 pub mod text;
 
 pub use files::{FileIndex, FileMatch, FileSearchOptions, MAX_FILE_RESULTS, walk_files};
 pub use paths::{Globs, SearchPath, SearchPaths, parse_search_paths};
 pub use query::{QueryError, TextMatcher, TextQuery};
+pub use replace::ReplacePattern;
 pub use text::{
     ContextLine, DEFAULT_MAX_RESULTS, FileResult, OpenText, PreviewOptions, RangeLocation,
     SearchSummary, TextRange, TextSearch, TextSearchMatch, search_text,
diff --git a/crates/search/src/replace.rs b/crates/search/src/replace.rs
new file mode 100644
index 0000000..1e139b2
--- /dev/null
+++ b/crates/search/src/replace.rs
@@ -0,0 +1,175 @@
+//! What a match becomes when replaced across files: VS Code 1.150.0's `ReplacePattern`
+//! (`src/vs/workbench/services/search/common/replace.ts`) with `buildReplaceStringWithCasePreserved`
+//! (`src/vs/base/common/search.ts`), MIT, Copyright (c) Microsoft Corporation. As in VS Code, the
+//! replacement is worked out by running the query again as a JavaScript regular expression on
+//! the matched text (through `regress`) and substituting as `String.prototype.replace` does: `$1`,
+//! `$&`, `` $` ``, `$'`, `$$`, and `\u`, `\U`, `\l`, `\L` before a `$n`.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn regex_query(pattern: &str) -> TextQuery {
+        TextQuery {
+            pattern: pattern.into(),
+            is_regex: true,
+            ..TextQuery::default()
+        }
+    }
+
+    fn text_query(pattern: &str) -> TextQuery {
+        TextQuery {
+            pattern: pattern.into(),
+            ..TextQuery::default()
+        }
+    }
+
+    fn pattern(replace: &str, query: TextQuery) -> ReplacePattern {
+        ReplacePattern::new(replace, &query).unwrap()
+    }
+
+    // From `replace.test.ts`.
+
+    #[test]
+    fn parse_replace_string() {
+        let check = |input: &str, expected: &str, has_parameters: bool| {
+            let actual = pattern(input, regex_query("somepattern"));
+            assert_eq!(actual.pattern(), expected, "{input}");
+            assert_eq!(actual.has_parameters(), has_parameters, "{input}");
+            let actual = pattern(&format!("hello{input}hi"), regex_query("sonepattern"));
+            assert_eq!(actual.pattern(), format!("hello{expected}hi"), "{input}");
+            assert_eq!(actual.has_parameters(), has_parameters, "{input}");
+        };
+        check("hello", "hello", false);
+        check("\\thello", "\thello", false);
+        check("\\nhello", "\nhello", false);
+        check("\\\\thello", "\\thello", false);
+        check("\\\\\\thello", "\\\thello", false);
+        check("\\\\\\\\thello", "\\\\thello", false);
+        check("hello\\", "hello\\", false);
+        check("hello\\x", "hello\\x", false);
+        check("hello\\0", "hello\\0", false);
+        check("hello$1", "hello$1", true);
+        check("hello$2", "hello$2", true);
+        check("hello$12", "hello$12", true);
+        check("hello$99", "hello$99", true);
+        check("hello$99a", "hello$99a", true);
+        check("hello$100", "hello$100", false);
+        check("hello$100a", "hello$100a", false);
+        check("hello$10a0", "hello$10a0", true);
+        check("hello$$", "hello$$", false);
+        check("hello$$0", "hello$$0", false);
+        check("hello$0", "hello$&", true);
+        check("hello$02", "hello$&2", true);
+        check("hello$`", "hello$`", true);
+        check("hello$'", "hello$'", true);
+    }
+
+    #[test]
+    fn create_pattern_by_passing_a_regex() {
+        let regex = || Regex::new("abc").unwrap();
+        assert!(!ReplacePattern::with_regex("hello$0", false, regex()).has_parameters());
+        assert!(ReplacePattern::with_regex("hello$0", true, regex()).has_parameters());
+    }
+
+    #[test]
+    fn get_replace_string_if_given_text_is_a_complete_match() {
+        assert_eq!(pattern("hello", regex_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
+        assert_eq!(pattern("hello", text_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
+        assert_eq!(pattern("hello", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hello"));
+        assert_eq!(pattern("hello$0", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hellobla"));
+        let require = "let\\s+(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([\\w.\\-/]+)\\s*['\"]\\s*\\)\\s*";
+        let p = pattern("import * as $1 from '$2';", regex_query(require));
+        assert_eq!(p.replace_string("let fs = require('fs')", false).as_deref(), Some("import * as fs from 'fs';"));
+        assert_eq!(
+            p.replace_string("let something = require('fs')", false).as_deref(),
+            Some("import * as something from 'fs';")
+        );
+        assert_eq!(p.replace_string("let require('fs')", false), None);
+        let p = pattern("import * as $1 from '$1';", regex_query(require));
+        assert_eq!(
+            p.replace_string("let something = require('fs')", false).as_deref(),
+            Some("import * as something from 'something';")
+        );
+        let p = pattern("import * as $2 from '$1';", regex_query(require));
+        assert_eq!(
+            p.replace_string("let something = require('fs')", false).as_deref(),
+            Some("import * as fs from 'something';")
+        );
+        let p = pattern("import * as $0 from '$0';", regex_query(require));
+        assert_eq!(
+            p.replace_string("let something = require('fs');", false).as_deref(),
+            Some("import * as let something = require('fs') from 'let something = require('fs')';")
+        );
+        let p = pattern("import * as $1 from '$2';", text_query(require));
+        assert_eq!(p.replace_string("let fs = require('fs');", false), None);
+        let p = pattern("cat$1", regex_query("for(.*)"));
+        assert_eq!(p.replace_string("for ()", false).as_deref(), Some("cat ()"));
+    }
+
+    #[test]
+    fn case_operations() {
+        let p = pattern("a\\u$1l\\u\\l\\U$2M$3n", regex_query("a(l)l(good)m(e)n"));
+        assert_eq!(p.replace_string("allgoodmen", false).as_deref(), Some("aLlGoODMen"));
+    }
+
+    #[test]
+    fn case_operations_no_false_positive() {
+        let p = pattern("\\left $1", regex_query("(pattern)"));
+        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\left pattern"));
+        let p = pattern("\\hi \\left $1", regex_query("(pattern)"));
+        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\hi \\left pattern"));
+        let p = pattern("\\left \\L$1", regex_query("PATT(ERN)"));
+        assert_eq!(p.replace_string("PATTERN", false).as_deref(), Some("\\left ern"));
+    }
+
+    #[test]
+    fn case_operations_and_newline() {
+        let p = pattern("$1\n\\U$2", regex_query("(multi)(line)"));
+        assert_eq!(p.replace_string("multiline", false).as_deref(), Some("multi\nLINE"));
+    }
+
+    #[test]
+    fn get_replace_string_for_no_matches() {
+        assert_eq!(pattern("hello", regex_query("bla")).replace_string("foo", false), None);
+        assert_eq!(pattern("hello", text_query("bla")).replace_string("foo", false), None);
+    }
+
+    #[test]
+    fn get_replace_string_if_match_is_sub_string_of_the_text() {
+        let text = "this is a bla text";
+        let cases = [
+            ("hello", regex_query("bla"), "hello"),
+            ("hello", text_query("bla"), "hello"),
+            ("that", regex_query("this(?=.*bla)"), "that"),
+            ("$1at", regex_query("(th)is(?=.*bla)"), "that"),
+            ("$1e", regex_query("(th)is(?=.*bla)"), "the"),
+            ("$1ere", regex_query("(th)is(?=.*bla)"), "there"),
+            ("$1", regex_query("(th)is(?=.*bla)"), "th"),
+            ("ma$1", regex_query("(th)is(?=.*bla)"), "math"),
+            ("ma$1s", regex_query("(th)is(?=.*bla)"), "maths"),
+            ("$0", regex_query("(th)is(?=.*bla)"), "this"),
+            ("$0$1", regex_query("(th)is(?=.*bla)"), "thisth"),
+            ("foo", regex_query("bla(?=\\stext$)"), "foo"),
+            ("f$1", regex_query("b(la)(?=\\stext$)"), "fla"),
+            ("f$0", regex_query("b(la)(?=\\stext$)"), "fbla"),
+            ("$0ah", regex_query("b(la)(?=\\stext$)"), "blaah"),
+        ];
+        for (replace, query, expected) in cases {
+            let source = query.pattern.clone();
+            assert_eq!(
+                pattern(replace, query).replace_string(text, false).as_deref(),
+                Some(expected),
+                "{replace} for {source}"
+            );
+        }
+        let preserved = |replace: &str, regex: &str, text: &str| {
+            ReplacePattern::with_regex(replace, true, Regex::new(regex).unwrap())
+                .replace_string(text, true)
+        };
+        assert_eq!(preserved("newrege$1", "Testrege(\\w*)", "Testregex").as_deref(), Some("Newregex"));
+        assert_eq!(preserved("newrege$1", "TESTREGE(\\w*)", "TESTREGEX").as_deref(), Some("NEWREGEX"));
+        assert_eq!(preserved("new_rege$1", "Test_Rege(\\w*)", "Test_Regex").as_deref(), Some("New_Regex"));
+        assert_eq!(preserved("new-rege$1", "Test-Rege(\\w*)", "Test-Regex").as_deref(), Some("New-Regex"));
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p search`.
Expect: does not compile: 15 errors, such as "cannot find type `ReplacePattern`" and "unresolved import `replace::ReplacePattern`".

- [ ] **Step 3: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 24c12f8..53cf3a2 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -4900,6 +4900,7 @@ dependencies = [
  "ignore",
  "regex",
  "regex-syntax",
+ "regress",
  "settings",
  "tempfile",
 ]
diff --git a/crates/search/Cargo.toml b/crates/search/Cargo.toml
index dde3506..ce6a305 100644
--- a/crates/search/Cargo.toml
+++ b/crates/search/Cargo.toml
@@ -20,6 +20,7 @@ grep-matcher = "0.1.10"
 grep-pcre2 = "0.1.11"
 encoding_rs = "0.8.44"
 regex-syntax = "0.8.12"
+regress = "0.12.0"
 
 [dev-dependencies]
 regex = "1.13.2"
diff --git a/crates/search/src/query.rs b/crates/search/src/query.rs
index 73148d4..9d16946 100644
--- a/crates/search/src/query.rs
+++ b/crates/search/src/query.rs
@@ -232,7 +232,7 @@ pub fn escape_regex(value: &str) -> String {
 
 /// `createRegExp(pattern, isRegex, { wholeWord: true }).source`: `\b` on each side that starts
 /// or ends with a word character.
-fn whole_word_source(pattern: &str, is_regex: bool) -> String {
+pub(crate) fn whole_word_source(pattern: &str, is_regex: bool) -> String {
     let mut source = if is_regex {
         pattern.to_owned()
     } else {
diff --git a/crates/search/src/replace.rs b/crates/search/src/replace.rs
index 1e139b2..c200ab9 100644
--- a/crates/search/src/replace.rs
+++ b/crates/search/src/replace.rs
@@ -5,6 +5,380 @@
 //! the matched text (through `regress`) and substituting as `String.prototype.replace` does: `$1`,
 //! `$&`, `` $` ``, `$'`, `$$`, and `\u`, `\U`, `\l`, `\L` before a `$n`.
 
+use regress::{Match, Regex};
+
+use crate::query::{TextQuery, escape_regex, whole_word_source};
+
+/// A replacement and the regular expression it is worked out with.
+#[derive(Debug)]
+pub struct ReplacePattern {
+    pattern: String,
+    has_parameters: bool,
+    regex: Regex,
+}
+
+impl ReplacePattern {
+    /// `new ReplacePattern(replaceString, searchPatternInfo)`: `$` and `\` are read only for a
+    /// regular expression.
+    pub fn new(replace: &str, query: &TextQuery) -> Result<Self, String> {
+        let regex = create_regexp(query)?;
+        Ok(Self::with_regex(replace, query.is_regex, regex))
+    }
+
+    /// `new ReplacePattern(replaceString, parseParameters, regExp)`.
+    pub fn with_regex(replace: &str, parse_parameters: bool, regex: Regex) -> Self {
+        let mut pattern = Self {
+            pattern: replace.to_owned(),
+            has_parameters: false,
+            regex,
+        };
+        if parse_parameters {
+            pattern.parse_replace_string(replace);
+        }
+        pattern
+    }
+
+    /// The replacement as given, with `\n`, `\t`, `\\` and `$0` read.
+    pub fn pattern(&self) -> &str {
+        &self.pattern
+    }
+
+    /// It refers to what was matched.
+    pub fn has_parameters(&self) -> bool {
+        self.has_parameters
+    }
+
+    /// `getReplaceString`: what the first match in `text` becomes; `None` when nothing matches.
+    pub fn replace_string(&self, text: &str, preserve_case: bool) -> Option<String> {
+        let found = self.regex.find(text)?;
+        let groups = groups(text, &found);
+        if self.has_parameters {
+            let replaced = self.replace_with_case_operations(
+                text,
+                &found,
+                &self.build_replace_string(&groups, preserve_case),
+            );
+            let range = found.range();
+            if range.start == 0 && range.end == text.len() {
+                return Some(replaced);
+            }
+            let length = range.len() as isize - (text.len() as isize - replaced.len() as isize);
+            let end = (range.start as isize + length).max(range.start as isize) as usize;
+            return replaced.get(range.start..end).map(str::to_owned);
+        }
+        Some(self.build_replace_string(&groups, preserve_case))
+    }
+
+    fn build_replace_string(&self, groups: &[Option<String>], preserve_case: bool) -> String {
+        if preserve_case {
+            let matched: Vec<String> = groups
+                .iter()
+                .map(|g| g.clone().unwrap_or_default())
+                .collect();
+            with_case_preserved(&matched, &self.pattern)
+        } else {
+            self.pattern.clone()
+        }
+    }
+
+    /// `replaceWithCaseOperations`: `\u`, `\U`, `\l` and `\L` before a `$n` change its case; the
+    /// rest goes to `String.prototype.replace`.
+    fn replace_with_case_operations(&self, text: &str, found: &Match, replace: &str) -> String {
+        let has_case_ops = Regex::new(r"\\[uUlL]")
+            .ok()
+            .is_some_and(|ops| ops.find(replace).is_some());
+        if !has_case_ops {
+            return js_replace(text, found, replace);
+        }
+        let groups = groups(text, found);
+        let Ok(case_ops) = Regex::new(r"([\s\S]*?)((?:\\[uUlL])+?|)(\$[0-9]+)([\s\S]*?)") else {
+            return js_replace(text, found, replace);
+        };
+        let mut new_replace = String::new();
+        let (mut last_index, mut last_len) = (0, 0);
+        for found_op in case_ops.find_iter(replace) {
+            let part = |idx: usize| found_op.group(idx).map_or("", |range| &replace[range]);
+            last_index = found_op.range().start;
+            last_len = found_op.range().len();
+            let full = part(0);
+            let ops = part(2);
+            let money = part(3);
+            if ops.is_empty() {
+                new_replace.push_str(full);
+                continue;
+            }
+            let index: usize = money[1..].parse().unwrap_or(usize::MAX);
+            let Some(Some(replacement)) = groups.get(index) else {
+                new_replace.push_str(full);
+                continue;
+            };
+            if replacement.is_empty() {
+                new_replace.push_str(full);
+                continue;
+            }
+            let chars: Vec<char> = replacement.chars().collect();
+            new_replace.push_str(part(1));
+            let ops: Vec<char> = ops.chars().filter(|&c| c != '\\').collect();
+            let mut i = 0;
+            while i < ops.len() {
+                if i >= chars.len() {
+                    break;
+                }
+                match ops[i] {
+                    'U' => {
+                        new_replace.push_str(&chars[i..].iter().collect::<String>().to_uppercase());
+                        i = chars.len();
+                    }
+                    'u' => new_replace.extend(chars[i].to_uppercase()),
+                    'L' => {
+                        new_replace.push_str(&chars[i..].iter().collect::<String>().to_lowercase());
+                        i = chars.len();
+                    }
+                    'l' => new_replace.extend(chars[i].to_lowercase()),
+                    _ => {}
+                }
+                i += 1;
+            }
+            if i < chars.len() {
+                new_replace.extend(&chars[i..]);
+            }
+            new_replace.push_str(part(4));
+        }
+        new_replace.push_str(&replace[(last_index + last_len).min(replace.len())..]);
+        js_replace(text, found, &new_replace)
+    }
+
+    /// `parseReplaceString`: `\n` is a line break, `\t` a tab, `\\` a backslash and `$0` is
+    /// `$&`; `$n`, `` $` `` and `$'` mean the pattern has parameters.
+    fn parse_replace_string(&mut self, replace: &str) {
+        let chars: Vec<char> = replace.chars().collect();
+        let len = chars.len();
+        let mut result = String::new();
+        let mut from = 0;
+        let mut i = 0;
+        let slice = |from: usize, to: usize| -> String { chars[from..to].iter().collect() };
+        while i < len {
+            let c = chars[i];
+            if c == '\\' {
+                i += 1;
+                if i >= len {
+                    break;
+                }
+                let with = match chars[i] {
+                    '\\' => Some('\\'),
+                    'n' => Some('\n'),
+                    't' => Some('\t'),
+                    _ => None,
+                };
+                if let Some(with) = with {
+                    result.push_str(&slice(from, i - 1));
+                    result.push(with);
+                    from = i + 1;
+                }
+            }
+            if c == '$' {
+                i += 1;
+                if i >= len {
+                    break;
+                }
+                let next = chars[i];
+                let mut with_amp = false;
+                match next {
+                    '0' => {
+                        with_amp = true;
+                        self.has_parameters = true;
+                    }
+                    '`' | '\'' => self.has_parameters = true,
+                    '1'..='9' => {
+                        if i == len - 1 {
+                            self.has_parameters = true;
+                        } else {
+                            i += 1;
+                            if !chars[i].is_ascii_digit() {
+                                self.has_parameters = true;
+                                i -= 1;
+                            } else if i == len - 1 {
+                                self.has_parameters = true;
+                            } else {
+                                i += 1;
+                                if !chars[i].is_ascii_digit() {
+                                    self.has_parameters = true;
+                                    i -= 1;
+                                }
+                            }
+                        }
+                    }
+                    _ => {}
+                }
+                if with_amp {
+                    result.push_str(&slice(from, i - 1));
+                    result.push_str("$&");
+                    from = i + 1;
+                }
+            }
+            i += 1;
+        }
+        if from == 0 {
+            return;
+        }
+        self.pattern = result + &slice(from.min(len), len);
+    }
+}
+
+/// `strings.createRegExp(pattern, isRegExp, { matchCase, wholeWord, multiline, unicode })`.
+pub(crate) fn create_regexp(query: &TextQuery) -> Result<Regex, String> {
+    let source = if query.is_word_match {
+        whole_word_source(&query.pattern, query.is_regex)
+    } else if query.is_regex {
+        query.pattern.clone()
+    } else {
+        escape_regex(&query.pattern)
+    };
+    let mut flags = String::from("u");
+    if !query.is_case_sensitive {
+        flags.push('i');
+    }
+    if query.is_multiline {
+        flags.push('m');
+    }
+    Regex::with_flags(&source, flags.as_str()).map_err(|err| err.to_string())
+}
+
+/// The match and its groups' text: `match[0]`, `match[1]`, ….
+fn groups(text: &str, found: &Match) -> Vec<Option<String>> {
+    let mut groups = vec![Some(text[found.range()].to_owned())];
+    groups.extend(
+        found
+            .captures
+            .iter()
+            .map(|range| range.clone().map(|range| text[range].to_owned())),
+    );
+    groups
+}
+
+/// `text.replace(regex, replacement)` for the first match: `GetSubstitution`.
+fn js_replace(text: &str, found: &Match, replacement: &str) -> String {
+    let range = found.range();
+    let groups = groups(text, found);
+    let count = groups.len() - 1;
+    let chars: Vec<char> = replacement.chars().collect();
+    let mut out = String::with_capacity(text.len() + replacement.len());
+    out.push_str(&text[..range.start]);
+    let mut i = 0;
+    while i < chars.len() {
+        if chars[i] != '$' || i + 1 >= chars.len() {
+            out.push(chars[i]);
+            i += 1;
+            continue;
+        }
+        let next = chars[i + 1];
+        match next {
+            '$' => {
+                out.push('$');
+                i += 2;
+            }
+            '&' => {
+                out.push_str(&text[range.clone()]);
+                i += 2;
+            }
+            '`' => {
+                out.push_str(&text[..range.start]);
+                i += 2;
+            }
+            '\'' => {
+                out.push_str(&text[range.end..]);
+                i += 2;
+            }
+            '0'..='9' => {
+                let one = next.to_digit(10).unwrap_or(0) as usize;
+                let two = chars
+                    .get(i + 2)
+                    .and_then(|c| c.to_digit(10))
+                    .map(|d| one * 10 + d as usize);
+                if let Some(two) = two.filter(|&n| n >= 1 && n <= count) {
+                    out.push_str(groups[two].as_deref().unwrap_or(""));
+                    i += 3;
+                } else if one >= 1 && one <= count {
+                    out.push_str(groups[one].as_deref().unwrap_or(""));
+                    i += 2;
+                } else {
+                    out.push('$');
+                    i += 1;
+                }
+            }
+            _ => {
+                out.push('$');
+                i += 1;
+            }
+        }
+    }
+    out.push_str(&text[range.end..]);
+    out
+}
+
+/// `buildReplaceStringWithCasePreserved`: the replacement takes the case of what it replaces,
+/// part by part across `-` or `_`.
+pub fn with_case_preserved(matches: &[String], pattern: &str) -> String {
+    let Some(first) = matches.first().filter(|first| !first.is_empty()) else {
+        return pattern.to_owned();
+    };
+    let hyphens = same_parts(first, pattern, '-');
+    let underscores = same_parts(first, pattern, '_');
+    if hyphens && !underscores {
+        return by_parts(first, pattern, '-');
+    } else if !hyphens && underscores {
+        return by_parts(first, pattern, '_');
+    }
+    let mut pattern_chars = pattern.chars();
+    if first.to_uppercase() == *first {
+        pattern.to_uppercase()
+    } else if first.to_lowercase() == *first {
+        pattern.to_lowercase()
+    } else if first.chars().next().is_some_and(char::is_uppercase) && !pattern.is_empty() {
+        let head: String = pattern_chars
+            .next()
+            .into_iter()
+            .flat_map(char::to_uppercase)
+            .collect();
+        head + pattern_chars.as_str()
+    } else if first
+        .chars()
+        .next()
+        .is_some_and(|c| c.to_uppercase().next() != Some(c))
+        && !pattern.is_empty()
+    {
+        let head: String = pattern_chars
+            .next()
+            .into_iter()
+            .flat_map(char::to_lowercase)
+            .collect();
+        head + pattern_chars.as_str()
+    } else {
+        pattern.to_owned()
+    }
+}
+
+fn same_parts(matched: &str, pattern: &str, separator: char) -> bool {
+    matched.contains(separator)
+        && pattern.contains(separator)
+        && matched.split(separator).count() == pattern.split(separator).count()
+}
+
+fn by_parts(matched: &str, pattern: &str, separator: char) -> String {
+    let matched: Vec<&str> = matched.split(separator).collect();
+    pattern
+        .split(separator)
+        .enumerate()
+        .map(|(index, part)| {
+            with_case_preserved(
+                &[matched.get(index).copied().unwrap_or("").to_owned()],
+                part,
+            )
+        })
+        .collect::<Vec<String>>()
+        .join(&separator.to_string())
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
@@ -74,31 +448,59 @@ mod tests {
 
     #[test]
     fn get_replace_string_if_given_text_is_a_complete_match() {
-        assert_eq!(pattern("hello", regex_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
-        assert_eq!(pattern("hello", text_query("bla")).replace_string("bla", false).as_deref(), Some("hello"));
-        assert_eq!(pattern("hello", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hello"));
-        assert_eq!(pattern("hello$0", regex_query("(bla)")).replace_string("bla", false).as_deref(), Some("hellobla"));
-        let require = "let\\s+(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([\\w.\\-/]+)\\s*['\"]\\s*\\)\\s*";
+        assert_eq!(
+            pattern("hello", regex_query("bla"))
+                .replace_string("bla", false)
+                .as_deref(),
+            Some("hello")
+        );
+        assert_eq!(
+            pattern("hello", text_query("bla"))
+                .replace_string("bla", false)
+                .as_deref(),
+            Some("hello")
+        );
+        assert_eq!(
+            pattern("hello", regex_query("(bla)"))
+                .replace_string("bla", false)
+                .as_deref(),
+            Some("hello")
+        );
+        assert_eq!(
+            pattern("hello$0", regex_query("(bla)"))
+                .replace_string("bla", false)
+                .as_deref(),
+            Some("hellobla")
+        );
+        let require =
+            "let\\s+(\\w+)\\s*=\\s*require\\s*\\(\\s*['\"]([\\w.\\-/]+)\\s*['\"]\\s*\\)\\s*";
         let p = pattern("import * as $1 from '$2';", regex_query(require));
-        assert_eq!(p.replace_string("let fs = require('fs')", false).as_deref(), Some("import * as fs from 'fs';"));
         assert_eq!(
-            p.replace_string("let something = require('fs')", false).as_deref(),
+            p.replace_string("let fs = require('fs')", false).as_deref(),
+            Some("import * as fs from 'fs';")
+        );
+        assert_eq!(
+            p.replace_string("let something = require('fs')", false)
+                .as_deref(),
             Some("import * as something from 'fs';")
         );
         assert_eq!(p.replace_string("let require('fs')", false), None);
         let p = pattern("import * as $1 from '$1';", regex_query(require));
         assert_eq!(
-            p.replace_string("let something = require('fs')", false).as_deref(),
+            p.replace_string("let something = require('fs')", false)
+                .as_deref(),
             Some("import * as something from 'something';")
         );
         let p = pattern("import * as $2 from '$1';", regex_query(require));
         assert_eq!(
-            p.replace_string("let something = require('fs')", false).as_deref(),
+            p.replace_string("let something = require('fs')", false)
+                .as_deref(),
             Some("import * as fs from 'something';")
         );
         let p = pattern("import * as $0 from '$0';", regex_query(require));
         assert_eq!(
-            p.replace_string("let something = require('fs');", false).as_deref(),
+            p.replace_string("let something = require('fs');", false)
+                .as_deref(),
             Some("import * as let something = require('fs') from 'let something = require('fs')';")
         );
         let p = pattern("import * as $1 from '$2';", text_query(require));
@@ -110,29 +512,50 @@ mod tests {
     #[test]
     fn case_operations() {
         let p = pattern("a\\u$1l\\u\\l\\U$2M$3n", regex_query("a(l)l(good)m(e)n"));
-        assert_eq!(p.replace_string("allgoodmen", false).as_deref(), Some("aLlGoODMen"));
+        assert_eq!(
+            p.replace_string("allgoodmen", false).as_deref(),
+            Some("aLlGoODMen")
+        );
     }
 
     #[test]
     fn case_operations_no_false_positive() {
         let p = pattern("\\left $1", regex_query("(pattern)"));
-        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\left pattern"));
+        assert_eq!(
+            p.replace_string("pattern", false).as_deref(),
+            Some("\\left pattern")
+        );
         let p = pattern("\\hi \\left $1", regex_query("(pattern)"));
-        assert_eq!(p.replace_string("pattern", false).as_deref(), Some("\\hi \\left pattern"));
+        assert_eq!(
+            p.replace_string("pattern", false).as_deref(),
+            Some("\\hi \\left pattern")
+        );
         let p = pattern("\\left \\L$1", regex_query("PATT(ERN)"));
-        assert_eq!(p.replace_string("PATTERN", false).as_deref(), Some("\\left ern"));
+        assert_eq!(
+            p.replace_string("PATTERN", false).as_deref(),
+            Some("\\left ern")
+        );
     }
 
     #[test]
     fn case_operations_and_newline() {
         let p = pattern("$1\n\\U$2", regex_query("(multi)(line)"));
-        assert_eq!(p.replace_string("multiline", false).as_deref(), Some("multi\nLINE"));
+        assert_eq!(
+            p.replace_string("multiline", false).as_deref(),
+            Some("multi\nLINE")
+        );
     }
 
     #[test]
     fn get_replace_string_for_no_matches() {
-        assert_eq!(pattern("hello", regex_query("bla")).replace_string("foo", false), None);
-        assert_eq!(pattern("hello", text_query("bla")).replace_string("foo", false), None);
+        assert_eq!(
+            pattern("hello", regex_query("bla")).replace_string("foo", false),
+            None
+        );
+        assert_eq!(
+            pattern("hello", text_query("bla")).replace_string("foo", false),
+            None
+        );
     }
 
     #[test]
@@ -158,7 +581,9 @@ mod tests {
         for (replace, query, expected) in cases {
             let source = query.pattern.clone();
             assert_eq!(
-                pattern(replace, query).replace_string(text, false).as_deref(),
+                pattern(replace, query)
+                    .replace_string(text, false)
+                    .as_deref(),
                 Some(expected),
                 "{replace} for {source}"
             );
@@ -167,9 +592,21 @@ mod tests {
             ReplacePattern::with_regex(replace, true, Regex::new(regex).unwrap())
                 .replace_string(text, true)
         };
-        assert_eq!(preserved("newrege$1", "Testrege(\\w*)", "Testregex").as_deref(), Some("Newregex"));
-        assert_eq!(preserved("newrege$1", "TESTREGE(\\w*)", "TESTREGEX").as_deref(), Some("NEWREGEX"));
-        assert_eq!(preserved("new_rege$1", "Test_Rege(\\w*)", "Test_Regex").as_deref(), Some("New_Regex"));
-        assert_eq!(preserved("new-rege$1", "Test-Rege(\\w*)", "Test-Regex").as_deref(), Some("New-Regex"));
+        assert_eq!(
+            preserved("newrege$1", "Testrege(\\w*)", "Testregex").as_deref(),
+            Some("Newregex")
+        );
+        assert_eq!(
+            preserved("newrege$1", "TESTREGE(\\w*)", "TESTREGEX").as_deref(),
+            Some("NEWREGEX")
+        );
+        assert_eq!(
+            preserved("new_rege$1", "Test_Rege(\\w*)", "Test_Regex").as_deref(),
+            Some("New_Regex")
+        );
+        assert_eq!(
+            preserved("new-rege$1", "Test-Rege(\\w*)", "Test-Regex").as_deref(),
+            Some("New-Regex")
+        );
     }
 }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p search`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(search): a replacement is worked out as VS Code's ReplacePattern does
```

---

### Task 5: The settings of the search view and the search editor

Commits on `wip/p24-plan`: `548204b` (test(settings): the settings of the search view and the search editor) and `eaecca8` (feat(settings): the settings of the search view and the search editor).

**Files:**
- Modify: `crates/search/src/files.rs`, `crates/settings/src/lib.rs`, `crates/settings/src/search.rs`
- Test: `crates/settings/src/search.rs`

**Interfaces:**
- Consumes: P23's `settings::search` (`SearchOptions`, which had the settings of file search).
- Produces: in `crates/settings/src/search.rs`: `enum SearchSortOrder`, `enum SearchViewMode`, `enum CollapseResults`, `enum ActionsPosition`, `enum SearchMode`, `enum SearchEditorDoubleClick`, `struct SearchEditorOptions`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/settings/src/search.rs b/crates/settings/src/search.rs
index f45168c..694c723 100644
--- a/crates/settings/src/search.rs
+++ b/crates/settings/src/search.rs
@@ -189,6 +189,123 @@ mod tests {
         assert!(quick_open.command_palette_preserve_input);
     }
 
+    #[test]
+    fn the_search_views_defaults_are_vscodes() {
+        let search = SearchOptions::default();
+        assert_eq!(search.max_results, Some(20_000));
+        assert!(!search.smart_case);
+        assert!(search.search_on_type);
+        assert_eq!(search.search_on_type_debounce, 300);
+        assert_eq!(search.sort_order, SearchSortOrder::Default);
+        assert_eq!(search.default_view_mode, SearchViewMode::List);
+        assert_eq!(search.collapse_results, CollapseResults::AlwaysExpand);
+        assert!(!search.show_line_numbers);
+        assert_eq!(search.actions_position, ActionsPosition::Right);
+        assert!(!search.seed_with_nearest_word && !search.seed_on_focus);
+        assert_eq!(search.mode, SearchMode::View);
+        assert!(!search.quick_access_preserve_input);
+        assert_eq!(search.max_threads, None);
+        let editor = search.search_editor;
+        assert_eq!(editor.context_lines, Some(1));
+        assert_eq!(editor.double_click, SearchEditorDoubleClick::GoToLocation);
+        assert!(!editor.reuse_prior_configuration && !editor.focus_results_on_search);
+    }
+
+    #[test]
+    fn every_search_view_setting_is_read() {
+        let settings = Settings::parse(
+            r#"{
+                "search.maxResults": null,
+                "search.smartCase": true,
+                "search.searchOnType": false,
+                "search.searchOnTypeDebouncePeriod": 50,
+                "search.sortOrder": "countDescending",
+                "search.defaultViewMode": "tree",
+                "search.collapseResults": "auto",
+                "search.showLineNumbers": true,
+                "search.actionsPosition": "auto",
+                "search.seedWithNearestWord": true,
+                "search.seedOnFocus": true,
+                "search.mode": "newEditor",
+                "search.quickAccess.preserveInput": true,
+                "search.ripgrep.maxThreads": 4,
+                "search.searchEditor.defaultNumberOfContextLines": 3,
+                "search.searchEditor.doubleClickBehaviour": "openLocationToSide",
+                "search.searchEditor.reusePriorSearchConfiguration": true,
+                "search.searchEditor.focusResultsOnSearch": true,
+            }"#,
+        )
+        .unwrap();
+        let search = &settings.search;
+        assert_eq!(search.max_results, None);
+        assert!(search.smart_case && !search.search_on_type);
+        assert_eq!(search.search_on_type_debounce, 50);
+        assert_eq!(search.sort_order, SearchSortOrder::CountDescending);
+        assert_eq!(search.default_view_mode, SearchViewMode::Tree);
+        assert_eq!(search.collapse_results, CollapseResults::Auto);
+        assert!(search.show_line_numbers);
+        assert_eq!(search.actions_position, ActionsPosition::Auto);
+        assert!(search.seed_with_nearest_word && search.seed_on_focus);
+        assert_eq!(search.mode, SearchMode::NewEditor);
+        assert!(search.quick_access_preserve_input);
+        assert_eq!(search.max_threads, Some(4));
+        let editor = search.search_editor;
+        assert_eq!(editor.context_lines, Some(3));
+        assert_eq!(
+            editor.double_click,
+            SearchEditorDoubleClick::OpenLocationToSide
+        );
+        assert!(editor.reuse_prior_configuration && editor.focus_results_on_search);
+
+        // The other sort orders and modes, and values that are not valid.
+        let read = |text: &str| Settings::parse(text).unwrap().search;
+        assert_eq!(
+            read(r#"{ "search.sortOrder": "fileNames" }"#).sort_order,
+            SearchSortOrder::FileNames
+        );
+        assert_eq!(
+            read(r#"{ "search.sortOrder": "type" }"#).sort_order,
+            SearchSortOrder::Type
+        );
+        assert_eq!(
+            read(r#"{ "search.sortOrder": "modified" }"#).sort_order,
+            SearchSortOrder::Modified
+        );
+        assert_eq!(
+            read(r#"{ "search.sortOrder": "countAscending" }"#).sort_order,
+            SearchSortOrder::CountAscending
+        );
+        assert_eq!(
+            read(r#"{ "search.sortOrder": "sideways" }"#).sort_order,
+            SearchSortOrder::Default
+        );
+        assert_eq!(
+            read(r#"{ "search.mode": "reuseEditor" }"#).mode,
+            SearchMode::ReuseEditor
+        );
+        assert_eq!(
+            read(r#"{ "search.collapseResults": "alwaysCollapse" }"#).collapse_results,
+            CollapseResults::AlwaysCollapse
+        );
+        assert_eq!(read(r#"{ "search.maxResults": 5 }"#).max_results, Some(5));
+        assert_eq!(
+            read(r#"{ "search.ripgrep.maxThreads": 0 }"#).max_threads,
+            None
+        );
+        assert_eq!(
+            read(r#"{ "search.searchEditor.defaultNumberOfContextLines": null }"#)
+                .search_editor
+                .context_lines,
+            None
+        );
+        assert_eq!(
+            read(r#"{ "search.searchEditor.doubleClickBehaviour": "selectWord" }"#)
+                .search_editor
+                .double_click,
+            SearchEditorDoubleClick::SelectWord
+        );
+    }
+
     #[test]
     fn search_exclude_goes_on_top_of_files_exclude() {
         let settings = Settings::parse(
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings`.
Expect: does not compile: 61 errors, such as "cannot find type `SearchSortOrder`", "cannot find type `SearchMode`" and "no field `search_editor` on type `search::SearchOptions`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/search/src/files.rs b/crates/search/src/files.rs
index 9051cf3..1683ff1 100644
--- a/crates/search/src/files.rs
+++ b/crates/search/src/files.rs
@@ -50,7 +50,7 @@ impl FileSearchOptions {
             use_parent_ignore_files: search.use_parent_ignore_files,
             follow_symlinks: search.follow_symlinks,
             ignore_case: cfg!(windows),
-            threads: None,
+            threads: search.max_threads,
         }
     }
 }
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index bcf50c8..64630c2 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -25,7 +25,10 @@ pub use explorer::{
 pub use json::set_setting;
 pub use keybindings::{Rule, default_rules, user_rules};
 pub use resolver::{Resolution, Resolver};
-pub use search::{HistorySortOrder, QuickOpenOptions, SearchOptions};
+pub use search::{
+    ActionsPosition, CollapseResults, HistorySortOrder, QuickOpenOptions, SearchEditorDoubleClick,
+    SearchEditorOptions, SearchMode, SearchOptions, SearchSortOrder, SearchViewMode,
+};
 pub use serde_json::Value;
 pub use values::{AutoSave, FileOptions, HotExit, Settings};
 pub use when::{Context, When};
diff --git a/crates/settings/src/search.rs b/crates/settings/src/search.rs
index 694c723..beb7952 100644
--- a/crates/settings/src/search.rs
+++ b/crates/settings/src/search.rs
@@ -18,7 +18,94 @@ pub enum HistorySortOrder {
     Recency,
 }
 
-/// `search.*`: what quick open's file search leaves out, and what it shows of the history.
+/// `search.sortOrder`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum SearchSortOrder {
+    /// By folder and file names.
+    #[default]
+    Default,
+    /// By file names, whatever their folders.
+    FileNames,
+    /// By extension.
+    Type,
+    /// The file changed last first.
+    Modified,
+    /// The file with the most matches first.
+    CountDescending,
+    /// The file with the fewest matches first.
+    CountAscending,
+}
+
+/// `search.defaultViewMode`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum SearchViewMode {
+    Tree,
+    #[default]
+    List,
+}
+
+/// `search.collapseResults`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum CollapseResults {
+    /// Files with fewer than 10 matches are expanded.
+    Auto,
+    AlwaysCollapse,
+    #[default]
+    AlwaysExpand,
+}
+
+/// `search.actionsPosition`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum ActionsPosition {
+    Auto,
+    #[default]
+    Right,
+}
+
+/// `search.mode`: where Find in Files searches.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum SearchMode {
+    #[default]
+    View,
+    ReuseEditor,
+    NewEditor,
+}
+
+/// `search.searchEditor.doubleClickBehaviour`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum SearchEditorDoubleClick {
+    SelectWord,
+    #[default]
+    GoToLocation,
+    OpenLocationToSide,
+}
+
+/// `search.searchEditor.*`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct SearchEditorOptions {
+    /// `defaultNumberOfContextLines`; `None` (null) for the prior search editor's.
+    pub context_lines: Option<usize>,
+    /// `doubleClickBehaviour`.
+    pub double_click: SearchEditorDoubleClick,
+    /// `reusePriorSearchConfiguration`.
+    pub reuse_prior_configuration: bool,
+    /// `focusResultsOnSearch`.
+    pub focus_results_on_search: bool,
+}
+
+impl Default for SearchEditorOptions {
+    fn default() -> Self {
+        Self {
+            context_lines: Some(1),
+            double_click: SearchEditorDoubleClick::GoToLocation,
+            reuse_prior_configuration: false,
+            focus_results_on_search: false,
+        }
+    }
+}
+
+/// `search.*`: what a search leaves out, how the Search view shows it, and what quick open shows
+/// of the history.
 #[derive(Debug, Clone, PartialEq)]
 pub struct SearchOptions {
     /// `search.exclude`, on top of `files.exclude`.
@@ -34,6 +121,27 @@ pub struct SearchOptions {
     pub quick_open_include_history: bool,
     /// `search.quickOpen.history.filterSortOrder`.
     pub quick_open_history_sort: HistorySortOrder,
+    /// `search.maxResults`; `None` (null) for no limit.
+    pub max_results: Option<usize>,
+    /// `search.smartCase`: a query without capitals ignores case.
+    pub smart_case: bool,
+    /// `search.searchOnType`.
+    pub search_on_type: bool,
+    /// `search.searchOnTypeDebouncePeriod`, in milliseconds.
+    pub search_on_type_debounce: u64,
+    pub sort_order: SearchSortOrder,
+    pub default_view_mode: SearchViewMode,
+    pub collapse_results: CollapseResults,
+    pub show_line_numbers: bool,
+    pub actions_position: ActionsPosition,
+    pub seed_with_nearest_word: bool,
+    pub seed_on_focus: bool,
+    pub mode: SearchMode,
+    /// `search.quickAccess.preserveInput`: `%` shows the text it had.
+    pub quick_access_preserve_input: bool,
+    /// `search.ripgrep.maxThreads`; `None` (0) for one a core.
+    pub max_threads: Option<usize>,
+    pub search_editor: SearchEditorOptions,
 }
 
 impl Default for SearchOptions {
@@ -46,6 +154,21 @@ impl Default for SearchOptions {
             follow_symlinks: true,
             quick_open_include_history: true,
             quick_open_history_sort: HistorySortOrder::Default,
+            max_results: Some(20_000),
+            smart_case: false,
+            search_on_type: true,
+            search_on_type_debounce: 300,
+            sort_order: SearchSortOrder::Default,
+            default_view_mode: SearchViewMode::List,
+            collapse_results: CollapseResults::AlwaysExpand,
+            show_line_numbers: false,
+            actions_position: ActionsPosition::Right,
+            seed_with_nearest_word: false,
+            seed_on_focus: false,
+            mode: SearchMode::View,
+            quick_access_preserve_input: false,
+            max_threads: None,
+            search_editor: SearchEditorOptions::default(),
         }
     }
 }
@@ -73,6 +196,89 @@ impl SearchOptions {
                 Some("recency") => self.quick_open_history_sort = HistorySortOrder::Recency,
                 _ => {}
             },
+            "maxResults" => {
+                if value.is_null() {
+                    self.max_results = None;
+                } else if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
+                    self.max_results = Some(count as usize);
+                }
+            }
+            "smartCase" => flag(&mut self.smart_case),
+            "searchOnType" => flag(&mut self.search_on_type),
+            "searchOnTypeDebouncePeriod" => {
+                if let Some(period) = value.as_f64().filter(|period| *period >= 0.0) {
+                    self.search_on_type_debounce = period as u64;
+                }
+            }
+            "sortOrder" => {
+                if let Some(order) = value.as_str().and_then(|order| match order {
+                    "default" => Some(SearchSortOrder::Default),
+                    "fileNames" => Some(SearchSortOrder::FileNames),
+                    "type" => Some(SearchSortOrder::Type),
+                    "modified" => Some(SearchSortOrder::Modified),
+                    "countDescending" => Some(SearchSortOrder::CountDescending),
+                    "countAscending" => Some(SearchSortOrder::CountAscending),
+                    _ => None,
+                }) {
+                    self.sort_order = order;
+                }
+            }
+            "defaultViewMode" => match value.as_str() {
+                Some("tree") => self.default_view_mode = SearchViewMode::Tree,
+                Some("list") => self.default_view_mode = SearchViewMode::List,
+                _ => {}
+            },
+            "collapseResults" => match value.as_str() {
+                Some("auto") => self.collapse_results = CollapseResults::Auto,
+                Some("alwaysCollapse") => self.collapse_results = CollapseResults::AlwaysCollapse,
+                Some("alwaysExpand") => self.collapse_results = CollapseResults::AlwaysExpand,
+                _ => {}
+            },
+            "showLineNumbers" => flag(&mut self.show_line_numbers),
+            "actionsPosition" => match value.as_str() {
+                Some("auto") => self.actions_position = ActionsPosition::Auto,
+                Some("right") => self.actions_position = ActionsPosition::Right,
+                _ => {}
+            },
+            "seedWithNearestWord" => flag(&mut self.seed_with_nearest_word),
+            "seedOnFocus" => flag(&mut self.seed_on_focus),
+            "mode" => match value.as_str() {
+                Some("view") => self.mode = SearchMode::View,
+                Some("reuseEditor") => self.mode = SearchMode::ReuseEditor,
+                Some("newEditor") => self.mode = SearchMode::NewEditor,
+                _ => {}
+            },
+            "quickAccess.preserveInput" => flag(&mut self.quick_access_preserve_input),
+            "ripgrep.maxThreads" => {
+                if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
+                    self.max_threads = (count >= 1.0).then_some(count as usize);
+                }
+            }
+            "searchEditor.defaultNumberOfContextLines" => {
+                if value.is_null() {
+                    self.search_editor.context_lines = None;
+                } else if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
+                    self.search_editor.context_lines = Some(count as usize);
+                }
+            }
+            "searchEditor.doubleClickBehaviour" => match value.as_str() {
+                Some("selectWord") => {
+                    self.search_editor.double_click = SearchEditorDoubleClick::SelectWord
+                }
+                Some("goToLocation") => {
+                    self.search_editor.double_click = SearchEditorDoubleClick::GoToLocation
+                }
+                Some("openLocationToSide") => {
+                    self.search_editor.double_click = SearchEditorDoubleClick::OpenLocationToSide
+                }
+                _ => {}
+            },
+            "searchEditor.reusePriorSearchConfiguration" => {
+                flag(&mut self.search_editor.reuse_prior_configuration)
+            }
+            "searchEditor.focusResultsOnSearch" => {
+                flag(&mut self.search_editor.focus_results_on_search)
+            }
             _ => return false,
         }
         true
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings -p search`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(settings): the settings of the search view and the search editor
```

---

### Task 6: The search results keep files and matches in VS Code's order

Commits on `wip/p24-plan`: `b9559ff` (test(ui): the search results keep files and matches in VS Code's order) and `e8a4e37` (feat(ui): the search results keep files and matches in VS Code's order).

**Files:**
- Create: `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/results.rs`
- Modify: `crates/ui/src/explorer/sort.rs`, `crates/ui/src/lib.rs`
- Test: `crates/ui/src/search_view/results.rs`

**Interfaces:**
- Consumes: Task 3's `FileResult`, `TextSearchMatch`, `TextRange`; Task 4's `ReplacePattern`; Task 5's `SearchSortOrder`, `SearchViewMode`, `CollapseResults`; the explorer's `compare_names` (`explorer/sort.rs`).
- Produces: in `crates/ui/src/explorer/sort.rs`: `compare_extensions()`; in `crates/ui/src/search_view.rs`: `mod results`; in `crates/ui/src/search_view/results.rs`: `struct Preview`, `struct ResultMatch`, `ResultMatch::new()`, `ResultMatch::text()`, `ResultMatch::match_string()`, `ResultMatch::preview()`, `ResultMatch::full_match_text()`, `ResultMatch::replace_string()`, `lcut()`, `struct FileMatches`, `FileMatches::name()`, `FileMatches::count()`, `enum RowKind`, `struct Row`, `struct SearchResults`, `SearchResults::new()`, `SearchResults::files()`, `SearchResults::file()`, `SearchResults::file_mut()`, `SearchResults::is_empty()`, `SearchResults::file_count()`, `SearchResults::match_count()`, `SearchResults::clear()`, `SearchResults::add()`, `SearchResults::remove_match()`, `SearchResults::remove_file()`, `SearchResults::remove_folder()`, `SearchResults::sorted()`, `SearchResults::description()`, `SearchResults::rows()`, `compare_files()`, `compare_paths()`, `replaced_text()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 5c35d2d..3843884 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -33,6 +33,7 @@ mod quick_access;
 mod quick_pick;
 mod sashes;
 mod scroll_test;
+mod search_view;
 mod shell;
 mod status_bar;
 mod status_pickers;
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
new file mode 100644
index 0000000..5b5707b
--- /dev/null
+++ b/crates/ui/src/search_view.rs
@@ -0,0 +1,4 @@
+//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts`. Its results are
+//! [`results::SearchResults`].
+
+pub mod results;
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
new file mode 100644
index 0000000..980d8c0
--- /dev/null
+++ b/crates/ui/src/search_view/results.rs
@@ -0,0 +1,315 @@
+//! The Search view's results: the files that matched, each with its matches, as VS Code 1.150.0's
+//! search tree model keeps them (`src/vs/workbench/contrib/search/browser/searchTreeModel/`:
+//! `match.ts` for a match's preview and replacement, `fileMatch.ts`, `folderMatch.ts`), ordered as
+//! `searchCompare.ts` orders them, and laid out as the rows of the view's list or tree. MIT,
+//! Copyright (c) Microsoft Corporation. No GPUI here: the view draws the rows.
+
+#[cfg(test)]
+mod tests {
+    use search::{RangeLocation, TextSearchMatch};
+
+    use super::*;
+
+    fn one_line(line: usize, start: usize, end: usize) -> TextRange {
+        TextRange::one_line(line, start, end)
+    }
+
+    fn raw(path: &str, matches: Vec<TextSearchMatch>) -> FileResult {
+        FileResult {
+            path: PathBuf::from(path),
+            matches,
+            context: Vec::new(),
+        }
+    }
+
+    /// A line with its matches, as the search sends it without a preview cut.
+    fn found(text: &str, ranges: &[TextRange]) -> TextSearchMatch {
+        TextSearchMatch::new(text, ranges, None)
+    }
+
+    // From `searchResult.test.ts`, with lines and columns from 0.
+
+    #[test]
+    fn line_match() {
+        let found = ResultMatch::new(1, vec!["0 foo bar".into()], one_line(0, 2, 5), one_line(1, 0, 5));
+        assert_eq!(found.text(), "0 foo bar");
+        assert_eq!(found.range, one_line(1, 0, 5));
+        assert_eq!(found.full_match_text(false), "foo");
+        assert_eq!(found.full_match_text(true), "0 foo bar");
+    }
+
+    #[test]
+    fn line_match_remove() {
+        let mut results = SearchResults::default();
+        results.add(raw("/folder/file.txt", vec![found("foo bar", &[one_line(1, 0, 3)])]));
+        let id = results.files()[0].matches[0].id;
+        assert!(results.remove_match(Path::new("/folder/file.txt"), id));
+        assert!(results.is_empty());
+    }
+
+    #[test]
+    fn file_match_name() {
+        let file = FileMatches {
+            path: PathBuf::from("/folder/file.txt"),
+            matches: Vec::new(),
+            modified: None,
+        };
+        assert_eq!(file.name(), "file.txt");
+    }
+
+    #[test]
+    fn adding_raw_matches_adds_files_with_line_matches() {
+        let mut results = SearchResults::default();
+        results.add(raw(
+            "/1",
+            vec![
+                found("preview 1", &[one_line(1, 1, 4)]),
+                found("preview 1", &[one_line(1, 4, 11)]),
+                found("preview 2", &[one_line(1, 0, 1)]),
+            ],
+        ));
+        results.add(raw("/2", vec![found("preview 2", &[one_line(1, 0, 1)])]));
+        assert_eq!(results.match_count(), 4);
+        assert_eq!(results.file_count(), 2);
+        let matches = &results.files()[0].matches;
+        // In the order they are in the file.
+        assert_eq!(matches[0].text(), "preview 2");
+        assert_eq!(matches[0].range, one_line(1, 0, 1));
+        assert_eq!(matches[1].range, one_line(1, 1, 4));
+        assert_eq!(matches[2].range, one_line(1, 4, 11));
+    }
+
+    #[test]
+    fn a_line_with_two_matches_is_two_matches() {
+        let mut results = SearchResults::default();
+        results.add(raw("/a", vec![found("foo bar foo", &[one_line(0, 0, 3), one_line(0, 8, 11)])]));
+        let matches = &results.files()[0].matches;
+        assert_eq!(matches.len(), 2);
+        assert_eq!(matches[1].match_string(), "foo");
+        assert_ne!(matches[0].id, matches[1].id);
+    }
+
+    // `searchViewlet.test.ts`, "Comparer" and "Advanced Comparer".
+
+    fn file(path: &str) -> FileMatches {
+        FileMatches {
+            path: PathBuf::from(path),
+            matches: Vec::new(),
+            modified: None,
+        }
+    }
+
+    #[test]
+    fn files_compare_by_path_then_by_the_sort_order() {
+        let default = SearchSortOrder::Default;
+        assert_eq!(compare_files(&file("/foo"), &file("/with/path"), default), Ordering::Less);
+        assert_eq!(compare_files(&file("/with/path"), &file("/foo"), default), Ordering::Greater);
+        assert_eq!(compare_files(&file("/foo"), &file("/foo"), default), Ordering::Equal);
+        assert_eq!(compare_files(&file("/with/path"), &file("/with/path/foo"), default), Ordering::Less);
+        let foo10 = file("/with/path/foo10");
+        let foo1 = file("/with/path2/foo1");
+        assert_eq!(compare_files(&foo10, &foo1, default), Ordering::Less);
+        assert_eq!(compare_files(&foo10, &foo1, SearchSortOrder::FileNames), Ordering::Greater);
+        assert_eq!(
+            compare_files(&file("/with/path/bar.a"), &file("/with/path/bar.b"), SearchSortOrder::Type),
+            Ordering::Less
+        );
+    }
+
+    #[test]
+    fn files_compare_by_count_and_by_time() {
+        let mut results = SearchResults::default();
+        results.add(raw("/a", vec![found("x", &[one_line(0, 0, 1)])]));
+        results.add(raw("/b", vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])]));
+        assert_eq!(results.sorted(SearchSortOrder::CountDescending), [1, 0]);
+        assert_eq!(results.sorted(SearchSortOrder::CountAscending), [0, 1]);
+        let now = SystemTime::now();
+        results.file_mut(Path::new("/a")).unwrap().modified = Some(now);
+        results.file_mut(Path::new("/b")).unwrap().modified = Some(now - std::time::Duration::from_secs(5));
+        assert_eq!(results.sorted(SearchSortOrder::Modified), [0, 1]);
+    }
+
+    // `searchModel.test.ts`, "getReplaceString returns proper replace string for regExpressions".
+
+    #[test]
+    fn the_replace_string_comes_from_the_matched_text() {
+        let found = ResultMatch::new(1, vec!["preview 1".into()], one_line(0, 1, 4), one_line(1, 1, 4));
+        let query = |pattern: &str, is_regex: bool| search::TextQuery {
+            pattern: pattern.into(),
+            is_regex,
+            ..Default::default()
+        };
+        for (pattern, is_regex) in [("re", false), ("re", true), ("re(?:vi)", true), ("r(e)(?:vi)", true)] {
+            let replace = ReplacePattern::new("hello", &query(pattern, is_regex)).unwrap();
+            assert_eq!(found.replace_string(&replace, false), "hello", "{pattern}");
+        }
+        let replace = ReplacePattern::new("hello$1", &query("r(e)(?:vi)", true)).unwrap();
+        assert_eq!(found.replace_string(&replace, false), "helloe");
+    }
+
+    // The rest is this module's.
+
+    #[test]
+    fn lcut_keeps_the_end_from_a_word() {
+        assert_eq!(lcut("foo bar", 26, "…"), "foo bar");
+        assert_eq!(lcut("   foo", 26, "…"), "foo");
+        let long = "a very long line of text before the match ";
+        let cut = lcut(long, 26, "…");
+        assert!(cut.starts_with('…'), "{cut}");
+        assert!(cut.chars().count() <= 27, "{cut}");
+        assert!(long.ends_with(cut.trim_start_matches('…')), "{cut}");
+    }
+
+    #[test]
+    fn a_preview_shows_a_little_before_and_at_most_250_characters() {
+        let text = format!("{}needle{}", "word ".repeat(20), "x".repeat(400));
+        let start = 100;
+        let found = ResultMatch::new(1, vec![text.clone()], one_line(0, start, start + 6), one_line(0, start, start + 6));
+        let preview = found.preview();
+        assert_eq!(preview.inside, "needle");
+        assert_eq!(preview.full_before, "word ".repeat(20));
+        assert!(preview.before.starts_with('…'));
+        let total = preview.before.chars().count() + preview.inside.len() + preview.after.len();
+        assert_eq!(total, MAX_PREVIEW_CHARS);
+    }
+
+    fn results_in(folder: &str, files: &[(&str, usize)]) -> SearchResults {
+        let mut results = SearchResults::new(Some(PathBuf::from(folder)));
+        for (path, count) in files {
+            let ranges: Vec<TextRange> = (0..*count).map(|at| one_line(at, 0, 1)).collect();
+            let matches = ranges.iter().map(|range| found("x", &[*range])).collect();
+            results.add(raw(&format!("{folder}/{path}"), matches));
+        }
+        results
+    }
+
+    fn describe(results: &SearchResults, rows: &[Row]) -> Vec<String> {
+        rows.iter()
+            .map(|row| {
+                let indent = "  ".repeat(row.depth);
+                match &row.kind {
+                    RowKind::Folder { label, count, .. } => format!("{indent}{label}/ ({count})"),
+                    RowKind::File { file } => format!("{indent}{}", results.files()[*file].name()),
+                    RowKind::Match { index, .. } => format!("{indent}#{index}"),
+                }
+            })
+            .collect()
+    }
+
+    #[test]
+    fn the_list_has_files_with_their_matches() {
+        let results = results_in("/w", &[("src/b.rs", 1), ("a.rs", 2)]);
+        let rows = results.rows(
+            SearchViewMode::List,
+            SearchSortOrder::Default,
+            CollapseResults::AlwaysExpand,
+            &HashMap::new(),
+        );
+        assert_eq!(describe(&results, &rows), ["a.rs", "  #0", "  #1", "b.rs", "  #0"]);
+        let b = &results.files()[0];
+        assert_eq!(results.description(b).as_deref(), Some("src"));
+        assert_eq!(results.description(&results.files()[1]), None);
+    }
+
+    #[test]
+    fn the_tree_has_folders_first_with_lone_folders_shown_as_one() {
+        let results = results_in(
+            "/w",
+            &[("a.rs", 1), ("crates/ui/src/x.rs", 1), ("crates/ui/src/y.rs", 2), ("docs/z.md", 1)],
+        );
+        let rows = results.rows(
+            SearchViewMode::Tree,
+            SearchSortOrder::Default,
+            CollapseResults::AlwaysCollapse,
+            &HashMap::new(),
+        );
+        assert_eq!(
+            describe(&results, &rows),
+            [
+                "crates/ui/src/ (3)",
+                "  x.rs",
+                "  y.rs",
+                "docs/ (1)",
+                "  z.md",
+                "a.rs"
+            ]
+        );
+        assert!(rows[1].collapsed);
+        // A folder collapsed by the user hides what is in it.
+        let mut expanded = HashMap::new();
+        expanded.insert(PathBuf::from("/w/crates/ui/src"), false);
+        let rows = results.rows(
+            SearchViewMode::Tree,
+            SearchSortOrder::Default,
+            CollapseResults::AlwaysCollapse,
+            &expanded,
+        );
+        assert_eq!(describe(&results, &rows), ["crates/ui/src/ (3)", "docs/ (1)", "  z.md", "a.rs"]);
+    }
+
+    #[test]
+    fn auto_collapse_expands_files_with_fewer_than_ten_matches() {
+        let results = results_in("/w", &[("few.rs", 9), ("many.rs", 10)]);
+        let rows = results.rows(
+            SearchViewMode::List,
+            SearchSortOrder::Default,
+            CollapseResults::Auto,
+            &HashMap::new(),
+        );
+        let files: Vec<(String, bool)> = rows
+            .iter()
+            .filter_map(|row| match row.kind {
+                RowKind::File { file } => Some((results.files()[file].name(), row.collapsed)),
+                _ => None,
+            })
+            .collect();
+        assert_eq!(files, [("few.rs".into(), false), ("many.rs".into(), true)]);
+        assert_eq!(rows.len(), 2 + 9);
+    }
+
+    #[test]
+    fn removing_a_folder_takes_its_files() {
+        let mut results = results_in("/w", &[("a/x.rs", 1), ("a/b/y.rs", 1), ("c/z.rs", 1)]);
+        results.remove_folder(Path::new("/w/a"));
+        assert_eq!(results.file_count(), 1);
+        assert!(results.file(Path::new("/w/c/z.rs")).is_some());
+        assert!(results.remove_file(Path::new("/w/c/z.rs")));
+        assert!(results.is_empty());
+    }
+
+    #[test]
+    fn replaced_text_puts_each_replacement_in_its_place() {
+        let text = "foo bar\r\nbar foo\néé foo";
+        let replaced = replaced_text(
+            text,
+            &[
+                (one_line(1, 4, 7), "X".into()),
+                (one_line(0, 0, 3), "Y".into()),
+                (one_line(2, 3, 6), "Z".into()),
+            ],
+        );
+        assert_eq!(replaced, "Y bar\r\nbar X\néé Z");
+        // Over a line break.
+        let replaced = replaced_text("ab\r\ncd", &[(TextRange::new(0, 1, 1, 1), "-".into())]);
+        assert_eq!(replaced, "a-d");
+    }
+
+    #[test]
+    fn a_preview_over_several_lines_shows_its_first() {
+        let mut results = SearchResults::default();
+        results.add(raw(
+            "/a",
+            vec![TextSearchMatch {
+                preview_text: "end\r\nstart y".into(),
+                ranges: vec![RangeLocation {
+                    source: TextRange::new(1, 0, 2, 5),
+                    preview: TextRange::new(0, 0, 1, 5),
+                }],
+            }],
+        ));
+        let found = &results.files()[0].matches[0];
+        assert_eq!(found.text(), "end");
+        assert_eq!(found.match_string(), "end");
+        assert_eq!(found.full_match_text(false), "end\nstart");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`.
Expect: does not compile: 84 errors, such as "cannot find type `SearchResults`", "cannot find function `compare_files`", "cannot find type `ResultMatch`" and "cannot find function `replaced_text`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/explorer/sort.rs b/crates/ui/src/explorer/sort.rs
index 243d134..0ec61d2 100644
--- a/crates/ui/src/explorer/sort.rs
+++ b/crates/ui/src/explorer/sort.rs
@@ -97,7 +97,7 @@ pub fn compare_names(a: &str, b: &str, lexicographic: Lexicographic) -> Ordering
 }
 
 /// `compareFileExtensionsDefault` and the like: the extension, case ignored, then the name.
-fn compare_extensions(a: &str, b: &str, lexicographic: Lexicographic) -> Ordering {
+pub fn compare_extensions(a: &str, b: &str, lexicographic: Lexicographic) -> Ordering {
     let (x, y) = (extension(a), extension(b));
     if lexicographic == Lexicographic::Unicode {
         let (x, y) = (x.to_lowercase(), y.to_lowercase());
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 3843884..8127579 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -33,6 +33,8 @@ mod quick_access;
 mod quick_pick;
 mod sashes;
 mod scroll_test;
+// The Search view uses the results from Task 9 of P24 on; until then they are only tested.
+#[allow(dead_code)]
 mod search_view;
 mod shell;
 mod status_bar;
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index 980d8c0..9fc6866 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -4,6 +4,668 @@
 //! `searchCompare.ts` orders them, and laid out as the rows of the view's list or tree. MIT,
 //! Copyright (c) Microsoft Corporation. No GPUI here: the view draws the rows.
 
+use std::cmp::Ordering;
+use std::collections::{BTreeMap, HashMap};
+use std::path::{Path, PathBuf};
+use std::time::SystemTime;
+
+use search::{FileResult, ReplacePattern, TextRange};
+use settings::{CollapseResults, Lexicographic, SearchSortOrder, SearchViewMode};
+
+use crate::explorer::sort::{compare_extensions, compare_names};
+
+/// `MatchImpl.MAX_PREVIEW_CHARS`.
+const MAX_PREVIEW_CHARS: usize = 250;
+/// How much of the text before a match a row keeps: `lcut(fullBefore, 26, '…')`.
+const BEFORE_CHARS: usize = 26;
+/// `search.collapseResults` `auto`: files with fewer matches than this are expanded.
+const AUTO_EXPAND_LIMIT: usize = 10;
+
+/// A match's line as a row shows it: the text before (cut), the match, and the text after.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Preview {
+    pub before: String,
+    pub full_before: String,
+    pub inside: String,
+    pub after: String,
+}
+
+/// One match: where it is in the file, and the lines of its preview.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct ResultMatch {
+    pub id: u64,
+    /// Where it is in the file.
+    pub range: TextRange,
+    /// The preview's lines, and where the match is in them.
+    preview_lines: Vec<String>,
+    preview_range: TextRange,
+}
+
+impl ResultMatch {
+    /// `new MatchImpl(parent, fullPreviewLines, fullPreviewRange, documentRange)`.
+    pub fn new(
+        id: u64,
+        preview_lines: Vec<String>,
+        preview_range: TextRange,
+        range: TextRange,
+    ) -> Self {
+        Self {
+            id,
+            range,
+            preview_lines,
+            preview_range,
+        }
+    }
+
+    /// `text()`: the line of the preview the match starts on.
+    pub fn text(&self) -> &str {
+        self.preview_lines
+            .get(self.preview_range.start_line)
+            .map_or("", String::as_str)
+    }
+
+    /// Where the match is in [`ResultMatch::text`], in characters: to its end when it goes on
+    /// past the line.
+    fn range_in_text(&self) -> (usize, usize) {
+        let end = if self.preview_range.start_line == self.preview_range.end_line {
+            self.preview_range.end_column
+        } else {
+            self.text().chars().count()
+        };
+        (self.preview_range.start_column, end)
+    }
+
+    /// `getMatchString`.
+    pub fn match_string(&self) -> String {
+        let (start, end) = self.range_in_text();
+        chars(self.text(), start, end)
+    }
+
+    /// `preview()`: up to 26 characters before the match, cut at a word, and at most 250
+    /// characters in all.
+    pub fn preview(&self) -> Preview {
+        let text = self.text();
+        let (start, end) = self.range_in_text();
+        let full_before = chars(text, 0, start);
+        let before = lcut(&full_before, BEFORE_CHARS, "…");
+        let mut left = MAX_PREVIEW_CHARS.saturating_sub(before.chars().count());
+        let inside = chars(&self.match_string(), 0, left);
+        left = left.saturating_sub(inside.chars().count());
+        let after = chars(text, end, end + left);
+        Preview {
+            before,
+            full_before,
+            inside,
+            after,
+        }
+    }
+
+    /// `fullMatchText`: the matched text, over its lines; with `surrounding`, the preview's
+    /// lines whole.
+    pub fn full_match_text(&self, surrounding: bool) -> String {
+        if surrounding {
+            return self.preview_lines.join("\n");
+        }
+        let range = self.preview_range;
+        let last = range
+            .end_line
+            .min(self.preview_lines.len().saturating_sub(1));
+        let mut lines: Vec<String> = self
+            .preview_lines
+            .get(range.start_line..=last)
+            .map(<[String]>::to_vec)
+            .unwrap_or_default();
+        if let Some(line) = lines.last_mut() {
+            *line = chars(line, 0, range.end_column);
+        }
+        if let Some(line) = lines.first_mut() {
+            *line = chars(line, range.start_column, usize::MAX);
+        }
+        lines.join("\n")
+    }
+
+    /// `replaceString`: what the match becomes, worked out on the matched text, without its
+    /// `\r`, then with the lines around it (for a lookahead), and else the pattern as it is.
+    pub fn replace_string(&self, pattern: &ReplacePattern, preserve_case: bool) -> String {
+        let full = self.full_match_text(false);
+        if let Some(replaced) = pattern.replace_string(&full, preserve_case) {
+            return replaced;
+        }
+        let without_cr = full.replace("\r\n", "\n");
+        if without_cr != full
+            && let Some(replaced) = pattern.replace_string(&without_cr, preserve_case)
+        {
+            return replaced;
+        }
+        let surrounding = self.full_match_text(true);
+        if let Some(replaced) = pattern.replace_string(&surrounding, preserve_case) {
+            return replaced;
+        }
+        let without_cr = surrounding.replace("\r\n", "\n");
+        if without_cr != surrounding
+            && let Some(replaced) = pattern.replace_string(&without_cr, preserve_case)
+        {
+            return replaced;
+        }
+        pattern.pattern().to_owned()
+    }
+}
+
+/// The characters `from..to` of `text`, as `substring` takes them.
+fn chars(text: &str, from: usize, to: usize) -> String {
+    text.chars()
+        .skip(from)
+        .take(to.saturating_sub(from))
+        .collect()
+}
+
+/// `strings.lcut`: the end of `text`, at most about `n` characters, starting at a word.
+pub fn lcut(text: &str, n: usize, prefix: &str) -> String {
+    let trimmed = text.trim_start();
+    let chars: Vec<char> = trimmed.chars().collect();
+    if chars.len() < n {
+        return trimmed.to_owned();
+    }
+    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
+    // The word boundaries, as `/\b/g` finds them, one after another from the start.
+    let mut cut = 0;
+    let mut at = 0;
+    while at <= chars.len() {
+        let before = at > 0 && is_word(chars[at - 1]);
+        let after = at < chars.len() && is_word(chars[at]);
+        if before != after {
+            if chars.len() - at < n {
+                break;
+            }
+            cut = at;
+            at += 1;
+        }
+        at += 1;
+    }
+    if cut == 0 {
+        return trimmed.to_owned();
+    }
+    let rest: String = chars[cut..].iter().collect();
+    format!("{prefix}{}", rest.trim_start())
+}
+
+/// A file and its matches, in the order they are in the file.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FileMatches {
+    pub path: PathBuf,
+    pub matches: Vec<ResultMatch>,
+    /// When the file changed last, for `search.sortOrder` `modified`.
+    pub modified: Option<SystemTime>,
+}
+
+impl FileMatches {
+    /// `name()`.
+    pub fn name(&self) -> String {
+        self.path.file_name().map_or_else(
+            || self.path.to_string_lossy().into_owned(),
+            |name| name.to_string_lossy().into_owned(),
+        )
+    }
+
+    pub fn count(&self) -> usize {
+        self.matches.len()
+    }
+}
+
+/// What a row of the view shows.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum RowKind {
+    /// A folder of the tree; `label` is its name, or several names when folders with one folder
+    /// each are shown as one.
+    Folder {
+        path: PathBuf,
+        label: String,
+        count: usize,
+    },
+    /// A file: an index into [`SearchResults::files`].
+    File { file: usize },
+    /// A match: the file's index and the match's.
+    Match { file: usize, index: usize },
+}
+
+/// A row and where it is in the tree.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Row {
+    pub kind: RowKind,
+    pub depth: usize,
+    /// It has rows below it, and they are hidden.
+    pub collapsed: bool,
+}
+
+/// The results of a search.
+#[derive(Debug, Clone, Default)]
+pub struct SearchResults {
+    /// The folder searched: paths are shown below it.
+    pub folder: Option<PathBuf>,
+    files: Vec<FileMatches>,
+    by_path: HashMap<PathBuf, usize>,
+    next_id: u64,
+}
+
+impl SearchResults {
+    pub fn new(folder: Option<PathBuf>) -> Self {
+        Self {
+            folder,
+            ..Self::default()
+        }
+    }
+
+    pub fn files(&self) -> &[FileMatches] {
+        &self.files
+    }
+
+    pub fn file(&self, path: &Path) -> Option<&FileMatches> {
+        self.by_path.get(path).map(|&at| &self.files[at])
+    }
+
+    pub fn file_mut(&mut self, path: &Path) -> Option<&mut FileMatches> {
+        self.by_path.get(path).map(|&at| &mut self.files[at])
+    }
+
+    pub fn is_empty(&self) -> bool {
+        self.files.is_empty()
+    }
+
+    /// How many files have matches.
+    pub fn file_count(&self) -> usize {
+        self.files.len()
+    }
+
+    /// `count()`: how many matches in all.
+    pub fn match_count(&self) -> usize {
+        self.files.iter().map(FileMatches::count).sum()
+    }
+
+    pub fn clear(&mut self) {
+        self.files.clear();
+        self.by_path.clear();
+    }
+
+    /// `add`: a file's matches, as the search found them. Each range of a found line is a match.
+    pub fn add(&mut self, result: FileResult) {
+        let mut matches = Vec::with_capacity(result.count());
+        for found in &result.matches {
+            let lines: Vec<String> = found
+                .preview_text
+                .split('\n')
+                .map(|line| line.trim_end_matches('\r').to_owned())
+                .collect();
+            for location in &found.ranges {
+                self.next_id += 1;
+                matches.push(ResultMatch::new(
+                    self.next_id,
+                    lines.clone(),
+                    location.preview,
+                    location.source,
+                ));
+            }
+        }
+        if matches.is_empty() {
+            return;
+        }
+        matches.sort_by(|a, b| compare_ranges(&a.range, &b.range));
+        match self.by_path.get(&result.path) {
+            Some(&at) => {
+                let file = &mut self.files[at];
+                file.matches.extend(matches);
+                file.matches
+                    .sort_by(|a, b| compare_ranges(&a.range, &b.range));
+            }
+            None => {
+                self.by_path.insert(result.path.clone(), self.files.len());
+                self.files.push(FileMatches {
+                    path: result.path,
+                    matches,
+                    modified: None,
+                });
+            }
+        }
+    }
+
+    /// Takes a match out; a file left with none goes too. Returns whether it was there.
+    pub fn remove_match(&mut self, path: &Path, id: u64) -> bool {
+        let Some(&at) = self.by_path.get(path) else {
+            return false;
+        };
+        let file = &mut self.files[at];
+        let before = file.matches.len();
+        file.matches.retain(|found| found.id != id);
+        let removed = file.matches.len() != before;
+        if file.matches.is_empty() {
+            self.remove_file(path);
+        }
+        removed
+    }
+
+    /// Takes a file out with its matches.
+    pub fn remove_file(&mut self, path: &Path) -> bool {
+        let Some(at) = self.by_path.remove(path) else {
+            return false;
+        };
+        self.files.remove(at);
+        for index in self.by_path.values_mut() {
+            if *index > at {
+                *index -= 1;
+            }
+        }
+        true
+    }
+
+    /// Takes out every file in or below `folder`.
+    pub fn remove_folder(&mut self, folder: &Path) {
+        let paths: Vec<PathBuf> = self
+            .files
+            .iter()
+            .filter(|file| file.path.starts_with(folder))
+            .map(|file| file.path.clone())
+            .collect();
+        for path in paths {
+            self.remove_file(&path);
+        }
+    }
+
+    /// The files' indexes in the order of `search.sortOrder`.
+    pub fn sorted(&self, order: SearchSortOrder) -> Vec<usize> {
+        let mut indexes: Vec<usize> = (0..self.files.len()).collect();
+        indexes.sort_by(|&a, &b| compare_files(&self.files[a], &self.files[b], order));
+        indexes
+    }
+
+    /// The folder below the searched folder that a file is in, `None` for one directly in it or
+    /// outside it (the other files).
+    fn relative_folder(&self, path: &Path) -> Option<PathBuf> {
+        let folder = self.folder.as_ref()?;
+        let relative = path.strip_prefix(folder).ok()?;
+        relative
+            .parent()
+            .filter(|parent| !parent.as_os_str().is_empty())
+            .map(Path::to_owned)
+    }
+
+    /// The folder a file's row is shown under in the list: below the searched folder, `/`
+    /// between the names.
+    pub fn description(&self, file: &FileMatches) -> Option<String> {
+        match &self.folder {
+            Some(folder) if file.path.starts_with(folder) => self
+                .relative_folder(&file.path)
+                .map(|relative| relative.to_string_lossy().replace('\\', "/")),
+            // A file outside the folder shows where it is.
+            _ => file
+                .path
+                .parent()
+                .map(|parent| parent.to_string_lossy().into_owned()),
+        }
+    }
+
+    /// The rows of the view. `expanded` holds what the user expanded (`true`) or collapsed
+    /// (`false`); the rest follows `search.collapseResults`, folders expanded.
+    pub fn rows(
+        &self,
+        mode: SearchViewMode,
+        order: SearchSortOrder,
+        collapse: CollapseResults,
+        expanded: &HashMap<PathBuf, bool>,
+    ) -> Vec<Row> {
+        let mut rows = Vec::new();
+        let sorted = self.sorted(order);
+        let is_expanded = |file: &FileMatches| {
+            expanded.get(&file.path).copied().unwrap_or(match collapse {
+                CollapseResults::AlwaysExpand => true,
+                CollapseResults::AlwaysCollapse => false,
+                CollapseResults::Auto => file.count() < AUTO_EXPAND_LIMIT,
+            })
+        };
+        let push_file = |rows: &mut Vec<Row>, index: usize, depth: usize| {
+            let file = &self.files[index];
+            let open = is_expanded(file);
+            rows.push(Row {
+                kind: RowKind::File { file: index },
+                depth,
+                collapsed: !open,
+            });
+            if open {
+                for at in 0..file.matches.len() {
+                    rows.push(Row {
+                        kind: RowKind::Match {
+                            file: index,
+                            index: at,
+                        },
+                        depth: depth + 1,
+                        collapsed: false,
+                    });
+                }
+            }
+        };
+        match mode {
+            SearchViewMode::List => {
+                for index in sorted {
+                    push_file(&mut rows, index, 0);
+                }
+            }
+            SearchViewMode::Tree => {
+                let mut tree = Folder::default();
+                for &index in &sorted {
+                    let file = &self.files[index];
+                    let parts: Vec<String> = self
+                        .relative_folder(&file.path)
+                        .map(|relative| {
+                            relative
+                                .components()
+                                .map(|part| part.as_os_str().to_string_lossy().into_owned())
+                                .collect()
+                        })
+                        .unwrap_or_default();
+                    tree.insert(&parts, index, file.count());
+                }
+                let base = self.folder.clone().unwrap_or_default();
+                self.push_folder(&tree, &base, 0, order, expanded, &mut rows, &push_file);
+            }
+        }
+        rows
+    }
+
+    #[allow(clippy::too_many_arguments)]
+    fn push_folder(
+        &self,
+        folder: &Folder,
+        path: &Path,
+        depth: usize,
+        order: SearchSortOrder,
+        expanded: &HashMap<PathBuf, bool>,
+        rows: &mut Vec<Row>,
+        push_file: &dyn Fn(&mut Vec<Row>, usize, usize),
+    ) {
+        // Folders before files, as `searchMatchComparer` has them.
+        let mut names: Vec<&String> = folder.folders.keys().collect();
+        names.sort_by(|a, b| match order {
+            SearchSortOrder::CountDescending => {
+                folder.folders[*b].count.cmp(&folder.folders[*a].count)
+            }
+            SearchSortOrder::CountAscending => {
+                folder.folders[*a].count.cmp(&folder.folders[*b].count)
+            }
+            SearchSortOrder::Type => compare_extensions(a, b, Lexicographic::Default),
+            _ => compare_names(a, b, Lexicographic::Default),
+        });
+        for name in names {
+            // Folders with one folder in them and no files are shown as one: the compressed tree.
+            let mut child = &folder.folders[name];
+            let mut label = name.clone();
+            let mut child_path = path.join(name);
+            while child.files.is_empty() && child.folders.len() == 1 {
+                let (next_name, next) = child
+                    .folders
+                    .iter()
+                    .next()
+                    .unwrap_or_else(|| unreachable!());
+                label = format!("{label}/{next_name}");
+                child_path = child_path.join(next_name);
+                child = next;
+            }
+            let open = expanded.get(&child_path).copied().unwrap_or(true);
+            rows.push(Row {
+                kind: RowKind::Folder {
+                    path: child_path.clone(),
+                    label,
+                    count: child.count,
+                },
+                depth,
+                collapsed: !open,
+            });
+            if open {
+                self.push_folder(
+                    child,
+                    &child_path,
+                    depth + 1,
+                    order,
+                    expanded,
+                    rows,
+                    push_file,
+                );
+            }
+        }
+        for &index in &folder.files {
+            push_file(rows, index, depth);
+        }
+    }
+}
+
+/// A folder of the tree being laid out: its folders by name and its files in order.
+#[derive(Default)]
+struct Folder {
+    folders: BTreeMap<String, Folder>,
+    files: Vec<usize>,
+    count: usize,
+}
+
+impl Folder {
+    fn insert(&mut self, parts: &[String], file: usize, count: usize) {
+        self.count += count;
+        match parts.split_first() {
+            None => self.files.push(file),
+            Some((first, rest)) => self
+                .folders
+                .entry(first.clone())
+                .or_default()
+                .insert(rest, file, count),
+        }
+    }
+}
+
+/// `Range.compareRangesUsingStarts`.
+fn compare_ranges(a: &TextRange, b: &TextRange) -> Ordering {
+    (a.start_line, a.start_column, a.end_line, a.end_column).cmp(&(
+        b.start_line,
+        b.start_column,
+        b.end_line,
+        b.end_column,
+    ))
+}
+
+/// `searchMatchComparer` for two files.
+pub fn compare_files(a: &FileMatches, b: &FileMatches, order: SearchSortOrder) -> Ordering {
+    let by_path = || {
+        compare_paths(&a.path, &b.path)
+            .then_with(|| compare_names(&a.name(), &b.name(), Lexicographic::Default))
+    };
+    match order {
+        SearchSortOrder::CountDescending => b.count().cmp(&a.count()),
+        SearchSortOrder::CountAscending => a.count().cmp(&b.count()),
+        SearchSortOrder::Type => compare_extensions(&a.name(), &b.name(), Lexicographic::Default),
+        SearchSortOrder::FileNames => compare_names(&a.name(), &b.name(), Lexicographic::Default),
+        SearchSortOrder::Modified => match (a.modified, b.modified) {
+            (Some(x), Some(y)) => y.cmp(&x),
+            _ => by_path(),
+        },
+        SearchSortOrder::Default => by_path(),
+    }
+}
+
+/// `comparePaths`: folder by folder, a file before the files of a folder below.
+pub fn compare_paths(a: &Path, b: &Path) -> Ordering {
+    let a: Vec<String> = a
+        .components()
+        .map(|part| part.as_os_str().to_string_lossy().into_owned())
+        .collect();
+    let b: Vec<String> = b
+        .components()
+        .map(|part| part.as_os_str().to_string_lossy().into_owned())
+        .collect();
+    let mut i = 0;
+    loop {
+        let (end_a, end_b) = (i + 1 >= a.len(), i + 1 >= b.len());
+        match (end_a, end_b) {
+            (true, true) => {
+                return compare_names(
+                    a.get(i).map_or("", String::as_str),
+                    b.get(i).map_or("", String::as_str),
+                    Lexicographic::Default,
+                );
+            }
+            (true, false) => return Ordering::Less,
+            (false, true) => return Ordering::Greater,
+            (false, false) => {}
+        }
+        let by_name = compare_names(&a[i], &b[i], Lexicographic::Default);
+        if by_name != Ordering::Equal {
+            return by_name;
+        }
+        i += 1;
+    }
+}
+
+/// The text with the matches replaced: `ranges` with what each becomes, in any order. Lines
+/// end at `\n`; a column counts characters before any `\r`.
+pub fn replaced_text(text: &str, replacements: &[(TextRange, String)]) -> String {
+    // Where each line starts.
+    let mut starts = vec![0];
+    for (at, _) in text.match_indices('\n') {
+        starts.push(at + 1);
+    }
+    let offset = |line: usize, column: usize| -> usize {
+        let Some(&start) = starts.get(line) else {
+            return text.len();
+        };
+        let end = starts.get(line + 1).map_or(text.len(), |next| next - 1);
+        start + column_bytes(text[start..end].trim_end_matches('\r'), column)
+    };
+    let mut edits: Vec<(usize, usize, &str)> = replacements
+        .iter()
+        .map(|(range, with)| {
+            (
+                offset(range.start_line, range.start_column),
+                offset(range.end_line, range.end_column),
+                with.as_str(),
+            )
+        })
+        .collect();
+    edits.sort_by_key(|edit| edit.0);
+    let mut out = String::with_capacity(text.len());
+    let mut at = 0;
+    for (start, end, with) in edits {
+        if start < at {
+            continue;
+        }
+        out.push_str(&text[at..start]);
+        out.push_str(with);
+        at = end.max(start);
+    }
+    out.push_str(&text[at..]);
+    out
+}
+
+/// The byte length of the first `column` characters of a line, or all of it.
+fn column_bytes(line: &str, column: usize) -> usize {
+    line.char_indices()
+        .nth(column)
+        .map_or(line.len(), |(at, _)| at)
+}
+
 #[cfg(test)]
 mod tests {
     use search::{RangeLocation, TextSearchMatch};
@@ -31,7 +693,12 @@ mod tests {
 
     #[test]
     fn line_match() {
-        let found = ResultMatch::new(1, vec!["0 foo bar".into()], one_line(0, 2, 5), one_line(1, 0, 5));
+        let found = ResultMatch::new(
+            1,
+            vec!["0 foo bar".into()],
+            one_line(0, 2, 5),
+            one_line(1, 0, 5),
+        );
         assert_eq!(found.text(), "0 foo bar");
         assert_eq!(found.range, one_line(1, 0, 5));
         assert_eq!(found.full_match_text(false), "foo");
@@ -41,7 +708,10 @@ mod tests {
     #[test]
     fn line_match_remove() {
         let mut results = SearchResults::default();
-        results.add(raw("/folder/file.txt", vec![found("foo bar", &[one_line(1, 0, 3)])]));
+        results.add(raw(
+            "/folder/file.txt",
+            vec![found("foo bar", &[one_line(1, 0, 3)])],
+        ));
         let id = results.files()[0].matches[0].id;
         assert!(results.remove_match(Path::new("/folder/file.txt"), id));
         assert!(results.is_empty());
@@ -82,7 +752,13 @@ mod tests {
     #[test]
     fn a_line_with_two_matches_is_two_matches() {
         let mut results = SearchResults::default();
-        results.add(raw("/a", vec![found("foo bar foo", &[one_line(0, 0, 3), one_line(0, 8, 11)])]));
+        results.add(raw(
+            "/a",
+            vec![found(
+                "foo bar foo",
+                &[one_line(0, 0, 3), one_line(0, 8, 11)],
+            )],
+        ));
         let matches = &results.files()[0].matches;
         assert_eq!(matches.len(), 2);
         assert_eq!(matches[1].match_string(), "foo");
@@ -102,16 +778,35 @@ mod tests {
     #[test]
     fn files_compare_by_path_then_by_the_sort_order() {
         let default = SearchSortOrder::Default;
-        assert_eq!(compare_files(&file("/foo"), &file("/with/path"), default), Ordering::Less);
-        assert_eq!(compare_files(&file("/with/path"), &file("/foo"), default), Ordering::Greater);
-        assert_eq!(compare_files(&file("/foo"), &file("/foo"), default), Ordering::Equal);
-        assert_eq!(compare_files(&file("/with/path"), &file("/with/path/foo"), default), Ordering::Less);
+        assert_eq!(
+            compare_files(&file("/foo"), &file("/with/path"), default),
+            Ordering::Less
+        );
+        assert_eq!(
+            compare_files(&file("/with/path"), &file("/foo"), default),
+            Ordering::Greater
+        );
+        assert_eq!(
+            compare_files(&file("/foo"), &file("/foo"), default),
+            Ordering::Equal
+        );
+        assert_eq!(
+            compare_files(&file("/with/path"), &file("/with/path/foo"), default),
+            Ordering::Less
+        );
         let foo10 = file("/with/path/foo10");
         let foo1 = file("/with/path2/foo1");
         assert_eq!(compare_files(&foo10, &foo1, default), Ordering::Less);
-        assert_eq!(compare_files(&foo10, &foo1, SearchSortOrder::FileNames), Ordering::Greater);
         assert_eq!(
-            compare_files(&file("/with/path/bar.a"), &file("/with/path/bar.b"), SearchSortOrder::Type),
+            compare_files(&foo10, &foo1, SearchSortOrder::FileNames),
+            Ordering::Greater
+        );
+        assert_eq!(
+            compare_files(
+                &file("/with/path/bar.a"),
+                &file("/with/path/bar.b"),
+                SearchSortOrder::Type
+            ),
             Ordering::Less
         );
     }
@@ -120,12 +815,16 @@ mod tests {
     fn files_compare_by_count_and_by_time() {
         let mut results = SearchResults::default();
         results.add(raw("/a", vec![found("x", &[one_line(0, 0, 1)])]));
-        results.add(raw("/b", vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])]));
+        results.add(raw(
+            "/b",
+            vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])],
+        ));
         assert_eq!(results.sorted(SearchSortOrder::CountDescending), [1, 0]);
         assert_eq!(results.sorted(SearchSortOrder::CountAscending), [0, 1]);
         let now = SystemTime::now();
         results.file_mut(Path::new("/a")).unwrap().modified = Some(now);
-        results.file_mut(Path::new("/b")).unwrap().modified = Some(now - std::time::Duration::from_secs(5));
+        results.file_mut(Path::new("/b")).unwrap().modified =
+            Some(now - std::time::Duration::from_secs(5));
         assert_eq!(results.sorted(SearchSortOrder::Modified), [0, 1]);
     }
 
@@ -133,13 +832,23 @@ mod tests {
 
     #[test]
     fn the_replace_string_comes_from_the_matched_text() {
-        let found = ResultMatch::new(1, vec!["preview 1".into()], one_line(0, 1, 4), one_line(1, 1, 4));
+        let found = ResultMatch::new(
+            1,
+            vec!["preview 1".into()],
+            one_line(0, 1, 4),
+            one_line(1, 1, 4),
+        );
         let query = |pattern: &str, is_regex: bool| search::TextQuery {
             pattern: pattern.into(),
             is_regex,
             ..Default::default()
         };
-        for (pattern, is_regex) in [("re", false), ("re", true), ("re(?:vi)", true), ("r(e)(?:vi)", true)] {
+        for (pattern, is_regex) in [
+            ("re", false),
+            ("re", true),
+            ("re(?:vi)", true),
+            ("r(e)(?:vi)", true),
+        ] {
             let replace = ReplacePattern::new("hello", &query(pattern, is_regex)).unwrap();
             assert_eq!(found.replace_string(&replace, false), "hello", "{pattern}");
         }
@@ -164,7 +873,12 @@ mod tests {
     fn a_preview_shows_a_little_before_and_at_most_250_characters() {
         let text = format!("{}needle{}", "word ".repeat(20), "x".repeat(400));
         let start = 100;
-        let found = ResultMatch::new(1, vec![text.clone()], one_line(0, start, start + 6), one_line(0, start, start + 6));
+        let found = ResultMatch::new(
+            1,
+            vec![text.clone()],
+            one_line(0, start, start + 6),
+            one_line(0, start, start + 6),
+        );
         let preview = found.preview();
         assert_eq!(preview.inside, "needle");
         assert_eq!(preview.full_before, "word ".repeat(20));
@@ -205,7 +919,10 @@ mod tests {
             CollapseResults::AlwaysExpand,
             &HashMap::new(),
         );
-        assert_eq!(describe(&results, &rows), ["a.rs", "  #0", "  #1", "b.rs", "  #0"]);
+        assert_eq!(
+            describe(&results, &rows),
+            ["a.rs", "  #0", "  #1", "b.rs", "  #0"]
+        );
         let b = &results.files()[0];
         assert_eq!(results.description(b).as_deref(), Some("src"));
         assert_eq!(results.description(&results.files()[1]), None);
@@ -215,7 +932,12 @@ mod tests {
     fn the_tree_has_folders_first_with_lone_folders_shown_as_one() {
         let results = results_in(
             "/w",
-            &[("a.rs", 1), ("crates/ui/src/x.rs", 1), ("crates/ui/src/y.rs", 2), ("docs/z.md", 1)],
+            &[
+                ("a.rs", 1),
+                ("crates/ui/src/x.rs", 1),
+                ("crates/ui/src/y.rs", 2),
+                ("docs/z.md", 1),
+            ],
         );
         let rows = results.rows(
             SearchViewMode::Tree,
@@ -244,7 +966,10 @@ mod tests {
             CollapseResults::AlwaysCollapse,
             &expanded,
         );
-        assert_eq!(describe(&results, &rows), ["crates/ui/src/ (3)", "docs/ (1)", "  z.md", "a.rs"]);
+        assert_eq!(
+            describe(&results, &rows),
+            ["crates/ui/src/ (3)", "docs/ (1)", "  z.md", "a.rs"]
+        );
     }
 
     #[test]
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the search results keep files and matches in VS Code's order
```

---

### Task 7: The Search view opens from the activity bar, Ctrl+Shift+F and Ctrl+Shift+H

Commits on `wip/p24-plan`: `429f833` (test(ui): the Search view opens from the activity bar, Ctrl+Shift+F and Ctrl+Shift+H) and `2050fbf` (feat(ui): the Search view opens from the activity bar, Ctrl+Shift+F and Ctrl+Shift+H).

**Files:**
- Modify: `crates/editor/src/multi_cursor.rs`, `crates/editor/tests/multi_cursor.rs`, `crates/settings/src/default_keybindings.json`, `crates/state/src/layout.rs`, `crates/state/src/lib.rs`, `crates/ui/src/activity_bar.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/workbench_layout.rs`
- Test: `crates/editor/tests/multi_cursor.rs`, `crates/state/src/layout.rs`, `crates/ui/src/search_view.rs`

**Interfaces:**
- Consumes: The side bar and activity bar of P9; `state::LayoutState`.
- Produces: in `crates/editor/src/multi_cursor.rs`: `Editor::search_seed()`; in `crates/state/src/layout.rs`: `enum SideBarView`; in `crates/ui/src/icons.rs`: `const SEARCH`, `const CHEVRON_RIGHT`, `const CHEVRON_DOWN`; in `crates/ui/src/search_view.rs`: `struct SearchView`, `SearchView::new()`, `SearchView::toggle_replace()`, `SearchView::set_query()`, `SearchView::focus_input()`, `Shell::show_search()`, `Shell::find_in_files()`, `Shell::replace_in_files()`, `Shell::click_search_item()`; in `crates/ui/src/workbench_layout.rs`: `Shell::focus_side_bar()`, `Shell::show_side_bar_view()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/editor/tests/multi_cursor.rs b/crates/editor/tests/multi_cursor.rs
index 5e8af50..9a4f725 100644
--- a/crates/editor/tests/multi_cursor.rs
+++ b/crates/editor/tests/multi_cursor.rs
@@ -153,3 +153,19 @@ fn a_move_ends_the_search() {
     // Now it is a selection, so it need not be a whole word.
     next(&mut editor, &[&[sel(1, 3, 1, 1), sel(1, 4, 1, 6)]]);
 }
+
+/// `getSelectionTextFromEditor` of VS Code's `searchView.ts`: what Ctrl+Shift+F puts in the
+/// Search view.
+#[test]
+fn the_search_view_takes_the_selection_or_the_word_at_the_cursor() {
+    let mut editor = open(&["abc pizza", "abc house"]);
+    editor.set_selections(&[cur(1, 6)]);
+    assert_eq!(editor.search_seed(true).as_deref(), Some("pizza"));
+    assert_eq!(editor.search_seed(false), None);
+    editor.set_selections(&[sel(1, 5, 2, 4)]);
+    assert_eq!(editor.search_seed(false).as_deref(), Some("pizza\nabc"));
+    let mut options = editor.options().clone();
+    options.find.seed_search_string_from_selection = editor::SeedSearchString::Never;
+    editor.set_options(options);
+    assert_eq!(editor.search_seed(true), None);
+}
diff --git a/crates/state/src/layout.rs b/crates/state/src/layout.rs
index aa86f8d..9bf31ad 100644
--- a/crates/state/src/layout.rs
+++ b/crates/state/src/layout.rs
@@ -57,6 +57,7 @@ mod tests {
         let state = LayoutState {
             side_bar_hidden: true,
             side_bar_width: Some(250.0),
+            side_bar_view: SideBarView::Search,
             panel_hidden: false,
             panel_position: Some(PanelPosition::Right),
             panel_height: Some(200.0),
@@ -65,6 +66,7 @@ mod tests {
         };
         let json = serde_json::to_string(&state).unwrap();
         assert!(json.contains(r#""panel_position":"right""#), "{json}");
+        assert!(json.contains(r#""side_bar_view":"search""#), "{json}");
         assert_eq!(serde_json::from_str::<LayoutState>(&json).unwrap(), state);
     }
 
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 5b5707b..b264680 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -1,4 +1,227 @@
-//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts`. Its results are
-//! [`results::SearchResults`].
+//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts` and `searchWidget.ts`
+//! (`src/vs/workbench/contrib/search/browser/`, MIT, Copyright (c) Microsoft Corporation), and
+//! the commands that open it: `workbench.view.search`, `workbench.action.findInFiles`
+//! (Ctrl+Shift+F) and `workbench.action.replaceInFiles` (Ctrl+Shift+H). Sizes from
+//! `media/searchview.css`: the widget 2 px from the left and 12 px from the right with 6 px above
+//! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
+//! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
+// The view shows the results from the results tree on; until then they are only tested.
+#[allow(dead_code)]
 pub mod results;
+
+#[cfg(test)]
+mod tests {
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
+    use state::StateStore;
+
+    use super::*;
+    use crate::keymap;
+
+    fn start(
+        cx: &mut TestAppContext,
+        store: Option<Rc<StateStore>>,
+    ) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn click(name: &'static str, cx: &mut VisualTestContext) {
+        let bounds = cx
+            .debug_bounds(name)
+            .unwrap_or_else(|| panic!("no element {name}"));
+        cx.simulate_click(bounds.center(), Modifiers::none());
+        cx.run_until_parked();
+    }
+
+    fn shown(name: &'static str, cx: &mut VisualTestContext) -> bool {
+        cx.debug_bounds(name).is_some()
+    }
+
+    /// The search input's text, and whether the search input and the replace input have the
+    /// keyboard.
+    fn inputs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool, bool) {
+        cx.update(|window, cx| {
+            let view = shell.read(cx).search_view.read(cx);
+            (
+                view.query.read(cx).text(),
+                view.query.read(cx).is_focused(window),
+                view.replace.read(cx).is_focused(window),
+            )
+        })
+    }
+
+    /// A new file with `text` typed in it.
+    fn type_file(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
+        run(shell, "workbench.action.files.newUntitledFile", cx);
+        cx.simulate_input(text);
+        cx.run_until_parked();
+    }
+
+    #[gpui::test]
+    fn the_search_item_is_below_the_explorer_item(cx: &mut TestAppContext) {
+        let (_shell, cx) = start(cx, None);
+        let search = cx.debug_bounds("activity-search").unwrap();
+        assert_eq!(search.origin.y, px(35.0 + 48.0));
+        assert_eq!(search.size, size(px(48.0), px(48.0)));
+        assert!(!shown("activity-search-indicator", cx));
+    }
+
+    #[gpui::test]
+    fn the_search_item_shows_the_search_view_and_hides_it(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        click("activity-search", cx);
+        assert!(shown("search-view", cx));
+        assert!(shown("activity-search-indicator", cx));
+        assert!(!shown("activity-explorer-indicator", cx));
+        assert!(inputs(&shell, cx).1);
+        click("activity-search", cx);
+        assert!(!shown("side-bar", cx));
+        click("activity-search", cx);
+        assert!(shown("search-view", cx));
+        // The Explorer item switches back without hiding the side bar.
+        click("activity-explorer", cx);
+        assert!(shown("side-bar", cx));
+        assert!(!shown("search-view", cx));
+        assert!(shown("activity-explorer-indicator", cx));
+    }
+
+    #[gpui::test]
+    fn ctrl_shift_f_puts_the_selected_text_in_the_search_input(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        type_file(&shell, "let pizza = 1;", cx);
+        cx.simulate_keystrokes("shift-home");
+        cx.simulate_keystrokes("ctrl-shift-f");
+        cx.run_until_parked();
+        assert!(shown("search-view", cx));
+        assert!(!shown("search-replace-input", cx));
+        assert_eq!(inputs(&shell, cx), ("let pizza = 1;".into(), true, false));
+        // Again from the Search view, it keeps what is there.
+        cx.simulate_keystrokes("ctrl-shift-f");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx).0, "let pizza = 1;");
+    }
+
+    #[gpui::test]
+    fn the_word_at_the_cursor_only_with_seed_with_nearest_word(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        type_file(&shell, "let pizza", cx);
+        run(&shell, "workbench.action.findInFiles", cx);
+        assert_eq!(inputs(&shell, cx).0, "");
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, _| {
+                shell.settings.search.seed_with_nearest_word = true
+            })
+        });
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
+        run(&shell, "workbench.action.findInFiles", cx);
+        assert_eq!(inputs(&shell, cx).0, "pizza");
+        // Replace in Files takes only a selection.
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell
+                    .search_view
+                    .update(cx, |view, cx| view.set_query("", cx))
+            })
+        });
+        run(&shell, "workbench.action.replaceInFiles", cx);
+        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
+    }
+
+    #[gpui::test]
+    fn ctrl_shift_h_shows_the_replace_input(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        type_file(&shell, "foo bar", cx);
+        cx.simulate_keystrokes("ctrl-shift-h");
+        cx.run_until_parked();
+        assert!(shown("search-replace-input", cx));
+        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
+        // With text from the editor, the replace input takes the keyboard.
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
+        cx.simulate_keystrokes("shift-home");
+        cx.simulate_keystrokes("ctrl-shift-h");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx), ("foo bar".into(), false, true));
+        // Find in Files hides it again.
+        cx.simulate_keystrokes("ctrl-shift-f");
+        cx.run_until_parked();
+        assert!(!shown("search-replace-input", cx));
+    }
+
+    #[gpui::test]
+    fn a_regular_expression_gets_the_text_escaped(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        type_file(&shell, "a.b(c)", cx);
+        cx.simulate_keystrokes("shift-home");
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, _| view.is_regex = true)
+            })
+        });
+        run(&shell, "workbench.action.findInFiles", cx);
+        assert_eq!(inputs(&shell, cx).0, r"a\.b\(c\)");
+    }
+
+    #[gpui::test]
+    fn the_button_at_the_left_shows_and_hides_the_replace_input(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.view.search", cx);
+        let button = cx.debug_bounds("search-toggle-replace").unwrap();
+        let input = cx.debug_bounds("search-input").unwrap();
+        assert_eq!(button.size.width, px(16.0));
+        assert_eq!(input.origin.x - button.origin.x, px(18.0));
+        click("search-toggle-replace", cx);
+        let replace = cx.debug_bounds("search-replace-input").unwrap();
+        assert_eq!(replace.origin.y, input.origin.y + px(26.0 + 6.0));
+        click("search-toggle-replace", cx);
+        assert!(!shown("search-replace-input", cx));
+    }
+
+    #[gpui::test]
+    fn ctrl_b_and_ctrl_0_bring_back_the_search_view(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.view.search", cx);
+        cx.simulate_keystrokes("ctrl-b");
+        cx.run_until_parked();
+        assert!(!shown("side-bar", cx));
+        cx.simulate_keystrokes("ctrl-b");
+        cx.run_until_parked();
+        assert!(shown("search-view", cx));
+        assert!(inputs(&shell, cx).1);
+        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
+        cx.simulate_keystrokes("ctrl-0");
+        cx.run_until_parked();
+        assert!(shown("search-view", cx));
+        cx.simulate_keystrokes("ctrl-shift-e");
+        cx.run_until_parked();
+        assert!(!shown("search-view", cx));
+    }
+
+    #[gpui::test]
+    fn the_search_view_shows_again_after_a_restart(cx: &mut TestAppContext) {
+        let dir = tempfile::tempdir().unwrap();
+        let store = Rc::new(StateStore::open(dir.path()).unwrap());
+        let (shell, window) = start(cx, Some(store.clone()));
+        run(&shell, "workbench.view.search", window);
+        assert_eq!(
+            store.load_layout().unwrap().side_bar_view,
+            SideBarView::Search
+        );
+        let (_shell, window) = start(cx, Some(store));
+        assert!(shown("search-view", window));
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`, then `cargo test -p state`.
Expect: does not compile: 11 errors, such as "cannot find type `Shell`" (the test module's imports), "cannot find type `SideBarView`" and "no field `side_bar_view` on type `LayoutState`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/editor/src/multi_cursor.rs b/crates/editor/src/multi_cursor.rs
index 78524cb..148e324 100644
--- a/crates/editor/src/multi_cursor.rs
+++ b/crates/editor/src/multi_cursor.rs
@@ -4,6 +4,7 @@
 use buffer::{Eol, Position, Range, Selection, TextBuffer, normalize};
 
 use crate::Editor;
+use crate::SeedSearchString;
 use crate::columns::byte_at;
 use crate::cursor::Cursor;
 use crate::motion::vertical;
@@ -186,6 +187,26 @@ impl Editor {
         })
     }
 
+    /// What the Search view takes from the editor, as `getSelectionTextFromEditor` of VS Code's
+    /// `searchView.ts` takes it: the selected text, over its lines, or with `allow_word` the
+    /// word at a cursor without a selection. Nothing when
+    /// `editor.find.seedSearchStringFromSelection` is `never`.
+    pub fn search_seed(&self, allow_word: bool) -> Option<String> {
+        if self.options().find.seed_search_string_from_selection == SeedSearchString::Never {
+            return None;
+        }
+        let primary = self.primary();
+        let range = if primary.range().is_empty() {
+            if !allow_word {
+                return None;
+            }
+            self.word_at(primary)?.range()
+        } else {
+            primary.range()
+        };
+        Some(self.text_with_lf(range))
+    }
+
     /// The same text is the same here, whatever its line endings are.
     fn text_with_lf(&self, range: Range) -> String {
         normalize(&self.buffer().text_in_range(range), Eol::Lf).into_owned()
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 47e8e06..1f93926 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -195,6 +195,8 @@
     { "key": "ctrl+,", "command": "workbench.action.openSettings" },
     { "key": "ctrl+b", "command": "workbench.action.toggleSidebarVisibility" },
     { "key": "ctrl+shift+e", "command": "workbench.view.explorer" },
+    { "key": "ctrl+shift+f", "command": "workbench.action.findInFiles" },
+    { "key": "ctrl+shift+h", "command": "workbench.action.replaceInFiles" },
     { "key": "ctrl+k e", "command": "workbench.files.action.focusOpenEditorsView" },
     { "key": "ctrl+0", "command": "workbench.action.focusSideBar" },
     { "key": "ctrl+j", "command": "workbench.action.togglePanel" },
diff --git a/crates/state/src/layout.rs b/crates/state/src/layout.rs
index 9bf31ad..8def352 100644
--- a/crates/state/src/layout.rs
+++ b/crates/state/src/layout.rs
@@ -1,8 +1,9 @@
-//! What the window's layout keeps between runs: which parts show, their sizes, and where the panel
-//! is. Follows the layout state keys of VS Code 1.150.0's `src/vs/workbench/browser/layout.ts`
-//! (`LayoutStateKeys`): `sideBar.hidden`, `sideBar.size`, `panel.hidden`, `panel.position`,
-//! `panel.size`, `panel.lastNonMaximizedHeight` and `Width`, `panel.wasLastMaximized`. VS Code
-//! keeps most of them per workspace; there are no workspaces before P21, so this app keeps one set.
+//! What the window's layout keeps between runs: which parts show, their sizes, where the panel
+//! is, and which view the side bar shows. Follows the layout state keys of VS Code 1.150.0's
+//! `src/vs/workbench/browser/layout.ts` (`LayoutStateKeys`): `sideBar.hidden`, `sideBar.size`,
+//! `panel.hidden`, `panel.position`, `panel.size`, `panel.lastNonMaximizedHeight` and `Width`,
+//! `panel.wasLastMaximized`. VS Code keeps most of them per workspace; there are no workspaces
+//! before P21, so this app keeps one set.
 
 use serde::{Deserialize, Serialize};
 
@@ -16,6 +17,15 @@ pub enum PanelPosition {
     Right,
 }
 
+/// Which view the side bar shows: VS Code's `workbench.sidebar.activeviewletid`.
+#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(rename_all = "lowercase")]
+pub enum SideBarView {
+    #[default]
+    Explorer,
+    Search,
+}
+
 /// Sizes in logical pixels: the size of a part's cell, its gaps included. `None` is a size never
 /// set, which takes VS Code's default for the window.
 #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
@@ -23,6 +33,7 @@ pub enum PanelPosition {
 pub struct LayoutState {
     pub side_bar_hidden: bool,
     pub side_bar_width: Option<f32>,
+    pub side_bar_view: SideBarView,
     pub panel_hidden: bool,
     /// `None` until a command moves the panel: `workbench.panel.defaultLocation` decides then.
     pub panel_position: Option<PanelPosition>,
@@ -39,6 +50,7 @@ impl Default for LayoutState {
         Self {
             side_bar_hidden: false,
             side_bar_width: None,
+            side_bar_view: SideBarView::Explorer,
             panel_hidden: true,
             panel_position: None,
             panel_height: None,
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index c9a3dde..833155f 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -15,7 +15,7 @@ pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
 pub use editors::{
     EditorState, EditorsState, GroupState, Orientation, SerializedGrid, SerializedNode, ViewState,
 };
-pub use layout::{LayoutState, PanelPosition};
+pub use layout::{LayoutState, PanelPosition, SideBarView};
 pub use recent::{
     CommandHistory, EditorHistory, MAX_EDITOR_HISTORY, MAX_RECENT_ENTRIES, RecentlyOpened,
     same_path,
diff --git a/crates/ui/src/activity_bar.rs b/crates/ui/src/activity_bar.rs
index 85cecd0..c8bec4d 100644
--- a/crates/ui/src/activity_bar.rs
+++ b/crates/ui/src/activity_bar.rs
@@ -1,4 +1,4 @@
-//! The activity bar's items: Explorer at the top, Manage at the bottom. Sizes from VS Code
+//! The activity bar's items: Explorer and Search at the top, Manage at the bottom. Sizes from VS Code
 //! 1.150.0 without Modern UI (`activitybarPart.ts`, `parts/activitybar/media/activityaction.css`):
 //! 48 px items with 24 px icons, edge to edge; the active item with a 2 px line on the window's
 //! side of it, in `activityBar.activeBorder`. Its icon, and the one under the mouse, in
@@ -17,6 +17,7 @@ const INDICATOR_WIDTH: f32 = 2.0;
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum ActivityItem {
     Explorer,
+    Search,
     Manage,
 }
 
@@ -24,6 +25,7 @@ impl ActivityItem {
     pub fn name(self) -> &'static str {
         match self {
             ActivityItem::Explorer => "activity-explorer",
+            ActivityItem::Search => "activity-search",
             ActivityItem::Manage => "activity-manage",
         }
     }
@@ -31,6 +33,7 @@ impl ActivityItem {
     fn icon(self) -> &'static str {
         match self {
             ActivityItem::Explorer => icons::FILES,
+            ActivityItem::Search => icons::SEARCH,
             ActivityItem::Manage => icons::SETTINGS,
         }
     }
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index f47bb2a..3c147b9 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -682,6 +682,24 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Show Explorer",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "workbench.view.search",
+        category: Some("View"),
+        title: "Show Search",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.findInFiles",
+        category: Some("Search"),
+        title: "Find in Files",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.replaceInFiles",
+        category: Some("Search"),
+        title: "Replace in Files",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.focusSideBar",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 00fe492..30c2f7f 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -652,7 +652,17 @@ const COMMANDS: &[(&str, Command)] = &[
     ),
     (
         "workbench.action.focusSideBar",
-        Command::Window(Shell::show_explorer),
+        Command::Window(Shell::focus_side_bar),
+    ),
+    // `search_view.rs`.
+    ("workbench.view.search", Command::Window(Shell::show_search)),
+    (
+        "workbench.action.findInFiles",
+        Command::Window(Shell::find_in_files),
+    ),
+    (
+        "workbench.action.replaceInFiles",
+        Command::Window(Shell::replace_in_files),
     ),
     (
         "workbench.action.togglePanel",
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index cd9b970..5c66e2a 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -134,3 +134,12 @@ pub const CASE_SENSITIVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" vie
 
 /// Lucide's `app-window`, for VS Code's `window-active`.
 pub const APP_WINDOW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="M14 4v4"/><path d="M18 4v4"/><path d="M2 8h20"/></svg>"##;
+
+/// Lucide's `search`, for VS Code's `search` in the activity bar.
+pub const SEARCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/></svg>"##;
+
+/// Lucide's `chevron-right` and `chevron-down`, for the Search view's button that shows the
+/// replace input.
+pub const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
+
+pub const CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 8127579..3843884 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -33,8 +33,6 @@ mod quick_access;
 mod quick_pick;
 mod sashes;
 mod scroll_test;
-// The Search view uses the results from Task 9 of P24 on; until then they are only tested.
-#[allow(dead_code)]
 mod search_view;
 mod shell;
 mod status_bar;
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index b264680..cdb8ef5 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -10,6 +10,242 @@
 #[allow(dead_code)]
 pub mod results;
 
+use gpui::{
+    App, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
+    Render, StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
+};
+use state::SideBarView;
+
+use crate::active_theme;
+use crate::icons;
+use crate::shell::Shell;
+use crate::text_field::TextField;
+
+const TITLE_HEIGHT: f32 = 35.0;
+const TITLE_PADDING: f32 = 20.0;
+const SMALL_FONT: f32 = 11.0;
+/// `.search-widgets-container`.
+const WIDGET_LEFT: f32 = 2.0;
+const WIDGET_RIGHT: f32 = 12.0;
+const WIDGET_PADDING: f32 = 6.0;
+/// `.toggle-replace-button`, and the inputs to its right.
+const TOGGLE_REPLACE_WIDTH: f32 = 16.0;
+const INPUT_LEFT: f32 = 18.0;
+const INPUT_HEIGHT: f32 = 26.0;
+const REPLACE_GAP: f32 = 6.0;
+const CHEVRON_SIZE: f32 = 16.0;
+
+/// The Search view.
+pub struct SearchView {
+    focus: FocusHandle,
+    /// The search input, and the replace input below it.
+    pub query: Entity<TextField>,
+    pub replace: Entity<TextField>,
+    /// The replace input shows.
+    pub replace_shown: bool,
+    /// The search input is a regular expression: text put in it from the editor is escaped.
+    pub is_regex: bool,
+}
+
+impl SearchView {
+    pub fn new(cx: &mut Context<Self>) -> Self {
+        let query = cx.new(|cx| TextField::new("Search", "searchInputBoxFocus", cx));
+        let replace = cx.new(|cx| TextField::new("Replace", "replaceInputBoxFocus", cx));
+        Self {
+            focus: cx.focus_handle(),
+            query,
+            replace,
+            replace_shown: false,
+            is_regex: false,
+        }
+    }
+
+    /// `searchWidget.toggleReplace(show)`: shows or hides the replace input, or switches it.
+    pub fn toggle_replace(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
+        self.replace_shown = show.unwrap_or(!self.replace_shown);
+        cx.notify();
+    }
+
+    /// Puts text from the editor in the search input, escaped for a regular expression.
+    pub fn set_query(&mut self, text: &str, cx: &mut Context<Self>) {
+        let text = if self.is_regex {
+            search::query::escape_regex(text)
+        } else {
+            text.to_owned()
+        };
+        self.query.update(cx, |field, cx| field.set_text(&text, cx));
+    }
+
+    /// `searchWidget.focus(select, focusReplace)`: the replace input takes the keyboard when it
+    /// shows and `focus_replace`; the text is selected.
+    pub fn focus_input(
+        &mut self,
+        focus_replace: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let field = if focus_replace && self.replace_shown {
+            &self.replace
+        } else {
+            &self.query
+        };
+        field.update(cx, |field, cx| field.focus_and_select(window, cx));
+    }
+}
+
+impl Focusable for SearchView {
+    fn focus_handle(&self, _: &App) -> FocusHandle {
+        self.focus.clone()
+    }
+}
+
+impl Render for SearchView {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        let colors = active_theme::colors(cx);
+        let title = div()
+            .flex_none()
+            .h(px(TITLE_HEIGHT))
+            .pl(px(TITLE_PADDING))
+            .flex()
+            .items_center()
+            .text_size(px(SMALL_FONT))
+            .text_color(rgba(colors.side_bar_title_fg))
+            .child("SEARCH");
+        let input = |name: &'static str, field: &Entity<TextField>| {
+            let border = if field.read(cx).is_focused(window) {
+                colors.focus_border
+            } else {
+                colors.input_border
+            };
+            div()
+                .debug_selector(move || name.into())
+                .flex_none()
+                .flex()
+                .items_center()
+                .ml(px(INPUT_LEFT))
+                .h(px(INPUT_HEIGHT))
+                .pl(px(4.0))
+                .pr(px(2.0))
+                .rounded(px(2.0))
+                .bg(rgba(colors.input_bg))
+                .border_1()
+                .border_color(rgba(border))
+                .child(field.clone())
+        };
+        let chevron = if self.replace_shown {
+            icons::CHEVRON_DOWN
+        } else {
+            icons::CHEVRON_RIGHT
+        };
+        let toggle_replace = div()
+            .id("search-toggle-replace")
+            .debug_selector(|| "search-toggle-replace".into())
+            .absolute()
+            .left_0()
+            .top(px(WIDGET_PADDING))
+            .bottom(px(WIDGET_PADDING))
+            .w(px(TOGGLE_REPLACE_WIDTH))
+            .flex()
+            .items_center()
+            .justify_center()
+            .rounded(px(3.0))
+            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+            .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
+            .child(
+                svg()
+                    .data(chevron.as_bytes())
+                    .size(px(CHEVRON_SIZE))
+                    .text_color(rgba(colors.icon)),
+            );
+        let widget = div()
+            .relative()
+            .flex_none()
+            .flex()
+            .flex_col()
+            .ml(px(WIDGET_LEFT))
+            .mr(px(WIDGET_RIGHT))
+            .py(px(WIDGET_PADDING))
+            .gap(px(REPLACE_GAP))
+            .child(toggle_replace)
+            .child(input("search-input", &self.query))
+            .when(self.replace_shown, |widget| {
+                widget.child(input("search-replace-input", &self.replace))
+            });
+        div()
+            .debug_selector(|| "search-view".into())
+            .key_context("searchViewletFocus")
+            .track_focus(&self.focus)
+            .size_full()
+            .flex()
+            .flex_col()
+            .child(title)
+            .child(widget)
+    }
+}
+
+/// The commands that open the Search view.
+impl Shell {
+    /// `workbench.view.search`: shows the Search view and puts the keyboard in its search input.
+    pub fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.show_side_bar_view(SideBarView::Search, cx);
+        self.search_view
+            .update(cx, |view, cx| view.focus_input(false, window, cx));
+    }
+
+    /// `workbench.action.findInFiles` (Ctrl+Shift+F).
+    pub fn find_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.find_or_replace_in_files(false, window, cx);
+    }
+
+    /// `workbench.action.replaceInFiles` (Ctrl+Shift+H).
+    pub fn replace_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.find_or_replace_in_files(true, window, cx);
+    }
+
+    /// `findOrReplaceInFiles`: shows the Search view with the replace input shown or hidden, and
+    /// the text selected in the editor in its search input; the word at the cursor too when
+    /// finding and `search.seedWithNearestWord` is on. With text put there, Replace in Files puts
+    /// the keyboard in the replace input.
+    fn find_or_replace_in_files(
+        &mut self,
+        replace: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let seed = self.search_seed(!replace, window, cx);
+        self.show_side_bar_view(SideBarView::Search, cx);
+        self.search_view.update(cx, |view, cx| {
+            view.toggle_replace(Some(replace), cx);
+            if let Some(text) = &seed {
+                view.set_query(text, cx);
+            }
+            view.focus_input(seed.is_some(), window, cx);
+        });
+    }
+
+    /// `getSearchTextFromEditor`: nothing while the keyboard is in the Search view.
+    fn search_seed(&self, allow_word: bool, window: &Window, cx: &App) -> Option<String> {
+        if self
+            .search_view
+            .focus_handle(cx)
+            .contains_focused(window, cx)
+        {
+            return None;
+        }
+        let allow_word = allow_word && self.settings.search.seed_with_nearest_word;
+        self.active_view()?.read(cx).editor.search_seed(allow_word)
+    }
+
+    /// A click on the Search item: hides the side bar while it shows the Search view.
+    pub fn click_search_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Search {
+            self.toggle_side_bar(window, cx);
+        } else {
+            self.show_search(window, cx);
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::rc::Rc;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 0190824..a6ebcc4 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -11,7 +11,8 @@ use gpui::{
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
 use state::{
-    Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, RecentlyOpened, StateStore,
+    Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, RecentlyOpened,
+    SideBarView, StateStore,
 };
 
 use crate::active_theme;
@@ -31,6 +32,7 @@ use crate::panel::{self, PanelAction};
 use crate::parts;
 use crate::quick_access::{Closing, QuickInput};
 use crate::sashes::SashDrag;
+use crate::search_view::SearchView;
 use crate::tab_bar::TabHover;
 use crate::title_bar;
 use crate::user_files::UserFiles;
@@ -99,6 +101,8 @@ pub struct Shell {
     pub focus: FocusHandle,
     /// The workspace folder, in the side bar.
     pub explorer: Entity<Explorer>,
+    /// The Search view, in the side bar in the explorer's place.
+    pub search_view: Entity<SearchView>,
     /// What is shown, where and how big.
     pub layout: LayoutState,
     /// The panel is in the editor's place.
@@ -227,8 +231,10 @@ impl Shell {
                 })
             })
             .unwrap_or_default();
+        let search_view = cx.new(SearchView::new);
         Self {
             explorer,
+            search_view,
             // A panel that was maximized when it was last shown opens so again.
             panel_maximized: !layout.panel_hidden && layout.panel_was_last_maximized,
             layout,
@@ -376,13 +382,19 @@ impl Render for Shell {
         ];
         let title_bar = title_bar::title_bar(self.title.clone(), controls, &colors, window);
         let side_bar_shown = parts.side_bar.is_some();
+        let view = self.layout.side_bar_view;
         let activity_bar = parts.activity_bar.map(|part| {
+            let explorer_active = side_bar_shown && view == SideBarView::Explorer;
             let explorer =
-                activity_bar::item(ActivityItem::Explorer, side_bar_shown, side, &colors).on_click(
-                    cx.listener(|shell, _, window, cx| {
+                activity_bar::item(ActivityItem::Explorer, explorer_active, side, &colors)
+                    .on_click(cx.listener(|shell, _, window, cx| {
                         shell.click_explorer_item(window, cx);
-                    }),
-                );
+                    }));
+            let search_active = side_bar_shown && view == SideBarView::Search;
+            let search = activity_bar::item(ActivityItem::Search, search_active, side, &colors)
+                .on_click(cx.listener(|shell, _, window, cx| {
+                    shell.click_search_item(window, cx);
+                }));
             // VS Code's Manage opens a menu; here it opens the settings.
             let manage = activity_bar::item(ActivityItem::Manage, false, side, &colors)
                 .on_click(cx.listener(|shell, _, window, cx| shell.open_settings(window, cx)));
@@ -391,16 +403,20 @@ impl Render for Shell {
                 "activity-bar",
                 colors.activity_bar_bg,
                 colors.activity_bar_border,
-                activity_bar::items(vec![explorer], vec![manage]),
+                activity_bar::items(vec![explorer, search], vec![manage]),
             )
         });
         let side_bar = parts.side_bar.map(|part| {
+            let content = match view {
+                SideBarView::Explorer => self.explorer.clone().into_any_element(),
+                SideBarView::Search => self.search_view.clone().into_any_element(),
+            };
             parts::part(
                 &part,
                 "side-bar",
                 colors.side_bar_bg,
                 colors.side_bar_border,
-                self.explorer.clone(),
+                content,
             )
         });
         let editor = parts.editor.map(|part| {
diff --git a/crates/ui/src/workbench_layout.rs b/crates/ui/src/workbench_layout.rs
index 4052466..5b2a97a 100644
--- a/crates/ui/src/workbench_layout.rs
+++ b/crates/ui/src/workbench_layout.rs
@@ -5,7 +5,7 @@
 
 use gpui::{Context, Focusable, Window};
 use settings::{ActivityBarLocation, OpensMaximized, SideBarLocation, Value};
-use state::PanelPosition;
+use state::{PanelPosition, SideBarView};
 
 use crate::shell::Shell;
 
@@ -13,10 +13,12 @@ impl Shell {
     /// `workbench.action.toggleSidebarVisibility`.
     pub fn toggle_side_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         if self.layout.side_bar_hidden {
-            self.show_explorer(window, cx);
+            self.focus_side_bar(window, cx);
         } else {
             // The keyboard leaves it for the editor, as in VS Code.
-            if self.explorer.focus_handle(cx).contains_focused(window, cx) {
+            let explorer = self.explorer.focus_handle(cx);
+            let search = self.search_view.focus_handle(cx);
+            if explorer.contains_focused(window, cx) || search.contains_focused(window, cx) {
                 self.focus_editor(window, cx);
             }
             self.layout.side_bar_hidden = true;
@@ -34,19 +36,37 @@ impl Shell {
         window.focus(&focus, cx);
     }
 
-    /// `workbench.view.explorer` and `workbench.action.focusSideBar`: shows the side bar, which
-    /// has only the explorer, and puts the keyboard in it.
+    /// `workbench.view.explorer`: shows the explorer in the side bar and puts the keyboard in it.
     pub fn show_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        self.layout.side_bar_hidden = false;
-        self.save_layout();
+        self.show_side_bar_view(SideBarView::Explorer, cx);
         let focus = self.explorer.focus_handle(cx);
         window.focus(&focus, cx);
+    }
+
+    /// `workbench.action.focusSideBar`: shows the side bar with the view it had, and puts the
+    /// keyboard in it.
+    pub fn focus_side_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        match self.layout.side_bar_view {
+            SideBarView::Explorer => self.show_explorer(window, cx),
+            SideBarView::Search => self.show_search(window, cx),
+        }
+    }
+
+    /// Shows the side bar with `view` in it.
+    pub(crate) fn show_side_bar_view(&mut self, view: SideBarView, cx: &mut Context<Self>) {
+        self.layout.side_bar_hidden = false;
+        self.layout.side_bar_view = view;
+        self.save_layout();
         cx.notify();
     }
 
     /// A click on the Explorer item: hides the side bar while it shows the explorer.
     pub fn click_explorer_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        self.toggle_side_bar(window, cx);
+        if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Explorer {
+            self.toggle_side_bar(window, cx);
+        } else {
+            self.show_explorer(window, cx);
+        }
     }
 
     /// `workbench.action.togglePanel`.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the Search view opens from the activity bar, Ctrl+Shift+F and Ctrl+Shift+H
```

---

### Task 8: The search widget's toggles, files to include and exclude, and history

Commits on `wip/p24-plan`: `000f866` (test(ui): the search widget's toggles, files to include and exclude, and history) and `64be038` (feat(ui): the search widget's toggles, files to include and exclude, and history).

**Files:**
- Create: `crates/ui/src/search_view/history.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/find_widget.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/search_view.rs`
- Test: `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/history.rs`

**Interfaces:**
- Consumes: Task 7's `SearchView`; the find widget's toggles (`find_widget::Icon`, now `pub(crate)`); `TextField`.
- Produces: in `crates/ui/src/find_widget.rs`: `enum Icon`, `icon()`; in `crates/ui/src/icons.rs`: `const BOOK_OPEN`, `const FUNNEL_X`; in `crates/ui/src/search_view.rs`: `mod history`, `enum SearchViewEvent`, `enum SearchToggle`, `enum SearchInput`, `SearchView::set_has_results()`, `SearchView::toggle_query_details()`, `SearchView::toggle()`, `SearchView::text_query()`, `SearchView::set_input()`, `SearchView::focused_input()`, `SearchView::focus_next_input()`, `SearchView::show_history()`, `SearchView::add_to_history()`, `SearchView::close_replace()`, `Shell::toggle_search_case_sensitive()`, `Shell::toggle_search_whole_word()`, `Shell::toggle_search_regex()`, `Shell::toggle_search_preserve_case()`, `Shell::toggle_query_details()`, `Shell::close_replace_in_files()`, `Shell::focus_next_search_input()`, `Shell::focus_previous_search_input()`, `Shell::show_previous_in_history()`, `Shell::show_next_in_history()`; in `crates/ui/src/search_view/history.rs`: `const HISTORY_LIMIT`, `struct HistoryNavigator`, `HistoryNavigator::new()`, `HistoryNavigator::items()`, `HistoryNavigator::add()`, `HistoryNavigator::next()`, `HistoryNavigator::previous()`, `HistoryNavigator::current()`, `HistoryNavigator::first()`, `HistoryNavigator::last()`, `HistoryNavigator::is_first()`, `HistoryNavigator::is_last()`, `HistoryNavigator::is_nowhere()`, `HistoryNavigator::has()`, `HistoryNavigator::clear()`, `struct InputHistory`, `InputHistory::new()`, `InputHistory::items()`, `InputHistory::add()`, `InputHistory::show_previous()`, `InputHistory::show_next()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index cdb8ef5..585d16e 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -6,6 +6,7 @@
 //! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
 //! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
+pub mod history;
 // The view shows the results from the results tree on; until then they are only tested.
 #[allow(dead_code)]
 pub mod results;
@@ -460,4 +461,191 @@ mod tests {
         let (_shell, window) = start(cx, Some(store));
         assert!(shown("search-view", window));
     }
+
+    /// The view, its events counted.
+    fn events(
+        shell: &Entity<Shell>,
+        cx: &mut VisualTestContext,
+    ) -> Rc<std::cell::RefCell<Vec<SearchViewEvent>>> {
+        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
+        let record = seen.clone();
+        cx.update(|_, cx| {
+            let view = shell.read(cx).search_view.clone();
+            cx.subscribe(&view, move |_, event: &SearchViewEvent, _| {
+                record.borrow_mut().push(*event);
+            })
+            .detach();
+        });
+        seen
+    }
+
+    fn view<R>(
+        shell: &Entity<Shell>,
+        cx: &mut VisualTestContext,
+        read: impl FnOnce(&SearchView, &Window, &App) -> R,
+    ) -> R {
+        cx.update(|window, cx| read(shell.read(cx).search_view.read(cx), window, cx))
+    }
+
+    #[gpui::test]
+    fn alt_keys_and_the_toggles_change_the_query(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.view.search", cx);
+        let seen = events(&shell, cx);
+        cx.simulate_input("Foo");
+        cx.run_until_parked();
+        assert_eq!(seen.borrow().len(), 3);
+        let alt = Modifiers {
+            alt: true,
+            ..Modifiers::none()
+        };
+        cx.simulate_modifiers_change(alt);
+        cx.simulate_keystrokes("alt-c alt-w alt-r");
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
+        assert!(query.is_case_sensitive && query.is_word_match && query.is_regex);
+        assert!(shown("search-match-case", cx));
+        click("search-match-case", cx);
+        // Smart case: a query with capitals matches case.
+        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
+        assert!(query.is_case_sensitive);
+        let query = view(&shell, cx, |view, _, cx| view.text_query(false, cx));
+        assert!(!query.is_case_sensitive);
+        // Preserve Case changes only the replacements.
+        cx.simulate_modifiers_change(alt);
+        cx.simulate_keystrokes("alt-p");
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+        assert!(view(&shell, cx, |view, _, _| view.preserve_case));
+        use SearchViewEvent::{QueryChanged, ReplaceChanged};
+        assert_eq!(
+            seen.borrow()[3..],
+            [
+                QueryChanged,
+                QueryChanged,
+                QueryChanged,
+                QueryChanged,
+                ReplaceChanged
+            ]
+        );
+    }
+
+    #[gpui::test]
+    fn ctrl_shift_j_shows_the_files_to_include_and_exclude(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.view.search", cx);
+        assert!(!shown("search-includes", cx));
+        let details = cx.debug_bounds("search-details").unwrap();
+        assert_eq!(details.size.height, px(13.0));
+        let more = cx.debug_bounds("search-toggle-details").unwrap();
+        assert_eq!(more.size, size(px(25.0), px(16.0)));
+        assert_eq!(
+            more.origin.x + more.size.width,
+            details.origin.x + details.size.width + px(2.0)
+        );
+        cx.simulate_keystrokes("ctrl-shift-j");
+        cx.run_until_parked();
+        let includes = cx.debug_bounds("search-includes").unwrap();
+        let excludes = cx.debug_bounds("search-excludes").unwrap();
+        assert_eq!(includes.size.height, px(25.0));
+        assert_eq!(includes.origin.x, details.origin.x);
+        assert!(excludes.origin.y > includes.origin.y + px(25.0));
+        assert!(view(&shell, cx, |view, _, _| view.use_excludes));
+        click("search-use-excludes", cx);
+        click("search-only-open-editors", cx);
+        assert!(view(&shell, cx, |view, _, _| !view.use_excludes
+            && view.only_open_editors));
+        click("search-toggle-details", cx);
+        assert!(!shown("search-includes", cx));
+    }
+
+    #[gpui::test]
+    fn ctrl_down_and_ctrl_up_go_through_the_inputs_that_show(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.action.replaceInFiles", cx);
+        run(&shell, "workbench.action.search.toggleQueryDetails", cx);
+        let focused = |cx: &mut VisualTestContext| {
+            view(&shell, cx, |view, window, cx| {
+                view.focused_input(window, cx)
+            })
+        };
+        assert_eq!(focused(cx), Some(SearchInput::Query));
+        for expected in [
+            SearchInput::Replace,
+            SearchInput::Includes,
+            SearchInput::Excludes,
+            SearchInput::Excludes,
+        ] {
+            cx.simulate_keystrokes("ctrl-down");
+            cx.run_until_parked();
+            assert_eq!(focused(cx), Some(expected));
+        }
+        cx.simulate_keystrokes("ctrl-up ctrl-up");
+        cx.run_until_parked();
+        assert_eq!(focused(cx), Some(SearchInput::Replace));
+        // Escape in the replace input hides it.
+        cx.simulate_keystrokes("escape");
+        cx.run_until_parked();
+        assert!(!shown("search-replace-input", cx));
+        assert_eq!(focused(cx), Some(SearchInput::Query));
+    }
+
+    #[gpui::test]
+    fn up_and_down_go_through_what_was_searched(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.view.search", cx);
+        for text in ["one", "two"] {
+            cx.update(|_, cx| {
+                shell.update(cx, |shell, cx| {
+                    shell.search_view.update(cx, |view, cx| {
+                        view.set_input(SearchInput::Query, text, cx);
+                        view.add_to_history(cx);
+                    })
+                })
+            });
+        }
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    view.set_input(SearchInput::Query, "", cx);
+                })
+            })
+        });
+        cx.simulate_input("thr");
+        cx.simulate_keystrokes("up");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx).0, "two");
+        cx.simulate_keystrokes("up up");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx).0, "one");
+        cx.simulate_keystrokes("down down");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx).0, "thr");
+        // Typing goes on at the end.
+        cx.simulate_input("ee");
+        cx.run_until_parked();
+        assert_eq!(inputs(&shell, cx).0, "three");
+    }
+
+    #[gpui::test]
+    fn replace_all_is_enabled_only_with_results(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx, None);
+        run(&shell, "workbench.action.replaceInFiles", cx);
+        let seen = events(&shell, cx);
+        let input = cx.debug_bounds("search-replace-input").unwrap();
+        let button = cx.debug_bounds("search-replace-all").unwrap();
+        assert_eq!(button.origin.x, input.origin.x + input.size.width + px(4.0));
+        click("search-replace-all", cx);
+        assert!(seen.borrow().is_empty());
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell
+                    .search_view
+                    .update(cx, |view, cx| view.set_has_results(true, cx))
+            })
+        });
+        click("search-replace-all", cx);
+        assert_eq!(*seen.borrow(), [SearchViewEvent::ReplaceAll]);
+    }
 }
diff --git a/crates/ui/src/search_view/history.rs b/crates/ui/src/search_view/history.rs
new file mode 100644
index 0000000..aaffa8a
--- /dev/null
+++ b/crates/ui/src/search_view/history.rs
@@ -0,0 +1,213 @@
+//! What was searched before, for Up and Down in the Search view's inputs: VS Code 1.150.0's
+//! `HistoryNavigator` (`src/vs/base/common/history.ts`, over `ArrayNavigator` of
+//! `navigator.ts`) and the history part of `HistoryInputBox`
+//! (`src/vs/base/browser/ui/inputbox/inputBox.ts`). MIT, Copyright (c) Microsoft Corporation.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn navigator(items: &[&str], limit: usize) -> HistoryNavigator {
+        HistoryNavigator::new(items.iter().map(|item| (*item).to_owned()), limit)
+    }
+
+    fn some(value: &str) -> Option<String> {
+        Some(value.to_owned())
+    }
+
+    /// `toArray`: the entries, walked from the first.
+    fn to_array(navigator: &mut HistoryNavigator) -> Vec<String> {
+        let mut result = Vec::new();
+        navigator.first();
+        if let Some(current) = navigator.current() {
+            result.push(current);
+            while let Some(next) = navigator.next() {
+                result.push(next);
+            }
+        }
+        result
+    }
+
+    // `history.test.ts`, "History Navigator".
+
+    #[test]
+    fn create_reduces_the_input_to_limit() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 2);
+        assert_eq!(to_array(&mut navigator), ["3", "4"]);
+    }
+
+    #[test]
+    fn create_sets_the_position_after_last() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 100);
+        assert_eq!(navigator.current(), None);
+        assert!(navigator.is_nowhere());
+        assert!(!navigator.is_first());
+        assert!(!navigator.is_last());
+        assert_eq!(navigator.next(), None);
+        assert_eq!(navigator.previous(), some("4"));
+        assert!(!navigator.is_nowhere());
+        assert!(!navigator.is_first());
+        assert!(navigator.is_last());
+    }
+
+    #[test]
+    fn last_returns_last_element() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 100);
+        assert_eq!(navigator.first(), some("1"));
+        assert_eq!(navigator.last(), some("4"));
+        assert!(!navigator.is_first());
+        assert!(navigator.is_last());
+    }
+
+    #[test]
+    fn first_returns_first_element() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        assert_eq!(navigator.first(), some("2"));
+        assert!(navigator.is_first());
+        assert!(!navigator.is_last());
+    }
+
+    #[test]
+    fn next_returns_next_element() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        navigator.first();
+        assert_eq!(navigator.next(), some("3"));
+        assert_eq!(navigator.next(), some("4"));
+        assert_eq!(navigator.next(), None);
+    }
+
+    #[test]
+    fn previous_returns_previous_element() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        assert_eq!(navigator.previous(), some("4"));
+        assert_eq!(navigator.previous(), some("3"));
+        assert_eq!(navigator.previous(), some("2"));
+        assert_eq!(navigator.previous(), None);
+    }
+
+    #[test]
+    fn next_on_last_element_returns_null_and_remains_on_last() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        navigator.first();
+        navigator.last();
+        assert!(navigator.is_last());
+        assert_eq!(navigator.current(), some("4"));
+        assert_eq!(navigator.next(), None);
+        // Stepping past the last element, is no longer "last".
+        assert!(!navigator.is_last());
+    }
+
+    #[test]
+    fn previous_on_first_element_returns_null_and_remains_on_first() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        navigator.first();
+        assert!(navigator.is_first());
+        assert_eq!(navigator.current(), some("2"));
+        assert_eq!(navigator.previous(), None);
+        assert!(navigator.is_first());
+    }
+
+    #[test]
+    fn add_reduces_the_input_to_limit() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 2);
+        navigator.add("5");
+        assert_eq!(to_array(&mut navigator), ["4", "5"]);
+    }
+
+    #[test]
+    fn adding_existing_element_changes_the_position() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 5);
+        navigator.add("2");
+        assert_eq!(to_array(&mut navigator), ["1", "3", "4", "2"]);
+    }
+
+    #[test]
+    fn add_resets_the_navigator_to_last() {
+        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
+        navigator.first();
+        navigator.add("5");
+        assert_eq!(navigator.previous(), some("5"));
+        assert!(navigator.is_last());
+        assert_eq!(navigator.next(), None);
+        assert!(!navigator.is_last());
+    }
+
+    #[test]
+    fn adding_an_existing_item_changes_the_order() {
+        let mut navigator = navigator(&["1", "2", "3"], 10);
+        navigator.add("1");
+        assert_eq!(to_array(&mut navigator), ["2", "3", "1"]);
+    }
+
+    #[test]
+    fn previous_returns_null_if_the_current_position_is_the_first_one() {
+        let mut navigator = navigator(&["1", "2", "3"], 10);
+        navigator.first();
+        assert_eq!(navigator.previous(), None);
+        assert!(navigator.is_first());
+    }
+
+    #[test]
+    fn previous_returns_object_if_the_current_position_is_not_the_first_one() {
+        let mut navigator = navigator(&["1", "2", "3"], 10);
+        navigator.first();
+        navigator.next();
+        assert_eq!(navigator.previous(), some("1"));
+    }
+
+    #[test]
+    fn next_returns_null_if_the_current_position_is_the_last_one() {
+        let mut navigator = navigator(&["1", "2", "3"], 10);
+        navigator.last();
+        assert!(navigator.is_last());
+        assert_eq!(navigator.next(), None);
+        assert!(!navigator.is_last());
+    }
+
+    #[test]
+    fn next_returns_object_if_the_current_position_is_not_the_last_one() {
+        let mut navigator = navigator(&["1", "2", "3"], 10);
+        navigator.last();
+        navigator.previous();
+        assert_eq!(navigator.next(), some("3"));
+    }
+
+    #[test]
+    fn clear() {
+        let mut navigator = navigator(&["a", "b", "c"], 10);
+        assert_eq!(navigator.previous(), some("c"));
+        navigator.clear();
+        assert_eq!(navigator.current(), None);
+        assert!(navigator.is_nowhere());
+    }
+
+    // The rest is this module's: `HistoryInputBox`'s Up and Down.
+
+    #[test]
+    fn up_keeps_what_was_typed_and_down_comes_back_to_it() {
+        let mut history = InputHistory::new(vec!["one".into(), "two".into()]);
+        assert_eq!(history.show_previous("three"), some("two"));
+        assert_eq!(history.show_previous("two"), some("one"));
+        // At the first, Up stays there.
+        assert_eq!(history.show_previous("one"), some("one"));
+        assert_eq!(history.show_next("one"), "two");
+        assert_eq!(history.show_next("two"), "three");
+        // Past the last, the input is cleared.
+        assert_eq!(history.show_next("three"), "");
+        assert_eq!(history.items(), ["one", "two", "three"]);
+    }
+
+    #[test]
+    fn an_empty_input_adds_nothing_and_an_empty_history_gives_nothing() {
+        let mut history = InputHistory::default();
+        assert_eq!(history.show_previous(""), None);
+        assert_eq!(history.show_next(""), "");
+        assert!(history.items().is_empty());
+        history.add("a", false);
+        history.add("a", false);
+        assert_eq!(history.items(), ["a"]);
+        history.add("b", false);
+        history.add("a", true);
+        assert_eq!(history.items(), ["b", "a"]);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`.
Expect: does not compile: 31 errors, such as "cannot find type `HistoryNavigator`", "cannot find type `SearchInput`", "no method named `text_query`" and "no field `use_excludes` on type `&search_view::SearchView`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 1f93926..8a8ada3 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -276,5 +276,17 @@
     { "key": "ctrl+k p", "command": "workbench.action.files.copyPathOfActiveFile" },
     { "key": "ctrl+alt+f", "command": "list.find", "when": "listFocus && listSupportsFind" },
     { "key": "f3", "command": "list.find", "when": "listFocus && listSupportsFind" },
-    { "key": "escape", "command": "list.closeFind", "when": "listFocus && treeFindOpen" }
+    { "key": "escape", "command": "list.closeFind", "when": "listFocus && treeFindOpen" },
+    { "key": "alt+c", "command": "toggleSearchCaseSensitive", "when": "searchViewletFocus" },
+    { "key": "alt+w", "command": "toggleSearchWholeWord", "when": "searchViewletFocus" },
+    { "key": "alt+r", "command": "toggleSearchRegex", "when": "searchViewletFocus" },
+    { "key": "alt+p", "command": "toggleSearchPreserveCase", "when": "searchViewletFocus" },
+    { "key": "ctrl+shift+j", "command": "workbench.action.search.toggleQueryDetails", "when": "searchViewletFocus" },
+    { "key": "escape", "command": "closeReplaceInFilesWidget", "when": "replaceInputBoxFocus" },
+    { "key": "ctrl+down", "command": "search.focus.nextInputBox", "when": "searchViewletFocus && inputFocus" },
+    { "key": "ctrl+up", "command": "search.focus.previousInputBox", "when": "searchViewletFocus && inputFocus" },
+    { "key": "up", "command": "history.showPrevious", "when": "historyNavigationWidgetFocus" },
+    { "key": "alt+up", "command": "history.showPrevious", "when": "historyNavigationWidgetFocus" },
+    { "key": "down", "command": "history.showNext", "when": "historyNavigationWidgetFocus" },
+    { "key": "alt+down", "command": "history.showNext", "when": "historyNavigationWidgetFocus" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 3c147b9..99e740c 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -700,6 +700,36 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Replace in Files",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "toggleSearchCaseSensitive",
+        category: Some("Search"),
+        title: "Toggle Case Sensitive",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "toggleSearchWholeWord",
+        category: Some("Search"),
+        title: "Toggle Whole Word",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "toggleSearchRegex",
+        category: Some("Search"),
+        title: "Toggle Regex",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "toggleSearchPreserveCase",
+        category: Some("Search"),
+        title: "Toggle Preserve Case",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "workbench.action.search.toggleQueryDetails",
+        category: Some("Search"),
+        title: "Toggle Search Details",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.focusSideBar",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 30c2f7f..7cf853c 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -664,6 +664,46 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.replaceInFiles",
         Command::Window(Shell::replace_in_files),
     ),
+    (
+        "toggleSearchCaseSensitive",
+        Command::Window(Shell::toggle_search_case_sensitive),
+    ),
+    (
+        "toggleSearchWholeWord",
+        Command::Window(Shell::toggle_search_whole_word),
+    ),
+    (
+        "toggleSearchRegex",
+        Command::Window(Shell::toggle_search_regex),
+    ),
+    (
+        "toggleSearchPreserveCase",
+        Command::Window(Shell::toggle_search_preserve_case),
+    ),
+    (
+        "workbench.action.search.toggleQueryDetails",
+        Command::Window(Shell::toggle_query_details),
+    ),
+    (
+        "closeReplaceInFilesWidget",
+        Command::Window(Shell::close_replace_in_files),
+    ),
+    (
+        "search.focus.nextInputBox",
+        Command::Window(Shell::focus_next_search_input),
+    ),
+    (
+        "search.focus.previousInputBox",
+        Command::Window(Shell::focus_previous_search_input),
+    ),
+    (
+        "history.showPrevious",
+        Command::Window(Shell::show_previous_in_history),
+    ),
+    (
+        "history.showNext",
+        Command::Window(Shell::show_next_in_history),
+    ),
     (
         "workbench.action.togglePanel",
         Command::Window(Shell::toggle_panel),
diff --git a/crates/ui/src/find_widget.rs b/crates/ui/src/find_widget.rs
index a0de475..857ceef 100644
--- a/crates/ui/src/find_widget.rs
+++ b/crates/ui/src/find_widget.rs
@@ -27,7 +27,7 @@ const ICON_SIZE: f32 = 16.0;
 
 /// Lucide's icons (`icons/LICENSE-LUCIDE`), as the paths inside their 24 px box.
 #[derive(Clone, Copy)]
-enum Icon {
+pub(crate) enum Icon {
     ChevronRight,
     ChevronDown,
     CaseSensitive,
@@ -397,7 +397,7 @@ pub fn matches_label(position: usize, count: usize) -> String {
     format!("{position} of {count}")
 }
 
-fn icon(icon: Icon, color: u32) -> impl IntoElement {
+pub(crate) fn icon(icon: Icon, color: u32) -> impl IntoElement {
     svg()
         .data(icon.svg().as_bytes())
         .size(px(ICON_SIZE))
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 5c66e2a..499b94d 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -143,3 +143,9 @@ pub const SEARCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0
 pub const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
 
 pub const CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;
+
+/// Lucide's `book-open`, for VS Code's `book`: search only in the open editors.
+pub const BOOK_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v16"/><path d="M20.001 19A2 2 0 0 0 22 17V5a2 2 0 0 0-1.999-2L16 3.002A5 5 0 0 0 12 5a5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 1.999 2H8a5 5 0 0 1 4 2 5 5 0 0 1 4-2z"/></svg>"##;
+
+/// Lucide's `funnel-x`, for VS Code's `exclude`: use the exclude settings and ignore files.
+pub const FUNNEL_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.531 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14v6a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341l.427-.473"/><path d="m16.5 3.5 5 5"/><path d="m21.5 3.5-5 5"/></svg>"##;
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 585d16e..0344c8a 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -6,21 +6,28 @@
 //! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
 //! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
+// Running the search adds to the histories and keeps them, from the next task on.
+#[allow(dead_code)]
 pub mod history;
 // The view shows the results from the results tree on; until then they are only tested.
 #[allow(dead_code)]
 pub mod results;
 
 use gpui::{
-    App, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
-    Render, StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
+    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
+    InteractiveElement, IntoElement, KeyContext, ParentElement, Render, Stateful,
+    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
 };
+use search::TextQuery;
 use state::SideBarView;
 
 use crate::active_theme;
+use crate::colors::Colors;
+use crate::find_widget::{self, Icon};
 use crate::icons;
 use crate::shell::Shell;
-use crate::text_field::TextField;
+use crate::text_field::{FieldEvent, TextField};
+use history::InputHistory;
 
 const TITLE_HEIGHT: f32 = 35.0;
 const TITLE_PADDING: f32 = 20.0;
@@ -34,7 +41,50 @@ const TOGGLE_REPLACE_WIDTH: f32 = 16.0;
 const INPUT_LEFT: f32 = 18.0;
 const INPUT_HEIGHT: f32 = 26.0;
 const REPLACE_GAP: f32 = 6.0;
-const CHEVRON_SIZE: f32 = 16.0;
+const ICON_SIZE: f32 = 16.0;
+/// `.monaco-custom-toggle`, 2 px apart.
+const TOGGLE_SIZE: f32 = 20.0;
+const TOGGLE_GAP: f32 = 2.0;
+/// The Replace All button, 4 px right of the replace input (`.replace-container .monaco-action-bar`).
+const ACTION_GAP: f32 = 4.0;
+const ACTION_HEIGHT: f32 = 25.0;
+/// `.query-details`: at least a line high, the `...` button 25 by 16 px, 2 px past the right.
+const DETAILS_MIN_HEIGHT: f32 = 13.0;
+const MORE_WIDTH: f32 = 25.0;
+const MORE_HEIGHT: f32 = 16.0;
+const MORE_RIGHT: f32 = -2.0;
+/// The files to include and exclude: 25 px inputs under 11 px labels with 4 px above.
+const PATTERN_HEIGHT: f32 = 25.0;
+const LABEL_PADDING: f32 = 4.0;
+
+/// What the view tells the window: the query changed (Search on type), the replace text changed
+/// (the previews), Replace All was clicked.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum SearchViewEvent {
+    QueryChanged,
+    ReplaceChanged,
+    ReplaceAll,
+}
+
+/// The toggles of the search and replace inputs.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum SearchToggle {
+    MatchCase,
+    WholeWord,
+    Regex,
+    PreserveCase,
+    OnlyOpenEditors,
+    UseExcludes,
+}
+
+/// Which input has the keyboard.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum SearchInput {
+    Query,
+    Replace,
+    Includes,
+    Excludes,
+}
 
 /// The Search view.
 pub struct SearchView {
@@ -42,22 +92,87 @@ pub struct SearchView {
     /// The search input, and the replace input below it.
     pub query: Entity<TextField>,
     pub replace: Entity<TextField>,
+    /// `files to include` and `files to exclude`.
+    pub includes: Entity<TextField>,
+    pub excludes: Entity<TextField>,
     /// The replace input shows.
     pub replace_shown: bool,
+    /// The files to include and exclude show (`...`).
+    pub details_shown: bool,
+    pub match_case: bool,
+    pub whole_word: bool,
     /// The search input is a regular expression: text put in it from the editor is escaped.
     pub is_regex: bool,
+    pub preserve_case: bool,
+    /// `Search only in Open Editors` and `Use Exclude Settings and Ignore Files`.
+    pub only_open_editors: bool,
+    pub use_excludes: bool,
+    /// There are results to replace: Replace All is enabled.
+    pub has_results: bool,
+    /// What was typed in each input before, for Up and Down.
+    pub query_history: InputHistory,
+    pub replace_history: InputHistory,
+    pub include_history: InputHistory,
+    pub exclude_history: InputHistory,
 }
 
+impl EventEmitter<SearchViewEvent> for SearchView {}
+
 impl SearchView {
     pub fn new(cx: &mut Context<Self>) -> Self {
-        let query = cx.new(|cx| TextField::new("Search", "searchInputBoxFocus", cx));
-        let replace = cx.new(|cx| TextField::new("Replace", "replaceInputBoxFocus", cx));
+        let field = |cx: &mut Context<Self>, placeholder: &str, context, event| {
+            let field = cx.new(|cx| TextField::new(placeholder, context, cx));
+            cx.subscribe(&field, move |_, _, change: &FieldEvent, cx| {
+                if matches!(change, FieldEvent::Changed) {
+                    cx.emit(event);
+                }
+            })
+            .detach();
+            field
+        };
+        let query = field(
+            cx,
+            "Search",
+            "searchInputBoxFocus",
+            SearchViewEvent::QueryChanged,
+        );
+        let replace = field(
+            cx,
+            "Replace",
+            "replaceInputBoxFocus",
+            SearchViewEvent::ReplaceChanged,
+        );
+        let includes = field(
+            cx,
+            "e.g. *.ts, src/**/include",
+            "patternIncludesInputBoxFocus",
+            SearchViewEvent::QueryChanged,
+        );
+        let excludes = field(
+            cx,
+            "e.g. *.ts, src/**/exclude",
+            "patternExclusionsInputBoxFocus",
+            SearchViewEvent::QueryChanged,
+        );
         Self {
             focus: cx.focus_handle(),
             query,
             replace,
+            includes,
+            excludes,
             replace_shown: false,
+            details_shown: false,
+            match_case: false,
+            whole_word: false,
             is_regex: false,
+            preserve_case: false,
+            only_open_editors: false,
+            use_excludes: true,
+            has_results: false,
+            query_history: InputHistory::default(),
+            replace_history: InputHistory::default(),
+            include_history: InputHistory::default(),
+            exclude_history: InputHistory::default(),
         }
     }
 
@@ -67,6 +182,39 @@ impl SearchView {
         cx.notify();
     }
 
+    #[allow(dead_code)]
+    /// `setReplaceAllActionState`: Replace All is enabled while there are results.
+    pub fn set_has_results(&mut self, has_results: bool, cx: &mut Context<Self>) {
+        self.has_results = has_results;
+        cx.notify();
+    }
+
+    /// `toggleQueryDetails`: shows or hides the files to include and exclude, or switches them.
+    pub fn toggle_query_details(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
+        self.details_shown = show.unwrap_or(!self.details_shown);
+        cx.notify();
+    }
+
+    /// Alt+C, Alt+W, Alt+R, Alt+P and the two toggles of the files: each changes the query but
+    /// Preserve Case, which changes the replacements.
+    pub fn toggle(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
+        let flag = match toggle {
+            SearchToggle::MatchCase => &mut self.match_case,
+            SearchToggle::WholeWord => &mut self.whole_word,
+            SearchToggle::Regex => &mut self.is_regex,
+            SearchToggle::PreserveCase => &mut self.preserve_case,
+            SearchToggle::OnlyOpenEditors => &mut self.only_open_editors,
+            SearchToggle::UseExcludes => &mut self.use_excludes,
+        };
+        *flag = !*flag;
+        cx.emit(if toggle == SearchToggle::PreserveCase {
+            SearchViewEvent::ReplaceChanged
+        } else {
+            SearchViewEvent::QueryChanged
+        });
+        cx.notify();
+    }
+
     /// Puts text from the editor in the search input, escaped for a regular expression.
     pub fn set_query(&mut self, text: &str, cx: &mut Context<Self>) {
         let text = if self.is_regex {
@@ -74,7 +222,134 @@ impl SearchView {
         } else {
             text.to_owned()
         };
-        self.query.update(cx, |field, cx| field.set_text(&text, cx));
+        self.set_input(SearchInput::Query, &text, cx);
+    }
+
+    // Running the search uses these two, from the next task on.
+    #[allow(dead_code)]
+    /// The query of the search input and its toggles: `search.smartCase` makes a query in lower
+    /// case match any case.
+    pub fn text_query(&self, smart_case: bool, cx: &App) -> TextQuery {
+        TextQuery::new(
+            &self.query.read(cx).text(),
+            self.is_regex,
+            self.match_case,
+            self.whole_word,
+            smart_case,
+        )
+    }
+
+    fn field(&self, input: SearchInput) -> &Entity<TextField> {
+        match input {
+            SearchInput::Query => &self.query,
+            SearchInput::Replace => &self.replace,
+            SearchInput::Includes => &self.includes,
+            SearchInput::Excludes => &self.excludes,
+        }
+    }
+
+    /// Text put in an input: what typing there would tell the window, with the cursor at its end.
+    pub fn set_input(&mut self, input: SearchInput, text: &str, cx: &mut Context<Self>) {
+        let field = self.field(input).clone();
+        if field.read(cx).text() == text {
+            return;
+        }
+        field.update(cx, |field, cx| {
+            field.set_text(text, cx);
+            let end = text.chars().count();
+            field.select_chars(end..end, cx);
+        });
+        cx.emit(if input == SearchInput::Replace {
+            SearchViewEvent::ReplaceChanged
+        } else {
+            SearchViewEvent::QueryChanged
+        });
+    }
+
+    /// The input with the keyboard.
+    pub fn focused_input(&self, window: &Window, cx: &App) -> Option<SearchInput> {
+        [
+            SearchInput::Query,
+            SearchInput::Replace,
+            SearchInput::Includes,
+            SearchInput::Excludes,
+        ]
+        .into_iter()
+        .find(|input| self.field(*input).read(cx).is_focused(window))
+    }
+
+    /// The inputs that show, in order.
+    fn shown_inputs(&self) -> Vec<SearchInput> {
+        let mut inputs = vec![SearchInput::Query];
+        if self.replace_shown {
+            inputs.push(SearchInput::Replace);
+        }
+        if self.details_shown {
+            inputs.extend([SearchInput::Includes, SearchInput::Excludes]);
+        }
+        inputs
+    }
+
+    /// `search.focus.nextInputBox` and `previousInputBox` (Ctrl+Down, Ctrl+Up): the keyboard
+    /// goes to the next input that shows, or the one before. Returns whether it moved.
+    pub fn focus_next_input(
+        &mut self,
+        forward: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> bool {
+        let Some(input) = self.focused_input(window, cx) else {
+            return false;
+        };
+        let inputs = self.shown_inputs();
+        let Some(at) = inputs.iter().position(|shown| *shown == input) else {
+            return false;
+        };
+        let next = if forward {
+            inputs.get(at + 1)
+        } else {
+            at.checked_sub(1).and_then(|at| inputs.get(at))
+        };
+        let Some(next) = next else {
+            return false;
+        };
+        self.field(*next)
+            .clone()
+            .update(cx, |field, cx| field.focus_and_select(window, cx));
+        true
+    }
+
+    /// `history.showPrevious` and `history.showNext` (Up and Down) in the input with the
+    /// keyboard.
+    pub fn show_history(&mut self, previous: bool, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(input) = self.focused_input(window, cx) else {
+            return;
+        };
+        let value = self.field(input).read(cx).text();
+        let history = match input {
+            SearchInput::Query => &mut self.query_history,
+            SearchInput::Replace => &mut self.replace_history,
+            SearchInput::Includes => &mut self.include_history,
+            SearchInput::Excludes => &mut self.exclude_history,
+        };
+        let shown = if previous {
+            history.show_previous(&value)
+        } else {
+            Some(history.show_next(&value))
+        };
+        if let Some(text) = shown {
+            self.set_input(input, &text, cx);
+        }
+    }
+
+    #[allow(dead_code)]
+    /// `onSearchSubmit`: a search ran, and its inputs go in their histories.
+    pub fn add_to_history(&mut self, cx: &App) {
+        self.query_history.add(&self.query.read(cx).text(), false);
+        self.include_history
+            .add(&self.includes.read(cx).text(), false);
+        self.exclude_history
+            .add(&self.excludes.read(cx).text(), false);
     }
 
     /// `searchWidget.focus(select, focusReplace)`: the replace input takes the keyboard when it
@@ -92,6 +367,22 @@ impl SearchView {
         };
         field.update(cx, |field, cx| field.focus_and_select(window, cx));
     }
+
+    /// `closeReplaceInFilesWidget` (Escape in the replace input): hides it, and the keyboard
+    /// goes to the search input.
+    pub fn close_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_replace(Some(false), cx);
+        self.focus_input(false, window, cx);
+    }
+
+    fn key_context(&self) -> KeyContext {
+        let mut context = KeyContext::default();
+        context.add("searchViewletFocus");
+        if self.replace_shown {
+            context.add("replaceActive");
+        }
+        context
+    }
 }
 
 impl Focusable for SearchView {
@@ -100,39 +391,142 @@ impl Focusable for SearchView {
     }
 }
 
-impl Render for SearchView {
-    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+/// An input with its toggles inside, at the right.
+fn input_box(
+    name: &'static str,
+    field: &Entity<TextField>,
+    height: f32,
+    toggles: Vec<AnyElement>,
+    focused: bool,
+    colors: &Colors,
+) -> Div {
+    let border = if focused {
+        colors.focus_border
+    } else {
+        colors.input_border
+    };
+    div()
+        .debug_selector(move || name.into())
+        .key_context("historyNavigationWidgetFocus")
+        .flex_none()
+        .flex()
+        .items_center()
+        .h(px(height))
+        .pl(px(4.0))
+        .pr(px(2.0))
+        .rounded(px(2.0))
+        .bg(rgba(colors.input_bg))
+        .border_1()
+        .border_color(rgba(border))
+        .child(field.clone())
+        .children(toggles)
+}
+
+/// A toggle in an input, drawn as the find widget's.
+fn toggle_button(
+    name: &'static str,
+    checked: bool,
+    shape: impl IntoElement,
+    colors: &Colors,
+) -> Stateful<Div> {
+    div()
+        .id(name)
+        .debug_selector(move || name.into())
+        .flex_none()
+        .flex()
+        .items_center()
+        .justify_center()
+        .size(px(TOGGLE_SIZE))
+        .ml(px(TOGGLE_GAP))
+        .rounded(px(3.0))
+        .border_1()
+        .border_color(rgba(if checked {
+            colors.option_active_border
+        } else {
+            0
+        }))
+        .when(checked, |toggle| toggle.bg(rgba(colors.option_active_bg)))
+        .hover({
+            let hover = colors.option_hover;
+            move |style| style.bg(rgba(hover))
+        })
+        .child(shape)
+}
+
+fn shape(data: &'static str, color: u32) -> impl IntoElement {
+    svg()
+        .data(data.as_bytes())
+        .size(px(ICON_SIZE))
+        .flex_none()
+        .text_color(rgba(color))
+}
+
+impl SearchView {
+    fn toggle_element(
+        &self,
+        name: &'static str,
+        toggle: SearchToggle,
+        checked: bool,
+        icon: impl IntoElement,
+        colors: &Colors,
+        cx: &mut Context<Self>,
+    ) -> AnyElement {
+        toggle_button(name, checked, icon, colors)
+            .on_click(cx.listener(move |view, _, _, cx| view.toggle(toggle, cx)))
+            .into_any_element()
+    }
+
+    fn option_color(checked: bool, colors: &Colors) -> u32 {
+        if checked {
+            colors.option_active_fg
+        } else {
+            colors.icon
+        }
+    }
+
+    fn render_widget(&self, window: &Window, cx: &mut Context<Self>) -> Div {
         let colors = active_theme::colors(cx);
-        let title = div()
-            .flex_none()
-            .h(px(TITLE_HEIGHT))
-            .pl(px(TITLE_PADDING))
-            .flex()
-            .items_center()
-            .text_size(px(SMALL_FONT))
-            .text_color(rgba(colors.side_bar_title_fg))
-            .child("SEARCH");
-        let input = |name: &'static str, field: &Entity<TextField>| {
-            let border = if field.read(cx).is_focused(window) {
-                colors.focus_border
-            } else {
-                colors.input_border
-            };
-            div()
-                .debug_selector(move || name.into())
-                .flex_none()
-                .flex()
-                .items_center()
-                .ml(px(INPUT_LEFT))
-                .h(px(INPUT_HEIGHT))
-                .pl(px(4.0))
-                .pr(px(2.0))
-                .rounded(px(2.0))
-                .bg(rgba(colors.input_bg))
-                .border_1()
-                .border_color(rgba(border))
-                .child(field.clone())
-        };
+        let color = |checked| Self::option_color(checked, &colors);
+        let find_toggles = vec![
+            self.toggle_element(
+                "search-match-case",
+                SearchToggle::MatchCase,
+                self.match_case,
+                find_widget::icon(Icon::CaseSensitive, color(self.match_case)),
+                &colors,
+                cx,
+            ),
+            self.toggle_element(
+                "search-whole-word",
+                SearchToggle::WholeWord,
+                self.whole_word,
+                find_widget::icon(Icon::WholeWord, color(self.whole_word)),
+                &colors,
+                cx,
+            ),
+            self.toggle_element(
+                "search-regex",
+                SearchToggle::Regex,
+                self.is_regex,
+                find_widget::icon(Icon::Regex, color(self.is_regex)),
+                &colors,
+                cx,
+            ),
+        ];
+        let focused = |field: &Entity<TextField>| field.read(&*cx).is_focused(window);
+        let query_focused = focused(&self.query);
+        let replace_focused = focused(&self.replace);
+        let includes_focused = focused(&self.includes);
+        let excludes_focused = focused(&self.excludes);
+        let query = input_box(
+            "search-input",
+            &self.query,
+            INPUT_HEIGHT,
+            find_toggles,
+            query_focused,
+            &colors,
+        )
+        .ml(px(INPUT_LEFT));
         let chevron = if self.replace_shown {
             icons::CHEVRON_DOWN
         } else {
@@ -143,8 +537,8 @@ impl Render for SearchView {
             .debug_selector(|| "search-toggle-replace".into())
             .absolute()
             .left_0()
-            .top(px(WIDGET_PADDING))
-            .bottom(px(WIDGET_PADDING))
+            .top_0()
+            .bottom_0()
             .w(px(TOGGLE_REPLACE_WIDTH))
             .flex()
             .items_center()
@@ -152,29 +546,174 @@ impl Render for SearchView {
             .rounded(px(3.0))
             .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
             .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
-            .child(
-                svg()
-                    .data(chevron.as_bytes())
-                    .size(px(CHEVRON_SIZE))
-                    .text_color(rgba(colors.icon)),
-            );
-        let widget = div()
+            .child(shape(chevron, colors.icon));
+        let replace_row = self.replace_shown.then(|| {
+            let preserve_case = vec![self.toggle_element(
+                "search-preserve-case",
+                SearchToggle::PreserveCase,
+                self.preserve_case,
+                find_widget::icon(Icon::CaseUpper, color(self.preserve_case)),
+                &colors,
+                cx,
+            )];
+            let enabled = self.has_results;
+            let replace_all = div()
+                .id("search-replace-all")
+                .debug_selector(|| "search-replace-all".into())
+                .flex_none()
+                .flex()
+                .items_center()
+                .justify_center()
+                .ml(px(ACTION_GAP))
+                .size(px(TOGGLE_SIZE))
+                .rounded(px(5.0))
+                .when(enabled, |button| {
+                    button
+                        .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+                        .on_click(cx.listener(|_, _, _, cx| cx.emit(SearchViewEvent::ReplaceAll)))
+                })
+                .child(find_widget::icon(
+                    Icon::ReplaceAll,
+                    if enabled {
+                        colors.icon
+                    } else {
+                        colors.icon_disabled
+                    },
+                ));
+            div()
+                .flex_none()
+                .flex()
+                .flex_row()
+                .items_center()
+                .ml(px(INPUT_LEFT))
+                .child(
+                    input_box(
+                        "search-replace-input",
+                        &self.replace,
+                        INPUT_HEIGHT,
+                        preserve_case,
+                        replace_focused,
+                        &colors,
+                    )
+                    .flex_1()
+                    .min_w(px(0.0)),
+                )
+                .child(
+                    div()
+                        .h(px(ACTION_HEIGHT))
+                        .flex()
+                        .items_center()
+                        .child(replace_all),
+                )
+        });
+        let search_widget = div()
+            .relative()
+            .flex_none()
+            .flex()
+            .flex_col()
+            .gap(px(REPLACE_GAP))
+            .child(toggle_replace)
+            .child(query)
+            .children(replace_row);
+        let more = div()
+            .id("search-toggle-details")
+            .debug_selector(|| "search-toggle-details".into())
+            .absolute()
+            .top_0()
+            .right(px(MORE_RIGHT))
+            .w(px(MORE_WIDTH))
+            .h(px(MORE_HEIGHT))
+            .flex()
+            .items_center()
+            .justify_center()
+            .on_click(cx.listener(|view, _, _, cx| view.toggle_query_details(None, cx)))
+            .child(shape(icons::ELLIPSIS, colors.icon));
+        let label = |text: &'static str| {
+            div()
+                .pt(px(LABEL_PADDING))
+                .text_size(px(SMALL_FONT))
+                .text_color(rgba(colors.side_bar_fg))
+                .whitespace_nowrap()
+                .overflow_hidden()
+                .text_ellipsis()
+                .child(text)
+        };
+        let files = self.details_shown.then(|| {
+            let open_editors = vec![self.toggle_element(
+                "search-only-open-editors",
+                SearchToggle::OnlyOpenEditors,
+                self.only_open_editors,
+                shape(icons::BOOK_OPEN, color(self.only_open_editors)),
+                &colors,
+                cx,
+            )];
+            let use_excludes = vec![self.toggle_element(
+                "search-use-excludes",
+                SearchToggle::UseExcludes,
+                self.use_excludes,
+                shape(icons::FUNNEL_X, color(self.use_excludes)),
+                &colors,
+                cx,
+            )];
+            div()
+                .flex()
+                .flex_col()
+                .pb(px(LABEL_PADDING))
+                .child(label("files to include"))
+                .child(input_box(
+                    "search-includes",
+                    &self.includes,
+                    PATTERN_HEIGHT,
+                    open_editors,
+                    includes_focused,
+                    &colors,
+                ))
+                .child(label("files to exclude"))
+                .child(input_box(
+                    "search-excludes",
+                    &self.excludes,
+                    PATTERN_HEIGHT,
+                    use_excludes,
+                    excludes_focused,
+                    &colors,
+                ))
+        });
+        let details = div()
+            .debug_selector(|| "search-details".into())
             .relative()
+            .flex_none()
+            .min_h(px(DETAILS_MIN_HEIGHT))
+            .ml(px(INPUT_LEFT))
+            .child(more)
+            .children(files);
+        div()
             .flex_none()
             .flex()
             .flex_col()
             .ml(px(WIDGET_LEFT))
             .mr(px(WIDGET_RIGHT))
             .py(px(WIDGET_PADDING))
-            .gap(px(REPLACE_GAP))
-            .child(toggle_replace)
-            .child(input("search-input", &self.query))
-            .when(self.replace_shown, |widget| {
-                widget.child(input("search-replace-input", &self.replace))
-            });
+            .child(search_widget)
+            .child(details)
+    }
+}
+
+impl Render for SearchView {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        let colors = active_theme::colors(cx);
+        let title = div()
+            .flex_none()
+            .h(px(TITLE_HEIGHT))
+            .pl(px(TITLE_PADDING))
+            .flex()
+            .items_center()
+            .text_size(px(SMALL_FONT))
+            .text_color(rgba(colors.side_bar_title_fg))
+            .child("SEARCH");
+        let widget = self.render_widget(window, cx);
         div()
             .debug_selector(|| "search-view".into())
-            .key_context("searchViewletFocus")
+            .key_context(self.key_context())
             .track_focus(&self.focus)
             .size_full()
             .flex()
@@ -184,7 +723,7 @@ impl Render for SearchView {
     }
 }
 
-/// The commands that open the Search view.
+/// The commands of the Search view.
 impl Shell {
     /// `workbench.view.search`: shows the Search view and puts the keyboard in its search input.
     pub fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
@@ -237,6 +776,67 @@ impl Shell {
         self.active_view()?.read(cx).editor.search_seed(allow_word)
     }
 
+    /// `toggleSearchCaseSensitive` (Alt+C), `toggleSearchWholeWord` (Alt+W),
+    /// `toggleSearchRegex` (Alt+R) and `toggleSearchPreserveCase` (Alt+P).
+    pub fn toggle_search_case_sensitive(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search(SearchToggle::MatchCase, cx);
+    }
+
+    pub fn toggle_search_whole_word(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search(SearchToggle::WholeWord, cx);
+    }
+
+    pub fn toggle_search_regex(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search(SearchToggle::Regex, cx);
+    }
+
+    pub fn toggle_search_preserve_case(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search(SearchToggle::PreserveCase, cx);
+    }
+
+    fn toggle_search(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.toggle(toggle, cx));
+    }
+
+    /// `workbench.action.search.toggleQueryDetails` (Ctrl+Shift+J).
+    pub fn toggle_query_details(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.toggle_query_details(None, cx));
+    }
+
+    /// `closeReplaceInFilesWidget` (Escape in the replace input).
+    pub fn close_replace_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.close_replace(window, cx));
+    }
+
+    /// `search.focus.nextInputBox` (Ctrl+Down).
+    pub fn focus_next_search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| {
+            view.focus_next_input(true, window, cx);
+        });
+    }
+
+    /// `search.focus.previousInputBox` (Ctrl+Up).
+    pub fn focus_previous_search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| {
+            view.focus_next_input(false, window, cx);
+        });
+    }
+
+    /// `history.showPrevious` (Up) in the Search view's inputs.
+    pub fn show_previous_in_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.show_history(true, window, cx));
+    }
+
+    /// `history.showNext` (Down).
+    pub fn show_next_in_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.show_history(false, window, cx));
+    }
+
     /// A click on the Search item: hides the side bar while it shows the Search view.
     pub fn click_search_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Search {
diff --git a/crates/ui/src/search_view/history.rs b/crates/ui/src/search_view/history.rs
index aaffa8a..418f448 100644
--- a/crates/ui/src/search_view/history.rs
+++ b/crates/ui/src/search_view/history.rs
@@ -3,6 +3,196 @@
 //! `navigator.ts`) and the history part of `HistoryInputBox`
 //! (`src/vs/base/browser/ui/inputbox/inputBox.ts`). MIT, Copyright (c) Microsoft Corporation.
 
+/// The inputs keep 100 entries each.
+pub const HISTORY_LIMIT: usize = 100;
+
+/// The entries, oldest first, and where the navigation is: `-1` before the first, `len` after
+/// the last, as `ArrayNavigator`'s index.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct HistoryNavigator {
+    items: Vec<String>,
+    limit: usize,
+    index: isize,
+}
+
+impl HistoryNavigator {
+    /// `new HistoryNavigator(new Set(items), limit)`: the navigation starts after the last.
+    pub fn new(items: impl IntoIterator<Item = String>, limit: usize) -> Self {
+        let mut navigator = Self {
+            items: Vec::new(),
+            limit,
+            index: 0,
+        };
+        for item in items {
+            navigator.items.retain(|old| *old != item);
+            navigator.items.push(item);
+        }
+        navigator.changed();
+        navigator
+    }
+
+    /// `getHistory()`.
+    pub fn items(&self) -> &[String] {
+        &self.items
+    }
+
+    /// `add`: at the end, moved there when it was already in; the navigation starts again.
+    pub fn add(&mut self, item: &str) {
+        self.items.retain(|old| old != item);
+        self.items.push(item.to_owned());
+        self.changed();
+    }
+
+    /// `next()`: past the last it gives nothing.
+    pub fn next(&mut self) -> Option<String> {
+        self.index = (self.index + 1).min(self.end());
+        self.current()
+    }
+
+    /// `previous()`: nothing at the first, where it stays.
+    pub fn previous(&mut self) -> Option<String> {
+        if self.position() != Some(0) {
+            self.index = (self.index - 1).max(-1);
+            return self.current();
+        }
+        None
+    }
+
+    pub fn current(&self) -> Option<String> {
+        usize::try_from(self.index)
+            .ok()
+            .and_then(|index| self.items.get(index))
+            .cloned()
+    }
+
+    pub fn first(&mut self) -> Option<String> {
+        self.index = 0;
+        self.current()
+    }
+
+    pub fn last(&mut self) -> Option<String> {
+        self.index = self.end() - 1;
+        self.current()
+    }
+
+    pub fn is_first(&self) -> bool {
+        self.position() == Some(0)
+    }
+
+    pub fn is_last(&self) -> bool {
+        self.position().is_some_and(|at| at + 1 >= self.items.len())
+    }
+
+    pub fn is_nowhere(&self) -> bool {
+        self.current().is_none()
+    }
+
+    pub fn has(&self, item: &str) -> bool {
+        self.items.iter().any(|old| old == item)
+    }
+
+    pub fn clear(&mut self) {
+        self.items.clear();
+        self.changed();
+    }
+
+    fn end(&self) -> isize {
+        isize::try_from(self.items.len()).unwrap_or(isize::MAX)
+    }
+
+    /// `_currentPosition()`.
+    fn position(&self) -> Option<usize> {
+        let current = self.current()?;
+        self.items.iter().position(|item| *item == current)
+    }
+
+    /// `_onChange`: keeps the last `limit` and starts after the last.
+    fn changed(&mut self) {
+        if self.items.len() > self.limit {
+            let cut = self.items.len() - self.limit;
+            self.items.drain(..cut);
+        }
+        self.index = self.end();
+    }
+}
+
+/// An input's history, as `HistoryInputBox` moves through it.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct InputHistory {
+    navigator: HistoryNavigator,
+}
+
+impl Default for InputHistory {
+    fn default() -> Self {
+        Self::new(Vec::new())
+    }
+}
+
+impl InputHistory {
+    pub fn new(items: Vec<String>) -> Self {
+        Self {
+            navigator: HistoryNavigator::new(items, HISTORY_LIMIT),
+        }
+    }
+
+    pub fn items(&self) -> &[String] {
+        self.navigator.items()
+    }
+
+    /// `addToHistory(always)`: the value, unless it is empty or, without `always`, the entry
+    /// the navigation is on.
+    pub fn add(&mut self, value: &str, always: bool) {
+        if !value.is_empty() && (always || Some(value.to_owned()) != self.current_value()) {
+            self.navigator.add(value);
+        }
+    }
+
+    /// `showPreviousValue` (Up): the entry before, the value first kept when it is new. `None`
+    /// leaves the input as it is.
+    pub fn show_previous(&mut self, value: &str) -> Option<String> {
+        if !self.navigator.has(value) {
+            self.add(value, false);
+        }
+        let mut previous = self.previous_value();
+        if previous.as_deref() == Some(value) {
+            previous = self.previous_value();
+        }
+        previous
+    }
+
+    /// `showNextValue` (Down): the entry after, or an empty input past the last.
+    pub fn show_next(&mut self, value: &str) -> String {
+        if !self.navigator.has(value) {
+            self.add(value, false);
+        }
+        let mut next = self.navigator.next();
+        if next.as_deref() == Some(value) {
+            next = self.navigator.next();
+        }
+        next.unwrap_or_default()
+    }
+
+    /// `getCurrentValue`: the entry the navigation is on, or the last, stepping past it.
+    fn current_value(&mut self) -> Option<String> {
+        match self.navigator.current() {
+            Some(current) if !current.is_empty() => Some(current),
+            _ => {
+                let last = self.navigator.last();
+                self.navigator.next();
+                last
+            }
+        }
+    }
+
+    /// `getPreviousValue`.
+    fn previous_value(&mut self) -> Option<String> {
+        self.navigator
+            .previous()
+            .filter(|value| !value.is_empty())
+            .or_else(|| self.navigator.first())
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the search widget's toggles, files to include and exclude, and history
```

---

### Task 9: The Search view searches on type, streams what it finds and says how much

Commits on `wip/p24-plan`: `97c7359` (test(ui): the Search view searches on type, streams what it finds and says how much) and `04b6c4f` (feat(ui): the Search view searches on type, streams what it finds and says how much).

**Files:**
- Create: `crates/ui/src/search_view/message.rs`, `crates/ui/src/search_view/run.rs`
- Modify: `Cargo.lock`, `crates/search/src/text.rs`, `crates/state/src/lib.rs`, `crates/state/src/workspace.rs`, `crates/theme/src/defaults.rs`, `crates/ui/Cargo.toml`, `crates/ui/src/colors.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/history.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/search/src/text.rs`, `crates/state/src/workspace.rs`, `crates/ui/src/search_view/message.rs`, `crates/ui/src/search_view/run.rs`

**Interfaces:**
- Consumes: Task 3's `search_text`, `TextSearch`, `OpenText`; Task 6's `SearchResults`; Task 8's inputs, toggles and `SearchHistory`; `state::WorkspaceState`.
- Produces: in `crates/state/src/workspace.rs`: `struct SearchState`, `struct SearchHistory`; in `crates/ui/src/search_view.rs`: `mod message`, `SearchView::clear_results()`, `SearchView::restore()`, `SearchView::state()`; in `crates/ui/src/search_view/message.rs`: `const MAX_RESULTS_WARNING`, `enum MessageLink`, `enum MessagePart`, `struct Found`, `struct Scope`, `result_count()`, `message()`; in `crates/ui/src/search_view/run.rs`: `struct RunningSearch`, `Shell::search_view_event()`, `Shell::run_search()`, `Shell::search_running()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/search/src/text.rs b/crates/search/src/text.rs
index c6a3815..2f2a683 100644
--- a/crates/search/src/text.rs
+++ b/crates/search/src/text.rs
@@ -970,6 +970,17 @@ mod tests {
         assert_eq!(total, 4);
         assert!(summary.limit_hit);
         assert_eq!(summary.matches, 4);
+        // A file that fills the limit exactly does not hit it; the next file with a match does.
+        search.max_results = Some(3);
+        let (found, summary) = run(&search, &[]);
+        assert_eq!(
+            found
+                .iter()
+                .map(|(_, result)| result.count())
+                .sum::<usize>(),
+            3
+        );
+        assert!(summary.limit_hit);
         search.max_results = Some(6);
         let (_, summary) = run(&search, &[]);
         assert!(!summary.limit_hit);
diff --git a/crates/state/src/workspace.rs b/crates/state/src/workspace.rs
index e41c0de..ad11a58 100644
--- a/crates/state/src/workspace.rs
+++ b/crates/state/src/workspace.rs
@@ -115,6 +115,29 @@ mod tests {
     use super::*;
     use crate::StateStore;
 
+    #[test]
+    fn the_search_view_reads_back_and_starts_with_the_excludes_on() {
+        let state = WorkspaceState {
+            search: SearchState {
+                query: "needle".into(),
+                regex: true,
+                history: SearchHistory {
+                    search: vec!["a".into(), "needle".into()],
+                    ..SearchHistory::default()
+                },
+                ..SearchState::default()
+            },
+            ..WorkspaceState::default()
+        };
+        let json = serde_json::to_string(&state).unwrap();
+        assert_eq!(
+            serde_json::from_str::<WorkspaceState>(&json).unwrap(),
+            state
+        );
+        let old: WorkspaceState = serde_json::from_str(r#"{ "scroll_top": 1.0 }"#).unwrap();
+        assert!(old.search.use_excludes);
+    }
+
     #[test]
     fn the_id_is_vscodes_md5_of_the_path_and_the_birth_time() {
         // `createHash('md5').update('d:\\dev\\xscode').update('1734567890123')`.
@@ -173,6 +196,7 @@ mod tests {
                 preserve_case: true,
             },
             editors: None,
+            search: SearchState::default(),
         };
         store.save_workspace(&a, &state).unwrap();
         assert_eq!(store.load_workspace(&a).unwrap(), state);
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 0344c8a..2e050dc 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -9,9 +9,11 @@
 // Running the search adds to the histories and keeps them, from the next task on.
 #[allow(dead_code)]
 pub mod history;
+pub mod message;
 // The view shows the results from the results tree on; until then they are only tested.
 #[allow(dead_code)]
 pub mod results;
+mod run;
 
 use gpui::{
     AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
@@ -1118,16 +1120,11 @@ mod tests {
         cx.simulate_modifiers_change(Modifiers::none());
         cx.run_until_parked();
         assert!(view(&shell, cx, |view, _, _| view.preserve_case));
-        use SearchViewEvent::{QueryChanged, ReplaceChanged};
+        // The toggles search again at once.
+        use SearchViewEvent::{ReplaceChanged, Submit};
         assert_eq!(
             seen.borrow()[3..],
-            [
-                QueryChanged,
-                QueryChanged,
-                QueryChanged,
-                QueryChanged,
-                ReplaceChanged
-            ]
+            [Submit, Submit, Submit, Submit, ReplaceChanged]
         );
     }
 
diff --git a/crates/ui/src/search_view/message.rs b/crates/ui/src/search_view/message.rs
new file mode 100644
index 0000000..860edbd
--- /dev/null
+++ b/crates/ui/src/search_view/message.rs
@@ -0,0 +1,98 @@
+//! The line under the Search view's inputs: how many results, or why there are none, with the
+//! links that VS Code 1.150.0's `searchView.ts` puts there (`updateSearchResultCount`,
+//! `onSearchComplete`, `buildResultCountMessage`). MIT, Copyright (c) Microsoft Corporation.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn text(parts: &[MessagePart]) -> String {
+        parts
+            .iter()
+            .map(|part| match part {
+                MessagePart::Text(text) => text.clone(),
+                MessagePart::Link(label, _) => format!("[{label}]"),
+            })
+            .collect()
+    }
+
+    fn scope(includes: &str, excludes: &str) -> Scope {
+        Scope {
+            includes: includes.into(),
+            excludes: excludes.into(),
+            only_open_editors: false,
+            use_excludes: true,
+        }
+    }
+
+    fn found(matches: usize, files: usize) -> Found {
+        Found {
+            files,
+            matches,
+            ..Found::default()
+        }
+    }
+
+    #[test]
+    fn the_count_says_result_or_results_and_file_or_files() {
+        assert_eq!(result_count(1, 1), "1 result in 1 file");
+        assert_eq!(result_count(1, 2), "1 result in 2 files");
+        assert_eq!(result_count(2, 1), "2 results in 1 file");
+        assert_eq!(result_count(5, 3), "5 results in 3 files");
+    }
+
+    #[test]
+    fn results_show_the_count_and_what_was_left_out() {
+        let parts = message(&found(3, 2), false, &scope("", ""));
+        assert_eq!(text(&parts), "3 results in 2 files");
+        let wide = Scope {
+            only_open_editors: true,
+            use_excludes: false,
+            ..scope("", "")
+        };
+        assert_eq!(
+            text(&message(&found(1, 1), true, &wide)),
+            "1 result in 1 file - exclude settings and ignore files are disabled ([enable]) - \
+             searching only in open files ([disable])"
+        );
+    }
+
+    #[test]
+    fn nothing_found_says_where_it_looked_and_what_to_do() {
+        let none = found(0, 0);
+        assert!(message(&none, false, &scope("", "")).is_empty());
+        assert_eq!(
+            text(&message(&none, true, &scope("", ""))),
+            "No results found. Review your configured exclusions and check your gitignore files \
+             - [Open Settings]"
+        );
+        assert_eq!(
+            text(&message(&none, true, &scope("src", "*.md"))),
+            "No results found in 'src' excluding '*.md' - [Search again in all files]"
+        );
+        assert_eq!(
+            text(&message(&none, true, &scope("src", ""))),
+            "No results found in 'src' - [Search again in all files]"
+        );
+        assert_eq!(
+            text(&message(&none, true, &scope("", "*.md"))),
+            "No results found excluding '*.md' - [Search again in all files]"
+        );
+        let open = Scope {
+            only_open_editors: true,
+            ..scope("a", "")
+        };
+        assert_eq!(
+            text(&message(&none, true, &open)),
+            "No results found in open editors matching 'a' - [Search again in all files]"
+        );
+        let cancelled = Found {
+            cancelled: true,
+            ..none
+        };
+        assert_eq!(
+            text(&message(&cancelled, true, &scope("src", ""))),
+            "Search was canceled before any results could be found - [Search again]"
+        );
+    }
+}
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
new file mode 100644
index 0000000..31392be
--- /dev/null
+++ b/crates/ui/src/search_view/run.rs
@@ -0,0 +1,297 @@
+//! Running the Search view's search, as VS Code 1.150.0's `searchView.ts` does
+//! (`triggerQueryChange`, `onQueryTriggered`, `onSearchComplete`): on type after
+//! `search.searchOnTypeDebouncePeriod`, at once on Enter or a toggle. The search runs on the
+//! background executor and hands over each file's matches as it finds them; the window takes
+//! what was found ten times a second and when the search ends, so a large folder never blocks
+//! it. A new search stops the last.
+//! MIT, Copyright (c) Microsoft Corporation.
+
+#[cfg(test)]
+mod tests {
+    use std::fs;
+    use std::path::Path;
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
+    use state::StateStore;
+    use tempfile::{TempDir, tempdir};
+
+    use super::*;
+    use crate::search_view::SearchView;
+
+    struct Setup {
+        user: TempDir,
+        project: TempDir,
+    }
+
+    /// A folder with `hello` four times in three files, and once in a file of its own kind.
+    fn setup() -> Setup {
+        let project = tempdir().unwrap();
+        fs::create_dir(project.path().join("src")).unwrap();
+        fs::write(project.path().join("a.txt"), "hello world\nhello again\n").unwrap();
+        fs::write(project.path().join("src/b.rs"), "fn hello() {}\n").unwrap();
+        fs::write(project.path().join("notes.md"), "Hello\n").unwrap();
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
+            shell.keep_backups_in(&user);
+            shell.start_up(Some(folder), None, window, cx);
+            shell
+        });
+        cx.run_until_parked();
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn view<R>(
+        shell: &Entity<Shell>,
+        cx: &mut VisualTestContext,
+        read: impl FnOnce(&SearchView, &gpui::App) -> R,
+    ) -> R {
+        cx.update(|_, cx| read(shell.read(cx).search_view.read(cx), cx))
+    }
+
+    /// Files and matches found.
+    fn found(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (usize, usize) {
+        view(shell, cx, |view, _| (view.found.files, view.found.matches))
+    }
+
+    fn message(cx: &mut VisualTestContext, shell: &Entity<Shell>) -> String {
+        view(shell, cx, |view, _| {
+            super::super::message::message(&view.found, view.done, &view.scope)
+                .into_iter()
+                .map(|part| match part {
+                    MessagePart::Text(text) => text,
+                    MessagePart::Link(label, _) => format!("[{label}]"),
+                })
+                .collect()
+        })
+    }
+
+    fn press_alt(keys: &str, cx: &mut VisualTestContext) {
+        let alt = Modifiers {
+            alt: true,
+            ..Modifiers::none()
+        };
+        cx.simulate_modifiers_change(alt);
+        cx.simulate_keystrokes(keys);
+        cx.simulate_modifiers_change(Modifiers::none());
+        cx.run_until_parked();
+    }
+
+    use super::super::message::MessagePart;
+
+    #[gpui::test]
+    fn typing_searches_once_typing_stops(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_input("hello");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (0, 0));
+        cx.executor().advance_clock(Duration::from_millis(300));
+        cx.run_until_parked();
+        // Smart case is off: `Hello` matches too.
+        assert_eq!(found(&shell, cx), (3, 4));
+        assert_eq!(message(cx, &shell), "4 results in 3 files");
+        assert!(cx.debug_bounds("search-messages").is_some());
+        assert!(!view(&shell, cx, |view, _| view.running.is_some()));
+        let history = view(&shell, cx, |view, _| view.query_history.items().to_vec());
+        assert_eq!(history, ["hello"]);
+    }
+
+    #[gpui::test]
+    fn enter_and_the_toggles_search_at_once(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_input("Hello");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (3, 4));
+        press_alt("alt-c", cx);
+        assert_eq!(found(&shell, cx), (1, 1));
+        press_alt("alt-c", cx);
+        assert_eq!(found(&shell, cx), (3, 4));
+        // `Hell` is in each, but never a whole word.
+        press_alt("alt-w", cx);
+        cx.simulate_keystrokes("backspace enter");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (0, 0));
+    }
+
+    #[gpui::test]
+    fn nothing_found_says_why_and_offers_the_settings(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_input("absent");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(
+            message(cx, &shell),
+            "No results found. Review your configured exclusions and check your gitignore files \
+             - [Open Settings]"
+        );
+        assert!(cx.debug_bounds("search-link-Open Settings").is_some());
+    }
+
+    #[gpui::test]
+    fn files_to_include_narrow_the_search_until_searched_again_in_all(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_input("hello");
+        cx.simulate_keystrokes("ctrl-shift-j ctrl-down");
+        cx.simulate_input("src");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (1, 1));
+        cx.simulate_keystrokes("ctrl-down");
+        cx.simulate_input("*.rs");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (0, 0));
+        assert_eq!(
+            message(cx, &shell),
+            "No results found in 'src' excluding '*.rs' - [Search again in all files]"
+        );
+        let link = cx
+            .debug_bounds("search-link-Search again in all files")
+            .unwrap();
+        cx.simulate_click(link.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (3, 4));
+        let includes = view(&shell, cx, |view, cx| view.includes.read(cx).text());
+        assert_eq!(includes, "");
+    }
+
+    #[gpui::test]
+    fn open_editors_are_searched_with_their_unsaved_text(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.run("workbench.action.files.newUntitledFile", window, cx);
+            })
+        });
+        cx.simulate_input("hello there");
+        cx.run_until_parked();
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
+        cx.simulate_input("hello");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (4, 5));
+        let untitled = view(&shell, cx, |view, _| {
+            view.results
+                .file(Path::new("Untitled-1"))
+                .map(|file| file.count())
+        });
+        assert_eq!(untitled, Some(1));
+        // Only in the open editors.
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    view.toggle(SearchToggle::OnlyOpenEditors, cx)
+                });
+            })
+        });
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (1, 1));
+        assert_eq!(
+            message(cx, &shell),
+            "1 result in 1 file - searching only in open files ([disable])"
+        );
+    }
+
+    #[gpui::test]
+    fn a_regular_expression_that_does_not_parse_says_why(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        press_alt("alt-r", cx);
+        cx.simulate_input("(hello");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        let error = view(&shell, cx, |view, _| view.query_error.clone());
+        assert!(error.is_some_and(|error| error.contains("unclosed group")));
+        assert_eq!(found(&shell, cx), (0, 0));
+    }
+
+    #[gpui::test]
+    fn the_result_limit_cuts_the_search_and_says_so(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.update(|_, cx| shell.update(cx, |shell, _| shell.settings.search.max_results = Some(2)));
+        cx.simulate_input("hello");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        let (files, matches) = found(&shell, cx);
+        assert!(matches <= 2 && files >= 1, "{files} {matches}");
+        assert!(view(&shell, cx, |view, _| view.found.limit_hit));
+        let shown = cx.debug_bounds("search-messages").unwrap();
+        assert!(shown.size.height.as_f32() > 20.0);
+    }
+
+    #[gpui::test]
+    fn a_new_search_stops_the_last(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    view.set_input(SearchInput::Query, "hello", cx);
+                });
+                shell.run_search(cx);
+                assert!(shell.search_running(cx));
+                shell.search_view.update(cx, |view, cx| {
+                    view.set_input(SearchInput::Query, "fn", cx);
+                });
+                shell.run_search(cx);
+            })
+        });
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (1, 1));
+        assert!(!shell.read_with(cx, |shell, cx| shell.search_running(cx)));
+    }
+
+    #[gpui::test]
+    fn the_view_is_kept_for_the_folder(cx: &mut TestAppContext) {
+        let setup = setup();
+        {
+            let (shell, cx) = start(cx, &setup);
+            cx.simulate_input("hello");
+            cx.simulate_keystrokes("enter ctrl-shift-j");
+            press_alt("alt-r", cx);
+            cx.update(|_, cx| shell.update(cx, |shell, cx| shell.save_workspace_state(cx)));
+            // The state file is open while the window is.
+            cx.update(|window, _| window.remove_window());
+            cx.run_until_parked();
+            drop(shell);
+        }
+        cx.run_until_parked();
+        let (shell, cx) = start(cx, &setup);
+        let (query, regex, details, history) = view(&shell, cx, |view, cx| {
+            (
+                view.query.read(cx).text(),
+                view.is_regex,
+                view.details_shown,
+                view.query_history.items().to_vec(),
+            )
+        });
+        assert_eq!(query, "hello");
+        assert!(regex && details);
+        assert_eq!(history, ["hello"]);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`.
Expect: does not compile: 45 errors, such as "cannot find function `message`", "cannot find function `result_count`", "cannot find type `Found`" and "no field `results` on type `&search_view::SearchView`".

- [ ] **Step 3: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 53cf3a2..30cc080 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -5853,6 +5853,7 @@ dependencies = [
  "buffer",
  "editor",
  "encoding",
+ "futures",
  "fuzzy",
  "globset",
  "gpui",
diff --git a/crates/search/src/text.rs b/crates/search/src/text.rs
index 2f2a683..37d8515 100644
--- a/crates/search/src/text.rs
+++ b/crates/search/src/text.rs
@@ -521,7 +521,8 @@ impl State<'_> {
                 self.stop.store(true, Ordering::Relaxed);
                 return;
             }
-            if before + count >= max {
+            // Reaching the limit is not hitting it: only a match past it is.
+            if before + count > max {
                 let mut left = max - before;
                 result.matches.retain_mut(|found| {
                     if left == 0 {
@@ -531,11 +532,8 @@ impl State<'_> {
                     left -= found.ranges.len();
                     true
                 });
-                self.limit_hit
-                    .store(before + count > max, Ordering::Relaxed);
-                if before + count > max {
-                    self.matches.store(max, Ordering::SeqCst);
-                }
+                self.limit_hit.store(true, Ordering::Relaxed);
+                self.matches.store(max, Ordering::SeqCst);
                 self.stop.store(true, Ordering::Relaxed);
             }
         } else {
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 833155f..53c41e3 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -25,4 +25,4 @@ pub use window::{
     DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
     validate,
 };
-pub use workspace::{FindState, WorkspaceId, WorkspaceState, md5_hex};
+pub use workspace::{FindState, SearchHistory, SearchState, WorkspaceId, WorkspaceState, md5_hex};
diff --git a/crates/state/src/workspace.rs b/crates/state/src/workspace.rs
index ad11a58..2f5bc5f 100644
--- a/crates/state/src/workspace.rs
+++ b/crates/state/src/workspace.rs
@@ -86,9 +86,64 @@ pub struct FindState {
     pub preserve_case: bool,
 }
 
+/// The Search view as VS Code keeps it per workspace: its inputs and toggles (the view state's
+/// `query.contentPattern`, `query.replaceText`, `query.folderIncludes`, `query.folderExclusions`,
+/// `query.regex`, `query.wholeWords`, `query.caseSensitive`, `query.preserveCase`,
+/// `query.onlyOpenEditors`, `query.useExcludesAndIgnoreFiles`, `view.showReplace` and
+/// `query.queryDetailsExpanded`), and what was typed in them before (`search.history.mru`).
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct SearchState {
+    pub query: String,
+    pub replace: String,
+    pub includes: String,
+    pub excludes: String,
+    pub regex: bool,
+    pub whole_word: bool,
+    pub match_case: bool,
+    pub preserve_case: bool,
+    pub only_open_editors: bool,
+    pub use_excludes: bool,
+    pub show_replace: bool,
+    pub details_expanded: bool,
+    pub history: SearchHistory,
+}
+
+impl Default for SearchState {
+    /// A new view: Use Exclude Settings and Ignore Files is on.
+    fn default() -> Self {
+        Self {
+            query: String::new(),
+            replace: String::new(),
+            includes: String::new(),
+            excludes: String::new(),
+            regex: false,
+            whole_word: false,
+            match_case: false,
+            preserve_case: false,
+            only_open_editors: false,
+            use_excludes: true,
+            show_replace: false,
+            details_expanded: false,
+            history: SearchHistory::default(),
+        }
+    }
+}
+
+/// What was typed in each of the Search view's inputs, the oldest first.
+#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct SearchHistory {
+    pub search: Vec<String>,
+    pub replace: Vec<String>,
+    pub include: Vec<String>,
+    pub exclude: Vec<String>,
+}
+
 /// What is kept for a workspace: the explorer's open folders, relative to the workspace folder
 /// with `/` between their parts, and how far it was scrolled (VS Code's
-/// `workbench.explorer.treeViewState`); find's options; the editor groups and their tabs. Before
+/// `workbench.explorer.treeViewState`); find's options; the editor groups and their tabs; the
+/// Search view. Before
 /// tabs, only the file that was open was kept.
 #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
 #[serde(default)]
@@ -98,6 +153,7 @@ pub struct WorkspaceState {
     pub open_file: Option<PathBuf>,
     pub find: FindState,
     pub editors: Option<EditorsState>,
+    pub search: SearchState,
 }
 
 impl WorkspaceState {
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 5e2f947..db75863 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -958,6 +958,24 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Transparent("foreground", 0.7),
         ],
     ),
+    (
+        "textLink.foreground",
+        [
+            Hex(0x3794ffff),
+            Hex(0x006ab1ff),
+            Hex(0x21a6ffff),
+            Hex(0x0f4a85ff),
+        ],
+    ),
+    (
+        "search.resultsInfoForeground",
+        [
+            Transparent("foreground", 0.65),
+            Ref("foreground"),
+            Ref("foreground"),
+            Ref("foreground"),
+        ],
+    ),
     (
         "pickerGroup.foreground",
         [
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index e202485..610bf91 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -30,6 +30,7 @@ windows-sys = { version = "0.101.0", features = [
 ] }
 globset = "0.4.22"
 ignore = "0.4.35"
+futures = "0.3.34"
 
 [dev-dependencies]
 gpui = { workspace = true, features = ["test-support"] }
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index caba060..5df795f 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -527,6 +527,10 @@ pub struct Colors {
     pub keybinding_label_border: u32,
     pub keybinding_label_bottom_border: u32,
     pub progress_bar_bg: u32,
+    /// `search.resultsInfoForeground`: the Search view's line of results.
+    pub search_results_info_fg: u32,
+    /// `textLink.foreground`.
+    pub text_link_fg: u32,
     pub widget_shadow: u32,
     pub widget_border_outer: u32,
     /// The find widget.
@@ -688,6 +692,8 @@ impl Colors {
             keybinding_label_border: opaque(BORDER_STRONG),
             keybinding_label_bottom_border: opaque(BORDER_HOVER),
             progress_bar_bg: opaque(BORDER_ACTIVE),
+            search_results_info_fg: opaque(TEXT_MUTED),
+            text_link_fg: opaque(TEXT_LINK),
             widget_shadow: MODAL_OVERLAY,
             widget_border_outer: opaque(BORDER_DEFAULT),
             option_active_bg: opaque(SURFACE_SELECTED),
@@ -872,6 +878,8 @@ impl Colors {
             keybinding_label_border: color("keybindingLabel.border"),
             keybinding_label_bottom_border: color("keybindingLabel.bottomBorder"),
             progress_bar_bg: color("progressBar.background"),
+            search_results_info_fg: color("search.resultsInfoForeground"),
+            text_link_fg: color("textLink.foreground"),
             widget_shadow: color("widget.shadow"),
             widget_border_outer: color("widget.border"),
             option_active_bg: color("inputOption.activeBackground"),
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 2e050dc..4da9e6f 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -6,8 +6,6 @@
 //! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
 //! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
-// Running the search adds to the histories and keeps them, from the next task on.
-#[allow(dead_code)]
 pub mod history;
 pub mod message;
 // The view shows the results from the results tree on; until then they are only tested.
@@ -21,15 +19,19 @@ use gpui::{
     StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
 };
 use search::TextQuery;
-use state::SideBarView;
+use state::{SearchHistory, SearchState, SideBarView};
 
 use crate::active_theme;
 use crate::colors::Colors;
 use crate::find_widget::{self, Icon};
 use crate::icons;
+use crate::keymap::RunCommand;
 use crate::shell::Shell;
-use crate::text_field::{FieldEvent, TextField};
+use crate::text_field::{self, FieldEvent, TextField};
 use history::InputHistory;
+use message::{Found, MessageLink, MessagePart, Scope};
+use results::SearchResults;
+use run::RunningSearch;
 
 const TITLE_HEIGHT: f32 = 35.0;
 const TITLE_PADDING: f32 = 20.0;
@@ -58,14 +60,23 @@ const MORE_RIGHT: f32 = -2.0;
 /// The files to include and exclude: 25 px inputs under 11 px labels with 4 px above.
 const PATTERN_HEIGHT: f32 = 25.0;
 const LABEL_PADDING: f32 = 4.0;
-
-/// What the view tells the window: the query changed (Search on type), the replace text changed
-/// (the previews), Replace All was clicked.
+/// `.messages` 5 px up into the widget's padding, `.message` 22 px in with 8 px below.
+const MESSAGES_TOP: f32 = -5.0;
+const MESSAGE_PADDING_X: f32 = 22.0;
+const MESSAGE_PADDING_BOTTOM: f32 = 8.0;
+/// The progress bar at the top of the view while a search runs.
+const PROGRESS_HEIGHT: f32 = 2.0;
+
+/// What the view tells the window: the query was typed in (search on type), the search is to
+/// run now (Enter, a toggle), the replace text changed (the previews), Replace All or a link
+/// under the inputs was clicked.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum SearchViewEvent {
     QueryChanged,
+    Submit,
     ReplaceChanged,
     ReplaceAll,
+    Link(MessageLink),
 }
 
 /// The toggles of the search and replace inputs.
@@ -116,6 +127,19 @@ pub struct SearchView {
     pub replace_history: InputHistory,
     pub include_history: InputHistory,
     pub exclude_history: InputHistory,
+    /// What the last search found, and where it looked.
+    pub results: SearchResults,
+    pub found: Found,
+    pub scope: Scope,
+    /// The last search ended.
+    pub done: bool,
+    /// Why the query could not be searched: a regular expression that does not parse.
+    pub query_error: Option<String>,
+    /// The search that runs, and the one that waits for typing to stop.
+    running: Option<RunningSearch>,
+    debounce: Option<gpui::Task<()>>,
+    /// The query and options of the last search.
+    last_run: Option<String>,
 }
 
 impl EventEmitter<SearchViewEvent> for SearchView {}
@@ -175,16 +199,117 @@ impl SearchView {
             replace_history: InputHistory::default(),
             include_history: InputHistory::default(),
             exclude_history: InputHistory::default(),
+            results: SearchResults::default(),
+            found: Found::default(),
+            scope: Scope::default(),
+            done: false,
+            query_error: None,
+            running: None,
+            debounce: None,
+            last_run: None,
+        }
+    }
+
+    /// Files the search found.
+    fn take_files(&mut self, files: Vec<search::FileResult>, cx: &mut Context<Self>) {
+        if files.is_empty() {
+            return;
+        }
+        for file in files {
+            self.results.add(file);
+        }
+        self.found.files = self.results.file_count();
+        self.found.matches = self.results.match_count();
+        self.set_has_results(!self.results.is_empty(), cx);
+    }
+
+    /// No results, and no search running.
+    pub fn clear_results(&mut self, cx: &mut Context<Self>) {
+        self.running = None;
+        self.debounce = None;
+        self.last_run = None;
+        self.results = SearchResults::default();
+        self.found = Found::default();
+        self.done = false;
+        self.query_error = None;
+        self.set_has_results(false, cx);
+    }
+
+    /// The view as it was kept for the folder.
+    pub fn restore(&mut self, state: &SearchState, cx: &mut Context<Self>) {
+        for (input, text) in [
+            (SearchInput::Query, &state.query),
+            (SearchInput::Replace, &state.replace),
+            (SearchInput::Includes, &state.includes),
+            (SearchInput::Excludes, &state.excludes),
+        ] {
+            let field = self.field(input).clone();
+            field.update(cx, |field, cx| field.set_text(text, cx));
+        }
+        self.is_regex = state.regex;
+        self.whole_word = state.whole_word;
+        self.match_case = state.match_case;
+        self.preserve_case = state.preserve_case;
+        self.only_open_editors = state.only_open_editors;
+        self.use_excludes = state.use_excludes;
+        self.replace_shown = state.show_replace;
+        self.details_shown = state.details_expanded;
+        self.query_history = InputHistory::new(state.history.search.clone());
+        self.replace_history = InputHistory::new(state.history.replace.clone());
+        self.include_history = InputHistory::new(state.history.include.clone());
+        self.exclude_history = InputHistory::new(state.history.exclude.clone());
+        cx.notify();
+    }
+
+    /// The view, to keep for the folder.
+    pub fn state(&self, cx: &App) -> SearchState {
+        let text = |field: &Entity<TextField>| field.read(cx).text();
+        SearchState {
+            query: text(&self.query),
+            replace: text(&self.replace),
+            includes: text(&self.includes),
+            excludes: text(&self.excludes),
+            regex: self.is_regex,
+            whole_word: self.whole_word,
+            match_case: self.match_case,
+            preserve_case: self.preserve_case,
+            only_open_editors: self.only_open_editors,
+            use_excludes: self.use_excludes,
+            show_replace: self.replace_shown,
+            details_expanded: self.details_shown,
+            history: SearchHistory {
+                search: self.query_history.items().to_vec(),
+                replace: self.replace_history.items().to_vec(),
+                include: self.include_history.items().to_vec(),
+                exclude: self.exclude_history.items().to_vec(),
+            },
         }
     }
 
+    /// The query and the options that decide what a search finds.
+    fn query_key(&self, cx: &App) -> String {
+        let text = |field: &Entity<TextField>| field.read(cx).text();
+        format!(
+            "{}\0{}\0{}\0{:?}",
+            text(&self.query),
+            text(&self.includes),
+            text(&self.excludes),
+            (
+                self.match_case,
+                self.whole_word,
+                self.is_regex,
+                self.only_open_editors,
+                self.use_excludes,
+            )
+        )
+    }
+
     /// `searchWidget.toggleReplace(show)`: shows or hides the replace input, or switches it.
     pub fn toggle_replace(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
         self.replace_shown = show.unwrap_or(!self.replace_shown);
         cx.notify();
     }
 
-    #[allow(dead_code)]
     /// `setReplaceAllActionState`: Replace All is enabled while there are results.
     pub fn set_has_results(&mut self, has_results: bool, cx: &mut Context<Self>) {
         self.has_results = has_results;
@@ -197,8 +322,8 @@ impl SearchView {
         cx.notify();
     }
 
-    /// Alt+C, Alt+W, Alt+R, Alt+P and the two toggles of the files: each changes the query but
-    /// Preserve Case, which changes the replacements.
+    /// Alt+C, Alt+W, Alt+R, Alt+P and the two toggles of the files: each searches again at once
+    /// but Preserve Case, which changes the replacements.
     pub fn toggle(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
         let flag = match toggle {
             SearchToggle::MatchCase => &mut self.match_case,
@@ -212,7 +337,7 @@ impl SearchView {
         cx.emit(if toggle == SearchToggle::PreserveCase {
             SearchViewEvent::ReplaceChanged
         } else {
-            SearchViewEvent::QueryChanged
+            SearchViewEvent::Submit
         });
         cx.notify();
     }
@@ -227,8 +352,6 @@ impl SearchView {
         self.set_input(SearchInput::Query, &text, cx);
     }
 
-    // Running the search uses these two, from the next task on.
-    #[allow(dead_code)]
     /// The query of the search input and its toggles: `search.smartCase` makes a query in lower
     /// case match any case.
     pub fn text_query(&self, smart_case: bool, cx: &App) -> TextQuery {
@@ -344,7 +467,6 @@ impl SearchView {
         }
     }
 
-    #[allow(dead_code)]
     /// `onSearchSubmit`: a search ran, and its inputs go in their histories.
     pub fn add_to_history(&mut self, cx: &App) {
         self.query_history.add(&self.query.read(cx).text(), false);
@@ -528,7 +650,10 @@ impl SearchView {
             query_focused,
             &colors,
         )
-        .ml(px(INPUT_LEFT));
+        .ml(px(INPUT_LEFT))
+        .when(self.query_error.is_some(), |input| {
+            input.border_color(rgba(colors.input_error_border))
+        });
         let chevron = if self.replace_shown {
             icons::CHEVRON_DOWN
         } else {
@@ -700,6 +825,61 @@ impl SearchView {
     }
 }
 
+impl SearchView {
+    /// The line under the inputs, and the warning when `search.maxResults` cut the search.
+    fn render_messages(&self, colors: &Colors, cx: &mut Context<Self>) -> Option<Div> {
+        let mut lines: Vec<Vec<MessagePart>> = Vec::new();
+        if let Some(error) = &self.query_error {
+            lines.push(vec![MessagePart::Text(error.clone())]);
+        } else {
+            let line = message::message(&self.found, self.done, &self.scope);
+            if !line.is_empty() {
+                lines.push(line);
+            }
+            if self.done && self.found.limit_hit {
+                lines.push(vec![MessagePart::Text(
+                    message::MAX_RESULTS_WARNING.to_owned(),
+                )]);
+            }
+        }
+        if lines.is_empty() {
+            return None;
+        }
+        let link_fg = colors.text_link_fg;
+        let messages = lines.into_iter().enumerate().map(|(row, parts)| {
+            let pieces = parts.into_iter().enumerate().map(|(at, part)| match part {
+                MessagePart::Text(text) => div().child(text).into_any_element(),
+                MessagePart::Link(label, link) => div()
+                    .id(("search-message-link", row * 100 + at))
+                    .debug_selector(move || format!("search-link-{label}"))
+                    .text_color(rgba(link_fg))
+                    .cursor_pointer()
+                    .hover(|style| style.underline())
+                    .on_click(cx.listener(move |_, _, _, cx| {
+                        cx.emit(SearchViewEvent::Link(link));
+                    }))
+                    .child(label)
+                    .into_any_element(),
+            });
+            div()
+                .flex()
+                .flex_row()
+                .flex_wrap()
+                .px(px(MESSAGE_PADDING_X))
+                .pb(px(MESSAGE_PADDING_BOTTOM))
+                .children(pieces)
+        });
+        Some(
+            div()
+                .debug_selector(|| "search-messages".into())
+                .flex_none()
+                .mt(px(MESSAGES_TOP))
+                .text_color(rgba(colors.search_results_info_fg))
+                .children(messages),
+        )
+    }
+}
+
 impl Render for SearchView {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let colors = active_theme::colors(cx);
@@ -712,16 +892,38 @@ impl Render for SearchView {
             .text_size(px(SMALL_FONT))
             .text_color(rgba(colors.side_bar_title_fg))
             .child("SEARCH");
-        let widget = self.render_widget(window, cx);
+        // Enter in an input searches: it comes as the command that types a line break.
+        let widget = self.render_widget(window, cx).capture_action(cx.listener(
+            |_, command: &RunCommand, _, cx| {
+                if text_field::is_line_break(command) {
+                    cx.emit(SearchViewEvent::Submit);
+                    cx.stop_propagation();
+                }
+            },
+        ));
+        let progress = self.running.is_some().then(|| {
+            div()
+                .debug_selector(|| "search-progress".into())
+                .absolute()
+                .top(px(TITLE_HEIGHT))
+                .left_0()
+                .right_0()
+                .h(px(PROGRESS_HEIGHT))
+                .bg(rgba(colors.progress_bar_bg))
+        });
+        let messages = self.render_messages(&colors, cx);
         div()
             .debug_selector(|| "search-view".into())
             .key_context(self.key_context())
             .track_focus(&self.focus)
+            .relative()
             .size_full()
             .flex()
             .flex_col()
             .child(title)
             .child(widget)
+            .children(messages)
+            .children(progress)
     }
 }
 
diff --git a/crates/ui/src/search_view/history.rs b/crates/ui/src/search_view/history.rs
index 418f448..2906da9 100644
--- a/crates/ui/src/search_view/history.rs
+++ b/crates/ui/src/search_view/history.rs
@@ -75,14 +75,17 @@ impl HistoryNavigator {
         self.current()
     }
 
+    #[cfg(test)]
     pub fn is_first(&self) -> bool {
         self.position() == Some(0)
     }
 
+    #[cfg(test)]
     pub fn is_last(&self) -> bool {
         self.position().is_some_and(|at| at + 1 >= self.items.len())
     }
 
+    #[cfg(test)]
     pub fn is_nowhere(&self) -> bool {
         self.current().is_none()
     }
@@ -91,6 +94,7 @@ impl HistoryNavigator {
         self.items.iter().any(|old| old == item)
     }
 
+    #[cfg(test)]
     pub fn clear(&mut self) {
         self.items.clear();
         self.changed();
diff --git a/crates/ui/src/search_view/message.rs b/crates/ui/src/search_view/message.rs
index 860edbd..048d694 100644
--- a/crates/ui/src/search_view/message.rs
+++ b/crates/ui/src/search_view/message.rs
@@ -2,6 +2,127 @@
 //! links that VS Code 1.150.0's `searchView.ts` puts there (`updateSearchResultCount`,
 //! `onSearchComplete`, `buildResultCountMessage`). MIT, Copyright (c) Microsoft Corporation.
 
+/// `searchMaxResultsWarning`: shown under the line when `search.maxResults` cut the search.
+pub const MAX_RESULTS_WARNING: &str = "The result set only contains a subset of all matches. Be \
+                                       more specific in your search to narrow down the results.";
+
+/// What a link in the line does.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum MessageLink {
+    /// `rerunSearch.message`.
+    SearchAgain,
+    /// `rerunSearchInAll.message`: without the files to include and exclude.
+    SearchAgainInAllFiles,
+    /// `openSettings.message`.
+    OpenSettings,
+    /// `excludes.enable`: turns Use Exclude Settings and Ignore Files back on.
+    EnableExcludes,
+    /// `openEditors.disable`: searches the whole folder again.
+    DisableOpenEditors,
+}
+
+/// A piece of the line.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum MessagePart {
+    Text(String),
+    Link(&'static str, MessageLink),
+}
+
+/// What a search found, so far or in all.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub struct Found {
+    pub files: usize,
+    pub matches: usize,
+    /// It was stopped before it ended.
+    pub cancelled: bool,
+    /// `search.maxResults` stopped it.
+    pub limit_hit: bool,
+}
+
+/// Where the search looked: the inputs as they were when it started.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct Scope {
+    pub includes: String,
+    pub excludes: String,
+    pub only_open_editors: bool,
+    pub use_excludes: bool,
+}
+
+/// `buildResultCountMessage`.
+pub fn result_count(matches: usize, files: usize) -> String {
+    match (matches, files) {
+        (1, 1) => format!("{matches} result in {files} file"),
+        (1, _) => format!("{matches} result in {files} files"),
+        (_, 1) => format!("{matches} results in {files} file"),
+        _ => format!("{matches} results in {files} files"),
+    }
+}
+
+/// The line: the count while there are results (`updateSearchResultCount`), and once a search
+/// found nothing, why (`onSearchComplete`). Nothing while a search has found nothing yet.
+pub fn message(found: &Found, done: bool, scope: &Scope) -> Vec<MessagePart> {
+    let text = |text: &str| MessagePart::Text(text.to_owned());
+    if found.files > 0 {
+        let mut parts = vec![MessagePart::Text(result_count(found.matches, found.files))];
+        if !scope.use_excludes {
+            parts.extend([
+                text(" - exclude settings and ignore files are disabled ("),
+                MessagePart::Link("enable", MessageLink::EnableExcludes),
+                text(")"),
+            ]);
+        }
+        if scope.only_open_editors {
+            parts.extend([
+                text(" - searching only in open files ("),
+                MessagePart::Link("disable", MessageLink::DisableOpenEditors),
+                text(")"),
+            ]);
+        }
+        return parts;
+    }
+    if !done {
+        return Vec::new();
+    }
+    let (includes, excludes) = (scope.includes.as_str(), scope.excludes.as_str());
+    let (has_includes, has_excludes) = (!includes.is_empty(), !excludes.is_empty());
+    let message = if found.cancelled {
+        "Search was canceled before any results could be found - ".to_owned()
+    } else if scope.only_open_editors {
+        match (has_includes, has_excludes) {
+            (true, true) => format!(
+                "No results found in open editors matching '{includes}' excluding '{excludes}' - "
+            ),
+            (true, false) => format!("No results found in open editors matching '{includes}' - "),
+            (false, true) => format!("No results found in open editors excluding '{excludes}' - "),
+            (false, false) => "No results found in open editors. Review your configured \
+                               exclusions and check your gitignore files - "
+                .to_owned(),
+        }
+    } else {
+        match (has_includes, has_excludes) {
+            (true, true) => {
+                format!("No results found in '{includes}' excluding '{excludes}' - ")
+            }
+            (true, false) => format!("No results found in '{includes}' - "),
+            (false, true) => format!("No results found excluding '{excludes}' - "),
+            (false, false) => "No results found. Review your configured exclusions and check \
+                               your gitignore files - "
+                .to_owned(),
+        }
+    };
+    let link = if found.cancelled {
+        MessagePart::Link("Search again", MessageLink::SearchAgain)
+    } else if has_includes || has_excludes {
+        MessagePart::Link(
+            "Search again in all files",
+            MessageLink::SearchAgainInAllFiles,
+        )
+    } else {
+        MessagePart::Link("Open Settings", MessageLink::OpenSettings)
+    };
+    vec![MessagePart::Text(message), link]
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index 31392be..1747ee5 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -6,6 +6,228 @@
 //! it. A new search stops the last.
 //! MIT, Copyright (c) Microsoft Corporation.
 
+use std::path::PathBuf;
+use std::sync::atomic::{AtomicBool, Ordering};
+use std::sync::{Arc, Mutex};
+use std::time::Duration;
+
+use futures::future::{self, Either};
+use gpui::{AppContext, Context, Task, Window};
+use search::{FileResult, FileSearchOptions, OpenText, TextSearch, parse_search_paths};
+
+use super::message::{Found, MessageLink, Scope};
+use super::results::SearchResults;
+use super::{SearchInput, SearchToggle, SearchViewEvent};
+use crate::shell::Shell;
+
+/// How often the window takes in what the search found so far.
+const STREAM_INTERVAL: Duration = Duration::from_millis(100);
+
+/// A search that runs: dropped, it stops.
+pub struct RunningSearch {
+    _task: Task<()>,
+    cancel: Arc<AtomicBool>,
+}
+
+impl Drop for RunningSearch {
+    fn drop(&mut self) {
+        self.cancel.store(true, Ordering::Relaxed);
+    }
+}
+
+impl Shell {
+    /// What the Search view told the window.
+    pub(crate) fn search_view_event(
+        &mut self,
+        event: SearchViewEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        match event {
+            SearchViewEvent::QueryChanged => self.search_on_type(cx),
+            SearchViewEvent::Submit => self.run_search(cx),
+            SearchViewEvent::ReplaceChanged => cx.notify(),
+            SearchViewEvent::ReplaceAll => {}
+            SearchViewEvent::Link(link) => self.follow_search_link(link, window, cx),
+        }
+    }
+
+    /// `search.searchOnType`: the search runs once typing stops for the debounce period.
+    fn search_on_type(&mut self, cx: &mut Context<Self>) {
+        if !self.settings.search.search_on_type {
+            return;
+        }
+        let delay = Duration::from_millis(self.settings.search.search_on_type_debounce);
+        let task = cx.spawn(async move |shell, cx| {
+            cx.background_executor().timer(delay).await;
+            let _ = shell.update(cx, |shell, cx| {
+                // Typing that came back to the query of the last search searches nothing.
+                let view = shell.search_view.read(cx);
+                if view.last_run.as_ref() != Some(&view.query_key(cx)) {
+                    shell.run_search(cx);
+                }
+            });
+        });
+        self.search_view
+            .update(cx, |view, _| view.debounce = Some(task));
+    }
+
+    /// The texts of the open editors, searched in place of their files: untitled ones under
+    /// their names.
+    fn open_texts(&self, cx: &Context<Self>) -> Vec<OpenText> {
+        self.documents
+            .iter()
+            .map(|doc| OpenText {
+                path: doc
+                    .path
+                    .clone()
+                    .unwrap_or_else(|| PathBuf::from(&doc.untitled)),
+                text: doc.view.read(cx).editor.buffer().text(),
+            })
+            .collect()
+    }
+
+    /// `onQueryTriggered`: stops the last search and starts one with what the view has. An
+    /// empty search input clears the results.
+    pub fn run_search(&mut self, cx: &mut Context<Self>) {
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let home = std::env::home_dir();
+        let options = &self.settings.search;
+        let view = self.search_view.read(cx);
+        let query = view.text_query(options.smart_case, cx);
+        let scope = Scope {
+            includes: view.includes.read(cx).text(),
+            excludes: view.excludes.read(cx).text(),
+            only_open_editors: view.only_open_editors,
+            use_excludes: view.use_excludes,
+        };
+        let mut search = TextSearch::new(
+            query,
+            folder.clone(),
+            FileSearchOptions::new(&self.settings),
+        );
+        search.includes = parse_search_paths(&scope.includes, folder.as_deref(), home.as_deref());
+        search.excludes = parse_search_paths(&scope.excludes, folder.as_deref(), home.as_deref());
+        search.use_excludes_and_ignore_files = scope.use_excludes;
+        search.only_open_editors = scope.only_open_editors;
+        search.max_results = options.max_results;
+        let open = self.open_texts(cx);
+        let empty = search.query.pattern.is_empty();
+        self.search_view.update(cx, |view, cx| {
+            view.last_run = Some(view.query_key(cx));
+            view.debounce = None;
+            view.running = None;
+            view.results = SearchResults::new(folder);
+            view.found = Found::default();
+            view.done = false;
+            view.query_error = None;
+            view.scope = scope;
+            view.set_has_results(false, cx);
+            if !empty {
+                view.add_to_history(cx);
+            }
+            cx.notify();
+        });
+        if empty {
+            return;
+        }
+        // The search's threads only add to the batch: waking the window from them would tie
+        // it to their pace.
+        let batch: Arc<Mutex<Vec<FileResult>>> = Arc::default();
+        let found = batch.clone();
+        let cancel = Arc::new(AtomicBool::new(false));
+        let stop = cancel.clone();
+        let mut searching = cx.background_spawn(async move {
+            let add = move |file: FileResult| {
+                if let Ok(mut batch) = found.lock() {
+                    batch.push(file);
+                }
+            };
+            search::search_text(&search, &open, &stop, &add)
+        });
+        let task = cx.spawn(async move |shell, cx| {
+            let summary = loop {
+                let tick = cx.background_executor().timer(STREAM_INTERVAL);
+                let ended = match future::select(&mut searching, tick).await {
+                    Either::Left((summary, _)) => Some(summary),
+                    Either::Right(_) => None,
+                };
+                let files = batch.lock().map(|mut batch| std::mem::take(&mut *batch));
+                let taken = shell.update(cx, |shell, cx| {
+                    shell.search_view.update(cx, |view, cx| {
+                        view.take_files(files.unwrap_or_default(), cx);
+                    });
+                });
+                if taken.is_err() {
+                    return;
+                }
+                if let Some(summary) = ended {
+                    break summary;
+                }
+            };
+            let _ = shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    match summary {
+                        Ok(summary) => {
+                            view.found.cancelled = summary.cancelled;
+                            view.found.limit_hit = summary.limit_hit;
+                        }
+                        Err(err) => view.query_error = Some(err.0),
+                    }
+                    view.done = true;
+                    view.running = None;
+                    cx.notify();
+                });
+            });
+        });
+        self.search_view.update(cx, |view, _| {
+            view.running = Some(RunningSearch {
+                _task: task,
+                cancel,
+            });
+        });
+    }
+
+    /// A link in the line under the inputs.
+    fn follow_search_link(
+        &mut self,
+        link: MessageLink,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        match link {
+            MessageLink::OpenSettings => self.open_settings(window, cx),
+            MessageLink::SearchAgain => self.run_search(cx),
+            MessageLink::SearchAgainInAllFiles => {
+                self.search_view.update(cx, |view, cx| {
+                    view.set_input(SearchInput::Includes, "", cx);
+                    view.set_input(SearchInput::Excludes, "", cx);
+                });
+                self.run_search(cx);
+            }
+            // The toggles search again themselves.
+            MessageLink::EnableExcludes => {
+                self.search_view
+                    .update(cx, |view, cx| view.toggle(SearchToggle::UseExcludes, cx));
+            }
+            MessageLink::DisableOpenEditors => {
+                self.search_view.update(cx, |view, cx| {
+                    view.toggle(SearchToggle::OnlyOpenEditors, cx);
+                });
+            }
+        }
+    }
+
+    /// Whether a search runs.
+    #[cfg(test)]
+    pub fn search_running(&self, cx: &gpui::App) -> bool {
+        self.search_view.read(cx).running.is_some()
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index a6ebcc4..ea9b57c 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -232,6 +232,10 @@ impl Shell {
             })
             .unwrap_or_default();
         let search_view = cx.new(SearchView::new);
+        cx.subscribe_in(&search_view, window, |shell, _, event, window, cx| {
+            shell.search_view_event(*event, window, cx);
+        })
+        .detach();
         Self {
             explorer,
             search_view,
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index b71f158..dd4d2cf 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -129,6 +129,12 @@ impl Shell {
         if let Some(workspace) = &mut self.workspace {
             workspace.find = kept.find;
         }
+        // The Search view of another folder searched elsewhere: it starts again.
+        let search = kept.search.clone();
+        self.search_view.update(cx, |view, cx| {
+            view.clear_results(cx);
+            view.restore(&search, cx);
+        });
         if let Some(folder) = self.workspace.as_ref().map(|w| w.folder.clone()) {
             self.remember_recent_folder(&folder);
         }
@@ -202,6 +208,7 @@ impl Shell {
             open_file: self.active_doc().and_then(|doc| doc.path.clone()),
             find: workspace.find,
             editors,
+            search: self.search_view.read(cx).state(cx),
         };
         if let Err(err) = store.save_workspace(&workspace.id, &state) {
             eprintln!("could not keep what is open in the folder: {err}");
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the Search view searches on type, streams what it finds and says how much
```

---

### Task 10: The search results show as a list or a tree, open in the editor and follow F4

Commits on `wip/p24-plan`: `f1df4b7` (test(ui): the search results show as a list or a tree, open in the editor and follow F4) and `4cfeaec` (feat(ui): the search results show as a list or a tree, open in the editor and follow F4).

**Files:**
- Create: `crates/ui/src/search_view/list.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/go_to_file.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/results.rs`, `crates/ui/src/search_view/run.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/user_files.rs`
- Test: `crates/ui/src/search_view/list.rs`, `crates/ui/src/search_view/run.rs`

**Interfaces:**
- Consumes: Task 6's `SearchResults::rows`, `Row`, `RowKind`; Task 9's `run_search`; `go_to_file::open_file_at`, which becomes `open_file_selecting`.
- Produces: in `crates/ui/src/go_to_file.rs`: `Shell::open_file_selecting()`, `select_in()`; in `crates/ui/src/icons.rs`: `const LIST_TREE`, `const LIST_X`, `const EXPAND_ALL`; in `crates/ui/src/search_view.rs`: `mod list`; in `crates/ui/src/search_view/list.rs`: `const ROW_HEIGHT`, `enum RowKey`, `struct OpenMatch`, `struct ResultOptions`, `ResultOptions::new()`, `struct ResultsList`, `ResultsList::reset()`, `ResultsList::new()`, `SearchView::set_result_options()`, `SearchView::rows()`, `SearchView::row_key()`, `SearchView::focus_results()`, `SearchView::run_list()`, `SearchView::collapse_all()`, `SearchView::expand_all()`, `SearchView::has_some_collapsible()`, `SearchView::set_view_mode()`, `SearchView::select_next_match()`, `Shell::open_search_match()`, `Shell::focus_next_search_result()`, `Shell::focus_next_search_result_command()`, `Shell::focus_previous_search_result()`, `Shell::open_search_result()`, `Shell::open_search_result_to_side()`, `Shell::focus_search_from_results()`, `Shell::collapse_search_results()`, `Shell::expand_search_results()`, `Shell::view_search_as_tree()`, `Shell::view_search_as_list()`, `Shell::focus_search_list()`, `Shell::refresh_search_results()`, `Shell::clear_search_results()`; in `crates/ui/src/search_view/run.rs`: `struct Setup`, `setup()`, `start()`, `view()`, `found()`, `press_alt()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 4da9e6f..5964d0f 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -7,6 +7,7 @@
 //! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
 pub mod history;
+pub mod list;
 pub mod message;
 // The view shows the results from the results tree on; until then they are only tested.
 #[allow(dead_code)]
diff --git a/crates/ui/src/search_view/list.rs b/crates/ui/src/search_view/list.rs
new file mode 100644
index 0000000..d97eb9c
--- /dev/null
+++ b/crates/ui/src/search_view/list.rs
@@ -0,0 +1,274 @@
+//! The Search view's results, as VS Code 1.150.0 shows them: the renderers of folders, files and
+//! matches of `searchResultsView.ts`, and the tree's commands of `searchView.ts` and
+//! `searchActionsNav.ts` (`selectNextMatch`, `selectPreviousMatch`, `search.action.openResult`,
+//! collapse and expand all, view as tree or list). Sizes from `media/searchview.css` and
+//! `countBadge.css`: rows 22 px, indented 8 px a level after a 16 px twistie; a match's line
+//! number 7 px in and 4 px before the text, at 0.9 of the font and 0.7 of the opacity; the count
+//! badge at least 18 by 18 px, 5 px across, rounded 11 px, 12 px from the right.
+//! MIT, Copyright (c) Microsoft Corporation.
+
+#[cfg(test)]
+mod tests {
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
+
+    use super::*;
+    use crate::search_view::run::tests::{found, setup, start, view};
+
+    /// Searches for `hello` in the folder of [`setup`], and waits for the results.
+    fn search_hello(cx: &mut VisualTestContext) {
+        cx.simulate_input("hello");
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+        cx.run_until_parked();
+    }
+
+    /// The file and the selection of the active editor, lines and columns from 1.
+    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, Selection) {
+        cx.update(|_, cx| {
+            let shell = shell.read(cx);
+            let doc = shell.active_doc().unwrap();
+            let name = doc.path.as_ref().map_or_else(
+                || doc.untitled.clone(),
+                |path| path.file_name().unwrap().to_string_lossy().into_owned(),
+            );
+            let view = shell.active_view().unwrap();
+            (name, view.read(cx).editor.selections()[0])
+        })
+    }
+
+    fn selection(from: (usize, usize), to: (usize, usize)) -> Selection {
+        Selection::new(Position::new(from.0, from.1), Position::new(to.0, to.1))
+    }
+
+    fn list_focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
+        cx.update(|window, cx| {
+            shell
+                .read(cx)
+                .search_view
+                .read(cx)
+                .list
+                .focus
+                .is_focused(window)
+        })
+    }
+
+    #[gpui::test]
+    fn the_list_shows_each_file_with_its_count_and_its_matches(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (_, cx) = start(cx, &setup);
+        search_hello(cx);
+        let a = cx.debug_bounds("search-file-a.txt").unwrap();
+        let first = cx.debug_bounds("search-match-a.txt-0").unwrap();
+        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
+        assert_eq!(first.origin.y - a.origin.y, px(ROW_HEIGHT));
+        assert_eq!(second.origin.y - first.origin.y, px(ROW_HEIGHT));
+        // The matches are one level in.
+        assert_eq!(first.origin.x - a.origin.x, px(INDENT));
+        assert!(cx.debug_bounds("search-file-b.rs").is_some());
+        assert!(cx.debug_bounds("search-match-notes.md-0").is_some());
+        // No line numbers without `search.showLineNumbers`.
+        assert!(cx.debug_bounds("search-line-number-a.txt-0").is_none());
+    }
+
+    #[gpui::test]
+    fn line_numbers_show_with_the_setting(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.update(|_, cx| {
+            shell.update(cx, |shell, cx| {
+                let mut search = shell.settings.search.clone();
+                search.show_line_numbers = true;
+                shell.search_view.update(cx, |view, cx| {
+                    view.set_result_options(ResultOptions::new(&search), cx)
+                });
+            })
+        });
+        search_hello(cx);
+        let number = cx.debug_bounds("search-line-number-a.txt-1").unwrap();
+        let text = cx.debug_bounds("search-match-a.txt-1").unwrap();
+        assert_eq!(number.origin.x - text.origin.x, px(LINE_NUMBER_LEFT));
+    }
+
+    #[gpui::test]
+    fn a_click_on_a_match_opens_its_file_with_the_match_selected(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search_hello(cx);
+        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
+        cx.simulate_click(second.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(
+            active(&shell, cx),
+            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
+        );
+        // One click leaves the keyboard in the results; the editor is a preview.
+        assert!(list_focused(&shell, cx));
+        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
+        assert!(preview);
+        // Enter opens it for good, and the editor takes the keyboard.
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert!(!list_focused(&shell, cx));
+        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
+        assert!(!preview);
+    }
+
+    #[gpui::test]
+    fn a_click_on_a_file_hides_its_matches_and_shows_them_again(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (_, cx) = start(cx, &setup);
+        search_hello(cx);
+        let a = cx.debug_bounds("search-file-a.txt").unwrap();
+        cx.simulate_click(a.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
+        let a = cx.debug_bounds("search-file-a.txt").unwrap();
+        cx.simulate_click(a.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
+    }
+
+    #[gpui::test]
+    fn the_title_switches_to_a_tree_and_collapses_and_expands_all(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (_, cx) = start(cx, &setup);
+        search_hello(cx);
+        assert!(cx.debug_bounds("search-folder-src").is_none());
+        let tree = cx.debug_bounds("search-view-as-tree").unwrap();
+        cx.simulate_click(tree.center(), Modifiers::none());
+        cx.run_until_parked();
+        let folder = cx.debug_bounds("search-folder-src").unwrap();
+        let file = cx.debug_bounds("search-file-b.rs").unwrap();
+        assert_eq!(file.origin.x - folder.origin.x, px(INDENT));
+        assert!(cx.debug_bounds("search-view-as-list").is_some());
+        let collapse = cx.debug_bounds("search-collapse-all").unwrap();
+        cx.simulate_click(collapse.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("search-file-b.rs").is_none());
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
+        let expand = cx.debug_bounds("search-expand-all").unwrap();
+        cx.simulate_click(expand.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("search-match-b.rs-0").is_some());
+        assert!(cx.debug_bounds("search-collapse-all").is_some());
+    }
+
+    #[gpui::test]
+    fn the_keyboard_goes_from_the_inputs_to_the_results_and_back(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search_hello(cx);
+        cx.simulate_keystrokes("ctrl-down");
+        cx.run_until_parked();
+        assert!(list_focused(&shell, cx));
+        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
+        assert!(matches!(focused, Some(RowKey::File(path)) if path.ends_with("a.txt")));
+        // Left hides the file's matches; Right shows them and then goes to the first.
+        cx.simulate_keystrokes("left");
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
+        cx.simulate_keystrokes("right right");
+        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
+        assert!(matches!(focused, Some(RowKey::Match(..))));
+        cx.simulate_keystrokes("down enter");
+        cx.run_until_parked();
+        assert_eq!(
+            active(&shell, cx),
+            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
+        );
+        // Ctrl+Up from the first row goes back to the search input.
+        run(&shell, "search.action.focusSearchList", cx);
+        cx.simulate_keystrokes("home ctrl-up");
+        let query = cx.update(|window, cx| {
+            shell
+                .read(cx)
+                .search_view
+                .read(cx)
+                .query
+                .read(cx)
+                .is_focused(window)
+        });
+        assert!(query);
+    }
+
+    #[gpui::test]
+    fn f4_goes_to_each_match_in_turn_and_round(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search_hello(cx);
+        cx.simulate_keystrokes("f4");
+        cx.run_until_parked();
+        assert_eq!(
+            active(&shell, cx),
+            ("a.txt".to_owned(), selection((1, 1), (1, 6)))
+        );
+        // The editor has the keyboard, and F4 still goes on.
+        assert!(!list_focused(&shell, cx));
+        cx.simulate_keystrokes("f4");
+        cx.run_until_parked();
+        assert_eq!(
+            active(&shell, cx),
+            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
+        );
+        cx.simulate_keystrokes("shift-f4 shift-f4");
+        cx.run_until_parked();
+        // Round from the first to the last: `notes.md`, then `src/b.rs`, in VS Code's order.
+        let (name, _) = active(&shell, cx);
+        assert_eq!(name, "b.rs");
+    }
+
+    #[gpui::test]
+    fn f4_expands_the_file_of_the_next_match(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search_hello(cx);
+        run(&shell, "search.action.collapseSearchResults", cx);
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
+        run(&shell, "search.action.focusNextSearchResult", cx);
+        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
+        assert!(cx.debug_bounds("search-match-b.rs-0").is_none());
+    }
+
+    #[gpui::test]
+    fn clear_empties_the_search_and_then_the_files(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        cx.simulate_keystrokes("ctrl-shift-j ctrl-down");
+        cx.simulate_input("src");
+        cx.simulate_keystrokes("ctrl-up");
+        search_hello(cx);
+        assert_eq!(found(&shell, cx), (1, 1));
+        let clear = cx.debug_bounds("search-clear").unwrap();
+        cx.simulate_click(clear.center(), Modifiers::none());
+        cx.run_until_parked();
+        let texts = view(&shell, cx, |view, cx| {
+            (view.query.read(cx).text(), view.includes.read(cx).text())
+        });
+        assert_eq!(texts, (String::new(), "src".to_owned()));
+        assert!(cx.debug_bounds("search-file-b.rs").is_none());
+        run(&shell, "search.action.clearSearchResults", cx);
+        let includes = view(&shell, cx, |view, cx| view.includes.read(cx).text());
+        assert_eq!(includes, "");
+    }
+
+    #[gpui::test]
+    fn a_match_in_an_untitled_file_shows_its_editor(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        run(&shell, "workbench.action.files.newUntitledFile", cx);
+        cx.simulate_input("say hello");
+        run(&shell, "workbench.action.files.newUntitledFile", cx);
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
+        search_hello(cx);
+        let row = cx.debug_bounds("search-match-Untitled-1-0").unwrap();
+        cx.simulate_click(row.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(
+            active(&shell, cx),
+            ("Untitled-1".to_owned(), selection((1, 5), (1, 10)))
+        );
+    }
+}
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index 1747ee5..ba5581a 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -229,7 +229,7 @@ impl Shell {
 }
 
 #[cfg(test)]
-mod tests {
+pub(crate) mod tests {
     use std::fs;
     use std::path::Path;
     use std::rc::Rc;
@@ -242,13 +242,13 @@ mod tests {
     use super::*;
     use crate::search_view::SearchView;
 
-    struct Setup {
-        user: TempDir,
-        project: TempDir,
+    pub(crate) struct Setup {
+        pub user: TempDir,
+        pub project: TempDir,
     }
 
     /// A folder with `hello` four times in three files, and once in a file of its own kind.
-    fn setup() -> Setup {
+    pub(crate) fn setup() -> Setup {
         let project = tempdir().unwrap();
         fs::create_dir(project.path().join("src")).unwrap();
         fs::write(project.path().join("a.txt"), "hello world\nhello again\n").unwrap();
@@ -260,7 +260,7 @@ mod tests {
         }
     }
 
-    fn start<'a>(
+    pub(crate) fn start<'a>(
         cx: &'a mut TestAppContext,
         setup: &Setup,
     ) -> (Entity<Shell>, &'a mut VisualTestContext) {
@@ -281,7 +281,7 @@ mod tests {
         (shell, cx)
     }
 
-    fn view<R>(
+    pub(crate) fn view<R>(
         shell: &Entity<Shell>,
         cx: &mut VisualTestContext,
         read: impl FnOnce(&SearchView, &gpui::App) -> R,
@@ -290,7 +290,7 @@ mod tests {
     }
 
     /// Files and matches found.
-    fn found(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (usize, usize) {
+    pub(crate) fn found(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (usize, usize) {
         view(shell, cx, |view, _| (view.found.files, view.found.matches))
     }
 
@@ -306,7 +306,7 @@ mod tests {
         })
     }
 
-    fn press_alt(keys: &str, cx: &mut VisualTestContext) {
+    pub(crate) fn press_alt(keys: &str, cx: &mut VisualTestContext) {
         let alt = Modifiers {
             alt: true,
             ..Modifiers::none()
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`.
Expect: does not compile: 24 errors, such as "cannot find type `RowKey`", "cannot find type `ResultOptions`", "no method named `set_result_options`" and "no field `list` on type `&search_view::SearchView`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 8a8ada3..3f028a1 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -288,5 +288,10 @@
     { "key": "up", "command": "history.showPrevious", "when": "historyNavigationWidgetFocus" },
     { "key": "alt+up", "command": "history.showPrevious", "when": "historyNavigationWidgetFocus" },
     { "key": "down", "command": "history.showNext", "when": "historyNavigationWidgetFocus" },
-    { "key": "alt+down", "command": "history.showNext", "when": "historyNavigationWidgetFocus" }
+    { "key": "alt+down", "command": "history.showNext", "when": "historyNavigationWidgetFocus" },
+    { "key": "f4", "command": "search.action.focusNextSearchResult" },
+    { "key": "shift+f4", "command": "search.action.focusPreviousSearchResult" },
+    { "key": "enter", "command": "search.action.openResult", "when": "searchViewletVisible && fileMatchOrMatchFocus" },
+    { "key": "ctrl+enter", "command": "search.action.openResultToSide", "when": "searchViewletVisible && fileMatchOrMatchFocus" },
+    { "key": "ctrl+up", "command": "search.action.focusSearchFromResults", "when": "searchViewletVisible && firstMatchFocus" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 99e740c..5feeecf 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -730,6 +730,60 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Search Details",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "search.action.focusNextSearchResult",
+        category: Some("Search"),
+        title: "Focus Next Search Result",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.focusPreviousSearchResult",
+        category: Some("Search"),
+        title: "Focus Previous Search Result",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.refreshSearchResults",
+        category: Some("Search"),
+        title: "Refresh",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.clearSearchResults",
+        category: Some("Search"),
+        title: "Clear Search Results",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.collapseSearchResults",
+        category: Some("Search"),
+        title: "Collapse All",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.expandSearchResults",
+        category: Some("Search"),
+        title: "Expand All",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.viewAsTree",
+        category: Some("Search"),
+        title: "View as Tree",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.viewAsList",
+        category: Some("Search"),
+        title: "View as List",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.focusSearchList",
+        category: Some("Search"),
+        title: "Focus List",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.focusSideBar",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 7cf853c..e12b347 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -704,6 +704,54 @@ const COMMANDS: &[(&str, Command)] = &[
         "history.showNext",
         Command::Window(Shell::show_next_in_history),
     ),
+    (
+        "search.action.focusNextSearchResult",
+        Command::Window(Shell::focus_next_search_result_command),
+    ),
+    (
+        "search.action.focusPreviousSearchResult",
+        Command::Window(Shell::focus_previous_search_result),
+    ),
+    (
+        "search.action.collapseSearchResults",
+        Command::Window(Shell::collapse_search_results),
+    ),
+    (
+        "search.action.expandSearchResults",
+        Command::Window(Shell::expand_search_results),
+    ),
+    (
+        "search.action.viewAsTree",
+        Command::Window(Shell::view_search_as_tree),
+    ),
+    (
+        "search.action.viewAsList",
+        Command::Window(Shell::view_search_as_list),
+    ),
+    (
+        "search.action.refreshSearchResults",
+        Command::Window(Shell::refresh_search_results),
+    ),
+    (
+        "search.action.clearSearchResults",
+        Command::Window(Shell::clear_search_results),
+    ),
+    (
+        "search.action.focusSearchList",
+        Command::Window(Shell::focus_search_list),
+    ),
+    (
+        "search.action.openResult",
+        Command::Window(Shell::open_search_result),
+    ),
+    (
+        "search.action.openResultToSide",
+        Command::Window(Shell::open_search_result_to_side),
+    ),
+    (
+        "search.action.focusSearchFromResults",
+        Command::Window(Shell::focus_search_from_results),
+    ),
     (
         "workbench.action.togglePanel",
         Command::Window(Shell::toggle_panel),
diff --git a/crates/ui/src/go_to_file.rs b/crates/ui/src/go_to_file.rs
index 6aaee0a..c6b2c99 100644
--- a/crates/ui/src/go_to_file.rs
+++ b/crates/ui/src/go_to_file.rs
@@ -20,7 +20,7 @@ use gpui::{AppContext, Context, Task, Window};
 use search::{FileIndex, FileSearchOptions, MAX_FILE_RESULTS};
 use settings::{HistorySortOrder, SideBySide};
 
-use crate::editor_view::Reveal;
+use crate::editor_view::{EditorView, Reveal};
 use crate::icons;
 use crate::quick_access::Purpose;
 use crate::quick_access::providers::Provider;
@@ -553,6 +553,23 @@ impl Shell {
         focus: bool,
         window: &mut Window,
         cx: &mut Context<Self>,
+    ) {
+        let selection = position.map(Selection::cursor);
+        self.open_file_selecting(path, selection, pinned, side, focus, window, cx);
+    }
+
+    /// Opens a file in the active group, or the group to the side, selects what is given and
+    /// shows it in the middle of the view.
+    #[allow(clippy::too_many_arguments)]
+    pub(crate) fn open_file_selecting(
+        &mut self,
+        path: PathBuf,
+        selection: Option<Selection>,
+        pinned: bool,
+        side: bool,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
     ) {
         if side {
             let group = self.side_group();
@@ -567,15 +584,8 @@ impl Shell {
             let _ = shell.update_in(cx, |shell, window, cx| {
                 shell.editor_takes_focus = true;
                 shell.open_pinned = None;
-                if let (Some(position), Some(view)) = (position, shell.active_view()) {
-                    view.update(cx, |view, cx| {
-                        let buffer = view.editor.buffer();
-                        let line = position.line.min(buffer.line_count());
-                        let column = position.column.min(buffer.line_len(line) + 1);
-                        let cursor = Position::new(line, column);
-                        view.editor.set_selections(&[Selection::cursor(cursor)]);
-                        view.changed(Reveal::LastInCenter, cx);
-                    });
+                if let (Some(selection), Some(view)) = (selection, shell.active_view()) {
+                    view.update(cx, |view, cx| select_in(view, selection, cx));
                 }
                 if focus {
                     shell.focus_active_editor(window, cx);
@@ -585,6 +595,21 @@ impl Shell {
     }
 }
 
+/// Selects in the editor, inside its text, and shows the selection in the middle of the view.
+pub(crate) fn select_in(view: &mut EditorView, selection: Selection, cx: &mut Context<EditorView>) {
+    let inside = {
+        let buffer = view.editor.buffer();
+        let clamp = |position: Position| {
+            let line = position.line.clamp(1, buffer.line_count());
+            let column = position.column.clamp(1, buffer.line_len(line) + 1);
+            Position::new(line, column)
+        };
+        Selection::new(clamp(selection.anchor), clamp(selection.head))
+    };
+    view.editor.set_selections(&[inside]);
+    view.changed(Reveal::LastInCenter, cx);
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 499b94d..13acc4d 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -149,3 +149,12 @@ pub const BOOK_OPEN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox=
 
 /// Lucide's `funnel-x`, for VS Code's `exclude`: use the exclude settings and ignore files.
 pub const FUNNEL_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.531 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14v6a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341l.427-.473"/><path d="m16.5 3.5 5 5"/><path d="m21.5 3.5-5 5"/></svg>"##;
+
+/// Lucide's `list-tree`, for VS Code's `list-tree` (View as Tree).
+pub const LIST_TREE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 5h13"/><path d="M13 12h8"/><path d="M13 19h8"/><path d="M3 10a2 2 0 0 0 2 2h3"/><path d="M3 5v12a2 2 0 0 0 2 2h3"/></svg>"##;
+
+/// Lucide's `list-x`, for VS Code's `clear-all` (Clear Search Results).
+pub const LIST_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M16 5H3"/><path d="M11 12H3"/><path d="M16 19H3"/><path d="m15.5 9.5 5 5"/><path d="m20.5 9.5-5 5"/></svg>"##;
+
+/// Lucide's `chevrons-up-down`, for VS Code's `expand-all`.
+pub const EXPAND_ALL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 15 5 5 5-5"/><path d="m7 9 5-5 5 5"/></svg>"##;
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 5964d0f..50c93ec 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -9,7 +9,7 @@
 pub mod history;
 pub mod list;
 pub mod message;
-// The view shows the results from the results tree on; until then they are only tested.
+// Dismissing and replacing results use the rest of it from the next task on.
 #[allow(dead_code)]
 pub mod results;
 mod run;
@@ -30,6 +30,7 @@ use crate::keymap::RunCommand;
 use crate::shell::Shell;
 use crate::text_field::{self, FieldEvent, TextField};
 use history::InputHistory;
+use list::{OpenMatch, ResultsList};
 use message::{Found, MessageLink, MessagePart, Scope};
 use results::SearchResults;
 use run::RunningSearch;
@@ -67,17 +68,26 @@ const MESSAGE_PADDING_X: f32 = 22.0;
 const MESSAGE_PADDING_BOTTOM: f32 = 8.0;
 /// The progress bar at the top of the view while a search runs.
 const PROGRESS_HEIGHT: f32 = 2.0;
+/// The actions of the title, as the explorer's.
+const TITLE_ACTION_PADDING: f32 = 2.0;
+const TITLE_ACTION_GAP: f32 = 4.0;
+const TITLE_ACTIONS_RIGHT: f32 = 8.0;
+const TITLE_ACTION_RADIUS: f32 = 5.0;
+const VIEW_GROUP: &str = "search-view";
 
 /// What the view tells the window: the query was typed in (search on type), the search is to
 /// run now (Enter, a toggle), the replace text changed (the previews), Replace All or a link
-/// under the inputs was clicked.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+/// under the inputs was clicked, or a match is to open.
+#[derive(Debug, Clone, PartialEq, Eq)]
 pub enum SearchViewEvent {
     QueryChanged,
     Submit,
     ReplaceChanged,
     ReplaceAll,
     Link(MessageLink),
+    Open(OpenMatch),
+    /// A command of the title's actions.
+    Run(&'static str),
 }
 
 /// The toggles of the search and replace inputs.
@@ -141,17 +151,19 @@ pub struct SearchView {
     debounce: Option<gpui::Task<()>>,
     /// The query and options of the last search.
     last_run: Option<String>,
+    /// How the results show.
+    pub list: ResultsList,
 }
 
 impl EventEmitter<SearchViewEvent> for SearchView {}
 
 impl SearchView {
     pub fn new(cx: &mut Context<Self>) -> Self {
-        let field = |cx: &mut Context<Self>, placeholder: &str, context, event| {
+        let field = |cx: &mut Context<Self>, placeholder: &str, context, event: SearchViewEvent| {
             let field = cx.new(|cx| TextField::new(placeholder, context, cx));
             cx.subscribe(&field, move |_, _, change: &FieldEvent, cx| {
                 if matches!(change, FieldEvent::Changed) {
-                    cx.emit(event);
+                    cx.emit(event.clone());
                 }
             })
             .detach();
@@ -208,6 +220,7 @@ impl SearchView {
             running: None,
             debounce: None,
             last_run: None,
+            list: ResultsList::new(cx.focus_handle()),
         }
     }
 
@@ -230,6 +243,7 @@ impl SearchView {
         self.debounce = None;
         self.last_run = None;
         self.results = SearchResults::default();
+        self.list.reset();
         self.found = Found::default();
         self.done = false;
         self.query_error = None;
@@ -437,7 +451,8 @@ impl SearchView {
             at.checked_sub(1).and_then(|at| inputs.get(at))
         };
         let Some(next) = next else {
-            return false;
+            // `selectTreeIfNotSelected`: after the last input come the results.
+            return forward && self.focus_results(window, cx);
         };
         self.field(*next)
             .clone()
@@ -503,6 +518,10 @@ impl SearchView {
     fn key_context(&self) -> KeyContext {
         let mut context = KeyContext::default();
         context.add("searchViewletFocus");
+        context.add("searchViewletVisible");
+        if self.has_results {
+            context.add("hasSearchResult");
+        }
         if self.replace_shown {
             context.add("replaceActive");
         }
@@ -881,9 +900,109 @@ impl SearchView {
     }
 }
 
+impl SearchView {
+    /// The actions of the title (`searchActionsTopBar.ts`, in their `order`): Refresh, Clear
+    /// Search Results, View as Tree or List, and Collapse All or Expand All. They show while the
+    /// pointer is over the view or the view has the keyboard.
+    fn render_title_actions(
+        &self,
+        colors: &Colors,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) -> Div {
+        let has_pattern = !self.query.read(cx).text().is_empty();
+        let has_input = has_pattern
+            || [&self.replace, &self.includes, &self.excludes]
+                .iter()
+                .any(|field| !field.read(cx).text().is_empty());
+        let has_results = !self.results.is_empty();
+        let tree = self.list.mode == settings::SearchViewMode::Tree;
+        let collapse = !has_results || self.has_some_collapsible();
+        let colors = *colors;
+        let action =
+            |name: &'static str, shape: &'static str, command: &'static str, enabled: bool| {
+                let color = if enabled {
+                    colors.side_bar_section_fg
+                } else {
+                    colors.icon_disabled
+                };
+                div()
+                    .id(name)
+                    .debug_selector(move || name.into())
+                    .flex_none()
+                    .ml(px(TITLE_ACTION_GAP))
+                    .p(px(TITLE_ACTION_PADDING))
+                    .rounded(px(TITLE_ACTION_RADIUS))
+                    .when(enabled, |action| {
+                        action
+                            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+                            .on_click(cx.listener(move |_, _, _, cx| {
+                                cx.emit(SearchViewEvent::Run(command));
+                            }))
+                    })
+                    .child(
+                        svg()
+                            .data(shape.as_bytes())
+                            .size(px(ICON_SIZE))
+                            .text_color(rgba(color)),
+                    )
+            };
+        let (tree_name, tree_icon, tree_command) = if tree {
+            (
+                "search-view-as-list",
+                icons::LIST,
+                "search.action.viewAsList",
+            )
+        } else {
+            (
+                "search-view-as-tree",
+                icons::LIST_TREE,
+                "search.action.viewAsTree",
+            )
+        };
+        let (fold_name, fold_icon, fold_command) = if collapse {
+            (
+                "search-collapse-all",
+                icons::COLLAPSE_ALL,
+                "search.action.collapseSearchResults",
+            )
+        } else {
+            (
+                "search-expand-all",
+                icons::EXPAND_ALL,
+                "search.action.expandSearchResults",
+            )
+        };
+        let focused = self.focus.contains_focused(window, cx);
+        div()
+            .ml_auto()
+            .mr(px(TITLE_ACTIONS_RIGHT))
+            .flex()
+            .items_center()
+            .invisible()
+            .group_hover(VIEW_GROUP, |style| style.visible())
+            .when(focused, |actions| actions.visible())
+            .child(action(
+                "search-refresh",
+                icons::REFRESH,
+                "search.action.refreshSearchResults",
+                has_pattern,
+            ))
+            .child(action(
+                "search-clear",
+                icons::LIST_X,
+                "search.action.clearSearchResults",
+                has_results || has_input,
+            ))
+            .child(action(tree_name, tree_icon, tree_command, has_results))
+            .child(action(fold_name, fold_icon, fold_command, has_results))
+    }
+}
+
 impl Render for SearchView {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let colors = active_theme::colors(cx);
+        let title_actions = self.render_title_actions(&colors, window, cx);
         let title = div()
             .flex_none()
             .h(px(TITLE_HEIGHT))
@@ -892,7 +1011,8 @@ impl Render for SearchView {
             .items_center()
             .text_size(px(SMALL_FONT))
             .text_color(rgba(colors.side_bar_title_fg))
-            .child("SEARCH");
+            .child("SEARCH")
+            .child(title_actions);
         // Enter in an input searches: it comes as the command that types a line break.
         let widget = self.render_widget(window, cx).capture_action(cx.listener(
             |_, command: &RunCommand, _, cx| {
@@ -913,10 +1033,12 @@ impl Render for SearchView {
                 .bg(rgba(colors.progress_bar_bg))
         });
         let messages = self.render_messages(&colors, cx);
+        let results = self.render_results(&colors, window, cx);
         div()
             .debug_selector(|| "search-view".into())
             .key_context(self.key_context())
             .track_focus(&self.focus)
+            .group(VIEW_GROUP)
             .relative()
             .size_full()
             .flex()
@@ -924,6 +1046,7 @@ impl Render for SearchView {
             .child(title)
             .child(widget)
             .children(messages)
+            .children(results)
             .children(progress)
     }
 }
@@ -1277,7 +1400,7 @@ mod tests {
         cx.update(|_, cx| {
             let view = shell.read(cx).search_view.clone();
             cx.subscribe(&view, move |_, event: &SearchViewEvent, _| {
-                record.borrow_mut().push(*event);
+                record.borrow_mut().push(event.clone());
             })
             .detach();
         });
diff --git a/crates/ui/src/search_view/list.rs b/crates/ui/src/search_view/list.rs
index d97eb9c..8480fd9 100644
--- a/crates/ui/src/search_view/list.rs
+++ b/crates/ui/src/search_view/list.rs
@@ -7,6 +7,963 @@
 //! badge at least 18 by 18 px, 5 px across, rounded 11 px, 12 px from the right.
 //! MIT, Copyright (c) Microsoft Corporation.
 
+use std::cell::Cell;
+use std::collections::HashMap;
+use std::path::{Path, PathBuf};
+use std::rc::Rc;
+
+use buffer::{Position, Selection};
+use gpui::{
+    AnyElement, Context, Div, FocusHandle, HighlightStyle, KeyContext, MouseButton, ScrollEvent,
+    SharedString, StyledText, Window, canvas, div, prelude::*, px, rgba, svg,
+};
+use search::TextRange;
+use settings::{CollapseResults, SearchOptions, SearchSortOrder, SearchViewMode};
+use theme::ItemKind;
+
+use super::results::{Row, RowKind};
+use super::{SearchView, SearchViewEvent};
+use crate::colors::Colors;
+use crate::file_icons;
+use crate::icons::{CHEVRON_DOWN, CHEVRON_RIGHT};
+use crate::keymap::RunCommand;
+use crate::shell::Shell;
+
+/// `SearchDelegate.ITEM_HEIGHT`.
+pub const ROW_HEIGHT: f32 = 22.0;
+/// `workbench.tree.indent`.
+const INDENT: f32 = 8.0;
+const TWISTIE_WIDTH: f32 = 16.0;
+const TWISTIE_GAP: f32 = 6.0;
+const TWISTIE_SHIFT: f32 = 3.0;
+const ICON_SIZE: f32 = 16.0;
+const ICON_GAP: f32 = 6.0;
+const FONT_SIZE: f32 = 13.0;
+/// `.monaco-icon-label .label-description`: 0.5em in, at 0.9 of the font.
+const DESCRIPTION_GAP: f32 = 6.0;
+/// `.linematch .matchLineNum`.
+const LINE_NUMBER_LEFT: f32 = 7.0;
+const LINE_NUMBER_RIGHT: f32 = 4.0;
+const SMALLER: f32 = 0.9;
+const DIMMED: f32 = 0.7;
+/// `.monaco-count-badge`, and `.search-view .monaco-count-badge`'s margin.
+const BADGE_SIZE: f32 = 18.0;
+const BADGE_PADDING: f32 = 5.0;
+const BADGE_RADIUS: f32 = 11.0;
+const BADGE_FONT: f32 = 11.0;
+const BADGE_RIGHT: f32 = 12.0;
+
+/// A row, whichever place it has in the rows.
+#[derive(Debug, Clone, PartialEq, Eq, Hash)]
+pub enum RowKey {
+    Folder(PathBuf),
+    File(PathBuf),
+    Match(PathBuf, u64),
+}
+
+impl RowKey {
+    fn path(&self) -> &Path {
+        match self {
+            RowKey::Folder(path) | RowKey::File(path) | RowKey::Match(path, _) => path,
+        }
+    }
+}
+
+/// A match to open: VS Code's `searchView.open(element, preserveFocus, sideBySide, pinned)`.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct OpenMatch {
+    pub path: PathBuf,
+    /// What to select; none for a file without matches.
+    pub range: Option<TextRange>,
+    /// The editor takes the keyboard (`!preserveFocus`).
+    pub focus: bool,
+    pub pinned: bool,
+    pub side: bool,
+}
+
+/// The settings the results follow.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct ResultOptions {
+    pub order: SearchSortOrder,
+    pub collapse: CollapseResults,
+    pub line_numbers: bool,
+    pub default_mode: SearchViewMode,
+}
+
+impl Default for ResultOptions {
+    fn default() -> Self {
+        Self::new(&SearchOptions::default())
+    }
+}
+
+impl ResultOptions {
+    pub fn new(search: &SearchOptions) -> Self {
+        Self {
+            order: search.sort_order,
+            collapse: search.collapse_results,
+            line_numbers: search.show_line_numbers,
+            default_mode: search.default_view_mode,
+        }
+    }
+}
+
+/// The list of results: what is expanded, the row with the focus, and how far it scrolled.
+pub struct ResultsList {
+    pub focus: FocusHandle,
+    pub options: ResultOptions,
+    /// Tree or list: `search.defaultViewMode` until the user switches it.
+    pub mode: SearchViewMode,
+    /// What the user expanded (`true`) or collapsed (`false`).
+    pub expanded: HashMap<PathBuf, bool>,
+    pub focused: Option<RowKey>,
+    scroll_top: f32,
+    viewport: Rc<Cell<f32>>,
+}
+
+impl ResultsList {
+    /// A new search: nothing is expanded by hand, nothing has the focus, nothing scrolled.
+    pub fn reset(&mut self) {
+        self.expanded.clear();
+        self.focused = None;
+        self.scroll_top = 0.0;
+    }
+
+    pub fn new(focus: FocusHandle) -> Self {
+        let options = ResultOptions::default();
+        Self {
+            focus,
+            options,
+            mode: options.default_mode,
+            expanded: HashMap::new(),
+            focused: None,
+            scroll_top: 0.0,
+            viewport: Rc::default(),
+        }
+    }
+}
+
+impl SearchView {
+    /// Follows `search.*`: a new `search.defaultViewMode` shows at once.
+    pub fn set_result_options(&mut self, options: ResultOptions, cx: &mut Context<Self>) {
+        if options.default_mode != self.list.options.default_mode {
+            self.list.mode = options.default_mode;
+        }
+        self.list.options = options;
+        cx.notify();
+    }
+
+    /// The rows as they show.
+    pub fn rows(&self) -> Vec<Row> {
+        let options = &self.list.options;
+        self.results.rows(
+            self.list.mode,
+            options.order,
+            options.collapse,
+            &self.list.expanded,
+        )
+    }
+
+    pub fn row_key(&self, row: &Row) -> RowKey {
+        let files = self.results.files();
+        match &row.kind {
+            RowKind::Folder { path, .. } => RowKey::Folder(path.clone()),
+            RowKind::File { file } => RowKey::File(files[*file].path.clone()),
+            RowKind::Match { file, index } => {
+                let file = &files[*file];
+                RowKey::Match(file.path.clone(), file.matches[*index].id)
+            }
+        }
+    }
+
+    fn focused_index(&self, rows: &[Row]) -> Option<usize> {
+        let focused = self.list.focused.as_ref()?;
+        rows.iter().position(|row| self.row_key(row) == *focused)
+    }
+
+    /// A row has rows below it.
+    fn expandable(row: &Row) -> bool {
+        !matches!(row.kind, RowKind::Match { .. })
+    }
+
+    /// Shows or hides what is below a folder or a file.
+    fn set_expanded(&mut self, row: &Row, open: bool) {
+        let key = self.row_key(row);
+        if Self::expandable(row) {
+            self.list.expanded.insert(key.path().to_owned(), open);
+        }
+    }
+
+    /// The match a row shows, or the last match of a file (`getEditorSelectionFromMatch`).
+    fn open_match(&self, key: &RowKey, focus: bool, pinned: bool, side: bool) -> Option<OpenMatch> {
+        let (path, id) = match key {
+            RowKey::Match(path, id) => (path, Some(*id)),
+            RowKey::File(path) => (path, None),
+            RowKey::Folder(_) => return None,
+        };
+        let file = self.results.file(path)?;
+        let found = match id {
+            Some(id) => file.matches.iter().find(|found| found.id == id),
+            None => file.matches.last(),
+        };
+        Some(OpenMatch {
+            path: path.clone(),
+            range: found.map(|found| found.range),
+            focus,
+            pinned,
+            side,
+        })
+    }
+
+    /// The keyboard moves to the row at `index`, which shows.
+    fn focus_row(&mut self, rows: &[Row], index: usize) {
+        if let Some(row) = rows.get(index) {
+            self.list.focused = Some(self.row_key(row));
+            self.scroll_to(index, rows.len(), false);
+        }
+    }
+
+    /// `selectTreeIfNotSelected`: the list takes the keyboard, on its first row if none has it.
+    pub fn focus_results(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        let rows = self.rows();
+        if rows.is_empty() {
+            return false;
+        }
+        if self.focused_index(&rows).is_none() {
+            self.focus_row(&rows, 0);
+        }
+        window.focus(&self.list.focus, cx);
+        cx.notify();
+        true
+    }
+
+    /// The commands of VS Code's lists, for the results. Returns false for others, and for those
+    /// that do not apply here.
+    pub fn run_list(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        let rows = self.rows();
+        if rows.is_empty() {
+            return false;
+        }
+        let last = rows.len() - 1;
+        let at = self.focused_index(&rows);
+        let page = ((self.list.viewport.get() / ROW_HEIGHT).floor() as usize).max(1);
+        let current = at.unwrap_or(0);
+        match id {
+            "list.focusDown" | "list.focusAnyDown" => {
+                let next = at.map_or(0, |at| (at + 1).min(last));
+                self.focus_row(&rows, next);
+            }
+            "list.focusUp" | "list.focusAnyUp" => {
+                let next = at.map_or(0, |at| at.saturating_sub(1));
+                self.focus_row(&rows, next);
+            }
+            "list.focusPageDown" => self.focus_row(&rows, (current + page).min(last)),
+            "list.focusPageUp" => self.focus_row(&rows, current.saturating_sub(page)),
+            "list.focusFirst" | "list.focusAnyFirst" => self.focus_row(&rows, 0),
+            "list.focusLast" | "list.focusAnyLast" => self.focus_row(&rows, last),
+            "list.collapse" => {
+                let row = &rows[current];
+                if Self::expandable(row) && !row.collapsed {
+                    self.set_expanded(row, false);
+                } else if let Some(parent) = rows[..current]
+                    .iter()
+                    .rposition(|above| above.depth < row.depth)
+                {
+                    self.focus_row(&rows, parent);
+                }
+            }
+            "list.expand" => {
+                let row = &rows[current];
+                if Self::expandable(row) && row.collapsed {
+                    self.set_expanded(row, true);
+                } else if Self::expandable(row) && current < last {
+                    self.focus_row(&rows, current + 1);
+                }
+            }
+            "list.toggleExpand" => {
+                let row = rows[current].clone();
+                self.set_expanded(&row, row.collapsed);
+            }
+            "list.collapseAll" => self.collapse_all(cx),
+            "list.select" | "search.action.openResult" | "search.action.openResultToSide" => {
+                let row = rows[current].clone();
+                if let RowKind::Folder { .. } = row.kind {
+                    self.set_expanded(&row, row.collapsed);
+                } else {
+                    let key = self.row_key(&row);
+                    let side = id == "search.action.openResultToSide";
+                    if let Some(open) = self.open_match(&key, true, true, side) {
+                        cx.emit(SearchViewEvent::Open(open));
+                    }
+                }
+            }
+            "search.action.focusSearchFromResults" => {
+                return self.focus_previous_from_results(window, cx);
+            }
+            _ => return false,
+        }
+        cx.notify();
+        true
+    }
+
+    /// `moveFocusFromResults`: the keyboard goes to the last input that shows.
+    fn focus_previous_from_results(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        let Some(input) = self.shown_inputs().last().copied() else {
+            return false;
+        };
+        let field = self.field(input).clone();
+        field.update(cx, |field, cx| field.focus_and_select(window, cx));
+        true
+    }
+
+    /// `search.action.collapseSearchResults`: files and folders are collapsed.
+    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
+        self.set_all_expanded(false, cx);
+    }
+
+    /// `search.action.expandSearchResults`.
+    pub fn expand_all(&mut self, cx: &mut Context<Self>) {
+        self.set_all_expanded(true, cx);
+    }
+
+    fn set_all_expanded(&mut self, open: bool, cx: &mut Context<Self>) {
+        // Every folder and file, those below collapsed ones too: the tree of all of them.
+        let all = HashMap::from_iter(
+            self.results
+                .rows(
+                    self.list.mode,
+                    self.list.options.order,
+                    CollapseResults::AlwaysExpand,
+                    &HashMap::new(),
+                )
+                .iter()
+                .filter(|row| Self::expandable(row))
+                .map(|row| (self.row_key(row).path().to_owned(), open)),
+        );
+        self.list.expanded = all;
+        // A match that hid takes the focus to its file.
+        if let Some(RowKey::Match(path, _)) = &self.list.focused
+            && !open
+        {
+            self.list.focused = Some(RowKey::File(path.clone()));
+        }
+        cx.notify();
+    }
+
+    /// Some file or folder can collapse: the title shows Collapse All, else Expand All.
+    pub fn has_some_collapsible(&self) -> bool {
+        self.rows()
+            .iter()
+            .any(|row| Self::expandable(row) && !row.collapsed)
+    }
+
+    /// `search.action.viewAsTree` and `viewAsList`.
+    pub fn set_view_mode(&mut self, mode: SearchViewMode, cx: &mut Context<Self>) {
+        self.list.mode = mode;
+        cx.notify();
+    }
+
+    /// `selectNextMatch` and `selectPreviousMatch` (F4, Shift+F4): the next match, or the one
+    /// before, round from the end; what hides it is expanded.
+    pub fn select_next_match(
+        &mut self,
+        forward: bool,
+        cx: &mut Context<Self>,
+    ) -> Option<OpenMatch> {
+        // The order of all matches, as if all were expanded.
+        let all = self.results.rows(
+            self.list.mode,
+            self.list.options.order,
+            CollapseResults::AlwaysExpand,
+            &HashMap::new(),
+        );
+        let keys: Vec<RowKey> = all.iter().map(|row| self.row_key(row)).collect();
+        let matches: Vec<usize> = keys
+            .iter()
+            .enumerate()
+            .filter(|(_, key)| matches!(key, RowKey::Match(..)))
+            .map(|(at, _)| at)
+            .collect();
+        if matches.is_empty() {
+            return None;
+        }
+        let at = self
+            .list
+            .focused
+            .as_ref()
+            .and_then(|focused| keys.iter().position(|key| key == focused));
+        let next = match (at, forward) {
+            (None, true) => matches[0],
+            (None, false) => matches[matches.len() - 1],
+            (Some(at), true) => matches
+                .iter()
+                .copied()
+                .find(|&found| found > at)
+                .unwrap_or(matches[0]),
+            (Some(at), false) => matches
+                .iter()
+                .copied()
+                .rev()
+                .find(|&found| found < at)
+                .unwrap_or(matches[matches.len() - 1]),
+        };
+        let key = keys[next].clone();
+        // Its file, and the folders above it, are expanded.
+        let path = key.path().to_owned();
+        self.list.expanded.insert(path.clone(), true);
+        for folder in path.ancestors().skip(1) {
+            if self.list.expanded.get(folder) == Some(&false) {
+                self.list.expanded.insert(folder.to_owned(), true);
+            }
+        }
+        self.list.focused = Some(key.clone());
+        let rows = self.rows();
+        if let Some(index) = self.focused_index(&rows) {
+            self.scroll_to(index, rows.len(), true);
+        }
+        cx.notify();
+        self.open_match(&key, true, false, false)
+    }
+
+    /// The furthest the rows can scroll.
+    fn max_scroll(&self, rows: usize) -> f32 {
+        (rows as f32 * ROW_HEIGHT - self.list.viewport.get()).max(0.0)
+    }
+
+    /// Scrolls so that the row shows: to the middle (`reveal(item, 0.5)`), or just enough.
+    fn scroll_to(&mut self, index: usize, rows: usize, middle: bool) {
+        let top = index as f32 * ROW_HEIGHT;
+        let view = self.list.viewport.get();
+        let scroll = self.list.scroll_top.min(self.max_scroll(rows));
+        if top >= scroll && top + ROW_HEIGHT <= scroll + view {
+            return;
+        }
+        let wanted = if middle {
+            top - (view - ROW_HEIGHT) / 2.0
+        } else if top < scroll {
+            top
+        } else {
+            top + ROW_HEIGHT - view
+        };
+        self.list.scroll_top = wanted.clamp(0.0, self.max_scroll(rows));
+    }
+
+    fn scroll_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
+        let delta = event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
+        let rows = self.rows().len();
+        let top = self.list.scroll_top.min(self.max_scroll(rows)) - delta;
+        self.list.scroll_top = top.clamp(0.0, self.max_scroll(rows));
+        cx.stop_propagation();
+        cx.notify();
+    }
+
+    /// What is true of the results for key bindings' `when`.
+    fn list_key_context(&self, rows: &[Row]) -> KeyContext {
+        let mut context = KeyContext::default();
+        context.add("listFocus");
+        let Some(at) = self.focused_index(rows) else {
+            return context;
+        };
+        let row = &rows[at];
+        context.add("fileMatchOrMatchFocus");
+        match row.kind {
+            RowKind::Folder { .. } => {
+                context.add("folderMatchFocus");
+                context.add("fileMatchOrFolderMatchFocus");
+            }
+            RowKind::File { .. } => {
+                context.add("fileMatchFocus");
+                context.add("fileMatchOrFolderMatchFocus");
+            }
+            RowKind::Match { .. } => context.add("matchFocus"),
+        }
+        if at == 0 {
+            context.add("firstMatchFocus");
+        }
+        if Self::expandable(row) && !row.collapsed {
+            context.add("treeElementCanCollapse");
+        }
+        if Self::expandable(row) && row.collapsed {
+            context.add("treeElementCanExpand");
+        }
+        if row.depth > 0 {
+            context.add("treeElementHasParent");
+        }
+        if Self::expandable(row) {
+            context.add("treeElementHasChild");
+        }
+        context
+    }
+
+    /// A click on a row: a folder or a file shows or hides what is below it; a match opens,
+    /// the keyboard staying here, and for good with a double click.
+    fn click_row(
+        &mut self,
+        row: &Row,
+        event: &gpui::ClickEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let key = self.row_key(row);
+        self.list.focused = Some(key.clone());
+        window.focus(&self.list.focus, cx);
+        if Self::expandable(row) {
+            if event.click_count() == 1 {
+                self.set_expanded(row, row.collapsed);
+            }
+        } else {
+            let twice = event.click_count() > 1;
+            let side = event.modifiers().control || event.modifiers().alt;
+            if let Some(open) = self.open_match(&key, twice, twice, side) {
+                cx.emit(SearchViewEvent::Open(open));
+            }
+        }
+        cx.notify();
+    }
+
+    /// The results, those that show of them.
+    pub(super) fn render_results(
+        &mut self,
+        colors: &Colors,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Option<Div> {
+        let all = self.rows();
+        if all.is_empty() {
+            return None;
+        }
+        let count = all.len();
+        let view = self.list.viewport.get();
+        let shown = if view > 0.0 {
+            view
+        } else {
+            window.viewport_size().height.as_f32()
+        };
+        let top = self.list.scroll_top.min(self.max_scroll(count)).max(0.0);
+        let first = (top / ROW_HEIGHT).floor() as usize;
+        let last = (((top + shown) / ROW_HEIGHT).ceil() as usize).min(count);
+        let list_focused = self.list.focus.is_focused(window);
+        let focused_at = self.focused_index(&all);
+        let key_context = self.list_key_context(&all);
+        let (selected_bg, selected_fg) = if list_focused {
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
+        let line_numbers = self.list.options.line_numbers;
+        let tree = self.list.mode == SearchViewMode::Tree;
+        let rows: Vec<AnyElement> = all[first..last]
+            .iter()
+            .enumerate()
+            .map(|(offset, row)| {
+                let at = first + offset;
+                let selected = focused_at == Some(at);
+                let content = self.render_row(row, tree, line_numbers, colors, window, cx);
+                let clicked = row.clone();
+                let indent = INDENT * row.depth as f32;
+                let chevron = Self::expandable(row).then(|| {
+                    let shape = if row.collapsed {
+                        CHEVRON_RIGHT
+                    } else {
+                        CHEVRON_DOWN
+                    };
+                    svg()
+                        .relative()
+                        .left(px(TWISTIE_SHIFT))
+                        .data(shape.as_bytes())
+                        .size(px(ICON_SIZE))
+                        .text_color(rgba(colors.side_bar_fg))
+                });
+                let outline = (selected && list_focused).then(|| {
+                    div()
+                        .absolute()
+                        .inset_0()
+                        .border_1()
+                        .border_color(rgba(colors.list_focus_outline))
+                });
+                div()
+                    .id(("search-result-row", at))
+                    .relative()
+                    .flex_none()
+                    .h(px(ROW_HEIGHT))
+                    .pl(px(indent))
+                    .flex()
+                    .flex_row()
+                    .items_center()
+                    .overflow_hidden()
+                    .when(selected, |line| {
+                        line.bg(rgba(selected_bg))
+                            .when(selected_fg & 0xff != 0, |line| {
+                                line.text_color(rgba(selected_fg))
+                            })
+                    })
+                    .when(!selected, |line| {
+                        line.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
+                    })
+                    .child(
+                        div()
+                            .flex_none()
+                            .w(px(TWISTIE_WIDTH))
+                            .mr(px(TWISTIE_GAP))
+                            .flex()
+                            .items_center()
+                            .justify_center()
+                            .children(chevron),
+                    )
+                    .child(content)
+                    .children(outline)
+                    .on_click(
+                        cx.listener(move |view, event: &gpui::ClickEvent, window, cx| {
+                            view.click_row(&clicked, event, window, cx);
+                        }),
+                    )
+                    .into_any_element()
+            })
+            .collect();
+        let viewport = self.list.viewport.clone();
+        Some(
+            div()
+                .debug_selector(|| "search-results".into())
+                .key_context(key_context)
+                .track_focus(&self.list.focus)
+                .relative()
+                .flex_1()
+                .min_h_0()
+                .overflow_hidden()
+                .text_size(px(FONT_SIZE))
+                .on_action(cx.listener(|view, command: &RunCommand, window, cx| {
+                    if !view.run_list(&command.id, window, cx) {
+                        cx.propagate();
+                    }
+                }))
+                .on_scroll(cx.listener(|view, event: &ScrollEvent, _, cx| {
+                    view.scroll_wheel(event, cx);
+                }))
+                .on_mouse_down(
+                    MouseButton::Left,
+                    cx.listener(|view, _, window, cx| {
+                        window.focus(&view.list.focus, cx);
+                        cx.notify();
+                    }),
+                )
+                .child(
+                    canvas(
+                        move |bounds, _, _| viewport.set(bounds.size.height.as_f32()),
+                        |_, _, _, _| {},
+                    )
+                    .absolute()
+                    .size_full(),
+                )
+                .child(
+                    div()
+                        .absolute()
+                        .left_0()
+                        .right_0()
+                        .top(px(first as f32 * ROW_HEIGHT - top))
+                        .flex()
+                        .flex_col()
+                        .children(rows),
+                ),
+        )
+    }
+
+    /// What a row shows after its twistie.
+    fn render_row(
+        &self,
+        row: &Row,
+        tree: bool,
+        line_numbers: bool,
+        colors: &Colors,
+        window: &Window,
+        cx: &Context<Self>,
+    ) -> Div {
+        let files = self.results.files();
+        match &row.kind {
+            RowKind::Folder { path, label, count } => {
+                let item = file_icons::describe(path, ItemKind::Folder, !row.collapsed, None);
+                let icon = file_icons::icon(&item, window, cx);
+                let name = label.clone();
+                div()
+                    .debug_selector(move || format!("search-folder-{name}"))
+                    .flex_1()
+                    .min_w_0()
+                    .flex()
+                    .items_center()
+                    .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
+                    .child(
+                        div()
+                            .flex_1()
+                            .min_w_0()
+                            .whitespace_nowrap()
+                            .overflow_hidden()
+                            .text_ellipsis()
+                            .child(SharedString::from(label.clone())),
+                    )
+                    .child(badge(*count, colors))
+            }
+            RowKind::File { file } => {
+                let file = &files[*file];
+                let language = file_icons::language_id(&file.path, None);
+                let item = file_icons::describe(&file.path, ItemKind::File, false, Some(language));
+                let icon = file_icons::icon(&item, window, cx);
+                let name = file.name();
+                // `hidePath` in the tree: the folders above say where it is.
+                let description = (!tree)
+                    .then(|| self.results.description(file))
+                    .flatten()
+                    .filter(|description| !description.is_empty());
+                let selector = format!("search-file-{name}");
+                div()
+                    .debug_selector(move || selector)
+                    .flex_1()
+                    .min_w_0()
+                    .flex()
+                    .items_center()
+                    .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
+                    .child(div().flex_none().child(SharedString::from(name)))
+                    .child(
+                        div()
+                            .flex_1()
+                            .min_w_0()
+                            .ml(px(DESCRIPTION_GAP))
+                            .text_size(px(FONT_SIZE * SMALLER))
+                            .opacity(DIMMED)
+                            .whitespace_nowrap()
+                            .overflow_hidden()
+                            .text_ellipsis()
+                            .children(description.map(SharedString::from)),
+                    )
+                    .child(badge(file.count(), colors))
+            }
+            RowKind::Match { file, index } => {
+                let file = &files[*file];
+                let found = &file.matches[*index];
+                let preview = found.preview();
+                let lines = found.range.end_line - found.range.start_line;
+                let number = line_numbers.then(|| format!("{}:", found.range.start_line + 1));
+                let more = (lines > 0).then(|| format!("+{lines}"));
+                let label: Option<String> = match (number, more) {
+                    (None, None) => None,
+                    (number, more) => Some(format!(
+                        "{}{}",
+                        number.unwrap_or_default(),
+                        more.unwrap_or_default()
+                    )),
+                };
+                let start = preview.before.len();
+                let end = start + preview.inside.len();
+                let text = format!("{}{}{}", preview.before, preview.inside, preview.after);
+                let highlight = HighlightStyle {
+                    background_color: Some(rgba(colors.find_match_highlight).into()),
+                    ..HighlightStyle::default()
+                };
+                let styled = StyledText::new(text).with_highlights([(start..end, highlight)]);
+                let selector = format!("search-match-{}-{}", file.name(), index);
+                div()
+                    .debug_selector(move || selector)
+                    .flex_1()
+                    .min_w_0()
+                    .flex()
+                    .items_center()
+                    .children(label.map(|label| {
+                        let selector = format!("search-line-number-{}-{}", file.name(), index);
+                        div()
+                            .debug_selector(move || selector)
+                            .flex_none()
+                            .ml(px(LINE_NUMBER_LEFT))
+                            .mr(px(LINE_NUMBER_RIGHT))
+                            .opacity(DIMMED)
+                            .text_size(px(FONT_SIZE * SMALLER))
+                            .child(SharedString::from(label))
+                    }))
+                    .child(
+                        div()
+                            .flex_1()
+                            .min_w_0()
+                            .whitespace_nowrap()
+                            .overflow_hidden()
+                            .text_ellipsis()
+                            .child(styled),
+                    )
+            }
+        }
+    }
+}
+
+/// `CountBadge`.
+fn badge(count: usize, colors: &Colors) -> Div {
+    div()
+        .flex_none()
+        .mr(px(BADGE_RIGHT))
+        .min_w(px(BADGE_SIZE))
+        .h(px(BADGE_SIZE))
+        .px(px(BADGE_PADDING))
+        .flex()
+        .items_center()
+        .justify_center()
+        .rounded(px(BADGE_RADIUS))
+        .bg(rgba(colors.badge_bg))
+        .text_color(rgba(colors.badge_fg))
+        .text_size(px(BADGE_FONT))
+        .font_weight(gpui::FontWeight::NORMAL)
+        .child(SharedString::from(count.to_string()))
+}
+
+/// The Search view's results open in the editor.
+impl Shell {
+    /// `searchView.open`: the file opens at the match, which is selected. A match in an untitled
+    /// file shows that editor.
+    pub(crate) fn open_search_match(
+        &mut self,
+        open: OpenMatch,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let selection = open.range.map(|range| {
+            Selection::new(
+                Position::new(range.start_line + 1, range.start_column + 1),
+                Position::new(range.end_line + 1, range.end_column + 1),
+            )
+        });
+        let untitled = (!open.path.is_absolute())
+            .then(|| {
+                let name = open.path.to_string_lossy();
+                self.documents
+                    .iter()
+                    .find(|doc| doc.path.is_none() && doc.untitled == name)
+                    .map(|doc| doc.id)
+            })
+            .flatten();
+        let Some(id) = untitled else {
+            self.open_file_selecting(
+                open.path,
+                selection,
+                open.pinned,
+                open.side,
+                open.focus,
+                window,
+                cx,
+            );
+            return;
+        };
+        self.activate_editor(id, open.focus, window, cx);
+        if let (Some(selection), Some(view)) = (selection, self.active_view()) {
+            view.update(cx, |view, cx| {
+                crate::go_to_file::select_in(view, selection, cx);
+            });
+        }
+    }
+
+    /// `search.action.focusNextSearchResult` (F4) and `focusPreviousSearchResult` (Shift+F4).
+    pub fn focus_next_search_result(
+        &mut self,
+        forward: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let open = self
+            .search_view
+            .update(cx, |view, cx| view.select_next_match(forward, cx));
+        if let Some(open) = open {
+            self.open_search_match(open, window, cx);
+        }
+    }
+
+    /// F4 as a command of its own.
+    pub fn focus_next_search_result_command(
+        &mut self,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.focus_next_search_result(true, window, cx);
+    }
+
+    /// Shift+F4.
+    pub fn focus_previous_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.focus_next_search_result(false, window, cx);
+    }
+
+    /// `search.action.openResult` (Enter on a result), and the two below: the commands of the
+    /// results, when they have the keyboard.
+    pub fn open_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.run_search_list("search.action.openResult", window, cx);
+    }
+
+    /// `search.action.openResultToSide` (Ctrl+Enter on a result).
+    pub fn open_search_result_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.run_search_list("search.action.openResultToSide", window, cx);
+    }
+
+    /// `search.action.focusSearchFromResults` (Ctrl+Up on the first result).
+    pub fn focus_search_from_results(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.run_search_list("search.action.focusSearchFromResults", window, cx);
+    }
+
+    fn run_search_list(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
+        let view = self.search_view.clone();
+        if view.read(cx).list.focus.is_focused(window) {
+            view.update(cx, |view, cx| view.run_list(id, window, cx));
+        }
+    }
+
+    /// `search.action.collapseSearchResults`.
+    pub fn collapse_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.collapse_all(cx));
+    }
+
+    /// `search.action.expandSearchResults`.
+    pub fn expand_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| view.expand_all(cx));
+    }
+
+    /// `search.action.viewAsTree`.
+    pub fn view_search_as_tree(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.set_view_mode(SearchViewMode::Tree, cx));
+    }
+
+    /// `search.action.viewAsList`.
+    pub fn view_search_as_list(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.set_view_mode(SearchViewMode::List, cx));
+    }
+
+    /// `search.action.focusSearchList`: the results take the keyboard.
+    pub fn focus_search_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.search_view
+            .update(cx, |view, cx| view.focus_results(window, cx));
+    }
+
+    /// `search.action.refreshSearchResults`: the search runs again.
+    pub fn refresh_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.run_search(cx);
+    }
+
+    /// `search.action.clearSearchResults`: the results go, the search and replace inputs are
+    /// emptied, and the files to include and exclude too when those were empty already.
+    pub fn clear_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| {
+            let empty = |input| view.field(input).read(cx).text().is_empty();
+            let all_clear = empty(super::SearchInput::Query) && empty(super::SearchInput::Replace);
+            let mut inputs = vec![super::SearchInput::Query, super::SearchInput::Replace];
+            if all_clear {
+                inputs.extend([super::SearchInput::Includes, super::SearchInput::Excludes]);
+            }
+            for input in inputs {
+                let field = view.field(input).clone();
+                field.update(cx, |field, cx| field.set_text("", cx));
+            }
+            view.clear_results(cx);
+        });
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index 9fc6866..8381313 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -281,11 +281,6 @@ impl SearchResults {
         self.files.iter().map(FileMatches::count).sum()
     }
 
-    pub fn clear(&mut self) {
-        self.files.clear();
-        self.by_path.clear();
-    }
-
     /// `add`: a file's matches, as the search found them. Each range of a found line is a match.
     pub fn add(&mut self, result: FileResult) {
         let mut matches = Vec::with_capacity(result.count());
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index ba5581a..d9a3e40 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -49,6 +49,10 @@ impl Shell {
             SearchViewEvent::ReplaceChanged => cx.notify(),
             SearchViewEvent::ReplaceAll => {}
             SearchViewEvent::Link(link) => self.follow_search_link(link, window, cx),
+            SearchViewEvent::Open(open) => self.open_search_match(open, window, cx),
+            SearchViewEvent::Run(id) => {
+                self.run(id, window, cx);
+            }
         }
     }
 
@@ -121,6 +125,7 @@ impl Shell {
             view.debounce = None;
             view.running = None;
             view.results = SearchResults::new(folder);
+            view.list.reset();
             view.found = Found::default();
             view.done = false;
             view.query_error = None;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index ea9b57c..254943b 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -233,7 +233,7 @@ impl Shell {
             .unwrap_or_default();
         let search_view = cx.new(SearchView::new);
         cx.subscribe_in(&search_view, window, |shell, _, event, window, cx| {
-            shell.search_view_event(*event, window, cx);
+            shell.search_view_event(event.clone(), window, cx);
         })
         .detach();
         Self {
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index d13b3d1..bf3d723 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -200,6 +200,9 @@ impl Shell {
             .set_options(crate::editors::part::model_options(&settings));
         self.explorer
             .update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
+        let results = crate::search_view::list::ResultOptions::new(&settings.search);
+        self.search_view
+            .update(cx, |view, cx| view.set_result_options(results, cx));
         // Turning auto-save on saves what is unsaved, as in VS Code.
         let auto_save_on = self.settings.files.auto_save == AutoSave::Off
             && settings.files.auto_save != AutoSave::Off;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`.
Expect: PASS.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): the search results show as a list or a tree, open in the editor and follow F4
```

---

### Task 11: Search results are replaced in their files, dismissed, and the replacement undone

Commits on `wip/p24-plan`: `3114b5b` (test(ui): search results are replaced in their files, dismissed, and the replacement undone) and `6be9875` (feat(ui): search results are replaced in their files, dismissed, and the replacement undone).

**Files:**
- Create: `crates/ui/src/search_view/replace.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/files.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/list.rs`, `crates/ui/src/search_view/results.rs`, `crates/ui/src/search_view/run.rs`
- Test: `crates/ui/src/search_view/replace.rs`

**Interfaces:**
- Consumes: Task 4's `ReplacePattern`; Task 6's `ResultMatch::replace_string`, `replaced_text`; Task 10's list (`Shown`, row actions); `files::save_doc`.
- Produces: in `crates/ui/src/files.rs`: `save_doc()`; in `crates/ui/src/search_view.rs`: `mod replace`; in `crates/ui/src/search_view/replace.rs`: `enum ReplaceTarget`, `struct FileReplacement`, `struct ReplaceUndo`, `after_replace_all_message()`, `replace_all_confirmation()`, `SearchView::replace_pattern()`, `SearchView::replacements()`, `SearchView::remove_matches()`, `SearchView::dismiss()`, `Shell::replace_search_results()`, `Shell::undo_search_replace()`, `Shell::dismiss_search_result()`, `Shell::replace_search_result()`, `Shell::replace_all_search_results()`, `Shell::set_search_replace()`; in `crates/ui/src/search_view/results.rs`: `text_at()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 50c93ec..aa7d969 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -9,6 +9,7 @@
 pub mod history;
 pub mod list;
 pub mod message;
+pub mod replace;
 // Dismissing and replacing results use the rest of it from the next task on.
 #[allow(dead_code)]
 pub mod results;
diff --git a/crates/ui/src/search_view/replace.rs b/crates/ui/src/search_view/replace.rs
new file mode 100644
index 0000000..1c472eb
--- /dev/null
+++ b/crates/ui/src/search_view/replace.rs
@@ -0,0 +1,277 @@
+//! Replacing what the Search view found, as VS Code 1.150.0 does: a match, a file's matches, a
+//! folder's or all of them (`searchActionsRemoveReplace.ts`, `replaceService.ts` and
+//! `searchView.replaceAll`), and dismissing results (`search.action.remove`). A file open in an
+//! editor takes the replacements as one edit, which its editor undoes, and is saved, as
+//! `ReplaceService.replace` saves each file it changed; any other file is read, changed and
+//! written in its own encoding and line endings. Undo with the results focused takes the last
+//! replacement back in all its files, if none changed since, as VS Code's workspace undo.
+//! A match whose text is no longer there is left as it is.
+//! MIT, Copyright (c) Microsoft Corporation.
+
+#[cfg(test)]
+mod tests {
+    use std::fs;
+
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
+
+    use super::*;
+    use crate::search_view::run::tests::{found, press_alt, setup, start, view};
+
+    fn search(text: &str, cx: &mut VisualTestContext) {
+        cx.simulate_input(text);
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn replace_with(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
+        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_search_replace(text, cx)));
+        cx.run_until_parked();
+    }
+
+    /// The results take the keyboard on a row.
+    fn focus_row(shell: &Entity<Shell>, key: RowKey, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    view.list.focused = Some(key);
+                    window.focus(&view.list.focus, cx);
+                    cx.notify();
+                });
+            })
+        });
+        cx.run_until_parked();
+    }
+
+    fn match_key(
+        shell: &Entity<Shell>,
+        name: &str,
+        at: usize,
+        cx: &mut VisualTestContext,
+    ) -> RowKey {
+        view(shell, cx, |view, _| {
+            let file = view
+                .results
+                .files()
+                .iter()
+                .find(|file| file.path.ends_with(name))
+                .unwrap();
+            RowKey::Match(file.path.clone(), file.matches[at].id)
+        })
+    }
+
+    #[test]
+    fn the_messages_are_vs_codes() {
+        assert_eq!(
+            replace_all_confirmation(4, 3, "bye"),
+            "Replace 4 occurrences across 3 files with 'bye'?"
+        );
+        assert_eq!(
+            replace_all_confirmation(1, 1, ""),
+            "Replace 1 occurrence across 1 file?"
+        );
+        let long = (0..12)
+            .map(|n| n.to_string())
+            .collect::<Vec<_>>()
+            .join("\n");
+        assert!(replace_all_confirmation(2, 1, &long).ends_with("9\n...'?"));
+        assert_eq!(
+            after_replace_all_message(4, 3, "bye"),
+            "Replaced 4 occurrences across 3 files with 'bye'."
+        );
+        assert_eq!(
+            after_replace_all_message(1, 2, ""),
+            "Replaced 1 occurrence across 2 files."
+        );
+    }
+
+    #[gpui::test]
+    fn replacing_a_match_changes_only_it_in_its_file(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        let second = match_key(&shell, "a.txt", 1, cx);
+        focus_row(&shell, second, cx);
+        cx.simulate_keystrokes("ctrl-shift-1");
+        cx.run_until_parked();
+        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
+        assert_eq!(a, "hello world\nbye again\n");
+        assert_eq!(found(&shell, cx), (3, 3));
+        // The keyboard is on the next match; the replacement goes in the history.
+        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
+        assert!(matches!(focused, Some(RowKey::Match(path, _)) if path.ends_with("notes.md")));
+        let history = view(&shell, cx, |view, _| view.replace_history.items().to_vec());
+        assert_eq!(history, ["bye"]);
+    }
+
+    #[gpui::test]
+    fn replace_all_asks_first_then_changes_every_file(cx: &mut TestAppContext) {
+        let setup = setup();
+        fs::write(setup.project.path().join("crlf.txt"), "hello\r\nhello\r\n").unwrap();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        let button = cx.debug_bounds("search-replace-all").unwrap();
+        cx.simulate_click(button.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.has_pending_prompt());
+        cx.simulate_prompt_answer("Replace");
+        cx.run_until_parked();
+        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
+        assert_eq!(read("a.txt"), "bye world\nbye again\n");
+        assert_eq!(read("src/b.rs"), "fn bye() {}\n");
+        assert_eq!(read("notes.md"), "bye\n");
+        // The line endings stay.
+        assert_eq!(read("crlf.txt"), "bye\r\nbye\r\n");
+        assert_eq!(found(&shell, cx), (0, 0));
+        let message = view(&shell, cx, |view, _| view.replace_message.clone());
+        assert_eq!(
+            message.as_deref(),
+            Some("Replaced 6 occurrences across 4 files with 'bye'.")
+        );
+    }
+
+    #[gpui::test]
+    fn cancelling_replace_all_changes_nothing(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        run(&shell, "search.action.replaceAll", cx);
+        cx.simulate_prompt_answer("Cancel");
+        cx.run_until_parked();
+        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
+        assert_eq!(a, "hello world\nhello again\n");
+        assert_eq!(found(&shell, cx), (3, 4));
+    }
+
+    #[gpui::test]
+    fn a_regular_expression_replaces_with_its_groups(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        press_alt("alt-r", cx);
+        search("(h|H)ello", cx);
+        replace_with(&shell, "$1i", cx);
+        let notes = match_key(&shell, "notes.md", 0, cx);
+        focus_row(&shell, notes, cx);
+        run(&shell, "search.action.replace", cx);
+        let notes = fs::read_to_string(setup.project.path().join("notes.md")).unwrap();
+        assert_eq!(notes, "Hi\n");
+    }
+
+    #[gpui::test]
+    fn an_open_file_takes_the_replacement_as_one_edit_and_is_saved(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        let path = setup.project.path().join("a.txt");
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell.open_file_selecting(path.clone(), None, true, false, false, window, cx);
+            })
+        });
+        cx.run_until_parked();
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        focus_row(&shell, RowKey::File(path.clone()), cx);
+        cx.simulate_keystrokes("ctrl-shift-1");
+        cx.run_until_parked();
+        let text = |cx: &mut VisualTestContext| {
+            cx.update(|_, cx| {
+                let view = shell.read(cx).active_view().unwrap();
+                view.read(cx).editor.buffer().text()
+            })
+        };
+        assert_eq!(text(cx), "bye world\nbye again\n");
+        assert_eq!(fs::read_to_string(&path).unwrap(), "bye world\nbye again\n");
+        // One undo in the editor takes both back.
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_active_editor(window, cx)));
+        cx.simulate_keystrokes("ctrl-z");
+        cx.run_until_parked();
+        assert_eq!(text(cx), "hello world\nhello again\n");
+    }
+
+    #[gpui::test]
+    fn undo_in_the_results_takes_the_last_replacement_back(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        run(&shell, "search.action.replaceAll", cx);
+        cx.simulate_prompt_answer("Replace");
+        cx.run_until_parked();
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell
+                    .search_view
+                    .update(cx, |view, cx| window.focus(&view.list.focus, cx));
+            })
+        });
+        cx.simulate_keystrokes("ctrl-z");
+        cx.run_until_parked();
+        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
+        assert_eq!(read("a.txt"), "hello world\nhello again\n");
+        assert_eq!(read("notes.md"), "Hello\n");
+    }
+
+    #[gpui::test]
+    fn a_match_that_changed_since_the_search_stays(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        let a = setup.project.path().join("a.txt");
+        fs::write(&a, "jello world\nhello again\n").unwrap();
+        replace_with(&shell, "bye", cx);
+        focus_row(&shell, RowKey::File(a.clone()), cx);
+        run(&shell, "search.action.replaceAllInFile", cx);
+        assert_eq!(fs::read_to_string(&a).unwrap(), "jello world\nbye again\n");
+        // The match that was not replaced is still a result.
+        let left = view(&shell, cx, |view, _| {
+            view.results.file(&a).map(|file| file.count())
+        });
+        assert_eq!(left, Some(1));
+    }
+
+    #[gpui::test]
+    fn delete_dismisses_a_result_and_the_next_takes_the_keyboard(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        let first = match_key(&shell, "a.txt", 0, cx);
+        let second = match_key(&shell, "a.txt", 1, cx);
+        focus_row(&shell, first, cx);
+        cx.simulate_keystrokes("delete");
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (3, 3));
+        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
+        assert_eq!(focused, Some(second));
+        // A file goes with all its matches; nothing changes on disk.
+        let notes = setup.project.path().join("notes.md");
+        focus_row(&shell, RowKey::File(notes.clone()), cx);
+        let dismiss = cx.debug_bounds("search-dismiss-notes.md").unwrap();
+        cx.simulate_click(dismiss.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(found(&shell, cx), (2, 2));
+        assert_eq!(fs::read_to_string(notes).unwrap(), "Hello\n");
+    }
+
+    #[gpui::test]
+    fn the_row_actions_replace_only_while_the_replace_input_shows(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        let notes = setup.project.path().join("notes.md");
+        focus_row(&shell, RowKey::File(notes.clone()), cx);
+        assert!(cx.debug_bounds("search-replace-notes.md").is_none());
+        replace_with(&shell, "bye", cx);
+        let button = cx.debug_bounds("search-replace-notes.md").unwrap();
+        cx.simulate_click(button.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(fs::read_to_string(notes).unwrap(), "bye\n");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_view`.
Expect: does not compile: 19 errors, such as "cannot find type `RowKey`", "cannot find function `replace_all_confirmation`", "cannot find function `after_replace_all_message`" and "no field `replace_message`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 3f028a1..8ad2fab 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -293,5 +293,12 @@
     { "key": "shift+f4", "command": "search.action.focusPreviousSearchResult" },
     { "key": "enter", "command": "search.action.openResult", "when": "searchViewletVisible && fileMatchOrMatchFocus" },
     { "key": "ctrl+enter", "command": "search.action.openResultToSide", "when": "searchViewletVisible && fileMatchOrMatchFocus" },
-    { "key": "ctrl+up", "command": "search.action.focusSearchFromResults", "when": "searchViewletVisible && firstMatchFocus" }
+    { "key": "ctrl+up", "command": "search.action.focusSearchFromResults", "when": "searchViewletVisible && firstMatchFocus" },
+    { "key": "delete", "command": "search.action.remove", "when": "searchViewletVisible && fileMatchOrMatchFocus" },
+    { "key": "ctrl+shift+1", "command": "search.action.replace", "when": "searchViewletVisible && replaceActive && matchFocus && isEditableItem" },
+    { "key": "ctrl+shift+1", "command": "search.action.replaceAllInFile", "when": "searchViewletVisible && replaceActive && fileMatchFocus && isEditableItem" },
+    { "key": "ctrl+shift+enter", "command": "search.action.replaceAllInFile", "when": "searchViewletVisible && replaceActive && fileMatchFocus && isEditableItem" },
+    { "key": "ctrl+shift+1", "command": "search.action.replaceAllInFolder", "when": "searchViewletVisible && replaceActive && folderMatchFocus && isEditableItem" },
+    { "key": "ctrl+shift+enter", "command": "search.action.replaceAllInFolder", "when": "searchViewletVisible && replaceActive && folderMatchFocus && isEditableItem" },
+    { "key": "ctrl+alt+enter", "command": "search.action.replaceAll", "when": "searchViewletVisible && replaceActive && !findWidgetVisible" }
 ]
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index db75863..ff8e589 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -958,6 +958,14 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
             Transparent("foreground", 0.7),
         ],
     ),
+    (
+        "diffEditor.insertedTextBackground",
+        [Hex(0x9ccc2c33), Hex(0x9ccc2c40), Unset, Unset],
+    ),
+    (
+        "diffEditor.removedTextBackground",
+        [Hex(0xff000033), Hex(0xff000033), Unset, Unset],
+    ),
     (
         "textLink.foreground",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 5df795f..f16ba6f 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -531,6 +531,10 @@ pub struct Colors {
     pub search_results_info_fg: u32,
     /// `textLink.foreground`.
     pub text_link_fg: u32,
+    /// `diffEditor.removedTextBackground` and `insertedTextBackground`: a match struck through
+    /// and its replacement, in the Search view.
+    pub diff_removed_text_bg: u32,
+    pub diff_inserted_text_bg: u32,
     pub widget_shadow: u32,
     pub widget_border_outer: u32,
     /// The find widget.
@@ -694,6 +698,8 @@ impl Colors {
             progress_bar_bg: opaque(BORDER_ACTIVE),
             search_results_info_fg: opaque(TEXT_MUTED),
             text_link_fg: opaque(TEXT_LINK),
+            diff_removed_text_bg: DIFF_DELETED_INLINE,
+            diff_inserted_text_bg: DIFF_ADDED_INLINE,
             widget_shadow: MODAL_OVERLAY,
             widget_border_outer: opaque(BORDER_DEFAULT),
             option_active_bg: opaque(SURFACE_SELECTED),
@@ -880,6 +886,8 @@ impl Colors {
             progress_bar_bg: color("progressBar.background"),
             search_results_info_fg: color("search.resultsInfoForeground"),
             text_link_fg: color("textLink.foreground"),
+            diff_removed_text_bg: color("diffEditor.removedTextBackground"),
+            diff_inserted_text_bg: color("diffEditor.insertedTextBackground"),
             widget_shadow: color("widget.shadow"),
             widget_border_outer: color("widget.border"),
             option_active_bg: color("inputOption.activeBackground"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index e12b347..1b4cd98 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -752,6 +752,26 @@ const COMMANDS: &[(&str, Command)] = &[
         "search.action.focusSearchFromResults",
         Command::Window(Shell::focus_search_from_results),
     ),
+    (
+        "search.action.remove",
+        Command::Window(Shell::dismiss_search_result),
+    ),
+    (
+        "search.action.replace",
+        Command::Window(Shell::replace_search_result),
+    ),
+    (
+        "search.action.replaceAllInFile",
+        Command::Window(Shell::replace_search_result),
+    ),
+    (
+        "search.action.replaceAllInFolder",
+        Command::Window(Shell::replace_search_result),
+    ),
+    (
+        "search.action.replaceAll",
+        Command::Window(Shell::replace_all_search_results),
+    ),
     (
         "workbench.action.togglePanel",
         Command::Window(Shell::toggle_panel),
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 24a901f..e631567 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -767,6 +767,15 @@ async fn may_discard_for_reopen(
     ask(cx, message, Some(detail), &buttons).await == 0
 }
 
+/// Saves a file the window changed itself, as Replace in Files does.
+pub(crate) async fn save_doc(
+    shell: &WeakEntity<Shell>,
+    id: DocId,
+    cx: &mut AsyncWindowContext,
+) -> bool {
+    save(shell, id, false, cx).await
+}
+
 /// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
 /// after a cancelled question, and when the text changed during the save.
 async fn save(
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index aa7d969..99ab821 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -10,8 +10,6 @@ pub mod history;
 pub mod list;
 pub mod message;
 pub mod replace;
-// Dismissing and replacing results use the rest of it from the next task on.
-#[allow(dead_code)]
 pub mod results;
 mod run;
 
@@ -87,8 +85,10 @@ pub enum SearchViewEvent {
     ReplaceAll,
     Link(MessageLink),
     Open(OpenMatch),
-    /// A command of the title's actions.
+    /// A command of the title's actions or of a row's.
     Run(&'static str),
+    /// Undo with the results focused.
+    UndoReplace,
 }
 
 /// The toggles of the search and replace inputs.
@@ -154,6 +154,10 @@ pub struct SearchView {
     last_run: Option<String>,
     /// How the results show.
     pub list: ResultsList,
+    /// The last replacement, for Undo in the results.
+    pub last_replace: Option<replace::ReplaceUndo>,
+    /// `Replaced 3 occurrences across 2 files with 'x'.`, until the next search.
+    pub replace_message: Option<String>,
 }
 
 impl EventEmitter<SearchViewEvent> for SearchView {}
@@ -222,6 +226,8 @@ impl SearchView {
             debounce: None,
             last_run: None,
             list: ResultsList::new(cx.focus_handle()),
+            last_replace: None,
+            replace_message: None,
         }
     }
 
@@ -245,6 +251,7 @@ impl SearchView {
         self.last_run = None;
         self.results = SearchResults::default();
         self.list.reset();
+        self.replace_message = None;
         self.found = Found::default();
         self.done = false;
         self.query_error = None;
@@ -852,6 +859,8 @@ impl SearchView {
         let mut lines: Vec<Vec<MessagePart>> = Vec::new();
         if let Some(error) = &self.query_error {
             lines.push(vec![MessagePart::Text(error.clone())]);
+        } else if let Some(replaced) = &self.replace_message {
+            lines.push(vec![MessagePart::Text(replaced.clone())]);
         } else {
             let line = message::message(&self.found, self.done, &self.scope);
             if !line.is_empty() {
diff --git a/crates/ui/src/search_view/list.rs b/crates/ui/src/search_view/list.rs
index 8480fd9..bf9cd14 100644
--- a/crates/ui/src/search_view/list.rs
+++ b/crates/ui/src/search_view/list.rs
@@ -52,6 +52,13 @@ const BADGE_PADDING: f32 = 5.0;
 const BADGE_RADIUS: f32 = 11.0;
 const BADGE_FONT: f32 = 11.0;
 const BADGE_RIGHT: f32 = 12.0;
+/// `.monaco-action-bar` of a row: 0.4em before, 0.8em after, 0.2em between, 2 px around each.
+const ACTIONS_LEFT: f32 = 5.2;
+const ACTIONS_RIGHT: f32 = 10.4;
+const ACTION_GAP: f32 = 2.6;
+const ACTION_PADDING: f32 = 2.0;
+const ACTION_RADIUS: f32 = 5.0;
+const ROW_GROUP: &str = "search-result-row";
 
 /// A row, whichever place it has in the rows.
 #[derive(Debug, Clone, PartialEq, Eq, Hash)]
@@ -88,6 +95,8 @@ pub struct ResultOptions {
     pub collapse: CollapseResults,
     pub line_numbers: bool,
     pub default_mode: SearchViewMode,
+    /// `search.smartCase`, for the replacements of the previews.
+    pub smart_case: bool,
 }
 
 impl Default for ResultOptions {
@@ -103,6 +112,7 @@ impl ResultOptions {
             collapse: search.collapse_results,
             line_numbers: search.show_line_numbers,
             default_mode: search.default_view_mode,
+            smart_case: search.smart_case,
         }
     }
 }
@@ -239,6 +249,15 @@ impl SearchView {
     /// The commands of VS Code's lists, for the results. Returns false for others, and for those
     /// that do not apply here.
     pub fn run_list(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        // Undo takes the last replacement back; neither goes to the editor from here.
+        match id {
+            "undo" => {
+                cx.emit(SearchViewEvent::UndoReplace);
+                return true;
+            }
+            "redo" => return true,
+            _ => {}
+        }
         let rows = self.rows();
         if rows.is_empty() {
             return false;
@@ -476,6 +495,7 @@ impl SearchView {
             }
             RowKind::Match { .. } => context.add("matchFocus"),
         }
+        context.add("isEditableItem");
         if at == 0 {
             context.add("firstMatchFocus");
         }
@@ -527,10 +547,8 @@ impl SearchView {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Option<Div> {
+        // The list is there when it is empty too, as VS Code's tree: it keeps the keyboard.
         let all = self.rows();
-        if all.is_empty() {
-            return None;
-        }
         let count = all.len();
         let view = self.list.viewport.get();
         let shown = if view > 0.0 {
@@ -557,13 +575,24 @@ impl SearchView {
         };
         let line_numbers = self.list.options.line_numbers;
         let tree = self.list.mode == SearchViewMode::Tree;
+        // `isReplaceActive() && !!replaceString`: the matches show what they become.
+        let replace_text = self.replace.read(cx).text();
+        let preview = (self.replace_shown && !replace_text.is_empty())
+            .then(|| self.replace_pattern(self.list.options.smart_case, cx))
+            .flatten();
         let rows: Vec<AnyElement> = all[first..last]
             .iter()
             .enumerate()
             .map(|(offset, row)| {
                 let at = first + offset;
                 let selected = focused_at == Some(at);
-                let content = self.render_row(row, tree, line_numbers, colors, window, cx);
+                let shown = Shown {
+                    tree,
+                    line_numbers,
+                    replace: preview.as_ref(),
+                };
+                let content = self.render_row(row, &shown, colors, window, cx);
+                let actions = self.render_row_actions(row, selected, colors, cx);
                 let clicked = row.clone();
                 let indent = INDENT * row.depth as f32;
                 let chevron = Self::expandable(row).then(|| {
@@ -588,6 +617,7 @@ impl SearchView {
                 });
                 div()
                     .id(("search-result-row", at))
+                    .group(ROW_GROUP)
                     .relative()
                     .flex_none()
                     .h(px(ROW_HEIGHT))
@@ -616,6 +646,7 @@ impl SearchView {
                             .children(chevron),
                     )
                     .child(content)
+                    .child(actions)
                     .children(outline)
                     .on_click(
                         cx.listener(move |view, event: &gpui::ClickEvent, window, cx| {
@@ -672,16 +703,100 @@ impl SearchView {
         )
     }
 
+    /// `MenuId.SearchActionMenu`'s inline actions: Replace or Replace All while the replace
+    /// input shows, and Dismiss. They show while the pointer is over the row or it has the focus.
+    fn render_row_actions(
+        &self,
+        row: &Row,
+        selected: bool,
+        colors: &Colors,
+        cx: &mut Context<Self>,
+    ) -> Div {
+        use crate::find_widget::{Icon, icon};
+        let key = self.row_key(row);
+        let is_match = matches!(row.kind, RowKind::Match { .. });
+        let color = colors.icon;
+        let hover = colors.toolbar_hover;
+        let action = |name: String, shape: Icon, target: RowKey, replace: bool| {
+            let id = SharedString::from(name.clone());
+            div()
+                .id(gpui::ElementId::Name(id))
+                .debug_selector(move || name)
+                .flex_none()
+                .ml(px(ACTION_GAP))
+                .p(px(ACTION_PADDING))
+                .rounded(px(ACTION_RADIUS))
+                .hover(move |style| style.bg(rgba(hover)))
+                .child(icon(shape, color))
+                .on_click(cx.listener(move |view, _, window, cx| {
+                    cx.stop_propagation();
+                    view.list.focused = Some(target.clone());
+                    window.focus(&view.list.focus, cx);
+                    if replace {
+                        cx.emit(SearchViewEvent::Run("search.action.replace"));
+                    } else {
+                        view.dismiss(&target, cx);
+                    }
+                }))
+        };
+        let label = match &key {
+            RowKey::Folder(path) | RowKey::File(path) => path
+                .file_name()
+                .map(|name| name.to_string_lossy().into_owned())
+                .unwrap_or_default(),
+            RowKey::Match(..) => match row.kind {
+                RowKind::Match { file, index } => {
+                    format!("{}-{index}", self.results.files()[file].name())
+                }
+                _ => String::new(),
+            },
+        };
+        let replace = self.replace_shown.then(|| {
+            let shape = if is_match {
+                Icon::Replace
+            } else {
+                Icon::ReplaceAll
+            };
+            action(format!("search-replace-{label}"), shape, key.clone(), true)
+        });
+        // Over the badge, at the right: shown or hidden without moving the text.
+        div()
+            .absolute()
+            .top_0()
+            .bottom_0()
+            .right_0()
+            .pl(px(ACTIONS_LEFT))
+            .pr(px(ACTIONS_RIGHT))
+            .flex()
+            .items_center()
+            .when(!selected, |actions| {
+                actions
+                    .invisible()
+                    .group_hover(ROW_GROUP, |style| style.visible())
+            })
+            .children(replace)
+            .child(action(
+                format!("search-dismiss-{label}"),
+                Icon::X,
+                key,
+                false,
+            ))
+    }
+
     /// What a row shows after its twistie.
     fn render_row(
         &self,
         row: &Row,
-        tree: bool,
-        line_numbers: bool,
+        shown: &Shown,
         colors: &Colors,
         window: &Window,
         cx: &Context<Self>,
     ) -> Div {
+        let Shown {
+            tree,
+            line_numbers,
+            replace,
+        } = *shown;
         let files = self.results.files();
         match &row.kind {
             RowKind::Folder { path, label, count } => {
@@ -704,7 +819,7 @@ impl SearchView {
                             .text_ellipsis()
                             .child(SharedString::from(label.clone())),
                     )
-                    .child(badge(*count, colors))
+                    .child(badge(*count, row_selected(self, row), colors))
             }
             RowKind::File { file } => {
                 let file = &files[*file];
@@ -738,7 +853,7 @@ impl SearchView {
                             .text_ellipsis()
                             .children(description.map(SharedString::from)),
                     )
-                    .child(badge(file.count(), colors))
+                    .child(badge(file.count(), row_selected(self, row), colors))
             }
             RowKind::Match { file, index } => {
                 let file = &files[*file];
@@ -757,12 +872,45 @@ impl SearchView {
                 };
                 let start = preview.before.len();
                 let end = start + preview.inside.len();
-                let text = format!("{}{}{}", preview.before, preview.inside, preview.after);
-                let highlight = HighlightStyle {
-                    background_color: Some(rgba(colors.find_match_highlight).into()),
-                    ..HighlightStyle::default()
+                let with = replace.map(|pattern| found.replace_string(pattern, self.preserve_case));
+                let text = format!(
+                    "{}{}{}{}",
+                    preview.before,
+                    preview.inside,
+                    with.as_deref().unwrap_or(""),
+                    preview.after
+                );
+                let highlights = match &with {
+                    // `.replace.findInFileMatch` and `.replaceMatch`.
+                    Some(with) => vec![
+                        (
+                            start..end,
+                            HighlightStyle {
+                                background_color: Some(rgba(colors.diff_removed_text_bg).into()),
+                                strikethrough: Some(gpui::StrikethroughStyle {
+                                    thickness: px(1.0),
+                                    color: None,
+                                }),
+                                ..HighlightStyle::default()
+                            },
+                        ),
+                        (
+                            end..end + with.len(),
+                            HighlightStyle {
+                                background_color: Some(rgba(colors.diff_inserted_text_bg).into()),
+                                ..HighlightStyle::default()
+                            },
+                        ),
+                    ],
+                    None => vec![(
+                        start..end,
+                        HighlightStyle {
+                            background_color: Some(rgba(colors.find_match_highlight).into()),
+                            ..HighlightStyle::default()
+                        },
+                    )],
                 };
-                let styled = StyledText::new(text).with_highlights([(start..end, highlight)]);
+                let styled = StyledText::new(text).with_highlights(highlights);
                 let selector = format!("search-match-{}-{}", file.name(), index);
                 div()
                     .debug_selector(move || selector)
@@ -795,10 +943,25 @@ impl SearchView {
     }
 }
 
-/// `CountBadge`.
-fn badge(count: usize, colors: &Colors) -> Div {
+/// How the rows show: as a tree, with line numbers, with what the matches become.
+#[derive(Clone, Copy)]
+struct Shown<'a> {
+    tree: bool,
+    line_numbers: bool,
+    replace: Option<&'a search::ReplacePattern>,
+}
+
+/// The row has the focus of the results.
+fn row_selected(view: &SearchView, row: &Row) -> bool {
+    view.list.focused.as_ref() == Some(&view.row_key(row))
+}
+
+/// `CountBadge`; hidden while the row's actions show, as in a narrow view.
+fn badge(count: usize, selected: bool, colors: &Colors) -> Div {
     div()
         .flex_none()
+        .when(selected, |badge| badge.invisible())
+        .group_hover(ROW_GROUP, |style| style.invisible())
         .mr(px(BADGE_RIGHT))
         .min_w(px(BADGE_SIZE))
         .h(px(BADGE_SIZE))
diff --git a/crates/ui/src/search_view/replace.rs b/crates/ui/src/search_view/replace.rs
index 1c472eb..00ca591 100644
--- a/crates/ui/src/search_view/replace.rs
+++ b/crates/ui/src/search_view/replace.rs
@@ -8,6 +8,534 @@
 //! A match whose text is no longer there is left as it is.
 //! MIT, Copyright (c) Microsoft Corporation.
 
+use std::ops::Not;
+use std::path::{Path, PathBuf};
+
+use backend::{Expected, FileStat, WriteOptions};
+use buffer::{Edit, Range};
+use gpui::{AppContext, Context, Window};
+use search::{ReplacePattern, TextRange};
+
+use super::SearchView;
+use super::list::RowKey;
+use super::results::{Row, replaced_text, text_at};
+use crate::editors::part::DocId;
+use crate::files::{self, ask};
+use crate::shell::Shell;
+
+/// What to replace or dismiss: a row of the results, or all of them.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum ReplaceTarget {
+    Row(RowKey),
+    All,
+}
+
+/// The replacements of one file: each match's range, the text it had and what it becomes.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct FileReplacement {
+    pub path: PathBuf,
+    pub matches: Vec<(u64, TextRange, String, String)>,
+}
+
+/// How a file was before a replacement and after it, to undo it.
+#[derive(Debug, Clone)]
+enum Undo {
+    Open {
+        doc: DocId,
+        before: String,
+        after: String,
+    },
+    Closed {
+        path: PathBuf,
+        before: Vec<u8>,
+        written: FileStat,
+    },
+}
+
+/// The last replacement, across its files.
+#[derive(Debug, Clone, Default)]
+pub struct ReplaceUndo {
+    files: Vec<Undo>,
+}
+
+/// `Replaced {0} occurrences across {1} files with '{2}'.`, and its other forms.
+pub fn after_replace_all_message(occurrences: usize, files: usize, with: &str) -> String {
+    let what = if occurrences == 1 {
+        "occurrence"
+    } else {
+        "occurrences"
+    };
+    let where_ = if files == 1 { "file" } else { "files" };
+    if with.is_empty() {
+        format!("Replaced {occurrences} {what} across {files} {where_}.")
+    } else {
+        format!("Replaced {occurrences} {what} across {files} {where_} with '{with}'.")
+    }
+}
+
+/// `Replace {0} occurrences across {1} files with '{2}'?`, and its other forms; a long
+/// replacement shows its first 10 lines.
+pub fn replace_all_confirmation(occurrences: usize, files: usize, with: &str) -> String {
+    let what = if occurrences == 1 {
+        "occurrence"
+    } else {
+        "occurrences"
+    };
+    let where_ = if files == 1 { "file" } else { "files" };
+    let lines: Vec<&str> = with.split('\n').collect();
+    let shown = if lines.len() > 10 {
+        format!("{}\n...", lines[..10].join("\n"))
+    } else {
+        with.to_owned()
+    };
+    if shown.is_empty() {
+        format!("Replace {occurrences} {what} across {files} {where_}?")
+    } else {
+        format!("Replace {occurrences} {what} across {files} {where_} with '{shown}'?")
+    }
+}
+
+/// The text a match had, as a range of `text` shows it, without `\r`.
+fn same_text(found: &str, expected: &str) -> bool {
+    found.replace("\r\n", "\n") == expected.replace("\r\n", "\n")
+}
+
+/// The replacement, with the line breaks of the file.
+fn with_line_breaks(text: &str, crlf: bool) -> String {
+    if crlf {
+        text.replace("\r\n", "\n").replace('\n', "\r\n")
+    } else {
+        text.to_owned()
+    }
+}
+
+impl SearchView {
+    /// The replacement pattern of the replace input, for the query of the search input.
+    pub fn replace_pattern(&self, smart_case: bool, cx: &gpui::App) -> Option<ReplacePattern> {
+        let query = self.text_query(smart_case, cx);
+        ReplacePattern::new(&self.replace.read(cx).text(), &query).ok()
+    }
+
+    /// The files and matches a target covers.
+    fn target_matches(&self, target: &ReplaceTarget) -> Vec<(PathBuf, Vec<u64>)> {
+        let files = self.results.files();
+        let whole = |path: &Path| {
+            files
+                .iter()
+                .find(|file| file.path == path)
+                .map(|file| {
+                    (
+                        file.path.clone(),
+                        file.matches.iter().map(|found| found.id).collect(),
+                    )
+                })
+                .into_iter()
+                .collect()
+        };
+        match target {
+            ReplaceTarget::All => files
+                .iter()
+                .map(|file| {
+                    (
+                        file.path.clone(),
+                        file.matches.iter().map(|found| found.id).collect(),
+                    )
+                })
+                .collect(),
+            ReplaceTarget::Row(RowKey::Match(path, id)) => vec![(path.clone(), vec![*id])],
+            ReplaceTarget::Row(RowKey::File(path)) => whole(path),
+            ReplaceTarget::Row(RowKey::Folder(folder)) => files
+                .iter()
+                .filter(|file| file.path.starts_with(folder))
+                .map(|file| {
+                    (
+                        file.path.clone(),
+                        file.matches.iter().map(|found| found.id).collect(),
+                    )
+                })
+                .collect(),
+        }
+    }
+
+    /// What replacing a target changes, file by file.
+    pub fn replacements(
+        &self,
+        target: &ReplaceTarget,
+        smart_case: bool,
+        cx: &gpui::App,
+    ) -> Vec<FileReplacement> {
+        let Some(pattern) = self.replace_pattern(smart_case, cx) else {
+            return Vec::new();
+        };
+        self.target_matches(target)
+            .into_iter()
+            .filter_map(|(path, ids)| {
+                let file = self.results.file(&path)?;
+                let matches = file
+                    .matches
+                    .iter()
+                    .filter(|found| ids.contains(&found.id))
+                    .map(|found| {
+                        (
+                            found.id,
+                            found.range,
+                            found.full_match_text(false),
+                            found.replace_string(&pattern, self.preserve_case),
+                        )
+                    })
+                    .collect();
+                Some(FileReplacement { path, matches })
+            })
+            .collect()
+    }
+
+    /// Takes matches out of the results; the keyboard goes to the row after them of the same
+    /// kind, or the last of that kind (`getElementToFocusAfterRemoved`).
+    pub fn remove_matches(&mut self, removed: &[(PathBuf, Vec<u64>)], cx: &mut Context<Self>) {
+        let before = self.rows();
+        let before_keys: Vec<RowKey> = before.iter().map(|row| self.row_key(row)).collect();
+        let kind = |row: &Row| std::mem::discriminant(&row.kind);
+        for (path, ids) in removed {
+            for id in ids {
+                self.results.remove_match(path, *id);
+            }
+        }
+        self.found.files = self.results.file_count();
+        self.found.matches = self.results.match_count();
+        self.set_has_results(!self.results.is_empty(), cx);
+        let Some(focused) = self.list.focused.clone() else {
+            return;
+        };
+        let after = self.rows();
+        let keys: Vec<RowKey> = after.iter().map(|row| self.row_key(row)).collect();
+        if keys.contains(&focused) {
+            return;
+        }
+        let old_at = before_keys.iter().position(|key| *key == focused);
+        let next = old_at.and_then(|at| {
+            (at + 1..before.len())
+                .filter(|&later| kind(&before[later]) == kind(&before[at]))
+                .map(|later| before_keys[later].clone())
+                .find(|key| keys.contains(key))
+        });
+        let next = next.or_else(|| {
+            let same = kind(&before[old_at?]);
+            after
+                .iter()
+                .rev()
+                .find(|row| kind(row) == same)
+                .map(|row| self.row_key(row))
+        });
+        self.list.focused = next;
+        cx.notify();
+    }
+
+    /// `search.action.remove` (Delete): the row, and what is below it, leave the results.
+    pub fn dismiss(&mut self, key: &RowKey, cx: &mut Context<Self>) {
+        let removed = self.target_matches(&ReplaceTarget::Row(key.clone()));
+        self.remove_matches(&removed, cx);
+    }
+}
+
+/// Replacing in the files.
+impl Shell {
+    /// Replaces a row's matches, or all, in their files: Replace, Replace All in a file or a
+    /// folder, and Replace All, which asks first.
+    pub fn replace_search_results(
+        &mut self,
+        target: ReplaceTarget,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let smart_case = self.settings.search.smart_case;
+        let view = self.search_view.clone();
+        let (replacements, with) = view.read_with(cx, |view, cx| {
+            (
+                view.replacements(&target, smart_case, cx),
+                view.replace.read(cx).text(),
+            )
+        });
+        if replacements.is_empty() || !view.read(cx).replace_shown {
+            return;
+        }
+        let occurrences: usize = replacements.iter().map(|file| file.matches.len()).sum();
+        let file_count = replacements.len();
+        let all = target == ReplaceTarget::All;
+        self.start(window, cx, async move |shell, cx| {
+            if all {
+                let message = replace_all_confirmation(occurrences, file_count, &with);
+                if ask(cx, &message, None, &["Replace", "Cancel"]).await != 0 {
+                    return;
+                }
+            }
+            let mut undo = ReplaceUndo::default();
+            let mut done: Vec<(PathBuf, Vec<u64>)> = Vec::new();
+            let mut saves: Vec<DocId> = Vec::new();
+            for file in replacements {
+                let open = shell.update(cx, |shell, cx| shell.replace_in_open_file(&file, cx));
+                let Ok(open) = open else { return };
+                let replaced = match open {
+                    Some((doc, ids, before, after)) => {
+                        undo.files.push(Undo::Open { doc, before, after });
+                        if shell
+                            .read_with(cx, |shell, _| {
+                                shell.doc(doc).is_some_and(|doc| doc.path.is_some())
+                            })
+                            .unwrap_or(false)
+                        {
+                            saves.push(doc);
+                        }
+                        ids
+                    }
+                    None => match replace_in_closed_file(&shell, &file, cx).await {
+                        Some((ids, before, written)) => {
+                            undo.files.push(Undo::Closed {
+                                path: file.path.clone(),
+                                before,
+                                written,
+                            });
+                            ids
+                        }
+                        None => Vec::new(),
+                    },
+                };
+                done.push((file.path, replaced));
+            }
+            for doc in saves {
+                files::save_doc(&shell, doc, cx).await;
+            }
+            let _ = shell.update(cx, |shell, cx| {
+                shell.search_view.update(cx, |view, cx| {
+                    view.replace_history.add(&with, true);
+                    view.remove_matches(&done, cx);
+                    view.last_replace = Some(undo);
+                    if all {
+                        view.replace_message =
+                            Some(after_replace_all_message(occurrences, file_count, &with));
+                    }
+                    cx.notify();
+                });
+            });
+        });
+    }
+
+    /// Replaces in a file open in an editor, as one edit: the document, the matches replaced, and
+    /// the text before and after. None when the file is not open.
+    fn replace_in_open_file(
+        &mut self,
+        file: &FileReplacement,
+        cx: &mut Context<Self>,
+    ) -> Option<(DocId, Vec<u64>, String, String)> {
+        let name = file.path.to_string_lossy();
+        let doc = match self.doc_by_path(&file.path) {
+            Some(id) => self.doc(id)?,
+            None => self
+                .documents
+                .iter()
+                .find(|doc| doc.path.is_none() && doc.untitled == name)?,
+        };
+        let id = doc.id;
+        let view = doc.views().next()?.clone();
+        let result = view.update(cx, |view, cx| {
+            let buffer = view.editor.buffer().clone();
+            let before = buffer.text();
+            let crlf = before.contains("\r\n");
+            let mut ids = Vec::new();
+            let mut edits = Vec::new();
+            for (id, range, expected, with) in &file.matches {
+                let range = Range::new(
+                    range.start_line + 1,
+                    range.start_column + 1,
+                    range.end_line + 1,
+                    range.end_column + 1,
+                );
+                if same_text(&buffer.text_in_range(range), expected) {
+                    ids.push(*id);
+                    edits.push(Edit::new(range, with_line_breaks(with, crlf)));
+                }
+            }
+            if !edits.is_empty() {
+                view.editor.push_undo_stop();
+                view.editor.edit(&edits);
+                view.editor.push_undo_stop();
+                view.changed(crate::editor_view::Reveal::Nothing, cx);
+            }
+            let after = view.editor.buffer().text();
+            (ids, before, after)
+        });
+        let (ids, before, after) = result;
+        Some((id, ids, before, after))
+    }
+
+    /// Undo with the results focused: the last replacement is taken back in each of its files,
+    /// unless one of them changed since.
+    pub fn undo_search_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(undo) = self
+            .search_view
+            .update(cx, |view, _| view.last_replace.take())
+        else {
+            return;
+        };
+        self.start(window, cx, async move |shell, cx| {
+            // Every file has to be as the replacement left it.
+            for file in &undo.files {
+                let changed = match file {
+                    Undo::Open { doc, after, .. } => shell
+                        .read_with(cx, |shell, cx| {
+                            shell
+                                .doc(*doc)
+                                .and_then(|doc| doc.views().next().cloned())
+                                .is_none_or(|view| view.read(cx).editor.buffer().text() != *after)
+                        })
+                        .unwrap_or(true),
+                    Undo::Closed { path, written, .. } => {
+                        let stat = shell.read_with(cx, |shell, _| shell.backend.stat(path));
+                        match stat {
+                            Ok(stat) => cx
+                                .background_spawn(stat)
+                                .await
+                                .is_ok_and(|stat| stat.modified == written.modified)
+                                .not(),
+                            Err(_) => true,
+                        }
+                    }
+                };
+                if changed {
+                    let name = match file {
+                        Undo::Open { doc, .. } => shell
+                            .read_with(cx, |shell, _| shell.doc(*doc).map(|doc| doc.name()))
+                            .ok()
+                            .flatten()
+                            .unwrap_or_default(),
+                        Undo::Closed { path, .. } => path
+                            .file_name()
+                            .map(|name| name.to_string_lossy().into_owned())
+                            .unwrap_or_default(),
+                    };
+                    let message = format!(
+                        "Could not undo 'Replace' across all files. Changes were made to {name}"
+                    );
+                    ask(cx, &message, None, &["OK"]).await;
+                    return;
+                }
+            }
+            for file in undo.files {
+                match file {
+                    Undo::Open { doc, before, .. } => {
+                        let _ = shell.update(cx, |shell, cx| {
+                            let Some(view) =
+                                shell.doc(doc).and_then(|doc| doc.views().next().cloned())
+                            else {
+                                return;
+                            };
+                            view.update(cx, |view, cx| {
+                                let whole = {
+                                    let buffer = view.editor.buffer();
+                                    let last = buffer.line_count();
+                                    Range::new(1, 1, last, buffer.line_len(last) + 1)
+                                };
+                                view.editor.push_undo_stop();
+                                view.editor.edit(&[Edit::new(whole, before)]);
+                                view.editor.push_undo_stop();
+                                view.changed(crate::editor_view::Reveal::Nothing, cx);
+                            });
+                        });
+                    }
+                    Undo::Closed {
+                        path,
+                        before,
+                        written,
+                    } => {
+                        let write = shell.read_with(cx, |shell, _| {
+                            let options = WriteOptions {
+                                expected: Expected::Same(written),
+                                unlock: false,
+                            };
+                            shell.backend.write(&path, before, options)
+                        });
+                        if let Ok(write) = write {
+                            let _ = cx.background_spawn(write).await;
+                        }
+                    }
+                }
+            }
+        });
+    }
+}
+
+/// Replaces in a file no editor has open: read, changed and written in its own encoding. The
+/// matches replaced, the bytes before and the file as written.
+async fn replace_in_closed_file(
+    shell: &gpui::WeakEntity<Shell>,
+    file: &FileReplacement,
+    cx: &mut gpui::AsyncWindowContext,
+) -> Option<(Vec<u64>, Vec<u8>, FileStat)> {
+    let backend = shell.read_with(cx, |shell, _| shell.backend.clone()).ok()?;
+    let file = file.clone();
+    cx.background_spawn(async move {
+        let content = backend.read(&file.path).await.ok()?;
+        let before = content.bytes.clone();
+        let decoded = encoding::decode(content.bytes)?;
+        let text = decoded.text;
+        let crlf = text.contains("\r\n");
+        let mut ids = Vec::new();
+        let mut edits = Vec::new();
+        for (id, range, expected, with) in &file.matches {
+            if same_text(&text_at(&text, range), expected) {
+                ids.push(*id);
+                edits.push((*range, with_line_breaks(with, crlf)));
+            }
+        }
+        if edits.is_empty() {
+            return Some((ids, before, content.stat));
+        }
+        let changed = replaced_text(&text, &edits);
+        let bytes = decoded.encoding.encode([changed.as_str()]).ok()?;
+        let options = WriteOptions {
+            expected: Expected::Same(content.stat),
+            unlock: false,
+        };
+        let written = backend.write(&file.path, bytes, options).await.ok()?;
+        Some((ids, before, written))
+    })
+    .await
+}
+
+/// Dismissing results, and the commands that replace.
+impl Shell {
+    /// `search.action.remove` (Delete on a result).
+    pub fn dismiss_search_result(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| {
+            if let Some(key) = view.list.focused.clone() {
+                view.dismiss(&key, cx);
+            }
+        });
+    }
+
+    /// `search.action.replace`, `replaceAllInFile` and `replaceAllInFolder` (Ctrl+Shift+1 on a
+    /// result).
+    pub fn replace_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(key) = self.search_view.read(cx).list.focused.clone() else {
+            return;
+        };
+        self.replace_search_results(ReplaceTarget::Row(key), window, cx);
+    }
+
+    /// `search.action.replaceAll` (Ctrl+Alt+Enter, and the button by the replace input).
+    pub fn replace_all_search_results(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.replace_search_results(ReplaceTarget::All, window, cx);
+    }
+
+    /// The replace input, for the tests.
+    #[cfg(test)]
+    pub fn set_search_replace(&mut self, text: &str, cx: &mut Context<Self>) {
+        self.search_view.update(cx, |view, cx| {
+            view.toggle_replace(Some(true), cx);
+            view.set_input(super::SearchInput::Replace, text, cx);
+        });
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::fs;
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index 8381313..dc555d1 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -263,6 +263,7 @@ impl SearchResults {
         self.by_path.get(path).map(|&at| &self.files[at])
     }
 
+    #[cfg(test)]
     pub fn file_mut(&mut self, path: &Path) -> Option<&mut FileMatches> {
         self.by_path.get(path).map(|&at| &mut self.files[at])
     }
@@ -352,6 +353,7 @@ impl SearchResults {
     }
 
     /// Takes out every file in or below `folder`.
+    #[cfg(test)]
     pub fn remove_folder(&mut self, folder: &Path) {
         let paths: Vec<PathBuf> = self
             .files
@@ -654,6 +656,24 @@ pub fn replaced_text(text: &str, replacements: &[(TextRange, String)]) -> String
     out
 }
 
+/// The text of a range of `text`, with its line breaks.
+pub fn text_at(text: &str, range: &TextRange) -> String {
+    let mut starts = vec![0];
+    for (at, _) in text.match_indices('\n') {
+        starts.push(at + 1);
+    }
+    let offset = |line: usize, column: usize| -> usize {
+        let Some(&start) = starts.get(line) else {
+            return text.len();
+        };
+        let end = starts.get(line + 1).map_or(text.len(), |next| next - 1);
+        start + column_bytes(text[start..end].trim_end_matches('\r'), column)
+    };
+    let start = offset(range.start_line, range.start_column);
+    let end = offset(range.end_line, range.end_column).max(start);
+    text[start..end].to_owned()
+}
+
 /// The byte length of the first `column` characters of a line, or all of it.
 fn column_bytes(line: &str, column: usize) -> usize {
     line.char_indices()
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index d9a3e40..4b3dcba 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -47,9 +47,10 @@ impl Shell {
             SearchViewEvent::QueryChanged => self.search_on_type(cx),
             SearchViewEvent::Submit => self.run_search(cx),
             SearchViewEvent::ReplaceChanged => cx.notify(),
-            SearchViewEvent::ReplaceAll => {}
+            SearchViewEvent::ReplaceAll => self.replace_all_search_results(window, cx),
             SearchViewEvent::Link(link) => self.follow_search_link(link, window, cx),
             SearchViewEvent::Open(open) => self.open_search_match(open, window, cx),
+            SearchViewEvent::UndoReplace => self.undo_search_replace(window, cx),
             SearchViewEvent::Run(id) => {
                 self.run(id, window, cx);
             }
@@ -126,6 +127,7 @@ impl Shell {
             view.running = None;
             view.results = SearchResults::new(folder);
             view.list.reset();
+            view.replace_message = None;
             view.found = Found::default();
             view.done = false;
             view.query_error = None;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`.
Expect: PASS: 81 `search_view` tests, 621 `ui` tests.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): search results are replaced in their files, dismissed, and the replacement undone
```

---

### Task 12: A Search editor shows a search's results as text and opens a match

Commits on `wip/p24-plan`: `55bcf64` (test(ui): a Search editor shows a search's results as text and opens a match) and `72803f4` (feat(ui): a Search editor shows a search's results as text and opens a match).

**Files:**
- Create: `crates/ui/src/search_editor.rs`, `crates/ui/src/search_editor/tests.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editor_view.rs`, `crates/ui/src/editors/area.rs`, `crates/ui/src/files.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/results.rs`, `crates/ui/src/search_view/run.rs`
- Test: `crates/ui/src/search_editor/tests.rs`

**Interfaces:**
- Consumes: Task 9's `run_search` (made `run_search_in`, for any `SearchView`); Task 6's `SearchResults`; `files::new_document`, `EditorView::place_at`, `go_to_file::open_file_selecting`.
- Produces: in `crates/ui/src/editor_view.rs`: `EditorView::set_search_matches()`, `EditorView::search_matches_shown()`; in `crates/ui/src/files.rs`: `Loaded::new()`, `Document::mark_saved()`; in `crates/ui/src/search_editor.rs`: `struct SearchEditor`, `struct Serialized`, `editor_name()`, `file_label()`, `serialize_results()`, `struct ResultLocation`, `location_at()`, `Shell::active_search_editor()`, `Shell::search_editor_done()`, `Shell::new_search_editor()`, `Shell::open_search_in_editor()`, `Shell::rerun_search_editor_search()`, `Shell::focus_query_editor_widget()`, `Shell::toggle_search_editor_case_sensitive()`, `Shell::toggle_search_editor_whole_word()`, `Shell::toggle_search_editor_regex()`, `Shell::search_result_double_clicked()`, `Shell::go_to_search_result()`; in `crates/ui/src/search_view.rs`: `mod run`, `SearchView::for_editor()`, `SearchView::flip()`, `SearchView::mark_run()`, `Shell::search_seed()`; in `crates/ui/src/search_view/results.rs`: `ResultMatch::full_preview_lines()`, `ResultMatch::range_in_preview()`; in `crates/ui/src/search_view/run.rs`: `Shell::search_on_type_in()`, `Shell::run_search_in()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 3843884..d25165e 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -33,6 +33,7 @@ mod quick_access;
 mod quick_pick;
 mod sashes;
 mod scroll_test;
+mod search_editor;
 mod search_view;
 mod shell;
 mod status_bar;
diff --git a/crates/ui/src/search_editor.rs b/crates/ui/src/search_editor.rs
new file mode 100644
index 0000000..96939f5
--- /dev/null
+++ b/crates/ui/src/search_editor.rs
@@ -0,0 +1,9 @@
+//! The Search editor: a search in a tab, its inputs above an editor that holds what it found as
+//! text. VS Code 1.150.0's `src/vs/workbench/contrib/searchEditor/browser/` (`searchEditor.ts`,
+//! `searchEditorSerialization.ts`, `searchEditorActions.ts`) and the `search-result` extension's
+//! go to a match (`extensions/search-result/src/extension.ts`). MIT, Copyright (c) Microsoft
+//! Corporation.
+
+
+#[cfg(test)]
+mod tests;
diff --git a/crates/ui/src/search_editor/tests.rs b/crates/ui/src/search_editor/tests.rs
new file mode 100644
index 0000000..e845bed
--- /dev/null
+++ b/crates/ui/src/search_editor/tests.rs
@@ -0,0 +1,363 @@
+use std::fs;
+use std::path::Path;
+
+use gpui::{
+    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
+    VisualTestContext, point, px,
+};
+use search::{FileResult, RangeLocation, TextRange, TextSearchMatch};
+
+use super::*;
+use crate::editor_view::EditorView;
+use crate::search_view::run::tests::{found, setup, start, view};
+
+/// A line of a file with matches: its index, its text, and the matches' columns from 0.
+type MatchLine<'a> = (usize, &'a str, &'a [(usize, usize)]);
+
+/// A file's result: each match a line with its ranges.
+fn file(path: &str, lines: &[MatchLine]) -> FileResult {
+    FileResult {
+        path: PathBuf::from(path),
+        matches: lines
+            .iter()
+            .map(|&(line, text, ranges)| TextSearchMatch {
+                preview_text: text.to_owned(),
+                ranges: ranges
+                    .iter()
+                    .map(|&(start, end)| RangeLocation {
+                        source: TextRange::new(line, start, line, end),
+                        preview: TextRange::new(0, start, 0, end),
+                    })
+                    .collect(),
+            })
+            .collect(),
+        context: Vec::new(),
+    }
+}
+
+#[test]
+fn the_results_are_written_as_vs_code_writes_them() {
+    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
+    results.add(file(
+        "/w/src/b.rs",
+        &[
+            (0, "fn hello() {}", &[(3, 8)]),
+            (11, "hello hello", &[(0, 5), (6, 11)]),
+        ],
+    ));
+    results.add(file("/w/a.txt", &[(0, "hello world", &[(0, 5)])]));
+    let serialized = serialize_results(
+        &results,
+        SearchSortOrder::Default,
+        false,
+        Some(Path::new("/w")),
+    );
+    let name = if cfg!(windows) {
+        "src\\b.rs"
+    } else {
+        "src/b.rs"
+    };
+    assert_eq!(
+        serialized.text,
+        format!(
+            "4 results - 2 files\n\na.txt:\n  1: hello world\n\n{name}:\n   1: fn hello() {{}}\n  12: hello hello\n"
+        )
+    );
+    assert_eq!(
+        serialized.match_ranges,
+        [
+            Range::new(4, 6, 4, 11),
+            Range::new(7, 10, 7, 15),
+            Range::new(8, 7, 8, 12),
+            Range::new(8, 13, 8, 18),
+        ]
+    );
+}
+
+#[test]
+fn no_results_and_a_cut_search_say_so() {
+    let results = SearchResults::new(None);
+    let empty = serialize_results(&results, SearchSortOrder::Default, false, None);
+    assert_eq!(empty.text, "No Results\n");
+    let mut one = SearchResults::new(None);
+    one.add(file("/x/a.txt", &[(2, "hello", &[(0, 5)])]));
+    let cut = serialize_results(&one, SearchSortOrder::Default, true, None);
+    let label = file_label(Path::new("/x/a.txt"), None);
+    assert_eq!(
+        cut.text,
+        format!(
+            "1 result - 1 file\n{}\n\n{label}:\n  3: hello\n",
+            crate::search_view::message::MAX_RESULTS_WARNING
+        )
+    );
+}
+
+#[test]
+fn a_tab_is_named_after_its_query() {
+    assert_eq!(editor_name(""), "Search");
+    assert_eq!(editor_name("  hello "), "Search: hello");
+    assert_eq!(editor_name("hello world"), "Search: hello world");
+    assert_eq!(editor_name("hello world!"), "Search: hello wor...");
+}
+
+#[test]
+fn a_line_of_the_results_goes_to_its_file() {
+    let lines = [
+        "2 results - 1 file",
+        "",
+        "src/b.rs:",
+        "   1: fn hello() {}",
+        "  12: \u{27ea} 20 characters skipped \u{27eb}hello",
+        "",
+    ];
+    let at = |row, column| location_at(&lines, row, column);
+    let location = |line, column| {
+        Some(ResultLocation {
+            label: "src/b.rs".to_owned(),
+            line,
+            column,
+        })
+    };
+    // On the text: the same character in the file.
+    assert_eq!(at(3, 9), location(0, 3));
+    // On the line number: the line's start.
+    assert_eq!(at(3, 2), location(0, 0));
+    // Past an elision: what it skipped counts.
+    let elided = "  12: \u{27ea} 20 characters skipped \u{27eb}"
+        .chars()
+        .count();
+    assert_eq!(at(4, elided + 2), location(11, 22));
+    // A file's name, the counts and the lines between files go nowhere.
+    assert_eq!(at(2, 0), None);
+    assert_eq!(at(0, 0), None);
+    assert_eq!(at(5, 0), None);
+}
+
+/// The Search editor that is active, its inputs and its text.
+fn active(
+    shell: &Entity<Shell>,
+    cx: &mut VisualTestContext,
+) -> (Entity<SearchView>, Entity<EditorView>) {
+    cx.update(|_, cx| {
+        let shell = shell.read(cx);
+        let doc = shell.active_doc().unwrap();
+        (doc.search.as_ref().unwrap().view.clone(), doc.view.clone())
+    })
+}
+
+fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
+    cx.update(|_, cx| view.read(cx).editor.buffer().text())
+}
+
+fn tab_name(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool) {
+    cx.update(|_, cx| {
+        let doc = shell.read(cx).active_doc().unwrap();
+        (doc.name(), doc.is_dirty(cx))
+    })
+}
+
+fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+    cx.run_until_parked();
+}
+
+/// Just right of a character's left edge in the editor's text: line and column from 1.
+fn text_point(
+    view: &Entity<EditorView>,
+    line: usize,
+    column: usize,
+    cx: &mut VisualTestContext,
+) -> Point<Pixels> {
+    cx.update(|_, cx| {
+        let view = view.read(cx);
+        let area = view.text_area.unwrap();
+        let font = view.font.as_ref().unwrap();
+        point(
+            area.left() + px((column - 1) as f32 * font.char_width + font.char_width / 4.0),
+            area.top() + px((line - 1) as f32 * font.line_height + font.line_height / 2.0),
+        )
+    })
+}
+
+fn double_click(at: Point<Pixels>, cx: &mut VisualTestContext) {
+    for clicks in [1, 2] {
+        cx.simulate_mouse_move(at, None, Modifiers::none());
+        cx.simulate_event(MouseDownEvent {
+            button: MouseButton::Left,
+            position: at,
+            modifiers: Modifiers::none(),
+            click_count: clicks,
+            first_mouse: false,
+        });
+        cx.simulate_event(MouseUpEvent {
+            button: MouseButton::Left,
+            position: at,
+            modifiers: Modifiers::none(),
+            click_count: clicks,
+        });
+    }
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn alt_enter_opens_the_search_views_results_in_an_editor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    cx.simulate_input("hello");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    assert_eq!(found(&shell, cx), (3, 4));
+    cx.simulate_keystrokes("alt-enter");
+    cx.run_until_parked();
+    let (inputs, editor) = active(&shell, cx);
+    let name = if cfg!(windows) {
+        "src\\b.rs"
+    } else {
+        "src/b.rs"
+    };
+    assert_eq!(
+        text(&editor, cx),
+        format!(
+            "4 results - 3 files\n\na.txt:\n  1: hello world\n  2: hello again\n\nnotes.md:\n  1: Hello\n\n{name}:\n  1: fn hello() {{}}\n"
+        )
+    );
+    // The query and toggles came along; an untitled Search editor is not unsaved.
+    let query = cx.update(|_, cx| inputs.read(cx).query.read(cx).text());
+    assert_eq!(query, "hello");
+    assert_eq!(tab_name(&shell, cx), ("Search: hello".to_owned(), false));
+    assert!(cx.debug_bounds("search-editor-widget").is_some());
+}
+
+#[gpui::test]
+fn a_new_search_editor_searches_what_is_typed_in_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    assert_eq!(tab_name(&shell, cx), ("Search".to_owned(), false));
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let (inputs, editor) = active(&shell, cx);
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\na.txt:\n  2: hello again\n"
+    );
+    assert_eq!(tab_name(&shell, cx).0, "Search: again");
+    // Alt+C goes to the Search editor's toggle, not the Search view's.
+    cx.simulate_keystrokes("alt-c");
+    cx.run_until_parked();
+    assert!(cx.update(|_, cx| inputs.read(cx).match_case));
+    assert!(!view(&shell, cx, |view, _| view.match_case));
+}
+
+#[gpui::test]
+fn the_text_selected_in_the_editor_is_searched_in_a_new_search_editor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    let path = setup.project.path().join("notes.md");
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            let selection = buffer::Selection::new(Position::new(1, 1), Position::new(1, 6));
+            shell.open_file_selecting(path, Some(selection), true, false, true, window, cx);
+        })
+    });
+    cx.run_until_parked();
+    run(&shell, "search.action.openNewEditor", cx);
+    let (inputs, editor) = active(&shell, cx);
+    let query = cx.update(|_, cx| inputs.read(cx).query.read(cx).text());
+    assert_eq!(query, "Hello");
+    assert!(text(&editor, cx).starts_with("4 results - 3 files"));
+}
+
+#[gpui::test]
+fn a_double_click_on_a_result_opens_its_file_there(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let (_, editor) = active(&shell, cx);
+    // `  2: hello again`: "again" from column 12.
+    let at = text_point(&editor, 4, 13, cx);
+    double_click(at, cx);
+    let opened = cx.update(|_, cx| {
+        let shell = shell.read(cx);
+        let doc = shell.active_doc().unwrap();
+        (doc.path.clone(), doc.view.read(cx).editor.primary())
+    });
+    assert_eq!(opened.0, Some(setup.project.path().join("a.txt")));
+    assert_eq!(opened.1.range().start, Position::new(2, 8));
+}
+
+#[gpui::test]
+fn f12_opens_the_result_under_the_cursor(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("fn");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let (_, editor) = active(&shell, cx);
+    // Escape in the text goes back to the query; the cursor goes on the match's line.
+    cx.update(|window, cx| {
+        editor.update(cx, |view, cx| {
+            let at = Position::new(4, 3);
+            view.editor
+                .set_selections(&[buffer::Selection::new(at, at)]);
+            window.focus(&view.focus, cx);
+        })
+    });
+    cx.simulate_keystrokes("f12");
+    cx.run_until_parked();
+    let opened = cx.update(|_, cx| {
+        let shell = shell.read(cx);
+        let doc = shell.active_doc().unwrap();
+        (doc.path.clone(), doc.view.read(cx).editor.primary())
+    });
+    assert_eq!(
+        opened.0,
+        Some(setup.project.path().join("src").join("b.rs"))
+    );
+    assert_eq!(opened.1.range().start, Position::new(1, 1));
+}
+
+#[gpui::test]
+fn ctrl_shift_r_searches_again_and_escape_goes_to_the_query(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    fs::write(setup.project.path().join("notes.md"), "again\n").unwrap();
+    let (inputs, editor) = active(&shell, cx);
+    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
+    cx.simulate_keystrokes("ctrl-shift-r");
+    cx.run_until_parked();
+    assert!(text(&editor, cx).starts_with("2 results - 2 files"));
+    cx.simulate_keystrokes("escape");
+    cx.run_until_parked();
+    let focused = cx.update(|window, cx| inputs.read(cx).query.read(cx).is_focused(window));
+    assert!(focused);
+}
+
+#[gpui::test]
+fn the_matches_are_marked_until_the_text_is_edited(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let (_, editor) = active(&shell, cx);
+    let marked =
+        |cx: &mut VisualTestContext| cx.update(|_, cx| editor.read(cx).search_matches_shown());
+    assert_eq!(marked(cx), [Range::new(4, 12, 4, 17)]);
+    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
+    cx.simulate_input("x");
+    cx.run_until_parked();
+    assert!(marked(cx).is_empty());
+    // An edit makes it unsaved.
+    assert!(tab_name(&shell, cx).1);
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_editor`.
Expect: does not compile: 37 errors, such as "cannot find function `serialize_results`", "cannot find function `location_at`", "cannot find function `editor_name`", "module `run` is private" and "no method named `search_matches_shown`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 8ad2fab..541b80a 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -300,5 +300,12 @@
     { "key": "ctrl+shift+enter", "command": "search.action.replaceAllInFile", "when": "searchViewletVisible && replaceActive && fileMatchFocus && isEditableItem" },
     { "key": "ctrl+shift+1", "command": "search.action.replaceAllInFolder", "when": "searchViewletVisible && replaceActive && folderMatchFocus && isEditableItem" },
     { "key": "ctrl+shift+enter", "command": "search.action.replaceAllInFolder", "when": "searchViewletVisible && replaceActive && folderMatchFocus && isEditableItem" },
-    { "key": "ctrl+alt+enter", "command": "search.action.replaceAll", "when": "searchViewletVisible && replaceActive && !findWidgetVisible" }
+    { "key": "ctrl+alt+enter", "command": "search.action.replaceAll", "when": "searchViewletVisible && replaceActive && !findWidgetVisible" },
+    { "key": "alt+enter", "command": "search.action.openInEditor", "when": "hasSearchResult && searchViewletFocus" },
+    { "key": "ctrl+shift+r", "command": "rerunSearchEditorSearch", "when": "inSearchEditor" },
+    { "key": "escape", "command": "search.action.focusQueryEditorWidget", "when": "inSearchEditor && editorTextFocus && !findWidgetVisible" },
+    { "key": "alt+c", "command": "toggleSearchEditorCaseSensitive", "when": "inSearchEditor && searchInputBoxFocus" },
+    { "key": "alt+w", "command": "toggleSearchEditorWholeWord", "when": "inSearchEditor && searchInputBoxFocus" },
+    { "key": "alt+r", "command": "toggleSearchEditorRegex", "when": "inSearchEditor && searchInputBoxFocus" },
+    { "key": "f12", "command": "editor.action.revealDefinition", "when": "inSearchEditor && editorTextFocus" }
 ]
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index ff8e589..a80cd42 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -303,6 +303,15 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         "editor.findMatchHighlightBackground",
         [Hex(0xea5c0055), Hex(0xea5c0055), Unset, Unset],
     ),
+    (
+        "searchEditor.findMatchBackground",
+        [
+            Transparent("editor.findMatchHighlightBackground", 0.66),
+            Transparent("editor.findMatchHighlightBackground", 0.66),
+            Ref("editor.findMatchHighlightBackground"),
+            Ref("editor.findMatchHighlightBackground"),
+        ],
+    ),
     (
         "editor.findMatchBorder",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index f16ba6f..85733ee 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -474,6 +474,8 @@ pub struct Colors {
     pub find_match: u32,
     pub find_match_border: u32,
     pub find_match_highlight: u32,
+    /// `searchEditor.findMatchBackground`: the matches in a Search editor.
+    pub search_editor_find_match: u32,
     /// What find searches in, with "Find in Selection".
     pub find_range: u32,
     /// The line of the current match, while the find widget moves to it.
@@ -644,6 +646,7 @@ impl Colors {
             find_match: EDITOR_SEARCH_MATCH_ACTIVE,
             find_match_border: 0,
             find_match_highlight: EDITOR_SEARCH_MATCH,
+            search_editor_find_match: EDITOR_SEARCH_MATCH,
             find_range: EDITOR_SELECTION_INACTIVE,
             range_highlight: EDITOR_CURRENT_LINE,
             scrollbar_slider: SCROLLBAR_THUMB,
@@ -820,6 +823,7 @@ impl Colors {
             find_match: color("editor.findMatchBackground"),
             find_match_border: color("editor.findMatchBorder"),
             find_match_highlight: color("editor.findMatchHighlightBackground"),
+            search_editor_find_match: color("searchEditor.findMatchBackground"),
             find_range: color("editor.findRangeHighlightBackground"),
             range_highlight: color("editor.rangeHighlightBackground"),
             scrollbar_slider: color("scrollbarSlider.background"),
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 5feeecf..7630c46 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -47,6 +47,8 @@ pub enum Shown {
     SeveralGroups,
     /// `panelVisible`.
     PanelVisible,
+    /// `inSearchEditor`: the active editor is a Search editor.
+    SearchEditor,
 }
 
 /// A command of the palette.
@@ -784,6 +786,48 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Focus List",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "search.action.openNewEditor",
+        category: Some("Search Editor"),
+        title: "New Search Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "search.action.openInEditor",
+        category: Some("Search Editor"),
+        title: "Open Results in Editor",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "rerunSearchEditorSearch",
+        category: Some("Search Editor"),
+        title: "Search Again",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "search.action.focusQueryEditorWidget",
+        category: Some("Search Editor"),
+        title: "Focus Search Editor Input",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "toggleSearchEditorCaseSensitive",
+        category: Some("Search Editor"),
+        title: "Toggle Match Case",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "toggleSearchEditorWholeWord",
+        category: Some("Search Editor"),
+        title: "Toggle Match Whole Word",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "toggleSearchEditorRegex",
+        category: Some("Search Editor"),
+        title: "Toggle Use Regular Expression",
+        shown: Shown::SearchEditor,
+    },
     PaletteCommand {
         id: "workbench.action.focusSideBar",
         category: Some("View"),
@@ -1071,6 +1115,7 @@ impl Shell {
                 .active_view()
                 .is_some_and(|view| view.read(cx).editor.options().folding),
             Shown::Workspace => self.workspace.is_some(),
+            Shown::SearchEditor => self.active_search_editor().is_some(),
             Shown::PreviewEditors => self.settings.editors.enable_preview,
             Shown::NotLastInGroup => group
                 .model
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 1b4cd98..2a12c2a 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -772,6 +772,38 @@ const COMMANDS: &[(&str, Command)] = &[
         "search.action.replaceAll",
         Command::Window(Shell::replace_all_search_results),
     ),
+    (
+        "search.action.openNewEditor",
+        Command::Window(Shell::new_search_editor),
+    ),
+    (
+        "search.action.openInEditor",
+        Command::Window(Shell::open_search_in_editor),
+    ),
+    (
+        "rerunSearchEditorSearch",
+        Command::Window(Shell::rerun_search_editor_search),
+    ),
+    (
+        "search.action.focusQueryEditorWidget",
+        Command::Window(Shell::focus_query_editor_widget),
+    ),
+    (
+        "toggleSearchEditorCaseSensitive",
+        Command::Window(Shell::toggle_search_editor_case_sensitive),
+    ),
+    (
+        "toggleSearchEditorWholeWord",
+        Command::Window(Shell::toggle_search_editor_whole_word),
+    ),
+    (
+        "toggleSearchEditorRegex",
+        Command::Window(Shell::toggle_search_editor_regex),
+    ),
+    (
+        "editor.action.revealDefinition",
+        Command::Window(Shell::go_to_search_result),
+    ),
     (
         "workbench.action.togglePanel",
         Command::Window(Shell::toggle_panel),
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 7037a0a..af079d2 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -118,6 +118,9 @@ pub struct EditorView {
     /// the text is drawn next.
     pub(crate) preview_line: Option<usize>,
     pub(crate) center_line: Option<usize>,
+    /// A Search editor's matches, and the version of the text they are in: an edit leaves them.
+    search_matches: Vec<buffer::Range>,
+    search_matches_version: u64,
     /// Where to scroll after the lines wrapped again, to keep the line at the top.
     pub(crate) keep_top: Option<f64>,
     pub(crate) focus: FocusHandle,
@@ -191,6 +194,22 @@ impl EditorView {
     }
 
     /// A view of an editor made elsewhere, such as the twin of another view.
+    /// `setMatchRanges`: a Search editor's matches, marked in the text as it is now.
+    pub fn set_search_matches(&mut self, ranges: Vec<buffer::Range>) {
+        self.search_matches = ranges;
+        self.search_matches_version = self.editor.alternative_version();
+    }
+
+    /// The Search editor's matches that are marked.
+    #[cfg(test)]
+    pub fn search_matches_shown(&self) -> Vec<buffer::Range> {
+        if self.editor.alternative_version() == self.search_matches_version {
+            self.search_matches.clone()
+        } else {
+            Vec::new()
+        }
+    }
+
     pub fn from_editor(editor: Editor, cx: &mut Context<Self>) -> Self {
         Self {
             editor,
@@ -204,6 +223,8 @@ impl EditorView {
             composing: None,
             reveal: None,
             preview_line: None,
+            search_matches: Vec::new(),
+            search_matches_version: 0,
             center_line: None,
             keep_top: None,
             focus: cx.focus_handle(),
@@ -366,6 +387,14 @@ impl EditorView {
             .filter(in_view)
             .map(|range| (to_rows(range), colors.find_match_highlight, 0))
             .collect();
+        if self.editor.alternative_version() == self.search_matches_version {
+            find_ranges.extend(
+                self.search_matches
+                    .iter()
+                    .filter(in_view)
+                    .map(|range| (to_rows(range), colors.search_editor_find_match, 0)),
+            );
+        }
         find_ranges.extend(
             highlights
                 .current
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
index 42b87da..3c29db0 100644
--- a/crates/ui/src/editors/area.rs
+++ b/crates/ui/src/editors/area.rs
@@ -4,7 +4,7 @@
 
 use gpui::{
     AnyElement, Context, CursorStyle, DragMoveEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
-    Window, div, prelude::*, px, rgba,
+    MouseUpEvent, Window, div, prelude::*, px, rgba,
 };
 
 use super::dnd::DraggedTab;
@@ -234,10 +234,39 @@ impl Shell {
                 .map(|drop| drop.index),
         };
         let tab_bar = tab_bar::tab_bar(bar, colors, window, cx);
-        let view = active
-            .and_then(|id| self.doc(id))
-            .and_then(|doc| doc.view_in(group))
-            .cloned();
+        let doc = active.and_then(|id| self.doc(id));
+        let view = doc.and_then(|doc| doc.view_in(group)).cloned();
+        // A Search editor's inputs, in the group of its first view.
+        let inputs = doc
+            .filter(|doc| doc.group == group)
+            .and_then(|doc| doc.search.as_ref())
+            .map(|search| search.view.clone());
+        let view = view.map(|view| match &inputs {
+            None => view.into_any_element(),
+            Some(inputs) => div()
+                .key_context("inSearchEditor")
+                .size_full()
+                .flex()
+                .flex_col()
+                .child(inputs.clone())
+                .child(
+                    div()
+                        .relative()
+                        .flex_1()
+                        .min_h(px(0.0))
+                        // `doubleClickBehaviour` `goToLocation`.
+                        .on_mouse_up(
+                            MouseButton::Left,
+                            cx.listener(|shell, event: &MouseUpEvent, window, cx| {
+                                if event.click_count == 2 {
+                                    shell.search_result_double_clicked(event.position, window, cx);
+                                }
+                            }),
+                        )
+                        .child(view),
+                )
+                .into_any_element(),
+        });
         let overlay = self
             .editors
             .editor_drop
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index e631567..127a33c 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -66,6 +66,8 @@ pub struct Document {
     seen_version: u64,
     auto_save: Option<Task<()>>,
     backup: Option<Task<()>>,
+    /// A Search editor's inputs, above the text.
+    pub search: Option<crate::search_editor::SearchEditor>,
     /// The group `view` is in.
     pub group: GroupId,
     /// Its views in other groups: the same text, with cursors of their own.
@@ -97,7 +99,7 @@ pub(crate) struct Loaded {
 
 impl Loaded {
     /// Text that is in no file. `eol` is for text without line breaks.
-    fn new(text: &str, eol: Eol) -> Self {
+    pub(crate) fn new(text: &str, eol: Eol) -> Self {
         Self {
             buffer: TextBuffer::exact(text, eol),
             encoding: Encoding::UTF8,
@@ -132,6 +134,11 @@ impl Document {
         self.encoding
     }
 
+    /// The text as it is now counts as saved.
+    pub(crate) fn mark_saved(&mut self, cx: &App) {
+        self.saved_version = self.view.read(cx).editor.alternative_version();
+    }
+
     pub fn is_dirty(&self, cx: &App) -> bool {
         self.on_disk == Expected::Anything
             || self.view.read(cx).editor.alternative_version() != self.saved_version
@@ -165,6 +172,11 @@ impl Document {
     }
 
     pub fn name(&self) -> String {
+        if let Some(search) = &self.search
+            && self.path.is_none()
+        {
+            return crate::search_editor::editor_name(&search.query);
+        }
         match &self.path {
             Some(path) => name(path),
             None => self
@@ -516,6 +528,7 @@ impl Shell {
             seen_version: version,
             auto_save: None,
             backup: None,
+            search: None,
             group: self.editors.active_group,
             twins: Vec::new(),
             subscriptions,
diff --git a/crates/ui/src/search_editor.rs b/crates/ui/src/search_editor.rs
index 96939f5..5ecc108 100644
--- a/crates/ui/src/search_editor.rs
+++ b/crates/ui/src/search_editor.rs
@@ -4,6 +4,563 @@
 //! go to a match (`extensions/search-result/src/extension.ts`). MIT, Copyright (c) Microsoft
 //! Corporation.
 
+use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
+
+use buffer::{Edit, Position, Range, Selection};
+use gpui::{AppContext, Context, Entity, Subscription, Window};
+use settings::SearchSortOrder;
+
+use crate::editor_view::Reveal;
+use crate::editors::part::DocId;
+use crate::files::Loaded;
+use crate::search_view::results::SearchResults;
+use crate::search_view::{SearchInput, SearchToggle, SearchView, SearchViewEvent};
+use crate::shell::Shell;
+
+/// `lineDelimiter`: `\n` on every system, as `\r\n` puts a line between the results.
+const LINE_DELIMITER: &str = "\n";
+/// `getName`'s longest query in a tab.
+const MAX_NAME_QUERY: usize = 12;
+/// `⟪ 5 characters skipped ⟫`, where a long line's preview skips text.
+const ELISION_START: &str = "\u{27ea} ";
+const ELISION_END: &str = " characters skipped \u{27eb}";
+
+/// A document that is a Search editor: the inputs above its text.
+pub struct SearchEditor {
+    pub view: Entity<SearchView>,
+    /// The query of the last search, which names the tab.
+    pub query: String,
+    _events: Subscription,
+}
+
+/// `serializeSearchResultForEditor`: the text of a search's results, and where its matches
+/// are in it.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Serialized {
+    pub text: String,
+    pub match_ranges: Vec<Range>,
+}
+
+/// `getName`: `Search: ` and the query, cut to 12 characters, or `Search` before a search.
+pub fn editor_name(query: &str) -> String {
+    let query = query.trim();
+    if query.is_empty() {
+        return "Search".to_owned();
+    }
+    let count = query.chars().count();
+    let cut = if count < MAX_NAME_QUERY {
+        query.to_owned()
+    } else {
+        let kept: String = query.chars().take(MAX_NAME_QUERY - 3).collect();
+        format!("{kept}...")
+    };
+    format!("Search: {cut}")
+}
+
+/// `labelService.getUriLabel(uri, { relative: true })`: below the folder, with the separators
+/// of this system; else the whole path.
+pub fn file_label(path: &Path, folder: Option<&Path>) -> String {
+    let relative = folder
+        .and_then(|folder| path.strip_prefix(folder).ok())
+        .filter(|relative| !relative.as_os_str().is_empty());
+    let shown = relative.unwrap_or(path);
+    let text = shown.to_string_lossy();
+    if cfg!(windows) {
+        text.replace('/', MAIN_SEPARATOR_STR)
+    } else {
+        text.into_owned()
+    }
+}
+
+/// `serializeSearchResultForEditor`: how many results in how many files, the warning when the
+/// limit cut the search, then each file's matches under its name, a line between files.
+pub fn serialize_results(
+    results: &SearchResults,
+    order: SearchSortOrder,
+    limit_hit: bool,
+    folder: Option<&Path>,
+) -> Serialized {
+    let files = results.file_count();
+    let count = results.match_count();
+    let mut text: Vec<String> = Vec::new();
+    if count > 0 {
+        let file_count = if files > 1 {
+            format!("{files} files")
+        } else {
+            "1 file".to_owned()
+        };
+        let result_count = if count > 1 {
+            format!("{count} results")
+        } else {
+            "1 result".to_owned()
+        };
+        text.push(format!("{result_count} - {file_count}"));
+    } else {
+        text.push("No Results".to_owned());
+    }
+    if limit_hit {
+        text.push(crate::search_view::message::MAX_RESULTS_WARNING.to_owned());
+    }
+    text.push(String::new());
+    let mut match_ranges = Vec::new();
+    for at in results.sorted(order) {
+        let file = &results.files()[at];
+        if file.matches.is_empty() {
+            continue;
+        }
+        let start = text.len();
+        let label = file_label(&file.path, folder);
+        file_lines(file, &label, &mut text, &mut match_ranges, start);
+        text.push(String::new());
+    }
+    Serialized {
+        text: text.join(LINE_DELIMITER),
+        match_ranges,
+    }
+}
+
+/// `matchesToSearchResultFormat`: a file's name and the lines of its matches, each line once,
+/// `  12: ` before it with the numbers lined up. `first_row` is where the name goes, from 0.
+fn file_lines(
+    file: &crate::search_view::results::FileMatches,
+    label: &str,
+    text: &mut Vec<String>,
+    ranges: &mut Vec<Range>,
+    first_row: usize,
+) {
+    let Some(last) = file.matches.last() else {
+        return;
+    };
+    let longest = (last.range.end_line + 1).to_string().len();
+    text.push(format!("{label}:"));
+    let mut rows_of_lines: Vec<(usize, usize)> = Vec::new();
+    for found in &file.matches {
+        let lines = found.full_preview_lines();
+        let in_preview = found.range_in_preview();
+        let single_line = in_preview.start_line == in_preview.end_line;
+        for (i, source) in lines.iter().enumerate() {
+            let line_number = found.range.start_line + 1 + i;
+            let number = line_number.to_string();
+            let padding = " ".repeat(longest.saturating_sub(number.len()));
+            let prefix = format!("  {padding}{number}: ");
+            let offset = prefix.chars().count();
+            let length = source.chars().count();
+            // Columns from 1, as VS Code's ranges.
+            let (start, end) = if single_line {
+                (in_preview.start_column + 1, in_preview.end_column + 1)
+            } else if i == 0 {
+                (in_preview.start_column + 1, length + 1)
+            } else if i == lines.len() - 1 {
+                (1, in_preview.end_column + 1)
+            } else {
+                (1, length + 1)
+            };
+            let row = match rows_of_lines.iter().find(|(line, _)| *line == line_number) {
+                Some(&(_, row)) => row,
+                None => {
+                    let row = text.len();
+                    rows_of_lines.push((line_number, row));
+                    text.push(format!("{prefix}{source}"));
+                    row
+                }
+            };
+            debug_assert!(row >= first_row);
+            ranges.push(Range::new(row + 1, start + offset, row + 1, end + offset));
+        }
+    }
+}
+
+/// Where a line of the results goes: a file, its line from 0 and its column from 0.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct ResultLocation {
+    pub label: String,
+    pub line: usize,
+    pub column: usize,
+}
+
+/// `FILE_LINE_REGEX`: `^(\S.*):$`.
+fn file_line(line: &str) -> Option<&str> {
+    let label = line.strip_suffix(':')?;
+    let first = label.chars().next()?;
+    (!first.is_whitespace()).then_some(label)
+}
+
+/// `RESULT_LINE_REGEX`: `^(\s+)(\d+)(: |  )(\s*)(.*)$`: the line number and where the text
+/// starts, in characters.
+fn result_line(line: &str) -> Option<(usize, usize)> {
+    let chars: Vec<char> = line.chars().collect();
+    let indent = chars.iter().take_while(|c| c.is_whitespace()).count();
+    if indent == 0 {
+        return None;
+    }
+    let digits = chars[indent..]
+        .iter()
+        .take_while(|c| c.is_ascii_digit())
+        .count();
+    if digits == 0 {
+        return None;
+    }
+    let number: String = chars[indent..indent + digits].iter().collect();
+    let rest = &chars[indent + digits..];
+    let separator = rest.get(..2)?;
+    if separator != [':', ' '] && separator != [' ', ' '] {
+        return None;
+    }
+    Some((number.parse().ok()?, indent + digits + 2))
+}
+
+/// `provideDefinition`: where the character at `column` (from 0) of line `row` (from 0) of the
+/// results goes. On a match's line it is the same character in the file, past what the preview
+/// skipped; on its number, the line's start. `None` on a file's name and between files.
+pub fn location_at(lines: &[&str], row: usize, column: usize) -> Option<ResultLocation> {
+    let mut label = None;
+    for line in lines.iter().take(row) {
+        if let Some(name) = file_line(line) {
+            label = Some(name);
+        }
+    }
+    let label = label?.to_owned();
+    let line = lines.get(row)?;
+    let (number, text_start) = result_line(line)?;
+    let line_index = number.checked_sub(1)?;
+    if column + 1 < text_start {
+        return Some(ResultLocation {
+            label,
+            line: line_index,
+            column: 0,
+        });
+    }
+    let chars: Vec<char> = line.chars().collect();
+    // What lies before the column in the file: the preview's text, and what each elision skipped.
+    let mut in_file = 0;
+    let mut at = text_start;
+    while at < column.min(chars.len()) {
+        let rest: String = chars[at..].iter().collect();
+        if let Some(skipped) = elision(&rest) {
+            let (shown, length) = skipped;
+            if column < at + shown {
+                break;
+            }
+            in_file += length;
+            at += shown;
+            continue;
+        }
+        in_file += 1;
+        at += 1;
+    }
+    Some(ResultLocation {
+        label,
+        line: line_index,
+        column: in_file,
+    })
+}
+
+/// An elision at the start of `text`: how many characters it shows and how many it stands for.
+fn elision(text: &str) -> Option<(usize, usize)> {
+    let rest = text.strip_prefix(ELISION_START)?;
+    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
+    let after = rest[digits.len()..].strip_prefix(ELISION_END)?;
+    let shown = text.chars().count() - after.chars().count();
+    Some((shown, digits.parse().ok()?))
+}
+
+/// The file a label of the results names: below the folder, or the whole path.
+fn resolve_label(label: &str, folder: Option<&Path>) -> PathBuf {
+    let path = PathBuf::from(label);
+    match folder {
+        Some(folder) if path.is_relative() => folder.join(path),
+        _ => path,
+    }
+}
+
+impl Shell {
+    /// The Search editor whose inputs these are.
+    fn search_editor_of(&self, view: &Entity<SearchView>) -> Option<DocId> {
+        self.documents
+            .iter()
+            .find(|doc| {
+                doc.search
+                    .as_ref()
+                    .is_some_and(|search| &search.view == view)
+            })
+            .map(|doc| doc.id)
+    }
+
+    /// The active editor, when it is a Search editor.
+    pub(crate) fn active_search_editor(&self) -> Option<DocId> {
+        let doc = self.active_doc()?;
+        doc.search.as_ref().map(|_| doc.id)
+    }
+
+    /// A new Search editor in the active group, pinned, the keyboard in its search input.
+    fn open_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> DocId {
+        // `\n` between its lines on every system.
+        let id = self.new_document(None, Loaded::new("", buffer::Eol::Lf), window, cx);
+        let view = cx.new(SearchView::for_editor);
+        let events = cx.subscribe_in(&view, window, |shell, view, event, window, cx| {
+            shell.search_editor_event(view, event.clone(), window, cx);
+        });
+        if let Some(doc) = self.doc_mut(id) {
+            // Not an `Untitled-N`: that name stays free.
+            doc.untitled = String::new();
+            doc.language_id = "search-result";
+            doc.search = Some(SearchEditor {
+                view: view.clone(),
+                query: String::new(),
+                _events: events,
+            });
+        }
+        self.open_pinned = Some(true);
+        self.add_editor(id, false, window, cx);
+        view.update(cx, |view, cx| view.focus_input(false, window, cx));
+        id
+    }
+
+    /// What a Search editor's inputs told the window.
+    fn search_editor_event(
+        &mut self,
+        view: &Entity<SearchView>,
+        event: SearchViewEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        match event {
+            SearchViewEvent::QueryChanged => self.search_on_type_in(view, cx),
+            SearchViewEvent::Submit => self.run_search_in(view, cx),
+            SearchViewEvent::Run(id) => {
+                self.run(id, window, cx);
+            }
+            _ => {}
+        }
+    }
+
+    /// `onSearchComplete`: the text of the editor becomes what the search found, the cursor at
+    /// its start. An untitled Search editor is not unsaved by it.
+    pub(crate) fn search_editor_done(&mut self, view: &Entity<SearchView>, cx: &mut Context<Self>) {
+        let Some(id) = self.search_editor_of(view) else {
+            return;
+        };
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let order = self.settings.search.sort_order;
+        let (serialized, query) = {
+            let inputs = view.read(cx);
+            (
+                serialize_results(
+                    &inputs.results,
+                    order,
+                    inputs.found.limit_hit,
+                    folder.as_deref(),
+                ),
+                inputs.query.read(cx).text(),
+            )
+        };
+        self.show_search_results(id, &serialized, cx);
+        if let Some(search) = self.doc_mut(id).and_then(|doc| doc.search.as_mut()) {
+            search.query = query;
+        }
+        cx.notify();
+    }
+
+    /// Puts the results in the Search editor's text, as one edit, and marks the matches.
+    fn show_search_results(&mut self, id: DocId, serialized: &Serialized, cx: &mut Context<Self>) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        let view = doc.view.clone();
+        let untitled = doc.path.is_none();
+        view.update(cx, |view, cx| {
+            let buffer = view.editor.buffer();
+            let last = buffer.line_count();
+            let all = Range::new(1, 1, last, buffer.line_len(last) + 1);
+            view.editor.push_undo_stop();
+            view.editor.edit(&[Edit::new(all, serialized.text.clone())]);
+            view.editor.push_undo_stop();
+            let start = Position::new(1, 1);
+            view.editor.set_selections(&[Selection::new(start, start)]);
+            view.set_search_matches(serialized.match_ranges.clone());
+            view.changed(Reveal::Nothing, cx);
+        });
+        if untitled && let Some(doc) = self.doc_mut(id) {
+            doc.mark_saved(cx);
+        }
+    }
+
+    /// `search.action.openNewEditor`: a new Search editor with the text selected in the editor in
+    /// its search input, searched at once with `search.searchOnType`.
+    pub fn new_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let seed = self.search_seed(true, window, cx);
+        let id = self.open_search_editor(window, cx);
+        let Some(view) = self
+            .doc(id)
+            .and_then(|doc| doc.search.as_ref())
+            .map(|s| s.view.clone())
+        else {
+            return;
+        };
+        if let Some(seed) = seed.filter(|seed| !seed.is_empty()) {
+            view.update(cx, |view, cx| {
+                view.set_query(&seed, cx);
+                view.focus_input(false, window, cx);
+            });
+            if self.settings.search.search_on_type {
+                self.run_search_in(&view, cx);
+            }
+        }
+    }
+
+    /// `search.action.openInEditor` (Alt+Enter in the Search view): its results in a new
+    /// Search editor, with its query, toggles and files.
+    pub fn open_search_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if !self.search_view.read(cx).has_results {
+            return;
+        }
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let order = self.settings.search.sort_order;
+        let source = self.search_view.read(cx);
+        let serialized = serialize_results(
+            &source.results,
+            order,
+            source.found.limit_hit,
+            folder.as_deref(),
+        );
+        let query = source.query.read(cx).text();
+        let includes = source.includes.read(cx).text();
+        let excludes = source.excludes.read(cx).text();
+        let toggles = [
+            (SearchToggle::MatchCase, source.match_case),
+            (SearchToggle::WholeWord, source.whole_word),
+            (SearchToggle::Regex, source.is_regex),
+            (SearchToggle::OnlyOpenEditors, source.only_open_editors),
+            (SearchToggle::UseExcludes, !source.use_excludes),
+        ];
+        let show_details = !includes.is_empty() || !excludes.is_empty() || !source.use_excludes;
+        let id = self.open_search_editor(window, cx);
+        let Some(view) = self
+            .doc(id)
+            .and_then(|doc| doc.search.as_ref())
+            .map(|s| s.view.clone())
+        else {
+            return;
+        };
+        view.update(cx, |view, cx| {
+            for (toggle, on) in toggles {
+                if on {
+                    view.flip(toggle);
+                }
+            }
+            view.set_input(SearchInput::Query, &query, cx);
+            view.set_input(SearchInput::Includes, &includes, cx);
+            view.set_input(SearchInput::Excludes, &excludes, cx);
+            view.toggle_query_details(Some(show_details), cx);
+            // Its text is the search that was run: typing it in searched nothing again.
+            view.mark_run(cx);
+            view.focus_input(false, window, cx);
+        });
+        self.show_search_results(id, &serialized, cx);
+        if let Some(search) = self.doc_mut(id).and_then(|doc| doc.search.as_mut()) {
+            search.query = query;
+        }
+        cx.notify();
+    }
+
+    /// `rerunSearchEditorSearch` (Ctrl+Shift+R): the active Search editor searches again.
+    pub fn rerun_search_editor_search(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(view) = self.active_search_inputs() {
+            self.run_search_in(&view, cx);
+        }
+    }
+
+    /// The inputs of the active Search editor.
+    fn active_search_inputs(&self) -> Option<Entity<SearchView>> {
+        let id = self.active_search_editor()?;
+        Some(self.doc(id)?.search.as_ref()?.view.clone())
+    }
+
+    /// `search.action.focusQueryEditorWidget` (Escape in a Search editor).
+    pub fn focus_query_editor_widget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if let Some(view) = self.active_search_inputs() {
+            view.update(cx, |view, cx| view.focus_input(false, window, cx));
+        }
+    }
+
+    /// `toggleSearchEditorCaseSensitive`, `toggleSearchEditorWholeWord` and
+    /// `toggleSearchEditorRegex` (Alt+C, Alt+W, Alt+R in its search input).
+    pub fn toggle_search_editor_case_sensitive(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search_editor(SearchToggle::MatchCase, cx);
+    }
+
+    pub fn toggle_search_editor_whole_word(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search_editor(SearchToggle::WholeWord, cx);
+    }
+
+    pub fn toggle_search_editor_regex(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search_editor(SearchToggle::Regex, cx);
+    }
+
+    fn toggle_search_editor(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
+        if let Some(view) = self.active_search_inputs() {
+            view.update(cx, |view, cx| view.toggle(toggle, cx));
+        }
+    }
+
+    /// A double click in a Search editor's text: the cursor goes where it was, and from there
+    /// to the match.
+    pub(crate) fn search_result_double_clicked(
+        &mut self,
+        pointer: gpui::Point<gpui::Pixels>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(view) = self.active_view() else {
+            return;
+        };
+        let Some(place) = view.read(cx).place_at(pointer, window) else {
+            return;
+        };
+        view.update(cx, |view, _| {
+            view.editor
+                .set_selections(&[Selection::new(place.at, place.at)]);
+        });
+        self.go_to_search_result(window, cx);
+    }
+
+    /// `editor.action.revealDefinition` (F12) and a double click in a Search editor's text
+    /// (`search.searchEditor.doubleClickBehaviour` `goToLocation`): the match under the cursor
+    /// opens in its file, the cursor on the same character.
+    pub fn go_to_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.active_search_editor().is_none() {
+            return;
+        }
+        let Some(view) = self.active_view() else {
+            return;
+        };
+        let (text, cursor) = {
+            let editor = &view.read(cx).editor;
+            (editor.buffer().text(), editor.primary().range().start)
+        };
+        let lines: Vec<&str> = text
+            .split('\n')
+            .map(|line| line.strip_suffix('\r').unwrap_or(line))
+            .collect();
+        let Some(location) = location_at(&lines, cursor.line - 1, cursor.column - 1) else {
+            return;
+        };
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let path = resolve_label(&location.label, folder.as_deref());
+        let at = Position::new(location.line + 1, location.column + 1);
+        let selection = Selection::new(at, at);
+        self.open_file_selecting(path, Some(selection), true, false, true, window, cx);
+    }
+}
 
 #[cfg(test)]
 mod tests;
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 99ab821..3d14f0d 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -11,7 +11,7 @@ pub mod list;
 pub mod message;
 pub mod replace;
 pub mod results;
-mod run;
+pub(crate) mod run;
 
 use gpui::{
     AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
@@ -73,6 +73,13 @@ const TITLE_ACTION_GAP: f32 = 4.0;
 const TITLE_ACTIONS_RIGHT: f32 = 8.0;
 const TITLE_ACTION_RADIUS: f32 = 5.0;
 const VIEW_GROUP: &str = "search-view";
+/// `.search-editor .query-container`: 6 px above, 12 px right and below, 19 px left.
+const EDITOR_WIDGET_TOP: f32 = 6.0;
+const EDITOR_WIDGET_RIGHT: f32 = 12.0;
+const EDITOR_WIDGET_BOTTOM: f32 = 12.0;
+const EDITOR_WIDGET_LEFT: f32 = 19.0;
+/// `.search-editor .message`: 7 px in.
+const EDITOR_MESSAGE_LEFT: f32 = 7.0;
 
 /// What the view tells the window: the query was typed in (search on type), the search is to
 /// run now (Enter, a toggle), the replace text changed (the previews), Replace All or a link
@@ -158,6 +165,9 @@ pub struct SearchView {
     pub last_replace: Option<replace::ReplaceUndo>,
     /// `Replaced 3 occurrences across 2 files with 'x'.`, until the next search.
     pub replace_message: Option<String>,
+    /// The inputs of a Search editor (`SearchWidget` with `_hideReplaceToggle`): no title, no
+    /// replace input and no results, which the editor below shows.
+    pub in_editor: bool,
 }
 
 impl EventEmitter<SearchViewEvent> for SearchView {}
@@ -228,6 +238,15 @@ impl SearchView {
             list: ResultsList::new(cx.focus_handle()),
             last_replace: None,
             replace_message: None,
+            in_editor: false,
+        }
+    }
+
+    /// The inputs at the top of a Search editor.
+    pub fn for_editor(cx: &mut Context<Self>) -> Self {
+        Self {
+            in_editor: true,
+            ..Self::new(cx)
         }
     }
 
@@ -348,6 +367,17 @@ impl SearchView {
     /// Alt+C, Alt+W, Alt+R, Alt+P and the two toggles of the files: each searches again at once
     /// but Preserve Case, which changes the replacements.
     pub fn toggle(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
+        self.flip(toggle);
+        cx.emit(if toggle == SearchToggle::PreserveCase {
+            SearchViewEvent::ReplaceChanged
+        } else {
+            SearchViewEvent::Submit
+        });
+        cx.notify();
+    }
+
+    /// Sets a toggle without searching again.
+    pub fn flip(&mut self, toggle: SearchToggle) {
         let flag = match toggle {
             SearchToggle::MatchCase => &mut self.match_case,
             SearchToggle::WholeWord => &mut self.whole_word,
@@ -357,12 +387,12 @@ impl SearchView {
             SearchToggle::UseExcludes => &mut self.use_excludes,
         };
         *flag = !*flag;
-        cx.emit(if toggle == SearchToggle::PreserveCase {
-            SearchViewEvent::ReplaceChanged
-        } else {
-            SearchViewEvent::Submit
-        });
-        cx.notify();
+    }
+
+    /// What the inputs hold is what was searched last: typing back to it searches nothing.
+    pub fn mark_run(&mut self, cx: &mut Context<Self>) {
+        self.last_run = Some(self.query_key(cx));
+        self.debounce = None;
     }
 
     /// Puts text from the editor in the search input, escaped for a regular expression.
@@ -525,6 +555,10 @@ impl SearchView {
 
     fn key_context(&self) -> KeyContext {
         let mut context = KeyContext::default();
+        // The Search editor's keys go by `inSearchEditor`, which its editor area gives.
+        if self.in_editor {
+            return context;
+        }
         context.add("searchViewletFocus");
         context.add("searchViewletVisible");
         if self.has_results {
@@ -665,6 +699,8 @@ impl SearchView {
                 cx,
             ),
         ];
+        let in_editor = self.in_editor;
+        let input_left = if in_editor { 0.0 } else { INPUT_LEFT };
         let focused = |field: &Entity<TextField>| field.read(&*cx).is_focused(window);
         let query_focused = focused(&self.query);
         let replace_focused = focused(&self.replace);
@@ -678,7 +714,7 @@ impl SearchView {
             query_focused,
             &colors,
         )
-        .ml(px(INPUT_LEFT))
+        .ml(px(input_left))
         .when(self.query_error.is_some(), |input| {
             input.border_color(rgba(colors.input_error_border))
         });
@@ -687,22 +723,24 @@ impl SearchView {
         } else {
             icons::CHEVRON_RIGHT
         };
-        let toggle_replace = div()
-            .id("search-toggle-replace")
-            .debug_selector(|| "search-toggle-replace".into())
-            .absolute()
-            .left_0()
-            .top_0()
-            .bottom_0()
-            .w(px(TOGGLE_REPLACE_WIDTH))
-            .flex()
-            .items_center()
-            .justify_center()
-            .rounded(px(3.0))
-            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
-            .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
-            .child(shape(chevron, colors.icon));
-        let replace_row = self.replace_shown.then(|| {
+        let toggle_replace = (!in_editor).then(|| {
+            div()
+                .id("search-toggle-replace")
+                .debug_selector(|| "search-toggle-replace".into())
+                .absolute()
+                .left_0()
+                .top_0()
+                .bottom_0()
+                .w(px(TOGGLE_REPLACE_WIDTH))
+                .flex()
+                .items_center()
+                .justify_center()
+                .rounded(px(3.0))
+                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
+                .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
+                .child(shape(chevron, colors.icon))
+        });
+        let replace_row = (self.replace_shown && !in_editor).then(|| {
             let preserve_case = vec![self.toggle_element(
                 "search-preserve-case",
                 SearchToggle::PreserveCase,
@@ -767,7 +805,7 @@ impl SearchView {
             .flex()
             .flex_col()
             .gap(px(REPLACE_GAP))
-            .child(toggle_replace)
+            .children(toggle_replace)
             .child(query)
             .children(replace_row);
         let more = div()
@@ -838,18 +876,27 @@ impl SearchView {
             .relative()
             .flex_none()
             .min_h(px(DETAILS_MIN_HEIGHT))
-            .ml(px(INPUT_LEFT))
+            .ml(px(input_left))
             .child(more)
             .children(files);
-        div()
+        let widget = div()
             .flex_none()
             .flex()
             .flex_col()
-            .ml(px(WIDGET_LEFT))
-            .mr(px(WIDGET_RIGHT))
-            .py(px(WIDGET_PADDING))
             .child(search_widget)
-            .child(details)
+            .child(details);
+        if in_editor {
+            widget
+                .ml(px(EDITOR_WIDGET_LEFT))
+                .mr(px(EDITOR_WIDGET_RIGHT))
+                .pt(px(EDITOR_WIDGET_TOP))
+                .pb(px(EDITOR_WIDGET_BOTTOM))
+        } else {
+            widget
+                .ml(px(WIDGET_LEFT))
+                .mr(px(WIDGET_RIGHT))
+                .py(px(WIDGET_PADDING))
+        }
     }
 }
 
@@ -859,6 +906,8 @@ impl SearchView {
         let mut lines: Vec<Vec<MessagePart>> = Vec::new();
         if let Some(error) = &self.query_error {
             lines.push(vec![MessagePart::Text(error.clone())]);
+        } else if self.in_editor {
+            // The editor's text says what was found.
         } else if let Some(replaced) = &self.replace_message {
             lines.push(vec![MessagePart::Text(replaced.clone())]);
         } else {
@@ -895,7 +944,12 @@ impl SearchView {
                 .flex()
                 .flex_row()
                 .flex_wrap()
-                .px(px(MESSAGE_PADDING_X))
+                .pl(px(if self.in_editor {
+                    EDITOR_MESSAGE_LEFT
+                } else {
+                    MESSAGE_PADDING_X
+                }))
+                .pr(px(MESSAGE_PADDING_X))
                 .pb(px(MESSAGE_PADDING_BOTTOM))
                 .children(pieces)
         });
@@ -1009,9 +1063,54 @@ impl SearchView {
     }
 }
 
+impl SearchView {
+    /// A Search editor's inputs, and the bar at their top while its search runs.
+    fn render_in_editor(
+        &mut self,
+        colors: &Colors,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Div {
+        let widget = self.render_widget(window, cx).capture_action(cx.listener(
+            |_, command: &RunCommand, _, cx| {
+                if text_field::is_line_break(command) {
+                    cx.emit(SearchViewEvent::Submit);
+                    cx.stop_propagation();
+                }
+            },
+        ));
+        let progress = self.running.is_some().then(|| {
+            div()
+                .debug_selector(|| "search-progress".into())
+                .absolute()
+                .top_0()
+                .left_0()
+                .right_0()
+                .h(px(PROGRESS_HEIGHT))
+                .bg(rgba(colors.progress_bar_bg))
+        });
+        let messages = self.render_messages(colors, cx);
+        div()
+            .debug_selector(|| "search-editor-widget".into())
+            .key_context(self.key_context())
+            .track_focus(&self.focus)
+            .relative()
+            .flex_none()
+            .w_full()
+            .flex()
+            .flex_col()
+            .child(widget)
+            .children(messages)
+            .children(progress)
+    }
+}
+
 impl Render for SearchView {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let colors = active_theme::colors(cx);
+        if self.in_editor {
+            return self.render_in_editor(&colors, window, cx);
+        }
         let title_actions = self.render_title_actions(&colors, window, cx);
         let title = div()
             .flex_none()
@@ -1102,7 +1201,12 @@ impl Shell {
     }
 
     /// `getSearchTextFromEditor`: nothing while the keyboard is in the Search view.
-    fn search_seed(&self, allow_word: bool, window: &Window, cx: &App) -> Option<String> {
+    pub(crate) fn search_seed(
+        &self,
+        allow_word: bool,
+        window: &Window,
+        cx: &App,
+    ) -> Option<String> {
         if self
             .search_view
             .focus_handle(cx)
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index dc555d1..a9f7e13 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -57,6 +57,16 @@ impl ResultMatch {
         }
     }
 
+    /// `fullPreviewLines()`: the lines of the preview, without their line breaks.
+    pub fn full_preview_lines(&self) -> &[String] {
+        &self.preview_lines
+    }
+
+    /// `rangeInPreview()`: where the match is in those lines.
+    pub fn range_in_preview(&self) -> TextRange {
+        self.preview_range
+    }
+
     /// `text()`: the line of the preview the match starts on.
     pub fn text(&self) -> &str {
         self.preview_lines
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index 4b3dcba..7cd13b3 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -12,14 +12,22 @@ use std::sync::{Arc, Mutex};
 use std::time::Duration;
 
 use futures::future::{self, Either};
-use gpui::{AppContext, Context, Task, Window};
-use search::{FileResult, FileSearchOptions, OpenText, TextSearch, parse_search_paths};
+use gpui::{AppContext, Context, Entity, Task, Window};
+use search::{
+    FileResult, FileSearchOptions, OpenText, PreviewOptions, TextSearch, parse_search_paths,
+};
 
 use super::message::{Found, MessageLink, Scope};
 use super::results::SearchResults;
-use super::{SearchInput, SearchToggle, SearchViewEvent};
+use super::{SearchInput, SearchToggle, SearchView, SearchViewEvent};
 use crate::shell::Shell;
 
+/// `previewOptions` of the Search editor's search: one line of at most 1,000 characters.
+const EDITOR_PREVIEW: PreviewOptions = PreviewOptions {
+    match_lines: 1,
+    chars_per_line: 1000,
+};
+
 /// How often the window takes in what the search found so far.
 const STREAM_INTERVAL: Duration = Duration::from_millis(100);
 
@@ -59,22 +67,31 @@ impl Shell {
 
     /// `search.searchOnType`: the search runs once typing stops for the debounce period.
     fn search_on_type(&mut self, cx: &mut Context<Self>) {
+        let view = self.search_view.clone();
+        self.search_on_type_in(&view, cx);
+    }
+
+    /// The same for the inputs of the Search view or of a Search editor.
+    pub(crate) fn search_on_type_in(&mut self, view: &Entity<SearchView>, cx: &mut Context<Self>) {
         if !self.settings.search.search_on_type {
             return;
         }
         let delay = Duration::from_millis(self.settings.search.search_on_type_debounce);
+        let weak = view.downgrade();
         let task = cx.spawn(async move |shell, cx| {
             cx.background_executor().timer(delay).await;
             let _ = shell.update(cx, |shell, cx| {
+                let Some(view) = weak.upgrade() else {
+                    return;
+                };
                 // Typing that came back to the query of the last search searches nothing.
-                let view = shell.search_view.read(cx);
-                if view.last_run.as_ref() != Some(&view.query_key(cx)) {
-                    shell.run_search(cx);
+                let inputs = view.read(cx);
+                if inputs.last_run.as_ref() != Some(&inputs.query_key(cx)) {
+                    shell.run_search_in(&view, cx);
                 }
             });
         });
-        self.search_view
-            .update(cx, |view, _| view.debounce = Some(task));
+        view.update(cx, |view, _| view.debounce = Some(task));
     }
 
     /// The texts of the open editors, searched in place of their files: untitled ones under
@@ -82,6 +99,8 @@ impl Shell {
     fn open_texts(&self, cx: &Context<Self>) -> Vec<OpenText> {
         self.documents
             .iter()
+            // A Search editor's results are not searched.
+            .filter(|doc| doc.search.is_none())
             .map(|doc| OpenText {
                 path: doc
                     .path
@@ -95,13 +114,21 @@ impl Shell {
     /// `onQueryTriggered`: stops the last search and starts one with what the view has. An
     /// empty search input clears the results.
     pub fn run_search(&mut self, cx: &mut Context<Self>) {
+        let view = self.search_view.clone();
+        self.run_search_in(&view, cx);
+    }
+
+    /// The same for the inputs of the Search view or of a Search editor. A Search editor's
+    /// search shows when it ends: [`Shell::search_editor_done`].
+    pub(crate) fn run_search_in(&mut self, target: &Entity<SearchView>, cx: &mut Context<Self>) {
         let folder = self
             .workspace
             .as_ref()
             .map(|workspace| workspace.folder.clone());
         let home = std::env::home_dir();
         let options = &self.settings.search;
-        let view = self.search_view.read(cx);
+        let view = target.read(cx);
+        let in_editor = view.in_editor;
         let query = view.text_query(options.smart_case, cx);
         let scope = Scope {
             includes: view.includes.read(cx).text(),
@@ -119,9 +146,12 @@ impl Shell {
         search.use_excludes_and_ignore_files = scope.use_excludes;
         search.only_open_editors = scope.only_open_editors;
         search.max_results = options.max_results;
+        if in_editor {
+            search.preview = EDITOR_PREVIEW;
+        }
         let open = self.open_texts(cx);
         let empty = search.query.pattern.is_empty();
-        self.search_view.update(cx, |view, cx| {
+        target.update(cx, |view, cx| {
             view.last_run = Some(view.query_key(cx));
             view.debounce = None;
             view.running = None;
@@ -139,6 +169,9 @@ impl Shell {
             cx.notify();
         });
         if empty {
+            if in_editor {
+                self.search_editor_done(target, cx);
+            }
             return;
         }
         // The search's threads only add to the batch: waking the window from them would tie
@@ -155,6 +188,7 @@ impl Shell {
             };
             search::search_text(&search, &open, &stop, &add)
         });
+        let weak = target.downgrade();
         let task = cx.spawn(async move |shell, cx| {
             let summary = loop {
                 let tick = cx.background_executor().timer(STREAM_INTERVAL);
@@ -163,8 +197,11 @@ impl Shell {
                     Either::Right(_) => None,
                 };
                 let files = batch.lock().map(|mut batch| std::mem::take(&mut *batch));
-                let taken = shell.update(cx, |shell, cx| {
-                    shell.search_view.update(cx, |view, cx| {
+                let Some(view) = weak.upgrade() else {
+                    return;
+                };
+                let taken = shell.update(cx, |_, cx| {
+                    view.update(cx, |view, cx| {
                         view.take_files(files.unwrap_or_default(), cx);
                     });
                 });
@@ -175,8 +212,11 @@ impl Shell {
                     break summary;
                 }
             };
+            let Some(view) = weak.upgrade() else {
+                return;
+            };
             let _ = shell.update(cx, |shell, cx| {
-                shell.search_view.update(cx, |view, cx| {
+                view.update(cx, |view, cx| {
                     match summary {
                         Ok(summary) => {
                             view.found.cancelled = summary.cancelled;
@@ -188,9 +228,12 @@ impl Shell {
                     view.running = None;
                     cx.notify();
                 });
+                if in_editor {
+                    shell.search_editor_done(&view, cx);
+                }
             });
         });
-        self.search_view.update(cx, |view, _| {
+        target.update(cx, |view, _| {
             view.running = Some(RunningSearch {
                 _task: task,
                 cancel,
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test -p theme -p settings`.
Expect: PASS: 11 `search_editor` tests, 632 `ui` tests.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): a Search editor shows a search's results as text and opens a match
```

---

### Task 13: A Search editor shows context lines and is saved to and opened from a .code-search file

Commits on `wip/p24-plan`: `d827fd8` (test(ui): a Search editor shows context lines and is saved to and opened from a .code-search file) and `4801e27` (feat(ui): a Search editor shows context lines and is saved to and opened from a .code-search file).

**Files:**
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/files.rs`, `crates/ui/src/search_editor.rs`, `crates/ui/src/search_editor/tests.rs`, `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/results.rs`, `crates/ui/src/search_view/run.rs`
- Test: `crates/ui/src/search_editor/tests.rs`

**Interfaces:**
- Consumes: Task 12's `SearchEditor`, `serialize_results`, `open_search_editor`; Task 5's `SearchEditorOptions` and `SearchMode`; Task 3's `TextSearch::context_lines`.
- Produces: in `crates/ui/src/files.rs`: `Document::save_name()`; in `crates/ui/src/search_editor.rs`: `const SEARCH_EDITOR_EXT`, `struct SearchConfig`, `serialize_config()`, `parse_config()`, `parse_serialized()`, `suggested_file_name()`, `is_search_file()`, `saved_editor_name()`, `Shell::attach_search_editor()`, `Shell::open_new_search_editor()`, `Shell::toggle_search_editor_context_lines()`, `Shell::increase_search_editor_context_lines()`, `Shell::decrease_search_editor_context_lines()`; in `crates/ui/src/search_view.rs`: `SearchView::config()`, `SearchView::apply_config()`, `SearchView::context_line_count()`, `SearchView::set_context_lines()`, `SearchView::modify_context_lines()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/search_editor/tests.rs b/crates/ui/src/search_editor/tests.rs
index e845bed..6059ee2 100644
--- a/crates/ui/src/search_editor/tests.rs
+++ b/crates/ui/src/search_editor/tests.rs
@@ -240,7 +240,8 @@ fn a_new_search_editor_searches_what_is_typed_in_it(cx: &mut TestAppContext) {
     let (inputs, editor) = active(&shell, cx);
     assert_eq!(
         text(&editor, cx),
-        "1 result - 1 file\n\na.txt:\n  2: hello again\n"
+        // With `defaultNumberOfContextLines` 1, the line before the match.
+        "1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n"
     );
     assert_eq!(tab_name(&shell, cx).0, "Search: again");
     // Alt+C goes to the Search editor's toggle, not the Search view's.
@@ -278,8 +279,8 @@ fn a_double_click_on_a_result_opens_its_file_there(cx: &mut TestAppContext) {
     cx.simulate_keystrokes("enter");
     cx.run_until_parked();
     let (_, editor) = active(&shell, cx);
-    // `  2: hello again`: "again" from column 12.
-    let at = text_point(&editor, 4, 13, cx);
+    // `  2: hello again`, under its context line: "again" from column 12.
+    let at = text_point(&editor, 5, 13, cx);
     double_click(at, cx);
     let opened = cx.update(|_, cx| {
         let shell = shell.read(cx);
@@ -353,7 +354,7 @@ fn the_matches_are_marked_until_the_text_is_edited(cx: &mut TestAppContext) {
     let (_, editor) = active(&shell, cx);
     let marked =
         |cx: &mut VisualTestContext| cx.update(|_, cx| editor.read(cx).search_matches_shown());
-    assert_eq!(marked(cx), [Range::new(4, 12, 4, 17)]);
+    assert_eq!(marked(cx), [Range::new(5, 12, 5, 17)]);
     cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
     cx.simulate_input("x");
     cx.run_until_parked();
@@ -361,3 +362,213 @@ fn the_matches_are_marked_until_the_text_is_edited(cx: &mut TestAppContext) {
     // An edit makes it unsaved.
     assert!(tab_name(&shell, cx).1);
 }
+
+#[test]
+fn context_lines_go_around_the_matches_as_vs_code_writes_them() {
+    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
+    let mut found = file(
+        "/w/a.txt",
+        &[(2, "three", &[(0, 5)]), (9, "ten", &[(0, 3)])],
+    );
+    found.context = [(1, "two"), (3, "four"), (8, "nine"), (10, "eleven")]
+        .into_iter()
+        .map(|(line, text)| search::ContextLine {
+            line,
+            text: text.to_owned(),
+        })
+        .collect();
+    results.add(found);
+    let serialized = serialize_results(
+        &results,
+        SearchSortOrder::Default,
+        false,
+        Some(Path::new("/w")),
+    );
+    assert_eq!(
+        serialized.text,
+        "2 results - 1 file\n\na.txt:\n   2  two\n   3: three\n   4  four\n\n   9  nine\n  10: ten\n  11  eleven\n"
+    );
+    assert_eq!(
+        serialized.match_ranges,
+        [Range::new(5, 7, 5, 12), Range::new(9, 7, 9, 10)]
+    );
+}
+
+#[test]
+fn the_settings_are_written_at_the_top_of_the_file() {
+    let config = SearchConfig {
+        query: "a\\b\nc".to_owned(),
+        files_to_include: "src".to_owned(),
+        is_regex: true,
+        is_case_sensitive: true,
+        only_open_editors: true,
+        context_lines: 2,
+        ..SearchConfig::default()
+    };
+    let header = serialize_config(&config);
+    assert_eq!(
+        header,
+        "# Query: a\\\\b\\nc\n# Flags: CaseSensitive RegExp OpenEditors\n# Including: src\n# ContextLines: 2\n"
+    );
+    let lines: Vec<&str> = header.split('\n').collect();
+    let parsed = parse_config(&lines).unwrap();
+    assert_eq!(
+        parsed,
+        SearchConfig {
+            show_includes_excludes: true,
+            ..config
+        }
+    );
+    // Without a flag that needs it, `OpenEditors` is not written.
+    let plain = SearchConfig {
+        only_open_editors: true,
+        ..SearchConfig::default()
+    };
+    assert_eq!(serialize_config(&plain), "# Query: \n");
+    assert!(parse_config(&["# Query: a\\b"]).is_err());
+}
+
+#[test]
+fn a_saved_search_is_its_settings_then_its_results() {
+    let text = "# Query: hello\r\n# Flags: WordMatch IgnoreExcludeSettings\r\n\r\n1 result - 1 file\r\n\r\na.txt:\r\n  1: hello\r\n";
+    let (config, body) = parse_serialized(text).unwrap();
+    assert_eq!(config.query, "hello");
+    assert!(config.match_whole_word && !config.use_exclude_settings_and_ignore_files);
+    assert!(config.show_includes_excludes);
+    assert_eq!(body, "1 result - 1 file\n\na.txt:\n  1: hello\n");
+}
+
+#[test]
+fn a_saved_search_is_named_after_its_query() {
+    assert_eq!(suggested_file_name("hello"), "hello.code-search");
+    assert_eq!(suggested_file_name("fn (a|b)*"), "fn _a_b_.code-search");
+    assert_eq!(suggested_file_name(""), "Search.code-search");
+    assert_eq!(
+        saved_editor_name(Path::new("/w/hello.code-search")),
+        "Search: hello"
+    );
+}
+
+#[gpui::test]
+fn alt_l_and_alt_equals_change_the_context_lines(cx: &mut TestAppContext) {
+    let setup = setup();
+    fs::write(
+        setup.project.path().join("c.txt"),
+        "1\n2\n3\nfind\n5\n6\n7\n",
+    )
+    .unwrap();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("find");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let (inputs, editor) = active(&shell, cx);
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\nc.txt:\n  3  3\n  4: find\n  5  5\n"
+    );
+    cx.simulate_keystrokes("alt-l");
+    cx.run_until_parked();
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\nc.txt:\n  4: find\n"
+    );
+    // From the number the input kept: 1 + 1.
+    cx.simulate_keystrokes("alt-=");
+    cx.run_until_parked();
+    assert!(cx.update(|_, cx| inputs.read(cx).context_shown));
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\nc.txt:\n  2  2\n  3  3\n  4: find\n  5  5\n  6  6\n"
+    );
+}
+
+#[gpui::test]
+fn a_search_editor_is_saved_with_its_settings_and_opens_again(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    run(&shell, "search.action.openNewEditor", cx);
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    let save_name = cx.update(|_, cx| shell.read(cx).active_doc().unwrap().save_name(cx));
+    assert_eq!(save_name, "again.code-search");
+    let path = setup.project.path().join("again.code-search");
+    let (_, editor) = active(&shell, cx);
+    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
+    cx.simulate_keystrokes("ctrl-s");
+    cx.simulate_new_path_selection(|_| Some(path.clone()));
+    cx.run_until_parked();
+    let saved = "# Query: again\n# ContextLines: 1\n\n1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n";
+    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
+    assert_eq!(tab_name(&shell, cx), ("Search: again".to_owned(), false));
+    // Closed and opened again, it is a Search editor with its query and its results.
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path.clone(), window, cx)));
+    cx.run_until_parked();
+    let (inputs, editor) = active(&shell, cx);
+    let (query, context) = cx.update(|_, cx| {
+        let inputs = inputs.read(cx);
+        (inputs.query.read(cx).text(), inputs.context_line_count(cx))
+    });
+    assert_eq!((query.as_str(), context), ("again", 1));
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n"
+    );
+    assert_eq!(tab_name(&shell, cx), ("Search: again".to_owned(), false));
+}
+
+#[gpui::test]
+fn find_in_files_searches_in_a_search_editor_with_search_mode(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    cx.update(|_, cx| {
+        shell.update(cx, |shell, _| {
+            shell.settings.search.mode = settings::SearchMode::ReuseEditor;
+        })
+    });
+    cx.simulate_keystrokes("ctrl-shift-f");
+    cx.run_until_parked();
+    let (first, _) = active(&shell, cx);
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    // `reuseEditor` comes back to it; `newEditor` opens another.
+    cx.simulate_keystrokes("ctrl-shift-f");
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).0, first);
+    cx.update(|_, cx| {
+        shell.update(cx, |shell, _| {
+            shell.settings.search.mode = settings::SearchMode::NewEditor;
+        })
+    });
+    cx.simulate_keystrokes("ctrl-shift-f");
+    cx.run_until_parked();
+    assert_ne!(active(&shell, cx).0, first);
+}
+
+#[gpui::test]
+fn with_no_context_lines_alt_enter_shows_the_views_own_results(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    cx.update(|_, cx| {
+        shell.update(cx, |shell, _| {
+            shell.settings.search.search_editor.context_lines = Some(0);
+        })
+    });
+    cx.simulate_input("again");
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    // A file changed since the search: the editor shows what the view found, not a new search.
+    fs::write(setup.project.path().join("notes.md"), "again\n").unwrap();
+    cx.simulate_keystrokes("alt-enter");
+    cx.run_until_parked();
+    let (inputs, editor) = active(&shell, cx);
+    assert_eq!(
+        text(&editor, cx),
+        "1 result - 1 file\n\na.txt:\n  2: hello again\n"
+    );
+    assert!(!cx.update(|_, cx| inputs.read(cx).context_shown));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib search_editor`.
Expect: does not compile: 18 errors, such as "cannot find type `SearchConfig`", "cannot find function `serialize_config`", "cannot find function `suggested_file_name`", "no method named `save_name` found for `&files::Document`" and "no field `context_shown`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 541b80a..680bdb3 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -307,5 +307,8 @@
     { "key": "alt+c", "command": "toggleSearchEditorCaseSensitive", "when": "inSearchEditor && searchInputBoxFocus" },
     { "key": "alt+w", "command": "toggleSearchEditorWholeWord", "when": "inSearchEditor && searchInputBoxFocus" },
     { "key": "alt+r", "command": "toggleSearchEditorRegex", "when": "inSearchEditor && searchInputBoxFocus" },
-    { "key": "f12", "command": "editor.action.revealDefinition", "when": "inSearchEditor && editorTextFocus" }
+    { "key": "f12", "command": "editor.action.revealDefinition", "when": "inSearchEditor && editorTextFocus" },
+    { "key": "alt+l", "command": "toggleSearchEditorContextLines", "when": "inSearchEditor" },
+    { "key": "alt+=", "command": "increaseSearchEditorContextLines", "when": "inSearchEditor" },
+    { "key": "alt+-", "command": "decreaseSearchEditorContextLines", "when": "inSearchEditor" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 7630c46..27844b5 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -828,6 +828,24 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Use Regular Expression",
         shown: Shown::SearchEditor,
     },
+    PaletteCommand {
+        id: "toggleSearchEditorContextLines",
+        category: Some("Search Editor"),
+        title: "Toggle Context Lines",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "increaseSearchEditorContextLines",
+        category: Some("Search Editor"),
+        title: "Increase Context Lines",
+        shown: Shown::SearchEditor,
+    },
+    PaletteCommand {
+        id: "decreaseSearchEditorContextLines",
+        category: Some("Search Editor"),
+        title: "Decrease Context Lines",
+        shown: Shown::SearchEditor,
+    },
     PaletteCommand {
         id: "workbench.action.focusSideBar",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 2a12c2a..6ef944e 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -804,6 +804,18 @@ const COMMANDS: &[(&str, Command)] = &[
         "editor.action.revealDefinition",
         Command::Window(Shell::go_to_search_result),
     ),
+    (
+        "toggleSearchEditorContextLines",
+        Command::Window(Shell::toggle_search_editor_context_lines),
+    ),
+    (
+        "increaseSearchEditorContextLines",
+        Command::Window(Shell::increase_search_editor_context_lines),
+    ),
+    (
+        "decreaseSearchEditorContextLines",
+        Command::Window(Shell::decrease_search_editor_context_lines),
+    ),
     (
         "workbench.action.togglePanel",
         Command::Window(Shell::toggle_panel),
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 127a33c..5b856f3 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -134,6 +134,17 @@ impl Document {
         self.encoding
     }
 
+    /// The name the save dialog suggests: a Search editor's `suggestFileName`.
+    pub(crate) fn save_name(&self, cx: &App) -> String {
+        match (&self.search, &self.path) {
+            (Some(search), None) => {
+                let query = search.view.read(cx).query.read(cx).text();
+                crate::search_editor::suggested_file_name(&query)
+            }
+            _ => self.name(),
+        }
+    }
+
     /// The text as it is now counts as saved.
     pub(crate) fn mark_saved(&mut self, cx: &App) {
         self.saved_version = self.view.read(cx).editor.alternative_version();
@@ -172,10 +183,11 @@ impl Document {
     }
 
     pub fn name(&self) -> String {
-        if let Some(search) = &self.search
-            && self.path.is_none()
-        {
-            return crate::search_editor::editor_name(&search.query);
+        if let Some(search) = &self.search {
+            return match &self.path {
+                Some(path) => crate::search_editor::saved_editor_name(path),
+                None => crate::search_editor::editor_name(&search.query),
+            };
         }
         match &self.path {
             Some(path) => name(path),
@@ -447,7 +459,11 @@ impl Shell {
     ) -> Entity<EditorView> {
         // The options of the editor that goes stay with the folder.
         self.keep_find_options(cx);
+        let (loaded, search) = split_search_file(path.as_deref(), loaded);
         let id = self.new_document(path, loaded, window, cx);
+        if let Some(config) = search {
+            self.attach_search_editor(id, Some(&config), window, cx);
+        }
         let view = self.documents[self.documents.len() - 1].view.clone();
         let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
         self.add_editor(id, focus_editor, window, cx);
@@ -487,10 +503,14 @@ impl Shell {
         };
         let (path, untitled) = (old.path.clone(), old.untitled.clone());
         let focused = old.view.focus_handle(cx).contains_focused(window, cx);
+        let (loaded, search) = split_search_file(path.as_deref(), loaded);
         let doc = self.document(id, path, untitled, loaded, window, cx);
         if let Some(old) = self.doc_mut(id) {
             *old = doc;
         }
+        if let Some(config) = search {
+            self.attach_search_editor(id, Some(&config), window, cx);
+        }
         if focused {
             self.focus_active_editor(window, cx);
         }
@@ -622,6 +642,26 @@ impl Shell {
     }
 }
 
+/// A `.code-search` file read: its settings, and its results as the text to show.
+fn split_search_file(
+    path: Option<&Path>,
+    loaded: Loaded,
+) -> (Loaded, Option<crate::search_editor::SearchConfig>) {
+    if !path.is_some_and(crate::search_editor::is_search_file) {
+        return (loaded, None);
+    }
+    let text = loaded.buffer.text();
+    // A query that does not parse leaves the file as text.
+    let Ok((config, body)) = crate::search_editor::parse_serialized(&text) else {
+        return (loaded, None);
+    };
+    let loaded = Loaded {
+        buffer: TextBuffer::exact(&body, Eol::Lf),
+        ..loaded
+    };
+    (loaded, Some(config))
+}
+
 /// Shows a file in a tab: its own when it is open, else a new one. With `create`, a file that does
 /// not exist is a new one with this name.
 pub async fn open(
@@ -820,10 +860,11 @@ async fn save_in(
                 with.unwrap_or(doc.encoding),
                 doc.exact,
                 doc.name(),
+                doc.save_name(cx),
             )
         })
     });
-    let Ok(Some((own_path, on_disk, mut encoding, exact, own_name))) = start else {
+    let Ok(Some((own_path, on_disk, mut encoding, exact, own_name, save_name))) = start else {
         return true;
     };
     if !exact {
@@ -846,7 +887,7 @@ async fn save_in(
             None => {
                 // The dialog asks before it replaces a file.
                 options.expected = Expected::Anything;
-                match choose_path(own_path.as_deref(), &own_name, cx).await {
+                match choose_path(own_path.as_deref(), &save_name, cx).await {
                     Some(path) => path,
                     None => return false,
                 }
@@ -939,13 +980,18 @@ async fn write(
             let editor = &view.editor;
             (editor.buffer().clone(), editor.alternative_version())
         });
-        Some((shell.backend.clone(), buffer, version))
+        // `serializeForDisk`: a Search editor's settings, a blank line, then its results.
+        let header = doc.search.as_ref().map(|search| {
+            let config = search.view.read(cx).config(cx);
+            crate::search_editor::serialize_config(&config) + "\n"
+        });
+        Some((shell.backend.clone(), buffer, version, header))
     });
-    let (backend, buffer, version) = snapshot.ok()??;
+    let (backend, buffer, version, header) = snapshot.ok()??;
     let target = path.to_owned();
     let written = cx
         .background_spawn(async move {
-            let bytes = encoding.encode(buffer.chunks());
+            let bytes = encoding.encode(header.as_deref().into_iter().chain(buffer.chunks()));
             let bytes = bytes.map_err(SaveError::Encoding)?;
             let written = backend.write(&target, bytes, options).await;
             written.map_err(SaveError::File)
diff --git a/crates/ui/src/search_editor.rs b/crates/ui/src/search_editor.rs
index 5ecc108..190c6ab 100644
--- a/crates/ui/src/search_editor.rs
+++ b/crates/ui/src/search_editor.rs
@@ -8,13 +8,13 @@ use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
 
 use buffer::{Edit, Position, Range, Selection};
 use gpui::{AppContext, Context, Entity, Subscription, Window};
-use settings::SearchSortOrder;
+use settings::{SearchEditorDoubleClick, SearchSortOrder};
 
 use crate::editor_view::Reveal;
 use crate::editors::part::DocId;
 use crate::files::Loaded;
 use crate::search_view::results::SearchResults;
-use crate::search_view::{SearchInput, SearchToggle, SearchView, SearchViewEvent};
+use crate::search_view::{SearchToggle, SearchView, SearchViewEvent};
 use crate::shell::Shell;
 
 /// `lineDelimiter`: `\n` on every system, as `\r\n` puts a line between the results.
@@ -25,6 +25,179 @@ const MAX_NAME_QUERY: usize = 12;
 const ELISION_START: &str = "\u{27ea} ";
 const ELISION_END: &str = " characters skipped \u{27eb}";
 
+/// `.code-search`: a saved Search editor.
+pub const SEARCH_EDITOR_EXT: &str = "code-search";
+
+/// `SearchConfiguration`: what a Search editor searches, saved at the top of its file.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct SearchConfig {
+    pub query: String,
+    pub files_to_include: String,
+    pub files_to_exclude: String,
+    pub is_regex: bool,
+    pub is_case_sensitive: bool,
+    pub match_whole_word: bool,
+    pub use_exclude_settings_and_ignore_files: bool,
+    pub context_lines: usize,
+    pub only_open_editors: bool,
+    pub show_includes_excludes: bool,
+}
+
+impl Default for SearchConfig {
+    /// `defaultSearchConfig`.
+    fn default() -> Self {
+        Self {
+            query: String::new(),
+            files_to_include: String::new(),
+            files_to_exclude: String::new(),
+            is_regex: false,
+            is_case_sensitive: false,
+            match_whole_word: false,
+            use_exclude_settings_and_ignore_files: true,
+            context_lines: 0,
+            only_open_editors: false,
+            show_includes_excludes: false,
+        }
+    }
+}
+
+/// `serializeSearchConfiguration`: `# Query: `, then `# Flags: `, `# Including: `,
+/// `# Excluding: ` and `# ContextLines: ` when they say something, each line ended by `\n`. The
+/// query's backslashes and line breaks are escaped.
+pub fn serialize_config(config: &SearchConfig) -> String {
+    let query = config.query.replace('\\', "\\\\").replace('\n', "\\n");
+    let mut lines = vec![format!("# Query: {query}")];
+    if config.is_case_sensitive
+        || config.match_whole_word
+        || config.is_regex
+        || !config.use_exclude_settings_and_ignore_files
+    {
+        let flags: Vec<&str> = [
+            (config.is_case_sensitive, "CaseSensitive"),
+            (config.match_whole_word, "WordMatch"),
+            (config.is_regex, "RegExp"),
+            (config.only_open_editors, "OpenEditors"),
+            (
+                !config.use_exclude_settings_and_ignore_files,
+                "IgnoreExcludeSettings",
+            ),
+        ]
+        .into_iter()
+        .filter_map(|(on, name)| on.then_some(name))
+        .collect();
+        lines.push(format!("# Flags: {}", flags.join(" ")));
+    }
+    if !config.files_to_include.is_empty() {
+        lines.push(format!("# Including: {}", config.files_to_include));
+    }
+    if !config.files_to_exclude.is_empty() {
+        lines.push(format!("# Excluding: {}", config.files_to_exclude));
+    }
+    if config.context_lines != 0 {
+        lines.push(format!("# ContextLines: {}", config.context_lines));
+    }
+    lines.push(String::new());
+    lines.join(LINE_DELIMITER)
+}
+
+/// `unescapeNewlines`: `\\n` is a line break and `\\\\` a backslash; another backslash is an error.
+fn unescape_newlines(text: &str) -> Result<String, String> {
+    let mut out = String::new();
+    let mut chars = text.chars();
+    while let Some(c) = chars.next() {
+        if c != '\\' {
+            out.push(c);
+            continue;
+        }
+        match chars.next() {
+            Some('n') => out.push('\n'),
+            Some('\\') => out.push('\\'),
+            _ => {
+                return Err("All backslashes in Query string must be escaped (\\\\)".to_owned());
+            }
+        }
+    }
+    Ok(out)
+}
+
+/// `extractSearchQueryFromLines`: the settings of the `# Key: value` lines.
+pub fn parse_config(lines: &[&str]) -> Result<SearchConfig, String> {
+    let mut config = SearchConfig::default();
+    for line in lines {
+        // `^# ([^:]*): (.*)$`
+        let Some(rest) = line.strip_prefix("# ") else {
+            continue;
+        };
+        let Some((key, value)) = rest.split_once(": ") else {
+            continue;
+        };
+        match key {
+            "Query" => config.query = unescape_newlines(value)?,
+            "Including" => config.files_to_include = value.to_owned(),
+            "Excluding" => config.files_to_exclude = value.to_owned(),
+            "ContextLines" => config.context_lines = value.trim().parse().unwrap_or(0),
+            "Flags" => {
+                config.is_regex = value.contains("RegExp");
+                config.is_case_sensitive = value.contains("CaseSensitive");
+                config.use_exclude_settings_and_ignore_files =
+                    !value.contains("IgnoreExcludeSettings");
+                config.match_whole_word = value.contains("WordMatch");
+                config.only_open_editors = value.contains("OpenEditors");
+            }
+            _ => {}
+        }
+    }
+    config.show_includes_excludes = !config.files_to_include.is_empty()
+        || !config.files_to_exclude.is_empty()
+        || !config.use_exclude_settings_and_ignore_files;
+    Ok(config)
+}
+
+/// `parseSerializedSearchEditor`: the lines up to the first blank one are the settings, the rest
+/// the results.
+pub fn parse_serialized(text: &str) -> Result<(SearchConfig, String), String> {
+    let mut header = Vec::new();
+    let mut body = Vec::new();
+    let mut in_header = true;
+    for line in text.split('\n') {
+        let line = line.strip_suffix('\r').unwrap_or(line);
+        if in_header {
+            header.push(line);
+            if line.is_empty() {
+                in_header = false;
+            }
+        } else {
+            body.push(line);
+        }
+    }
+    Ok((parse_config(&header)?, body.join("\n")))
+}
+
+/// `suggestFileName`: the query with what is not a word character, space, `-` or `_` as `_`, or
+/// `Search`, and `.code-search`.
+pub fn suggested_file_name(query: &str) -> String {
+    let mut name = String::new();
+    let mut in_run = false;
+    for c in query.chars() {
+        if c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '-') {
+            name.push(c);
+            in_run = false;
+        } else if !in_run {
+            name.push('_');
+            in_run = true;
+        }
+    }
+    if name.is_empty() {
+        name = "Search".to_owned();
+    }
+    format!("{name}.{SEARCH_EDITOR_EXT}")
+}
+
+/// Whether a file is a saved Search editor.
+pub fn is_search_file(path: &Path) -> bool {
+    path.extension().is_some_and(|ext| ext == SEARCH_EDITOR_EXT)
+}
+
 /// A document that is a Search editor: the inputs above its text.
 pub struct SearchEditor {
     pub view: Entity<SearchView>,
@@ -41,6 +214,18 @@ pub struct Serialized {
     pub match_ranges: Vec<Range>,
 }
 
+/// `getName` of a saved Search editor: `Search: ` and the file's name without `.code-search`.
+pub fn saved_editor_name(path: &Path) -> String {
+    let name = path
+        .file_name()
+        .map(|name| name.to_string_lossy().into_owned())
+        .unwrap_or_default();
+    let stem = name
+        .strip_suffix(&format!(".{SEARCH_EDITOR_EXT}"))
+        .unwrap_or(&name);
+    format!("Search: {stem}")
+}
+
 /// `getName`: `Search: ` and the query, cut to 12 characters, or `Search` before a search.
 pub fn editor_name(query: &str) -> String {
     let query = query.trim();
@@ -120,7 +305,9 @@ pub fn serialize_results(
 }
 
 /// `matchesToSearchResultFormat`: a file's name and the lines of its matches, each line once,
-/// `  12: ` before it with the numbers lined up. `first_row` is where the name goes, from 0.
+/// `  12: ` before it with the numbers lined up, and the context lines before each with `  11  `,
+/// a blank line where lines are skipped; context lines after the last match at the end.
+/// `first_row` is where the name goes, from 0.
 fn file_lines(
     file: &crate::search_view::results::FileMatches,
     label: &str,
@@ -133,6 +320,15 @@ fn file_lines(
     };
     let longest = (last.range.end_line + 1).to_string().len();
     text.push(format!("{label}:"));
+    let mut context: Vec<(usize, &str)> = file
+        .context
+        .iter()
+        .map(|(line, text)| (line + 1, text.as_str()))
+        .collect();
+    context.sort_by_key(|(line, _)| *line);
+    context.dedup_by_key(|(line, _)| *line);
+    let mut context = context.into_iter().peekable();
+    let mut last_line: Option<usize> = None;
     let mut rows_of_lines: Vec<(usize, usize)> = Vec::new();
     for found in &file.matches {
         let lines = found.full_preview_lines();
@@ -158,9 +354,21 @@ fn file_lines(
             let row = match rows_of_lines.iter().find(|(line, _)| *line == line_number) {
                 Some(&(_, row)) => row,
                 None => {
+                    while let Some((line, line_text)) =
+                        context.next_if(|(line, _)| *line < line_number)
+                    {
+                        if last_line.is_some_and(|last| line != last + 1) {
+                            text.push(String::new());
+                        }
+                        let number = line.to_string();
+                        let padding = " ".repeat(longest.saturating_sub(number.len()));
+                        text.push(format!("  {padding}{number}  {line_text}"));
+                        last_line = Some(line);
+                    }
                     let row = text.len();
                     rows_of_lines.push((line_number, row));
                     text.push(format!("{prefix}{source}"));
+                    last_line = Some(line_number);
                     row
                 }
             };
@@ -168,6 +376,9 @@ fn file_lines(
             ranges.push(Range::new(row + 1, start + offset, row + 1, end + offset));
         }
     }
+    for (line, line_text) in context {
+        text.push(format!("  {line}  {line_text}"));
+    }
 }
 
 /// Where a line of the results goes: a file, its line from 0 and its column from 0.
@@ -292,28 +503,74 @@ impl Shell {
         doc.search.as_ref().map(|_| doc.id)
     }
 
-    /// A new Search editor in the active group, pinned, the keyboard in its search input.
-    fn open_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> DocId {
-        // `\n` between its lines on every system.
-        let id = self.new_document(None, Loaded::new("", buffer::Eol::Lf), window, cx);
+    /// Makes a document a Search editor, its inputs set as `config` says. The number of context
+    /// lines shows `search.searchEditor.defaultNumberOfContextLines`, or 1.
+    pub(crate) fn attach_search_editor(
+        &mut self,
+        id: DocId,
+        config: Option<&SearchConfig>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Entity<SearchView> {
         let view = cx.new(SearchView::for_editor);
         let events = cx.subscribe_in(&view, window, |shell, view, event, window, cx| {
             shell.search_editor_event(view, event.clone(), window, cx);
         });
+        let shown = self
+            .settings
+            .search
+            .search_editor
+            .context_lines
+            .unwrap_or(1)
+            .to_string();
+        view.update(cx, |view, cx| {
+            view.context_lines
+                .update(cx, |field, cx| field.set_text(&shown, cx));
+            if let Some(config) = config {
+                view.apply_config(config, cx);
+            }
+        });
         if let Some(doc) = self.doc_mut(id) {
-            // Not an `Untitled-N`: that name stays free.
-            doc.untitled = String::new();
             doc.language_id = "search-result";
             doc.search = Some(SearchEditor {
                 view: view.clone(),
-                query: String::new(),
+                query: config
+                    .map(|config| config.query.clone())
+                    .unwrap_or_default(),
                 _events: events,
             });
         }
+        view
+    }
+
+    /// `getOrMakeSearchEditorInput`: a new untitled Search editor in the active group, pinned,
+    /// the keyboard in its search input.
+    fn open_search_editor(
+        &mut self,
+        config: &SearchConfig,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> (DocId, Entity<SearchView>) {
+        // `\n` between its lines on every system.
+        let id = self.new_document(None, Loaded::new("", buffer::Eol::Lf), window, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            // Not an `Untitled-N`: that name stays free.
+            doc.untitled = String::new();
+        }
+        let view = self.attach_search_editor(id, Some(config), window, cx);
         self.open_pinned = Some(true);
         self.add_editor(id, false, window, cx);
         view.update(cx, |view, cx| view.focus_input(false, window, cx));
-        id
+        (id, view)
+    }
+
+    /// `config.contextLines` of a new Search editor: `defaultNumberOfContextLines`, 0 for null.
+    fn default_context_lines(&self) -> usize {
+        self.settings
+            .search
+            .search_editor
+            .context_lines
+            .unwrap_or(0)
     }
 
     /// What a Search editor's inputs told the window.
@@ -391,81 +648,106 @@ impl Shell {
     /// `search.action.openNewEditor`: a new Search editor with the text selected in the editor in
     /// its search input, searched at once with `search.searchOnType`.
     pub fn new_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let seed = self.search_seed(true, window, cx);
-        let id = self.open_search_editor(window, cx);
-        let Some(view) = self
-            .doc(id)
-            .and_then(|doc| doc.search.as_ref())
-            .map(|s| s.view.clone())
-        else {
-            return;
-        };
-        if let Some(seed) = seed.filter(|seed| !seed.is_empty()) {
-            view.update(cx, |view, cx| {
-                view.set_query(&seed, cx);
-                view.focus_input(false, window, cx);
-            });
-            if self.settings.search.search_on_type {
-                self.run_search_in(&view, cx);
+        self.open_new_search_editor(false, window, cx);
+    }
+
+    /// `openNewSearchEditor`; with `reuse` (`search.mode` `reuseEditor`), the Search editor used
+    /// last takes the selected text, or has its query selected.
+    pub(crate) fn open_new_search_editor(
+        &mut self,
+        reuse: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let seed = self
+            .search_seed(true, window, cx)
+            .filter(|seed| !seed.is_empty());
+        let existing = reuse.then(|| self.last_search_editor()).flatten();
+        let view = match existing {
+            Some(id) => {
+                self.activate_editor(id, true, window, cx);
+                let Some(view) = self.doc(id).and_then(|doc| doc.search.as_ref()) else {
+                    return;
+                };
+                let view = view.view.clone();
+                view.update(cx, |view, cx| {
+                    if let Some(seed) = &seed {
+                        view.set_query(seed, cx);
+                    }
+                    view.focus_input(false, window, cx);
+                });
+                view
             }
+            None => {
+                let config = SearchConfig {
+                    context_lines: self.default_context_lines(),
+                    ..SearchConfig::default()
+                };
+                let (_, view) = self.open_search_editor(&config, window, cx);
+                if let Some(seed) = &seed {
+                    view.update(cx, |view, cx| {
+                        view.set_query(seed, cx);
+                        view.focus_input(false, window, cx);
+                    });
+                }
+                view
+            }
+        };
+        if seed.is_some() && self.settings.search.search_on_type {
+            self.run_search_in(&view, cx);
         }
     }
 
-    /// `search.action.openInEditor` (Alt+Enter in the Search view): its results in a new
-    /// Search editor, with its query, toggles and files.
+    /// The Search editor used last: the active group's first, in the order its tabs were used.
+    fn last_search_editor(&self) -> Option<DocId> {
+        let is_search = |id: &DocId| self.doc(*id).is_some_and(|doc| doc.search.is_some());
+        self.editors
+            .mru
+            .iter()
+            .filter_map(|group| self.editors.group(*group))
+            .flat_map(|group| group.model.editors_by_mru().into_iter().copied())
+            .find(is_search)
+            .or_else(|| {
+                self.documents
+                    .iter()
+                    .rev()
+                    .find(|doc| doc.search.is_some())
+                    .map(|doc| doc.id)
+            })
+    }
+
+    /// `search.action.openInEditor` (Alt+Enter in the Search view), `createEditorFromSearchResult`:
+    /// a new Search editor with its query, toggles and files. With context lines
+    /// (`defaultNumberOfContextLines`) it searches again; else it shows the view's results.
     pub fn open_search_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         if !self.search_view.read(cx).has_results {
             return;
         }
+        let source = self.search_view.read(cx);
+        let mut config = source.config(cx);
+        config.show_includes_excludes = !config.files_to_include.is_empty()
+            || !config.files_to_exclude.is_empty()
+            || !config.use_exclude_settings_and_ignore_files;
+        let context_lines = self.default_context_lines();
+        if context_lines > 0 {
+            config.context_lines = context_lines;
+            let (_, view) = self.open_search_editor(&config, window, cx);
+            self.run_search_in(&view, cx);
+            return;
+        }
         let folder = self
             .workspace
             .as_ref()
             .map(|workspace| workspace.folder.clone());
-        let order = self.settings.search.sort_order;
-        let source = self.search_view.read(cx);
         let serialized = serialize_results(
             &source.results,
-            order,
+            self.settings.search.sort_order,
             source.found.limit_hit,
             folder.as_deref(),
         );
-        let query = source.query.read(cx).text();
-        let includes = source.includes.read(cx).text();
-        let excludes = source.excludes.read(cx).text();
-        let toggles = [
-            (SearchToggle::MatchCase, source.match_case),
-            (SearchToggle::WholeWord, source.whole_word),
-            (SearchToggle::Regex, source.is_regex),
-            (SearchToggle::OnlyOpenEditors, source.only_open_editors),
-            (SearchToggle::UseExcludes, !source.use_excludes),
-        ];
-        let show_details = !includes.is_empty() || !excludes.is_empty() || !source.use_excludes;
-        let id = self.open_search_editor(window, cx);
-        let Some(view) = self
-            .doc(id)
-            .and_then(|doc| doc.search.as_ref())
-            .map(|s| s.view.clone())
-        else {
-            return;
-        };
-        view.update(cx, |view, cx| {
-            for (toggle, on) in toggles {
-                if on {
-                    view.flip(toggle);
-                }
-            }
-            view.set_input(SearchInput::Query, &query, cx);
-            view.set_input(SearchInput::Includes, &includes, cx);
-            view.set_input(SearchInput::Excludes, &excludes, cx);
-            view.toggle_query_details(Some(show_details), cx);
-            // Its text is the search that was run: typing it in searched nothing again.
-            view.mark_run(cx);
-            view.focus_input(false, window, cx);
-        });
+        config.context_lines = 0;
+        let (id, _) = self.open_search_editor(&config, window, cx);
         self.show_search_results(id, &serialized, cx);
-        if let Some(search) = self.doc_mut(id).and_then(|doc| doc.search.as_mut()) {
-            search.query = query;
-        }
         cx.notify();
     }
 
@@ -509,14 +791,20 @@ impl Shell {
         }
     }
 
-    /// A double click in a Search editor's text: the cursor goes where it was, and from there
-    /// to the match.
+    /// A double click in a Search editor's text, as `search.searchEditor.doubleClickBehaviour`
+    /// says: the cursor goes where it was, and from there to the match, here or to the side;
+    /// `selectWord` leaves the word the editor selected.
     pub(crate) fn search_result_double_clicked(
         &mut self,
         pointer: gpui::Point<gpui::Pixels>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let side = match self.settings.search.search_editor.double_click {
+            SearchEditorDoubleClick::SelectWord => return,
+            SearchEditorDoubleClick::GoToLocation => false,
+            SearchEditorDoubleClick::OpenLocationToSide => true,
+        };
         let Some(view) = self.active_view() else {
             return;
         };
@@ -527,13 +815,38 @@ impl Shell {
             view.editor
                 .set_selections(&[Selection::new(place.at, place.at)]);
         });
-        self.go_to_search_result(window, cx);
+        self.go_to_search_result_in(side, window, cx);
+    }
+
+    /// `toggleSearchEditorContextLines` (Alt+L), `increaseSearchEditorContextLines` (Alt+=) and
+    /// `decreaseSearchEditorContextLines` (Alt+-): each searches again.
+    pub fn toggle_search_editor_context_lines(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_search_editor(SearchToggle::ContextLines, cx);
+    }
+
+    pub fn increase_search_editor_context_lines(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.modify_search_editor_context_lines(true, cx);
+    }
+
+    pub fn decrease_search_editor_context_lines(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.modify_search_editor_context_lines(false, cx);
+    }
+
+    fn modify_search_editor_context_lines(&mut self, increase: bool, cx: &mut Context<Self>) {
+        if let Some(view) = self.active_search_inputs() {
+            view.update(cx, |view, cx| view.modify_context_lines(increase, cx));
+            self.run_search_in(&view, cx);
+        }
     }
 
     /// `editor.action.revealDefinition` (F12) and a double click in a Search editor's text
     /// (`search.searchEditor.doubleClickBehaviour` `goToLocation`): the match under the cursor
     /// opens in its file, the cursor on the same character.
     pub fn go_to_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.go_to_search_result_in(false, window, cx);
+    }
+
+    fn go_to_search_result_in(&mut self, side: bool, window: &mut Window, cx: &mut Context<Self>) {
         if self.active_search_editor().is_none() {
             return;
         }
@@ -558,7 +871,7 @@ impl Shell {
         let path = resolve_label(&location.label, folder.as_deref());
         let at = Position::new(location.line + 1, location.column + 1);
         let selection = Selection::new(at, at);
-        self.open_file_selecting(path, Some(selection), true, false, true, window, cx);
+        self.open_file_selecting(path, Some(selection), true, side, true, window, cx);
     }
 }
 
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index 3d14f0d..a84aa6c 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -78,6 +78,10 @@ const EDITOR_WIDGET_TOP: f32 = 6.0;
 const EDITOR_WIDGET_RIGHT: f32 = 12.0;
 const EDITOR_WIDGET_BOTTOM: f32 = 12.0;
 const EDITOR_WIDGET_LEFT: f32 = 19.0;
+/// `.search-editor .search-widget .context-lines-input`: 5 px left, 2 px right, at most 50 px.
+const CONTEXT_INPUT_LEFT: f32 = 5.0;
+const CONTEXT_INPUT_RIGHT: f32 = 2.0;
+const CONTEXT_INPUT_WIDTH: f32 = 50.0;
 /// `.search-editor .message`: 7 px in.
 const EDITOR_MESSAGE_LEFT: f32 = 7.0;
 
@@ -107,6 +111,8 @@ pub enum SearchToggle {
     PreserveCase,
     OnlyOpenEditors,
     UseExcludes,
+    /// A Search editor's `Toggle Context Lines`.
+    ContextLines,
 }
 
 /// Which input has the keyboard.
@@ -168,6 +174,9 @@ pub struct SearchView {
     /// The inputs of a Search editor (`SearchWidget` with `_hideReplaceToggle`): no title, no
     /// replace input and no results, which the editor below shows.
     pub in_editor: bool,
+    /// A Search editor's lines around each match: the toggle, and how many.
+    pub context_shown: bool,
+    pub context_lines: Entity<TextField>,
 }
 
 impl EventEmitter<SearchViewEvent> for SearchView {}
@@ -208,6 +217,23 @@ impl SearchView {
             "patternExclusionsInputBoxFocus",
             SearchViewEvent::QueryChanged,
         );
+        let context_lines = cx.new(|cx| TextField::new("", "contextLinesInputBoxFocus", cx));
+        cx.subscribe(&context_lines, |view, field, change: &FieldEvent, cx| {
+            if !matches!(change, FieldEvent::Changed) {
+                return;
+            }
+            // `onDidChange`: a number shows the context, and a negative one is 0.
+            let text = field.read(cx).text();
+            if text.contains('-') {
+                field.update(cx, |field, cx| field.set_text("0", cx));
+            }
+            if text != "0" {
+                view.context_shown = true;
+            }
+            cx.emit(SearchViewEvent::Submit);
+            cx.notify();
+        })
+        .detach();
         Self {
             focus: cx.focus_handle(),
             query,
@@ -239,6 +265,8 @@ impl SearchView {
             last_replace: None,
             replace_message: None,
             in_editor: false,
+            context_shown: false,
+            context_lines,
         }
     }
 
@@ -332,10 +360,11 @@ impl SearchView {
     fn query_key(&self, cx: &App) -> String {
         let text = |field: &Entity<TextField>| field.read(cx).text();
         format!(
-            "{}\0{}\0{}\0{:?}",
+            "{}\0{}\0{}\0{}\0{:?}",
             text(&self.query),
             text(&self.includes),
             text(&self.excludes),
+            self.context_line_count(cx),
             (
                 self.match_case,
                 self.whole_word,
@@ -379,6 +408,7 @@ impl SearchView {
     /// Sets a toggle without searching again.
     pub fn flip(&mut self, toggle: SearchToggle) {
         let flag = match toggle {
+            SearchToggle::ContextLines => &mut self.context_shown,
             SearchToggle::MatchCase => &mut self.match_case,
             SearchToggle::WholeWord => &mut self.whole_word,
             SearchToggle::Regex => &mut self.is_regex,
@@ -389,6 +419,87 @@ impl SearchView {
         *flag = !*flag;
     }
 
+    /// `readConfigFromWidget`.
+    pub fn config(&self, cx: &App) -> crate::search_editor::SearchConfig {
+        crate::search_editor::SearchConfig {
+            query: self.query.read(cx).text(),
+            files_to_include: self.includes.read(cx).text(),
+            files_to_exclude: self.excludes.read(cx).text(),
+            is_regex: self.is_regex,
+            is_case_sensitive: self.match_case,
+            match_whole_word: self.whole_word,
+            use_exclude_settings_and_ignore_files: self.use_excludes,
+            context_lines: self.context_line_count(cx),
+            only_open_editors: self.only_open_editors,
+            show_includes_excludes: self.details_shown,
+        }
+    }
+
+    /// `setSearchConfig`: the inputs and toggles say what the settings say; nothing is searched.
+    pub fn apply_config(
+        &mut self,
+        config: &crate::search_editor::SearchConfig,
+        cx: &mut Context<Self>,
+    ) {
+        self.match_case = config.is_case_sensitive;
+        self.whole_word = config.match_whole_word;
+        self.is_regex = config.is_regex;
+        self.use_excludes = config.use_exclude_settings_and_ignore_files;
+        self.only_open_editors = config.only_open_editors;
+        for (field, text) in [
+            (&self.query, &config.query),
+            (&self.includes, &config.files_to_include),
+            (&self.excludes, &config.files_to_exclude),
+        ] {
+            field.update(cx, |field, cx| field.set_text(text, cx));
+        }
+        self.set_context_lines(config.context_lines, cx);
+        self.details_shown = config.show_includes_excludes;
+        self.mark_run(cx);
+        cx.notify();
+    }
+
+    /// `getContextLines`: how many lines around each match, 0 while the toggle is off.
+    pub fn context_line_count(&self, cx: &App) -> usize {
+        if !self.context_shown {
+            return 0;
+        }
+        self.context_lines
+            .read(cx)
+            .text()
+            .trim()
+            .parse()
+            .unwrap_or(0)
+    }
+
+    /// `setContextLines`: 0 turns the toggle off and keeps the number.
+    pub fn set_context_lines(&mut self, lines: usize, cx: &mut Context<Self>) {
+        self.context_shown = lines != 0;
+        if lines != 0 {
+            let text = lines.to_string();
+            self.context_lines
+                .update(cx, |field, cx| field.set_text(&text, cx));
+        }
+        cx.notify();
+    }
+
+    /// `modifyContextLines` (Alt+= and Alt+-): one more or one fewer; 0 turns the toggle off.
+    pub fn modify_context_lines(&mut self, increase: bool, cx: &mut Context<Self>) {
+        let current: i64 = self
+            .context_lines
+            .read(cx)
+            .text()
+            .trim()
+            .parse()
+            .unwrap_or(0);
+        let modified = current + if increase { 1 } else { -1 };
+        self.context_shown = modified != 0;
+        let text = modified.to_string();
+        self.context_lines
+            .update(cx, |field, cx| field.set_text(&text, cx));
+        cx.notify();
+    }
+
     /// What the inputs hold is what was searched last: typing back to it searches nothing.
     pub fn mark_run(&mut self, cx: &mut Context<Self>) {
         self.last_run = Some(self.query_key(cx));
@@ -718,6 +829,40 @@ impl SearchView {
         .when(self.query_error.is_some(), |input| {
             input.border_color(rgba(colors.input_error_border))
         });
+        // A Search editor's search input has the number of context lines and its toggle after it.
+        let query = if in_editor {
+            let context_focused = focused(&self.context_lines);
+            let toggle = self.toggle_element(
+                "search-context-lines-toggle",
+                SearchToggle::ContextLines,
+                self.context_shown,
+                shape(icons::LIST, color(self.context_shown)),
+                &colors,
+                cx,
+            );
+            div()
+                .flex()
+                .flex_row()
+                .items_center()
+                .child(query.flex_1().min_w(px(0.0)))
+                .child(
+                    input_box(
+                        "search-context-lines",
+                        &self.context_lines,
+                        INPUT_HEIGHT,
+                        Vec::new(),
+                        context_focused,
+                        &colors,
+                    )
+                    .flex_none()
+                    .w(px(CONTEXT_INPUT_WIDTH))
+                    .ml(px(CONTEXT_INPUT_LEFT))
+                    .mr(px(CONTEXT_INPUT_RIGHT)),
+                )
+                .child(toggle)
+        } else {
+            query
+        };
         let chevron = if self.replace_shown {
             icons::CHEVRON_DOWN
         } else {
@@ -1170,7 +1315,17 @@ impl Shell {
     }
 
     /// `workbench.action.findInFiles` (Ctrl+Shift+F).
+    /// With `search.mode` `newEditor` or `reuseEditor` it searches in a Search editor instead.
     pub fn find_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        match self.settings.search.mode {
+            settings::SearchMode::View => {}
+            settings::SearchMode::NewEditor => {
+                return self.open_new_search_editor(false, window, cx);
+            }
+            settings::SearchMode::ReuseEditor => {
+                return self.open_new_search_editor(true, window, cx);
+            }
+        }
         self.find_or_replace_in_files(false, window, cx);
     }
 
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index a9f7e13..7614457 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -206,6 +206,9 @@ pub struct FileMatches {
     pub matches: Vec<ResultMatch>,
     /// When the file changed last, for `search.sortOrder` `modified`.
     pub modified: Option<SystemTime>,
+    /// `context`: the lines around the matches (from 0) that are no match's, for a Search
+    /// editor.
+    pub context: Vec<(usize, String)>,
 }
 
 impl FileMatches {
@@ -314,11 +317,17 @@ impl SearchResults {
         if matches.is_empty() {
             return;
         }
+        let context: Vec<(usize, String)> = result
+            .context
+            .iter()
+            .map(|line| (line.line, line.text.clone()))
+            .collect();
         matches.sort_by(|a, b| compare_ranges(&a.range, &b.range));
         match self.by_path.get(&result.path) {
             Some(&at) => {
                 let file = &mut self.files[at];
                 file.matches.extend(matches);
+                file.context.extend(context);
                 file.matches
                     .sort_by(|a, b| compare_ranges(&a.range, &b.range));
             }
@@ -328,6 +337,7 @@ impl SearchResults {
                     path: result.path,
                     matches,
                     modified: None,
+                    context,
                 });
             }
         }
@@ -748,6 +758,7 @@ mod tests {
             path: PathBuf::from("/folder/file.txt"),
             matches: Vec::new(),
             modified: None,
+            context: Vec::new(),
         };
         assert_eq!(file.name(), "file.txt");
     }
@@ -797,6 +808,7 @@ mod tests {
             path: PathBuf::from(path),
             matches: Vec::new(),
             modified: None,
+            context: Vec::new(),
         }
     }
 
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index 7cd13b3..1286fa5 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -148,6 +148,7 @@ impl Shell {
         search.max_results = options.max_results;
         if in_editor {
             search.preview = EDITOR_PREVIEW;
+            search.context_lines = view.context_line_count(cx);
         }
         let open = self.open_texts(cx);
         let empty = search.query.pattern.is_empty();
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui -p theme -p settings`.
Expect: PASS: 19 `search_editor` tests, 640 `ui` tests.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): a Search editor shows context lines and is saved to and opened from a .code-search file
```

---

### Task 14: % in quick access searches the files' text and opens a match

Commits on `wip/p24-plan`: `fa58339` (test(ui): % in quick access searches the files' text and opens a match) and `7eb2f36` (feat(ui): % in quick access searches the files' text and opens a match).

**Files:**
- Create: `crates/ui/src/quick_text_search.rs`, `crates/ui/src/quick_text_search/tests.rs`
- Modify: `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/quick_pick.rs`, `crates/ui/src/search_view/run.rs`
- Test: `crates/ui/src/quick_access/providers.rs`, `crates/ui/src/quick_text_search/tests.rs`

**Interfaces:**
- Consumes: P23's quick access (`Provider`, `PROVIDERS`, `Access`, `QuickItem`, `QuickButton`); Task 3's `search_text`; Task 6's `SearchResults` and `ResultMatch::preview`; Task 9's `open_texts` and `run_search`.
- Produces: in `crates/ui/src/quick_pick.rs`: `QuickItem::with_header()`; in `crates/ui/src/quick_text_search.rs`: `const PREFIX`, `const MAX_FILES_SHOWN`, `const MAX_RESULTS_PER_FILE`, `enum TextRow`, `struct TextAccess`, `struct RunningTextSearch`, `text_rows()`, `Shell::quick_text_search()`, `Shell::text_search_changed()`, `Shell::text_search_accepted()`, `Shell::text_search_button()`; in `crates/ui/src/search_view/run.rs`: `Shell::open_texts()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index d25165e..2f6d6d6 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -31,6 +31,7 @@ mod panel;
 mod parts;
 mod quick_access;
 mod quick_pick;
+mod quick_text_search;
 mod sashes;
 mod scroll_test;
 mod search_editor;
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index 2f3750e..bffc1b5 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -251,6 +251,7 @@ mod tests {
         assert_eq!(provider("edt mru "), Some(Provider::AllEditorsByUse));
         assert_eq!(provider("edt"), Some(Provider::Files));
         assert_eq!(provider("view "), Some(Provider::Views));
+        assert_eq!(provider("%fn main"), Some(Provider::TextSearch));
         assert_eq!(provider(""), Some(Provider::Files));
         assert_eq!(provider("main.rs:12"), Some(Provider::Files));
     }
diff --git a/crates/ui/src/quick_text_search.rs b/crates/ui/src/quick_text_search.rs
new file mode 100644
index 0000000..5fc9a1a
--- /dev/null
+++ b/crates/ui/src/quick_text_search.rs
@@ -0,0 +1,5 @@
+//! `%` in quick access: text searched for across the folder's files, as VS Code 1.150.0's
+//! `textSearchQuickAccess.ts`.
+
+#[cfg(test)]
+mod tests;
diff --git a/crates/ui/src/quick_text_search/tests.rs b/crates/ui/src/quick_text_search/tests.rs
new file mode 100644
index 0000000..039f44d
--- /dev/null
+++ b/crates/ui/src/quick_text_search/tests.rs
@@ -0,0 +1,211 @@
+//! Tests for `%` in quick access.
+
+use std::fs;
+use std::path::Path;
+
+use gpui::{Entity, TestAppContext, VisualTestContext};
+use search::{FileResult, RangeLocation, TextSearchMatch};
+use settings::SearchSortOrder;
+
+use super::*;
+use crate::quick_pick::{QuickEvent, QuickPick};
+use crate::search_view::run::tests::{found, setup, start, view};
+
+/// A file with `hello` at the start of each of `lines` lines.
+fn file(path: &str, lines: usize) -> FileResult {
+    FileResult {
+        path: PathBuf::from(path),
+        matches: (0..lines)
+            .map(|line| TextSearchMatch {
+                preview_text: "    hello there".to_owned(),
+                ranges: vec![RangeLocation {
+                    source: TextRange::new(line, 4, line, 9),
+                    preview: TextRange::new(0, 4, 0, 9),
+                }],
+            })
+            .collect(),
+        context: Vec::new(),
+    }
+}
+
+#[test]
+fn at_most_thirty_files_of_ten_matches_show() {
+    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
+    for n in 0..31 {
+        results.add(file(&format!("/w/f{n:02}.txt"), 1));
+    }
+    results.add(file("/w/src/z.rs", 11));
+    let rows = text_rows(
+        &results,
+        SearchSortOrder::Default,
+        Some(Path::new("/w/src/z.rs")),
+    );
+    // The active editor's file first, with ten of its matches and More.
+    let (header, kind) = &rows[0];
+    assert!(header.header);
+    assert_eq!(
+        (header.label.as_str(), header.description.as_deref()),
+        ("z.rs", Some("src"))
+    );
+    assert_eq!(*kind, TextRow::File(PathBuf::from("/w/src/z.rs")));
+    assert_eq!(
+        rows[10].1,
+        TextRow::Match(PathBuf::from("/w/src/z.rs"), TextRange::new(9, 4, 9, 9))
+    );
+    assert_eq!(rows[11].0.label, "More");
+    assert_eq!(rows[11].1, TextRow::More);
+    // 29 more files, then See More Files.
+    let headers = rows.iter().filter(|(item, _)| item.header).count();
+    assert_eq!(headers, MAX_FILES_SHOWN);
+    let (last, kind) = rows.last().unwrap();
+    assert_eq!(
+        (last.label.as_str(), kind),
+        ("See More Files", &TextRow::More)
+    );
+    // The line trimmed, the match highlighted.
+    let (row, _) = &rows[1];
+    assert_eq!(row.label, "hello there");
+    assert_eq!(row.highlights, vec![std::ops::Range { start: 0, end: 5 }]);
+}
+
+fn pick(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<QuickPick> {
+    cx.update(|_, cx| shell.read(cx).quick_input.as_ref().unwrap().pick.clone())
+}
+
+fn labels(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+    let pick = pick(shell, cx);
+    cx.update(|_, cx| {
+        let pick = pick.read(cx);
+        pick.shown_labels().into_iter().map(str::to_owned).collect()
+    })
+}
+
+fn type_in_quick_access(shell: &Entity<Shell>, value: &str, cx: &mut VisualTestContext) {
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_access(value, window, cx)));
+    cx.run_until_parked();
+}
+
+/// The active editor's file and its selection, from 1.
+fn selected(
+    shell: &Entity<Shell>,
+    cx: &mut VisualTestContext,
+) -> (String, (usize, usize, usize, usize)) {
+    cx.update(|_, cx| {
+        let doc = shell.read(cx).active_doc().unwrap();
+        let name = doc
+            .path
+            .as_ref()
+            .unwrap()
+            .file_name()
+            .unwrap()
+            .to_string_lossy()
+            .into_owned();
+        let range = doc.view.read(cx).editor.primary().range();
+        (
+            name,
+            (
+                range.start.line,
+                range.start.column,
+                range.end.line,
+                range.end.column,
+            ),
+        )
+    })
+}
+
+#[gpui::test]
+fn percent_searches_the_files_and_enter_opens_a_match(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    type_in_quick_access(&shell, "%", cx);
+    assert_eq!(
+        labels(&shell, cx),
+        ["Enter a term to search for across your files."]
+    );
+    cx.simulate_input("again");
+    cx.run_until_parked();
+    assert_eq!(labels(&shell, cx), ["a.txt", "hello again"]);
+    // The keyboard passes over the file's header to its match.
+    let pick = pick(&shell, cx);
+    assert_eq!(cx.update(|_, cx| pick.read(cx).active_item()), Some(1));
+    cx.simulate_keystrokes("enter");
+    cx.run_until_parked();
+    assert!(cx.update(|_, cx| shell.read(cx).quick_input.is_none()));
+    assert_eq!(selected(&shell, cx), ("a.txt".to_owned(), (2, 7, 2, 12)));
+}
+
+#[gpui::test]
+fn the_arrows_skip_the_headers(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    type_in_quick_access(&shell, "%hello", cx);
+    let shown = labels(&shell, cx);
+    assert_eq!(shown.len(), 7, "{shown:?}");
+    let pick = pick(&shell, cx);
+    let active = |cx: &mut VisualTestContext| cx.update(|_, cx| pick.read(cx).active_item());
+    let headers: Vec<usize> = cx.update(|_, cx| {
+        let pick = pick.read(cx);
+        (0..pick.items().len())
+            .filter(|&i| pick.items()[i].header)
+            .collect()
+    });
+    assert_eq!(headers.len(), 3);
+    for _ in 0..8 {
+        cx.simulate_keystrokes("down");
+        let row = active(cx).unwrap();
+        assert!(!headers.contains(&row), "{row} is a header");
+    }
+    cx.simulate_keystrokes("up up up");
+    assert!(!headers.contains(&active(cx).unwrap()));
+}
+
+#[gpui::test]
+fn nothing_found_says_so(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    type_in_quick_access(&shell, "%nowhere", cx);
+    assert_eq!(labels(&shell, cx), ["No matching results"]);
+}
+
+#[gpui::test]
+fn the_buttons_open_the_file_or_move_to_the_search_view(cx: &mut TestAppContext) {
+    let setup = setup();
+    let (shell, cx) = start(cx, &setup);
+    type_in_quick_access(&shell, "%again", cx);
+    let pick = pick(&shell, cx);
+    // The header's Open File.
+    cx.update(|_, cx| pick.update(cx, |_, cx| cx.emit(QuickEvent::Button(0, 0))));
+    cx.run_until_parked();
+    assert_eq!(selected(&shell, cx), ("a.txt".to_owned(), (1, 1, 1, 1)));
+    // A match's Open in Search View: the view searches for the text.
+    type_in_quick_access(&shell, "%hello", cx);
+    let pick = self::pick(&shell, cx);
+    cx.update(|_, cx| pick.update(cx, |_, cx| cx.emit(QuickEvent::Button(1, 0))));
+    cx.run_until_parked();
+    assert!(cx.update(|_, cx| shell.read(cx).quick_input.is_none()));
+    let query = view(&shell, cx, |view, cx| view.query.read(cx).text());
+    assert_eq!(query, "hello");
+    assert_eq!(found(&shell, cx), (3, 4));
+}
+
+#[gpui::test]
+fn quick_search_starts_with_the_selected_text_and_help_lists_it(cx: &mut TestAppContext) {
+    let setup = setup();
+    fs::write(setup.project.path().join("c.txt"), "world\n").unwrap();
+    let (shell, cx) = start(cx, &setup);
+    let path = setup.project.path().join("c.txt");
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path, window, cx)));
+    cx.run_until_parked();
+    cx.simulate_keystrokes("shift-end");
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_text_search(window, cx)));
+    cx.run_until_parked();
+    let pick = pick(&shell, cx);
+    assert_eq!(cx.update(|_, cx| pick.read(cx).text(cx)), "%world");
+    assert_eq!(
+        labels(&shell, cx),
+        ["c.txt", "world", "a.txt", "hello world"]
+    );
+    type_in_quick_access(&shell, "?", cx);
+    let help = labels(&shell, cx);
+    assert!(help.iter().any(|label| label == "%"), "{help:?}");
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib quick_`.
Expect: does not compile: 21 errors, such as "cannot find function `text_rows`", "cannot find type `TextRow`", "no variant named `TextSearch` found for enum `providers::Provider`" and "no field `header` on type `quick_pick::QuickItem`".

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 27844b5..8a20117 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -696,6 +696,12 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Find in Files",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "workbench.action.quickTextSearch",
+        category: Some("Search"),
+        title: "Quick Search",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.replaceInFiles",
         category: Some("Search"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 6ef944e..914b852 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -878,6 +878,11 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.quickOpen",
         Command::Window(Shell::quick_open),
     ),
+    // `quick_text_search.rs`.
+    (
+        "workbench.action.quickTextSearch",
+        Command::Window(Shell::quick_text_search),
+    ),
     // `goto_line.rs`.
     (
         "workbench.action.gotoLine",
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 913da86..2b35c9f 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -18,6 +18,7 @@ use crate::goto_line::ViewState;
 use crate::keymap;
 use crate::open_recent::Recent;
 use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
+use crate::quick_text_search::TextAccess;
 use crate::shell::Shell;
 use providers::{Provider, help_rows, provider_for};
 
@@ -39,6 +40,8 @@ pub struct Access {
     pub commands: Vec<&'static str>,
     /// An editor provider's group and editor of each row.
     pub editors: Vec<(GroupId, DocId)>,
+    /// `%`'s search and rows.
+    pub text: Box<TextAccess>,
 }
 
 /// What the open pick is for.
@@ -155,6 +158,11 @@ impl Shell {
                             self.view_accepted(index, window, cx);
                         }
                     }
+                    Some(Provider::TextSearch) => {
+                        if let Some(index) = index {
+                            self.text_search_accepted(index, accept, window, cx);
+                        }
+                    }
                     Some(Provider::Help) => {
                         if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
                             self.quick_access(row.prefix, window, cx);
@@ -182,6 +190,12 @@ impl Shell {
                 let item = *item;
                 self.go_to_symbol_accepted(item, Accept::default(), true, window, cx);
             }
+            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
+                if access.provider == Some(Provider::TextSearch) =>
+            {
+                let item = *item;
+                self.text_search_button(item, window, cx);
+            }
             (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
                 if access.provider == Some(Provider::Commands) =>
             {
@@ -326,6 +340,7 @@ impl Shell {
             access.symbols = None;
             access.symbol_rows.clear();
             access.symbols_task = None;
+            *access.text = TextAccess::default();
             self.take_back_access_preview(&old, cx);
             pick.update(cx, |pick, cx| {
                 pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
@@ -364,6 +379,7 @@ impl Shell {
             Some(Provider::Symbols) => self.go_to_symbol_changed(rest, false, cx),
             Some(Provider::Commands) => self.commands_changed(rest, cx),
             Some(Provider::Views) => self.views_changed(rest, cx),
+            Some(Provider::TextSearch) => self.text_search_changed(rest, cx),
             Some(Provider::Help) => {
                 // `?:` is `:`: typing a provider's prefix after `?` goes to it.
                 if let Some(other) = provider_for(rest)
diff --git a/crates/ui/src/quick_access/providers.rs b/crates/ui/src/quick_access/providers.rs
index bffc1b5..8b06989 100644
--- a/crates/ui/src/quick_access/providers.rs
+++ b/crates/ui/src/quick_access/providers.rs
@@ -25,6 +25,8 @@ pub enum Provider {
     AllEditorsByUse,
     /// `view `: the views.
     Views,
+    /// `%`: text in the folder's files.
+    TextSearch,
 }
 
 impl Provider {
@@ -178,6 +180,18 @@ pub const PROVIDERS: &[Registration] = &[
         filters: false,
         context_keys: &["inQuickOpen"],
     },
+    Registration {
+        provider: Provider::TextSearch,
+        prefix: "%",
+        placeholder: "Search for text in your workspace files.",
+        help: &[HelpEntry {
+            prefix: None,
+            description: "Search for Text",
+            command: Some("workbench.action.quickTextSearch"),
+        }],
+        filters: false,
+        context_keys: &["inQuickOpen", "inTextSearchPicker"],
+    },
 ];
 
 /// `getQuickAccessProvider`: the provider for the text in the box.
diff --git a/crates/ui/src/quick_pick.rs b/crates/ui/src/quick_pick.rs
index 4451458..acc928e 100644
--- a/crates/ui/src/quick_pick.rs
+++ b/crates/ui/src/quick_pick.rs
@@ -76,6 +76,9 @@ pub struct QuickItem {
     pub buttons: Vec<QuickButton>,
     /// The keys of the row's command, as `Ctrl+K Ctrl+O`.
     pub keys: Option<String>,
+    /// A separator with buttons, drawn as a row of its own that the keyboard passes over
+    /// (`QuickPickSeparatorElement`): its label and description dim, a line above it.
+    pub header: bool,
 }
 
 impl QuickItem {
@@ -110,6 +113,12 @@ impl QuickItem {
         self.separator = Some(separator.into());
         self
     }
+
+    /// A row of its own over the items that follow, as a separator with buttons.
+    pub fn with_header(mut self) -> Self {
+        self.header = true;
+        self
+    }
 }
 
 /// How a row was accepted: in the background, by Right at the end of the box, keeps the pick
@@ -365,7 +374,10 @@ impl QuickPick {
 
     /// The item with the keyboard, in the list given.
     pub fn active_item(&self) -> Option<usize> {
-        self.shown.get(self.active).map(|shown| shown.index)
+        self.shown
+            .get(self.active)
+            .filter(|shown| !self.items[shown.index].header)
+            .map(|shown| shown.index)
     }
 
     /// `QuickInputList.filter`: the text, trimmed, matches labels, and descriptions with
@@ -419,6 +431,35 @@ impl QuickPick {
         self.active = 0;
         self.scroll = 0;
         self.wheel_rest = 0.0;
+        self.settle(true);
+    }
+
+    /// Whether the keyboard can be on a row: not on a header.
+    fn selectable(&self, row: usize) -> bool {
+        self.shown
+            .get(row)
+            .is_some_and(|shown| !self.items[shown.index].header)
+    }
+
+    /// The keyboard off a header: on to the next row that is not one, or back to the one before.
+    fn settle(&mut self, forward: bool) {
+        if self.selectable(self.active) {
+            return;
+        }
+        let count = self.shown.len();
+        let found = if forward {
+            (self.active..count)
+                .chain(0..self.active)
+                .find(|&row| self.selectable(row))
+        } else {
+            (0..=self.active.min(count.saturating_sub(1)))
+                .rev()
+                .chain((self.active..count).rev())
+                .find(|&row| self.selectable(row))
+        };
+        if let Some(row) = found {
+            self.active = row;
+        }
     }
 
     /// Whether the rows are in the order given: nothing filters them.
@@ -539,6 +580,9 @@ impl QuickPick {
             }
             _ => return false,
         };
+        // Off a header, the way the keyboard went.
+        let back = id.contains("revious") || id == "quickInput.last";
+        self.settle(!back);
         self.scroll_to_active();
         cx.emit(QuickEvent::Active(self.active_item()));
         cx.notify();
@@ -653,16 +697,104 @@ impl QuickPick {
             .children(parts)
     }
 
+    /// A button at the right of a row, shown on the row with the keyboard and the one under the
+    /// mouse.
+    fn button(
+        &self,
+        row: usize,
+        button: usize,
+        action: &QuickButton,
+        shown: bool,
+        colors: &Colors,
+        cx: &mut Context<Self>,
+    ) -> AnyElement {
+        let index = self.shown[row].index;
+        let hover_group: SharedString = format!("quick-input-row-{row}").into();
+        div()
+            .id(("quick-input-button", row * 16 + button))
+            .debug_selector(move || format!("quick-input-button-{row}-{button}"))
+            .flex_none()
+            .p(px(2.0))
+            .rounded(px(4.0))
+            .when(!shown && !action.always_visible, |button| {
+                button
+                    .invisible()
+                    .group_hover(hover_group, |style| style.visible())
+            })
+            .hover(|style| style.bg(rgba(colors.toolbar_hover)))
+            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
+            .on_click(cx.listener(move |_, _, _, cx| {
+                cx.stop_propagation();
+                cx.emit(QuickEvent::Button(index, button));
+            }))
+            .child(
+                svg()
+                    .data(action.icon.as_bytes())
+                    .size(px(ICON_SIZE))
+                    .text_color(rgba(colors.icon)),
+            )
+            .into_any_element()
+    }
+
+    /// `QuickPickSeparatorElementRenderer`: a header's label and description, dim, with a line
+    /// above it but on the first row, and its buttons; the keyboard never rests on it.
+    fn header_row(&self, row: usize, colors: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
+        let item = &self.items[self.shown[row].index];
+        let hover_group: SharedString = format!("quick-input-row-{row}").into();
+        let buttons: Vec<_> = item
+            .buttons
+            .iter()
+            .enumerate()
+            .map(|(button, action)| self.button(row, button, action, false, colors, cx))
+            .collect();
+        div()
+            .id(("quick-input-row", row))
+            .debug_selector(move || format!("quick-input-header-{row}"))
+            .group(hover_group)
+            .h(px(ROW_HEIGHT))
+            .flex_none()
+            .flex()
+            .flex_row()
+            .items_center()
+            .gap(px(6.0))
+            .px(px(6.0))
+            .text_color(rgba(colors.description_fg))
+            .child(
+                div()
+                    .flex()
+                    .flex_row()
+                    .items_center()
+                    .gap(px(6.0))
+                    .min_w_0()
+                    .overflow_hidden()
+                    .whitespace_nowrap()
+                    .child(div().flex_none().child(item.label.clone()))
+                    .children(item.description.clone().map(|description| {
+                        div()
+                            .opacity(0.7)
+                            .overflow_hidden()
+                            .text_ellipsis()
+                            .child(description)
+                    })),
+            )
+            .child(div().flex_1())
+            .children(buttons)
+            .when_line(row > 0, colors.picker_group_border)
+    }
+
     fn row(
         &self,
         row: usize,
         colors: &Colors,
         window: &Window,
         cx: &mut Context<Self>,
-    ) -> impl IntoElement {
+    ) -> AnyElement {
         let shown = &self.shown[row];
         let index = shown.index;
         let item = &self.items[index];
+        if item.header {
+            return self.header_row(row, colors, cx).into_any_element();
+        }
         let active = row == self.active;
         // The groups show only in the order given, as VS Code's do.
         let separator = if self.grouped() {
@@ -677,31 +809,12 @@ impl QuickPick {
             (0, colors.quick_input_fg)
         };
         let hover_group: SharedString = format!("quick-input-row-{row}").into();
-        let buttons = item.buttons.iter().enumerate().map(|(button, action)| {
-            div()
-                .id(("quick-input-button", row * 16 + button))
-                .debug_selector(move || format!("quick-input-button-{row}-{button}"))
-                .flex_none()
-                .p(px(2.0))
-                .rounded(px(4.0))
-                .when(!active && !action.always_visible, |button| {
-                    button
-                        .invisible()
-                        .group_hover(hover_group.clone(), |style| style.visible())
-                })
-                .hover(|style| style.bg(rgba(colors.toolbar_hover)))
-                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
-                .on_click(cx.listener(move |_, _, _, cx| {
-                    cx.stop_propagation();
-                    cx.emit(QuickEvent::Button(index, button));
-                }))
-                .child(
-                    svg()
-                        .data(action.icon.as_bytes())
-                        .size(px(ICON_SIZE))
-                        .text_color(rgba(colors.icon)),
-                )
-        });
+        let buttons: Vec<_> = item
+            .buttons
+            .iter()
+            .enumerate()
+            .map(|(button, action)| self.button(row, button, action, active, colors, cx))
+            .collect();
         div()
             .id(("quick-input-row", row))
             .debug_selector(move || format!("quick-input-row-{row}"))
@@ -767,6 +880,7 @@ impl QuickPick {
                 let accept = Accept::with(event.modifiers());
                 cx.emit(QuickEvent::Accepted(pick.active_item(), accept));
             }))
+            .into_any_element()
     }
 }
 
@@ -863,7 +977,7 @@ impl Render for QuickPick {
             colors.input_border
         };
         let rows: Vec<_> = (self.scroll..self.scroll + self.rows_in_view())
-            .map(|row| self.row(row, &colors, window, cx).into_any_element())
+            .map(|row| self.row(row, &colors, window, cx))
             .collect();
         let list = (!rows.is_empty()).then(|| {
             div()
diff --git a/crates/ui/src/quick_text_search.rs b/crates/ui/src/quick_text_search.rs
index 5fc9a1a..15e69d2 100644
--- a/crates/ui/src/quick_text_search.rs
+++ b/crates/ui/src/quick_text_search.rs
@@ -1,5 +1,370 @@
 //! `%` in quick access: text searched for across the folder's files, as VS Code 1.150.0's
-//! `textSearchQuickAccess.ts`.
+//! `textSearchQuickAccess.ts` (`src/vs/workbench/contrib/search/browser/quickTextSearch/`, MIT,
+//! Copyright (c) Microsoft Corporation). Each file is a header with an Open File button over its
+//! matches, at most 30 files of 10 matches; a match opens with its text selected, or moves the
+//! search to the Search view. The search runs on the background executor and the rows follow
+//! what it found ten times a second, so typing never waits for it.
+
+use std::path::PathBuf;
+use std::sync::atomic::{AtomicBool, Ordering};
+use std::sync::{Arc, Mutex};
+use std::time::Duration;
+
+use buffer::{Position, Selection};
+use futures::future::{self, Either};
+use gpui::{AppContext, Context, Task, Window};
+use search::{FileResult, FileSearchOptions, PreviewOptions, TextQuery, TextRange, TextSearch};
+
+use crate::icons;
+use crate::quick_access::Purpose;
+use crate::quick_access::providers::Provider;
+use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
+use crate::search_view::results::SearchResults;
+use crate::shell::Shell;
+
+/// `TEXT_SEARCH_QUICK_ACCESS_PREFIX`.
+pub const PREFIX: &str = "%";
+/// `MAX_FILES_SHOWN` and `MAX_RESULTS_PER_FILE`.
+pub const MAX_FILES_SHOWN: usize = 30;
+pub const MAX_RESULTS_PER_FILE: usize = 10;
+/// `previewText.substring(0, 999)`.
+const MAX_LABEL_CHARS: usize = 999;
+/// How often the rows take in what the search found so far.
+const STREAM_INTERVAL: Duration = Duration::from_millis(100);
+
+/// What a row of `%` does.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum TextRow {
+    /// "Enter a term to search for across your files." or "No matching results".
+    Message,
+    /// A file's header: its button opens it.
+    File(PathBuf),
+    /// A match: opens its file with the match selected; its button moves the search to the
+    /// Search view.
+    Match(PathBuf, TextRange),
+    /// "More" after a file's tenth match, and "See More Files" after the thirtieth file: the
+    /// Search view.
+    More,
+}
+
+/// The search behind `%`, and what it found so far.
+#[derive(Default)]
+pub struct TextAccess {
+    pub rows: Vec<TextRow>,
+    pub results: SearchResults,
+    /// The search ended.
+    pub done: bool,
+    pub running: Option<RunningTextSearch>,
+}
+
+/// A search that runs: dropped, it stops.
+pub struct RunningTextSearch {
+    _task: Task<()>,
+    cancel: Arc<AtomicBool>,
+}
+
+impl Drop for RunningTextSearch {
+    fn drop(&mut self) {
+        self.cancel.store(true, Ordering::Relaxed);
+    }
+}
+
+/// `_getPicksFromMatches`: a header for each file, the active editor's first, the rest in
+/// `search.sortOrder`; then its matches, their line trimmed with the match highlighted.
+pub fn text_rows(
+    results: &SearchResults,
+    order: settings::SearchSortOrder,
+    first: Option<&std::path::Path>,
+) -> Vec<(QuickItem, TextRow)> {
+    let mut files = results.sorted(order);
+    if let Some(first) = first
+        && let Some(at) = files
+            .iter()
+            .position(|&index| results.files()[index].path == first)
+    {
+        let index = files.remove(at);
+        files.insert(0, index);
+    }
+    let mut rows = Vec::new();
+    for (shown, &index) in files.iter().enumerate() {
+        if shown == MAX_FILES_SHOWN {
+            rows.push((
+                QuickItem::new("See More Files")
+                    .with_icon(RowIcon::Lucide(icons::ELLIPSIS))
+                    .with_separator(""),
+                TextRow::More,
+            ));
+            break;
+        }
+        let file = &results.files()[index];
+        let mut header = QuickItem::new(file.name())
+            .with_header()
+            .with_button(QuickButton {
+                icon: icons::FILE,
+                tooltip: "Open File",
+                always_visible: false,
+            });
+        if let Some(description) = results.description(file) {
+            header = header.with_description(description);
+        }
+        rows.push((header, TextRow::File(file.path.clone())));
+        for (count, found) in file.matches.iter().enumerate() {
+            if count == MAX_RESULTS_PER_FILE {
+                rows.push((
+                    QuickItem::new("More").with_icon(RowIcon::Lucide(icons::ELLIPSIS)),
+                    TextRow::More,
+                ));
+                break;
+            }
+            let preview = found.preview();
+            let line = format!("{}{}{}", preview.before, preview.inside, preview.after);
+            let trimmed = line.trim();
+            let lead = line[..line.len() - line.trim_start().len()].chars().count();
+            let label: String = trimmed.chars().take(MAX_LABEL_CHARS).collect();
+            let start = preview.before.chars().count().saturating_sub(lead);
+            let end = start + preview.inside.chars().count();
+            let mut item = QuickItem::new(label).with_button(QuickButton {
+                icon: icons::SEARCH,
+                tooltip: "Open in Search View",
+                always_visible: false,
+            });
+            item.highlights.push(start..end);
+            rows.push((item, TextRow::Match(file.path.clone(), found.range)));
+        }
+    }
+    rows
+}
+
+impl Shell {
+    /// `workbench.action.quickTextSearch` (Search: Quick Search): `%` with the text selected in
+    /// the editor that has the keyboard.
+    pub fn quick_text_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let seed = self
+            .active_view()
+            .filter(|view| view.read(cx).focus.is_focused(window))
+            .and_then(|_| self.search_seed(false, window, cx))
+            .unwrap_or_default();
+        let value = format!("{PREFIX}{seed}");
+        self.quick_access(&value, window, cx);
+    }
+
+    fn text_access(&mut self) -> Option<&mut TextAccess> {
+        match &mut self.quick_input.as_mut()?.purpose {
+            Purpose::QuickAccess(access) if access.provider == Some(Provider::TextSearch) => {
+                Some(&mut *access.text)
+            }
+            _ => None,
+        }
+    }
+
+    /// The text after `%` changed: the last search stops and a new one starts.
+    pub(crate) fn text_search_changed(&mut self, text: &str, cx: &mut Context<Self>) {
+        let folder = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let Some(access) = self.text_access() else {
+            return;
+        };
+        *access = TextAccess {
+            results: SearchResults::new(folder.clone()),
+            ..TextAccess::default()
+        };
+        if text.is_empty() {
+            access.done = true;
+            self.show_text_rows(cx);
+            return;
+        }
+        let options = &self.settings.search;
+        let query = TextQuery::new(text, false, false, false, options.smart_case);
+        let mut search = TextSearch::new(query, folder, FileSearchOptions::new(&self.settings));
+        search.max_results = options.max_results;
+        search.preview = PreviewOptions::for_view(false);
+        let open = self.open_texts(cx);
+        let batch: Arc<Mutex<Vec<FileResult>>> = Arc::default();
+        let found = batch.clone();
+        let cancel = Arc::new(AtomicBool::new(false));
+        let stop = cancel.clone();
+        let mut searching = cx.background_spawn(async move {
+            let add = move |file: FileResult| {
+                if let Ok(mut batch) = found.lock() {
+                    batch.push(file);
+                }
+            };
+            search::search_text(&search, &open, &stop, &add)
+        });
+        let task = cx.spawn(async move |shell, cx| {
+            loop {
+                let tick = cx.background_executor().timer(STREAM_INTERVAL);
+                let ended = match future::select(&mut searching, tick).await {
+                    Either::Left(_) => true,
+                    Either::Right(_) => false,
+                };
+                let files = batch.lock().map(|mut batch| std::mem::take(&mut *batch));
+                let taken = shell.update(cx, |shell, cx| {
+                    let Some(access) = shell.text_access() else {
+                        return;
+                    };
+                    for file in files.unwrap_or_default() {
+                        access.results.add(file);
+                    }
+                    if ended {
+                        access.done = true;
+                        access.running = None;
+                    }
+                    shell.show_text_rows(cx);
+                });
+                if taken.is_err() || ended {
+                    return;
+                }
+            }
+        });
+        if let Some(access) = self.text_access() {
+            access.running = Some(RunningTextSearch {
+                _task: task,
+                cancel,
+            });
+        }
+        self.show_text_rows(cx);
+    }
+
+    /// The rows for what was found, the keyboard kept on its row.
+    fn show_text_rows(&mut self, cx: &mut Context<Self>) {
+        let order = self.settings.search.sort_order;
+        let first = self.active_doc().and_then(|doc| doc.path.clone());
+        let Some(input) = &mut self.quick_input else {
+            return;
+        };
+        let pick = input.pick.clone();
+        let Purpose::QuickAccess(access) = &mut input.purpose else {
+            return;
+        };
+        let text = &mut access.text;
+        let empty = pick.read(cx).text(cx).len() <= PREFIX.len();
+        let mut rows = text_rows(&text.results, order, first.as_deref());
+        if empty {
+            rows = vec![(
+                QuickItem::new("Enter a term to search for across your files."),
+                TextRow::Message,
+            )];
+        } else if rows.is_empty() && text.done {
+            rows = vec![(QuickItem::new("No matching results"), TextRow::Message)];
+        }
+        let active = pick
+            .read(cx)
+            .active_item()
+            .and_then(|index| text.rows.get(index).cloned());
+        let (items, kinds): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
+        let keep = active.and_then(|active| kinds.iter().position(|row| *row == active));
+        text.rows = kinds;
+        let busy = text.running.is_some();
+        pick.update(cx, |pick, cx| {
+            pick.set_items(items, cx);
+            if let Some(index) = keep {
+                pick.set_active_item(index);
+            }
+            pick.set_busy(busy, cx);
+        });
+    }
+
+    /// Enter or a click on a row of `%`.
+    pub(crate) fn text_search_accepted(
+        &mut self,
+        index: usize,
+        accept: Accept,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(row) = self
+            .text_access()
+            .and_then(|access| access.rows.get(index).cloned())
+        else {
+            return;
+        };
+        match row {
+            TextRow::Message => {}
+            TextRow::More => self.text_search_to_view(window, cx),
+            TextRow::File(path) => self.open_text_row(path, None, accept, window, cx),
+            TextRow::Match(path, range) => {
+                self.open_text_row(path, Some(range), accept, window, cx);
+            }
+        }
+    }
+
+    /// A row's button: a header's opens its file, a match's moves the search to the Search
+    /// view.
+    pub(crate) fn text_search_button(
+        &mut self,
+        index: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(row) = self
+            .text_access()
+            .and_then(|access| access.rows.get(index).cloned())
+        else {
+            return;
+        };
+        match row {
+            TextRow::File(path) => {
+                self.open_text_row(path, None, Accept::default(), window, cx);
+            }
+            TextRow::Match(..) | TextRow::More => self.text_search_to_view(window, cx),
+            TextRow::Message => {}
+        }
+    }
+
+    /// `handleAccept`: the file opens with the match selected, kept with Ctrl or
+    /// `workbench.editor.enablePreviewFromQuickOpen` off, to the side with Alt; Right at the
+    /// end of the box opens it and keeps the pick.
+    fn open_text_row(
+        &mut self,
+        path: PathBuf,
+        range: Option<TextRange>,
+        accept: Accept,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let editors = &self.settings.editors;
+        let open_pinned = !editors.enable_preview_from_quick_open || !editors.enable_preview;
+        let pinned = accept.ctrl || accept.background || open_pinned;
+        let side = accept.alt || (open_pinned && accept.ctrl);
+        let selection = range.map(|range| {
+            Selection::new(
+                Position::new(range.start_line + 1, range.start_column + 1),
+                Position::new(range.end_line + 1, range.end_column + 1),
+            )
+        });
+        if !accept.background {
+            self.close_quick_pick(false, window, cx);
+        }
+        self.open_file_selecting(
+            path,
+            selection,
+            pinned,
+            side,
+            !accept.background,
+            window,
+            cx,
+        );
+    }
+
+    /// `moveToSearchViewlet`: the Search view searches for the text, and the pick closes.
+    fn text_search_to_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(input) = &self.quick_input else {
+            return;
+        };
+        let text = input.pick.read(cx).text(cx);
+        let query = text.strip_prefix(PREFIX).unwrap_or(&text).to_owned();
+        self.close_quick_pick(false, window, cx);
+        self.show_side_bar_view(state::SideBarView::Search, cx);
+        self.search_view.update(cx, |view, cx| {
+            view.set_query(&query, cx);
+            view.focus_input(false, window, cx);
+        });
+        self.run_search(cx);
+    }
+}
 
 #[cfg(test)]
 mod tests;
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index 1286fa5..e4936de 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -96,7 +96,7 @@ impl Shell {
 
     /// The texts of the open editors, searched in place of their files: untitled ones under
     /// their names.
-    fn open_texts(&self, cx: &Context<Self>) -> Vec<OpenText> {
+    pub(crate) fn open_texts(&self, cx: &Context<Self>) -> Vec<OpenText> {
         self.documents
             .iter()
             // A Search editor's results are not searched.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`.
Expect: PASS: 6 `quick_text_search` tests, 646 `ui` tests.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
feat(ui): % in quick access searches the files' text and opens a match
```

---

### Task 15: A search of 50,000 files never holds the window for a frame

Commits on `wip/p24-plan`: `779e417` (test(ui): a search of 50,000 files never holds the window for a frame) and `f99e218` (perf(ui): the search results keep their order as files come, so a large search never holds the window).

**Files:**
- Create: `crates/ui/src/search_view/large_search.rs`
- Modify: `crates/ui/src/search_view.rs`, `crates/ui/src/search_view/results.rs`
- Test: `crates/ui/src/search_view/large_search.rs`

**Interfaces:**
- Consumes: Task 3's `search_text`; Task 6's `SearchResults::add` and `rows`.
- Produces: no new interface. `SearchResults` keeps the files in the default order as they come, so `sorted` and `rows` no longer sort them.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/search_view.rs b/crates/ui/src/search_view.rs
index a84aa6c..fa200ad 100644
--- a/crates/ui/src/search_view.rs
+++ b/crates/ui/src/search_view.rs
@@ -7,6 +7,8 @@
 //! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].
 
 pub mod history;
+#[cfg(test)]
+mod large_search;
 pub mod list;
 pub mod message;
 pub mod replace;
diff --git a/crates/ui/src/search_view/large_search.rs b/crates/ui/src/search_view/large_search.rs
new file mode 100644
index 0000000..673221e
--- /dev/null
+++ b/crates/ui/src/search_view/large_search.rs
@@ -0,0 +1,154 @@
+//! P24's "done when": searching a large repo never blocks the UI. A folder of 50,000 files is
+//! searched as the window searches it: on other threads, the files found taken in every 100 ms.
+//! The first files come long before the search ends, a cancelled search stops at once, and
+//! what the window does with each 100 ms of results takes less than a frame. Slow to set up, so
+//! it runs on request, in a release build:
+//! `cargo test --release -p ui --lib large_search -- --ignored --nocapture`.
+
+use std::collections::HashMap;
+use std::fs;
+use std::sync::atomic::{AtomicBool, Ordering};
+use std::sync::{Arc, Mutex};
+use std::thread;
+use std::time::{Duration, Instant};
+
+use search::{FileResult, FileSearchOptions, TextQuery, TextSearch};
+use settings::{CollapseResults, SearchSortOrder, SearchViewMode, Settings};
+
+use super::results::SearchResults;
+
+const FOLDERS: usize = 500;
+const FILES_PER_FOLDER: usize = 100;
+/// One file in ten has the word, twice.
+const EVERY: usize = 10;
+const LINES: usize = 40;
+
+/// The window's tick, and what it may spend in it: a frame.
+const TICK: Duration = Duration::from_millis(100);
+const FRAME: Duration = Duration::from_millis(16);
+/// How soon the first files come, and how soon a cancelled search stops.
+const FIRST_RESULTS: Duration = Duration::from_millis(250);
+const STOP: Duration = Duration::from_millis(100);
+
+fn folder() -> tempfile::TempDir {
+    let root = tempfile::tempdir().unwrap();
+    let filler: String = (0..LINES)
+        .map(|line| format!("    let value_{line} = compute(input, {line}); // some text\n"))
+        .collect();
+    for folder in 0..FOLDERS {
+        let dir = root.path().join(format!("packages/p{folder}/src"));
+        fs::create_dir_all(&dir).unwrap();
+        for file in 0..FILES_PER_FOLDER {
+            let text = if (folder + file) % EVERY == 0 {
+                format!("fn needle() {{}}\n{filler}needle();\n")
+            } else {
+                filler.clone()
+            };
+            fs::write(dir.join(format!("f{file}.rs")), text).unwrap();
+        }
+    }
+    root
+}
+
+fn search_of(root: &std::path::Path) -> TextSearch {
+    let query = TextQuery::new("needle", false, false, false, true);
+    TextSearch::new(
+        query,
+        Some(root.to_owned()),
+        FileSearchOptions::new(&Settings::default()),
+    )
+}
+
+#[test]
+#[ignore = "builds a folder of 50,000 files: run with --release --ignored"]
+fn a_search_of_fifty_thousand_files_never_holds_the_window_for_a_frame() {
+    let root = folder();
+    let expected = FOLDERS * FILES_PER_FOLDER / EVERY;
+
+    // As `run_search_in`: the search adds to a batch that the window takes every tick.
+    let batch: Arc<Mutex<Vec<FileResult>>> = Arc::default();
+    let found = batch.clone();
+    let cancel = Arc::new(AtomicBool::new(false));
+    let stop = cancel.clone();
+    let search = search_of(root.path());
+    let started = Instant::now();
+    let searching = thread::spawn(move || {
+        let add = move |file: FileResult| found.lock().unwrap().push(file);
+        search::search_text(&search, &[], &stop, &add).unwrap()
+    });
+    let mut results = SearchResults::new(Some(root.path().to_owned()));
+    let mut first = None;
+    let mut slowest = Duration::ZERO;
+    let mut ticks = 0;
+    loop {
+        let ended = searching.is_finished();
+        let files = std::mem::take(&mut *batch.lock().unwrap());
+        if first.is_none() && !files.is_empty() {
+            first = Some(started.elapsed());
+        }
+        // What the window does with a tick's files: takes them, and works out the rows to draw.
+        let work = Instant::now();
+        for file in files {
+            results.add(file);
+        }
+        let added = work.elapsed();
+        let tree = Instant::now();
+        let _ = results.rows(
+            SearchViewMode::Tree,
+            SearchSortOrder::Default,
+            CollapseResults::Auto,
+            &HashMap::new(),
+        );
+        let tree = tree.elapsed();
+        let list = Instant::now();
+        let rows = results.rows(
+            SearchViewMode::List,
+            SearchSortOrder::Default,
+            CollapseResults::Auto,
+            &HashMap::new(),
+        );
+        let list = list.elapsed();
+        // A draw lays out the rows of one view: the slower is the one that counts.
+        let took = added + tree.max(list);
+        slowest = slowest.max(took);
+        ticks += 1;
+        assert!(!rows.is_empty() || results.is_empty());
+        if ended {
+            break;
+        }
+        thread::sleep(TICK);
+    }
+    let summary = searching.join().unwrap();
+    let total = started.elapsed();
+    let first = first.unwrap();
+    println!(
+        "{} files, {} matches in {total:?}; first files after {first:?}; {ticks} ticks, the slowest {slowest:?}",
+        results.file_count(),
+        results.match_count(),
+    );
+    assert_eq!(results.file_count(), expected);
+    assert_eq!(results.match_count(), expected * 2);
+    assert!(!summary.limit_hit && !summary.cancelled);
+    assert!(
+        first < FIRST_RESULTS,
+        "the first files came after {first:?}"
+    );
+    assert!(slowest < FRAME, "a tick took {slowest:?}");
+
+    // A new search stops the last at once.
+    let cancel = Arc::new(AtomicBool::new(false));
+    let stop = cancel.clone();
+    let search = search_of(root.path());
+    let searching = thread::spawn(move || search::search_text(&search, &[], &stop, &|_| {}));
+    thread::sleep(Duration::from_millis(20));
+    let asked = Instant::now();
+    cancel.store(true, Ordering::Relaxed);
+    let summary = searching.join().unwrap().unwrap();
+    let stopped = asked.elapsed();
+    println!("stopped {stopped:?} after it was cancelled");
+    assert!(summary.cancelled || stopped < STOP);
+    assert!(
+        stopped < STOP,
+        "it stopped {stopped:?} after it was cancelled"
+    );
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test --release -p ui --lib large_search -- --ignored --nocapture`.
Expect: FAIL: "a tick took 192.7ms". The search itself streams (the first files after 100 ms, 10,000 matches in 1.56 s), but sorting the 5,000 files again on every tick holds the window for up to 190 ms.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/search_view/results.rs b/crates/ui/src/search_view/results.rs
index 7614457..92cb7fe 100644
--- a/crates/ui/src/search_view/results.rs
+++ b/crates/ui/src/search_view/results.rs
@@ -258,6 +258,12 @@ pub struct SearchResults {
     files: Vec<FileMatches>,
     by_path: HashMap<PathBuf, usize>,
     next_id: u64,
+    /// Each file's names below the folder, or from the root for a file outside it, and whether
+    /// it is inside.
+    parts: Vec<(bool, Vec<String>)>,
+    /// The files in `search.sortOrder` `default`, kept as they come: the list draws in this
+    /// order, and sorting thousands of files on every draw would hold the window.
+    order: Vec<usize>,
 }
 
 impl SearchResults {
@@ -332,13 +338,19 @@ impl SearchResults {
                     .sort_by(|a, b| compare_ranges(&a.range, &b.range));
             }
             None => {
-                self.by_path.insert(result.path.clone(), self.files.len());
+                let index = self.files.len();
+                self.by_path.insert(result.path.clone(), index);
+                self.parts.push(self.parts_of(&result.path));
                 self.files.push(FileMatches {
                     path: result.path,
                     matches,
                     modified: None,
                     context,
                 });
+                let at = self
+                    .order
+                    .partition_point(|&other| self.compare_default(other, index).is_lt());
+                self.order.insert(at, index);
             }
         }
     }
@@ -364,14 +376,51 @@ impl SearchResults {
             return false;
         };
         self.files.remove(at);
+        self.parts.remove(at);
         for index in self.by_path.values_mut() {
             if *index > at {
                 *index -= 1;
             }
         }
+        self.order.retain(|&index| index != at);
+        for index in &mut self.order {
+            if *index > at {
+                *index -= 1;
+            }
+        }
         true
     }
 
+    /// A path's names below the folder searched, and from the root for a file outside it, the
+    /// separator kept apart so that the files outside sort after those inside.
+    fn parts_of(&self, path: &Path) -> (bool, Vec<String>) {
+        match self
+            .folder
+            .as_deref()
+            .map(|folder| path.strip_prefix(folder))
+        {
+            Some(Ok(relative)) => (true, parts(relative)),
+            _ => (false, parts(path)),
+        }
+    }
+
+    /// `searchMatchComparer` with `search.sortOrder` `default`: by path, folder by folder.
+    fn compare_default(&self, a: usize, b: usize) -> Ordering {
+        let ((inside_a, parts_a), (inside_b, parts_b)) = (&self.parts[a], &self.parts[b]);
+        let by_parts = if inside_a == inside_b {
+            compare_parts(parts_a, parts_b)
+        } else {
+            compare_paths(&self.files[a].path, &self.files[b].path)
+        };
+        by_parts.then_with(|| {
+            compare_names(
+                &self.files[a].name(),
+                &self.files[b].name(),
+                Lexicographic::Default,
+            )
+        })
+    }
+
     /// Takes out every file in or below `folder`.
     #[cfg(test)]
     pub fn remove_folder(&mut self, folder: &Path) {
@@ -388,6 +437,9 @@ impl SearchResults {
 
     /// The files' indexes in the order of `search.sortOrder`.
     pub fn sorted(&self, order: SearchSortOrder) -> Vec<usize> {
+        if order == SearchSortOrder::Default {
+            return self.order.clone();
+        }
         let mut indexes: Vec<usize> = (0..self.files.len()).collect();
         indexes.sort_by(|&a, &b| compare_files(&self.files[a], &self.files[b], order));
         indexes
@@ -468,16 +520,12 @@ impl SearchResults {
                 let mut tree = Folder::default();
                 for &index in &sorted {
                     let file = &self.files[index];
-                    let parts: Vec<String> = self
-                        .relative_folder(&file.path)
-                        .map(|relative| {
-                            relative
-                                .components()
-                                .map(|part| part.as_os_str().to_string_lossy().into_owned())
-                                .collect()
-                        })
-                        .unwrap_or_default();
-                    tree.insert(&parts, index, file.count());
+                    // The folders below the searched folder: none for a file outside it.
+                    let folders = match &self.parts[index] {
+                        (true, parts) => &parts[..parts.len().saturating_sub(1)],
+                        (false, _) => &[],
+                    };
+                    tree.insert(folders, index, file.count());
                 }
                 let base = self.folder.clone().unwrap_or_default();
                 self.push_folder(&tree, &base, 0, order, expanded, &mut rows, &push_file);
@@ -605,14 +653,18 @@ pub fn compare_files(a: &FileMatches, b: &FileMatches, order: SearchSortOrder) -
 
 /// `comparePaths`: folder by folder, a file before the files of a folder below.
 pub fn compare_paths(a: &Path, b: &Path) -> Ordering {
-    let a: Vec<String> = a
-        .components()
-        .map(|part| part.as_os_str().to_string_lossy().into_owned())
-        .collect();
-    let b: Vec<String> = b
-        .components()
+    compare_parts(&parts(a), &parts(b))
+}
+
+/// A path's names, folder by folder.
+fn parts(path: &Path) -> Vec<String> {
+    path.components()
         .map(|part| part.as_os_str().to_string_lossy().into_owned())
-        .collect();
+        .collect()
+}
+
+/// [`compare_paths`] of two paths' names.
+fn compare_parts(a: &[String], b: &[String]) -> Ordering {
     let mut i = 0;
     loop {
         let (end_a, end_b) = (i + 1 >= a.len(), i + 1 >= b.len());
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --release -p ui --lib large_search -- --ignored --nocapture`.
Expect: PASS. On the laptop this plan was made on, in a release build: 5,000 files with 10,000 matches in 1.08 s, the first files after 100 ms, 11 ticks, the slowest 10.9 ms against a frame of 16 ms; a cancelled search stopped 0.5 ms after it was asked. Writing the files takes most of the 21 s the test runs. If a tick goes over, time `SearchResults::add` and `rows` apart before touching the budget.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the tests and the code with:

```text
perf(ui): the search results keep their order as files come, so a large search never holds the window
```

---

### Task 16: Compare with VS Code in the app

No commit unless a difference is found. This is the first time the app runs with P24's code.

**Files:** whatever a difference found needs.

**Interfaces:**
- Consumes: everything above.
- Produces: nothing new; fixes only.

- [ ] **Step 1: Build and open both**

Run `cargo build --release -p app`. Open the same folder (this repository) in VS Code 1.150.0 and in `target\release\xscode.exe`, side by side on the laptop screen, with the same window size and no extensions in VS Code (`code --disable-extensions`). Do it by hand: nothing drives the mouse or keyboard.

- [ ] **Step 2: Go through VS Code's search in both**

1. The activity bar's Search icon, Ctrl+Shift+F and Ctrl+Shift+H, with and without text selected in the editor; the side bar's view kept across a restart.
2. Type `fn new`: the results as they come, the line under the inputs ("N results in M files"; VS Code adds "- Open in editor", which this phase leaves out), the progress bar, the badge; then Match Case, Match Whole Word and Use Regular Expression by click and by Alt+C, Alt+W, Alt+R. A pattern with look-around (`(?<=fn )new`) and one that does not parse.
3. Files to include and exclude (`crates/search`, `*.rs`, `./crates/ui/**`, `!*.md`), Use Exclude Settings and Ignore Files, Search Only in Open Editors; Up and Down for the history in each input; restart and look again.
4. The results as a list and as a tree, collapse and expand all, F4 and Shift+F4, Enter, Ctrl+Enter, a click and a double click; `search.collapseResults`, `search.sortOrder` (every value), `search.showLineNumbers`, `search.actionsPosition`; the row actions on hover and with the keyboard.
5. Replace: the inline preview, replace one match, all in a file, Replace All with its question (Ctrl+Alt+Enter), Preserve Case (Alt+P), `$1` with a regular expression, a file left dirty in an editor; Delete on a result; Undo of a Replace All from the results, and again after changing a file.
6. A search that finds more than `search.maxResults` (set it to 50): the message and its link.
7. Alt+Enter in the view; Search: New Search Editor with and without a selection; the context lines (Alt+L, Alt+=, Alt+-); F12, a double click, `search.searchEditor.doubleClickBehaviour`; Ctrl+Shift+R; Escape; save as `.code-search`, close and open it again; `search.mode` `newEditor` and `reuseEditor` with Ctrl+Shift+F.
8. `%` in quick access and Search: Quick Search: the rows, the headers' and matches' buttons, More and See More Files, Enter, Ctrl+Enter, Alt+Enter and Right Arrow; `?` lists it.
9. Search the folder of 50,000 files of Task 15 (`D:\bench\p24\50k`, made as its test makes it) for a word in one file in ten: type while it runs, scroll the results, and start a new search before it ends. Nothing may stutter.

Take a screenshot of both for 2, 4, 5, 7 and 8 into `D:\bench\p24`.

- [ ] **Step 3: Fix each difference**

For each difference: write a failing test in the module it concerns that shows VS Code's behaviour, fix it, and run `cargo test --workspace --no-fail-fast`. Note each one under "Changes made while building".

- [ ] **Step 4: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit each fix on its own with `fix(ui): <what now behaves as in VS Code>`.

---

## Done when

- Ctrl+Shift+F and the activity bar's Search icon show the Search view; typing searches the folder after `search.searchOnTypeDebouncePeriod`, and the results come in as they are found, with the count under the inputs.
- The toggles, files to include and exclude, Use Exclude Settings and Ignore Files and Search Only in Open Editors narrow the search as in VS Code, and each input keeps its history across restarts.
- The results show as a list or a tree, in `search.sortOrder`; a match opens in its file with its text selected; F4 and Shift+F4 go through them.
- Ctrl+Shift+H shows the replace input; a match, a file or all of them are replaced in their files with the inline preview, Preserve Case and `$1`; a Replace All can be undone from the results.
- A Search editor shows a search's results as text with context lines, goes to a match with F12 or a double click, and is saved to and opened from a `.code-search` file.
- `%` in quick access finds text across the files and opens a match.
- A search of 50,000 files never holds the window for a frame (Task 15), and a new search stops the last at once.
- Task 16 found no difference from VS Code that is left unfixed, apart from those listed below.
- `cargo test --workspace --no-fail-fast` passes but for `backend --test watch excluded_paths_are_not_reported` (fails on `main` too); clippy, `cargo fmt --check`, `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` are clean.

## Not in this phase

- A diff editor for a replacement (`search.action.replace`'s preview): the user chose the inline preview only.
- "- Open in editor" after the count under the inputs (Alt+Enter and the command do it).
- A multi-line search input (VS Code's is a text area: Ctrl+Enter adds a line); the find widget's text taken into the Search view when the find widget has the keyboard.
- Results that follow edits: a match in a file changed after the search stays where it was, and a replace skips it (VS Code keeps its results live with the editor models).
- The range highlighted in the editor after a match opens with the keyboard kept in the results; a scrollbar on the results (the wheel and the keyboard scroll them); borders on matches (`editor.findMatchHighlightBorder`), which GPUI's highlights do not have.
- Cancel Search (the view's title action while a search is slow), and the view mode kept in the view's memento.
- In the Search editor: a file's name line going anywhere (VS Code peeks the file), the window title following a search, `search.searchEditor.reusePriorSearchConfiguration` and `focusResultsOnSearch`, and an unsaved Search editor kept across a restart.
- In `%`: the match previewed in the editor as the keyboard moves (VS Code opens it in a transient editor), and the pick's own Open in Search View button.
- Notebooks, search in chat, and AI search.

## Changes made while building

The plan was written from its own build, so most of what was learned is already in the tasks. These are the places where the code does not follow VS Code one for one, or where a later task changed an earlier one:

1. **Task 3 fixed Task 1's matcher:** `crlf(true)` has to come after `line_terminator`, which it sets.
2. **Includes do not prune folders:** ripgrep's `-g '!*'` with each path's parts is not ported; every folder is walked and its files filtered.
3. **Task 7:** Ctrl+Shift+F hides the replace input (`toggleReplace(false)`) as VS Code does; `search.seedWithNearestWord` is off by default, so only selected text seeds the search. `workbench.action.focusSideBar` now focuses the view the side bar shows, and `toggleSidebarVisibility` shows it.
4. **Task 9:** the toggles search at once (VS Code's `triggerQueryChange` without delay), which changed Task 8's test. Streaming went from a channel that woke the window (GPUI's test scheduler: "not deterministic") to a shared batch taken every 100 ms. In `search`, a file that filled `search.maxResults` exactly no longer says the limit was hit: only a match past it does (Task 9 fixed Task 3). The view's state and history are kept per workspace.
5. **Task 10:** `go_to_file::open_file_at` became `open_file_selecting` with a `Selection`, shared with the results. Ctrl+Down from the last input goes to the results and Ctrl+Up from the first result back. F4 has no `when` and works from the editor. The title actions show on hover and focus, as the explorer's.
6. **Task 11:** a row's actions sit over its badge and are shown by visibility, since toggling `display` by `group_hover` panics in GPUI. An empty results list still renders, so that Undo after a Replace All has the keyboard. Undo of a replace is the workspace's: it refuses ("Could not undo 'Replace' across all files. Changes were made to …") if a file changed, and has no redo; an open file takes the replacement as one edit and is saved, as VS Code's `ReplaceService` saves every file. After a replace the next row takes the keyboard but is not opened.
7. **Task 12:** the Search editor's inputs are a `SearchView` in editor mode (VS Code reuses its `SearchWidget`), drawn above the text in the first group that shows the document. Its text is LF on every system; an untitled Search editor is not unsaved after a search; matches are marked until the next edit. A double click goes through the area's mouse up and `EditorView::place_at`; F12 is `editor.action.revealDefinition` only in a Search editor. Search editors are not searched as open editors and take no `Untitled-N` name.
8. **Task 13 changed Task 12:** with `search.searchEditor.defaultNumberOfContextLines` 1 (VS Code's default), a new Search editor has one context line and Alt+Enter searches again with it; only with 0 or null does it show the view's own results. Task 12's tests gained the context line. The context-lines input is a text field (`-` becomes 0); Alt+= and Alt+- count from the number it keeps even while the toggle is off, as VS Code's `modifyContextLines`. Its toggle's icon is Lucide's `list`. A `.code-search` file whose query does not unescape opens as plain text (VS Code throws). Changing the inputs without searching does not make a saved Search editor unsaved.
9. **Task 14:** the quick pick gained header rows (`QuickItem::with_header`), VS Code's separators with buttons, 22 px high instead of 30 so the list still scrolls by whole rows; the keyboard passes over them. The rows follow what the search has found every 100 ms with the keyboard kept on its row, where VS Code shows the open editors' results first and the rest when the search ends.
10. **Task 15 found that sorting held the window:** sorting 5,000 files on every tick took up to 190 ms, `compare_paths` making each path's parts again on every comparison. `SearchResults` now keeps the default order as files come (a binary insert, each file's names below the folder worked out once), and the tree reuses those names. The other sort orders still sort on each draw.
11. **The review after Task 15** found six bugs, each fixed with a failing test first: a file below two folders to include (`./src` and an absolute path inside the folder) was searched twice; with case ignored, a path whose lowercase takes more bytes ('İ') gave the wrong relative path, or panicked; match ids started again at 1 in every search, so a replace that ended after a new search removed the new search's matches; a replace that changed nothing in an open file still saved its unsaved edits; a regular expression that Rust's engine searches with but JavaScript's cannot read (`(?i)hello`) replaced nothing and said nothing, and now the line under the inputs gives JavaScript's error; a match in an untitled editor did not open from `%` or from a Search editor (only the Search view looked it up by name). A seventh finding, that a saved `.code-search` file shows in its own results, needed no change: `search.exclude` leaves out `**/*.code-search` by default, as VS Code's does.

## Self-review

1. **Spec coverage.** ripgrep crates in-process: Tasks 1–4 (`grep-regex`, `grep-pcre2`, `grep-searcher`, the `ignore` walker), Task 9 (run on the background executor). Streamed results: Task 3 (a callback per file), Task 9 (taken every 100 ms), Task 14 (`%` follows them). Replace across files: Task 4 (`ReplacePattern`), Task 11 (in the files, with undo). Searching a large repo never blocks the UI: Task 9 (off the UI thread, cancelled by a new search), Task 15 (measured, and fixed), Task 16 step 9 (in the app). The user's choices: all three places (Tasks 7–11, 12–13, 14), the inline preview only (Task 11), `--engine auto` (Task 1), the plan built from commits (every task).
2. **Placeholders.** None: every step has its command or its block; Task 16 is by hand and lists its steps.
3. **Names.** The Interfaces blocks list what each task's commits add; the blocks are the commits' own code. `SearchResults`, `ResultMatch` and `FileMatches` (Task 6) are what Tasks 9–15 use; `run_search` (Task 9) becomes `run_search_in` in Task 12 for the Search editor, and every caller is changed in that task; `open_file_at` (P23) becomes `open_file_selecting` in Task 10.
4. **Order.** Each Step 1 is the test commit after the previous task's implementation commit; Step 3 brings the tree to that task's commit. The results model (Task 6) comes before the view that shows it (Tasks 7–10); replace (Task 11) after the list it acts on; the Search editor (Tasks 12–13) after the run it reuses; the large-repo check (Task 15) last, against the finished code.
