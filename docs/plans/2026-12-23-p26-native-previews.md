# P26 Native Previews Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** VS Code's Markdown preview and image preview, drawn with GPUI and without a web view: a README beside its preview (Ctrl+K V) or in place of its text (Ctrl+Shift+V), scrolling together both ways, with README HTML, images, colored code, links and every `markdown.preview.*` setting; and image files that open as images, with VS Code's zoom, status bar, menu and copy.

**Architecture:** `crates/markdown` (new, without GPUI) makes the HTML that VS Code's `markdown-it` makes, reads it back with `html5ever` as a browser does, and gives the blocks to draw with the line of each. `ui/src/markdown_preview.rs` is the `MarkdownPreview` entity that draws them: `blocks.rs` and `text.rs` lay them out, `images.rs` and `code.rs` fill them in, `sync.rs` knows which line is where. `ui/src/image_viewer.rs` is the `ImageViewer` entity, with its scale in `zoom.rs` and its pixels in `sharp.rs`. Either shows in a tab as a `Pane` (`editors/panes.rs`), in place of a document's text; a preview with a tab of its own is a `Document` with an empty text and a `PreviewTab`. `previews.rs` and `image_previews.rs` are the shell's side: commands, menus, following the active file, scrolling. `pictures.rs` finds, loads and decodes images for both, and `web.rs` is GPUI's HTTP client, for `https:` images only. `state` keeps what showed in place of the text.

**Tech stack:** Rust 1.100.1, edition 2024, GPUI 0.3.0. New crates: `pulldown-cmark` 0.13.6, `linkify` 0.12.0, `yaml-rust2` 0.13.2, `html5ever` and `markup5ever_rcdom` 0.40.1, `ureq` 3.6.0 with `native-tls`, `base64` 0.23.1, `percent-encoding` 2.3.2, `anyhow` 1.0.100, and `image` 0.25.10, which GPUI uses already. VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P26 row ("Markdown preview and image preview in GPUI" / "README files preview side by side").

**This plan is a hypothesis.** It was built and tested headless, not tried in the app (see the decisions). Task 14 compares it with VS Code, and where the app and VS Code differ, VS Code is right and the plan is wrong: fix the code, and note the change under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **How this plan was made** | As P22 to P25: built and tested on `wip/p26-plan`, a test commit and an implementation commit per task, the blocks generated from those commits. Nothing was launched while it was written: GPUI's headless test windows only. Task 14 compares it with VS Code in the app. |
| **How much of the Markdown preview** | The user chose all of it: Ctrl+Shift+V, Ctrl+K V, locked previews, refresh, Reopen as Preview and as Source, scrolling both ways, a double click to the source, links and heading anchors, front matter, the copy button of code blocks, and every `markdown.preview.*` setting. Not VS Code's new Markdown Editor, `markdown.styles` (custom CSS) or previews of diffs. |
| **Raw HTML** | The user chose the tags README files use: `div`, `p` and `center` with `align`, `img` with a size, `picture`, `a`, `br`, `hr`, headings, `b`, `i`, `code`, `kbd`, `sub`, `sup`, `details` and `summary`, lists and tables. Another tag shows what is in it. Scripts and styles are dropped. |
| **Images of the web** | The user chose to load `https:` images, which is VS Code's default ("Strict"); `http:` is blocked. This is the app's first network access. It sends the user agent `xscode` and nothing about the user, follows redirects to `https:` only, and uses Windows' TLS and certificates (`ureq` with `native-tls`; `rustls` brings licences that `deny.toml` does not allow). |
| **The benchmark** | The user chose it as the last task: P26 is the last phase of M3 (Task 15, about 21 minutes). |
| **HTML in between** | The blocks are read from HTML, not from Markdown's events, because README files mix both (Markdown in a centered `div`, a table cell with an `img`), and a browser's parser is the only thing that agrees with a browser about that. |
| **One tab per file per group** | A tab is a file in a group (P22), so a file shown as its preview that is opened again shows its text in the same tab. VS Code would add a second tab. |
| **Scrolling the preview** | It follows the editor at once. VS Code waits up to 50 ms, for messages to its web view. |
| **Links** | `vscode:` and other schemes than `http`, `https` and `mailto` do nothing. A link in the page also scrolls the text beside it. |
| **Code colors** | The editor's own colors and its five languages, in place of highlight.js. |
| **Sharp images** | GPUI samples an image linearly without smaller copies, so squares at 3x and up and averages below half size are made in the background (`sharp.rs`). An image too large for a texture (16384 px) is made in part. |
| **The pointer on an image** | A hand: GPUI has no zoom cursors. |
| **Images that are not there** | The app's "Could not open" dialog, not VS Code's editor with a message in it. A path that is not there on the command line is a new text file, as before. |
| **Existing code that changed** | `Shell::show_again` keeps a file's tabs in other groups (it lost them, also when a file was reopened with another encoding), and `focus_editor` gives the keyboard to whatever shows in the active group. |

## VS Code tests ported

From VS Code 1.150.0's `extensions/markdown-language-features/src/test`: `engine.test.ts` (rendering, images, front matter), `sourceLineMap.test.ts`, `previewNodeEquality.test.ts`, `openDocumentLink.test.ts`, `urlToUri.test.ts` ("Absolute File", "Relative File"), `resources.test.ts` ("Uses the document directory outside a workspace") and `topmostLineMonitor.test.ts` ("Hands the preview scroll line to the text editor only once"). From `src/vs/workbench/contrib/mediaPreview/test/browser`: `imageViewer.test.ts`, `imagePreviewEditor.test.ts`, `mediaPreviewEditorInputs.test.ts` and `mediaPreviewErrors.test.ts`, those about images, through the shell's window. Each ported test names its source in a comment. Not ported: the tests of the Markdown Editor, of pasting and copying files, of diffs, and of audio and video.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `markdown`, `settings`, `state` and the other crates stay UI-free and build on Linux (`scripts/check-gpui-boundary.ps1`, whose list has `markdown` from Task 1 on).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", naming the file it follows.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, with VS Code's default added to `crates/theme/src/defaults.rs` as `[dark, light, hcDark, hcLight]`.
- Every icon is a Lucide icon (`crates/ui/src/icons.rs`, ISC, from `lucide-static` 1.94.0). No codicons.
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window.
- No test uses the network. The app itself asks for `https:` images only, with no name, address or other detail of the user in the request.
- In a GPUI test: a mouse move outside the window is not delivered; there is no frame loop (`window.simulate_next_frame(cx)`); the scale factor is 2; two `StateStore::open` of one folder fail with `DatabaseAlreadyOpen`, so a test that opens a second window closes the first (`close_window`).
- After changing `default_keybindings.json`, `touch` it before running tests if the target directory is shared: a stale build of the `settings` crate can keep the old keys.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A block that has Markdown fences in it has a longer fence around it. A new file's Step 1 gives only its tests; Step 3 gives the rest. `Cargo.lock` is in the blocks, so the versions are the ones that were tested.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Screenshots and anything measured stay in `D:\bench`.
- Every window a check opens goes on the laptop screen (the leftmost), with no visible console window.
- Commands are PowerShell 7 from `D:\dev\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, with `wip/p26-plan`, and prune.

## Starting state (checked 2026-12-23)

| Need | State |
| --- | --- |
| `main` | At `662e56d` (P25). Work on `feat/p26-native-previews`. |
| `crates/markdown` | Does not exist. |
| `crates/settings` | No `markdown.*` settings. |
| `crates/state` | An `EditorState` has a resource and a text's view state, nothing for a preview. |
| `crates/ui` | A tab shows a file's text only; an image is "a binary file" and does not open. No network access: GPUI's `HttpClient` is not set. |
| This plan | Its code was built and tested on a scratch branch (`wip/p26-plan`), a test commit and an implementation commit per task, and the blocks below were generated from those commits: applied in order to `main` they give that branch's tree. Each Step 2 gives what the run of that task's test commit said. At the last commit 837 `ui` tests and the rest of the workspace's passed except `backend --test watch excluded_paths_are_not_reported`, which fails on `main` too; clippy, `cargo fmt --check`, `cargo deny` and the GPUI boundary check were clean. Not tried in the app: see Task 14. No image was loaded from the web in a test either. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/markdown/src/lib.rs`, `render.rs`, `slug.rs`, `front_matter.rs` (new) | Markdown to VS Code's HTML; heading ids; YAML front matter |
| `crates/markdown/src/html.rs`, `lines.rs`, `same.rs` (new) | The HTML as blocks; a line's place on the page and back; which blocks an edit left the same |
| `crates/settings/src/markdown_preview.rs` (new), `values.rs`, `lib.rs`, `default_keybindings.json` | `markdown.preview.*` and `markdown.links.openLocation`; Ctrl+K V and Ctrl+Shift+V |
| `crates/state/src/editors.rs`, `lib.rs` | What showed in place of an editor's text (`PaneState`) |
| `crates/ui/src/markdown_preview.rs` (new) | The `MarkdownPreview` entity: its text, options, list and keys |
| `crates/ui/src/markdown_preview/blocks.rs`, `text.rs`, `images.rs`, `code.rs`, `sync.rs` (new) | The blocks laid out; text and words; images; code colors and the copy button; lines, scrolling and the cursor's bar |
| `crates/ui/src/previews.rs`, `links.rs` (new) | Previews in tabs with their commands; where a link goes |
| `crates/ui/src/pictures.rs`, `web.rs` (new) | Finding, loading and decoding images; GPUI's HTTP client over `ureq` |
| `crates/ui/src/image_viewer.rs`, `image_viewer/zoom.rs`, `image_viewer/sharp.rs` (new) | The `ImageViewer` entity; its scale and scrolling; its pixels at that scale |
| `crates/ui/src/image_previews.rs` (new) | Images in the tabs of their files, their commands, menu, zoom picker and status bar items |
| `crates/ui/src/editors/panes.rs` (new), `editors/part.rs`, `area.rs`, `groups.rs`, `dnd.rs`, `menu.rs`, `restore.rs`, `navigation.rs`, `tab_bar.rs` | What shows in place of a text in a group; splitting, moving, restoring and reopening it; the actions beside the tabs |
| `crates/ui/src/files.rs`, `files/outside.rs`, `files/auto_save.rs`, `files/encoding_picker.rs`, `files/language_picker.rs`, `user_files.rs` | Documents without a text: images and preview tabs |
| `crates/ui/src/shell.rs`, `workspace.rs`, `workbench_layout.rs`, `commands.rs`, `command_palette.rs`, `quick_access.rs`, `status_bar.rs`, `status_pickers.rs`, `explorer/menu.rs`, `editor_font.rs`, `editor_view.rs` | The shell's fields, focus and events, the commands with their titles, the zoom picker |
| `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `icons.rs` | `textLink.activeForeground`, `textPreformat.*`, `textBlockQuote.*`, `textCodeBlock.background`, `testing.iconPassed`; the image checkerboard; Lucide's icons |
| `README.md`, `docs/design/XSCode design document.md` | What works, the crate, the measurements (Task 15) |

---

### Task 1: Markdown becomes the HTML of VS Code's preview

Commits on `wip/p26-plan`: `9f6b7e7` (tests) and `940f964` (feat(markdown): the HTML of VS Code's Markdown preview).

A new crate without GPUI. `pulldown-cmark` reads the Markdown and `render` writes the HTML that VS Code's `markdown-it` writes: every block has `data-line`, every heading an id, front matter is hidden, a table or a code block, and bare addresses, line breaks and typographic signs follow the settings.

**Files:**
- Create: `crates/markdown/Cargo.toml`, `crates/markdown/src/front_matter.rs`, `crates/markdown/src/lib.rs`, `crates/markdown/src/render.rs`, `crates/markdown/src/slug.rs`
- Modify: `Cargo.lock`, `scripts/check-gpui-boundary.ps1`
- Test: `crates/markdown/src/front_matter.rs`, `crates/markdown/src/lib.rs`, `crates/markdown/src/render.rs`, `crates/markdown/src/slug.rs`

**Interfaces:**
- Consumes: nothing from earlier tasks; `pulldown-cmark`, `linkify`, `regex` and `yaml-rust2`.
- Produces: in `crates/markdown/src/lib.rs`: `struct Options { breaks, linkify, typographer: bool, front_matter: FrontMatter }`, `enum FrontMatter { Hide, CodeBlock, Table }` (see the block for the exact variants); in `render.rs`: `render(text: &str, options: &Options) -> String`, `escape()`; in `front_matter.rs`: `split(text) -> Option<(&str, usize)>`, `table(content) -> String`; in `slug.rs`: `slug(heading) -> String`, `struct SlugBuilder` (`add(&mut self, heading) -> String`).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 30cc080..b477353 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -225,6 +225,12 @@ dependencies = [
  "syn 2.0.119",
 ]
 
+[[package]]
+name = "arraydeque"
+version = "0.5.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "7d902e3d592a523def97af8f317b08ce16b7ab854c1985a0c671e6f15cebc236"
+
 [[package]]
 name = "arrayref"
 version = "0.3.9"
@@ -2439,6 +2445,15 @@ dependencies = [
  "foldhash",
 ]
 
+[[package]]
+name = "hashlink"
+version = "0.12.3"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "8fe4badf6aa94b0c8888a01da97c6c5b5757556ca683880f3bc77ff3ca3d2aae"
+dependencies = [
+ "hashbrown 0.17.2",
+]
+
 [[package]]
 name = "heapless"
 version = "0.9.4"
@@ -3085,6 +3100,15 @@ version = "0.19.4"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "4d9aae57673c1a235149777a74d152f3210ebd3e3b13346d2cdb6809e566bd3c"
 
+[[package]]
+name = "linkify"
+version = "0.12.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "19ddb16a872aaef460efdefe77da5f20e12226d220580952710c4a9d60e1aa7c"
+dependencies = [
+ "memchr",
+]
+
 [[package]]
 name = "linktime-proc-macro"
 version = "0.2.3"
@@ -3197,6 +3221,16 @@ version = "0.2.3"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "fc04a4c58212d57930a24bf47d3fa87485264a3a054e9c10e042eb373573ad3c"
 
+[[package]]
+name = "markdown"
+version = "0.0.0"
+dependencies = [
+ "linkify",
+ "pulldown-cmark",
+ "regex",
+ "yaml-rust2",
+]
+
 [[package]]
 name = "maybe-rayon"
 version = "0.1.1"
@@ -4359,6 +4393,17 @@ dependencies = [
  "syn 3.0.10",
 ]
 
+[[package]]
+name = "pulldown-cmark"
+version = "0.13.6"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "3db2be46835f013dd3f4fa7f5f7402c537787b54ebb6fe2b94bbdd7e2669bb7b"
+dependencies = [
+ "bitflags",
+ "memchr",
+ "unicase",
+]
+
 [[package]]
 name = "pxfm"
 version = "0.2.2"
@@ -5875,6 +5920,12 @@ version = "0.1.4"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "eaea85b334db583fe3274d12b4cd1880032beab409c0d774be044d4480ab9a94"
 
+[[package]]
+name = "unicase"
+version = "2.10.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "357cc3acc6a036009fd6c973ed009037c732d60d0b4f6c673e9041497482a28f"
+
 [[package]]
 name = "unicode-bidi"
 version = "0.3.18"
@@ -6903,6 +6954,16 @@ version = "0.8.0"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "7a5a4b21e1a62b67a2970e6831bc091d7b87e119e7f9791aef9702e3bef04448"
 
+[[package]]
+name = "yaml-rust2"
+version = "0.13.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "4a8af4469040402b7fe43c26575bab9a3069f0717c4a2931ecf4fb8728ee4cec"
+dependencies = [
+ "arraydeque",
+ "hashlink",
+]
+
 [[package]]
 name = "yazi"
 version = "0.2.2"
diff --git a/crates/markdown/Cargo.toml b/crates/markdown/Cargo.toml
new file mode 100644
index 0000000..216696f
--- /dev/null
+++ b/crates/markdown/Cargo.toml
@@ -0,0 +1,15 @@
+[package]
+name = "markdown"
+version.workspace = true
+edition.workspace = true
+rust-version.workspace = true
+publish.workspace = true
+
+[lints]
+workspace = true
+
+[dependencies]
+linkify = "0.12.0"
+pulldown-cmark = { version = "0.13.6", default-features = false }
+regex = "1.13.2"
+yaml-rust2 = { version = "0.13.2", default-features = false }
diff --git a/crates/markdown/src/front_matter.rs b/crates/markdown/src/front_matter.rs
new file mode 100644
index 0000000..11180e1
--- /dev/null
+++ b/crates/markdown/src/front_matter.rs
@@ -0,0 +1,56 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn front_matter_is_between_two_marker_lines_at_the_start() {
+        let text = "---\ntitle: Hello\n---\n\n# World";
+        assert_eq!(split(text), Some(("title: Hello", 21)));
+        assert_eq!(split("---  \r\na: 1\r\n---\r\nx"), Some(("a: 1", 18)));
+        assert_eq!(split("---\n---\n"), Some(("", 8)));
+        assert_eq!(split("\n---\na: 1\n---"), None);
+        assert_eq!(split("---\ntitle: Hello\n\n# World"), None);
+        assert_eq!(split("---\na: 1\n ---\n"), None);
+    }
+
+    #[test]
+    fn every_kind_of_value_shows_as_in_vs_code() {
+        let content = "text: a <b>\nnumber: 1.0\nyes: True\nnothing: ~\nquoted: \"1.0\"\n\
+                       list: [a, b]\nempty: []\nmap:\n  a: 1\n  b:\n    - c\n";
+        assert_eq!(
+            table(content),
+            "<table class=\"frontmatter\"><tbody>\
+             <tr><th>text</th><td>a &lt;b&gt;</td></tr>\
+             <tr><th>number</th><td>1</td></tr>\
+             <tr><th>yes</th><td>true</td></tr>\
+             <tr><th>nothing</th><td></td></tr>\
+             <tr><th>quoted</th><td>1.0</td></tr>\
+             <tr><th>list</th><td><ul><li>a</li><li>b</li></ul></td></tr>\
+             <tr><th>empty</th><td></td></tr>\
+             <tr><th>map</th><td><code>a: 1\nb:\n  - c</code></td></tr>\
+             </tbody></table>\n"
+        );
+        assert_eq!(table(""), "");
+        assert!(table("just text").contains("<th></th><td>just text</td>"));
+    }
+
+    #[test]
+    fn yaml_that_cannot_be_read_says_why() {
+        let html = table("foo: [unclosed");
+        assert!(html.starts_with("<div class=\"frontmatter-error\"><strong>Failed to parse"));
+        assert!(table("a: 1\na: 2").contains("Map keys must be unique"));
+    }
+
+    #[test]
+    fn aliases_of_aliases_are_not_copied_without_end() {
+        let mut content = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
+        for level in 1..12 {
+            let before = level - 1;
+            let aliases = vec![format!("*a{before}"); 10].join(", ");
+            content.push_str(&format!("a{level}: &a{level} [{aliases}]\n"));
+        }
+        assert!(table(&content).contains("too many values"));
+        let deep = "[".repeat(5_000);
+        assert!(table(&deep).contains("frontmatter-error"));
+    }
+}
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
new file mode 100644
index 0000000..bcb7243
--- /dev/null
+++ b/crates/markdown/src/lib.rs
@@ -0,0 +1,40 @@
+//! Markdown as VS Code's preview reads it, without drawing it: [`render`] makes the HTML that
+//! VS Code 1.150.0's `extensions/markdown-language-features/src/markdownEngine.ts` makes (MIT,
+//! Copyright (c) Microsoft Corporation), with the line of every block.
+
+mod front_matter;
+mod render;
+mod slug;
+
+
+/// `markdown.preview.frontMatter`: how the YAML at the start of a file shows.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum FrontMatter {
+    Hide,
+    CodeBlock,
+    #[default]
+    Table,
+}
+
+/// The settings that change what the preview reads.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Options {
+    /// `markdown.preview.breaks`: a line break in a paragraph is one in the preview.
+    pub breaks: bool,
+    /// `markdown.preview.linkify`: text like a URL is a link.
+    pub linkify: bool,
+    /// `markdown.preview.typographer`: curly quotes, dashes and signs such as `(c)`.
+    pub typographer: bool,
+    pub front_matter: FrontMatter,
+}
+
+impl Default for Options {
+    fn default() -> Self {
+        Self {
+            breaks: false,
+            linkify: true,
+            typographer: false,
+            front_matter: FrontMatter::Table,
+        }
+    }
+}
diff --git a/crates/markdown/src/render.rs b/crates/markdown/src/render.rs
new file mode 100644
index 0000000..8da414b
--- /dev/null
+++ b/crates/markdown/src/render.rs
@@ -0,0 +1,159 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn html(text: &str) -> String {
+        render(text, &Options::default())
+    }
+
+    fn with(text: &str, set: impl Fn(&mut Options)) -> String {
+        let mut options = Options::default();
+        set(&mut options);
+        render(text, &options)
+    }
+
+    // `engine.test.ts`
+
+    #[test]
+    fn renders_a_document() {
+        assert_eq!(
+            html("# hello\n\nworld!"),
+            "<h1 data-line=\"0\" class=\"code-line\" dir=\"auto\" id=\"hello\">hello</h1>\n\
+             <p data-line=\"2\" class=\"code-line\" dir=\"auto\">world!</p>\n"
+        );
+    }
+
+    #[test]
+    fn renders_all_images() {
+        let input = "![](img.png) [](no-img.png) ![](http://example.org/img.png) ![](img.png) \
+                     ![](./img2.png)";
+        assert_eq!(
+            html(input),
+            "<p data-line=\"0\" class=\"code-line\" dir=\"auto\">\
+             <img src=\"img.png\" alt=\"\" data-src=\"img.png\"> \
+             <a href=\"no-img.png\" data-href=\"no-img.png\"></a> \
+             <img src=\"http://example.org/img.png\" alt=\"\" data-src=\"http://example.org/img.png\"> \
+             <img src=\"img.png\" alt=\"\" data-src=\"img.png\"> \
+             <img src=\"./img2.png\" alt=\"\" data-src=\"./img2.png\"></p>\n"
+        );
+    }
+
+    const FRONT_MATTER: &str = "---\ntitle: Hello\n---\n\n# World";
+    const WORLD: &str =
+        "<h1 data-line=\"4\" class=\"code-line\" dir=\"auto\" id=\"world\">World</h1>\n";
+
+    #[test]
+    fn hides_front_matter() {
+        let html = with(FRONT_MATTER, |o| o.front_matter = FrontMatter::Hide);
+        assert_eq!(html, WORLD);
+    }
+
+    #[test]
+    fn renders_front_matter_as_a_code_block() {
+        let html = with(FRONT_MATTER, |o| o.front_matter = FrontMatter::CodeBlock);
+        assert_eq!(
+            html,
+            format!(
+                "<pre class=\"frontmatter hljs\"><code class=\"language-yaml\">title: Hello</code>\
+                 </pre>\n{WORLD}"
+            )
+        );
+    }
+
+    #[test]
+    fn renders_front_matter_as_a_table() {
+        assert_eq!(
+            html(FRONT_MATTER),
+            format!(
+                "<table class=\"frontmatter\"><tbody><tr><th>title</th><td>Hello</td></tr></tbody>\
+                 </table>\n{WORLD}"
+            )
+        );
+    }
+
+    #[test]
+    fn shows_an_error_for_front_matter_that_is_not_yaml() {
+        let html = html("---\nfoo: [unclosed\n---\n\n# Body");
+        assert!(html.contains("<div class=\"frontmatter-error\""), "{html}");
+        assert!(html.contains("<h1 data-line=\"4\""), "{html}");
+    }
+
+    #[test]
+    fn ignores_front_matter_after_the_start_or_without_an_end() {
+        for text in [
+            "# World\n\n---\ntitle: Hello\n---",
+            "---\ntitle: Hello\n\n# World",
+        ] {
+            assert!(!html(text).contains("frontmatter"), "{text}");
+        }
+    }
+
+    // Our own.
+
+    #[test]
+    fn every_block_has_its_line() {
+        let text = "> quote\n\n3. a\n4. b\n\n   c\n\n```rust x\nfn a() {}\n```\n\n---\n\n\
+                    | a | b |\n|--:|:-:|\n| 1 | 2 |\n\n<b>raw</b>\n";
+        let html = html(text);
+        for part in [
+            "<blockquote data-line=\"0\"",
+            "<ol start=\"3\" data-line=\"2\"",
+            "<li data-line=\"3\"",
+            "<p data-line=\"5\"",
+            "<pre><code data-line=\"7\" class=\"code-line language-rust\" dir=\"auto\">fn a() {}\n</code></pre>",
+            "<hr data-line=\"11\"",
+            "<table data-line=\"13\"",
+            "<th style=\"text-align:right\">a</th><th style=\"text-align:center\">b</th>",
+            "<tr data-line=\"15\"",
+        ] {
+            assert!(html.contains(part), "no {part} in {html}");
+        }
+    }
+
+    #[test]
+    fn a_line_break_is_a_break_with_the_setting() {
+        assert!(html("a\nb").contains("a\nb"));
+        assert!(with("a\nb", |o| o.breaks = true).contains("a<br>\nb"));
+        assert!(html("a  \nb").contains("a<br>\nb"));
+    }
+
+    #[test]
+    fn urls_and_mail_addresses_are_links_with_the_setting() {
+        let link = "<a href=\"https://a.example/x\" data-href=\"https://a.example/x\">\
+                    https://a.example/x</a>";
+        assert!(html("see https://a.example/x.").contains(&format!("see {link}.")));
+        assert!(html("to me@a.example").contains("href=\"mailto:me@a.example\""));
+        // Not without a scheme, nor in a link or in code.
+        assert!(!html("see a.example/x").contains("<a"));
+        assert_eq!(html("[https://a.example/x](y)").matches("<a").count(), 1);
+        assert_eq!(
+            html("<a href=\"y\">https://b.example</a> z")
+                .matches("<a")
+                .count(),
+            1
+        );
+        assert!(!html("`https://a.example/x`").contains("<a"));
+        assert!(!with("https://a.example/x", |o| o.linkify = false).contains("<a"));
+    }
+
+    #[test]
+    fn the_typographer_makes_quotes_dashes_and_signs() {
+        let text = "\"a\" -- b... (c) +-1";
+        assert!(html(text).contains("&quot;a&quot; -- b... (c) +-1"));
+        let made = with(text, |o| o.typographer = true);
+        assert!(made.contains("“a” – b… © ±1"), "{made}");
+    }
+
+    #[test]
+    fn one_tilde_is_text_and_two_strike_through() {
+        assert!(html("~~a~~").contains("<s>a</s>"));
+        assert!(html("~a~").contains("~a~"));
+    }
+
+    #[test]
+    fn headings_take_their_id_from_their_plain_text() {
+        let html = html("# A `b` *c* ![d](e)\n\n# A `b` *c* ![d](e)");
+        assert!(html.contains("id=\"a-b-c-d\""), "{html}");
+        assert!(html.contains("id=\"a-b-c-d-1\""), "{html}");
+    }
+}
diff --git a/crates/markdown/src/slug.rs b/crates/markdown/src/slug.rs
new file mode 100644
index 0000000..42dad31
--- /dev/null
+++ b/crates/markdown/src/slug.rs
@@ -0,0 +1,24 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn a_heading_is_lower_case_with_dashes_and_without_signs() {
+        assert_eq!(slug("Hello World"), "hello-world");
+        assert_eq!(slug("  What's new?  "), "whats-new");
+        assert_eq!(slug("a_b - c.d (e)"), "a_b---cd-e");
+        assert_eq!(slug("Größe & Maß"), "größe--maß");
+        assert_eq!(slug("日本語 の 見出し"), "日本語-の-見出し");
+        assert_eq!(slug("🚀 Start"), "-start");
+        assert_eq!(slug("x² ½"), "x-");
+    }
+
+    #[test]
+    fn a_heading_said_twice_is_numbered() {
+        let mut slugs = SlugBuilder::default();
+        assert_eq!(slugs.add("Usage"), "usage");
+        assert_eq!(slugs.add("Usage"), "usage-1");
+        assert_eq!(slugs.add("usage"), "usage-2");
+        assert_eq!(slugs.add("Other"), "other");
+    }
+}
diff --git a/scripts/check-gpui-boundary.ps1 b/scripts/check-gpui-boundary.ps1
index f6ef6f0..8c89ca6 100644
--- a/scripts/check-gpui-boundary.ps1
+++ b/scripts/check-gpui-boundary.ps1
@@ -14,7 +14,7 @@ $ErrorActionPreference = 'Stop'
 $gpuiCrates = @('gpui', 'gpui_platform')
 # Keep in step with the Global Constraints of the P03 plan and the CI linux job.
 $uiFree = @('agent', 'ai', 'backend', 'bench', 'buffer', 'editor', 'encoding', 'exthost',
-    'fuzzy', 'git', 'lsp', 'search', 'settings', 'state', 'syntax', 'terminal', 'theme')
+    'fuzzy', 'git', 'lsp', 'markdown', 'search', 'settings', 'state', 'syntax', 'terminal', 'theme')
 
 $json = cargo metadata --format-version 1 --no-deps --locked
 if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p markdown`.
Expect: does not compile: "cannot find function `render` in this scope", and the same for `slug`, `split`, `table`, and the types `Options`, `FrontMatter` and `SlugBuilder`.

Commit the tests alone:

```text
test(markdown): the HTML of VS Code's Markdown preview
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/markdown/src/front_matter.rs b/crates/markdown/src/front_matter.rs
index 11180e1..95b62d8 100644
--- a/crates/markdown/src/front_matter.rs
+++ b/crates/markdown/src/front_matter.rs
@@ -1,3 +1,265 @@
+//! The YAML between `---` lines at the start of a file, as VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/extensions/yamlPreamble/yamlPreamble.ts` reads and
+//! shows it (MIT, Copyright (c) Microsoft Corporation).
+
+use yaml_rust2::parser::{Event, Parser};
+use yaml_rust2::scanner::TScalarStyle;
+
+use crate::render::escape;
+
+const MARKER: &str = "---";
+/// The most values one file may make: an alias copies what it names, and a few lines of aliases
+/// of aliases would copy it billions of times.
+const MAX_VALUES: usize = 10_000;
+/// How deep lists and maps may be in each other.
+const MAX_DEPTH: usize = 64;
+
+/// The YAML at the start of the text and where the Markdown after it starts, when the text begins
+/// with `---` and another line is `---` too.
+pub fn split(text: &str) -> Option<(&str, usize)> {
+    let mut lines = text.split_inclusive('\n');
+    let first = lines.next()?;
+    if first.trim_end() != MARKER {
+        return None;
+    }
+    let start = first.len();
+    let mut at = start;
+    for line in lines {
+        if line.trim_end() == MARKER {
+            return Some((
+                text[start..at].trim_end_matches(['\n', '\r']),
+                at + line.len(),
+            ));
+        }
+        at += line.len();
+    }
+    None
+}
+
+/// `renderAsTable`: a row per key, or why the YAML cannot be read.
+pub fn table(content: &str) -> String {
+    let entries = match parse(content) {
+        Err(error) => {
+            return format!(
+                "<div class=\"frontmatter-error\"><strong>Failed to parse frontmatter</strong>\
+                 <pre>{}</pre></div>\n",
+                escape(&error)
+            );
+        }
+        Ok(Value::Null) => return String::new(),
+        Ok(Value::Map(entries)) => entries,
+        Ok(other) => vec![(String::new(), other)],
+    };
+    if entries.is_empty() {
+        return String::new();
+    }
+    let rows: String = entries
+        .iter()
+        .map(|(key, value)| format!("<tr><th>{}</th><td>{}</td></tr>", escape(key), cell(value)))
+        .collect();
+    format!("<table class=\"frontmatter\"><tbody>{rows}</tbody></table>\n")
+}
+
+/// `formatValueHtml`
+fn cell(value: &Value) -> String {
+    match value {
+        Value::Null => String::new(),
+        Value::Scalar(text) => escape(text),
+        Value::List(values) if values.is_empty() => String::new(),
+        Value::List(values) => {
+            let items: String = values
+                .iter()
+                .map(|value| format!("<li>{}</li>", cell(value)))
+                .collect();
+            format!("<ul>{items}</ul>")
+        }
+        Value::Map(_) => {
+            let mut text = String::new();
+            write(value, 0, &mut text);
+            format!("<code>{}</code>", escape(text.trim_end()))
+        }
+    }
+}
+
+/// `yaml.stringify` of a map in a cell.
+fn write(value: &Value, indent: usize, out: &mut String) {
+    let pad = "  ".repeat(indent);
+    let nested = |value: &Value, out: &mut String| match value {
+        Value::Null => out.push_str(" null\n"),
+        Value::Scalar(text) => {
+            out.push(' ');
+            out.push_str(text);
+            out.push('\n');
+        }
+        Value::List(values) if values.is_empty() => out.push_str(" []\n"),
+        Value::Map(entries) if entries.is_empty() => out.push_str(" {}\n"),
+        _ => {
+            out.push('\n');
+            write(value, indent + 1, out);
+        }
+    };
+    match value {
+        Value::Map(entries) => {
+            for (key, value) in entries {
+                out.push_str(&format!("{pad}{key}:"));
+                nested(value, out);
+            }
+        }
+        Value::List(values) => {
+            for value in values {
+                out.push_str(&format!("{pad}-"));
+                nested(value, out);
+            }
+        }
+        Value::Null | Value::Scalar(_) => {}
+    }
+}
+
+#[derive(Debug, Clone, PartialEq)]
+enum Value {
+    Null,
+    /// As JavaScript's `String` writes it.
+    Scalar(String),
+    List(Vec<Value>),
+    Map(Vec<(String, Value)>),
+}
+
+impl Value {
+    fn count(&self) -> usize {
+        1 + match self {
+            Value::Null | Value::Scalar(_) => 0,
+            Value::List(values) => values.iter().map(Value::count).sum(),
+            Value::Map(entries) => entries.iter().map(|(_, value)| value.count()).sum(),
+        }
+    }
+
+    fn key(self) -> String {
+        match self {
+            Value::Null => String::new(),
+            Value::Scalar(text) => text,
+            other => {
+                let mut text = String::new();
+                write(&other, 0, &mut text);
+                text.trim_end().to_owned()
+            }
+        }
+    }
+}
+
+/// A plain scalar as YAML 1.2's core schema and then JavaScript read it.
+fn plain(text: String) -> Value {
+    match text.as_str() {
+        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
+        "True" | "TRUE" => Value::Scalar("true".into()),
+        "False" | "FALSE" => Value::Scalar("false".into()),
+        _ => {
+            let number = text.bytes().all(|b| b"0123456789+-.eE".contains(&b))
+                && text.bytes().any(|b| b.is_ascii_digit());
+            match text.parse::<f64>() {
+                Ok(value) if number && value.is_finite() && value.abs() < 1e21 => {
+                    Value::Scalar(value.to_string())
+                }
+                _ => Value::Scalar(text),
+            }
+        }
+    }
+}
+
+struct Reader<'a> {
+    parser: Parser<std::str::Chars<'a>>,
+    anchors: std::collections::HashMap<usize, Value>,
+    count: usize,
+}
+
+impl Reader<'_> {
+    fn next(&mut self) -> Result<Event, String> {
+        match self.parser.next_token() {
+            Ok((event, _)) => Ok(event),
+            Err(error) => Err(error.to_string()),
+        }
+    }
+
+    fn counted(&mut self, values: usize) -> Result<(), String> {
+        self.count = self.count.saturating_add(values);
+        if self.count > MAX_VALUES {
+            return Err("There are too many values.".into());
+        }
+        Ok(())
+    }
+
+    fn value(&mut self, event: Event, depth: usize) -> Result<Value, String> {
+        if depth > MAX_DEPTH {
+            return Err("The values are nested too deeply.".into());
+        }
+        self.counted(1)?;
+        let (value, anchor) = match event {
+            Event::Alias(id) => {
+                let value = self
+                    .anchors
+                    .get(&id)
+                    .cloned()
+                    .ok_or("An alias names an anchor that is not finished.")?;
+                self.counted(value.count())?;
+                return Ok(value);
+            }
+            Event::Scalar(text, style, anchor, _) => {
+                let value = match style {
+                    TScalarStyle::Plain => plain(text),
+                    _ => Value::Scalar(text),
+                };
+                (value, anchor)
+            }
+            Event::SequenceStart(anchor, _) => {
+                let mut values = Vec::new();
+                loop {
+                    match self.next()? {
+                        Event::SequenceEnd => break,
+                        event => values.push(self.value(event, depth + 1)?),
+                    }
+                }
+                (Value::List(values), anchor)
+            }
+            Event::MappingStart(anchor, _) => {
+                let mut entries: Vec<(String, Value)> = Vec::new();
+                loop {
+                    let key = match self.next()? {
+                        Event::MappingEnd => break,
+                        event => self.value(event, depth + 1)?.key(),
+                    };
+                    let event = self.next()?;
+                    let value = self.value(event, depth + 1)?;
+                    if entries.iter().any(|(other, _)| *other == key) {
+                        return Err("Map keys must be unique.".into());
+                    }
+                    entries.push((key, value));
+                }
+                (Value::Map(entries), anchor)
+            }
+            _ => return Ok(Value::Null),
+        };
+        if anchor > 0 {
+            self.anchors.insert(anchor, value.clone());
+        }
+        Ok(value)
+    }
+}
+
+fn parse(content: &str) -> Result<Value, String> {
+    let mut reader = Reader {
+        parser: Parser::new_from_str(content),
+        anchors: std::collections::HashMap::new(),
+        count: 0,
+    };
+    let mut document = Value::Null;
+    loop {
+        match reader.next()? {
+            Event::StreamEnd => return Ok(document),
+            Event::StreamStart | Event::DocumentStart | Event::DocumentEnd | Event::Nothing => {}
+            event => document = reader.value(event, 0)?,
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
index bcb7243..66724f2 100644
--- a/crates/markdown/src/lib.rs
+++ b/crates/markdown/src/lib.rs
@@ -6,6 +6,8 @@ mod front_matter;
 mod render;
 mod slug;
 
+pub use render::render;
+pub use slug::{SlugBuilder, slug};
 
 /// `markdown.preview.frontMatter`: how the YAML at the start of a file shows.
 #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
diff --git a/crates/markdown/src/render.rs b/crates/markdown/src/render.rs
index 8da414b..e8266bd 100644
--- a/crates/markdown/src/render.rs
+++ b/crates/markdown/src/render.rs
@@ -1,3 +1,429 @@
+//! Markdown as HTML: `MarkdownItEngine.render` of VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/markdownEngine.ts` (MIT, Copyright (c) Microsoft
+//! Corporation), with `pulldown-cmark` in place of `markdown-it`. Every block has the line it
+//! starts on (`pluginSourceMap`), every heading an id, and raw HTML goes through as it is.
+
+use linkify::{LinkFinder, LinkKind};
+use pulldown_cmark::{
+    Alignment, CodeBlockKind, Event, LinkType, Options as Extensions, Parser, Tag, TagEnd,
+    TextMergeWithOffset,
+};
+
+use crate::slug::SlugBuilder;
+use crate::{FrontMatter, Options, front_matter};
+
+/// `escapeHtml`
+pub(crate) fn escape(text: &str) -> String {
+    let mut out = String::with_capacity(text.len());
+    for c in text.chars() {
+        match c {
+            '&' => out.push_str("&amp;"),
+            '<' => out.push_str("&lt;"),
+            '>' => out.push_str("&gt;"),
+            '"' => out.push_str("&quot;"),
+            _ => out.push(c),
+        }
+    }
+    out
+}
+
+/// The HTML of a Markdown document.
+pub fn render(text: &str, options: &Options) -> String {
+    let mut out = String::with_capacity(text.len() * 3 / 2);
+    let start = match front_matter::split(text) {
+        Some((content, end)) => {
+            match options.front_matter {
+                FrontMatter::Hide => {}
+                FrontMatter::CodeBlock => out.push_str(&format!(
+                    "<pre class=\"frontmatter hljs\"><code class=\"language-yaml\">{}</code></pre>\n",
+                    escape(content)
+                )),
+                FrontMatter::Table => out.push_str(&front_matter::table(content)),
+            }
+            end
+        }
+        None => 0,
+    };
+    let mut extensions = Extensions::ENABLE_TABLES | Extensions::ENABLE_STRIKETHROUGH;
+    if options.typographer {
+        extensions |= Extensions::ENABLE_SMART_PUNCTUATION;
+    }
+    let body = &text[start..];
+    let mut writer = Writer {
+        body,
+        start,
+        options,
+        // The line starts, for the line of an offset.
+        lines: std::iter::once(0)
+            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
+            .collect(),
+        slugs: SlugBuilder::default(),
+        heading: None,
+        links: 0,
+        images: Vec::new(),
+        aligns: Vec::new(),
+        column: 0,
+        in_head: false,
+        code: false,
+        strikes: Vec::new(),
+        out,
+    };
+    let events = Parser::new_ext(body, extensions).into_offset_iter();
+    for (event, range) in TextMergeWithOffset::new(events) {
+        writer.event(event, range);
+    }
+    writer.out
+}
+
+struct Writer<'a> {
+    body: &'a str,
+    start: usize,
+    options: &'a Options,
+    lines: Vec<usize>,
+    slugs: SlugBuilder,
+    /// A heading being written: where it starts in the output, its line, and its plain text.
+    heading: Option<(usize, usize, String)>,
+    /// How many links the text is in, Markdown's and HTML's.
+    links: usize,
+    /// The images being written, whose text is their `alt`: `src`, title and `alt`.
+    images: Vec<(String, String, String)>,
+    aligns: Vec<Alignment>,
+    column: usize,
+    in_head: bool,
+    /// In a code block.
+    code: bool,
+    /// The strikethroughs the text is in: whether each has two tildes.
+    strikes: Vec<bool>,
+    out: String,
+}
+
+impl Writer<'_> {
+    fn line(&self, at: usize) -> usize {
+        let at = self.start + at;
+        self.lines.partition_point(|start| *start <= at) - 1
+    }
+
+    /// The attributes `pluginSourceMap` gives a block.
+    fn source(&self, at: usize) -> String {
+        let line = self.line(at);
+        format!(" data-line=\"{line}\" class=\"code-line\" dir=\"auto\"")
+    }
+
+    fn open(&mut self, tag: &str, at: usize) {
+        let source = self.source(at);
+        self.out.push_str(&format!("<{tag}{source}>"));
+    }
+
+    fn event(&mut self, event: Event, range: std::ops::Range<usize>) {
+        let at = range.start;
+        // The text of an image is its `alt`.
+        if let Some((_, _, alt)) = self.images.last_mut() {
+            match &event {
+                Event::Text(text) | Event::Code(text) => {
+                    alt.push_str(text);
+                    if let Some((_, _, plain)) = &mut self.heading {
+                        plain.push_str(text);
+                    }
+                    return;
+                }
+                Event::SoftBreak | Event::HardBreak => {
+                    alt.push('\n');
+                    return;
+                }
+                Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => {}
+                _ => return,
+            }
+        }
+        match event {
+            Event::Start(tag) => self.start_tag(tag, at),
+            Event::End(tag) => self.end_tag(tag),
+            Event::Text(text) => self.write_text(&text),
+            Event::Code(text) => {
+                if let Some((_, _, plain)) = &mut self.heading {
+                    plain.push_str(&text);
+                }
+                self.out
+                    .push_str(&format!("<code>{}</code>", escape(&text)));
+            }
+            Event::Html(html) => self.out.push_str(&html),
+            Event::InlineHtml(html) => {
+                let lower = html.to_ascii_lowercase();
+                if lower.starts_with("<a ") || lower == "<a>" {
+                    self.links += 1;
+                } else if lower.starts_with("</a") {
+                    self.links = self.links.saturating_sub(1);
+                }
+                self.out.push_str(&html);
+            }
+            Event::SoftBreak if self.options.breaks => self.out.push_str("<br>\n"),
+            Event::SoftBreak => self.out.push('\n'),
+            Event::HardBreak => self.out.push_str("<br>\n"),
+            Event::Rule => {
+                self.open("hr", at);
+                self.out.push('\n');
+            }
+            // Not turned on: GitHub's, which VS Code's preview does not have either.
+            Event::InlineMath(_)
+            | Event::DisplayMath(_)
+            | Event::FootnoteReference(_)
+            | Event::TaskListMarker(_) => {}
+        }
+    }
+
+    fn start_tag(&mut self, tag: Tag, at: usize) {
+        match tag {
+            Tag::Paragraph => self.open("p", at),
+            Tag::Heading { .. } => {
+                self.heading = Some((self.out.len(), self.line(at), String::new()));
+            }
+            Tag::BlockQuote(_) => {
+                self.open("blockquote", at);
+                self.out.push('\n');
+            }
+            Tag::CodeBlock(kind) => {
+                let language = match &kind {
+                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or(""),
+                    CodeBlockKind::Indented => "",
+                };
+                let class = if language.is_empty() {
+                    "code-line".to_owned()
+                } else {
+                    format!("code-line language-{}", escape(language))
+                };
+                let line = self.line(at);
+                self.code = true;
+                self.out.push_str(&format!(
+                    "<pre><code data-line=\"{line}\" class=\"{class}\" dir=\"auto\">"
+                ));
+            }
+            // A marker for its line, as VS Code's `html_block` renderer.
+            Tag::HtmlBlock => {
+                let source = self.source(at);
+                self.out.push_str(&format!("<div{source}></div>\n"));
+            }
+            Tag::List(None | Some(1)) => {
+                self.open(
+                    if matches!(tag, Tag::List(None)) {
+                        "ul"
+                    } else {
+                        "ol"
+                    },
+                    at,
+                );
+                self.out.push('\n');
+            }
+            Tag::List(Some(first)) => {
+                let source = self.source(at);
+                self.out
+                    .push_str(&format!("<ol start=\"{first}\"{source}>\n"));
+            }
+            Tag::Item => self.open("li", at),
+            Tag::Table(aligns) => {
+                self.aligns = aligns;
+                self.open("table", at);
+                self.out.push('\n');
+            }
+            Tag::TableHead => {
+                self.in_head = true;
+                self.column = 0;
+                self.open("thead", at);
+                self.open("tr", at);
+            }
+            Tag::TableRow => {
+                self.column = 0;
+                self.open("tr", at);
+            }
+            Tag::TableCell => {
+                let tag = if self.in_head { "th" } else { "td" };
+                let align = match self.aligns.get(self.column) {
+                    Some(Alignment::Left) => " style=\"text-align:left\"",
+                    Some(Alignment::Center) => " style=\"text-align:center\"",
+                    Some(Alignment::Right) => " style=\"text-align:right\"",
+                    _ => "",
+                };
+                self.column += 1;
+                self.out.push_str(&format!("<{tag}{align}>"));
+            }
+            Tag::Emphasis => self.out.push_str("<em>"),
+            Tag::Strong => self.out.push_str("<strong>"),
+            Tag::Strikethrough => {
+                // `markdown-it` takes two tildes only.
+                let double = self.body[at..].starts_with("~~");
+                self.strikes.push(double);
+                self.out.push_str(if double { "<s>" } else { "~" });
+            }
+            Tag::Link {
+                link_type,
+                dest_url,
+                title,
+                ..
+            } => {
+                self.links += 1;
+                let href = match link_type {
+                    LinkType::Email => format!("mailto:{dest_url}"),
+                    _ => dest_url.to_string(),
+                };
+                let href = escape(&href);
+                let title = if title.is_empty() {
+                    String::new()
+                } else {
+                    format!(" title=\"{}\"", escape(&title))
+                };
+                self.out
+                    .push_str(&format!("<a href=\"{href}\"{title} data-href=\"{href}\">"));
+            }
+            Tag::Image {
+                dest_url, title, ..
+            } => self
+                .images
+                .push((dest_url.to_string(), title.to_string(), String::new())),
+            // Not turned on.
+            Tag::FootnoteDefinition(_)
+            | Tag::DefinitionList
+            | Tag::DefinitionListTitle
+            | Tag::DefinitionListDefinition
+            | Tag::Superscript
+            | Tag::Subscript
+            | Tag::MetadataBlock(_) => {}
+        }
+    }
+
+    fn end_tag(&mut self, tag: TagEnd) {
+        match tag {
+            TagEnd::Paragraph => self.out.push_str("</p>\n"),
+            TagEnd::Heading(level) => {
+                let Some((start, line, plain)) = self.heading.take() else {
+                    return;
+                };
+                let level = level as usize;
+                let id = self.slugs.add(&plain);
+                let open = format!(
+                    "<h{level} data-line=\"{line}\" class=\"code-line\" dir=\"auto\" id=\"{}\">",
+                    escape(&id)
+                );
+                self.out.insert_str(start, &open);
+                self.out.push_str(&format!("</h{level}>\n"));
+            }
+            TagEnd::BlockQuote(_) => self.out.push_str("</blockquote>\n"),
+            TagEnd::CodeBlock => {
+                self.code = false;
+                self.out.push_str("</code></pre>\n");
+            }
+            TagEnd::List(ordered) => {
+                self.out
+                    .push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
+            }
+            TagEnd::Item => self.out.push_str("</li>\n"),
+            TagEnd::Table => self.out.push_str("</tbody></table>\n"),
+            TagEnd::TableHead => {
+                self.in_head = false;
+                self.out.push_str("</tr></thead>\n<tbody>");
+            }
+            TagEnd::TableRow => self.out.push_str("</tr>\n"),
+            TagEnd::TableCell => {
+                self.out
+                    .push_str(if self.in_head { "</th>" } else { "</td>" });
+            }
+            TagEnd::Emphasis => self.out.push_str("</em>"),
+            TagEnd::Strong => self.out.push_str("</strong>"),
+            TagEnd::Strikethrough => {
+                let double = self.strikes.pop().unwrap_or(false);
+                self.out.push_str(if double { "</s>" } else { "~" });
+            }
+            TagEnd::Link => {
+                self.links = self.links.saturating_sub(1);
+                self.out.push_str("</a>");
+            }
+            TagEnd::Image => {
+                let Some((src, title, alt)) = self.images.pop() else {
+                    return;
+                };
+                if let Some((_, _, outer)) = self.images.last_mut() {
+                    outer.push_str(&alt);
+                    return;
+                }
+                let src = escape(&src);
+                let title = if title.is_empty() {
+                    String::new()
+                } else {
+                    format!(" title=\"{}\"", escape(&title))
+                };
+                self.out.push_str(&format!(
+                    "<img src=\"{src}\" alt=\"{}\"{title} data-src=\"{src}\">",
+                    escape(&alt)
+                ));
+            }
+            TagEnd::HtmlBlock
+            | TagEnd::FootnoteDefinition
+            | TagEnd::DefinitionList
+            | TagEnd::DefinitionListTitle
+            | TagEnd::DefinitionListDefinition
+            | TagEnd::Superscript
+            | TagEnd::Subscript
+            | TagEnd::MetadataBlock(_) => {}
+        }
+    }
+
+    fn write_text(&mut self, text: &str) {
+        if self.code {
+            self.out.push_str(&escape(text));
+            return;
+        }
+        let replaced;
+        let text = if self.options.typographer {
+            replaced = signs(text);
+            &replaced
+        } else {
+            text
+        };
+        if let Some((_, _, plain)) = &mut self.heading {
+            plain.push_str(text);
+        }
+        if !self.options.linkify || self.links > 0 {
+            self.out.push_str(&escape(text));
+            return;
+        }
+        for span in LinkFinder::new().spans(text) {
+            let shown = escape(span.as_str());
+            let href = match span.kind() {
+                Some(LinkKind::Email) => Some(format!("mailto:{shown}")),
+                // The schemes of `linkify-it`; without one it is no link (`fuzzyLink: false`).
+                Some(LinkKind::Url) => {
+                    let lower = shown.to_ascii_lowercase();
+                    ["http://", "https://", "ftp://"]
+                        .iter()
+                        .any(|scheme| lower.starts_with(scheme))
+                        .then(|| shown.clone())
+                }
+                _ => None,
+            };
+            match href {
+                Some(href) => self.out.push_str(&format!(
+                    "<a href=\"{href}\" data-href=\"{href}\">{shown}</a>"
+                )),
+                None => self.out.push_str(&shown),
+            }
+        }
+    }
+}
+
+/// The signs `markdown-it`'s typographer makes besides quotes, dashes and dots.
+fn signs(text: &str) -> String {
+    let mut out = text.to_owned();
+    for (from, to) in [
+        ("(c)", "©"),
+        ("(C)", "©"),
+        ("(r)", "®"),
+        ("(R)", "®"),
+        ("(tm)", "™"),
+        ("(TM)", "™"),
+        ("+-", "±"),
+    ] {
+        out = out.replace(from, to);
+    }
+    out
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/markdown/src/slug.rs b/crates/markdown/src/slug.rs
index 42dad31..b06e0b9 100644
--- a/crates/markdown/src/slug.rs
+++ b/crates/markdown/src/slug.rs
@@ -1,3 +1,42 @@
+//! The ids of headings, as VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/slugify.ts` makes them, after GitHub's (MIT,
+//! Copyright (c) Microsoft Corporation).
+
+use std::collections::HashMap;
+use std::sync::LazyLock;
+
+use regex::Regex;
+
+/// `githubSlugReplaceRegex`, by what its ranges are: everything but letters, marks, digits, `_`
+/// and its like, `-` and the space.
+static REMOVED: LazyLock<Regex> = LazyLock::new(|| {
+    Regex::new(r"[^\p{Alphabetic}\p{M}\p{Nd}\p{Nl}\p{Pc}\- ]").expect("a valid pattern")
+});
+
+/// The slug of a heading's text.
+pub fn slug(heading: &str) -> String {
+    let lower = heading.trim().to_lowercase();
+    REMOVED.replace_all(&lower, "").replace(' ', "-")
+}
+
+/// Makes the slugs of a document's headings: the second heading with the same text ends in `-1`.
+#[derive(Debug, Default)]
+pub struct SlugBuilder {
+    seen: HashMap<String, usize>,
+}
+
+impl SlugBuilder {
+    pub fn add(&mut self, heading: &str) -> String {
+        let value = slug(heading);
+        if let Some(count) = self.seen.get_mut(&value) {
+            *count += 1;
+            return slug(&format!("{value}-{count}"));
+        }
+        self.seen.insert(value.clone(), 0);
+        value
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p markdown`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(markdown): the HTML of VS Code's Markdown preview
```

### Task 2: The HTML becomes the blocks a preview draws

Commits on `wip/p26-plan`: `679ba3f` (tests) and `896786e` (feat(markdown): the blocks of a preview, with README HTML).

`html5ever` reads the HTML of Task 1, with the raw HTML of the document in it, as a browser does, and `read` keeps what README files use. The lines of the blocks go into `Lines` and `Drawn`, which turn a line into a height on the page and back.

**Files:**
- Create: `crates/markdown/src/html.rs`, `crates/markdown/src/lines.rs`
- Modify: `Cargo.lock`, `crates/markdown/Cargo.toml`, `crates/markdown/src/lib.rs`
- Test: `crates/markdown/src/html.rs`, `crates/markdown/src/lines.rs`, `crates/markdown/src/lib.rs`

**Interfaces:**
- Consumes: Task 1's `render` and `Options`; `html5ever`, `markup5ever_rcdom`.
- Produces: `parse(text: &str, options: &Options) -> Vec<Block>`; in `html.rs`: `Block { line, ids, align, kind }`, `BlockKind { Heading, Paragraph, Text, Code, Quote, List, Table, Rule, Details, Error }`, `List`, `Item`, `Table`, `Row`, `Cell`, `Details`, `Inline { Text, Image, Break }`, `Style`, `Link { href, title }`, `Image`, `Length { Pixels, Part }`, `Align`, `read(html) -> Vec<Block>`; in `lines.rs`: `Lines` (`new()`, `around()`), `Drawn`, `line_at(parts: &[Drawn], offset: f32) -> Option<f64>`, `offset_of(parts: &[Drawn], line: f64) -> Option<f32>`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index b477353..53ae4a5 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -2506,6 +2506,17 @@ dependencies = [
  "digest",
 ]
 
+[[package]]
+name = "html5ever"
+version = "0.40.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "456a1a377e608e555d22ddab27ac0114bc7a7b4199078108e34c2aeae6c9b130"
+dependencies = [
+ "log",
+ "markup5ever",
+ "memchr",
+]
+
 [[package]]
 name = "http"
 version = "1.6.0"
@@ -3225,12 +3236,37 @@ checksum = "fc04a4c58212d57930a24bf47d3fa87485264a3a054e9c10e042eb373573ad3c"
 name = "markdown"
 version = "0.0.0"
 dependencies = [
+ "html5ever",
  "linkify",
+ "markup5ever_rcdom",
  "pulldown-cmark",
  "regex",
  "yaml-rust2",
 ]
 
+[[package]]
+name = "markup5ever"
+version = "0.40.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "0ab3dc68ac4a0f5719e560136778c1ee716e296030d75dbd4484e37e39e3a842"
+dependencies = [
+ "log",
+ "tendril",
+ "web_atoms",
+]
+
+[[package]]
+name = "markup5ever_rcdom"
+version = "0.40.1+unofficial"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "64206f12eb431c03d9b6f293846f8b0517578905b6c0cac266aa52f09c11ad7c"
+dependencies = [
+ "html5ever",
+ "markup5ever",
+ "tendril",
+ "xml5ever",
+]
+
 [[package]]
 name = "maybe-rayon"
 version = "0.1.1"
@@ -4136,6 +4172,45 @@ dependencies = [
  "perf-event-open-sys2",
 ]
 
+[[package]]
+name = "phf"
+version = "0.14.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "010378780309880b08997fae13be7834dba947d36393bd372f2b1556deb2a2f6"
+dependencies = [
+ "phf_shared",
+ "serde",
+]
+
+[[package]]
+name = "phf_codegen"
+version = "0.14.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "41b585a510fb76fdebead6897982ef2a03a21d8e6cbcca904999742a4afc6ffe"
+dependencies = [
+ "phf_generator",
+ "phf_shared",
+]
+
+[[package]]
+name = "phf_generator"
+version = "0.14.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "aeb62e0959d5a1bebc965f4d15d9e2b7cea002b6b0f5ba8cde6cc26738467100"
+dependencies = [
+ "fastrand",
+ "phf_shared",
+]
+
+[[package]]
+name = "phf_shared"
+version = "0.14.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "c6fd9027e2d9319be6349febd1db4e8d02aa544921200c9b777720ac34a3aa89"
+dependencies = [
+ "siphasher",
+]
+
 [[package]]
 name = "pico-args"
 version = "0.5.0"
@@ -4317,6 +4392,12 @@ dependencies = [
  "zerocopy",
 ]
 
+[[package]]
+name = "precomputed-hash"
+version = "0.1.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "925383efa346730478fb4838dbe9137d2a47675ad789c546d150a6e1dd4ab31c"
+
 [[package]]
 name = "presser"
 version = "0.3.1"
@@ -5311,6 +5392,31 @@ dependencies = [
  "float-cmp",
 ]
 
+[[package]]
+name = "string_cache"
+version = "0.11.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "ffa8a5dbe8b3f0bbe29d4c3225daafaeead63afdc1b65fc4c01a1384166038e6"
+dependencies = [
+ "new_debug_unreachable",
+ "parking_lot",
+ "phf_shared",
+ "precomputed-hash",
+ "serde",
+]
+
+[[package]]
+name = "string_cache_codegen"
+version = "0.11.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "928dcdf75e47626b3617a976ec205d9f057584c371c1f23b782129268d0e6edc"
+dependencies = [
+ "phf_generator",
+ "phf_shared",
+ "proc-macro2",
+ "quote",
+]
+
 [[package]]
 name = "strsim"
 version = "0.11.1"
@@ -5497,6 +5603,15 @@ dependencies = [
  "windows-sys 0.61.2",
 ]
 
+[[package]]
+name = "tendril"
+version = "0.5.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "5fed54709c5b3a53d09bb1c113ea4f5ceafd1e772ddcb0030a82e1d56c087b08"
+dependencies = [
+ "new_debug_unreachable",
+]
+
 [[package]]
 name = "termcolor"
 version = "1.4.1"
@@ -6230,6 +6345,18 @@ dependencies = [
  "wasm-bindgen",
 ]
 
+[[package]]
+name = "web_atoms"
+version = "0.3.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "7572660c8890448ba236b7376f27e389c6a7e1c70195622faced601f855c0ada"
+dependencies = [
+ "phf",
+ "phf_codegen",
+ "string_cache",
+ "string_cache_codegen",
+]
+
 [[package]]
 name = "weezl"
 version = "0.1.12"
@@ -6936,6 +7063,16 @@ version = "0.8.29"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "e450f9b2ed1dff33c94c12589a87338689467b9c4f5d8a5710bd09a847d2c8a7"
 
+[[package]]
+name = "xml5ever"
+version = "0.40.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "73290529dc9bc6c6155bf77fdd70ce0061f98ad387586aa3104cddab29206961"
+dependencies = [
+ "log",
+ "markup5ever",
+]
+
 [[package]]
 name = "xmlwriter"
 version = "0.1.0"
diff --git a/crates/markdown/Cargo.toml b/crates/markdown/Cargo.toml
index 216696f..32507bb 100644
--- a/crates/markdown/Cargo.toml
+++ b/crates/markdown/Cargo.toml
@@ -9,7 +9,9 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+html5ever = "0.40.1"
 linkify = "0.12.0"
+markup5ever_rcdom = "0.40.1"
 pulldown-cmark = { version = "0.13.6", default-features = false }
 regex = "1.13.2"
 yaml-rust2 = { version = "0.13.2", default-features = false }
diff --git a/crates/markdown/src/html.rs b/crates/markdown/src/html.rs
new file mode 100644
index 0000000..2a5a564
--- /dev/null
+++ b/crates/markdown/src/html.rs
@@ -0,0 +1,244 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::{Options, parse};
+
+    fn blocks(text: &str) -> Vec<Block> {
+        parse(text, &Options::default())
+    }
+
+    fn plain(text: &str) -> Inline {
+        Inline::Text(text.into(), Style::default())
+    }
+
+    fn styled(text: &str, set: impl Fn(&mut Style)) -> Inline {
+        let mut style = Style::default();
+        set(&mut style);
+        Inline::Text(text.into(), style)
+    }
+
+    fn texts(blocks: &[Block]) -> Vec<&BlockKind> {
+        blocks.iter().map(|block| &block.kind).collect()
+    }
+
+    #[test]
+    fn markdown_makes_blocks_with_lines_and_ids() {
+        let blocks = blocks("# Title\n\nSome *text* and\n**more** `code`.\n");
+        assert_eq!(blocks[0].line, Some(0));
+        assert_eq!(blocks[0].ids, ["title"]);
+        assert_eq!(blocks[0].kind, BlockKind::Heading(1, vec![plain("Title")]));
+        assert_eq!(blocks[1].line, Some(2));
+        assert_eq!(
+            blocks[1].kind,
+            BlockKind::Paragraph(vec![
+                plain("Some "),
+                styled("text", |s| s.italic = true),
+                plain(" and "),
+                styled("more", |s| s.bold = true),
+                plain(" "),
+                styled("code", |s| s.code = true),
+                plain("."),
+            ])
+        );
+    }
+
+    #[test]
+    fn lists_have_their_numbers_and_items_with_blocks() {
+        let blocks = blocks("3. a\n4. b\n   - c\n\n   d\n");
+        let BlockKind::List(list) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert_eq!(list.start, Some(3));
+        assert_eq!(list.items.len(), 2);
+        assert_eq!(list.items[1].line, Some(1));
+        assert!(matches!(
+            texts(&list.items[1].blocks)[..],
+            [
+                BlockKind::Paragraph(_),
+                BlockKind::List(List { start: None, .. }),
+                BlockKind::Paragraph(_)
+            ]
+        ));
+    }
+
+    #[test]
+    fn a_tight_list_has_text_and_no_paragraphs() {
+        let blocks = blocks("- a\n- b\n");
+        let BlockKind::List(list) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert_eq!(
+            texts(&list.items[0].blocks),
+            [&BlockKind::Text(vec![plain("a")])]
+        );
+    }
+
+    #[test]
+    fn code_keeps_its_text_and_language() {
+        let blocks = blocks("```rust\nfn a() {\n    <b>\n}\n```\n");
+        assert_eq!(blocks[0].line, Some(0));
+        assert_eq!(
+            blocks[0].kind,
+            BlockKind::Code {
+                language: Some("rust".into()),
+                text: "fn a() {\n    <b>\n}".into()
+            }
+        );
+    }
+
+    #[test]
+    fn tables_have_a_head_and_sides() {
+        let blocks = blocks("| a | b |\n|:-:|---|\n| 1 | 2 |\n");
+        let BlockKind::Table(table) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert!(!table.front_matter);
+        assert_eq!(table.rows.len(), 2);
+        assert!(table.rows[0].head && !table.rows[1].head);
+        assert_eq!(table.rows[1].line, Some(2));
+        let cell = &table.rows[1].cells[0];
+        assert_eq!(cell.blocks[0].align, Align::Center);
+        assert_eq!(cell.blocks[0].kind, BlockKind::Text(vec![plain("1")]));
+        assert_eq!(table.rows[1].cells[1].blocks[0].align, Align::Left);
+        assert!(table.rows[0].cells[0].header);
+    }
+
+    #[test]
+    fn a_centered_div_centers_the_markdown_in_it() {
+        let text = "<div align=\"center\">\n\n# Logo\n\n<img src=\"a.png\" width=\"200\" alt=\"A\">\n\n</div>\n\nafter\n";
+        let blocks = blocks(text);
+        assert_eq!(blocks[0].align, Align::Center);
+        assert!(matches!(blocks[0].kind, BlockKind::Heading(1, _)));
+        assert_eq!(blocks[1].align, Align::Center);
+        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[1].kind else {
+            panic!("{blocks:?}");
+        };
+        assert_eq!(
+            inlines[..],
+            [Inline::Image(Image {
+                src: "a.png".into(),
+                alt: "A".into(),
+                width: Some(Length::Pixels(200.0)),
+                ..Image::default()
+            })]
+        );
+        assert_eq!(blocks[2].align, Align::Left);
+        assert_eq!(blocks[2].line, Some(8));
+    }
+
+    #[test]
+    fn raw_html_has_its_line() {
+        let blocks = blocks("a\n\n<p align=\"right\">b<br>c</p>\n");
+        assert_eq!(blocks[1].line, Some(2));
+        assert_eq!(blocks[1].align, Align::Right);
+        assert_eq!(
+            blocks[1].kind,
+            BlockKind::Paragraph(vec![plain("b"), Inline::Break, plain("c")])
+        );
+    }
+
+    #[test]
+    fn details_have_a_summary_and_markdown() {
+        let text = "<details open>\n<summary><b>More</b></summary>\n\n- a\n\n</details>\n\nb\n";
+        let blocks = blocks(text);
+        assert_eq!(blocks.len(), 2);
+        let BlockKind::Details(details) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert!(details.open);
+        assert_eq!(
+            texts(&details.summary),
+            [&BlockKind::Text(vec![styled("More", |s| s.bold = true)])]
+        );
+        assert!(matches!(details.blocks[0].kind, BlockKind::List(_)));
+    }
+
+    #[test]
+    fn keys_and_small_text_are_marked() {
+        let blocks = blocks("<kbd>Ctrl</kbd> x<sup>2</sup> H<sub>2</sub>O <u>u</u> ~~s~~");
+        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert_eq!(inlines[0], styled("Ctrl", |s| s.keyboard = true));
+        assert_eq!(inlines[2], styled("2", |s| s.sup = true));
+        assert_eq!(inlines[4], styled("2", |s| s.sub = true));
+        assert_eq!(inlines[6], styled("u", |s| s.underline = true));
+        assert_eq!(inlines[8], styled("s", |s| s.strike = true));
+    }
+
+    #[test]
+    fn links_and_images_in_links_know_where_they_go() {
+        let blocks = blocks("[a](b.md \"T\") [![i](c.png)](https://d.example)");
+        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        let link = Arc::new(Link {
+            href: "b.md".into(),
+            title: Some("T".into()),
+        });
+        assert_eq!(inlines[0], styled("a", |s| s.link = Some(link.clone())));
+        let Inline::Image(image) = &inlines[2] else {
+            panic!("{inlines:?}");
+        };
+        assert_eq!(image.link.as_ref().unwrap().href, "https://d.example");
+    }
+
+    #[test]
+    fn a_picture_has_an_image_for_dark_and_one_for_light() {
+        let text = "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png 1x, e.png 2x\">\n\
+                    <source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\">\n\
+                    <img src=\"a.png\" height=\"50%\">\n</picture>\n";
+        let blocks = blocks(text);
+        let BlockKind::Text(inlines) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        let Inline::Image(image) = &inlines[0] else {
+            panic!("{inlines:?}");
+        };
+        assert_eq!(image.dark.as_deref(), Some("d.png"));
+        assert_eq!(image.light.as_deref(), Some("l.png"));
+        assert_eq!(image.height, Some(Length::Part(0.5)));
+    }
+
+    #[test]
+    fn scripts_and_styles_do_not_show_and_unknown_tags_show_what_is_in_them() {
+        let blocks = blocks(
+            "<script>alert(1)</script>\n\n<style>a{}</style>\n\n<foo>bar</foo>\n\n<!-- no -->\n",
+        );
+        assert_eq!(blocks.len(), 1);
+        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        assert_eq!(inlines[..], [plain("bar")]);
+    }
+
+    #[test]
+    fn anchors_give_their_ids_to_the_block_they_are_in() {
+        let blocks = blocks("<a name=\"top\"></a>\n\n# A <a id=\"b\"></a>\n");
+        assert!(blocks[0].ids.contains(&"top".to_owned()), "{blocks:?}");
+        assert!(blocks[0].ids.contains(&"b".to_owned()), "{blocks:?}");
+    }
+
+    #[test]
+    fn front_matter_is_a_table_or_an_error() {
+        let good = blocks("---\na: 1\n---\n");
+        assert!(matches!(
+            &good[0].kind,
+            BlockKind::Table(Table {
+                front_matter: true,
+                ..
+            })
+        ));
+        let bad = blocks("---\na: [\n---\n");
+        assert!(matches!(&bad[0].kind, BlockKind::Error { title, .. }
+            if title == "Failed to parse frontmatter"));
+    }
+
+    #[test]
+    fn elements_nested_without_end_are_read() {
+        let deep = "<div>".repeat(2_000) + "x";
+        assert_eq!(blocks(&deep).len(), 1);
+        let quotes = "> ".repeat(2_000) + "x";
+        assert_eq!(blocks(&quotes).len(), 1);
+    }
+}
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
index 66724f2..4462424 100644
--- a/crates/markdown/src/lib.rs
+++ b/crates/markdown/src/lib.rs
@@ -3,6 +3,8 @@
 //! Copyright (c) Microsoft Corporation), with the line of every block.
 
 mod front_matter;
+mod html;
+mod lines;
 mod render;
 mod slug;
 
diff --git a/crates/markdown/src/lines.rs b/crates/markdown/src/lines.rs
new file mode 100644
index 0000000..9023407
--- /dev/null
+++ b/crates/markdown/src/lines.rs
@@ -0,0 +1,144 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    /// As the TypeScript tests give them, whose element 0 is the page itself: here that is `None`.
+    fn around(lines: &[usize], targets: &[f64]) -> Vec<(usize, Option<usize>)> {
+        let map = Lines::new(lines.iter().copied());
+        targets
+            .iter()
+            .map(|target| {
+                let (previous, next) = map.around(*target);
+                (previous.map_or(0, |at| at + 1), next.map(|at| at + 1))
+            })
+            .collect()
+    }
+
+    // `sourceLineMap.test.ts`
+
+    #[test]
+    fn preserves_boundaries_fractional_lines_and_the_first_exact_duplicate() {
+        assert_eq!(
+            around(
+                &[2, 2, 4, 6],
+                &[0.0, 1.0, 2.0, 2.8, 3.0, 4.0, 5.0, 6.0, 7.0]
+            ),
+            [
+                (0, Some(1)),
+                (0, Some(1)),
+                (1, None),
+                (1, None),
+                (2, Some(3)),
+                (3, None),
+                (3, Some(4)),
+                (4, None),
+                (4, None),
+            ]
+        );
+    }
+
+    #[test]
+    fn preserves_the_order_of_nested_and_out_of_order_parts() {
+        assert_eq!(
+            around(
+                &[0, 0, 4, 2, 8, 8, 3, 12],
+                &[0.0, 2.0, 4.0, 5.0, 8.0, 9.0, 12.0, 20.0]
+            ),
+            [
+                (1, None),
+                (2, Some(3)),
+                (3, None),
+                (4, Some(5)),
+                (5, None),
+                (7, Some(8)),
+                (8, None),
+                (8, None),
+            ]
+        );
+    }
+
+    #[test]
+    fn an_empty_document_has_no_parts() {
+        assert_eq!(around(&[], &[0.0, 100.0]), [(0, None), (0, None)]);
+        assert_eq!(line_at(&[], 10.0), None);
+        assert_eq!(offset_of(&[], 3.0), None);
+    }
+
+    // Our own, for `scroll-sync.ts`.
+
+    fn drawn(line: usize, top: f32, height: f32) -> Drawn {
+        Drawn {
+            line,
+            top,
+            height,
+            ..Drawn::default()
+        }
+    }
+
+    #[test]
+    fn a_height_is_a_line_between_the_parts_around_it() {
+        let parts = [
+            drawn(0, 20.0, 20.0),
+            drawn(2, 60.0, 20.0),
+            drawn(10, 100.0, 50.0),
+        ];
+        // Above the first part.
+        assert_eq!(line_at(&parts, 0.0), Some(0.0));
+        assert_eq!(line_at(&parts, 20.0), Some(0.0));
+        assert_eq!(line_at(&parts, 50.0), Some(1.5));
+        assert_eq!(line_at(&parts, 60.0), Some(2.0));
+        assert_eq!(line_at(&parts, 80.0), Some(3.0));
+        assert_eq!(line_at(&parts, 90.0), Some(8.0));
+        // The last part goes on to its own end.
+        assert_eq!(line_at(&parts, 125.0), Some(10.5));
+    }
+
+    #[test]
+    fn a_line_is_at_a_height_between_the_parts_around_it() {
+        let parts = [
+            drawn(0, 20.0, 20.0),
+            drawn(2, 60.0, 20.0),
+            drawn(10, 100.0, 50.0),
+        ];
+        assert_eq!(offset_of(&parts, 0.0), Some(0.0));
+        assert_eq!(offset_of(&parts, 1.0), Some(50.0));
+        assert_eq!(offset_of(&parts, 2.0), Some(60.0));
+        assert_eq!(offset_of(&parts, 2.5), Some(70.0));
+        assert_eq!(offset_of(&parts, 6.0), Some(90.0));
+        assert_eq!(offset_of(&parts, 10.5), Some(125.0));
+        assert_eq!(offset_of(&parts, 40.0), Some(100.0));
+    }
+
+    #[test]
+    fn the_lines_of_a_code_block_are_in_its_text() {
+        let code = Drawn {
+            line: 4,
+            end_line: Some(8),
+            top: 100.0,
+            height: 112.0,
+            padding: 16.0,
+        };
+        let parts = [drawn(0, 0.0, 20.0), code, drawn(10, 232.0, 20.0)];
+        assert_eq!(offset_of(&parts, 6.0), Some(156.0));
+        assert_eq!(line_at(&parts, 156.0), Some(6.0));
+        // After it: from its end to the next part.
+        assert_eq!(offset_of(&parts, 9.0), Some(222.0));
+        assert_eq!(line_at(&parts, 196.0), Some(8.0));
+    }
+
+    #[test]
+    fn a_part_with_others_in_it_goes_down_to_the_first() {
+        // A list item with a paragraph in it.
+        let parts = [
+            drawn(1, 0.0, 100.0),
+            drawn(1, 0.0, 30.0),
+            drawn(3, 50.0, 50.0),
+            drawn(3, 60.0, 30.0),
+        ];
+        assert_eq!(height(&parts, 0), 1.0);
+        assert_eq!(height(&parts, 2), 10.0);
+        assert_eq!(offset_of(&parts, 2.0), Some(40.0));
+        let line = line_at(&parts, 40.0).unwrap();
+        assert!((line - 2.6).abs() < 1e-6, "{line}");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p markdown`.
Expect: does not compile: "unresolved import `crate::parse`", and "cannot find" `BlockKind`, `Inline`, `Image`, `Style`, `Drawn`, `Lines`, `line_at`, `offset_of` and the others.

Commit the tests alone:

```text
test(markdown): the blocks of a preview, with README HTML
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/markdown/src/html.rs b/crates/markdown/src/html.rs
index 2a5a564..7618510 100644
--- a/crates/markdown/src/html.rs
+++ b/crates/markdown/src/html.rs
@@ -1,3 +1,683 @@
+//! The HTML of a preview as the blocks it draws: what Markdown makes, and the tags that README
+//! files use besides it (`div`, `p` and `center` with `align`, `img` with a size, `picture`,
+//! `details`, `kbd`, `sub`, `sup` and the like). Another tag shows what is in it; a script, a
+//! style and an embedded page do not show, as VS Code's preview runs none.
+
+use std::sync::Arc;
+
+use html5ever::tendril::TendrilSink;
+use html5ever::{ParseOpts, parse_document};
+use markup5ever_rcdom::{Handle, NodeData, RcDom};
+
+/// How deep the elements that are read may be in each other. The text of deeper ones still shows.
+const MAX_DEPTH: usize = 64;
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum Align {
+    #[default]
+    Left,
+    Center,
+    Right,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Block {
+    /// The line of the document it starts on, from 0.
+    pub line: Option<usize>,
+    /// The ids links go to: its own, and those of what is in its text.
+    pub ids: Vec<String>,
+    pub align: Align,
+    pub kind: BlockKind,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub enum BlockKind {
+    Heading(u8, Vec<Inline>),
+    Paragraph(Vec<Inline>),
+    /// Text that is in no paragraph, such as a list item's: without space around it.
+    Text(Vec<Inline>),
+    Code {
+        language: Option<String>,
+        text: String,
+    },
+    Quote(Vec<Block>),
+    List(List),
+    Table(Table),
+    Rule,
+    Details(Details),
+    /// Front matter that cannot be read.
+    Error {
+        title: String,
+        detail: String,
+    },
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct List {
+    /// The number of the first item; `None` for bullets.
+    pub start: Option<u64>,
+    pub items: Vec<Item>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Item {
+    pub line: Option<usize>,
+    pub blocks: Vec<Block>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Table {
+    /// The table of a file's front matter, which has borders all around.
+    pub front_matter: bool,
+    pub rows: Vec<Row>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Row {
+    pub line: Option<usize>,
+    /// In the table's head, which has a line under it.
+    pub head: bool,
+    pub cells: Vec<Cell>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Cell {
+    /// A `th`: its text is bold.
+    pub header: bool,
+    pub columns: u16,
+    pub blocks: Vec<Block>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct Details {
+    pub open: bool,
+    pub summary: Vec<Block>,
+    pub blocks: Vec<Block>,
+}
+
+#[derive(Debug, Clone, PartialEq)]
+pub enum Inline {
+    Text(String, Style),
+    Image(Image),
+    Break,
+}
+
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct Style {
+    pub bold: bool,
+    pub italic: bool,
+    pub underline: bool,
+    pub strike: bool,
+    pub code: bool,
+    pub keyboard: bool,
+    pub sub: bool,
+    pub sup: bool,
+    pub link: Option<Arc<Link>>,
+}
+
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Link {
+    pub href: String,
+    pub title: Option<String>,
+}
+
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub enum Length {
+    Pixels(f32),
+    /// Of the width there is, from 0 to 1.
+    Part(f32),
+}
+
+#[derive(Debug, Clone, PartialEq, Default)]
+pub struct Image {
+    pub src: String,
+    /// `<picture>`: what shows instead in a dark theme and in a light one.
+    pub dark: Option<String>,
+    pub light: Option<String>,
+    pub alt: String,
+    pub title: Option<String>,
+    pub width: Option<Length>,
+    pub height: Option<Length>,
+    pub link: Option<Arc<Link>>,
+}
+
+/// Reads the HTML of a preview.
+pub fn read(html: &str) -> Vec<Block> {
+    let dom = parse_document(RcDom::default(), ParseOpts::default()).one(html);
+    let mut flow = Flow::default();
+    flow.children(&dom.document, &Context::default());
+    flow.finish()
+}
+
+fn attribute(node: &Handle, name: &str) -> Option<String> {
+    let NodeData::Element { attrs, .. } = &node.data else {
+        return None;
+    };
+    attrs
+        .borrow()
+        .iter()
+        .find(|attribute| &*attribute.name.local == name)
+        .map(|attribute| attribute.value.to_string())
+}
+
+fn tag(node: &Handle) -> Option<&str> {
+    match &node.data {
+        NodeData::Element { name, .. } => Some(&name.local),
+        _ => None,
+    }
+}
+
+fn line(node: &Handle) -> Option<usize> {
+    attribute(node, "data-line")?.parse().ok()
+}
+
+fn has_class(node: &Handle, class: &str) -> bool {
+    attribute(node, "class").is_some_and(|classes| classes.split_whitespace().any(|c| c == class))
+}
+
+/// The text in an element, however deep, as it is written.
+fn text_of(node: &Handle) -> String {
+    let mut text = String::new();
+    let mut stack = vec![node.clone()];
+    while let Some(node) = stack.pop() {
+        if let NodeData::Text { contents } = &node.data {
+            text.push_str(&contents.borrow());
+        }
+        if tag(&node) == Some("br") {
+            text.push('\n');
+        }
+        if !matches!(tag(&node), Some("script" | "style")) {
+            stack.extend(node.children.borrow().iter().rev().cloned());
+        }
+    }
+    text
+}
+
+fn length(value: &str) -> Option<Length> {
+    let value = value.trim();
+    let (number, part) = match value.strip_suffix('%') {
+        Some(number) => (number, true),
+        None => (value.strip_suffix("px").unwrap_or(value), false),
+    };
+    let number: f32 = number.trim().parse().ok()?;
+    if !number.is_finite() || number <= 0.0 {
+        return None;
+    }
+    Some(if part {
+        Length::Part(number / 100.0)
+    } else {
+        Length::Pixels(number)
+    })
+}
+
+/// The `align` attribute, or `text-align` in `style`.
+fn align(node: &Handle) -> Option<Align> {
+    let style = attribute(node, "style").and_then(|style| {
+        style.split(';').find_map(|rule| {
+            let (name, value) = rule.split_once(':')?;
+            name.trim()
+                .eq_ignore_ascii_case("text-align")
+                .then(|| value.trim().to_owned())
+        })
+    });
+    let value = style.or_else(|| attribute(node, "align"))?;
+    match value.to_ascii_lowercase().as_str() {
+        "left" => Some(Align::Left),
+        "center" | "middle" => Some(Align::Center),
+        "right" => Some(Align::Right),
+        _ => None,
+    }
+}
+
+/// What the elements around a piece of the document make of it.
+#[derive(Debug, Clone, Default)]
+struct Context {
+    align: Align,
+    style: Style,
+    depth: usize,
+}
+
+/// The blocks of an element, and the text after the last of them that is in no block yet.
+#[derive(Debug, Default)]
+struct Flow {
+    blocks: Vec<Block>,
+    inlines: Vec<Inline>,
+    ids: Vec<String>,
+    /// The line of a piece of raw HTML, for the block that comes next.
+    marker: Option<usize>,
+}
+
+impl Flow {
+    fn children(&mut self, node: &Handle, context: &Context) {
+        for child in node.children.borrow().iter() {
+            self.node(child, context);
+        }
+    }
+
+    /// The blocks in an element, read on their own.
+    fn inside(node: &Handle, context: &Context) -> Vec<Block> {
+        let mut flow = Flow::default();
+        flow.children(node, context);
+        flow.finish()
+    }
+
+    /// The text in an element, without blocks.
+    fn text_inside(node: &Handle, context: &Context) -> (Vec<Inline>, Vec<String>) {
+        let mut flow = Flow::default();
+        flow.children(node, context);
+        let ids = std::mem::take(&mut flow.ids);
+        (collapse(flow.inlines), ids)
+    }
+
+    fn finish(mut self) -> Vec<Block> {
+        self.flush(Align::Left);
+        // Ids after the last text go to the block before them.
+        if let Some(last) = self.blocks.last_mut() {
+            last.ids.append(&mut self.ids);
+        }
+        self.blocks
+    }
+
+    /// The text so far becomes a block.
+    fn flush(&mut self, align: Align) {
+        let inlines = collapse(std::mem::take(&mut self.inlines));
+        if !inlines.is_empty() {
+            self.push(None, align, BlockKind::Text(inlines));
+        }
+    }
+
+    fn push(&mut self, line: Option<usize>, align: Align, kind: BlockKind) {
+        let marker = self.marker.take();
+        self.blocks.push(Block {
+            line: line.or(marker),
+            ids: std::mem::take(&mut self.ids),
+            align,
+            kind,
+        });
+    }
+
+    fn node(&mut self, node: &Handle, context: &Context) {
+        match &node.data {
+            NodeData::Text { contents } => {
+                self.inlines.push(Inline::Text(
+                    contents.borrow().to_string(),
+                    context.style.clone(),
+                ));
+            }
+            NodeData::Element { .. } if context.depth >= MAX_DEPTH => {
+                self.inlines
+                    .push(Inline::Text(text_of(node), context.style.clone()));
+            }
+            NodeData::Element { .. } => self.element(node, context),
+            _ => {}
+        }
+    }
+
+    fn element(&mut self, node: &Handle, outer: &Context) {
+        let Some(name) = tag(node) else {
+            return;
+        };
+        let mut context = outer.clone();
+        context.depth += 1;
+        let style = &mut context.style;
+        match name {
+            "b" | "strong" => style.bold = true,
+            "i" | "em" | "cite" | "dfn" | "var" => style.italic = true,
+            "u" | "ins" => style.underline = true,
+            "s" | "del" | "strike" => style.strike = true,
+            "code" | "tt" | "samp" => style.code = true,
+            "kbd" => style.keyboard = true,
+            "sub" => style.sub = true,
+            "sup" => style.sup = true,
+            "a" => {
+                if let Some(href) = attribute(node, "href") {
+                    style.link = Some(Arc::new(Link {
+                        href,
+                        title: attribute(node, "title"),
+                    }));
+                }
+            }
+            _ => {}
+        }
+        // `<a name>`: an old way to give a place an id.
+        let ids = [
+            attribute(node, "id"),
+            (name == "a").then(|| attribute(node, "name")).flatten(),
+        ];
+        let ids: Vec<String> = ids
+            .into_iter()
+            .flatten()
+            .filter(|id| !id.is_empty())
+            .collect();
+        match name {
+            "br" => self.inlines.push(Inline::Break),
+            "img" => {
+                self.ids.extend(ids);
+                self.image(node, None, None, &context);
+            }
+            "picture" => self.picture(node, &context),
+            "script" | "style" | "head" | "title" | "template" | "iframe" | "object" | "embed"
+            | "noscript" | "svg" | "math" | "video" | "audio" | "canvas" | "input" | "select"
+            | "textarea" | "button" | "source" => {}
+            "p" | "div" | "center" | "section" | "article" | "header" | "footer" | "main"
+            | "nav" | "aside" | "figure" | "figcaption" | "address" | "h1" | "h2" | "h3" | "h4"
+            | "h5" | "h6" | "blockquote" | "ul" | "ol" | "dl" | "li" | "dt" | "dd" | "table"
+            | "pre" | "hr" | "details" | "summary" | "form" | "fieldset" => {
+                self.flush(outer.align);
+                self.ids.extend(ids);
+                if let Some(align) = align(node) {
+                    context.align = align;
+                }
+                self.block(name, node, context);
+            }
+            _ => {
+                self.ids.extend(ids);
+                self.children(node, &context);
+            }
+        }
+    }
+
+    fn block(&mut self, name: &str, node: &Handle, mut context: Context) {
+        let line = line(node);
+        let align = context.align;
+        match name {
+            "p" => {
+                let (inlines, ids) = Self::text_inside(node, &context);
+                self.ids.extend(ids);
+                if !inlines.is_empty() {
+                    self.push(line, align, BlockKind::Paragraph(inlines));
+                }
+            }
+            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
+                let level = name.as_bytes()[1] - b'0';
+                let (inlines, ids) = Self::text_inside(node, &context);
+                self.ids.extend(ids);
+                self.push(line, align, BlockKind::Heading(level, inlines));
+            }
+            "hr" => self.push(line, align, BlockKind::Rule),
+            "blockquote" => {
+                let blocks = Self::inside(node, &context);
+                self.push(line, align, BlockKind::Quote(blocks));
+            }
+            "pre" => {
+                let code = node
+                    .children
+                    .borrow()
+                    .iter()
+                    .find(|child| tag(child) == Some("code"))
+                    .cloned();
+                let language = code
+                    .as_ref()
+                    .and_then(|code| attribute(code, "class"))
+                    .and_then(|classes| {
+                        classes
+                            .split_whitespace()
+                            .find_map(|class| class.strip_prefix("language-"))
+                            .map(str::to_owned)
+                    });
+                let line = line.or_else(|| code.as_ref().and_then(self::line));
+                let text = text_of(node);
+                let text = text.strip_suffix('\n').unwrap_or(&text).to_owned();
+                self.push(line, align, BlockKind::Code { language, text });
+            }
+            "ul" | "ol" => {
+                let start = (name == "ol").then(|| {
+                    attribute(node, "start")
+                        .and_then(|start| start.parse().ok())
+                        .unwrap_or(1)
+                });
+                let items = node
+                    .children
+                    .borrow()
+                    .iter()
+                    .filter(|child| tag(child).is_some())
+                    .map(|child| Item {
+                        line: self::line(child),
+                        blocks: if tag(child) == Some("li") {
+                            Self::inside(child, &context)
+                        } else {
+                            let mut flow = Flow::default();
+                            flow.node(child, &context);
+                            flow.finish()
+                        },
+                    })
+                    .collect();
+                self.push(line, align, BlockKind::List(List { start, items }));
+            }
+            "table" => {
+                let front_matter = has_class(node, "frontmatter");
+                let mut rows = Vec::new();
+                table_rows(node, false, &context, &mut rows);
+                if !rows.is_empty() {
+                    let table = Table { front_matter, rows };
+                    self.push(line, align, BlockKind::Table(table));
+                }
+            }
+            "details" => {
+                let summary = node
+                    .children
+                    .borrow()
+                    .iter()
+                    .find(|child| tag(child) == Some("summary"))
+                    .cloned();
+                let mut flow = Flow::default();
+                for child in node.children.borrow().iter() {
+                    if tag(child) != Some("summary") {
+                        flow.node(child, &context);
+                    }
+                }
+                let details = Details {
+                    open: attribute(node, "open").is_some(),
+                    summary: match summary {
+                        Some(summary) => Self::inside(&summary, &context),
+                        // What browsers write themselves.
+                        None => vec![Block {
+                            line: None,
+                            ids: Vec::new(),
+                            align: Align::Left,
+                            kind: BlockKind::Text(vec![Inline::Text(
+                                "Details".into(),
+                                Style::default(),
+                            )]),
+                        }],
+                    },
+                    blocks: flow.finish(),
+                };
+                self.push(line, align, BlockKind::Details(details));
+            }
+            "div" if has_class(node, "frontmatter-error") => {
+                let mut texts = node
+                    .children
+                    .borrow()
+                    .iter()
+                    .map(text_of)
+                    .collect::<Vec<_>>()
+                    .into_iter();
+                let title = texts.next().unwrap_or_default();
+                let detail = texts.collect::<String>();
+                self.push(None, align, BlockKind::Error { title, detail });
+            }
+            _ => {
+                if name == "center" {
+                    context.align = Align::Center;
+                }
+                // The empty element before raw HTML says its line. A `div` the raw HTML closes
+                // later, or not at all, has the Markdown after it in it.
+                if line.is_some() {
+                    self.marker = line;
+                }
+                let count = self.blocks.len();
+                self.children(node, &context);
+                self.flush(context.align);
+                if name == "dd" {
+                    // Set in, as a list's text.
+                    let blocks = self.blocks.split_off(count);
+                    if !blocks.is_empty() {
+                        self.push(None, align, BlockKind::Quote(blocks));
+                    }
+                }
+            }
+        }
+    }
+
+    fn image(
+        &mut self,
+        node: &Handle,
+        dark: Option<String>,
+        light: Option<String>,
+        context: &Context,
+    ) {
+        let Some(src) = attribute(node, "src").filter(|src| !src.trim().is_empty()) else {
+            return;
+        };
+        self.inlines.push(Inline::Image(Image {
+            src: src.trim().to_owned(),
+            dark,
+            light,
+            alt: attribute(node, "alt").unwrap_or_default(),
+            title: attribute(node, "title"),
+            width: attribute(node, "width").as_deref().and_then(length),
+            height: attribute(node, "height").as_deref().and_then(length),
+            link: context.style.link.clone(),
+        }));
+    }
+
+    /// `<picture>` as README files use it: an image for dark themes and one for light ones.
+    fn picture(&mut self, node: &Handle, context: &Context) {
+        let (mut dark, mut light) = (None, None);
+        for child in node.children.borrow().iter() {
+            match tag(child) {
+                Some("source") => {
+                    let media = attribute(child, "media").unwrap_or_default();
+                    // The first of the images of a `srcset`, without its size.
+                    let src = attribute(child, "srcset").and_then(|set| {
+                        let first = set.split(',').next()?;
+                        first.split_whitespace().next().map(str::to_owned)
+                    });
+                    if media.contains("prefers-color-scheme") {
+                        let slot = if media.contains("dark") {
+                            &mut dark
+                        } else {
+                            &mut light
+                        };
+                        if slot.is_none() {
+                            *slot = src;
+                        }
+                    }
+                }
+                Some("img") => self.image(child, dark.take(), light.take(), context),
+                _ => {}
+            }
+        }
+    }
+}
+
+/// The rows of a table, in its parts and out of them.
+fn table_rows(node: &Handle, head: bool, context: &Context, rows: &mut Vec<Row>) {
+    for child in node.children.borrow().iter() {
+        match tag(child) {
+            Some("thead") => table_rows(child, true, context, rows),
+            Some("tbody" | "tfoot") => table_rows(child, false, context, rows),
+            Some("tr") => {
+                let cells = child
+                    .children
+                    .borrow()
+                    .iter()
+                    .filter(|cell| matches!(tag(cell), Some("td" | "th")))
+                    .map(|cell| {
+                        let mut context = context.clone();
+                        context.depth += 1;
+                        let header = tag(cell) == Some("th");
+                        context.style.bold |= header;
+                        // `th { text-align: left }` in `markdown.css`.
+                        let inherited = if header { Align::Left } else { context.align };
+                        context.align = align(cell).or_else(|| align(child)).unwrap_or(inherited);
+                        Cell {
+                            header,
+                            columns: attribute(cell, "colspan")
+                                .and_then(|span| span.parse().ok())
+                                .map_or(1, |span: u16| span.clamp(1, 100)),
+                            blocks: aligned(Flow::inside(cell, &context), context.align),
+                        }
+                    })
+                    .collect();
+                rows.push(Row {
+                    line: line(child),
+                    head,
+                    cells,
+                });
+            }
+            _ => {}
+        }
+    }
+}
+
+/// The text of a cell that no block has takes the cell's side.
+fn aligned(mut blocks: Vec<Block>, align: Align) -> Vec<Block> {
+    for block in &mut blocks {
+        if matches!(block.kind, BlockKind::Text(_)) {
+            block.align = align;
+        }
+    }
+    blocks
+}
+
+/// White space as HTML shows it: one space for any run of it, none at the ends of a line.
+fn collapse(inlines: Vec<Inline>) -> Vec<Inline> {
+    let mut out: Vec<Inline> = Vec::new();
+    // Whether the text so far ends in a space, or is at the start of a line.
+    let mut space = true;
+    for inline in inlines {
+        match inline {
+            Inline::Text(text, style) => {
+                let mut kept = String::with_capacity(text.len());
+                for c in text.chars() {
+                    if matches!(c, ' ' | '\n' | '\t' | '\r' | '\u{c}') {
+                        if !space {
+                            kept.push(' ');
+                        }
+                        space = true;
+                    } else {
+                        kept.push(c);
+                        space = false;
+                    }
+                }
+                if kept.is_empty() {
+                    continue;
+                }
+                match out.last_mut() {
+                    Some(Inline::Text(before, same)) if *same == style => before.push_str(&kept),
+                    _ => out.push(Inline::Text(kept, style)),
+                }
+            }
+            Inline::Break => {
+                trim_end(&mut out);
+                out.push(Inline::Break);
+                space = true;
+            }
+            Inline::Image(image) => {
+                out.push(Inline::Image(image));
+                space = false;
+            }
+        }
+    }
+    trim_end(&mut out);
+    // A break at the end makes no line.
+    if matches!(out.last(), Some(Inline::Break)) {
+        out.pop();
+    }
+    out
+}
+
+fn trim_end(inlines: &mut Vec<Inline>) {
+    if let Some(Inline::Text(text, _)) = inlines.last_mut() {
+        text.truncate(text.trim_end_matches(' ').len());
+        if text.is_empty() {
+            inlines.pop();
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
index 4462424..51c04da 100644
--- a/crates/markdown/src/lib.rs
+++ b/crates/markdown/src/lib.rs
@@ -1,6 +1,7 @@
 //! Markdown as VS Code's preview reads it, without drawing it: [`render`] makes the HTML that
 //! VS Code 1.150.0's `extensions/markdown-language-features/src/markdownEngine.ts` makes (MIT,
-//! Copyright (c) Microsoft Corporation), with the line of every block.
+//! Copyright (c) Microsoft Corporation), with the line of every block, and [`parse`] reads that
+//! HTML, with the raw HTML of the document in it, into the [`Block`]s the preview draws.
 
 mod front_matter;
 mod html;
@@ -8,6 +9,11 @@ mod lines;
 mod render;
 mod slug;
 
+pub use html::{
+    Align, Block, BlockKind, Cell, Details, Image, Inline, Item, Length, Link, List, Row, Style,
+    Table,
+};
+pub use lines::{Drawn, Lines, line_at, offset_of};
 pub use render::render;
 pub use slug::{SlugBuilder, slug};
 
@@ -42,3 +48,8 @@ impl Default for Options {
         }
     }
 }
+
+/// The blocks of a Markdown document.
+pub fn parse(text: &str, options: &Options) -> Vec<Block> {
+    html::read(&render(text, options))
+}
diff --git a/crates/markdown/src/lines.rs b/crates/markdown/src/lines.rs
index 9023407..ecb9898 100644
--- a/crates/markdown/src/lines.rs
+++ b/crates/markdown/src/lines.rs
@@ -1,3 +1,161 @@
+//! Which part of the preview a line of the document is in, for scrolling both together. Follows
+//! VS Code 1.150.0's `extensions/markdown-language-features/src/util/sourceLineMap.ts` and
+//! `preview-src/scroll-sync.ts` (MIT, Copyright (c) Microsoft Corporation).
+
+/// The first lines of the parts of a document that have one, in the order they are drawn.
+#[derive(Debug, Clone, Default, PartialEq, Eq)]
+pub struct Lines(Vec<usize>);
+
+impl Lines {
+    pub fn new(lines: impl IntoIterator<Item = usize>) -> Self {
+        Self(lines.into_iter().collect())
+    }
+
+    /// `getElementsForSourceLine`: the part a line is in or after, `None` before the first one,
+    /// and the part that comes next unless one starts on that line.
+    pub fn around(&self, line: f64) -> (Option<usize>, Option<usize>) {
+        let line = line.floor();
+        let mut previous = None;
+        for (index, start) in self.0.iter().enumerate() {
+            let start = *start as f64;
+            if start == line {
+                return (Some(index), None);
+            }
+            if start > line {
+                return (previous, Some(index));
+            }
+            previous = Some(index);
+        }
+        (previous, None)
+    }
+}
+
+/// A part of the document as it is drawn: `CodeLineElement`.
+#[derive(Debug, Clone, Copy, PartialEq, Default)]
+pub struct Drawn {
+    pub line: usize,
+    /// The last line of a code block.
+    pub end_line: Option<usize>,
+    pub top: f32,
+    pub height: f32,
+    /// The space in a code block above and below its text.
+    pub padding: f32,
+}
+
+impl Drawn {
+    fn lines_of_code(&self) -> Option<f64> {
+        let end = self.end_line.filter(|end| *end > self.line)?;
+        Some((end - self.line) as f64)
+    }
+}
+
+/// `getElementBounds`: a part with others in it goes down to the first of them.
+fn height(parts: &[Drawn], index: usize) -> f32 {
+    let part = &parts[index];
+    match parts.get(index + 1) {
+        Some(next)
+            if part.end_line.is_none()
+                && next.top >= part.top
+                && next.top < part.top + part.height =>
+        {
+            (next.top - part.top).max(1.0)
+        }
+        _ => part.height,
+    }
+}
+
+/// `getEditorLineNumberForPageOffset`: the line at a height of the page. `parts` are those that
+/// show, from the top.
+pub fn line_at(parts: &[Drawn], offset: f32) -> Option<f64> {
+    let visible: Vec<Drawn> = parts
+        .iter()
+        .copied()
+        .filter(|part| part.height > 0.0)
+        .collect();
+    let bottom = |index: usize| visible[index].top + height(&visible, index);
+    // `getLineElementsAtPageOffset`: the first part that ends at the offset or below it.
+    let (mut before, mut index) = (None, visible.len().checked_sub(1)?);
+    let mut low: isize = -1;
+    while low + 1 < index as isize {
+        let middle = ((low + index as isize) / 2) as usize;
+        if bottom(middle) >= offset {
+            index = middle;
+        } else {
+            low = middle as isize;
+            before = Some(middle);
+        }
+    }
+    let (at, next) = if visible[index].top > offset {
+        // Above the first part is the page itself.
+        let Some(before) = before else {
+            return Some(0.0);
+        };
+        (before, Some(index))
+    } else if bottom(index) > offset {
+        (index, Some(index + 1).filter(|next| *next < visible.len()))
+    } else {
+        (index, None)
+    };
+    let part = &visible[at];
+    let (line, within) = (part.line as f64, offset - part.top);
+    let next = next.map(|next| &visible[next]);
+    if let Some(count) = part.lines_of_code() {
+        let content = part.height - part.padding * 2.0;
+        let within = within - part.padding;
+        if (0.0..=content).contains(&within) && content > 0.0 {
+            return Some(line + f64::from(within / content) * count);
+        }
+        if let Some(next) = next.filter(|_| within > content) {
+            let end = line + count;
+            let gap = next.top - (part.top + part.padding + content);
+            return Some(end + f64::from((within - content) / gap) * (next.line as f64 - end));
+        }
+    }
+    Some(match next {
+        Some(next) if next.top > part.top => {
+            line + f64::from(within / (next.top - part.top)) * (next.line as f64 - line)
+        }
+        Some(_) => line,
+        None => line + f64::from(within / height(&visible, at)),
+    })
+}
+
+/// `scrollToRevealSourceLine`: the height of the page that a line is at.
+pub fn offset_of(parts: &[Drawn], line: f64) -> Option<f32> {
+    if line <= 0.0 {
+        return Some(0.0);
+    }
+    let (previous, next) = Lines::new(parts.iter().map(|part| part.line)).around(line);
+    let next = next.map(|next| parts[next]);
+    let between = |from_line: f64, from: f32, next: &Drawn| {
+        let progress = (line - from_line) / (next.line as f64 - from_line);
+        from + progress as f32 * (next.top - from)
+    };
+    let Some(index) = previous else {
+        // The page itself, which goes down to the first part and has the line -1.
+        return next.map(|next| between(-1.0, next.top, &next));
+    };
+    let part = parts[index];
+    let height = height(parts, index);
+    let next = next.filter(|next| next.line != part.line);
+    let start = part.line as f64;
+    if let Some(count) = part.lines_of_code() {
+        let end = start + count;
+        if line < end {
+            let content = part.height - part.padding * 2.0;
+            return Some(part.top + part.padding + content * ((line - start) / count) as f32);
+        }
+        return Some(match next {
+            Some(next) => between(end, part.top + height, &next),
+            None => part.top + height,
+        });
+    }
+    Some(match next {
+        Some(next) => between(start, part.top + height, &next),
+        None => part.top + height * (line - line.floor()) as f32,
+    })
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p markdown`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(markdown): the blocks of a preview, with README HTML
```

### Task 3: The settings of the Markdown preview

Commits on `wip/p26-plan`: `3eb8814` (tests) and `596b3a3` (feat(settings): the settings of the Markdown preview).

Every `markdown.preview.*` setting the preview uses, with VS Code's names, defaults and limits.

**Files:**
- Create: `crates/settings/src/markdown_preview.rs`
- Modify: `Cargo.lock`, `Cargo.toml`, `crates/settings/Cargo.toml`, `crates/settings/src/lib.rs`, `crates/settings/src/values.rs`
- Test: `crates/settings/src/markdown_preview.rs`, `crates/settings/src/lib.rs`

**Interfaces:**
- Consumes: Task 1's `Options` and `FrontMatter`.
- Produces: `Settings.markdown_preview: MarkdownPreviewOptions { render: markdown::Options, font_family, font_size, line_height, scroll_preview_with_editor, scroll_editor_with_preview, mark_editor_selection, double_click_to_switch_to_editor, open_links_in_preview, open_links_beside }` in `crates/settings/src/markdown_preview.rs`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 53ae4a5..72e7db2 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -5161,6 +5161,7 @@ dependencies = [
  "buffer",
  "editor",
  "jsonc-parser",
+ "markdown",
  "serde_json",
 ]
 
diff --git a/Cargo.toml b/Cargo.toml
index 7d67154..5182777 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -20,6 +20,7 @@ buffer = { path = "crates/buffer" }
 editor = { path = "crates/editor" }
 encoding = { path = "crates/encoding" }
 fuzzy = { path = "crates/fuzzy" }
+markdown = { path = "crates/markdown" }
 search = { path = "crates/search" }
 settings = { path = "crates/settings" }
 ui = { path = "crates/ui" }
diff --git a/crates/settings/Cargo.toml b/crates/settings/Cargo.toml
index c8d18e1..b896e35 100644
--- a/crates/settings/Cargo.toml
+++ b/crates/settings/Cargo.toml
@@ -12,4 +12,5 @@ workspace = true
 buffer.workspace = true
 editor.workspace = true
 jsonc-parser = { version = "0.34.2", features = ["cst", "serde"] }
+markdown.workspace = true
 serde_json = "1.0.157"
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 91f82b2..1b568c7 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -6,6 +6,7 @@ mod editors;
 mod explorer;
 mod json;
 mod keybindings;
+mod markdown_preview;
 mod resolver;
 mod search;
 mod values;
diff --git a/crates/settings/src/markdown_preview.rs b/crates/settings/src/markdown_preview.rs
new file mode 100644
index 0000000..fe8647b
--- /dev/null
+++ b/crates/settings/src/markdown_preview.rs
@@ -0,0 +1,75 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::Settings;
+
+    #[test]
+    fn the_defaults_are_those_of_vs_code() {
+        let options = Settings::default().markdown_preview;
+        assert!(!options.render.breaks && options.render.linkify && !options.render.typographer);
+        assert_eq!(options.render.front_matter, FrontMatter::Table);
+        assert_eq!((options.font_size, options.line_height), (14.0, 1.6));
+        assert!(options.font_family.contains("'Segoe UI'"));
+        assert!(options.scroll_preview_with_editor && options.scroll_editor_with_preview);
+        assert!(!options.mark_editor_selection && !options.double_click_to_switch_to_editor);
+        assert!(options.open_links_in_preview && !options.open_links_beside);
+    }
+
+    #[test]
+    fn every_setting_is_read() {
+        let text = r#"{
+            "markdown.preview.breaks": true,
+            "markdown.preview.linkify": false,
+            "markdown.preview.typographer": true,
+            "markdown.preview.frontMatter": "codeBlock",
+            "markdown.preview.fontFamily": "Georgia",
+            "markdown.preview.fontSize": 18,
+            "markdown.preview.lineHeight": 2,
+            "markdown.preview.scrollPreviewWithEditor": false,
+            "markdown.preview.scrollEditorWithPreview": false,
+            "markdown.preview.markEditorSelection": true,
+            "markdown.preview.doubleClickToSwitchToEditor": true,
+            "markdown.preview.openMarkdownLinks": "inEditor",
+            "markdown.links.openLocation": "beside"
+        }"#;
+        assert_eq!(
+            Settings::parse(text).unwrap().markdown_preview,
+            MarkdownPreviewOptions {
+                render: markdown::Options {
+                    breaks: true,
+                    linkify: false,
+                    typographer: true,
+                    front_matter: FrontMatter::CodeBlock,
+                },
+                font_family: "Georgia".to_owned(),
+                font_size: 18.0,
+                line_height: 2.0,
+                scroll_preview_with_editor: false,
+                scroll_editor_with_preview: false,
+                mark_editor_selection: true,
+                double_click_to_switch_to_editor: true,
+                open_links_in_preview: false,
+                open_links_beside: true,
+            }
+        );
+    }
+
+    #[test]
+    fn small_numbers_are_the_smallest_and_other_values_keep_the_defaults() {
+        let text = r#"{
+            "markdown.preview.fontSize": 2,
+            "markdown.preview.lineHeight": 0.1,
+            "markdown.preview.breaks": "yes",
+            "markdown.preview.frontMatter": "other",
+            "markdown.links.openLocation": 3
+        }"#;
+        assert_eq!(
+            Settings::parse(text).unwrap().markdown_preview,
+            MarkdownPreviewOptions {
+                font_size: 8.0,
+                line_height: 0.6,
+                ..MarkdownPreviewOptions::default()
+            }
+        );
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings`.
Expect: does not compile: "no field `markdown_preview` on type `values::Settings`", and "cannot find" `MarkdownPreviewOptions` and `FrontMatter`.

Commit the tests alone:

```text
test(settings): the settings of the Markdown preview
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 1b568c7..c3fba6d 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -26,6 +26,7 @@ pub use explorer::{
 };
 pub use json::set_setting;
 pub use keybindings::{Rule, default_rules, user_rules};
+pub use markdown_preview::MarkdownPreviewOptions;
 pub use resolver::{Resolution, Resolver};
 pub use search::{
     ActionsPosition, CollapseResults, HistorySortOrder, QuickOpenOptions, SearchEditorDoubleClick,
diff --git a/crates/settings/src/markdown_preview.rs b/crates/settings/src/markdown_preview.rs
index fe8647b..bf76275 100644
--- a/crates/settings/src/markdown_preview.rs
+++ b/crates/settings/src/markdown_preview.rs
@@ -1,3 +1,114 @@
+//! The settings of the Markdown preview: VS Code 1.150.0's `markdown.preview.*` and
+//! `markdown.links.openLocation`, as `extensions/markdown-language-features/package.json`
+//! registers them and `src/preview/previewConfig.ts` reads them (MIT, Copyright (c) Microsoft
+//! Corporation). `markdown.styles` is not here: the preview is not drawn with CSS.
+
+use markdown::FrontMatter;
+use serde_json::Value;
+
+/// The smallest `fontSize` and `lineHeight` that `previewConfig.ts` takes.
+const MIN_FONT_SIZE: f64 = 8.0;
+const MIN_LINE_HEIGHT: f64 = 0.6;
+
+#[derive(Debug, Clone, PartialEq)]
+pub struct MarkdownPreviewOptions {
+    /// `breaks`, `linkify`, `typographer` and `frontMatter`: what is in the preview.
+    pub render: markdown::Options,
+    /// `fontFamily`, as CSS writes it.
+    pub font_family: String,
+    /// `fontSize`, in pixels.
+    pub font_size: f32,
+    /// `lineHeight`, in font sizes.
+    pub line_height: f32,
+    /// `scrollPreviewWithEditor`: the preview shows the lines the editor shows.
+    pub scroll_preview_with_editor: bool,
+    /// `scrollEditorWithPreview`: and the other way around.
+    pub scroll_editor_with_preview: bool,
+    /// `markEditorSelection`: a line at the left of the block the cursor is in.
+    pub mark_editor_selection: bool,
+    /// `doubleClickToSwitchToEditor`
+    pub double_click_to_switch_to_editor: bool,
+    /// `openMarkdownLinks`: a link to a Markdown file opens in the preview, and not in an editor.
+    pub open_links_in_preview: bool,
+    /// `markdown.links.openLocation: "beside"`: a link to another file opens at the side.
+    pub open_links_beside: bool,
+}
+
+impl Default for MarkdownPreviewOptions {
+    fn default() -> Self {
+        Self {
+            render: markdown::Options::default(),
+            font_family: "-apple-system, BlinkMacSystemFont, 'Segoe WPC', 'Segoe UI', system-ui, \
+                          'Ubuntu', 'Droid Sans', sans-serif"
+                .to_owned(),
+            font_size: 14.0,
+            line_height: 1.6,
+            scroll_preview_with_editor: true,
+            scroll_editor_with_preview: true,
+            mark_editor_selection: false,
+            double_click_to_switch_to_editor: false,
+            open_links_in_preview: true,
+            open_links_beside: false,
+        }
+    }
+}
+
+impl MarkdownPreviewOptions {
+    /// Takes one setting. Returns false when it is not one of these.
+    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
+        if name == "markdown.links.openLocation" {
+            match value.as_str() {
+                Some("currentGroup") => self.open_links_beside = false,
+                Some("beside") => self.open_links_beside = true,
+                _ => {}
+            }
+            return true;
+        }
+        let Some(key) = name.strip_prefix("markdown.preview.") else {
+            return false;
+        };
+        let flag = |setting: &mut bool| {
+            if let Value::Bool(on) = value {
+                *setting = *on;
+            }
+        };
+        let number = |setting: &mut f32, min: f64| {
+            if let Some(number) = value.as_f64() {
+                *setting = number.max(min) as f32;
+            }
+        };
+        match key {
+            "breaks" => flag(&mut self.render.breaks),
+            "linkify" => flag(&mut self.render.linkify),
+            "typographer" => flag(&mut self.render.typographer),
+            "frontMatter" => match value.as_str() {
+                Some("hide") => self.render.front_matter = FrontMatter::Hide,
+                Some("codeBlock") => self.render.front_matter = FrontMatter::CodeBlock,
+                Some("table") => self.render.front_matter = FrontMatter::Table,
+                _ => {}
+            },
+            "fontFamily" => {
+                if let Some(family) = value.as_str() {
+                    self.font_family = family.to_owned();
+                }
+            }
+            "fontSize" => number(&mut self.font_size, MIN_FONT_SIZE),
+            "lineHeight" => number(&mut self.line_height, MIN_LINE_HEIGHT),
+            "scrollPreviewWithEditor" => flag(&mut self.scroll_preview_with_editor),
+            "scrollEditorWithPreview" => flag(&mut self.scroll_editor_with_preview),
+            "markEditorSelection" => flag(&mut self.mark_editor_selection),
+            "doubleClickToSwitchToEditor" => flag(&mut self.double_click_to_switch_to_editor),
+            "openMarkdownLinks" => match value.as_str() {
+                Some("inPreview") => self.open_links_in_preview = true,
+                Some("inEditor") => self.open_links_in_preview = false,
+                _ => {}
+            },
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
index 0042ed7..d8a3320 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -13,6 +13,7 @@ use serde_json::{Map, Value};
 use crate::editors::EditorPartOptions;
 use crate::explorer::{self, ExplorerOptions, GlobMap};
 use crate::json;
+use crate::markdown_preview::MarkdownPreviewOptions;
 use crate::search::{QuickOpenOptions, SearchOptions};
 use crate::workbench::WorkbenchOptions;
 use crate::zen_mode::ZenModeOptions;
@@ -48,6 +49,8 @@ pub struct Settings {
     pub quick_open: QuickOpenOptions,
     /// `zenMode.*`.
     pub zen_mode: ZenModeOptions,
+    /// `markdown.preview.*` and `markdown.links.openLocation`.
+    pub markdown_preview: MarkdownPreviewOptions,
 }
 
 impl Default for Settings {
@@ -66,6 +69,7 @@ impl Default for Settings {
             search: SearchOptions::default(),
             quick_open: QuickOpenOptions::default(),
             zen_mode: ZenModeOptions::default(),
+            markdown_preview: MarkdownPreviewOptions::default(),
         }
     }
 }
@@ -167,6 +171,7 @@ impl Settings {
             || self.search.set(name, value)
             || self.quick_open.set(name, value)
             || self.zen_mode.set(name, value)
+            || self.markdown_preview.set(name, value)
         {
             return;
         }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(settings): the settings of the Markdown preview
```

### Task 4: The blocks of a preview are drawn as VS Code draws them

Commits on `wip/p26-plan`: `f1431ce` (tests) and `6e48a66` (feat(ui): draw the blocks of a Markdown preview).

`MarkdownPreview` is a GPUI entity that draws the blocks in a virtual list, a piece per top-level block or list item, with the sizes and spaces of `media/markdown.css`. Text is shaped as runs; a paragraph with images or keys in it is laid out word by word. It scrolls with the wheel, the keys and a scrollbar. Images are drawn as their text until Task 5.

**Files:**
- Create: `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/blocks.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/markdown_preview/text.rs`
- Modify: `Cargo.lock`, `crates/theme/src/defaults.rs`, `crates/ui/Cargo.toml`, `crates/ui/src/colors.rs`, `crates/ui/src/editor_font.rs`, `crates/ui/src/lib.rs`
- Test: `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/editor_font.rs`, `crates/ui/src/lib.rs`

**Interfaces:**
- Consumes: Task 2's blocks; Task 3's `MarkdownPreviewOptions`.
- Produces: in `crates/ui/src/markdown_preview.rs`: `struct MarkdownPreview` (`new()`, `set_blocks()`, `scroll_by()`), `enum PreviewEvent { OpenLink(String) }`; in `markdown_preview/blocks.rs`: `Painter`, `Place`, `render_piece()`, `column_widths()`; in `markdown_preview/text.rs`: `Face`, `Painter::text()`, `text_widths()`, `element_id()`; `editor_font::pick_families()`; the colors `textLink.activeForeground`, `textPreformat.*`, `textBlockQuote.*`, `textCodeBlock.background` and `testing.iconPassed`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 72e7db2..c4a0eb2 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -6020,6 +6020,7 @@ dependencies = [
  "gpui",
  "gpui_platform",
  "ignore",
+ "markdown",
  "raw-window-handle",
  "search",
  "settings",
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index 610bf91..c702ca5 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -16,6 +16,7 @@ encoding.workspace = true
 fuzzy.workspace = true
 gpui.workspace = true
 gpui_platform.workspace = true
+markdown.workspace = true
 search.workspace = true
 settings.workspace = true
 state.workspace = true
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index 7ef1b59..ac7ace6 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -168,7 +168,7 @@ mod tests {
         let wanted = names(&["Fira Code", "consolas", "Courier New"]);
         let installed = names(&["Arial", "Consolas", "Courier New"]);
         assert_eq!(
-            pick_families(&wanted, &installed),
+            pick_families(&wanted, &installed, "Consolas"),
             ("Consolas".to_owned(), names(&["Courier New"]))
         );
     }
@@ -177,7 +177,7 @@ mod tests {
     fn without_a_font_list_the_wanted_families_are_tried() {
         let wanted = names(&["Fira Code", "Consolas"]);
         assert_eq!(
-            pick_families(&wanted, &[]),
+            pick_families(&wanted, &[], "Consolas"),
             ("Fira Code".to_owned(), names(&["Consolas"]))
         );
     }
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 1cb3932..badd852 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -27,6 +27,8 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
+#[cfg_attr(not(test), expect(dead_code, reason = "a later task opens it"))]
+mod markdown_preview;
 mod notifications;
 mod open_recent;
 mod panel;
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
new file mode 100644
index 0000000..87c2771
--- /dev/null
+++ b/crates/ui/src/markdown_preview.rs
@@ -0,0 +1,2 @@
+#[cfg(test)]
+mod tests;
diff --git a/crates/ui/src/markdown_preview/tests.rs b/crates/ui/src/markdown_preview/tests.rs
new file mode 100644
index 0000000..4dd2216
--- /dev/null
+++ b/crates/ui/src/markdown_preview/tests.rs
@@ -0,0 +1,226 @@
+use gpui::{
+    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
+    point, px, size,
+};
+
+use super::*;
+
+/// A window of 800 by 600 with a preview of this text.
+fn show<'a>(
+    text: &str,
+    cx: &'a mut TestAppContext,
+) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
+    show_with(text, MarkdownPreviewOptions::default(), cx)
+}
+
+fn show_with<'a>(
+    text: &str,
+    options: MarkdownPreviewOptions,
+    cx: &'a mut TestAppContext,
+) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
+    let blocks = markdown::parse(text, &options.render);
+    let (preview, cx) = cx.add_window_view(|_, cx| {
+        let mut preview = MarkdownPreview::new(options, &EditorOptions::default(), cx);
+        preview.set_blocks(blocks, cx);
+        preview
+    });
+    cx.simulate_resize(size(px(800.0), px(600.0)));
+    cx.run_until_parked();
+    (preview, cx)
+}
+
+fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
+    cx.debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"))
+}
+
+fn top(cx: &mut VisualTestContext, name: &'static str) -> f32 {
+    bounds(cx, name).top().as_f32()
+}
+
+fn bottom(cx: &mut VisualTestContext, name: &'static str) -> f32 {
+    bounds(cx, name).bottom().as_f32()
+}
+
+fn near(a: f32, b: f32) -> bool {
+    (a - b).abs() <= 1.0
+}
+
+#[gpui::test]
+fn blocks_have_the_sizes_and_spaces_of_vs_code(cx: &mut TestAppContext) {
+    let (_, cx) = show("# One\n\ntext\n\n## Two\n\nmore\n\n---\n\nend\n", cx);
+    // `body { padding: 1em 26px 0 }`
+    let heading = bounds(cx, "markdown-h1");
+    assert_eq!(heading.origin, point(px(26.0), px(14.0)));
+    assert_eq!(heading.size.width, px(800.0 - 52.0));
+    // 28 px times 1.25, 0.3em of padding and the line.
+    assert!(near(heading.size.height.as_f32(), 35.0 + 8.4 + 1.0));
+    // 16 px under a heading and 24 above one.
+    let end = bottom(cx, "markdown-h1");
+    assert!(near(top(cx, "markdown-text-text"), end + 16.0));
+    // A line is 1.6 times 14 px.
+    let text = bounds(cx, "markdown-text-text");
+    assert!(near(text.size.height.as_f32(), 22.4));
+    assert!(near(top(cx, "markdown-h2"), text.bottom().as_f32() + 24.0));
+    // The margins of a paragraph and a rule are one.
+    let end = bottom(cx, "markdown-text-more");
+    assert!(near(top(cx, "markdown-rule"), end + 16.0));
+    let end = bottom(cx, "markdown-rule");
+    assert!(near(top(cx, "markdown-text-end"), end + 7.0));
+}
+
+#[gpui::test]
+fn lists_have_markers_beside_their_text(cx: &mut TestAppContext) {
+    let (_, cx) = show("9. nine\n10. ten\n    - in\n\n- dot\n", cx);
+    let text = bounds(cx, "markdown-text-nine");
+    assert_eq!(text.left(), px(26.0 + 40.0));
+    let marker = bounds(cx, "markdown-marker-9.");
+    assert_eq!((marker.left(), marker.top()), (px(26.0), text.top()));
+    assert!(cx.debug_bounds("markdown-marker-10.").is_some());
+    // A list in a list: set in further, with an open bullet.
+    assert_eq!(bounds(cx, "markdown-text-in").left(), px(26.0 + 80.0));
+    assert!(cx.debug_bounds("markdown-marker-◦").is_some());
+    assert!(cx.debug_bounds("markdown-marker-•").is_some());
+}
+
+#[gpui::test]
+fn a_table_is_as_wide_as_its_text_and_not_wider_than_the_page(cx: &mut TestAppContext) {
+    let (_, cx) = show("| a | b |\n|---|---|\n| 1 | 2 |\n", cx);
+    let table = bounds(cx, "markdown-table");
+    assert!(table.size.width < px(100.0), "{table:?}");
+    // The text of a column starts at one place.
+    assert_eq!(
+        bounds(cx, "markdown-text-a").left(),
+        bounds(cx, "markdown-text-1").left()
+    );
+
+    let long = "word ".repeat(100);
+    let (_, cx) = show(&format!("| a | b |\n|---|---|\n| 1 | {long} |\n"), cx);
+    let table = bounds(cx, "markdown-table");
+    assert!(near(table.size.width.as_f32(), 748.0), "{table:?}");
+    // The long text wraps.
+    assert!(table.size.height > px(100.0), "{table:?}");
+}
+
+#[test]
+fn columns_share_what_is_left_by_how_wide_they_want_to_be() {
+    let columns = [(10.0, 50.0), (20.0, 220.0)];
+    assert_eq!(blocks::column_widths(&columns, 400.0), [50.0, 220.0]);
+    assert_eq!(blocks::column_widths(&columns, 150.0), [30.0, 120.0]);
+    // Too narrow: the table is wider than the page and scrolls.
+    assert_eq!(blocks::column_widths(&columns, 5.0), [10.0, 20.0]);
+}
+
+#[gpui::test]
+fn centered_text_and_keys_are_words_that_wrap(cx: &mut TestAppContext) {
+    let (_, cx) = show("<p align=\"center\"><a href=\"x\">go</a></p>\n", cx);
+    let link = bounds(cx, "markdown-link-x");
+    let middle = link.center().x.as_f32();
+    assert!(near(middle, 400.0), "{link:?}");
+}
+
+#[gpui::test]
+fn a_click_on_the_summary_opens_details(cx: &mut TestAppContext) {
+    let text = "<details>\n<summary>More</summary>\n\nhidden\n\n<details>\n<summary>Two</summary>\n\
+                \n\nx\n\n</details>\n</details>\n\n<details>\n<summary>Last</summary>\n\nshown\n\n\
+                </details>\n";
+    let (preview, cx) = show(text, cx);
+    assert!(cx.debug_bounds("markdown-text-hidden").is_none());
+    // The number of the last one counts those that do not show.
+    let last = bounds(cx, "markdown-summary-2").center();
+    cx.simulate_click(last, Modifiers::none());
+    cx.run_until_parked();
+    assert!(cx.debug_bounds("markdown-text-shown").is_some());
+    assert!(cx.debug_bounds("markdown-text-hidden").is_none());
+
+    // They stay open when the text changes.
+    let changed = markdown::parse(&text.replace("shown", "other"), &Default::default());
+    preview.update(cx, |preview, cx| preview.set_blocks(changed, cx));
+    cx.run_until_parked();
+    assert!(cx.debug_bounds("markdown-text-other").is_some());
+}
+
+#[gpui::test]
+fn a_click_on_a_link_asks_the_window_to_open_it(cx: &mut TestAppContext) {
+    let (preview, cx) = show("[here](other.md \"T\") and not here", cx);
+    let events = Rc::new(RefCell::new(Vec::new()));
+    let seen = events.clone();
+    cx.update(|_, cx| {
+        cx.subscribe(&preview, move |_, event: &PreviewEvent, _| {
+            seen.borrow_mut().push(event.clone());
+        })
+        .detach();
+    });
+    let text = bounds(cx, "markdown-text-here and not here");
+    let link = text.origin + point(px(6.0), px(10.0));
+    cx.simulate_mouse_move(link, None, Modifiers::none());
+    cx.run_until_parked();
+    let hovered = preview.read_with(cx, |preview, _| preview.hovered_link);
+    assert_eq!(hovered.map(|(_, link)| link), Some(0));
+    cx.simulate_click(link, Modifiers::none());
+    let beside = text.origin + point(px(90.0), px(10.0));
+    cx.simulate_mouse_move(beside, None, Modifiers::none());
+    cx.simulate_click(beside, Modifiers::none());
+    assert_eq!(
+        *events.borrow(),
+        [PreviewEvent::OpenLink("other.md".into())]
+    );
+    let hovered = preview.read_with(cx, |preview, _| preview.hovered_link);
+    assert_eq!(hovered, None);
+}
+
+#[gpui::test]
+fn the_page_scrolls_with_the_wheel_the_keys_and_the_scrollbar(cx: &mut TestAppContext) {
+    let text = (0..200)
+        .map(|n| format!("line {n}\n\n"))
+        .collect::<String>();
+    let (preview, cx) = show(&text, cx);
+    let scrolled = |cx: &mut VisualTestContext| {
+        cx.run_until_parked();
+        preview.read_with(cx, |preview, _| preview.scroll_top())
+    };
+    assert_eq!(scrolled(cx), 0.0);
+    cx.simulate_event(ScrollEvent {
+        position: point(px(100.0), px(100.0)),
+        delta: ScrollDelta::Pixels(point(px(0.0), px(-100.0))),
+        ..Default::default()
+    });
+    assert_eq!(scrolled(cx), 100.0);
+    cx.update(|window, cx| window.focus(&preview.read(cx).focus.clone(), cx));
+    cx.simulate_keystrokes("down");
+    assert_eq!(scrolled(cx), 140.0);
+    cx.simulate_keystrokes("space pagedown");
+    assert_eq!(scrolled(cx), 140.0 + 2.0 * 525.0);
+    cx.simulate_keystrokes("end");
+    let end = scrolled(cx);
+    assert!(end > 5000.0, "{end}");
+    // `editor.scrollBeyondLastLine`: the last line comes up to the top.
+    let last = top(cx, "markdown-text-line 199");
+    assert!(near(last, 0.0) || last < 30.0, "{last}");
+    cx.simulate_keystrokes("home");
+    assert_eq!(scrolled(cx), 0.0);
+    let bar = bounds(cx, "markdown-scrollbar");
+    cx.simulate_click(bar.center(), Modifiers::none());
+    let middle = scrolled(cx);
+    assert!(
+        near(middle / end, 0.5) && middle > 1000.0,
+        "{middle} of {end}"
+    );
+}
+
+#[gpui::test]
+fn front_matter_shows_as_a_table_or_an_error(cx: &mut TestAppContext) {
+    let (_, cx) = show("---\ntitle: Hello\n---\n\ntext\n", cx);
+    let table = bounds(cx, "markdown-table");
+    // `padding: 6px 13px`, with a border.
+    let title = bounds(cx, "markdown-text-title");
+    assert_eq!(title.left() - table.left(), px(14.0));
+    assert_eq!(title.top() - table.top(), px(7.0));
+    let (_, cx) = show("---\na: [\n---\n", cx);
+    assert!(cx.debug_bounds("markdown-error").is_some());
+}
+
+#[test]
+fn tabs_are_four_columns_wide() {
+    assert_eq!(blocks::expand_tabs("\ta\tb\n\tc"), "    a   b\n    c");
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib markdown_preview`.
Expect: does not compile: "cannot find type `MarkdownPreview` in this scope", and the same for `PreviewEvent`, `MarkdownPreviewOptions` and the module `blocks`.

Commit the tests alone:

```text
test(ui): draw the blocks of a Markdown preview
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 4364529..c3f6955 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -985,6 +985,59 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         "diffEditor.removedTextBackground",
         [Hex(0xff000033), Hex(0xff000033), Unset, Unset],
     ),
+    (
+        "textLink.activeForeground",
+        [
+            Hex(0x3794ffff),
+            Hex(0x006ab1ff),
+            Hex(0x21a6ffff),
+            Hex(0x0f4a85ff),
+        ],
+    ),
+    (
+        "textPreformat.foreground",
+        [
+            Hex(0xd7ba7dff),
+            Hex(0xa31515ff),
+            Hex(0xffffffff),
+            Hex(0xffffffff),
+        ],
+    ),
+    (
+        "textPreformat.background",
+        [Hex(0xffffff1a), Hex(0x0000001a), Unset, Hex(0x09345fff)],
+    ),
+    (
+        "textBlockQuote.background",
+        [Hex(0x222222ff), Hex(0xf2f2f2ff), Unset, Hex(0xf2f2f2ff)],
+    ),
+    (
+        "textBlockQuote.border",
+        [
+            Hex(0x007acc80),
+            Hex(0x007acc80),
+            Hex(0xffffffff),
+            Hex(0x292929ff),
+        ],
+    ),
+    (
+        "textCodeBlock.background",
+        [
+            Hex(0x0a0a0a66),
+            Hex(0xdcdcdc66),
+            Hex(0x000000ff),
+            Hex(0xf2f2f2ff),
+        ],
+    ),
+    (
+        "testing.iconPassed",
+        [
+            Hex(0x73c991ff),
+            Hex(0x73c991ff),
+            Hex(0x73c991ff),
+            Hex(0x007100ff),
+        ],
+    ),
     (
         "textLink.foreground",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 5b064bc..873a41b 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -6,7 +6,7 @@
 // The whole palette is here from the start; later phases use the rest.
 #![allow(dead_code)]
 
-use theme::{Color, ColorTheme, TokenTheme};
+use theme::{Color, ColorTheme, ThemeKind, TokenTheme};
 
 // ── Window chrome ────────────────────────
 
@@ -536,6 +536,21 @@ pub struct Colors {
     pub search_results_info_fg: u32,
     /// `textLink.foreground`.
     pub text_link_fg: u32,
+    /// The Markdown preview: a link under the mouse, inline code, quotes, code blocks, the lines
+    /// of headings and tables, the line under a table's head, the bar at the block of the cursor
+    /// and at the one under the mouse, the check of a copied code block, and the text of an error.
+    pub text_link_active_fg: u32,
+    pub text_preformat_fg: u32,
+    pub text_preformat_bg: u32,
+    pub text_quote_bg: u32,
+    pub text_quote_border: u32,
+    pub text_code_bg: u32,
+    pub markdown_line: u32,
+    pub markdown_line_strong: u32,
+    pub markdown_active_block: u32,
+    pub markdown_hover_block: u32,
+    pub icon_passed: u32,
+    pub editor_error_fg: u32,
     /// Buttons after the first, as in a notification; the border of every button (0 for none).
     pub button_border: u32,
     pub button_secondary_bg: u32,
@@ -726,6 +741,18 @@ impl Colors {
             progress_bar_bg: opaque(BORDER_ACTIVE),
             search_results_info_fg: opaque(TEXT_MUTED),
             text_link_fg: opaque(TEXT_LINK),
+            text_link_active_fg: opaque(TEXT_LINK),
+            text_preformat_fg: opaque(SYNTAX_NUMBER),
+            text_preformat_bg: BUTTON_GHOST_PRESSED,
+            text_quote_bg: opaque(SURFACE_ELEVATED),
+            text_quote_border: opaque(BORDER_STRONG),
+            text_code_bg: opaque(SURFACE_ELEVATED),
+            markdown_line: opaque(BORDER_DEFAULT),
+            markdown_line_strong: opaque(BORDER_HOVER),
+            markdown_active_block: opaque(BORDER_STRONG),
+            markdown_hover_block: opaque(BORDER_HOVER),
+            icon_passed: opaque(SUCCESS),
+            editor_error_fg: opaque(ERROR),
             button_border: 0,
             button_secondary_bg: opaque(BUTTON_SECONDARY_BG),
             button_secondary_fg: opaque(BUTTON_SECONDARY_FG),
@@ -767,6 +794,19 @@ impl Colors {
             } else {
                 0
             };
+        // `markdown.css` has these itself, by the kind of theme; without a rule for it, high
+        // contrast draws the lines in the color of the text.
+        let foreground = color("editor.foreground");
+        let [
+            markdown_line,
+            markdown_line_strong,
+            markdown_active_block,
+            markdown_hover_block,
+        ] = match theme.kind {
+            ThemeKind::Dark => [0xffffff2e, 0xffffffb0, 0xffffff66, 0xffffff99],
+            ThemeKind::Light => [0x0000002e, 0x000000b0, 0x00000026, 0x00000066],
+            _ => [foreground, foreground, 0xffa000b3, 0xffa000ff],
+        };
         Colors {
             title_bar_bg,
             title_bar_fg: color("titleBar.activeForeground"),
@@ -933,6 +973,18 @@ impl Colors {
             progress_bar_bg: color("progressBar.background"),
             search_results_info_fg: color("search.resultsInfoForeground"),
             text_link_fg: color("textLink.foreground"),
+            text_link_active_fg: color("textLink.activeForeground"),
+            text_preformat_fg: color("textPreformat.foreground"),
+            text_preformat_bg: color("textPreformat.background"),
+            text_quote_bg: color("textBlockQuote.background"),
+            text_quote_border: color("textBlockQuote.border"),
+            text_code_bg: color("textCodeBlock.background"),
+            markdown_line,
+            markdown_line_strong,
+            markdown_active_block,
+            markdown_hover_block,
+            icon_passed: color("testing.iconPassed"),
+            editor_error_fg: color("editorError.foreground"),
             button_border: color("button.border"),
             button_secondary_bg: color("button.secondaryBackground"),
             button_secondary_fg: color("button.secondaryForeground"),
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index ac7ace6..7384121 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -30,7 +30,11 @@ pub struct EditorFont {
 impl EditorFont {
     pub fn resolve(options: &FontOptions, window: &Window) -> Self {
         let text_system = window.text_system();
-        let (family, fallbacks) = pick_families(&options.families(), &text_system.all_font_names());
+        let (family, fallbacks) = pick_families(
+            &options.families(),
+            &text_system.all_font_names(),
+            "Consolas",
+        );
         let ligatures = u32::from(options.ligatures);
         let font = Font {
             family: family.into(),
@@ -136,9 +140,13 @@ impl EditorFont {
 }
 
 /// The first wanted family that is installed, and the other installed ones as fallbacks. GPUI
-/// would replace a missing family with a proportional font. `installed` can be empty, when the
-/// text system has no list.
-fn pick_families(wanted: &[String], installed: &[String]) -> (String, Vec<String>) {
+/// would replace a missing family with a proportional font. `last` is for when none of them is.
+/// `installed` can be empty, when the text system has no list.
+pub(crate) fn pick_families(
+    wanted: &[String],
+    installed: &[String],
+    last: &str,
+) -> (String, Vec<String>) {
     let mut families: Vec<String> = if installed.is_empty() {
         wanted.to_vec()
     } else {
@@ -149,7 +157,7 @@ fn pick_families(wanted: &[String], installed: &[String]) -> (String, Vec<String
             .collect()
     };
     if families.is_empty() {
-        families.push("Consolas".to_owned());
+        families.push(last.to_owned());
     }
     let first = families.remove(0);
     (first, families)
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index 87c2771..34ae868 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -1,2 +1,431 @@
+//! The Markdown preview: the blocks of a document (crate `markdown`) drawn with GPUI, as VS Code
+//! 1.150.0's `extensions/markdown-language-features` draws them in a web view with
+//! `media/markdown.css` and the default styles of
+//! `src/vs/workbench/contrib/webview/browser/pre/index.html` (MIT, Copyright (c) Microsoft
+//! Corporation). Only the pieces in view are drawn, a top-level block or an item of a top-level
+//! list each.
+
+mod blocks;
+mod text;
+
 #[cfg(test)]
 mod tests;
+
+use std::cell::{Cell, RefCell};
+use std::collections::HashMap;
+use std::rc::Rc;
+
+use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
+use gpui::{
+    App, Context, EventEmitter, FocusHandle, Focusable, Font, FontFallbacks, FontFeatures,
+    FontStyle, FontWeight, IntoElement, ListAlignment, ListOffset, ListState, MouseButton, Pixels,
+    Render, Size, Window, canvas, div, list, point, prelude::*, px, rgba,
+};
+use markdown::{Block, BlockKind, Link};
+use settings::MarkdownPreviewOptions;
+
+use crate::active_theme;
+use crate::editor_font::pick_families;
+
+/// `markdown.css`: the space at the left and right of the page.
+const SIDE_PADDING: f32 = 26.0;
+/// `::-webkit-scrollbar`
+const SCROLLBAR_WIDTH: f32 = 10.0;
+/// How far below and above the view pieces are laid out.
+const OVERDRAW: f32 = 200.0;
+/// What one press of an arrow key scrolls, as in a browser.
+const LINE_SCROLL: f32 = 40.0;
+
+/// A piece of the document that is laid out on its own.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+enum Piece {
+    /// A top-level block.
+    Block(usize),
+    /// An item of a top-level list: the block, and the item.
+    Item(usize, usize),
+    /// The space after the text, `body.scrollBeyondLastLine`.
+    End,
+}
+
+/// The fonts of the page.
+struct Fonts {
+    body: Font,
+    code: Font,
+}
+
+/// The text a click or the mouse is on: the piece, and which of its texts.
+type TextId = (usize, usize);
+
+/// The narrowest and the widest a column of a table can be.
+type Column = (f32, f32);
+
+/// What the window does for a preview.
+#[derive(Debug, Clone, PartialEq)]
+pub enum PreviewEvent {
+    /// A click on a link: its `href`.
+    OpenLink(String),
+}
+
+pub struct MarkdownPreview {
+    pub focus: FocusHandle,
+    options: MarkdownPreviewOptions,
+    /// `editor.fontFamily`, which code has too.
+    code_font: FontOptions,
+    /// `editor.wordWrap` is on: the lines of code blocks wrap.
+    wrap_code: bool,
+    scroll_beyond_last_line: bool,
+    blocks: Rc<Vec<Block>>,
+    pieces: Vec<Piece>,
+    /// How many `<details>` come before each piece.
+    details_before: Vec<usize>,
+    list: ListState,
+    /// The size of the page, as it was last drawn.
+    page: Rc<Cell<Size<Pixels>>>,
+    /// Found when first drawn.
+    fonts: Option<Rc<Fonts>>,
+    /// The columns of the tables, by the table's address.
+    columns: RefCell<HashMap<usize, Rc<Vec<Column>>>>,
+    /// The link under the mouse: its text, and which of the text's links.
+    hovered_link: Option<(TextId, usize)>,
+    /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
+    drag: Option<(f32, f32, Scrollbar)>,
+}
+
+impl MarkdownPreview {
+    pub fn new(
+        options: MarkdownPreviewOptions,
+        editor: &EditorOptions,
+        cx: &mut Context<Self>,
+    ) -> Self {
+        Self {
+            focus: cx.focus_handle(),
+            options,
+            code_font: editor.font.clone(),
+            wrap_code: editor.word_wrap != WordWrap::Off,
+            scroll_beyond_last_line: editor.scroll_beyond_last_line,
+            blocks: Rc::default(),
+            pieces: Vec::new(),
+            details_before: Vec::new(),
+            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)).measure_all(),
+            page: Rc::default(),
+            fonts: None,
+            columns: RefCell::default(),
+            hovered_link: None,
+            drag: None,
+        }
+    }
+
+    /// Shows the blocks of a document. The place on the page stays.
+    pub fn set_blocks(&mut self, mut blocks: Vec<Block>, cx: &mut Context<Self>) {
+        keep_details(&self.blocks, &mut blocks);
+        self.blocks = Rc::new(blocks);
+        self.pieces.clear();
+        self.details_before.clear();
+        let mut details = 0;
+        for (index, block) in self.blocks.iter().enumerate() {
+            match &block.kind {
+                BlockKind::List(list) => {
+                    for (item, content) in list.items.iter().enumerate() {
+                        self.pieces.push(Piece::Item(index, item));
+                        self.details_before.push(details);
+                        details += count_details(&content.blocks);
+                    }
+                }
+                _ => {
+                    self.pieces.push(Piece::Block(index));
+                    self.details_before.push(details);
+                    details += count_details(std::slice::from_ref(block));
+                }
+            }
+        }
+        self.pieces.push(Piece::End);
+        self.details_before.push(details);
+        let top = self.list.logical_scroll_top();
+        self.list.reset(self.pieces.len());
+        self.list.scroll_to(ListOffset {
+            item_ix: top.item_ix.min(self.pieces.len() - 1),
+            offset_in_item: top.offset_in_item,
+        });
+        self.columns.borrow_mut().clear();
+        self.hovered_link = None;
+        cx.notify();
+    }
+
+    /// Opens or closes a `<details>`, the `ordinal`th of the document.
+    fn toggle_details(&mut self, ordinal: usize, cx: &mut Context<Self>) {
+        let blocks = Rc::make_mut(&mut self.blocks);
+        let mut left = ordinal;
+        each_details(blocks, &mut |details| {
+            if left == 0 {
+                details.open = !details.open;
+            }
+            left = left.wrapping_sub(1);
+        });
+        self.columns.borrow_mut().clear();
+        self.list.remeasure();
+        cx.notify();
+    }
+
+    /// The mouse is on a link, or on none.
+    fn hover_link(&mut self, link: Option<(TextId, usize)>, cx: &mut Context<Self>) {
+        if self.hovered_link != link {
+            self.hovered_link = link;
+            cx.notify();
+        }
+    }
+
+    fn open_link(&mut self, link: &Link, _window: &mut Window, cx: &mut Context<Self>) {
+        cx.emit(PreviewEvent::OpenLink(link.href.clone()));
+    }
+
+    fn fonts(&mut self, window: &Window) -> Rc<Fonts> {
+        self.fonts
+            .get_or_insert_with(|| {
+                let installed = window.text_system().all_font_names();
+                let font = |families: Vec<String>, fallback: &str| {
+                    let (family, fallbacks) = pick_families(&families, &installed, fallback);
+                    Font {
+                        family: family.into(),
+                        features: FontFeatures::default(),
+                        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
+                        weight: FontWeight::NORMAL,
+                        style: FontStyle::Normal,
+                    }
+                };
+                let named = self.options.font_family.split(',');
+                let body = named
+                    .map(|name| name.trim().trim_matches(['"', '\'']).to_owned())
+                    .filter(|name| !name.is_empty())
+                    .collect();
+                Rc::new(Fonts {
+                    body: font(body, "Segoe UI"),
+                    code: font(self.code_font.families(), "Consolas"),
+                })
+            })
+            .clone()
+    }
+
+    /// Scrolls by a distance.
+    pub fn scroll_by(&mut self, distance: f32, cx: &mut Context<Self>) {
+        self.scroll_to_offset(self.scroll_top() + distance, cx);
+    }
+
+    /// How far the page is scrolled.
+    fn scroll_top(&self) -> f32 {
+        -self.list.scroll_px_offset_for_scrollbar().y.as_f32()
+    }
+
+    fn scroll_to_offset(&mut self, top: f32, cx: &mut Context<Self>) {
+        let max = self.list.max_offset_for_scrollbar().y.as_f32();
+        let top = top.clamp(0.0, max.max(0.0));
+        self.list
+            .set_offset_from_scrollbar(point(px(0.0), px(-top)));
+        cx.notify();
+    }
+
+    /// The keys that scroll a page in a browser.
+    fn key_down(
+        &mut self,
+        event: &gpui::KeyDownEvent,
+        _window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let page = self.page.get().height.as_f32() * 0.875;
+        let modifiers = event.keystroke.modifiers;
+        if modifiers.control || modifiers.alt || modifiers.platform {
+            return;
+        }
+        let distance = match event.keystroke.key.as_str() {
+            "up" => -LINE_SCROLL,
+            "down" => LINE_SCROLL,
+            "pageup" => -page,
+            "pagedown" => page,
+            "space" if modifiers.shift => -page,
+            "space" => page,
+            "home" => f32::MIN,
+            "end" => f32::MAX,
+            _ => return,
+        };
+        cx.stop_propagation();
+        self.scroll_by(distance, cx);
+    }
+
+    fn render_scrollbar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
+        let colors = active_theme::colors(cx);
+        let height = self.page.get().height.as_f32();
+        let max = self.list.max_offset_for_scrollbar().y.as_f32();
+        let bar = Scrollbar::new(
+            height.into(),
+            (height + max).into(),
+            self.scroll_top().into(),
+            0.0,
+        )?;
+        let color = if self.drag.is_some() {
+            colors.scrollbar_slider_active
+        } else {
+            colors.scrollbar_slider
+        };
+        let slider = div()
+            .absolute()
+            .left_0()
+            .w_full()
+            .top(px(bar.slider_position() as f32))
+            .h(px(bar.slider_size() as f32))
+            .bg(rgba(color))
+            .hover(move |style| style.bg(rgba(colors.scrollbar_slider_hover)));
+        let track = div()
+            .id("markdown-scrollbar")
+            .debug_selector(|| "markdown-scrollbar".into())
+            .absolute()
+            .top_0()
+            .right_0()
+            .w(px(SCROLLBAR_WIDTH))
+            .h_full()
+            .on_mouse_down(
+                MouseButton::Left,
+                cx.listener(move |preview, event: &gpui::MouseDownEvent, _, cx| {
+                    cx.stop_propagation();
+                    let top = preview.list.viewport_bounds().origin.y;
+                    let offset = f64::from((event.position.y - top).as_f32());
+                    let slider = bar.slider_position();
+                    if offset < slider || offset >= slider + bar.slider_size() {
+                        preview.scroll_to_offset(bar.position_for_click(offset) as f32, cx);
+                    }
+                    preview.drag = Some((event.position.y.as_f32(), preview.scroll_top(), bar));
+                    cx.notify();
+                }),
+            )
+            .child(slider);
+        Some(track)
+    }
+}
+
+/// The `<details>` in these blocks, in the order of the document.
+fn each_details(blocks: &mut [Block], act: &mut dyn FnMut(&mut markdown::Details)) {
+    for block in blocks {
+        match &mut block.kind {
+            BlockKind::Quote(blocks) => each_details(blocks, act),
+            BlockKind::List(list) => {
+                for item in &mut list.items {
+                    each_details(&mut item.blocks, act);
+                }
+            }
+            BlockKind::Table(table) => {
+                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
+                    each_details(&mut cell.blocks, act);
+                }
+            }
+            BlockKind::Details(details) => {
+                act(details);
+                each_details(&mut details.summary, act);
+                each_details(&mut details.blocks, act);
+            }
+            _ => {}
+        }
+    }
+}
+
+fn count_details(blocks: &[Block]) -> usize {
+    blocks
+        .iter()
+        .map(|block| match &block.kind {
+            BlockKind::Quote(blocks) => count_details(blocks),
+            BlockKind::List(list) => list
+                .items
+                .iter()
+                .map(|item| count_details(&item.blocks))
+                .sum(),
+            BlockKind::Table(table) => table
+                .rows
+                .iter()
+                .flat_map(|row| &row.cells)
+                .map(|cell| count_details(&cell.blocks))
+                .sum(),
+            BlockKind::Details(details) => {
+                1 + count_details(&details.summary) + count_details(&details.blocks)
+            }
+            _ => 0,
+        })
+        .sum()
+}
+
+/// What the user opened stays open while the text changes, as `morphdom` keeps it: as long as
+/// there are as many `<details>` as before.
+fn keep_details(before: &[Block], blocks: &mut [Block]) {
+    let count = count_details(before);
+    if count == 0 || count != count_details(blocks) {
+        return;
+    }
+    let mut open = Vec::with_capacity(count);
+    each_details(&mut before.to_vec(), &mut |details| open.push(details.open));
+    let mut open = open.into_iter();
+    each_details(blocks, &mut |details| {
+        details.open = open.next().unwrap_or(details.open);
+    });
+}
+
+impl EventEmitter<PreviewEvent> for MarkdownPreview {}
+
+impl Focusable for MarkdownPreview {
+    fn focus_handle(&self, _cx: &App) -> FocusHandle {
+        self.focus.clone()
+    }
+}
+
+impl Render for MarkdownPreview {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        self.fonts(window);
+        let colors = active_theme::colors(cx);
+        let page = self.page.clone();
+        div()
+            .id("markdown-preview")
+            .debug_selector(|| "markdown-preview".into())
+            .key_context("markdownPreviewFocus")
+            .track_focus(&self.focus)
+            .on_mouse_down(
+                MouseButton::Left,
+                cx.listener(|preview, _, window, cx| window.focus(&preview.focus, cx)),
+            )
+            .on_key_down(cx.listener(Self::key_down))
+            .when(self.drag.is_some(), |page| {
+                page.on_mouse_move(cx.listener(|preview, event: &gpui::MouseMoveEvent, _, cx| {
+                    let Some((y, top, bar)) = preview.drag else {
+                        return;
+                    };
+                    let moved = bar.distance_for_drag((event.position.y.as_f32() - y).into());
+                    preview.scroll_to_offset(top + moved as f32, cx);
+                }))
+                .on_mouse_up(
+                    MouseButton::Left,
+                    cx.listener(|preview, _, _, cx| {
+                        preview.drag = None;
+                        cx.notify();
+                    }),
+                )
+                .on_mouse_up_out(
+                    MouseButton::Left,
+                    cx.listener(|preview, _, _, cx| {
+                        preview.drag = None;
+                        cx.notify();
+                    }),
+                )
+            })
+            .relative()
+            .size_full()
+            .overflow_hidden()
+            .bg(rgba(colors.editor_bg))
+            .text_color(rgba(colors.editor_fg))
+            // Before the pieces: they are laid out when the list is, right after this.
+            .child(
+                canvas(move |bounds, _, _| page.set(bounds.size), |_, _, _, _| {})
+                    .absolute()
+                    .size_full(),
+            )
+            .child(
+                list(self.list.clone(), cx.processor(Self::render_piece))
+                    .size_full()
+                    .into_any_element(),
+            )
+            .children(self.render_scrollbar(cx))
+    }
+}
diff --git a/crates/ui/src/markdown_preview/blocks.rs b/crates/ui/src/markdown_preview/blocks.rs
new file mode 100644
index 0000000..e64e0d4
--- /dev/null
+++ b/crates/ui/src/markdown_preview/blocks.rs
@@ -0,0 +1,702 @@
+//! The blocks of the preview, laid out as `media/markdown.css` and a browser do.
+
+use std::rc::Rc;
+
+use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px, rgba, svg};
+use markdown::{Align, Block, BlockKind, Cell, Inline, Item, Table};
+
+use super::text::{Face, element_id};
+use super::{Column, Fonts, MarkdownPreview, Piece, SCROLLBAR_WIDTH, SIDE_PADDING, TextId};
+use crate::active_theme;
+use crate::colors::Colors;
+use crate::icons;
+
+/// A browser's `padding-left` of `ul` and `ol`, where the bullets and numbers are.
+const LIST_INDENT: f32 = 40.0;
+/// Between a bullet or number and the text.
+const MARKER_GAP: f32 = 8.0;
+/// `code { line-height: 1.357em }`
+const CODE_LINE_HEIGHT: f32 = 1.357;
+/// `pre { padding: 16px }`
+pub(super) const CODE_PADDING: f32 = 16.0;
+/// `body.scrollBeyondLastLine { margin-bottom: calc(100vh - 22px) }`
+const LAST_LINE: f32 = 22.0;
+
+/// Where a block is: how wide it may be, and what it is in.
+#[derive(Debug, Clone, Copy)]
+pub(super) struct Place {
+    pub width: f32,
+    pub in_item: bool,
+    /// How many lists it is in, bullets and numbers alike.
+    pub lists: usize,
+    /// In the head of a table: bold.
+    pub weight: FontWeight,
+}
+
+/// Draws the blocks of one piece.
+pub(super) struct Painter<'a, 'b> {
+    pub view: &'a MarkdownPreview,
+    pub fonts: Rc<Fonts>,
+    pub colors: Colors,
+    pub piece: usize,
+    /// The next text's number, and the next `<details>`' in the document.
+    pub texts: usize,
+    pub details: usize,
+    pub window: &'a mut Window,
+    pub cx: &'a mut Context<'b, MarkdownPreview>,
+}
+
+/// The space above and below a block, before those of its neighbors run together with it.
+fn margins(block: &Block, place: Place, em: f32) -> (f32, f32) {
+    match &block.kind {
+        BlockKind::Heading(1, _) => (0.0, 16.0),
+        BlockKind::Heading(..) => (24.0, 16.0),
+        BlockKind::Paragraph(_) if place.in_item => (0.0, 0.7 * em),
+        BlockKind::Paragraph(_) | BlockKind::Error { .. } => (0.0, 16.0),
+        BlockKind::Text(_) => (0.0, 0.0),
+        BlockKind::Code { .. } => (0.0, em),
+        BlockKind::Rule => (0.5 * em, 0.5 * em),
+        BlockKind::Quote(blocks) => inner_margins(blocks, place, em),
+        BlockKind::Details(details) => (
+            0.0,
+            if details.open {
+                inner_margins(&details.blocks, place, em).1
+            } else {
+                0.0
+            },
+        ),
+        BlockKind::List(list) => {
+            let inside = Place {
+                in_item: true,
+                ..place
+            };
+            let last = list
+                .items
+                .last()
+                .map_or(0.0, |item| inner_margins(&item.blocks, inside, em).1);
+            (0.0, last.max(0.7 * em))
+        }
+        BlockKind::Table(table) if table.front_matter => (0.0, 16.0),
+        BlockKind::Table(_) => (0.0, 0.7 * em),
+    }
+}
+
+/// The margins of the first and the last of these blocks, which stick out of what they are in.
+fn inner_margins(blocks: &[Block], place: Place, em: f32) -> (f32, f32) {
+    let first = blocks
+        .first()
+        .map_or(0.0, |block| margins(block, place, em).0);
+    let last = blocks
+        .last()
+        .map_or(0.0, |block| margins(block, place, em).1);
+    (first, last)
+}
+
+/// The space between two blocks: the larger of theirs.
+fn gap(before: Option<&Block>, block: &Block, place: Place, em: f32) -> f32 {
+    let below = before.map_or(0.0, |before| margins(before, place, em).1);
+    below.max(margins(block, place, em).0)
+}
+
+/// The widths of a table's columns, from the narrowest and the widest each can be: `auto` table
+/// layout.
+pub(super) fn column_widths(columns: &[Column], width: f32) -> Vec<f32> {
+    let min: f32 = columns.iter().map(|(min, _)| min).sum();
+    let max: f32 = columns.iter().map(|(_, max)| max).sum();
+    if max <= width {
+        return columns.iter().map(|(_, max)| *max).collect();
+    }
+    let spare = (width - min).max(0.0);
+    let wanted = (max - min).max(f32::EPSILON);
+    columns
+        .iter()
+        .map(|(min, max)| min + spare * (max - min) / wanted)
+        .collect()
+}
+
+impl MarkdownPreview {
+    pub(super) fn render_piece(
+        &mut self,
+        index: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> AnyElement {
+        let Some(piece) = self.pieces.get(index).copied() else {
+            return div().into_any_element();
+        };
+        let em = self.options.font_size;
+        let place = Place {
+            width: (self.page.get().width.as_f32() - SIDE_PADDING * 2.0).max(SCROLLBAR_WIDTH),
+            in_item: false,
+            lists: 0,
+            weight: FontWeight::NORMAL,
+        };
+        let blocks = self.blocks.clone();
+        let mut painter = Painter {
+            fonts: self.fonts(window),
+            colors: active_theme::colors(cx),
+            piece: index,
+            texts: 0,
+            details: self.details_before[index],
+            view: self,
+            window,
+            cx,
+        };
+        let above = |block: usize| {
+            let before = block.checked_sub(1).map(|before| &blocks[before]);
+            gap(before, &blocks[block], place, em)
+        };
+        let (above, element) = match piece {
+            Piece::Block(block) => (above(block), painter.block(&blocks[block], place)),
+            Piece::Item(block, item) => {
+                let BlockKind::List(list) = &blocks[block].kind else {
+                    return div().into_any_element();
+                };
+                let above = match item.checked_sub(1) {
+                    None => above(block),
+                    Some(before) => item_gap(&list.items[before], &list.items[item], place, em),
+                };
+                (
+                    above,
+                    painter.item(list.start, item, &list.items[item], place),
+                )
+            }
+            Piece::End => {
+                let last = blocks
+                    .last()
+                    .map_or(0.0, |block| margins(block, place, em).1);
+                let height = painter.view.page.get().height;
+                let space = if painter.view.scroll_beyond_last_line {
+                    (height.as_f32() - LAST_LINE).max(0.0)
+                } else {
+                    0.0
+                };
+                (0.0, div().h(px(last.max(space))).into_any_element())
+            }
+        };
+        // `body { padding-top: 1em }`
+        let top = if index == 0 { em } else { 0.0 };
+        div()
+            .w_full()
+            .px(px(SIDE_PADDING))
+            .pt(px(top + above))
+            .child(element)
+            .into_any_element()
+    }
+}
+
+/// The space between two items of a list.
+fn item_gap(before: &Item, item: &Item, place: Place, em: f32) -> f32 {
+    let inside = Place {
+        in_item: true,
+        ..place
+    };
+    let below = inner_margins(&before.blocks, inside, em).1;
+    below.max(inner_margins(&item.blocks, inside, em).0)
+}
+
+impl Painter<'_, '_> {
+    pub(super) fn next_text(&mut self) -> TextId {
+        self.texts += 1;
+        (self.piece, self.texts)
+    }
+
+    /// The font size of the page.
+    fn em(&self) -> f32 {
+        self.view.options.font_size
+    }
+
+    fn face(&self, place: Place) -> Face {
+        let size = self.em();
+        Face {
+            size,
+            line_height: size * self.view.options.line_height,
+            weight: place.weight,
+            color: self.colors.editor_fg,
+        }
+    }
+
+    fn heading_face(&self, level: u8) -> Face {
+        let times = match level {
+            1 => 2.0,
+            2 => 1.5,
+            3 => 1.25,
+            4 => 1.0,
+            5 => 0.875,
+            _ => 0.85,
+        };
+        let size = self.em() * times;
+        Face {
+            size,
+            line_height: size * 1.25,
+            weight: FontWeight::SEMIBOLD,
+            color: self.colors.editor_fg,
+        }
+    }
+
+    /// Blocks under each other, with the space between them.
+    pub(super) fn blocks(&mut self, blocks: &[Block], place: Place) -> gpui::Div {
+        let em = self.em();
+        let mut column = div().w_full().flex().flex_col();
+        for (index, block) in blocks.iter().enumerate() {
+            // The space above the first one is outside of what it is in.
+            let above = match index.checked_sub(1) {
+                Some(before) => gap(Some(&blocks[before]), block, place, em),
+                None => 0.0,
+            };
+            let element = self.block(block, place);
+            column = column.child(div().w_full().pt(px(above)).child(element));
+        }
+        column
+    }
+
+    pub(super) fn block(&mut self, block: &Block, place: Place) -> AnyElement {
+        let element = match &block.kind {
+            BlockKind::Heading(level, inlines) => {
+                let face = self.heading_face(*level);
+                let color = self.colors.markdown_line;
+                div()
+                    .w_full()
+                    .debug_selector({
+                        let level = *level;
+                        move || format!("markdown-h{level}")
+                    })
+                    .when(*level <= 2, |heading| {
+                        heading
+                            .pb(px(face.size * 0.3))
+                            .border_b_1()
+                            .border_color(rgba(color))
+                    })
+                    .child(self.text(inlines, face, block.align))
+            }
+            BlockKind::Paragraph(inlines) | BlockKind::Text(inlines) => {
+                let face = self.face(place);
+                div().w_full().child(self.text(inlines, face, block.align))
+            }
+            BlockKind::Rule => div()
+                .w_full()
+                .debug_selector(|| "markdown-rule".into())
+                .h(px(2.0))
+                .border_b_1()
+                .border_color(rgba(self.colors.markdown_line)),
+            BlockKind::Code { language, text } => self.code(language.as_deref(), text, place),
+            BlockKind::Quote(blocks) => {
+                let inside = Place {
+                    width: place.width - 5.0 - 10.0 - 16.0,
+                    ..place
+                };
+                div()
+                    .w_full()
+                    .debug_selector(|| "markdown-quote".into())
+                    .pl(px(10.0))
+                    .pr(px(16.0))
+                    .border_l(px(5.0))
+                    .rounded(px(2.0))
+                    .border_color(rgba(self.colors.text_quote_border))
+                    .bg(rgba(self.colors.text_quote_bg))
+                    .child(self.blocks(blocks, inside))
+            }
+            BlockKind::List(list) => {
+                let em = self.em();
+                let mut column = div().w_full().flex().flex_col();
+                for (index, item) in list.items.iter().enumerate() {
+                    let above = match index.checked_sub(1) {
+                        Some(before) => item_gap(&list.items[before], item, place, em),
+                        None => 0.0,
+                    };
+                    let element = self.item(list.start, index, item, place);
+                    column = column.child(div().w_full().pt(px(above)).child(element));
+                }
+                column
+            }
+            BlockKind::Table(table) => self.table(table, block.align, place),
+            BlockKind::Details(details) => {
+                let ordinal = self.details;
+                self.details += 1;
+                let id = self.next_text();
+                let icon = if details.open {
+                    icons::CHEVRON_DOWN
+                } else {
+                    icons::CHEVRON_RIGHT
+                };
+                let em = self.em();
+                let color = self.colors.editor_fg;
+                let line_height = self.face(place).line_height;
+                let summary = div()
+                    .id(element_id("summary", id))
+                    .debug_selector(move || format!("markdown-summary-{ordinal}"))
+                    .w_full()
+                    .flex()
+                    .flex_row()
+                    .on_click(self.cx.listener(move |preview, _, _, cx| {
+                        preview.toggle_details(ordinal, cx);
+                    }))
+                    .child(
+                        div()
+                            .flex_none()
+                            .w(px(em + 2.0))
+                            .h(px(line_height))
+                            .flex()
+                            .items_center()
+                            .child(
+                                svg()
+                                    .data(icon.as_bytes())
+                                    .size(px(em))
+                                    .text_color(rgba(color)),
+                            ),
+                    );
+                let inside = Place {
+                    width: place.width - em - 2.0,
+                    ..place
+                };
+                let summary = summary.child(
+                    div()
+                        .flex_1()
+                        .min_w_0()
+                        .child(self.blocks(&details.summary, inside)),
+                );
+                let content = if details.open {
+                    let above = inner_margins(&details.blocks, place, em).0;
+                    let blocks = self.blocks(&details.blocks, place);
+                    Some(div().w_full().pt(px(above)).child(blocks))
+                } else {
+                    // Their numbers are taken all the same.
+                    self.details += super::count_details(&details.blocks);
+                    None
+                };
+                div().w_full().child(summary).children(content)
+            }
+            BlockKind::Error { title, detail } => {
+                let color = self.colors.editor_error_fg;
+                let face = Face {
+                    color,
+                    ..self.face(place)
+                };
+                let line_height = px(face.line_height);
+                div()
+                    .w_full()
+                    .debug_selector(|| "markdown-error".into())
+                    .px(px(13.0))
+                    .py(px(8.0))
+                    .border_l(px(4.0))
+                    .border_color(rgba(color))
+                    .bg(rgba(self.colors.input_error_bg))
+                    .text_color(rgba(color))
+                    .text_size(px(face.size))
+                    .line_height(line_height)
+                    .child(
+                        div()
+                            .font(self.fonts.body.clone())
+                            .font_weight(FontWeight::BOLD)
+                            .child(title.clone()),
+                    )
+                    .child(
+                        div()
+                            .pt(px(6.0))
+                            .font(self.fonts.code.clone())
+                            .child(detail.clone()),
+                    )
+            }
+        };
+        element.into_any_element()
+    }
+
+    /// An item of a list: its bullet or number at the left of its blocks.
+    pub(super) fn item(
+        &mut self,
+        start: Option<u64>,
+        index: usize,
+        item: &Item,
+        place: Place,
+    ) -> AnyElement {
+        let marker = match (start, place.lists) {
+            (Some(first), _) => format!("{}.", first.saturating_add(index as u64)),
+            (None, 0) => "•".to_owned(),
+            (None, 1) => "◦".to_owned(),
+            (None, _) => "▪".to_owned(),
+        };
+        let face = self.face(place);
+        let inside = Place {
+            width: place.width - LIST_INDENT,
+            in_item: true,
+            lists: place.lists + 1,
+            ..place
+        };
+        let name = marker.clone();
+        div()
+            .w_full()
+            .flex()
+            .flex_row()
+            .child(
+                div()
+                    .debug_selector(move || format!("markdown-marker-{name}"))
+                    .flex_none()
+                    .w(px(LIST_INDENT))
+                    .pr(px(MARKER_GAP))
+                    .flex()
+                    .justify_end()
+                    .whitespace_nowrap()
+                    .font(self.fonts.body.clone())
+                    .text_size(px(face.size))
+                    .line_height(px(face.line_height))
+                    .child(marker),
+            )
+            .child(
+                div()
+                    .flex_1()
+                    .min_w_0()
+                    .child(self.blocks(&item.blocks, inside)),
+            )
+            .into_any_element()
+    }
+
+    /// The narrowest and the widest these blocks can be.
+    fn widths(&self, blocks: &[Block], place: Place) -> (f32, f32) {
+        let mut widest = (1.0_f32, 1.0_f32);
+        for block in blocks {
+            let (min, max) = match &block.kind {
+                BlockKind::Heading(level, inlines) => {
+                    self.text_widths(inlines, self.heading_face(*level))
+                }
+                BlockKind::Paragraph(inlines) | BlockKind::Text(inlines) => {
+                    self.text_widths(inlines, self.face(place))
+                }
+                BlockKind::Code { text, .. } => {
+                    let style = markdown::Style {
+                        code: true,
+                        ..markdown::Style::default()
+                    };
+                    let longest = text.lines().max_by_key(|line| line.len()).unwrap_or("");
+                    let line = [Inline::Text(longest.to_owned(), style)];
+                    let (_, max) = self.text_widths(&line, self.face(place));
+                    (100.0, max + CODE_PADDING * 2.0 + 2.0)
+                }
+                BlockKind::Quote(blocks) => {
+                    let (min, max) = self.widths(blocks, place);
+                    (min + 31.0, max + 31.0)
+                }
+                BlockKind::List(list) => {
+                    list.items.iter().fold((0.0_f32, 0.0_f32), |widest, item| {
+                        let (min, max) = self.widths(&item.blocks, place);
+                        (
+                            widest.0.max(min + LIST_INDENT),
+                            widest.1.max(max + LIST_INDENT),
+                        )
+                    })
+                }
+                BlockKind::Table(table) => {
+                    let columns = self.columns(table, place);
+                    (
+                        columns.iter().map(|(min, _)| min).sum(),
+                        columns.iter().map(|(_, max)| max).sum(),
+                    )
+                }
+                BlockKind::Details(details) => {
+                    let summary = self.widths(&details.summary, place);
+                    let content = self.widths(&details.blocks, place);
+                    let arrow = self.em() + 2.0;
+                    (
+                        content.0.max(summary.0 + arrow),
+                        content.1.max(summary.1 + arrow),
+                    )
+                }
+                BlockKind::Rule | BlockKind::Error { .. } => (0.0, 0.0),
+            };
+            widest = (widest.0.max(min), widest.1.max(max));
+        }
+        widest
+    }
+
+    /// The narrowest and the widest each column of a table can be, with the space in its cells.
+    fn columns(&self, table: &Table, place: Place) -> Rc<Vec<Column>> {
+        let key = std::ptr::from_ref(table) as usize;
+        if let Some(columns) = self.view.columns.borrow().get(&key) {
+            return columns.clone();
+        }
+        let side = cell_padding(table).0 * 2.0 + if table.front_matter { 1.0 } else { 0.0 };
+        let mut columns: Vec<Column> = Vec::new();
+        // Cells over several columns only widen the last of them.
+        for wide in [false, true] {
+            for row in &table.rows {
+                let mut at = 0;
+                for cell in &row.cells {
+                    let end = at + usize::from(cell.columns);
+                    if columns.len() < end {
+                        columns.resize(end, (0.0, 0.0));
+                    }
+                    if (cell.columns > 1) == wide {
+                        let (min, max) = self.widths(&cell.blocks, cell_place(cell, place));
+                        let others = columns[at..end - 1].iter().fold((0.0, 0.0), |sum, column| {
+                            (sum.0 + column.0, sum.1 + column.1)
+                        });
+                        let last = &mut columns[end - 1];
+                        last.0 = last.0.max(min + side - others.0);
+                        last.1 = last.1.max(max + side - others.1).max(last.0);
+                    }
+                    at = end;
+                }
+            }
+        }
+        let columns = Rc::new(columns);
+        self.view.columns.borrow_mut().insert(key, columns.clone());
+        columns
+    }
+
+    fn table(&mut self, table: &Table, align: Align, place: Place) -> gpui::Div {
+        let columns = column_widths(&self.columns(table, place), place.width);
+        let (side, top) = cell_padding(table);
+        let colors = self.colors;
+        let mut body_rows = 0;
+        let mut rows = Vec::new();
+        for (number, row) in table.rows.iter().enumerate() {
+            let mut line = div().flex().flex_row();
+            let mut at = 0;
+            for cell in &row.cells {
+                let end = (at + usize::from(cell.columns)).min(columns.len());
+                let width: f32 = columns[at..end].iter().sum();
+                let first_column = at == 0;
+                at = end;
+                let mut inside = cell_place(cell, place);
+                inside.width = width - side * 2.0;
+                let content = self.blocks(&cell.blocks, inside);
+                line = line.child(
+                    div()
+                        .flex_none()
+                        .w(px(width))
+                        .px(px(side))
+                        .py(px(top))
+                        // `td { vertical-align: inherit }`, which is `middle` in a row.
+                        .when(!table.front_matter, |cell| {
+                            cell.flex().flex_col().justify_center()
+                        })
+                        .map(|element| {
+                            if table.front_matter {
+                                element
+                                    .border_color(rgba(colors.widget_border_outer))
+                                    .border_r_1()
+                                    .border_b_1()
+                                    .when(first_column, |cell| cell.border_l_1())
+                                    .when(number == 0, |cell| cell.border_t_1())
+                            } else if cell.header {
+                                element
+                                    .border_color(rgba(colors.markdown_line_strong))
+                                    .border_b_1()
+                            } else {
+                                element
+                                    .border_color(rgba(colors.markdown_line))
+                                    .when(!row.head && body_rows > 0, |cell| cell.border_t_1())
+                            }
+                        })
+                        .child(content),
+                );
+            }
+            if !row.head {
+                body_rows += 1;
+            }
+            rows.push(line);
+        }
+        let id = self.next_text();
+        let table = div()
+            .id(element_id("table", id))
+            .debug_selector(|| "markdown-table".into())
+            .max_w_full()
+            .overflow_x_scroll()
+            .restrict_scroll_to_axis()
+            .flex()
+            .flex_col()
+            .children(rows);
+        let row = div().w_full().flex().flex_row();
+        match align {
+            Align::Left => row,
+            Align::Center => row.justify_center(),
+            Align::Right => row.justify_end(),
+        }
+        .child(table)
+    }
+
+    /// A code block.
+    fn code(&mut self, _language: Option<&str>, text: &str, _place: Place) -> gpui::Div {
+        let id = self.next_text();
+        let size = self.em();
+        // `tab-size: 4`
+        let text: SharedString = expand_tabs(text).into();
+        div()
+            .w_full()
+            .debug_selector(|| "markdown-code".into())
+            .rounded(px(3.0))
+            .border_1()
+            .border_color(rgba(self.colors.widget_border_outer))
+            .bg(rgba(self.colors.text_code_bg))
+            .child(
+                div()
+                    .id(element_id("code", id))
+                    .w_full()
+                    .p(px(CODE_PADDING))
+                    .overflow_x_scroll()
+                    .restrict_scroll_to_axis()
+                    .font(self.fonts.code.clone())
+                    .text_size(px(size))
+                    .line_height(px(size * CODE_LINE_HEIGHT))
+                    .when(!self.view.wrap_code, |code| code.whitespace_nowrap())
+                    .child(text),
+            )
+    }
+
+    /// An image: its text, until images are here.
+    pub(super) fn image(&mut self, image: &markdown::Image, _face: Face) -> AnyElement {
+        div()
+            .font(self.fonts.body.clone())
+            .child(image.alt.clone())
+            .into_any_element()
+    }
+
+    pub(super) fn image_width(&self, _image: &markdown::Image) -> f32 {
+        0.0
+    }
+}
+
+/// The space in a cell, at its sides and above and below its text.
+fn cell_padding(table: &Table) -> (f32, f32) {
+    if table.front_matter {
+        (13.0, 6.0)
+    } else {
+        (10.0, 5.0)
+    }
+}
+
+/// `th` is bold.
+fn cell_place(cell: &Cell, place: Place) -> Place {
+    Place {
+        in_item: false,
+        weight: if cell.header {
+            FontWeight::BOLD
+        } else {
+            place.weight
+        },
+        ..place
+    }
+}
+
+/// Spaces for the tabs, up to the next fourth column.
+pub(super) fn expand_tabs(text: &str) -> String {
+    let mut out = String::with_capacity(text.len());
+    let mut column = 0;
+    for c in text.chars() {
+        match c {
+            '\t' => {
+                let spaces = 4 - column % 4;
+                out.extend(std::iter::repeat_n(' ', spaces));
+                column += spaces;
+            }
+            '\n' => {
+                out.push(c);
+                column = 0;
+            }
+            _ => {
+                out.push(c);
+                column += 1;
+            }
+        }
+    }
+    out
+}
diff --git a/crates/ui/src/markdown_preview/text.rs b/crates/ui/src/markdown_preview/text.rs
new file mode 100644
index 0000000..07f5684
--- /dev/null
+++ b/crates/ui/src/markdown_preview/text.rs
@@ -0,0 +1,487 @@
+//! The text of a block: runs in one or more fonts with links and code in them, or, when images,
+//! keys or raised text are in it, words and images that wrap one by one.
+
+use std::ops::Range;
+
+use gpui::{
+    AnyElement, Bounds, ElementId, FontStyle, FontWeight, InteractiveText, SharedString,
+    StrikethroughStyle, StyledText, TextRun, UnderlineStyle, canvas, div, fill, point, prelude::*,
+    px, rgba, size,
+};
+use markdown::{Align, Inline, Style};
+
+use super::blocks::Painter;
+
+/// The space around inline code, which `padding: 1px 3px` makes: a hair space.
+const CODE_SPACE: &str = "\u{200a}";
+/// The height of a line of text in its own font, over the size of the font: what the background
+/// of inline code covers.
+const CONTENT_HEIGHT: f32 = 1.17;
+/// `font-size: smaller`, for `sub` and `sup`.
+const SMALLER: f32 = 1.0 / 1.2;
+
+/// How the text of a block looks.
+#[derive(Debug, Clone, Copy)]
+pub(super) struct Face {
+    pub size: f32,
+    /// In pixels.
+    pub line_height: f32,
+    pub weight: FontWeight,
+    pub color: u32,
+}
+
+/// The text of a block as one string: its runs, and what is a link and what is code in it.
+struct Shaped {
+    text: String,
+    runs: Vec<TextRun>,
+    links: Vec<Range<usize>>,
+    code: Vec<Range<usize>>,
+}
+
+/// Whether this text needs words and images that wrap one by one.
+fn has_boxes(inlines: &[Inline]) -> bool {
+    inlines.iter().any(|inline| match inline {
+        Inline::Text(_, style) => style.keyboard || style.sub || style.sup,
+        Inline::Image(_) => true,
+        Inline::Break => false,
+    })
+}
+
+impl Painter<'_, '_> {
+    /// The run of a text in its style. `hovered` is whether the mouse is on its link.
+    fn run(&self, len: usize, style: &Style, face: Face, hovered: bool) -> TextRun {
+        let fonts = &self.fonts;
+        let colors = &self.colors;
+        let mut font = if style.code {
+            fonts.code.clone()
+        } else {
+            fonts.body.clone()
+        };
+        font.weight = if style.bold && face.weight < FontWeight::BOLD {
+            FontWeight::BOLD
+        } else {
+            face.weight
+        };
+        if style.italic {
+            font.style = FontStyle::Italic;
+        }
+        let color = if style.code {
+            colors.text_preformat_fg
+        } else if hovered {
+            colors.text_link_active_fg
+        } else if style.link.is_some() {
+            colors.text_link_fg
+        } else {
+            face.color
+        };
+        let line = px(1.0);
+        TextRun {
+            len,
+            font,
+            color: rgba(color).into(),
+            background_color: None,
+            // `a code` always has it.
+            underline: (style.underline || hovered || (style.code && style.link.is_some()))
+                .then_some(UnderlineStyle {
+                    thickness: line,
+                    color: None,
+                    wavy: false,
+                }),
+            strikethrough: style.strike.then_some(StrikethroughStyle {
+                thickness: line,
+                color: None,
+            }),
+        }
+    }
+
+    fn shape(&self, inlines: &[Inline], face: Face, hovered: Option<usize>) -> Shaped {
+        let mut shaped = Shaped {
+            text: String::new(),
+            runs: Vec::new(),
+            links: Vec::new(),
+            code: Vec::new(),
+        };
+        let mut link = None;
+        for inline in inlines {
+            let (text, style) = match inline {
+                Inline::Text(text, style) => (text.as_str(), style),
+                Inline::Break => {
+                    shaped.text.push('\n');
+                    shaped
+                        .runs
+                        .push(self.run(1, &Style::default(), face, false));
+                    link = None;
+                    continue;
+                }
+                Inline::Image(_) => continue,
+            };
+            let start = shaped.text.len();
+            let is_hovered = |index: usize| style.link.is_some() && hovered == Some(index);
+            let index = match (&style.link, link) {
+                (Some(target), Some(before)) if std::sync::Arc::ptr_eq(target, before) => {
+                    shaped.links.len() - 1
+                }
+                _ => shaped.links.len(),
+            };
+            let hovered = is_hovered(index);
+            if style.code {
+                let space = Style {
+                    link: style.link.clone(),
+                    ..Style::default()
+                };
+                let edge = self.run(CODE_SPACE.len(), &space, face, hovered);
+                shaped.text.push_str(CODE_SPACE);
+                shaped.text.push_str(text);
+                shaped.text.push_str(CODE_SPACE);
+                shaped.runs.push(edge.clone());
+                shaped.runs.push(self.run(text.len(), style, face, hovered));
+                shaped.runs.push(edge);
+                shaped.code.push(start..shaped.text.len());
+            } else {
+                shaped.text.push_str(text);
+                shaped.runs.push(self.run(text.len(), style, face, hovered));
+            }
+            let end = shaped.text.len();
+            match &style.link {
+                Some(_) if index < shaped.links.len() => shaped.links[index].end = end,
+                Some(_) => shaped.links.push(start..end),
+                None => {}
+            }
+            link = style.link.as_ref();
+        }
+        shaped
+    }
+
+    /// The text of a block, over the whole width.
+    pub(super) fn text(&mut self, inlines: &[Inline], face: Face, align: Align) -> AnyElement {
+        let element = if align != Align::Left || has_boxes(inlines) {
+            self.words(inlines, face, align)
+        } else {
+            self.lines(inlines, face)
+        };
+        div()
+            .w_full()
+            .text_size(px(face.size))
+            .line_height(px(face.line_height))
+            .child(element)
+            .into_any_element()
+    }
+
+    /// Text that wraps by itself.
+    fn lines(&mut self, inlines: &[Inline], face: Face) -> AnyElement {
+        let id = self.next_text();
+        let hovered = self
+            .view
+            .hovered_link
+            .filter(|(text, _)| *text == id)
+            .map(|(_, link)| link);
+        let Shaped {
+            text,
+            runs,
+            links,
+            code,
+        } = self.shape(inlines, face, hovered);
+        let name: SharedString = text.clone().into();
+        let text = StyledText::new(text).with_runs(runs);
+        let background = (!code.is_empty()).then(|| {
+            let layout = text.layout().clone();
+            let color = self.colors.text_preformat_bg;
+            let height = px(face.size * CONTENT_HEIGHT + 2.0);
+            canvas(
+                |_, _, _| {},
+                move |_, _, window, _| {
+                    for range in &code {
+                        for line in line_parts(&layout, range.clone()) {
+                            let top = line.origin.y + (layout.line_height() - height) / 2.0;
+                            let part = Bounds::new(
+                                point(line.origin.x, top),
+                                size(line.size.width, height),
+                            );
+                            window.paint_quad(fill(part, rgba(color)).corner_radii(px(4.0)));
+                        }
+                    }
+                },
+            )
+            .absolute()
+            .size_full()
+        });
+        let element = if links.is_empty() {
+            text.into_any_element()
+        } else {
+            let hrefs: Vec<_> = links_of(inlines);
+            let ranges = links.clone();
+            let clicked = self.cx.listener(move |preview, link: &usize, window, cx| {
+                if let Some(link) = hrefs.get(*link) {
+                    preview.open_link(link, window, cx);
+                }
+            });
+            let moved = self
+                .cx
+                .listener(move |preview, index: &Option<usize>, _, cx| {
+                    let link = index
+                        .and_then(|index| ranges.iter().position(|range| range.contains(&index)));
+                    preview.hover_link(link.map(|link| (id, link)), cx);
+                });
+            InteractiveText::new(element_id("text", id), text)
+                .on_click(links, move |link, window, cx| clicked(&link, window, cx))
+                .on_hover(move |index, _, window, cx| moved(&index, window, cx))
+                .into_any_element()
+        };
+        let left = self.cx.listener(move |preview, inside: &bool, _, cx| {
+            if !inside && preview.hovered_link.is_some_and(|(text, _)| text == id) {
+                preview.hover_link(None, cx);
+            }
+        });
+        div()
+            .id(element_id("line", id))
+            .debug_selector(move || format!("markdown-text-{name}"))
+            .relative()
+            .w_full()
+            .on_hover(left)
+            .children(background)
+            .child(element)
+            .into_any_element()
+    }
+
+    /// Words, keys and images that wrap one by one.
+    fn words(&mut self, inlines: &[Inline], face: Face, align: Align) -> AnyElement {
+        let id = self.next_text();
+        let mut row = div().w_full().flex().flex_row().flex_wrap().items_end();
+        row = match align {
+            Align::Left => row,
+            Align::Center => row.justify_center(),
+            Align::Right => row.justify_end(),
+        };
+        let mut link_index = 0;
+        let mut before: Option<&std::sync::Arc<markdown::Link>> = None;
+        for inline in inlines {
+            let link = match inline {
+                Inline::Text(_, style) => style.link.as_ref(),
+                Inline::Image(image) => image.link.as_ref(),
+                Inline::Break => None,
+            };
+            match (link, before) {
+                (Some(link), Some(before)) if std::sync::Arc::ptr_eq(link, before) => {}
+                (Some(_), _) => link_index += 1,
+                (None, _) => {}
+            }
+            before = link;
+            let hovered = link.is_some() && self.view.hovered_link == Some((id, link_index));
+            match inline {
+                // Takes what is left of the line, and the next word starts a new one.
+                Inline::Break => {
+                    row = row.child(div().w_full().h(px(0.0)));
+                }
+                Inline::Image(image) => {
+                    let element = self.image(image, face);
+                    row = row.child(self.linked(element, link.cloned(), (id, link_index)));
+                }
+                Inline::Text(text, style) => {
+                    // A key and a piece of code are one box, unless it is a long one.
+                    let whole = style.keyboard || (style.code && text.len() <= 40);
+                    let words: Vec<&str> = if whole {
+                        vec![text]
+                    } else {
+                        text.split_inclusive(' ').collect()
+                    };
+                    for word in words {
+                        let element = self.word(word, style, face, hovered);
+                        row = row.child(self.linked(element, link.cloned(), (id, link_index)));
+                    }
+                }
+            }
+        }
+        row.into_any_element()
+    }
+
+    /// A word in its style: a key has a box around it, and `sub` and `sup` are small and lower or
+    /// higher.
+    fn word(&self, word: &str, style: &Style, face: Face, hovered: bool) -> AnyElement {
+        let colors = &self.colors;
+        let mut run = self.run(word.len(), style, face, hovered);
+        if style.keyboard {
+            run.color = rgba(colors.keybinding_label_fg).into();
+        }
+        let text = StyledText::new(word.to_owned()).with_runs(vec![run]);
+        let small = style.sub || style.sup;
+        let content = px(face.size * CONTENT_HEIGHT);
+        let element = div().flex_none().max_w_full().whitespace_nowrap();
+        if style.keyboard {
+            return element
+                .px(px(3.0))
+                .py(px(1.0))
+                .my((px(face.line_height) - content) / 2.0 - px(2.0))
+                .line_height(content)
+                .rounded(px(3.0))
+                .border_1()
+                .border_color(rgba(colors.keybinding_label_border))
+                .bg(rgba(colors.keybinding_label_bg))
+                .child(text)
+                .into_any_element();
+        }
+        if style.code {
+            return element
+                .px(px(3.0))
+                .py(px(1.0))
+                .my((px(face.line_height) - content) / 2.0 - px(1.0))
+                .line_height(content)
+                .rounded(px(4.0))
+                .bg(rgba(colors.text_preformat_bg))
+                .child(text)
+                .into_any_element();
+        }
+        element
+            .when(small, |element| {
+                // `vertical-align: sub` and `super`, by the size of the text around it.
+                let shift = if style.sup { -1.0 / 3.0 } else { 0.2 };
+                element
+                    .text_size(px(face.size * SMALLER))
+                    .relative()
+                    .top(px(face.size * shift))
+            })
+            .child(text)
+            .into_any_element()
+    }
+
+    /// A word or an image in a link.
+    fn linked(
+        &mut self,
+        element: AnyElement,
+        link: Option<std::sync::Arc<markdown::Link>>,
+        at: (super::TextId, usize),
+    ) -> AnyElement {
+        let Some(link) = link else {
+            return element;
+        };
+        let id = self.next_text();
+        div()
+            .id(element_id("link", id))
+            .debug_selector({
+                let href = link.href.clone();
+                move || format!("markdown-link-{href}")
+            })
+            .flex_none()
+            .max_w_full()
+            .cursor_pointer()
+            .on_hover(self.cx.listener(move |preview, inside: &bool, _, cx| {
+                if *inside {
+                    preview.hover_link(Some(at), cx);
+                } else if preview.hovered_link == Some(at) {
+                    preview.hover_link(None, cx);
+                }
+            }))
+            .on_click(self.cx.listener(move |preview, _, window, cx| {
+                preview.open_link(&link, window, cx);
+            }))
+            .child(element)
+            .into_any_element()
+    }
+
+    /// The narrowest and the widest this text can be: its longest word, and its longest line.
+    pub(super) fn text_widths(&self, inlines: &[Inline], face: Face) -> (f32, f32) {
+        let measure = |text: &str, style: &Style| {
+            let run = self.run(text.len(), style, face, false);
+            let font_size = px(if style.sub || style.sup {
+                face.size * SMALLER
+            } else {
+                face.size
+            });
+            let line = self.window.text_system().shape_line(
+                text.to_owned().into(),
+                font_size,
+                &[run],
+                None,
+            );
+            let extra = if style.keyboard || style.code {
+                8.0
+            } else {
+                0.0
+            };
+            line.width().as_f32() + extra
+        };
+        let (mut min, mut max, mut line) = (0.0_f32, 0.0_f32, 0.0_f32);
+        // A word goes on over the end of a run without a space.
+        let mut word = 0.0_f32;
+        for inline in inlines {
+            match inline {
+                Inline::Break => {
+                    line = 0.0;
+                    word = 0.0;
+                }
+                Inline::Image(image) => {
+                    let width = self.image_width(image);
+                    line += width;
+                    min = min.max(width.min(100.0));
+                    word = 0.0;
+                }
+                Inline::Text(text, style) => {
+                    line += measure(text, style);
+                    for part in text.split_inclusive(' ') {
+                        word += measure(part.trim_end(), style);
+                        min = min.max(word);
+                        if part.ends_with(' ') {
+                            word = 0.0;
+                        }
+                    }
+                }
+            }
+            max = max.max(line);
+        }
+        // Up to the next pixel, or the last word wraps.
+        (min.ceil() + 1.0, max.ceil() + 1.0)
+    }
+}
+
+pub(super) fn element_id(name: &'static str, id: super::TextId) -> ElementId {
+    ElementId::NamedInteger(name.into(), ((id.0 as u64) << 24) | id.1 as u64)
+}
+
+/// The links of a text, each once, in the order `Painter::shape` finds them.
+fn links_of(inlines: &[Inline]) -> Vec<std::sync::Arc<markdown::Link>> {
+    let mut links = Vec::new();
+    let mut before: Option<&std::sync::Arc<markdown::Link>> = None;
+    for inline in inlines {
+        let link = match inline {
+            Inline::Text(_, style) => style.link.as_ref(),
+            _ => None,
+        };
+        let same = link
+            .zip(before)
+            .is_some_and(|(link, before)| std::sync::Arc::ptr_eq(link, before));
+        if let Some(link) = link.filter(|_| !same) {
+            links.push(link.clone());
+        }
+        before = link;
+    }
+    links
+}
+
+/// Where a part of a text is drawn: a box for each line it is on.
+fn line_parts(layout: &gpui::TextLayout, range: Range<usize>) -> Vec<Bounds<gpui::Pixels>> {
+    let text = layout.text();
+    let Some(part) = text.get(range.clone()) else {
+        return Vec::new();
+    };
+    let mut boxes: Vec<Bounds<gpui::Pixels>> = Vec::new();
+    for (at, c) in part.char_indices() {
+        let start = range.start + at;
+        let (Some(from), Some(to)) = (
+            layout.position_for_index(start),
+            layout.position_for_index(start + c.len_utf8()),
+        ) else {
+            continue;
+        };
+        let width = if to.y == from.y {
+            to.x - from.x
+        } else {
+            px(0.0)
+        };
+        match boxes.last_mut() {
+            Some(last) if last.origin.y == from.y => {
+                last.size.width = from.x + width - last.origin.x
+            }
+            _ => boxes.push(Bounds::new(from, size(width, layout.line_height()))),
+        }
+    }
+    boxes
+}
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib markdown_preview`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): draw the blocks of a Markdown preview
```

### Task 5: Images show in the preview, from the folder and over https

Commits on `wip/p26-plan`: `2bcaf5a` (tests) and `f2f3e96` (feat(ui): images in the Markdown preview, from the folder and over https).

`pictures.rs` finds which file or page an image is, as `#toResourceUri` and the web view's roots do, and decodes it in the background. `web.rs` is the app's first network access: GPUI's `HttpClient` over `ureq` with Windows' own TLS, `https:` only, also after a redirect, at most 32 MiB and 60 s, with the user agent `xscode` and nothing else about the user.

**Files:**
- Create: `crates/ui/src/markdown_preview/images.rs`, `crates/ui/src/pictures.rs`, `crates/ui/src/web.rs`
- Modify: `Cargo.lock`, `crates/ui/Cargo.toml`, `crates/ui/src/icons.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/blocks.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/markdown_preview/text.rs`
- Test: `crates/ui/src/pictures.rs`, `crates/ui/src/web.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/markdown_preview/tests.rs`

**Interfaces:**
- Consumes: Task 4's `MarkdownPreview`, `Painter` and `Face`; Task 2's `Image` and `Length`.
- Produces: in `pictures.rs`: `enum Source`, `struct Picture { image, width, height }`, `resolve(src, document, root) -> Option<Source>`, `load(source, cx) -> Task<Result<Picture, String>>`; in `web.rs`: `WebClient::new() -> Arc<Self>`; in `markdown_preview/images.rs`: `Images`, `Load`, `shown_size()`, `MarkdownPreview::set_document()`, `load_images()`, `forget_images()`; icon `IMAGE_OFF`; test helper `pictures::tests::dot()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index c4a0eb2..8dbc8ee 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -498,6 +498,12 @@ version = "0.23.1"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "ac07cdecf99051d9a5238b80f35af32cdeba5b336e55d957b318b50137e18da5"
 
+[[package]]
+name = "base64ct"
+version = "1.8.3"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "2af50177e190e07a26ab74f8b1efbfe2ef87da2116221318cb1c2e82baf7de06"
+
 [[package]]
 name = "bench"
 version = "0.0.0"
@@ -976,7 +982,7 @@ dependencies = [
  "bitflags",
  "core-foundation",
  "core-graphics-types",
- "foreign-types",
+ "foreign-types 0.5.0",
  "libc",
 ]
 
@@ -999,7 +1005,7 @@ checksum = "a593227b66cbd4007b2a050dfdd9e1d1318311409c8d600dc82ba1b15ca9c130"
 dependencies = [
  "core-foundation",
  "core-graphics",
- "foreign-types",
+ "foreign-types 0.5.0",
  "libc",
 ]
 
@@ -1175,6 +1181,16 @@ version = "0.3.2"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "be1e0bca6c3637f992fc1cc7cbc52a78c1ef6db076dbf1059c4323d6a2048376"
 
+[[package]]
+name = "der"
+version = "0.8.3"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "6a996a108feb8b427a6e12fcf6af4aa83409b79d72c15337d7741368131ee004"
+dependencies = [
+ "pem-rfc7468",
+ "zeroize",
+]
+
 [[package]]
 name = "deranged"
 version = "0.5.9"
@@ -1615,6 +1631,15 @@ dependencies = [
  "tinyvec",
 ]
 
+[[package]]
+name = "foreign-types"
+version = "0.3.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "f6f339eb8adc052cd2ca78910fda869aefa38d22d5cb648e6485e4d3fc06f3b1"
+dependencies = [
+ "foreign-types-shared 0.1.1",
+]
+
 [[package]]
 name = "foreign-types"
 version = "0.5.0"
@@ -1622,7 +1647,7 @@ source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "d737d9aa519fb7b749cbc3b962edcf310a8dd1f4b67c91c4f83975dbdd17d965"
 dependencies = [
  "foreign-types-macros",
- "foreign-types-shared",
+ "foreign-types-shared 0.3.1",
 ]
 
 [[package]]
@@ -1636,6 +1661,12 @@ dependencies = [
  "syn 3.0.10",
 ]
 
+[[package]]
+name = "foreign-types-shared"
+version = "0.1.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "00b0228411908ca8685dba7fc2cdd70ec9990a6e753e89b6ac91a84c40fbaf4b"
+
 [[package]]
 name = "foreign-types-shared"
 version = "0.3.1"
@@ -2146,7 +2177,7 @@ dependencies = [
  "core-graphics",
  "ctor",
  "dispatch2",
- "foreign-types",
+ "foreign-types 0.5.0",
  "futures",
  "gpui",
  "gpui_platform_apple",
@@ -2537,6 +2568,12 @@ dependencies = [
  "http",
 ]
 
+[[package]]
+name = "httparse"
+version = "1.10.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "6dbf3de79e51f3d586ab4cb9d5c3e2c14aa28ed23d180cf89b4df0454a69cc87"
+
 [[package]]
 name = "hybrid-array"
 version = "0.4.16"
@@ -3419,6 +3456,23 @@ dependencies = [
  "rustc-hash 1.1.0",
 ]
 
+[[package]]
+name = "native-tls"
+version = "0.2.18"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "465500e14ea162429d264d44189adc38b199b62b1c21eea9f69e4b73cb03bbf2"
+dependencies = [
+ "libc",
+ "log",
+ "openssl",
+ "openssl-probe",
+ "openssl-sys",
+ "schannel",
+ "security-framework",
+ "security-framework-sys",
+ "tempfile",
+]
+
 [[package]]
 name = "ndk-sys"
 version = "0.6.0+11769913"
@@ -3998,6 +4052,49 @@ version = "11.1.5"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "d6790f58c7ff633d8771f42965289203411a5e5c68388703c06e14f24770b41e"
 
+[[package]]
+name = "openssl"
+version = "0.10.83"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "5afbb421262f92493420c49d81f59a59357241666f42859ed77403785685df51"
+dependencies = [
+ "bitflags",
+ "cfg-if",
+ "foreign-types 0.3.2",
+ "libc",
+ "openssl-macros",
+ "openssl-sys",
+]
+
+[[package]]
+name = "openssl-macros"
+version = "0.1.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "69b95b14a57dba1226deefbd9a1199f14bd1e8fbe47f87166ce2af627c8f7842"
+dependencies = [
+ "proc-macro2",
+ "quote",
+ "syn 3.0.10",
+]
+
+[[package]]
+name = "openssl-probe"
+version = "0.2.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "7e036b411754132fd6b74e94b74e9a13c5cf606fa93d1885c35860d3060820b1"
+
+[[package]]
+name = "openssl-sys"
+version = "0.9.119"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "22848cd05d6e4ca75458b03a9723dfec6c9d8827032e53a0d1dc32f2a6e06608"
+dependencies = [
+ "cc",
+ "libc",
+ "pkg-config",
+ "vcpkg",
+]
+
 [[package]]
 name = "option-ext"
 version = "0.2.0"
@@ -4131,6 +4228,15 @@ dependencies = [
  "pkg-config",
 ]
 
+[[package]]
+name = "pem-rfc7468"
+version = "1.0.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "a6305423e0e7738146434843d1694d621cce767262b2a86910beab705e4493d9"
+dependencies = [
+ "base64ct",
+]
+
 [[package]]
 name = "percent-encoding"
 version = "2.3.2"
@@ -4940,6 +5046,15 @@ dependencies = [
  "windows-sys 0.61.2",
 ]
 
+[[package]]
+name = "rustls-pki-types"
+version = "1.16.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "102f35f7de7b06d8c61f1cff6592f5253e0dea431c74867aad5dfd70f44663fb"
+dependencies = [
+ "zeroize",
+]
+
 [[package]]
 name = "rustversion"
 version = "1.0.23"
@@ -4973,6 +5088,12 @@ dependencies = [
  "winapi-util",
 ]
 
+[[package]]
+name = "schannel"
+version = "0.1.31"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "9d6a5ee0111f29595ffb95fc780133e0761a4482075b081b45b35a75aa526078"
+
 [[package]]
 name = "schemars"
 version = "1.2.3"
@@ -5031,6 +5152,29 @@ dependencies = [
  "tempfile",
 ]
 
+[[package]]
+name = "security-framework"
+version = "3.7.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "b7f4bc775c73d9a02cde8bf7b2ec4c9d12743edf609006c7facc23998404cd1d"
+dependencies = [
+ "bitflags",
+ "core-foundation",
+ "core-foundation-sys",
+ "libc",
+ "security-framework-sys",
+]
+
+[[package]]
+name = "security-framework-sys"
+version = "2.17.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "6ce2691df843ecc5d231c0b14ece2acc3efb62c0a398c7e1d875f3983ce020e3"
+dependencies = [
+ "core-foundation-sys",
+ "libc",
+]
+
 [[package]]
 name = "self_cell"
 version = "1.3.0"
@@ -6010,7 +6154,9 @@ dependencies = [
 name = "ui"
 version = "0.0.0"
 dependencies = [
+ "anyhow",
  "backend",
+ "base64",
  "buffer",
  "editor",
  "encoding",
@@ -6021,6 +6167,7 @@ dependencies = [
  "gpui_platform",
  "ignore",
  "markdown",
+ "percent-encoding",
  "raw-window-handle",
  "search",
  "settings",
@@ -6028,6 +6175,7 @@ dependencies = [
  "syntax",
  "tempfile",
  "theme",
+ "ureq",
  "windows-sys 0.101.0",
 ]
 
@@ -6091,6 +6239,35 @@ version = "0.2.3"
 source = "registry+https://github.com/rust-lang/crates.io-index"
 checksum = "ca718471876992059f251e33aafc334346ada08042b7661dd1fe313a9bced557"
 
+[[package]]
+name = "ureq"
+version = "3.6.0"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "d14ef2a0a9a4a8ae4425f87bf7e33a29dcbb7ccfa382d5becaae62dca7e588a4"
+dependencies = [
+ "base64",
+ "der",
+ "flate2",
+ "log",
+ "native-tls",
+ "percent-encoding",
+ "rustls-pki-types",
+ "ureq-proto",
+ "utf8-zero",
+]
+
+[[package]]
+name = "ureq-proto"
+version = "0.7.2"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "cab9375d563e483ef4fa1268fbd7c0fefc0e39598920872e1e7eff4f05210b57"
+dependencies = [
+ "base64",
+ "http",
+ "httparse",
+ "log",
+]
+
 [[package]]
 name = "url"
 version = "2.5.9"
@@ -6137,6 +6314,12 @@ dependencies = [
  "xmlwriter",
 ]
 
+[[package]]
+name = "utf8-zero"
+version = "0.8.1"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "b8c0a043c9540bae7c578c88f91dda8bd82e59ae27c21baca69c8b191aaf5a6e"
+
 [[package]]
 name = "utf8_iter"
 version = "1.1.0"
@@ -6182,6 +6365,12 @@ dependencies = [
  "wasm-bindgen",
 ]
 
+[[package]]
+name = "vcpkg"
+version = "0.2.15"
+source = "registry+https://github.com/rust-lang/crates.io-index"
+checksum = "accd4ea62f7bb7a82fe23066fb0957d48ef677f6eeb8215f372f52e48bb32426"
+
 [[package]]
 name = "version_check"
 version = "0.9.5"
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index c702ca5..35c3ee4 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -29,9 +29,18 @@ windows-sys = { version = "0.101.0", features = [
     "Win32_System_Registry",
     "Win32_UI_WindowsAndMessaging",
 ] }
+# gpui_http_client's errors are of this type.
+anyhow = "1.0.100"
+base64 = "0.23.1"
 globset = "0.4.22"
 ignore = "0.4.35"
 futures = "0.3.34"
+percent-encoding = "2.3.2"
+# The TLS and the certificates of the system: nothing to keep up to date, and little code.
+ureq = { version = "3.6.0", default-features = false, features = [
+    "gzip",
+    "native-tls-no-default",
+] }
 
 [dev-dependencies]
 gpui = { workspace = true, features = ["test-support"] }
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index badd852..49a926c 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -33,6 +33,7 @@ mod notifications;
 mod open_recent;
 mod panel;
 mod parts;
+mod pictures;
 mod quick_access;
 mod quick_pick;
 mod quick_text_search;
@@ -48,6 +49,7 @@ mod text_field;
 mod title_bar;
 mod user_files;
 mod view_quick_access;
+mod web;
 mod window_icon;
 mod window_state;
 mod workbench_layout;
diff --git a/crates/ui/src/markdown_preview/tests.rs b/crates/ui/src/markdown_preview/tests.rs
index 4dd2216..f817862 100644
--- a/crates/ui/src/markdown_preview/tests.rs
+++ b/crates/ui/src/markdown_preview/tests.rs
@@ -224,3 +224,90 @@ fn front_matter_shows_as_a_table_or_an_error(cx: &mut TestAppContext) {
 fn tabs_are_four_columns_wide() {
     assert_eq!(blocks::expand_tabs("\ta\tb\n\tc"), "    a   b\n    c");
 }
+
+#[test]
+fn an_image_has_its_own_size_unless_the_html_says_otherwise() {
+    let size = |attributes: &str| {
+        let blocks = markdown::parse(
+            &format!("<img src=\"a.png\" {attributes}>"),
+            &Default::default(),
+        );
+        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[0].kind else {
+            panic!("{blocks:?}");
+        };
+        let markdown::Inline::Image(image) = &inlines[0] else {
+            panic!("{inlines:?}");
+        };
+        images::shown_size(image, (400.0, 200.0), 300.0)
+    };
+    // `max-width: 100%`
+    assert_eq!(size(""), (300.0, 150.0));
+    assert_eq!(size("width=\"100\""), (100.0, 50.0));
+    assert_eq!(size("height=\"50\""), (100.0, 50.0));
+    assert_eq!(size("width=\"50%\""), (150.0, 75.0));
+    assert_eq!(size("width=\"10\" height=\"20\""), (10.0, 20.0));
+}
+
+#[gpui::test]
+fn images_come_from_the_folder_and_the_web(cx: &mut TestAppContext) {
+    let folder = tempfile::tempdir().unwrap();
+    std::fs::write(folder.path().join("dot.png"), crate::pictures::tests::dot()).unwrap();
+    cx.update(|cx| {
+        cx.set_http_client(gpui::http_client::FakeHttpClient::create(
+            |request| async move {
+                let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"90\" height=\"20\"/>";
+                let status = if request.uri().path() == "/badge" {
+                    200
+                } else {
+                    404
+                };
+                Ok(gpui::http_client::Response::builder()
+                    .status(status)
+                    .body(svg.to_owned().into())?)
+            },
+        ));
+    });
+    let text = "<img src=\"dot.png\" width=\"50\">\n\n![b](https://example.com/badge) \
+                ![gone](https://example.com/gone) ![no](http://example.com/badge)\n\nend\n";
+    let (preview, cx) = show(text, cx);
+    // The document is not saved: the file is not known yet.
+    assert!(cx.debug_bounds("markdown-broken-dot.png").is_some());
+    preview.update(cx, |preview, cx| {
+        preview.set_document(Some(folder.path().join("a.md")), None, cx);
+    });
+    cx.executor().allow_parking();
+    cx.run_until_parked();
+    let dot = bounds(cx, "markdown-image-dot.png");
+    assert_eq!(dot.size, size(px(50.0), px(50.0)));
+    let badge = bounds(cx, "markdown-image-https://example.com/badge");
+    assert_eq!(badge.size, size(px(90.0), px(20.0)));
+    assert!(
+        cx.debug_bounds("markdown-broken-https://example.com/gone")
+            .is_some()
+    );
+    assert!(
+        cx.debug_bounds("markdown-broken-http://example.com/badge")
+            .is_some()
+    );
+    // The text below moved down.
+    assert!(top(cx, "markdown-text-end") > badge.bottom().as_f32());
+}
+
+#[gpui::test]
+fn an_image_in_a_link_opens_the_link(cx: &mut TestAppContext) {
+    let (preview, cx) = show("[![b](a.png)](other.md)\n", cx);
+    let events = Rc::new(RefCell::new(Vec::new()));
+    let seen = events.clone();
+    cx.update(|_, cx| {
+        cx.subscribe(&preview, move |_, event: &PreviewEvent, _| {
+            seen.borrow_mut().push(event.clone());
+        })
+        .detach();
+    });
+    let link = bounds(cx, "markdown-link-other.md").center();
+    cx.simulate_click(link, Modifiers::none());
+    assert_eq!(
+        *events.borrow(),
+        [PreviewEvent::OpenLink("other.md".into())]
+    );
+}
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
new file mode 100644
index 0000000..69b6a8d
--- /dev/null
+++ b/crates/ui/src/pictures.rs
@@ -0,0 +1,71 @@
+#[cfg(test)]
+pub(crate) mod tests {
+    use super::*;
+
+    /// A picture of 1 by 1 pixel.
+    pub(crate) const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk\
+                                  +M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
+
+    pub(crate) fn dot() -> Vec<u8> {
+        base64::engine::general_purpose::STANDARD
+            .decode(DOT)
+            .unwrap()
+    }
+
+    fn at(src: &str) -> Option<Source> {
+        let document = Path::new(r"C:\work\docs\readme.md");
+        resolve(src, Some(document), Some(Path::new(r"C:\work")))
+    }
+
+    fn file(path: &str) -> Option<Source> {
+        Some(Source::File(path.into()))
+    }
+
+    #[test]
+    fn a_path_is_from_the_document_or_from_the_folder() {
+        assert_eq!(at("a.png"), file(r"C:\work\docs\a.png"));
+        assert_eq!(
+            at("./b/a%20b.png?raw=true#x"),
+            file(r"C:\work\docs\b\a b.png")
+        );
+        assert_eq!(at("../a.png"), file(r"C:\work\a.png"));
+        assert_eq!(at("/img/a.png"), file(r"C:\work\img\a.png"));
+        assert_eq!(at("file:///C:/work/a.png"), file(r"C:\work\a.png"));
+    }
+
+    #[test]
+    fn only_the_open_folder_and_safe_addresses_are_allowed() {
+        assert_eq!(at("../../a.png"), None);
+        assert_eq!(at("file:///C:/other/a.png"), None);
+        assert_eq!(at("http://example.com/a.png"), None);
+        assert_eq!(at("vscode:a"), None);
+        let web = "https://example.com/a.png?b#c";
+        assert_eq!(at(web), Some(Source::Web(web.into())));
+    }
+
+    /// `resources.test.ts`: "Uses the document directory outside a workspace".
+    #[test]
+    fn uses_the_document_directory_outside_a_workspace() {
+        let document = Path::new(r"C:\outside\docs\readme.md");
+        let at = |src: &str| resolve(src, Some(document), Some(Path::new(r"C:\work")));
+        assert_eq!(at("a.png"), file(r"C:\outside\docs\a.png"));
+        assert_eq!(at("/a.png"), file(r"C:\outside\docs\a.png"));
+        assert_eq!(at("../a.png"), None);
+        assert_eq!(at("file:///C:/work/a.png"), None);
+        // A document that is not saved has no folder.
+        assert_eq!(resolve("a.png", None, None), None);
+    }
+
+    #[test]
+    fn data_is_base64_or_text() {
+        assert_eq!(
+            data_bytes(&format!("data:image/png;base64,{DOT}")),
+            Some(dot())
+        );
+        let svg = data_bytes("data:image/svg+xml,%3Csvg%3E").unwrap();
+        assert_eq!(svg, b"<svg>");
+        assert_eq!(format_of(&svg), Some(ImageFormat::Svg));
+        assert_eq!(format_of(&dot()), Some(ImageFormat::Png));
+        assert_eq!(format_of(b"text"), None);
+    }
+}
diff --git a/crates/ui/src/web.rs b/crates/ui/src/web.rs
new file mode 100644
index 0000000..a55e727
--- /dev/null
+++ b/crates/ui/src/web.rs
@@ -0,0 +1,13 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn only_https_is_allowed() {
+        let request = Request::get("http://127.0.0.1:9/a.png")
+            .body(AsyncBody::empty())
+            .unwrap();
+        let error = get(&WebClient::new().agent, &request).unwrap_err();
+        assert!(matches!(error, ureq::Error::RequireHttpsOnly(_)), "{error}");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib -- markdown_preview pictures web`.
Expect: does not compile: "cannot find function `resolve` in this scope", and the same for `format_of`, `data_bytes`, `get`, `WebClient`, `Source` and `set_document`.

Commit the tests alone:

```text
test(ui): images in the Markdown preview, from the folder and over https
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 84b9bec..27b7bca 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -15,6 +15,9 @@ pub const FOLDER_PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBo
 /// Lucide's `refresh-cw`, for VS Code's `refresh`.
 pub const REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"##;
 
+/// Lucide's `image-off`, for an image that cannot be shown.
+pub const IMAGE_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="2" x2="22" y1="2" y2="22"/><path d="M10.41 10.41a2 2 0 1 1-2.83-2.83"/><line x1="13.5" x2="6" y1="13.5" y2="21"/><line x1="18" x2="21" y1="12" y2="15"/><path d="M3.59 3.59A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59"/><path d="M21 15V5a2 2 0 0 0-2-2H9"/></svg>"##;
+
 /// Lucide's `chevrons-down-up`, for VS Code's `collapse-all`.
 pub const COLLAPSE_ALL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 20 5-5 5 5"/><path d="m7 4 5 5 5-5"/></svg>"##;
 
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 49a926c..d935159 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -27,12 +27,19 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
-#[cfg_attr(not(test), expect(dead_code, reason = "a later task opens it"))]
+#[cfg_attr(
+    not(test),
+    expect(dead_code, reason = "a later task opens the previews")
+)]
 mod markdown_preview;
 mod notifications;
 mod open_recent;
 mod panel;
 mod parts;
+#[cfg_attr(
+    not(test),
+    expect(dead_code, reason = "a later task opens the previews")
+)]
 mod pictures;
 mod quick_access;
 mod quick_pick;
@@ -99,6 +106,7 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
     let user_data_dir = user_data_dir.or_else(state::default_user_data_dir);
     let store = user_data_dir.as_deref().and_then(open_store).map(Rc::new);
     application().run(move |cx: &mut App| {
+        cx.set_http_client(web::WebClient::new());
         active_theme::install(cx);
         keymap::install(cx);
         let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index 34ae868..d8bbb6c 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -6,6 +6,7 @@
 //! list each.
 
 mod blocks;
+mod images;
 mod text;
 
 #[cfg(test)]
@@ -85,6 +86,7 @@ pub struct MarkdownPreview {
     fonts: Option<Rc<Fonts>>,
     /// The columns of the tables, by the table's address.
     columns: RefCell<HashMap<usize, Rc<Vec<Column>>>>,
+    images: images::Images,
     /// The link under the mouse: its text, and which of the text's links.
     hovered_link: Option<(TextId, usize)>,
     /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
@@ -97,6 +99,7 @@ impl MarkdownPreview {
         editor: &EditorOptions,
         cx: &mut Context<Self>,
     ) -> Self {
+        cx.on_release(Self::forget_images).detach();
         Self {
             focus: cx.focus_handle(),
             options,
@@ -110,6 +113,7 @@ impl MarkdownPreview {
             page: Rc::default(),
             fonts: None,
             columns: RefCell::default(),
+            images: images::Images::default(),
             hovered_link: None,
             drag: None,
         }
@@ -148,6 +152,7 @@ impl MarkdownPreview {
         });
         self.columns.borrow_mut().clear();
         self.hovered_link = None;
+        self.load_images(cx);
         cx.notify();
     }
 
@@ -375,6 +380,7 @@ impl Focusable for MarkdownPreview {
 impl Render for MarkdownPreview {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         self.fonts(window);
+        self.check_theme(cx);
         let colors = active_theme::colors(cx);
         let page = self.page.clone();
         div()
diff --git a/crates/ui/src/markdown_preview/blocks.rs b/crates/ui/src/markdown_preview/blocks.rs
index e64e0d4..60a2636 100644
--- a/crates/ui/src/markdown_preview/blocks.rs
+++ b/crates/ui/src/markdown_preview/blocks.rs
@@ -267,11 +267,13 @@ impl Painter<'_, '_> {
                             .border_b_1()
                             .border_color(rgba(color))
                     })
-                    .child(self.text(inlines, face, block.align))
+                    .child(self.text(inlines, face, block.align, place.width))
             }
             BlockKind::Paragraph(inlines) | BlockKind::Text(inlines) => {
                 let face = self.face(place);
-                div().w_full().child(self.text(inlines, face, block.align))
+                div()
+                    .w_full()
+                    .child(self.text(inlines, face, block.align, place.width))
             }
             BlockKind::Rule => div()
                 .w_full()
@@ -641,18 +643,6 @@ impl Painter<'_, '_> {
                     .child(text),
             )
     }
-
-    /// An image: its text, until images are here.
-    pub(super) fn image(&mut self, image: &markdown::Image, _face: Face) -> AnyElement {
-        div()
-            .font(self.fonts.body.clone())
-            .child(image.alt.clone())
-            .into_any_element()
-    }
-
-    pub(super) fn image_width(&self, _image: &markdown::Image) -> f32 {
-        0.0
-    }
 }
 
 /// The space in a cell, at its sides and above and below its text.
diff --git a/crates/ui/src/markdown_preview/images.rs b/crates/ui/src/markdown_preview/images.rs
new file mode 100644
index 0000000..b1206e3
--- /dev/null
+++ b/crates/ui/src/markdown_preview/images.rs
@@ -0,0 +1,281 @@
+//! The images of the preview: they are loaded when the document is, take no space until they are
+//! there, and get the size that `width`, `height` and `max-width: 100%` give them.
+
+use std::collections::{HashMap, HashSet};
+use std::path::PathBuf;
+
+use gpui::{
+    AnyElement, Context, ObjectFit, SharedString, Task, div, img, prelude::*, px, rgba, svg,
+};
+use markdown::{Block, BlockKind, Image, Inline, Length};
+use theme::ThemeKind;
+
+use super::blocks::Painter;
+use super::text::Face;
+use super::{MarkdownPreview, Piece};
+use crate::active_theme;
+use crate::icons;
+use crate::pictures::{self, Picture, Source};
+
+/// The side of the picture for an image that cannot be shown.
+const BROKEN_ICON: f32 = 16.0;
+
+/// An image of the document.
+pub(super) enum Load {
+    Loading(#[expect(dead_code, reason = "dropping it stops the loading")] Task<()>),
+    Ready(Picture),
+    Failed,
+}
+
+/// The images, and where the document is that they are in.
+#[derive(Default)]
+pub(super) struct Images {
+    document: Option<PathBuf>,
+    root: Option<PathBuf>,
+    /// The theme is dark: which image of a `<picture>` shows.
+    dark: bool,
+    loads: HashMap<Source, Load>,
+}
+
+impl Images {
+    /// The address of the image that shows in this theme.
+    fn source(&self, image: &Image) -> Option<Source> {
+        let other = if self.dark { &image.dark } else { &image.light };
+        let src = other.as_ref().unwrap_or(&image.src);
+        pictures::resolve(src, self.document.as_deref(), self.root.as_deref())
+    }
+
+    fn load(&self, image: &Image) -> &Load {
+        self.source(image)
+            .and_then(|source| self.loads.get(&source))
+            .unwrap_or(&Load::Failed)
+    }
+}
+
+/// The images in these blocks.
+fn each_image<'a>(blocks: &'a [Block], act: &mut dyn FnMut(&'a Image)) {
+    for block in blocks {
+        match &block.kind {
+            BlockKind::Heading(_, inlines)
+            | BlockKind::Paragraph(inlines)
+            | BlockKind::Text(inlines) => {
+                for inline in inlines {
+                    if let Inline::Image(image) = inline {
+                        act(image);
+                    }
+                }
+            }
+            BlockKind::Quote(blocks) => each_image(blocks, act),
+            BlockKind::List(list) => {
+                for item in &list.items {
+                    each_image(&item.blocks, act);
+                }
+            }
+            BlockKind::Table(table) => {
+                for cell in table.rows.iter().flat_map(|row| &row.cells) {
+                    each_image(&cell.blocks, act);
+                }
+            }
+            BlockKind::Details(details) => {
+                each_image(&details.summary, act);
+                each_image(&details.blocks, act);
+            }
+            BlockKind::Code { .. } | BlockKind::Rule | BlockKind::Error { .. } => {}
+        }
+    }
+}
+
+/// The width and height an image shows at: its own size, unless `width` or `height` say
+/// otherwise, and never wider than `max`.
+pub(super) fn shown_size(image: &Image, own: (f32, f32), max: f32) -> (f32, f32) {
+    let ratio = if own.0 > 0.0 { own.1 / own.0 } else { 0.0 };
+    let width = image.width.map(|width| match width {
+        Length::Pixels(width) => width,
+        Length::Part(part) => max * part,
+    });
+    // A part of a height that is not known is no height.
+    let height = match image.height {
+        Some(Length::Pixels(height)) => Some(height),
+        _ => None,
+    };
+    let width = width
+        .or_else(|| height.filter(|_| ratio > 0.0).map(|height| height / ratio))
+        .unwrap_or(own.0)
+        .min(max);
+    (width, height.unwrap_or(width * ratio))
+}
+
+impl MarkdownPreview {
+    /// Where the document is: its images are beside it, or in the open folder.
+    pub fn set_document(
+        &mut self,
+        document: Option<PathBuf>,
+        root: Option<PathBuf>,
+        cx: &mut Context<Self>,
+    ) {
+        if (&self.images.document, &self.images.root) != (&document, &root) {
+            self.images.document = document;
+            self.images.root = root;
+            self.load_images(cx);
+        }
+    }
+
+    /// The theme can have changed, and with it the images of a `<picture>`.
+    pub(super) fn check_theme(&mut self, cx: &mut Context<Self>) {
+        let kind = active_theme::active(cx).kind;
+        let dark = matches!(kind, ThemeKind::Dark | ThemeKind::HighContrastDark);
+        if self.images.dark != dark {
+            self.images.dark = dark;
+            self.load_images(cx);
+        }
+    }
+
+    /// Loads the images that are new, and forgets those that are gone.
+    pub(super) fn load_images(&mut self, cx: &mut Context<Self>) {
+        let mut wanted = HashSet::new();
+        each_image(&self.blocks, &mut |image| {
+            wanted.extend(self.images.source(image));
+        });
+        let gone: Vec<Source> = self
+            .images
+            .loads
+            .keys()
+            .filter(|source| !wanted.contains(*source))
+            .cloned()
+            .collect();
+        for source in gone {
+            self.forget_image(&source, cx);
+        }
+        for source in wanted {
+            if !self.images.loads.contains_key(&source) {
+                self.load_image(source, cx);
+            }
+        }
+    }
+
+    fn load_image(&mut self, source: Source, cx: &mut Context<Self>) {
+        let picture = pictures::load(source.clone(), cx);
+        let of = source.clone();
+        let task = cx.spawn(async move |preview, cx| {
+            let picture = picture.await;
+            let _ = preview.update(cx, |preview, cx| {
+                let load = match picture {
+                    Ok(picture) => Load::Ready(picture),
+                    Err(_) => Load::Failed,
+                };
+                preview.images.loads.insert(of.clone(), load);
+                preview.measure_image(&of, cx);
+            });
+        });
+        self.images.loads.insert(source, Load::Loading(task));
+    }
+
+    /// Lays the pieces with this image out again.
+    fn measure_image(&mut self, source: &Source, cx: &mut Context<Self>) {
+        self.columns.borrow_mut().clear();
+        for (index, piece) in self.pieces.iter().enumerate() {
+            let blocks = match *piece {
+                Piece::Block(block) => std::slice::from_ref(&self.blocks[block]),
+                Piece::Item(block, item) => match &self.blocks[block].kind {
+                    BlockKind::List(list) => list.items[item].blocks.as_slice(),
+                    _ => continue,
+                },
+                Piece::End => continue,
+            };
+            let mut found = false;
+            each_image(blocks, &mut |image| {
+                found |= self.images.source(image).as_ref() == Some(source);
+            });
+            if found {
+                self.list.remeasure_items(index..index + 1);
+            }
+        }
+        cx.notify();
+    }
+
+    fn forget_image(&mut self, source: &Source, cx: &mut Context<Self>) {
+        if let Some(Load::Ready(picture)) = self.images.loads.remove(source) {
+            // Out of the memory of the graphics card, once this frame is drawn.
+            cx.defer(move |cx| cx.drop_image(picture.image, None));
+        }
+    }
+
+    /// Forgets all images: the preview is closed.
+    pub(super) fn forget_images(&mut self, cx: &mut gpui::App) {
+        for (_, load) in self.images.loads.drain() {
+            if let Load::Ready(picture) = load {
+                cx.defer(move |cx| cx.drop_image(picture.image, None));
+            }
+        }
+    }
+}
+
+impl Painter<'_, '_> {
+    /// An image, in a line of text that has this much space.
+    pub(super) fn image(&mut self, image: &Image, face: Face, max: f32) -> AnyElement {
+        let name: SharedString = image.src.clone().into();
+        let element = match self.view.images.load(image) {
+            Load::Ready(picture) => {
+                let (width, height) = shown_size(image, (picture.width, picture.height), max);
+                let id = self.next_text();
+                img(picture.image.clone())
+                    // The frames of a moving image are counted by it.
+                    .id(super::text::element_id("image", id))
+                    .object_fit(ObjectFit::Fill)
+                    .w(px(width))
+                    .h(px(height))
+                    .into_any_element()
+            }
+            // The space that is asked for, and nothing else, until it is there.
+            Load::Loading(_) => {
+                let (width, height) = shown_size(image, (0.0, 0.0), max);
+                div().w(px(width)).h(px(height)).into_any_element()
+            }
+            Load::Failed => div()
+                .debug_selector({
+                    let name = name.clone();
+                    move || format!("markdown-broken-{name}")
+                })
+                .flex()
+                .flex_row()
+                .items_center()
+                .child(
+                    svg()
+                        .flex_none()
+                        .data(icons::IMAGE_OFF.as_bytes())
+                        .size(px(BROKEN_ICON))
+                        .text_color(rgba(self.colors.editor_fg)),
+                )
+                .child(
+                    div()
+                        .min_w_0()
+                        .font(self.fonts.body.clone())
+                        .child(image.alt.clone()),
+                )
+                .into_any_element(),
+        };
+        div()
+            .debug_selector(move || format!("markdown-image-{name}"))
+            .flex_none()
+            .max_w_full()
+            // It stands on the line that the letters stand on.
+            .mb(px(
+                (face.line_height - face.size * 1.33) / 2.0 + face.size * 0.25
+            ))
+            .child(element)
+            .into_any_element()
+    }
+
+    /// How wide an image wants to be. It can always be less.
+    pub(super) fn image_width(&self, image: &Image) -> f32 {
+        let own = match self.view.images.load(image) {
+            Load::Ready(picture) => (picture.width, picture.height),
+            Load::Loading(_) => (0.0, 0.0),
+            Load::Failed => (BROKEN_ICON, BROKEN_ICON),
+        };
+        match image.width {
+            Some(Length::Part(_)) => own.0,
+            _ => shown_size(image, own, f32::MAX).0,
+        }
+    }
+}
diff --git a/crates/ui/src/markdown_preview/text.rs b/crates/ui/src/markdown_preview/text.rs
index 07f5684..b277b2d 100644
--- a/crates/ui/src/markdown_preview/text.rs
+++ b/crates/ui/src/markdown_preview/text.rs
@@ -153,9 +153,15 @@ impl Painter<'_, '_> {
     }
 
     /// The text of a block, over the whole width.
-    pub(super) fn text(&mut self, inlines: &[Inline], face: Face, align: Align) -> AnyElement {
+    pub(super) fn text(
+        &mut self,
+        inlines: &[Inline],
+        face: Face,
+        align: Align,
+        width: f32,
+    ) -> AnyElement {
         let element = if align != Align::Left || has_boxes(inlines) {
-            self.words(inlines, face, align)
+            self.words(inlines, face, align, width)
         } else {
             self.lines(inlines, face)
         };
@@ -244,7 +250,7 @@ impl Painter<'_, '_> {
     }
 
     /// Words, keys and images that wrap one by one.
-    fn words(&mut self, inlines: &[Inline], face: Face, align: Align) -> AnyElement {
+    fn words(&mut self, inlines: &[Inline], face: Face, align: Align, width: f32) -> AnyElement {
         let id = self.next_text();
         let mut row = div().w_full().flex().flex_row().flex_wrap().items_end();
         row = match align {
@@ -273,7 +279,7 @@ impl Painter<'_, '_> {
                     row = row.child(div().w_full().h(px(0.0)));
                 }
                 Inline::Image(image) => {
-                    let element = self.image(image, face);
+                    let element = self.image(image, face, width);
                     row = row.child(self.linked(element, link.cloned(), (id, link_index)));
                 }
                 Inline::Text(text, style) => {
@@ -409,9 +415,7 @@ impl Painter<'_, '_> {
                     word = 0.0;
                 }
                 Inline::Image(image) => {
-                    let width = self.image_width(image);
-                    line += width;
-                    min = min.max(width.min(100.0));
+                    line += self.image_width(image);
                     word = 0.0;
                 }
                 Inline::Text(text, style) => {
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 69b6a8d..0705952 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -1,3 +1,204 @@
+//! Loading the images that the previews show: which file or page an image of a document is, from
+//! `#toResourceUri` in VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/markdownEngine.ts` with the folders of
+//! `src/util/resources.ts` (MIT, Copyright (c) Microsoft Corporation), and reading and decoding
+//! it.
+
+use std::path::{Component, Path, PathBuf};
+use std::sync::Arc;
+
+use base64::Engine;
+use futures::AsyncReadExt;
+use gpui::http_client::AsyncBody;
+use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, Task};
+use percent_encoding::percent_decode_str;
+
+/// The largest file that is read: 128 MiB.
+const MAX_FILE: u64 = 128 * 1024 * 1024;
+
+/// Where an image is.
+#[derive(Debug, Clone, PartialEq, Eq, Hash)]
+pub enum Source {
+    File(PathBuf),
+    /// An `https:` address.
+    Web(String),
+    /// A `data:` address.
+    Data(String),
+}
+
+/// An image, decoded.
+#[derive(Clone)]
+pub struct Picture {
+    pub image: Arc<RenderImage>,
+    /// In pixels of the page.
+    pub width: f32,
+    pub height: f32,
+}
+
+/// Where the image of a document is. `document` is the document's file and `root` the open
+/// folder. `None`: it is not allowed, or nothing we know.
+pub fn resolve(src: &str, document: Option<&Path>, root: Option<&Path>) -> Option<Source> {
+    let scheme = src
+        .split_once(':')
+        .map(|(scheme, _)| scheme.to_ascii_lowercase())
+        .filter(|scheme| {
+            !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
+        });
+    let path = match scheme.as_deref() {
+        // The content security policy of `strict`: `img-src 'self' https: data:`.
+        Some("https") => return Some(Source::Web(src.to_owned())),
+        Some("data") => return Some(Source::Data(src.to_owned())),
+        Some("file") => {
+            let path = decoded(&src["file:".len()..]);
+            // `/C:/a.png` is `C:/a.png`.
+            let path = path.trim_start_matches('/');
+            PathBuf::from(path)
+        }
+        Some(_) => return None,
+        None => {
+            let path = decoded(src);
+            let folder = document?.parent()?;
+            match path.strip_prefix(['/', '\\']) {
+                // From the open folder, if the document is in it.
+                Some(rest) => root
+                    .filter(|root| folder.starts_with(root))
+                    .unwrap_or(folder)
+                    .join(rest.trim_start_matches(['/', '\\'])),
+                None => folder.join(path),
+            }
+        }
+    };
+    let path = normalized(&path);
+    roots(document?, root)
+        .is_some_and(|root| path.starts_with(root))
+        .then_some(Source::File(path))
+}
+
+/// `getMarkdownLocalResourceRoots`: the images of a document come from the open folder, or, for a
+/// document outside of it, from the document's own folder.
+fn roots<'a>(document: &'a Path, root: Option<&'a Path>) -> Option<&'a Path> {
+    root.filter(|root| document.starts_with(root))
+        .or_else(|| document.parent())
+}
+
+/// The path in an address, without its query and fragment.
+fn decoded(address: &str) -> String {
+    let path = address.split(['?', '#']).next().unwrap_or(address);
+    percent_decode_str(path).decode_utf8_lossy().into_owned()
+}
+
+/// The path without `.` and `..`.
+fn normalized(path: &Path) -> PathBuf {
+    let mut out = PathBuf::new();
+    for part in path.components() {
+        match part {
+            Component::CurDir => {}
+            Component::ParentDir => {
+                out.pop();
+            }
+            part => out.push(part),
+        }
+    }
+    out
+}
+
+/// The kind of image these bytes are, as a browser looks at them.
+fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
+    Some(match bytes {
+        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
+        [0xff, 0xd8, 0xff, ..] => ImageFormat::Jpeg,
+        [b'G', b'I', b'F', b'8', ..] => ImageFormat::Gif,
+        [
+            b'R',
+            b'I',
+            b'F',
+            b'F',
+            _,
+            _,
+            _,
+            _,
+            b'W',
+            b'E',
+            b'B',
+            b'P',
+            ..,
+        ] => ImageFormat::Webp,
+        [b'B', b'M', ..] => ImageFormat::Bmp,
+        [0, 0, 1, 0, ..] => ImageFormat::Ico,
+        _ => {
+            let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
+            if !start.contains("<svg") {
+                return None;
+            }
+            ImageFormat::Svg
+        }
+    })
+}
+
+/// The bytes of a `data:` address.
+fn data_bytes(address: &str) -> Option<Vec<u8>> {
+    let (kind, data) = address.get("data:".len()..)?.split_once(',')?;
+    let data: Vec<u8> = percent_decode_str(data).collect();
+    if !kind.to_ascii_lowercase().ends_with(";base64") {
+        return Some(data);
+    }
+    let data: Vec<u8> = data
+        .into_iter()
+        .filter(|byte| !byte.is_ascii_whitespace())
+        .collect();
+    base64::engine::general_purpose::STANDARD.decode(data).ok()
+}
+
+/// Reads and decodes an image, away from the window.
+pub fn load(source: Source, cx: &App) -> Task<Result<Picture, String>> {
+    let client = cx.http_client();
+    let svg = cx.svg_renderer();
+    cx.background_executor().spawn(async move {
+        let bytes = match source {
+            Source::File(path) => {
+                let file = std::fs::metadata(&path).map_err(|error| error.to_string())?;
+                if !file.is_file() || file.len() > MAX_FILE {
+                    return Err("Not a file, or too large a file".into());
+                }
+                std::fs::read(&path).map_err(|error| error.to_string())?
+            }
+            Source::Data(address) => data_bytes(&address).ok_or("Not a data: address")?,
+            Source::Web(address) => {
+                let mut response = client
+                    .get(&address, AsyncBody::empty(), true)
+                    .await
+                    .map_err(|error| error.to_string())?;
+                if !response.status().is_success() {
+                    return Err(response.status().to_string());
+                }
+                let mut bytes = Vec::new();
+                response
+                    .body_mut()
+                    .read_to_end(&mut bytes)
+                    .await
+                    .map_err(|error| error.to_string())?;
+                bytes
+            }
+        };
+        let format = format_of(&bytes).ok_or("Not an image")?;
+        let image = Image::from_bytes(format, bytes)
+            .to_image_data(svg)
+            .map_err(|error| error.to_string())?;
+        // A drawing is made larger than it is, to be sharp.
+        let scale = if format == ImageFormat::Svg {
+            SMOOTH_SVG_SCALE_FACTOR
+        } else {
+            1.0
+        };
+        let size = image.size(0);
+        Ok(Picture {
+            image,
+            width: size.width.0 as f32 / scale,
+            height: size.height.0 as f32 / scale,
+        })
+    })
+}
+
 #[cfg(test)]
 pub(crate) mod tests {
     use super::*;
diff --git a/crates/ui/src/web.rs b/crates/ui/src/web.rs
index a55e727..03a09e1 100644
--- a/crates/ui/src/web.rs
+++ b/crates/ui/src/web.rs
@@ -1,3 +1,93 @@
+//! The network: GPUI's `HttpClient` over `ureq`, with the TLS and the certificates of the system.
+//! Only `https:` is allowed, also after a redirect, and nothing about the user is sent.
+
+use std::sync::Arc;
+use std::time::Duration;
+
+use futures::channel::oneshot;
+use futures::future::BoxFuture;
+use gpui::http_client::http::HeaderValue;
+use gpui::http_client::{
+    AsyncBody, HttpClient, Method, Request, RequestTimeout, Response, StatusCode, Url,
+};
+use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
+
+const USER_AGENT: &str = "xscode";
+const TIMEOUT: Duration = Duration::from_secs(60);
+/// The largest answer that is read: 32 MiB.
+const MAX_BODY: u64 = 32 * 1024 * 1024;
+
+pub struct WebClient {
+    agent: ureq::Agent,
+    user_agent: HeaderValue,
+}
+
+impl WebClient {
+    pub fn new() -> Arc<Self> {
+        let tls = TlsConfig::builder()
+            .provider(TlsProvider::NativeTls)
+            .root_certs(RootCerts::PlatformVerifier)
+            .build();
+        let config = ureq::Agent::config_builder()
+            .https_only(true)
+            .http_status_as_error(false)
+            .tls_config(tls)
+            .user_agent(USER_AGENT)
+            .timeout_global(Some(TIMEOUT))
+            .build();
+        Arc::new(Self {
+            agent: config.into(),
+            user_agent: HeaderValue::from_static(USER_AGENT),
+        })
+    }
+}
+
+/// Gets a page. Blocks until all of it is here.
+fn get(
+    agent: &ureq::Agent,
+    request: &Request<AsyncBody>,
+) -> Result<(StatusCode, Vec<u8>), ureq::Error> {
+    let timeout = request.extensions().get::<RequestTimeout>();
+    let mut response = agent
+        .get(request.uri().to_string())
+        .config()
+        .timeout_global(Some(timeout.map_or(TIMEOUT, |timeout| timeout.0)))
+        .build()
+        .call()?;
+    let status = response.status();
+    let body = response.body_mut().with_config().limit(MAX_BODY);
+    Ok((status, body.read_to_vec()?))
+}
+
+impl HttpClient for WebClient {
+    fn user_agent(&self) -> Option<&HeaderValue> {
+        Some(&self.user_agent)
+    }
+
+    fn proxy(&self) -> Option<&Url> {
+        None
+    }
+
+    fn send(
+        &self,
+        request: Request<AsyncBody>,
+    ) -> BoxFuture<'static, Result<Response<AsyncBody>, anyhow::Error>> {
+        let agent = self.agent.clone();
+        let (sender, receiver) = oneshot::channel();
+        Box::pin(async move {
+            anyhow::ensure!(request.method() == Method::GET, "only GET is supported");
+            std::thread::Builder::new()
+                .name("web".into())
+                .spawn(move || {
+                    // No one waits any more: the preview is closed.
+                    let _ = sender.send(get(&agent, &request));
+                })?;
+            let (status, body) = receiver.await??;
+            Ok(Response::builder().status(status).body(body.into())?)
+        })
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib -- markdown_preview pictures web`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): images in the Markdown preview, from the folder and over https
```

### Task 6: The code of the preview has colors and a copy button

Commits on `wip/p26-plan`: `45e01d7` (tests) and `0c1d3c4` (feat(ui): colors and a copy button for the code of the Markdown preview).

The languages the editor colors (Rust, TypeScript, TSX, JavaScript, JSON) get the editor's own token colors, parsed in the background. The button at the top right of a code block copies its text and shows a check for a moment.

**Files:**
- Create: `crates/ui/src/markdown_preview/code.rs`
- Modify: `crates/ui/src/editor_font.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/blocks.rs`, `crates/ui/src/markdown_preview/tests.rs`
- Test: `crates/ui/src/markdown_preview/tests.rs`

**Interfaces:**
- Consumes: Task 4's `Painter`; `syntax`'s highlighting; `active_theme`.
- Produces: in `markdown_preview/code.rs`: `CodeBlocks` (`MarkdownPreview.code`), `pieces(text, spans)`, `MarkdownPreview::color_code()`, `Painter::code()`; `editor_font::styled_run(font, len, style) -> TextRun`; icon `COPY`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/markdown_preview/tests.rs b/crates/ui/src/markdown_preview/tests.rs
index f817862..7c30316 100644
--- a/crates/ui/src/markdown_preview/tests.rs
+++ b/crates/ui/src/markdown_preview/tests.rs
@@ -222,7 +222,9 @@ fn front_matter_shows_as_a_table_or_an_error(cx: &mut TestAppContext) {
 
 #[test]
 fn tabs_are_four_columns_wide() {
-    assert_eq!(blocks::expand_tabs("\ta\tb\n\tc"), "    a   b\n    c");
+    let (text, parts) = code::pieces("\ta\tb\n\tc", &[]);
+    assert_eq!(text, "    a   b\n    c");
+    assert_eq!(parts, [(text.len(), None)]);
 }
 
 #[test]
@@ -311,3 +313,43 @@ fn an_image_in_a_link_opens_the_link(cx: &mut TestAppContext) {
         [PreviewEvent::OpenLink("other.md".into())]
     );
 }
+
+#[gpui::test]
+fn code_has_the_colors_of_its_language(cx: &mut TestAppContext) {
+    let (preview, cx) = show("```rs\nlet é = \"b\";\n```\n\n```\nlet\n```\n", cx);
+    cx.run_until_parked();
+    preview.read_with(cx, |preview, _| {
+        assert_eq!(preview.code.spans.len(), 1);
+        let ((_, text), spans) = preview.code.spans.iter().next().unwrap();
+        let (_, parts) = code::pieces(text, spans);
+        let lens: Vec<_> = parts
+            .iter()
+            .map(|(len, scope)| (*len, scope.is_some()))
+            .collect();
+        // `let`, the space, `é` which is two bytes long.
+        assert_eq!(lens[..3], [(3, true), (1, false), (2, true)]);
+        assert_eq!(lens.iter().map(|(len, _)| len).sum::<usize>(), text.len());
+    });
+}
+
+#[gpui::test]
+fn the_button_in_a_code_block_copies_it(cx: &mut TestAppContext) {
+    let (preview, cx) = show("```\na\n\tb\n```\n", cx);
+    let button = bounds(cx, "markdown-copy");
+    let code = bounds(cx, "markdown-code");
+    assert_eq!(button.right(), code.right() - px(9.0));
+    assert_eq!(button.size, size(px(28.0), px(28.0)));
+    // It shows while the mouse is on the block, and only then takes a click.
+    cx.simulate_mouse_move(button.center(), None, Modifiers::none());
+    cx.simulate_click(button.center(), Modifiers::none());
+    let copied = cx.read_from_clipboard().and_then(|item| item.text());
+    assert_eq!(copied.as_deref(), Some("a\n\tb\n"));
+    let shows = |cx: &mut VisualTestContext| {
+        preview.read_with(cx, |preview, _| preview.code.copied.is_some())
+    };
+    assert!(shows(cx));
+    cx.executor()
+        .advance_clock(std::time::Duration::from_secs(2));
+    cx.run_until_parked();
+    assert!(!shows(cx));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib markdown_preview`.
Expect: does not compile: "no field `code` on type `&markdown_preview::MarkdownPreview`" and "cannot find module or crate `code`".

Commit the tests alone:

```text
test(ui): colors and a copy button for the code of the Markdown preview
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index 7384121..bf0eb1b 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -113,29 +113,34 @@ impl EditorFont {
 
     /// `len` bytes of text in the style of its part of the text.
     pub fn styled_run(&self, len: usize, style: TokenStyle) -> TextRun {
-        let mut font = self.font.clone();
-        if style.bold {
-            font.weight = FontWeight::BOLD;
-        }
-        if style.italic {
-            font.style = FontStyle::Italic;
-        }
-        let line = px(1.0);
-        TextRun {
-            len,
-            font,
-            color: rgba(style.color).into(),
-            background_color: None,
-            underline: style.underline.then_some(UnderlineStyle {
-                thickness: line,
-                color: None,
-                wavy: false,
-            }),
-            strikethrough: style.strikethrough.then_some(StrikethroughStyle {
-                thickness: line,
-                color: None,
-            }),
-        }
+        styled_run(&self.font, len, style)
+    }
+}
+
+/// A run of text in a font, with the look of a token.
+pub fn styled_run(font: &Font, len: usize, style: TokenStyle) -> TextRun {
+    let mut font = font.clone();
+    if style.bold {
+        font.weight = FontWeight::BOLD;
+    }
+    if style.italic {
+        font.style = FontStyle::Italic;
+    }
+    let line = px(1.0);
+    TextRun {
+        len,
+        font,
+        color: rgba(style.color).into(),
+        background_color: None,
+        underline: style.underline.then_some(UnderlineStyle {
+            thickness: line,
+            color: None,
+            wavy: false,
+        }),
+        strikethrough: style.strikethrough.then_some(StrikethroughStyle {
+            thickness: line,
+            color: None,
+        }),
     }
 }
 
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 27b7bca..d2e8d57 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -15,6 +15,9 @@ pub const FOLDER_PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBo
 /// Lucide's `refresh-cw`, for VS Code's `refresh`.
 pub const REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"##;
 
+/// Lucide's `copy`.
+pub const COPY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>"##;
+
 /// Lucide's `image-off`, for an image that cannot be shown.
 pub const IMAGE_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="2" x2="22" y1="2" y2="22"/><path d="M10.41 10.41a2 2 0 1 1-2.83-2.83"/><line x1="13.5" x2="6" y1="13.5" y2="21"/><line x1="18" x2="21" y1="12" y2="15"/><path d="M3.59 3.59A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59"/><path d="M21 15V5a2 2 0 0 0-2-2H9"/></svg>"##;
 
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index d8bbb6c..95f2df0 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -6,6 +6,7 @@
 //! list each.
 
 mod blocks;
+mod code;
 mod images;
 mod text;
 
@@ -87,6 +88,7 @@ pub struct MarkdownPreview {
     /// The columns of the tables, by the table's address.
     columns: RefCell<HashMap<usize, Rc<Vec<Column>>>>,
     images: images::Images,
+    code: code::CodeBlocks,
     /// The link under the mouse: its text, and which of the text's links.
     hovered_link: Option<(TextId, usize)>,
     /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
@@ -114,6 +116,7 @@ impl MarkdownPreview {
             fonts: None,
             columns: RefCell::default(),
             images: images::Images::default(),
+            code: code::CodeBlocks::default(),
             hovered_link: None,
             drag: None,
         }
@@ -153,6 +156,7 @@ impl MarkdownPreview {
         self.columns.borrow_mut().clear();
         self.hovered_link = None;
         self.load_images(cx);
+        self.color_code(cx);
         cx.notify();
     }
 
diff --git a/crates/ui/src/markdown_preview/blocks.rs b/crates/ui/src/markdown_preview/blocks.rs
index 60a2636..1f4a5a1 100644
--- a/crates/ui/src/markdown_preview/blocks.rs
+++ b/crates/ui/src/markdown_preview/blocks.rs
@@ -2,11 +2,11 @@
 
 use std::rc::Rc;
 
-use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px, rgba, svg};
+use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgba, svg};
 use markdown::{Align, Block, BlockKind, Cell, Inline, Item, Table};
 
 use super::text::{Face, element_id};
-use super::{Column, Fonts, MarkdownPreview, Piece, SCROLLBAR_WIDTH, SIDE_PADDING, TextId};
+use super::{Column, Fonts, MarkdownPreview, Piece, SCROLLBAR_WIDTH, SIDE_PADDING, TextId, code};
 use crate::active_theme;
 use crate::colors::Colors;
 use crate::icons;
@@ -15,10 +15,6 @@ use crate::icons;
 const LIST_INDENT: f32 = 40.0;
 /// Between a bullet or number and the text.
 const MARKER_GAP: f32 = 8.0;
-/// `code { line-height: 1.357em }`
-const CODE_LINE_HEIGHT: f32 = 1.357;
-/// `pre { padding: 16px }`
-pub(super) const CODE_PADDING: f32 = 16.0;
 /// `body.scrollBeyondLastLine { margin-bottom: calc(100vh - 22px) }`
 const LAST_LINE: f32 = 22.0;
 
@@ -281,7 +277,7 @@ impl Painter<'_, '_> {
                 .h(px(2.0))
                 .border_b_1()
                 .border_color(rgba(self.colors.markdown_line)),
-            BlockKind::Code { language, text } => self.code(language.as_deref(), text, place),
+            BlockKind::Code { language, text } => self.code(language.as_deref(), text),
             BlockKind::Quote(blocks) => {
                 let inside = Place {
                     width: place.width - 5.0 - 10.0 - 16.0,
@@ -471,7 +467,7 @@ impl Painter<'_, '_> {
                     let longest = text.lines().max_by_key(|line| line.len()).unwrap_or("");
                     let line = [Inline::Text(longest.to_owned(), style)];
                     let (_, max) = self.text_widths(&line, self.face(place));
-                    (100.0, max + CODE_PADDING * 2.0 + 2.0)
+                    (100.0, max + code::PADDING * 2.0 + 2.0)
                 }
                 BlockKind::Quote(blocks) => {
                     let (min, max) = self.widths(blocks, place);
@@ -615,34 +611,6 @@ impl Painter<'_, '_> {
         }
         .child(table)
     }
-
-    /// A code block.
-    fn code(&mut self, _language: Option<&str>, text: &str, _place: Place) -> gpui::Div {
-        let id = self.next_text();
-        let size = self.em();
-        // `tab-size: 4`
-        let text: SharedString = expand_tabs(text).into();
-        div()
-            .w_full()
-            .debug_selector(|| "markdown-code".into())
-            .rounded(px(3.0))
-            .border_1()
-            .border_color(rgba(self.colors.widget_border_outer))
-            .bg(rgba(self.colors.text_code_bg))
-            .child(
-                div()
-                    .id(element_id("code", id))
-                    .w_full()
-                    .p(px(CODE_PADDING))
-                    .overflow_x_scroll()
-                    .restrict_scroll_to_axis()
-                    .font(self.fonts.code.clone())
-                    .text_size(px(size))
-                    .line_height(px(size * CODE_LINE_HEIGHT))
-                    .when(!self.view.wrap_code, |code| code.whitespace_nowrap())
-                    .child(text),
-            )
-    }
 }
 
 /// The space in a cell, at its sides and above and below its text.
@@ -666,27 +634,3 @@ fn cell_place(cell: &Cell, place: Place) -> Place {
         ..place
     }
 }
-
-/// Spaces for the tabs, up to the next fourth column.
-pub(super) fn expand_tabs(text: &str) -> String {
-    let mut out = String::with_capacity(text.len());
-    let mut column = 0;
-    for c in text.chars() {
-        match c {
-            '\t' => {
-                let spaces = 4 - column % 4;
-                out.extend(std::iter::repeat_n(' ', spaces));
-                column += spaces;
-            }
-            '\n' => {
-                out.push(c);
-                column = 0;
-            }
-            _ => {
-                out.push(c);
-                column += 1;
-            }
-        }
-    }
-    out
-}
diff --git a/crates/ui/src/markdown_preview/code.rs b/crates/ui/src/markdown_preview/code.rs
new file mode 100644
index 0000000..18d8305
--- /dev/null
+++ b/crates/ui/src/markdown_preview/code.rs
@@ -0,0 +1,279 @@
+//! The code blocks of the preview: the colors of the languages that the editor colors, and the
+//! copy button. VS Code colors them with highlight.js and colors of its own; here they have
+//! those of the editor.
+
+use std::collections::HashMap;
+use std::rc::Rc;
+use std::time::Duration;
+
+use buffer::{Eol, TextBuffer};
+use gpui::{
+    ClipboardItem, Context, SharedString, StyledText, Task, TextRun, div, prelude::*, px, rgba, svg,
+};
+use markdown::{Block, BlockKind};
+use syntax::{Language, Scope, Span, Syntax};
+
+use super::blocks::Painter;
+use super::text::element_id;
+use super::{MarkdownPreview, TextId};
+use crate::active_theme;
+use crate::editor_font::styled_run;
+use crate::icons;
+
+/// `line-height: 1.357em`
+const LINE_HEIGHT: f32 = 1.357;
+/// `pre { padding: 16px }`
+pub(super) const PADDING: f32 = 16.0;
+/// The side of the copy button, and its distance from the corner.
+const COPY_BUTTON: f32 = 28.0;
+const COPY_BUTTON_EDGE: f32 = 8.0;
+const COPY_ICON: f32 = 16.0;
+/// How long the button shows that the text is copied.
+const COPIED_TIME: Duration = Duration::from_secs(2);
+
+/// The colored parts of each line of a code block.
+type Spans = Rc<Vec<Vec<Span>>>;
+
+/// The colors of the code blocks, and which one was just copied.
+#[derive(Default)]
+pub(super) struct CodeBlocks {
+    pub(super) spans: HashMap<(Language, String), Spans>,
+    coloring: Option<Task<()>>,
+    pub(super) copied: Option<(TextId, Task<()>)>,
+}
+
+/// The language after the backquotes, by the names that highlight.js knows it by and VS Code's
+/// `normalizeHighlightLang`.
+fn language(name: &str) -> Option<Language> {
+    match name.to_ascii_lowercase().as_str() {
+        "rs" => Some(Language::Rust),
+        "ts" | "mts" | "cts" => Some(Language::TypeScript),
+        "tsx" => Some(Language::Tsx),
+        "js" | "jsx" | "mjs" | "cjs" => Some(Language::JavaScript),
+        "json5" => Some(Language::Json),
+        name => Language::for_id(name),
+    }
+}
+
+/// The code blocks in these blocks that have a language.
+fn each_code<'a>(blocks: &'a [Block], act: &mut dyn FnMut(Language, &'a str)) {
+    for block in blocks {
+        match &block.kind {
+            BlockKind::Code {
+                language: Some(name),
+                text,
+            } => {
+                if let Some(language) = language(name) {
+                    act(language, text);
+                }
+            }
+            BlockKind::Quote(blocks) => each_code(blocks, act),
+            BlockKind::List(list) => {
+                for item in &list.items {
+                    each_code(&item.blocks, act);
+                }
+            }
+            BlockKind::Table(table) => {
+                for cell in table.rows.iter().flat_map(|row| &row.cells) {
+                    each_code(&cell.blocks, act);
+                }
+            }
+            BlockKind::Details(details) => each_code(&details.blocks, act),
+            _ => {}
+        }
+    }
+}
+
+fn spans(language: Language, text: &str) -> Vec<Vec<Span>> {
+    let buffer = TextBuffer::new(text, Eol::Lf);
+    let mut syntax = Syntax::new(language);
+    if let Some(job) = syntax.parse_job(&buffer) {
+        syntax.parsed(job.run());
+    }
+    syntax.highlights(&buffer, 1..buffer.line_count() + 1)
+}
+
+/// The text with spaces for its tabs, up to the next fourth column (`tab-size: 4`), and what each
+/// part of it is.
+pub(super) fn pieces(text: &str, spans: &[Vec<Span>]) -> (String, Vec<(usize, Option<Scope>)>) {
+    let mut out = String::with_capacity(text.len());
+    let mut parts: Vec<(usize, Option<Scope>)> = Vec::new();
+    for (number, line) in text.split('\n').enumerate() {
+        if number > 0 {
+            out.push('\n');
+            add(&mut parts, 1, None);
+        }
+        let mut spans = spans.get(number).into_iter().flatten().peekable();
+        let mut column = 0;
+        for (index, c) in line.chars().enumerate() {
+            while spans.next_if(|span| span.chars.end <= index).is_some() {}
+            let scope = spans
+                .peek()
+                .filter(|span| span.chars.start <= index)
+                .map(|span| span.scope);
+            let start = out.len();
+            if c == '\t' {
+                let spaces = 4 - column % 4;
+                out.extend(std::iter::repeat_n(' ', spaces));
+                column += spaces;
+            } else {
+                out.push(c);
+                column += 1;
+            }
+            add(&mut parts, out.len() - start, scope);
+        }
+    }
+    (out, parts)
+}
+
+/// Adds a part, or makes the last one longer when they are the same.
+fn add(parts: &mut Vec<(usize, Option<Scope>)>, len: usize, scope: Option<Scope>) {
+    match parts.last_mut() {
+        Some((last, same)) if *same == scope => *last += len,
+        _ => parts.push((len, scope)),
+    }
+}
+
+impl MarkdownPreview {
+    /// Colors the code blocks that are new, in the background.
+    pub(super) fn color_code(&mut self, cx: &mut Context<Self>) {
+        let mut known = std::mem::take(&mut self.code.spans);
+        let mut missing = Vec::new();
+        each_code(&self.blocks, &mut |language, text| {
+            let key = (language, text.to_owned());
+            match known.remove_entry(&key) {
+                Some((key, spans)) => {
+                    self.code.spans.insert(key, spans);
+                }
+                None if !self.code.spans.contains_key(&key) => missing.push(key),
+                None => {}
+            }
+        });
+        if missing.is_empty() {
+            self.code.coloring = None;
+            return;
+        }
+        self.code.coloring = Some(cx.spawn(async move |preview, cx| {
+            let colored = cx.background_spawn(async move {
+                missing
+                    .into_iter()
+                    .map(|(language, text)| {
+                        let spans = spans(language, &text);
+                        ((language, text), spans)
+                    })
+                    .collect::<Vec<_>>()
+            });
+            let colored = colored.await;
+            // Fails only when the preview is gone.
+            let _ = preview.update(cx, |preview, cx| {
+                let colored = colored
+                    .into_iter()
+                    .map(|(key, spans)| (key, Rc::new(spans)));
+                preview.code.spans.extend(colored);
+                cx.notify();
+            });
+        }));
+    }
+
+    fn copy_code(&mut self, id: TextId, text: &str, cx: &mut Context<Self>) {
+        // `code.textContent` ends with the last line's end.
+        cx.write_to_clipboard(ClipboardItem::new_string(format!("{text}\n")));
+        let done = cx.spawn(async move |preview, cx| {
+            cx.background_executor().timer(COPIED_TIME).await;
+            let _ = preview.update(cx, |preview, cx| {
+                preview.code.copied = None;
+                cx.notify();
+            });
+        });
+        self.code.copied = Some((id, done));
+        cx.notify();
+    }
+}
+
+impl Painter<'_, '_> {
+    /// A code block.
+    pub(super) fn code(&mut self, name: Option<&str>, text: &str) -> gpui::Div {
+        let id = self.next_text();
+        let size = self.view.options.font_size;
+        let language = name.and_then(language);
+        let spans = language
+            .and_then(|language| self.view.code.spans.get(&(language, text.to_owned())))
+            .cloned();
+        let (shown, parts) = pieces(text, spans.as_ref().map_or(&[], |spans| spans.as_slice()));
+        let theme = active_theme::active(self.cx);
+        let mut plain = theme.plain(language);
+        plain.color = self.colors.editor_fg;
+        let runs: Vec<TextRun> = parts
+            .into_iter()
+            .map(|(len, scope)| {
+                let style = match (language, scope) {
+                    (Some(language), Some(scope)) => theme.style(language, scope),
+                    _ => plain,
+                };
+                styled_run(&self.fonts.code, len, style)
+            })
+            .collect();
+        let group: SharedString = format!("code-{}-{}", id.0, id.1).into();
+        let copied = matches!(self.view.code.copied, Some((copied, _)) if copied == id);
+        let colors = self.colors;
+        let copy = text.to_owned();
+        let (icon, color) = if copied {
+            (icons::CHECK, colors.icon_passed)
+        } else {
+            (icons::COPY, colors.editor_fg)
+        };
+        let button = div()
+            .id(element_id("copy", id))
+            .debug_selector(|| "markdown-copy".into())
+            .absolute()
+            .top(px(COPY_BUTTON_EDGE))
+            .right(px(COPY_BUTTON_EDGE))
+            .size(px(COPY_BUTTON))
+            .flex()
+            .items_center()
+            .justify_center()
+            .rounded(px(4.0))
+            .border_1()
+            .border_color(rgba(colors.widget_border_outer))
+            .bg(rgba(colors.editor_bg))
+            .cursor_pointer()
+            .hover(move |button| button.bg(rgba(colors.toolbar_hover)))
+            .when(!copied, |button| {
+                button
+                    .invisible()
+                    .group_hover(group.clone(), |button| button.visible())
+            })
+            .on_click(self.cx.listener(move |preview, _, _, cx| {
+                preview.copy_code(id, &copy, cx);
+            }))
+            .child(
+                svg()
+                    .data(icon.as_bytes())
+                    .size(px(COPY_ICON))
+                    .text_color(rgba(color)),
+            );
+        div()
+            .group(group)
+            .w_full()
+            .relative()
+            .debug_selector(|| "markdown-code".into())
+            .rounded(px(3.0))
+            .border_1()
+            .border_color(rgba(colors.widget_border_outer))
+            .bg(rgba(colors.text_code_bg))
+            .child(
+                div()
+                    .id(element_id("code", id))
+                    .w_full()
+                    .p(px(PADDING))
+                    .overflow_x_scroll()
+                    .restrict_scroll_to_axis()
+                    .font(self.fonts.code.clone())
+                    .text_size(px(size))
+                    .line_height(px(size * LINE_HEIGHT))
+                    .when(!self.view.wrap_code, |code| code.whitespace_nowrap())
+                    .child(StyledText::new(shown).with_runs(runs)),
+            )
+            .child(button)
+    }
+}
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib markdown_preview`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): colors and a copy button for the code of the Markdown preview
```

### Task 7: Previews open in tabs, beside their text

Commits on `wip/p26-plan`: `b50ca80` (tests) and `24ea18a` (feat(ui): Markdown previews in tabs, beside their text).

A `Pane` is what shows in a group in place of a file's text. A preview tab is a `Document` with an empty text, a `PreviewTab` and a pane: it is never dirty, saved or backed up. Ctrl+K V opens it beside, the actions at the right of the tabs and the menus do too, and a preview that is not locked follows the Markdown file edited last.

**Files:**
- Create: `crates/ui/src/editors/panes.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors.rs`, `crates/ui/src/editors/area.rs`, `crates/ui/src/editors/dnd.rs`, `crates/ui/src/editors/groups.rs`, `crates/ui/src/editors/menu.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/explorer/menu.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/encoding_picker.rs`, `crates/ui/src/files/language_picker.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_pickers.rs`, `crates/ui/src/tab_bar.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/workspace.rs`

**Interfaces:**
- Consumes: Tasks 4 to 6's `MarkdownPreview`; Task 3's settings; `EditorPart`, `Document` and `open` from P22.
- Produces: in `editors/panes.rs`: `Pane { group, content, _subscriptions }`, `enum PaneContent { Markdown(Entity<MarkdownPreview>) }` (`focus()`, `entity_id()`, `element()`), `Document::pane_in()`, `is_singleton()`, `Shell::group_pane()`, `active_pane()`, `active_text_doc()`, `follow_pane()`, `editor_has_focus()`; in `previews.rs`: `PreviewTab { source, locked, source_group }`, `is_markdown()`, `is_markdown_file()`, `Shell::show_preview()`, `show_preview_to_side()`, `show_source()`, `preview_files()`, `new_preview()`, `markdown_pane()`, `update_preview()`, `feed_preview()`, `previews_follow()`, `open_source()`; `MarkdownPreview::set_text()`, `not_found()`, `set_options()`, `scroll_to_top()`; `tab_bar::TitleAction` and `Shell::title_actions()`; icon `FILE_CODE`; the commands `markdown.showPreview`, `showPreviewToSide` (Ctrl+K V) and `showSource`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index d935159..63391b9 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -41,6 +41,7 @@ mod parts;
     expect(dead_code, reason = "a later task opens the previews")
 )]
 mod pictures;
+mod previews;
 mod quick_access;
 mod quick_pick;
 mod quick_text_search;
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
new file mode 100644
index 0000000..87c2771
--- /dev/null
+++ b/crates/ui/src/previews.rs
@@ -0,0 +1,2 @@
+#[cfg(test)]
+mod tests;
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
new file mode 100644
index 0000000..1a6180e
--- /dev/null
+++ b/crates/ui/src/previews/tests.rs
@@ -0,0 +1,235 @@
+//! Previews in tabs, through the window as the user works it.
+
+use std::fs;
+
+use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
+
+use super::*;
+use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs};
+
+/// The project of the editors' tests with two Markdown files.
+fn markdown_setup() -> Setup {
+    let setup = setup();
+    fs::write(setup.path("README.md"), "# Title\n\ntext\n").unwrap();
+    fs::write(setup.path("other.md"), "# Other\n").unwrap();
+    setup
+}
+
+/// The tabs of each group, in the grid's order.
+fn groups(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Vec<String>> {
+    shell.read_with(cx, |shell, _| {
+        let ids = shell.group_ids();
+        ids.into_iter()
+            .map(|group| shell.group_tab_labels(group))
+            .collect()
+    })
+}
+
+fn shows(cx: &mut VisualTestContext, name: &'static str) -> bool {
+    cx.debug_bounds(name).is_some()
+}
+
+fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str) {
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| assert!(shell.run(command, window, cx)));
+    });
+    cx.run_until_parked();
+}
+
+fn click(cx: &mut VisualTestContext, name: &'static str) {
+    let bounds = cx
+        .debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"));
+    cx.simulate_click(bounds.center(), Modifiers::none());
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn ctrl_k_v_shows_a_readme_side_by_side_with_its_preview(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["README.md"], vec!["Preview README.md"]]
+    );
+    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
+    assert!(shows(cx, "markdown-h1"));
+    assert!(shows(cx, "markdown-text-text"));
+    // The text is still there, at the left.
+    let text = cx.debug_bounds("editor").unwrap();
+    let preview = cx.debug_bounds("markdown-preview").unwrap();
+    assert!(text.right() <= preview.left());
+
+    // Again from the text: the same preview.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["README.md"], vec!["Preview README.md"]]
+    );
+    // In a file that is not Markdown the keys do nothing.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    open_file(&shell, cx, &setup.path("a.txt"));
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
+}
+
+#[gpui::test]
+fn a_preview_follows_the_markdown_file_that_is_edited(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    open_file(&shell, cx, &setup.path("a.txt"));
+    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
+    open_file(&shell, cx, &setup.path("other.md"));
+    assert_eq!(groups(&shell, cx)[1], ["Preview other.md"]);
+    assert!(shows(cx, "markdown-text-Other"));
+    assert!(!shows(cx, "markdown-text-Title"));
+}
+
+#[gpui::test]
+fn the_actions_beside_the_tabs_open_the_preview_and_the_source(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "README.md"]);
+    click(cx, "editor-action-markdown.showPreviewToSide-0");
+    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
+    // Its own action goes back to the text, in the group it was in, also when that was closed.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["a.txt"], vec!["Preview README.md"]]
+    );
+    click(cx, "editor-action-markdown.showSource-1");
+    assert_eq!(active(&shell, cx).as_deref(), Some("README.md"));
+    assert_eq!(groups(&shell, cx)[0], ["a.txt", "README.md"]);
+    // With Alt the preview opens in the same group.
+    run(&shell, cx, "workbench.action.closeOtherEditors");
+    let button = cx
+        .debug_bounds("editor-action-markdown.showPreviewToSide-0")
+        .unwrap();
+    cx.simulate_click(button.center(), Modifiers::alt());
+    cx.run_until_parked();
+    assert_eq!(groups(&shell, cx)[0], ["README.md", "Preview README.md"]);
+}
+
+#[gpui::test]
+fn a_preview_shows_unsaved_text_and_what_is_on_disk(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_input("New ");
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-text-New # Title"));
+    // Ctrl+S in the preview saves nothing and asks nothing.
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    assert!(!cx.has_pending_prompt());
+    assert_eq!(
+        fs::read_to_string(setup.path("README.md")).unwrap(),
+        "# Title\n\ntext\n"
+    );
+    // A new file still is the first one without a name.
+    run(&shell, cx, "workbench.action.files.newUntitledFile");
+    assert_eq!(active(&shell, cx).as_deref(), Some("Untitled-1"));
+
+    // From the explorer the file need not be open.
+    let other = setup.path("other.md");
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.preview_files(vec![other], window, cx);
+        });
+    });
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-text-Other"));
+    let missing = setup.path("missing.md");
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.preview_files(vec![missing], window, cx);
+        });
+    });
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-text-missing.md cannot be found"));
+}
+
+#[gpui::test]
+fn a_preview_is_in_one_group(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showPreview");
+    assert_eq!(tabs(&shell, cx), ["README.md", "Preview README.md"]);
+    // Split Editor makes an empty group: `EditorInputCapabilities.Singleton`.
+    run(&shell, cx, "workbench.action.splitEditor");
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["README.md", "Preview README.md"], vec![]]
+    );
+    open_file(&shell, cx, &setup.path("other.md"));
+    run(&shell, cx, "markdown.showPreview");
+    // Two that follow, one in each group. Moved to the other group, only one is left.
+    assert_eq!(
+        groups(&shell, cx),
+        [
+            vec!["README.md", "Preview other.md"],
+            vec!["other.md", "Preview other.md"]
+        ]
+    );
+    run(&shell, cx, "workbench.action.moveEditorToPreviousGroup");
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["README.md", "Preview other.md"], vec!["other.md"]]
+    );
+    assert!(shows(cx, "markdown-preview"));
+}
+
+#[gpui::test]
+fn a_click_in_a_preview_makes_its_group_the_active_one(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    assert_eq!(active(&shell, cx).as_deref(), Some("README.md"));
+    click(cx, "markdown-preview");
+    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
+    // Closing it gives the keyboard back to the text.
+    cx.simulate_keystrokes("ctrl-w");
+    cx.run_until_parked();
+    cx.simulate_input("x");
+    let text = shell.read_with(cx, |shell, cx| {
+        let view = shell.active_view().unwrap();
+        view.read(cx).editor.buffer().text()
+    });
+    assert_eq!(text, "x# Title\n\ntext\n");
+}
+
+#[gpui::test]
+fn the_menu_of_a_markdown_tab_opens_its_preview(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md", "a.txt"]);
+    let labels = |cx: &mut VisualTestContext, tab: &'static str| -> Vec<String> {
+        let tab = cx.debug_bounds(tab).unwrap().center();
+        cx.simulate_mouse_down(tab, MouseButton::Right, Modifiers::none());
+        cx.simulate_mouse_up(tab, MouseButton::Right, Modifiers::none());
+        cx.run_until_parked();
+        shell.read_with(cx, |shell, cx| {
+            let (menu, _) = shell.context_menu.as_ref().unwrap();
+            menu.read(cx).labels()
+        })
+    };
+    assert!(!labels(cx, "tab-a.txt").contains(&"Open Preview".to_owned()));
+    cx.simulate_keystrokes("escape");
+    assert!(labels(cx, "tab-README.md").contains(&"Open Preview".to_owned()));
+    run(&shell, cx, "markdown.showPreview");
+    assert_eq!(
+        tabs(&shell, cx),
+        ["README.md", "a.txt", "Preview README.md"]
+    );
+}
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 37cd680..8f42db9 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -811,6 +811,7 @@ mod tests {
             menu(&shell, cx).unwrap(),
             [
                 format!("{reveal} (Shift+Alt+R)"),
+                "Open Preview".into(),
                 "-".into(),
                 "Cut (Ctrl+X)".into(),
                 "Copy (Ctrl+C)".into(),
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib previews`.
Expect: does not compile: "no method named `preview_files` found for mutable reference `&mut shell::Shell`" and "cannot find type `Shell`".

Commit the tests alone:

```text
test(ui): Markdown previews in tabs, beside their text
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 812bf42..1628f63 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -329,5 +329,6 @@
     { "key": "home", "command": "notifications.focusFirstToast", "when": "notificationFocus && notificationToastsVisible" },
     { "key": "pagedown", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
     { "key": "end", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
-    { "key": "escape", "command": "notifications.hideToasts", "when": "notificationFocus && notificationToastsVisible" }
+    { "key": "escape", "command": "notifications.hideToasts", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "ctrl+k v", "command": "markdown.showPreviewToSide", "when": "editorFocus && (resourceLangId == 'markdown' || resourceLangId == 'prompt' || resourceLangId == 'instructions' || resourceLangId == 'chatagent' || resourceLangId == 'skill')" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index da2e7bf..be28990 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -14,9 +14,11 @@ use gpui::{Context, Window};
 use settings::Value;
 
 use crate::commands::{self, Command};
+use crate::editors::panes::PaneContent;
 use crate::files;
 use crate::icons;
 use crate::keymap::{self, RunCommand};
+use crate::previews::is_markdown;
 use crate::quick_access::Purpose;
 use crate::quick_pick::{QuickButton, QuickItem};
 use crate::shell::Shell;
@@ -47,6 +49,10 @@ pub enum Shown {
     SeveralGroups,
     /// `panelVisible`.
     PanelVisible,
+    /// The active editor shows the text of a Markdown file.
+    MarkdownText,
+    /// The active editor is a Markdown preview.
+    MarkdownPreview,
     /// `inSearchEditor`: the active editor is a Search editor.
     SearchEditor,
     /// `notificationCenterVisible`.
@@ -1096,6 +1102,24 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Clear Command History",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "markdown.showPreview",
+        category: Some("Markdown"),
+        title: "Open Preview",
+        shown: Shown::MarkdownText,
+    },
+    PaletteCommand {
+        id: "markdown.showPreviewToSide",
+        category: Some("Markdown"),
+        title: "Open Preview to the Side",
+        shown: Shown::MarkdownText,
+    },
+    PaletteCommand {
+        id: "markdown.showSource",
+        category: Some("Markdown"),
+        title: "Open Source File",
+        shown: Shown::MarkdownPreview,
+    },
 ];
 
 /// A command that matched: which, where its label matches, and how recently it was used.
@@ -1198,6 +1222,12 @@ impl Shell {
                 .is_some_and(|view| view.read(cx).editor.options().folding),
             Shown::Workspace => self.workspace.is_some(),
             Shown::SearchEditor => self.active_search_editor().is_some(),
+            Shown::MarkdownText => self
+                .active_text_doc()
+                .is_some_and(|doc| is_markdown(doc.language_id)),
+            Shown::MarkdownPreview => {
+                matches!(self.active_pane(), Some(PaneContent::Markdown(_)))
+            }
             Shown::PreviewEditors => self.settings.editors.enable_preview,
             Shown::NotificationCenterVisible => self.notifications.read(cx).center_visible,
             Shown::NotificationToastsVisible => self.notifications.read(cx).toasts_visible(),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 8455d04..ad7377a 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -949,6 +949,13 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleActivityBarVisibility",
         Command::Window(Shell::toggle_activity_bar),
     ),
+    // `previews.rs`.
+    ("markdown.showPreview", Command::Window(Shell::show_preview)),
+    (
+        "markdown.showPreviewToSide",
+        Command::Window(Shell::show_preview_to_side),
+    ),
+    ("markdown.showSource", Command::Window(Shell::show_source)),
     // `status_pickers.rs`.
     (
         "workbench.action.editor.changeEOL",
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index d8f81a1..8f202b7 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -10,6 +10,7 @@ pub mod labels;
 pub mod menu;
 pub mod navigation;
 pub mod open_editors;
+pub mod panes;
 pub mod part;
 pub mod restore;
 
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
index 84197b9..b8c7222 100644
--- a/crates/ui/src/editors/area.rs
+++ b/crates/ui/src/editors/area.rs
@@ -9,10 +9,12 @@ use gpui::{
 
 use super::dnd::DraggedTab;
 use super::grid::{Grid, SashId};
+use super::panes::PaneContent;
 use super::part::GroupId;
 use crate::colors::Colors;
 use crate::explorer::dnd::DraggedItems;
 use crate::files::Document;
+use crate::icons;
 use crate::shell::Shell;
 use crate::tab_bar::{self, TabInfo};
 
@@ -238,6 +240,7 @@ impl Shell {
                     dirty: doc.is_dirty(cx),
                     language_id: doc.language_id,
                     deleted: doc.deleted,
+                    icon: doc.preview.is_some().then_some(icons::BOOK_OPEN),
                 })
             })
             .collect();
@@ -247,6 +250,7 @@ impl Shell {
             tabs,
             options: &tab_options,
             hover: self.tab_hover,
+            actions: self.title_actions(group),
             scroll: &state.scroll,
             drop: self
                 .editors
@@ -256,7 +260,13 @@ impl Shell {
         };
         let tab_bar = tab_bar::tab_bar(bar, colors, window, cx);
         let doc = active.and_then(|id| self.doc(id));
-        let view = doc.and_then(|doc| doc.view_in(group)).cloned();
+        let pane = doc
+            .and_then(|doc| doc.pane_in(group))
+            .map(PaneContent::element);
+        let view = doc
+            .filter(|_| pane.is_none())
+            .and_then(|doc| doc.view_in(group))
+            .cloned();
         // A Search editor's inputs, in the group of its first view.
         let inputs = doc
             .filter(|doc| doc.group == group)
@@ -326,6 +336,7 @@ impl Shell {
                 }),
             )
             .children(view)
+            .children(pane)
             .children(overlay);
         div()
             .size_full()
diff --git a/crates/ui/src/editors/dnd.rs b/crates/ui/src/editors/dnd.rs
index 3884e39..5978472 100644
--- a/crates/ui/src/editors/dnd.rs
+++ b/crates/ui/src/editors/dnd.rs
@@ -16,6 +16,7 @@ use super::grid::{Direction, Rect};
 use super::part::{DocId, GroupId};
 use crate::active_theme;
 use crate::explorer::dnd::DraggedItems;
+use crate::files::Document;
 use crate::shell::Shell;
 
 /// The share of a group's width or height at its edges where a drop splits it.
@@ -216,6 +217,8 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        // A preview always moves: it can be open only once.
+        let copy = copy && !self.doc(id).is_some_and(Document::is_singleton);
         if from == to {
             let Some(group) = self.editors.group_mut(to) else {
                 return;
@@ -250,6 +253,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let copy = copy && !self.doc(id).is_some_and(Document::is_singleton);
         let sizing = self.settings.editors.split_sizing;
         let alone = self
             .editors
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
index 929dc73..0f61239 100644
--- a/crates/ui/src/editors/groups.rs
+++ b/crates/ui/src/editors/groups.rs
@@ -192,6 +192,11 @@ impl Shell {
             self.remove_from_group(from, id, window, cx);
         } else {
             if let Some(doc) = self.doc_mut(id) {
+                for pane in &mut doc.panes {
+                    if pane.group == from {
+                        pane.group = to;
+                    }
+                }
                 if doc.group == from {
                     doc.group = to;
                 } else if let Some(twin) = doc.twins.iter_mut().find(|twin| twin.group == from) {
@@ -212,6 +217,7 @@ impl Shell {
             };
             group.model.open(id, options);
         }
+        self.close_redundant_previews(id, window, cx);
     }
 
     /// A group with no tab left closes, with `workbench.editor.closeEmptyGroups`.
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
index cc0fe16..2b24123 100644
--- a/crates/ui/src/editors/menu.rs
+++ b/crates/ui/src/editors/menu.rs
@@ -13,8 +13,11 @@ use super::grid::Direction;
 use super::part::{DocId, GroupId};
 use crate::context_menu::{MenuItem, entries};
 use crate::files::Document;
+use crate::icons;
 use crate::keymap;
+use crate::previews::is_markdown;
 use crate::shell::Shell;
+use crate::tab_bar::TitleAction;
 use crate::workspace::MenuOwner;
 
 /// `REVEAL_IN_OS_LABEL`
@@ -107,6 +110,10 @@ impl Shell {
             files.push(item(REVEAL_LABEL, "revealFileInOS"));
             files.push(item("Reveal in Explorer View", "revealInExplorer"));
         }
+        let mut open = Vec::new();
+        if doc.preview.is_none() && is_markdown(doc.language_id) {
+            open.push(item("Open Preview", "markdown.showPreview"));
+        }
         let mut preview = Vec::new();
         if self.settings.editors.enable_preview {
             preview.push(disabled(
@@ -123,11 +130,37 @@ impl Shell {
             Direction::Down => item("Split Down", "workbench.action.splitEditor"),
             _ => item("Split Right", "workbench.action.splitEditor"),
         }];
-        let entries = entries(vec![close, save, copy, files, preview, split]);
+        let entries = entries(vec![close, save, copy, open, files, preview, split]);
         self.editors.menu_editor = Some((group, Some(id)));
         self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
     }
 
+    /// The actions of a group's active editor, beside its tabs.
+    pub(crate) fn title_actions(&self, group: GroupId) -> Vec<TitleAction> {
+        let doc = self
+            .editors
+            .group(group)
+            .and_then(|group| self.doc(*group.model.active()?));
+        let Some(doc) = doc else {
+            return Vec::new();
+        };
+        if doc.preview.is_some() {
+            return vec![TitleAction {
+                command: "markdown.showSource",
+                alt: None,
+                icon: icons::FILE_CODE,
+            }];
+        }
+        if doc.pane_in(group).is_none() && is_markdown(doc.language_id) {
+            return vec![TitleAction {
+                command: "markdown.showPreviewToSide",
+                alt: Some("markdown.showPreview"),
+                icon: icons::BOOK_OPEN,
+            }];
+        }
+        Vec::new()
+    }
+
     /// A click on the More Actions of a group.
     pub(crate) fn open_title_menu(
         &mut self,
diff --git a/crates/ui/src/editors/panes.rs b/crates/ui/src/editors/panes.rs
new file mode 100644
index 0000000..43aafcd
--- /dev/null
+++ b/crates/ui/src/editors/panes.rs
@@ -0,0 +1,119 @@
+//! What shows in place of a file's text in a tab: a preview of it. VS Code's web view and custom
+//! editors (`src/vs/workbench/contrib/webviewPanel` and `customEditor`, MIT, Copyright (c)
+//! Microsoft Corporation). The text stays behind it, with its cursor and its unsaved changes.
+
+use gpui::{
+    AnyElement, App, Context, Entity, EntityId, FocusHandle, Focusable, IntoElement, Subscription,
+    Window,
+};
+
+use super::part::{DocId, GroupId};
+use crate::files::Document;
+use crate::markdown_preview::MarkdownPreview;
+use crate::shell::Shell;
+
+/// A preview in the tab of a file, in one group.
+pub struct Pane {
+    pub group: GroupId,
+    pub content: PaneContent,
+    /// The window follows its events and its focus.
+    pub(crate) _subscriptions: Vec<Subscription>,
+}
+
+#[derive(Clone)]
+pub enum PaneContent {
+    Markdown(Entity<MarkdownPreview>),
+}
+
+impl PaneContent {
+    pub fn focus(&self, cx: &App) -> FocusHandle {
+        match self {
+            PaneContent::Markdown(preview) => preview.focus_handle(cx),
+        }
+    }
+
+    pub fn entity_id(&self) -> EntityId {
+        match self {
+            PaneContent::Markdown(preview) => preview.entity_id(),
+        }
+    }
+
+    pub fn element(&self) -> AnyElement {
+        match self {
+            PaneContent::Markdown(preview) => preview.clone().into_any_element(),
+        }
+    }
+}
+
+impl Document {
+    /// The preview that shows in a group in place of the text.
+    pub fn pane_in(&self, group: GroupId) -> Option<&PaneContent> {
+        self.panes
+            .iter()
+            .find(|pane| pane.group == group)
+            .map(|pane| &pane.content)
+    }
+
+    /// Whether it can be open in only one group: `EditorInputCapabilities.Singleton`.
+    pub fn is_singleton(&self) -> bool {
+        self.preview.is_some()
+    }
+}
+
+impl Shell {
+    /// The preview that a group shows.
+    pub fn group_pane(&self, group: GroupId) -> Option<&PaneContent> {
+        let id = *self.editors.group(group)?.model.active()?;
+        self.doc(id)?.pane_in(group)
+    }
+
+    /// The preview that the active group shows.
+    pub fn active_pane(&self) -> Option<&PaneContent> {
+        self.group_pane(self.editors.active_group)
+    }
+
+    /// The file in the active tab, when its text shows.
+    pub fn active_text_doc(&self) -> Option<&Document> {
+        self.active_doc().filter(|_| self.active_pane().is_none())
+    }
+
+    /// Follows the focus of a preview: its group becomes the active one.
+    pub(crate) fn follow_pane(
+        &self,
+        id: DocId,
+        content: &PaneContent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Subscription {
+        let entity = content.entity_id();
+        cx.on_focus_in(&content.focus(cx), window, move |shell, window, cx| {
+            let group = shell.doc(id).and_then(|doc| {
+                doc.panes
+                    .iter()
+                    .find(|pane| pane.content.entity_id() == entity)
+                    .map(|pane| pane.group)
+            });
+            if let Some(group) = group {
+                shell.group_focused(group, window, cx);
+            }
+        })
+    }
+
+    /// Whether what a file's tab shows in a group has the keyboard.
+    pub(crate) fn editor_has_focus(
+        &self,
+        id: DocId,
+        group: GroupId,
+        window: &Window,
+        cx: &App,
+    ) -> bool {
+        let Some(doc) = self.doc(id) else {
+            return false;
+        };
+        let focus = match doc.pane_in(group) {
+            Some(pane) => Some(pane.focus(cx)),
+            None => doc.view_in(group).map(|view| view.focus_handle(cx)),
+        };
+        focus.is_some_and(|focus| focus.contains_focused(window, cx))
+    }
+}
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 3400be1..c0e5d6e 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -338,10 +338,14 @@ impl Shell {
         })
     }
 
-    /// The view of a group's active editor.
+    /// The view of a group's active editor, when it shows text.
     pub fn group_view(&self, group: GroupId) -> Option<gpui::Entity<EditorView>> {
         let id = *self.editors.group(group)?.model.active()?;
-        self.doc(id)?.view_in(group).cloned()
+        let doc = self.doc(id)?;
+        if doc.pane_in(group).is_some() {
+            return None;
+        }
+        doc.view_in(group).cloned()
     }
 
     /// The view of the active editor, in the active group.
@@ -574,7 +578,12 @@ impl Shell {
             .editors
             .group(group)
             .is_some_and(|group| group.model.contains(&id));
-        if !shown {
+        // A preview is open in one group: that is where it shows.
+        let group = match self.doc(id) {
+            Some(doc) if !shown && doc.is_singleton() => doc.group,
+            _ => group,
+        };
+        if !shown && !self.doc(id).is_some_and(Document::is_singleton) {
             // Open in another group: a view of its own here, as VS Code without `revealIfOpen`.
             let pinned = focus || !self.settings.editors.enable_preview;
             self.keep_find_options(cx);
@@ -604,6 +613,16 @@ impl Shell {
         let Some(group) = self.doc(id).and_then(|doc| doc.group_of(view)) else {
             return;
         };
+        self.group_focused(group, window, cx);
+    }
+
+    /// Something in a group took the keyboard.
+    pub(crate) fn group_focused(
+        &mut self,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
         if self.editors.active_group != group {
             self.keep_find_options(cx);
             self.editors.activate_group(group);
@@ -611,7 +630,8 @@ impl Shell {
         }
     }
 
-    /// Opens an open file in a group too, in a view of its own of the same text.
+    /// Opens an open file in a group too, in a view of its own of the same text. A preview with a
+    /// tab of its own stays where it is.
     pub(crate) fn open_in_group(
         &mut self,
         group: GroupId,
@@ -620,7 +640,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        if self.doc(id).is_none() {
+        if self.doc(id).is_none_or(Document::is_singleton) {
             return;
         }
         self.add_twin(group, id, window, cx);
@@ -667,6 +687,7 @@ impl Shell {
         let Some(doc) = self.doc_mut(id) else {
             return;
         };
+        doc.panes.retain(|pane| pane.group != group);
         if let Some(at) = doc.twins.iter().position(|twin| twin.group == group) {
             doc.twins.remove(at);
         } else if doc.group == group && !doc.twins.is_empty() {
@@ -680,6 +701,7 @@ impl Shell {
     /// The active editor changed, or its file's name: the title, the explorer and the window
     /// follow.
     pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.previews_follow(window, cx);
         self.record_navigation(cx);
         if let Some(doc) = self.editors.active_editor() {
             let active = (self.editors.active_group, doc);
@@ -698,6 +720,10 @@ impl Shell {
 
     /// Gives the keyboard to the active editor, or to the window when there is none.
     pub(crate) fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if let Some(focus) = self.active_pane().map(|pane| pane.focus(cx)) {
+            window.focus(&focus, cx);
+            return;
+        }
         match self.active_view() {
             Some(view) => {
                 let focus = view.focus_handle(cx);
@@ -754,10 +780,7 @@ impl Shell {
         if was_active {
             self.keep_find_options(cx);
         }
-        let had_focus = self
-            .doc(id)
-            .and_then(|doc| doc.view_in(group))
-            .is_some_and(|view| view.focus_handle(cx).contains_focused(window, cx));
+        let had_focus = self.editor_has_focus(id, group, window, cx);
         self.remember_closed(group, id, cx);
         if let Some(model) = self.editors.group_mut(group).map(|group| &mut group.model) {
             model.close(&id);
diff --git a/crates/ui/src/explorer/menu.rs b/crates/ui/src/explorer/menu.rs
index b683c89..74d7285 100644
--- a/crates/ui/src/explorer/menu.rs
+++ b/crates/ui/src/explorer/menu.rs
@@ -15,6 +15,7 @@ use settings::PathSeparator;
 use super::{Explorer, ExplorerEvent};
 use crate::context_menu::{MenuItem, entries};
 use crate::keymap;
+use crate::previews::is_markdown_file;
 
 /// `REVEAL_IN_OS_LABEL`
 const REVEAL_LABEL: &str = if cfg!(windows) {
@@ -108,6 +109,9 @@ impl Explorer {
             navigation.push(item("New Folder...", "explorer.newFolder", true));
         }
         navigation.push(item(REVEAL_LABEL, "revealFileInOS", true));
+        if !is_folder && path.as_deref().is_some_and(is_markdown_file) {
+            navigation.push(item("Open Preview", "markdown.showPreview", true));
+        }
         if !on_root {
             cut_copy_paste.push(item("Cut", "filesExplorer.cut", true));
             cut_copy_paste.push(item("Copy", "filesExplorer.copy", true));
@@ -136,7 +140,7 @@ impl Explorer {
 
     /// What Copy Path and Reveal work on: the menu's row or rows, else the selection or the
     /// focus, else the folder.
-    fn target_paths(&self) -> Vec<PathBuf> {
+    pub(crate) fn target_paths(&self) -> Vec<PathBuf> {
         if let Some(target) = &self.menu_target {
             return target.clone();
         }
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 67cbe10..a930e75 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -71,6 +71,10 @@ pub struct Document {
     backup: Option<Task<()>>,
     /// A Search editor's inputs, above the text.
     pub search: Option<crate::search_editor::SearchEditor>,
+    /// A preview of another file, in a tab of its own. It has no text: `view` is empty.
+    pub preview: Option<crate::previews::PreviewTab>,
+    /// What shows in place of the text, by group.
+    pub panes: Vec<crate::editors::panes::Pane>,
     /// The group `view` is in.
     pub group: GroupId,
     /// Its views in other groups: the same text, with cursors of their own.
@@ -101,6 +105,10 @@ pub(crate) struct Loaded {
 }
 
 impl Loaded {
+    pub(crate) fn into_buffer(self) -> TextBuffer {
+        self.buffer
+    }
+
     /// Text that is in no file. `eol` is for text without line breaks.
     pub(crate) fn new(text: &str, eol: Eol) -> Self {
         Self {
@@ -187,6 +195,9 @@ impl Document {
                 None => crate::search_editor::editor_name(&search.query),
             };
         }
+        if let Some(preview) = &self.preview {
+            return preview.title();
+        }
         match &self.path {
             Some(path) => name(path),
             None => self
@@ -504,7 +515,9 @@ impl Shell {
         let (loaded, search) = split_search_file(path.as_deref(), loaded);
         let doc = self.document(id, path, untitled, loaded, window, cx);
         if let Some(old) = self.doc_mut(id) {
+            let panes = std::mem::take(&mut old.panes);
             *old = doc;
+            old.panes = panes;
         }
         if let Some(config) = search {
             self.attach_search_editor(id, Some(&config), window, cx);
@@ -549,6 +562,8 @@ impl Shell {
             auto_save: None,
             backup: None,
             search: None,
+            preview: None,
+            panes: Vec::new(),
             group: self.editors.active_group,
             twins: Vec::new(),
             subscriptions,
@@ -852,6 +867,10 @@ async fn save_in(
 ) -> bool {
     let start = shell.read_with(cx, |shell, cx| {
         let doc = shell.doc(id)?;
+        // A preview has nothing to save.
+        if doc.preview.is_some() {
+            return None;
+        }
         let needed =
             save_as || with.is_some() || doc.on_disk == Expected::Missing || doc.is_dirty(cx);
         needed.then(|| {
diff --git a/crates/ui/src/files/encoding_picker.rs b/crates/ui/src/files/encoding_picker.rs
index e6d2244..1f53e1e 100644
--- a/crates/ui/src/files/encoding_picker.rs
+++ b/crates/ui/src/files/encoding_picker.rs
@@ -67,7 +67,7 @@ impl Shell {
     /// `workbench.action.editor.changeEncoding`: reopen or save, then the encoding. A file that
     /// was never saved can only be saved with one.
     pub fn change_encoding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = self.active_doc() else {
+        let Some(doc) = self.active_text_doc() else {
             return;
         };
         if doc.path.is_none() {
@@ -88,7 +88,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let path = self.active_doc().and_then(|doc| doc.path.clone());
+        let path = self.active_text_doc().and_then(|doc| doc.path.clone());
         let read = path.map(|path| self.backend.read(&path));
         self.start(window, cx, async move |shell, cx| {
             let guessed = match read {
@@ -115,7 +115,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let Some(doc) = self.active_doc() else {
+        let Some(doc) = self.active_text_doc() else {
             return;
         };
         let current = doc.encoding().supported().map(|entry| entry.key);
diff --git a/crates/ui/src/files/language_picker.rs b/crates/ui/src/files/language_picker.rs
index 7037a83..81d241d 100644
--- a/crates/ui/src/files/language_picker.rs
+++ b/crates/ui/src/files/language_picker.rs
@@ -47,7 +47,7 @@ pub fn language_items(current: &str, empty: bool) -> (Vec<QuickItem>, Vec<Option
 impl Shell {
     /// `workbench.action.editor.changeLanguageMode`.
     pub fn change_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = self.active_doc() else {
+        let Some(doc) = self.active_text_doc() else {
             return;
         };
         let empty = doc.view.read(cx).editor.buffer().len_bytes() == 0;
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index d2e8d57..3734ff3 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -18,6 +18,9 @@ pub const REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0
 /// Lucide's `copy`.
 pub const COPY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>"##;
 
+/// Lucide's `file-code`, for the text of a preview.
+pub const FILE_CODE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 12.5 8 15l2 2.5"/><path d="m14 12.5 2 2.5-2 2.5"/></svg>"##;
+
 /// Lucide's `image-off`, for an image that cannot be shown.
 pub const IMAGE_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="2" x2="22" y1="2" y2="22"/><path d="M10.41 10.41a2 2 0 1 1-2.83-2.83"/><line x1="13.5" x2="6" y1="13.5" y2="21"/><line x1="18" x2="21" y1="12" y2="15"/><path d="M3.59 3.59A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59"/><path d="M21 15V5a2 2 0 0 0-2-2H9"/></svg>"##;
 
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 63391b9..b39bf43 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -27,19 +27,11 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
-#[cfg_attr(
-    not(test),
-    expect(dead_code, reason = "a later task opens the previews")
-)]
 mod markdown_preview;
 mod notifications;
 mod open_recent;
 mod panel;
 mod parts;
-#[cfg_attr(
-    not(test),
-    expect(dead_code, reason = "a later task opens the previews")
-)]
 mod pictures;
 mod previews;
 mod quick_access;
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index 95f2df0..5d2432f 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -15,15 +15,17 @@ mod tests;
 
 use std::cell::{Cell, RefCell};
 use std::collections::HashMap;
+use std::path::Path;
 use std::rc::Rc;
 
+use buffer::TextBuffer;
 use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
 use gpui::{
     App, Context, EventEmitter, FocusHandle, Focusable, Font, FontFallbacks, FontFeatures,
     FontStyle, FontWeight, IntoElement, ListAlignment, ListOffset, ListState, MouseButton, Pixels,
-    Render, Size, Window, canvas, div, list, point, prelude::*, px, rgba,
+    Render, Size, Task, Window, canvas, div, list, point, prelude::*, px, rgba,
 };
-use markdown::{Block, BlockKind, Link};
+use markdown::{Align, Block, BlockKind, Inline, Link, Style};
 use settings::MarkdownPreviewOptions;
 
 use crate::active_theme;
@@ -76,6 +78,9 @@ pub struct MarkdownPreview {
     /// `editor.wordWrap` is on: the lines of code blocks wrap.
     wrap_code: bool,
     scroll_beyond_last_line: bool,
+    /// The text it shows, and the reading of it.
+    text: Option<TextBuffer>,
+    reading: Option<Task<()>>,
     blocks: Rc<Vec<Block>>,
     pieces: Vec<Piece>,
     /// How many `<details>` come before each piece.
@@ -108,6 +113,8 @@ impl MarkdownPreview {
             code_font: editor.font.clone(),
             wrap_code: editor.word_wrap != WordWrap::Off,
             scroll_beyond_last_line: editor.scroll_beyond_last_line,
+            text: None,
+            reading: None,
             blocks: Rc::default(),
             pieces: Vec::new(),
             details_before: Vec::new(),
@@ -160,6 +167,73 @@ impl MarkdownPreview {
         cx.notify();
     }
 
+    /// Shows a text, read in the background.
+    pub fn set_text(&mut self, text: TextBuffer, cx: &mut Context<Self>) {
+        self.text = Some(text);
+        self.read_text(cx);
+    }
+
+    fn read_text(&mut self, cx: &mut Context<Self>) {
+        let Some(text) = self.text.clone() else {
+            return;
+        };
+        let options = self.options.render;
+        self.reading = Some(cx.spawn(async move |preview, cx| {
+            let blocks = cx
+                .background_spawn(async move { markdown::parse(&text.text(), &options) })
+                .await;
+            // Fails only when the preview is gone.
+            let _ = preview.update(cx, |preview, cx| {
+                preview.reading = None;
+                preview.set_blocks(blocks, cx);
+            });
+        }));
+    }
+
+    /// `renderFileNotFoundDocument`
+    pub fn not_found(&mut self, path: &Path, cx: &mut Context<Self>) {
+        let name = path.file_name().unwrap_or(path.as_os_str());
+        let message = format!("{} cannot be found", name.to_string_lossy());
+        self.text = None;
+        self.reading = None;
+        let block = Block {
+            line: None,
+            ids: Vec::new(),
+            align: Align::Left,
+            kind: BlockKind::Text(vec![Inline::Text(message, Style::default())]),
+        };
+        self.set_blocks(vec![block], cx);
+    }
+
+    /// The settings changed.
+    pub fn set_options(
+        &mut self,
+        options: &MarkdownPreviewOptions,
+        editor: &EditorOptions,
+        cx: &mut Context<Self>,
+    ) {
+        let read = options.render != self.options.render;
+        self.options = options.clone();
+        self.code_font = editor.font.clone();
+        self.wrap_code = editor.word_wrap != WordWrap::Off;
+        self.scroll_beyond_last_line = editor.scroll_beyond_last_line;
+        self.fonts = None;
+        self.columns.borrow_mut().clear();
+        self.list.remeasure();
+        if read {
+            self.read_text(cx);
+        }
+        cx.notify();
+    }
+
+    pub fn scroll_to_top(&mut self, cx: &mut Context<Self>) {
+        self.list.scroll_to(ListOffset {
+            item_ix: 0,
+            offset_in_item: px(0.0),
+        });
+        cx.notify();
+    }
+
     /// Opens or closes a `<details>`, the `ordinal`th of the document.
     fn toggle_details(&mut self, ordinal: usize, cx: &mut Context<Self>) {
         let blocks = Rc::make_mut(&mut self.blocks);
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 87c2771..e0473db 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -1,2 +1,387 @@
+//! Markdown previews in tabs, as VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/preview/previewManager.ts` and `preview.ts` keep
+//! them, with the commands of `src/commands` (MIT, Copyright (c) Microsoft Corporation). A
+//! preview follows the Markdown file that is edited last; a group has at most one of those.
+
+use std::path::{Path, PathBuf};
+
+use gpui::{AppContext, Context, Entity, Window};
+use state::Resource;
+
+use crate::editors::group_model::OpenOptions;
+use crate::editors::panes::{Pane, PaneContent};
+use crate::editors::part::{DocId, GroupId};
+use crate::file_icons;
+use crate::files::{Document, Loaded, load, open};
+use crate::markdown_preview::{MarkdownPreview, PreviewEvent};
+use crate::shell::Shell;
+use buffer::Eol;
+
+/// A Markdown preview with a tab of its own: VS Code's `DynamicMarkdownPreview`.
+#[derive(Debug, Clone, PartialEq)]
+pub struct PreviewTab {
+    /// The file it shows, open or not.
+    pub source: Resource,
+    /// Whether it stays at its file when another one is edited.
+    pub locked: bool,
+    /// The group its file was in when it opened: where the file opens again.
+    pub source_group: GroupId,
+}
+
+impl PreviewTab {
+    /// `#getPreviewTitle`
+    pub fn title(&self) -> String {
+        let name = match &self.source {
+            Resource::File(path) => path
+                .file_name()
+                .map(|name| name.to_string_lossy().into_owned())
+                .unwrap_or_default(),
+            Resource::Untitled(name) => name.clone(),
+        };
+        if self.locked {
+            format!("[Preview] {name}")
+        } else {
+            format!("Preview {name}")
+        }
+    }
+}
+
+/// `markdownLanguageIds`
+pub fn is_markdown(language_id: &str) -> bool {
+    matches!(
+        language_id,
+        "markdown" | "prompt" | "instructions" | "chatagent" | "skill"
+    )
+}
+
+/// Whether a file is Markdown, by its name.
+pub fn is_markdown_file(path: &Path) -> bool {
+    is_markdown(file_icons::language_id(path, None))
+}
+
+impl Shell {
+    /// `markdown.showPreview`
+    pub fn show_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.preview_of_editor(false, false, window, cx);
+    }
+
+    /// `markdown.showPreviewToSide`
+    pub fn show_preview_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.preview_of_editor(true, false, window, cx);
+    }
+
+    /// `showPreview` of the file a command works on. In a preview it shows the file.
+    fn preview_of_editor(
+        &mut self,
+        beside: bool,
+        locked: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        if doc.pane_in(group).is_some() {
+            self.show_source(window, cx);
+            return;
+        }
+        let source = doc.resource();
+        if self.editors.active_group != group {
+            self.focus_group(group, window, cx);
+        }
+        self.open_preview(source, beside, locked, window, cx);
+    }
+
+    /// `markdown.showPreview` on files chosen in the explorer.
+    pub(crate) fn preview_files(
+        &mut self,
+        paths: Vec<PathBuf>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        for path in paths {
+            self.open_preview(Resource::File(path), false, false, window, cx);
+        }
+    }
+
+    /// `openDynamicPreview`: the preview that the group has, or a new one.
+    fn open_preview(
+        &mut self,
+        source: Resource,
+        beside: bool,
+        locked: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let source_group = self.editors.active_group;
+        let group = if beside {
+            self.side_group()
+        } else {
+            source_group
+        };
+        let tab = PreviewTab {
+            source: source.clone(),
+            locked,
+            source_group,
+        };
+        let id = match self.matching_preview(group, &tab, None) {
+            Some(id) => id,
+            None => self.new_preview(group, tab, window, cx),
+        };
+        self.activate_editor_in(group, id, true, window, cx);
+        self.update_preview(id, source, window, cx);
+    }
+
+    /// `matchesResource`: the preview of a group that shows this too, or that would once it
+    /// follows. Not `except`.
+    pub(crate) fn matching_preview(
+        &self,
+        group: GroupId,
+        tab: &PreviewTab,
+        except: Option<DocId>,
+    ) -> Option<DocId> {
+        self.documents
+            .iter()
+            .filter(|doc| doc.group == group && Some(doc.id) != except)
+            .find(|doc| {
+                doc.preview.as_ref().is_some_and(|other| {
+                    other.locked == tab.locked && (!tab.locked || other.source == tab.source)
+                })
+            })
+            .map(|doc| doc.id)
+    }
+
+    /// A preview in a new tab of a group.
+    pub(crate) fn new_preview(
+        &mut self,
+        group: GroupId,
+        tab: PreviewTab,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> DocId {
+        let source = tab.source.clone();
+        // The text behind it stays empty.
+        let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
+        let pane = self.markdown_pane(id, group, window, cx);
+        let PaneContent::Markdown(preview) = pane.content.clone();
+        if let Some(doc) = self.doc_mut(id) {
+            // Not a file that was never saved: it takes none of their names.
+            doc.untitled = String::new();
+            doc.group = group;
+            doc.preview = Some(tab);
+            doc.panes.push(pane);
+        }
+        if let Some(group) = self.editors.group_mut(group) {
+            group.model.open(
+                id,
+                OpenOptions {
+                    pinned: true,
+                    active: true,
+                    ..OpenOptions::default()
+                },
+            );
+        }
+        self.feed_preview(&preview, &source, window, cx);
+        id
+    }
+
+    /// A Markdown preview for a file's tab.
+    pub(crate) fn markdown_pane(
+        &mut self,
+        id: DocId,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> Pane {
+        let options = self.settings.markdown_preview.clone();
+        let editor = self.settings.editor.clone();
+        let preview = cx.new(|cx| MarkdownPreview::new(options, &editor, cx));
+        let events = cx.subscribe_in(&preview, window, |shell, preview, event, window, cx| {
+            shell.preview_event(preview, event, window, cx);
+        });
+        let content = PaneContent::Markdown(preview);
+        let focus = self.follow_pane(id, &content, window, cx);
+        Pane {
+            group,
+            content,
+            _subscriptions: vec![events, focus],
+        }
+    }
+
+    fn preview_event(
+        &mut self,
+        _preview: &Entity<MarkdownPreview>,
+        event: &PreviewEvent,
+        _window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        match event {
+            PreviewEvent::OpenLink(href) => {
+                if href.starts_with("https:") || href.starts_with("http:") {
+                    cx.open_url(href);
+                }
+            }
+        }
+    }
+
+    /// `update`: the preview shows this file from now on.
+    pub(crate) fn update_preview(
+        &mut self,
+        id: DocId,
+        source: Resource,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        let Some(tab) = &mut doc.preview else {
+            return;
+        };
+        if tab.source == source {
+            return;
+        }
+        tab.source = source.clone();
+        let Some(PaneContent::Markdown(preview)) = doc.pane_in(doc.group).cloned() else {
+            return;
+        };
+        preview.update(cx, |preview, cx| preview.scroll_to_top(cx));
+        self.feed_preview(&preview, &source, window, cx);
+        self.update_title(window, cx);
+        cx.notify();
+    }
+
+    /// The open file with this name.
+    pub(crate) fn doc_of(&self, source: &Resource) -> Option<&Document> {
+        self.documents
+            .iter()
+            .find(|doc| doc.preview.is_none() && doc.resource() == *source)
+    }
+
+    /// Gives a preview its text: that of the open file, with its unsaved changes, or what is on
+    /// disk.
+    pub(crate) fn feed_preview(
+        &mut self,
+        preview: &Entity<MarkdownPreview>,
+        source: &Resource,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let root = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.clone());
+        let path = match source {
+            Resource::File(path) => Some(path.clone()),
+            Resource::Untitled(_) => None,
+        };
+        let text = self
+            .doc_of(source)
+            .map(|doc| doc.view.read(cx).editor.buffer().clone());
+        preview.update(cx, |preview, cx| {
+            preview.set_document(path.clone(), root, cx);
+            if let Some(text) = text.clone() {
+                preview.set_text(text, cx);
+            }
+        });
+        let (None, Some(path)) = (text, path) else {
+            return;
+        };
+        let weak = preview.downgrade();
+        cx.spawn_in(window, async move |shell, cx| {
+            let loaded = load(&shell, &path, false, cx).await;
+            // Fails only when the preview is gone.
+            let _ = weak.update(cx, |preview, cx| match loaded {
+                Ok(loaded) => preview.set_text(loaded.into_buffer(), cx),
+                Err(_) => preview.not_found(&path, cx),
+            });
+        })
+        .detach();
+    }
+
+    /// A Markdown file got the keyboard: the previews that follow show it.
+    pub(crate) fn previews_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let source = match self.active_text_doc() {
+            Some(doc) if is_markdown(doc.language_id) => doc.resource(),
+            _ => return,
+        };
+        let following: Vec<DocId> = self
+            .documents
+            .iter()
+            .filter(|doc| {
+                doc.preview
+                    .as_ref()
+                    .is_some_and(|tab| !tab.locked && tab.source != source)
+            })
+            .map(|doc| doc.id)
+            .collect();
+        for id in following {
+            self.update_preview(id, source.clone(), window, cx);
+        }
+    }
+
+    /// The previews in the group of this one that show the same: they close, as after a move.
+    pub(crate) fn close_redundant_previews(
+        &mut self,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        let (group, Some(tab)) = (doc.group, doc.preview.clone()) else {
+            return;
+        };
+        while let Some(other) = self.matching_preview(group, &tab, Some(id)) {
+            self.remove_from_group(group, other, window, cx);
+        }
+    }
+
+    /// `markdown.showSource`: the file of the active preview, in the group it was in.
+    pub fn show_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        let (source, group) = match &doc.preview {
+            Some(tab) => (tab.source.clone(), tab.source_group),
+            None if doc.pane_in(group).is_some() => (doc.resource(), group),
+            None => return,
+        };
+        self.open_source(&source, group, window, cx);
+    }
+
+    /// Shows the text of a file in a group, or in the active one when that is gone.
+    pub(crate) fn open_source(
+        &mut self,
+        source: &Resource,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let group = if self.editors.group(group).is_some() {
+            group
+        } else {
+            self.editors.active_group
+        };
+        if let Some(id) = self.doc_of(source).map(|doc| doc.id) {
+            self.activate_editor_in(group, id, true, window, cx);
+            return;
+        }
+        if let Resource::File(path) = source.clone() {
+            self.focus_group(group, window, cx);
+            self.start(window, cx, async move |shell, cx| {
+                open(&shell, path, false, cx).await;
+            });
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index acdd5ef..00a4c52 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -435,6 +435,12 @@ impl Shell {
         if self.active_doc().is_some() {
             context.add("editorIsOpen");
         }
+        if let Some(doc) = self.active_doc() {
+            context.set("resourceLangId", doc.language_id);
+            if doc.preview.is_some() {
+                context.set("activeWebviewPanelId", "markdown.preview");
+            }
+        }
         if self.active_editor_is_pinned() {
             context.add("activeEditorIsPinned");
         }
diff --git a/crates/ui/src/status_pickers.rs b/crates/ui/src/status_pickers.rs
index f8d99a0..af2f931 100644
--- a/crates/ui/src/status_pickers.rs
+++ b/crates/ui/src/status_pickers.rs
@@ -39,7 +39,7 @@ pub fn tab_size_items(configured: usize, current: usize) -> Vec<QuickItem> {
 impl Shell {
     /// `workbench.action.editor.changeEOL`: LF or CRLF, the text's own first.
     pub fn change_eol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let Some(doc) = self.active_doc() else {
+        let Some(doc) = self.active_text_doc() else {
             return;
         };
         let active = match doc.view.read(cx).editor.buffer().eol() {
@@ -59,7 +59,7 @@ impl Shell {
 
     /// `changeEditorIndentation`: what to change about the indentation.
     pub fn change_indentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        if self.active_doc().is_none() {
+        if self.active_text_doc().is_none() {
             return;
         }
         let items = INDENTATION_ACTIONS
diff --git a/crates/ui/src/tab_bar.rs b/crates/ui/src/tab_bar.rs
index f4bb09d..9f0df5b 100644
--- a/crates/ui/src/tab_bar.rs
+++ b/crates/ui/src/tab_bar.rs
@@ -79,6 +79,17 @@ pub struct TabInfo<'a> {
     /// Another program deleted the file: the name is struck through in `list.errorForeground`,
     /// VS Code's decoration of an orphaned file (`textFileService.ts`).
     pub deleted: bool,
+    /// The icon of a preview, in place of the file's.
+    pub icon: Option<&'static str>,
+}
+
+/// An action of the group's active editor, before Split Editor: `navigation` of
+/// `MenuId.EditorTitle`.
+pub struct TitleAction {
+    pub command: &'static str,
+    /// What a click with Alt runs.
+    pub alt: Option<&'static str>,
+    pub icon: &'static str,
 }
 
 impl TabInfo<'_> {
@@ -105,6 +116,7 @@ pub struct TabBar<'a> {
     pub tabs: Vec<TabInfo<'a>>,
     pub options: &'a EditorPartOptions,
     pub hover: TabHover,
+    pub actions: Vec<TitleAction>,
     pub scroll: &'a ScrollHandle,
     /// Where a dragged tab would go among these tabs.
     pub drop: Option<usize>,
@@ -221,6 +233,16 @@ pub fn tab_bar(
         .flex_row()
         .items_center()
         .gap(px(EDITOR_ACTIONS_GAP))
+        .children(bar.actions.into_iter().map(|title| {
+            let selector = format!("editor-action-{}-{group}", title.command);
+            action(title.command, selector, title.icon).on_click(cx.listener(
+                move |shell, event: &gpui::ClickEvent, window, cx| {
+                    let alt = title.alt.filter(|_| event.modifiers().alt);
+                    shell.focus_group(group, window, cx);
+                    shell.run(alt.unwrap_or(title.command), window, cx);
+                },
+            ))
+        }))
         .child(
             action(
                 "editor-actions-split",
@@ -297,8 +319,15 @@ fn tab(
     let icon = options
         .show_icons
         .then(|| {
+            if let Some(icon) = tab.icon {
+                let icon = svg()
+                    .data(icon.as_bytes())
+                    .size(px(ACTION_ICON))
+                    .text_color(rgba(fg));
+                return Some(icon.into_any_element());
+            }
             let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
-            file_icons::icon(&item, window, cx)
+            file_icons::icon(&item, window, cx).map(IntoElement::into_any_element)
         })
         .flatten()
         .map(|icon| {
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 5de202a..b7aedd4 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -15,6 +15,7 @@ use gpui::{Context, Window, prelude::*};
 use settings::{AutoSave, Settings, Value, set_setting, user_rules};
 
 use crate::active_theme;
+use crate::editors::panes::PaneContent;
 use crate::file_icons;
 use crate::files::{Document, open, save_doc};
 use crate::keymap;
@@ -201,6 +202,12 @@ impl Shell {
             let options = options.clone();
             view.update(cx, |view, cx| view.set_options(options, cx));
         }
+        for pane in self.documents.iter().flat_map(|doc| &doc.panes) {
+            let PaneContent::Markdown(preview) = &pane.content;
+            preview.update(cx, |preview, cx| {
+                preview.set_options(&settings.markdown_preview, &settings.editor, cx)
+            });
+        }
         self.editors
             .set_options(crate::editors::part::model_options(&settings));
         self.explorer
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 8f42db9..52d34f9 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -340,7 +340,10 @@ impl Shell {
                 (MenuOwner::Explorer, MenuEvent::Picked(command)) => {
                     window.focus(&explorer.focus_handle(cx), cx);
                     let ran = explorer.update(cx, |explorer, cx| explorer.run(command, window, cx));
-                    if !ran {
+                    if *command == "markdown.showPreview" {
+                        let paths = explorer.read(cx).target_paths();
+                        shell.preview_files(paths, window, cx);
+                    } else if !ran {
                         shell.run(command, window, cx);
                     }
                 }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): Markdown previews in tabs, beside their text
```

### Task 8: A preview follows edits and scrolls with the text

Commits on `wip/p26-plan`: `999c176` (tests) and `e563f4d` (feat(ui): the Markdown preview follows edits and scrolls with the text).

The text goes to its preview 300 ms after the last edit, and only the pieces that changed are drawn again (`same`). The top line of one side scrolls the other, by fractions of a line; the block with the cursor has a bar; a double click goes to the line in the text; files that change on disk, and images, are read again; a renamed file keeps its preview.

**Files:**
- Create: `crates/markdown/src/same.rs`, `crates/ui/src/markdown_preview/sync.rs`
- Modify: `crates/markdown/src/lib.rs`, `crates/ui/src/editor_view.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/files.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/blocks.rs`, `crates/ui/src/markdown_preview/images.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/markdown/src/same.rs`, `crates/markdown/src/lib.rs`, `crates/ui/src/editors/tests.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 2's `Drawn`, `line_at`, `offset_of`; Task 7's `Shell` methods and `Pane`.
- Produces: `Block::same(&self, &Block) -> bool` in `crates/markdown/src/same.rs`; in `markdown_preview/sync.rs`: `Sync`, `MarkdownPreview::reveal_line(line: f64, cx)`, `select_line()`, `top_line()`, `user_scrolls()`; `MarkdownPreview::refresh()`, `file_changed()`; `PreviewEvent::{Scrolled(f64), DoubleClicked(usize)}`; in `previews.rs`: `Document::preview_source()`, `EditorView::visible_line()`, `scroll_line_to_top()`, `Shell::sync_previews()`, `preview_files_changed()`, `previews_moved()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
index 51c04da..f92f06c 100644
--- a/crates/markdown/src/lib.rs
+++ b/crates/markdown/src/lib.rs
@@ -7,6 +7,7 @@ mod front_matter;
 mod html;
 mod lines;
 mod render;
+mod same;
 mod slug;
 
 pub use html::{
diff --git a/crates/markdown/src/same.rs b/crates/markdown/src/same.rs
new file mode 100644
index 0000000..c58e37b
--- /dev/null
+++ b/crates/markdown/src/same.rs
@@ -0,0 +1,41 @@
+#[cfg(test)]
+mod tests {
+    use crate::{Block, Options, parse};
+
+    fn one(text: &str) -> Block {
+        parse(text, &Options::default()).remove(0)
+    }
+
+    // `previewNodeEquality.test.ts`
+
+    #[test]
+    fn detects_text_moving_around_otherwise_identical_inline_elements() {
+        let same = |left: &str, right: &str| one(left).same(&one(right));
+        let link = "[hello](https://example.com)";
+        assert!(!same(&format!("hello {link}"), &format!("{link} hello")));
+        assert!(!same("hello **hello**", "**hello** hello"));
+        assert!(!same("*a*", "*b*"));
+        // The same block, two lines further down.
+        let moved = parse(&format!("x\n\nhello {link}"), &Options::default()).remove(1);
+        let first = one(&format!("hello {link}"));
+        assert_ne!(first.line, moved.line);
+        assert!(first.same(&moved));
+        assert!(same(
+            "<details open><summary>Summary</summary></details>",
+            "<details><summary>Summary</summary></details>"
+        ));
+    }
+
+    // Our own.
+
+    #[test]
+    fn what_is_in_lists_quotes_and_tables_counts() {
+        let same = |left: &str, right: &str| one(left).same(&one(right));
+        assert!(same("- a\n- b\n", "- a\n- b\n"));
+        assert!(!same("- a\n- b\n", "- a\n- c\n"));
+        assert!(!same("1. a\n", "2. a\n"));
+        assert!(!same("> a\n", "> b\n"));
+        assert!(!same("|a|\n|-|\n|1|\n", "|a|\n|-|\n|2|\n"));
+        assert!(!same("```js\na\n```", "```ts\na\n```"));
+    }
+}
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index aa5e833..35433a8 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -325,7 +325,7 @@ fn close_saved_and_close_all_in_the_group(cx: &mut TestAppContext) {
 }
 
 /// The user's `settings.json`, before the window starts.
-fn user_settings(setup: &Setup, json: &str) {
+pub(crate) fn user_settings(setup: &Setup, json: &str) {
     fs::create_dir_all(setup.user.path().join("User")).unwrap();
     fs::write(setup.user.path().join("User/settings.json"), json).unwrap();
 }
diff --git a/crates/ui/src/markdown_preview/tests.rs b/crates/ui/src/markdown_preview/tests.rs
index 7c30316..77358c0 100644
--- a/crates/ui/src/markdown_preview/tests.rs
+++ b/crates/ui/src/markdown_preview/tests.rs
@@ -1,6 +1,6 @@
 use gpui::{
-    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
-    point, px, size,
+    Bounds, Entity, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
+    VisualTestContext, point, px, size,
 };
 
 use super::*;
@@ -353,3 +353,182 @@ fn the_button_in_a_code_block_copies_it(cx: &mut TestAppContext) {
     cx.run_until_parked();
     assert!(!shows(cx));
 }
+
+/// Sixty paragraphs, two lines each: `p0` on line 0, `p1` on line 2, and so on.
+fn paragraphs(count: usize) -> String {
+    (0..count).map(|n| format!("p{n}\n\n")).collect()
+}
+
+/// With the settings that are off at first.
+fn show_with_all<'a>(
+    text: &str,
+    cx: &'a mut TestAppContext,
+) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
+    let options = MarkdownPreviewOptions {
+        mark_editor_selection: true,
+        double_click_to_switch_to_editor: true,
+        ..MarkdownPreviewOptions::default()
+    };
+    show_with(text, options, cx)
+}
+
+/// The events of a preview, as they come.
+fn events(
+    preview: &Entity<MarkdownPreview>,
+    cx: &mut VisualTestContext,
+) -> Rc<RefCell<Vec<PreviewEvent>>> {
+    let events: Rc<RefCell<Vec<PreviewEvent>>> = Rc::default();
+    let heard = events.clone();
+    cx.update(|_, cx| {
+        cx.subscribe(preview, move |_, event: &PreviewEvent, _| {
+            heard.borrow_mut().push(event.clone());
+        })
+        .detach();
+    });
+    events
+}
+
+fn reveal(preview: &Entity<MarkdownPreview>, line: f64, cx: &mut VisualTestContext) {
+    preview.update(cx, |preview, cx| preview.reveal_line(line, cx));
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn a_line_of_the_text_shows_at_the_top(cx: &mut TestAppContext) {
+    let (preview, cx) = show(&paragraphs(60), cx);
+    reveal(&preview, 40.0, cx);
+    assert!(near(top(cx, "markdown-text-p20"), 0.0));
+    // Between two parts: at that part of the space between them.
+    reveal(&preview, 41.0, cx);
+    assert!(near(top(cx, "markdown-text-p21"), 8.0));
+    // The way back is the same line.
+    let line = preview.read_with(cx, |preview, _| preview.top_line().unwrap());
+    assert!((40.0..42.0).contains(&line), "{line}");
+    // At the top is the space above the text too.
+    reveal(&preview, 0.0, cx);
+    assert!(near(top(cx, "markdown-text-p0"), 14.0));
+
+    // `markdown.preview.scrollPreviewWithEditor`
+    let options = MarkdownPreviewOptions {
+        scroll_preview_with_editor: false,
+        ..MarkdownPreviewOptions::default()
+    };
+    preview.update(cx, |preview, cx| {
+        preview.set_options(&options, &EditorOptions::default(), cx);
+    });
+    reveal(&preview, 40.0, cx);
+    assert!(near(top(cx, "markdown-text-p0"), 14.0));
+}
+
+#[gpui::test]
+fn a_line_in_a_block_that_was_not_drawn_yet_shows_exactly(cx: &mut TestAppContext) {
+    let code: String = (0..40).map(|n| format!("c{n}\n")).collect();
+    // The fence is on line 80, and the last line of its text on line 120.
+    let text = format!(
+        "{}```\n{code}```\n\n> one\n>\n> two\n\nend\n\n{}",
+        paragraphs(40),
+        paragraphs(40)
+    );
+    let (preview, cx) = show(&text, cx);
+    reveal(&preview, 100.0, cx);
+    let block = bounds(cx, "markdown-code");
+    let height = block.size.height.as_f32() - 32.0;
+    assert!(
+        near(block.top().as_f32() + 16.0, -height / 2.0),
+        "{block:?}"
+    );
+    // The second paragraph of the quote, on line 125.
+    reveal(&preview, 0.0, cx);
+    reveal(&preview, 125.0, cx);
+    assert!(near(top(cx, "markdown-text-two"), 0.0));
+}
+
+#[gpui::test]
+fn only_the_user_scrolls_the_text(cx: &mut TestAppContext) {
+    let (preview, cx) = show(&paragraphs(60), cx);
+    let events = events(&preview, cx);
+    reveal(&preview, 20.0, cx);
+    assert_eq!(*events.borrow(), []);
+    // One paragraph and its space is 38.4 px: two lines.
+    cx.simulate_event(ScrollEvent {
+        position: point(px(400.0), px(300.0)),
+        delta: ScrollDelta::Pixels(point(px(0.0), px(-38.4))),
+        ..ScrollEvent::default()
+    });
+    cx.run_until_parked();
+    let line = match events.borrow().as_slice() {
+        [PreviewEvent::Scrolled(line)] => *line,
+        events => panic!("{events:?}"),
+    };
+    assert!((21.9..22.2).contains(&line), "{line}");
+    let focus = preview.read_with(cx, |preview, _| preview.focus.clone());
+    cx.update(|window, cx| window.focus(&focus, cx));
+    cx.simulate_keystrokes("home");
+    cx.run_until_parked();
+    assert_eq!(events.borrow().last(), Some(&PreviewEvent::Scrolled(0.0)));
+}
+
+#[gpui::test]
+fn a_double_click_tells_the_line_unless_it_is_on_a_link(cx: &mut TestAppContext) {
+    let (preview, cx) = show_with_all("one\n\ntwo\n\n[three](x)\n\nfour\n", cx);
+    let events = events(&preview, cx);
+    let double_click = |cx: &mut VisualTestContext, at: Point<Pixels>| {
+        cx.simulate_mouse_move(at, None, Modifiers::none());
+        cx.simulate_event(gpui::MouseDownEvent {
+            position: at,
+            click_count: 2,
+            button: MouseButton::Left,
+            ..gpui::MouseDownEvent::default()
+        });
+        cx.run_until_parked();
+    };
+    let two = bounds(cx, "markdown-text-two").center();
+    double_click(cx, two);
+    assert_eq!(*events.borrow(), [PreviewEvent::DoubleClicked(2)]);
+    let link = bounds(cx, "markdown-text-three");
+    double_click(cx, point(link.left() + px(4.0), link.center().y));
+    assert_eq!(events.borrow().len(), 1);
+}
+
+#[gpui::test]
+fn the_block_with_the_cursor_has_a_bar(cx: &mut TestAppContext) {
+    let (preview, cx) = show_with_all("one\n\n- a\n- b\n\n| t |\n|---|\n| c |\n", cx);
+    let select = |line: usize, cx: &mut VisualTestContext| {
+        preview.update(cx, |preview, cx| preview.select_line(Some(line), cx));
+        cx.run_until_parked();
+    };
+    select(0, cx);
+    let bar = bounds(cx, "markdown-active-0");
+    let text = bounds(cx, "markdown-text-one");
+    assert_eq!(bar.left(), text.left() - px(12.0));
+    assert_eq!(bar.size, size(px(3.0), text.size.height));
+    // An empty line belongs to the block before it. An item's bar is left of its bullet.
+    select(3, cx);
+    assert!(cx.debug_bounds("markdown-active-0").is_none());
+    let bar = bounds(cx, "markdown-active-3");
+    assert_eq!(bar.left(), bounds(cx, "markdown-text-b").left() - px(30.0));
+    // A row of a table has none.
+    select(7, cx);
+    assert!(cx.debug_bounds("markdown-active-3").is_none());
+    assert!(cx.debug_bounds("markdown-active-7").is_none());
+}
+
+#[gpui::test]
+fn an_edit_leaves_what_is_on_the_screen_where_it_is(cx: &mut TestAppContext) {
+    let (preview, cx) = show(&paragraphs(60), cx);
+    reveal(&preview, 40.0, cx);
+    let before = top(cx, "markdown-text-p22");
+    // Three paragraphs more at the top of the document.
+    let text = format!("a\n\nb\n\nc\n\n{}", paragraphs(60));
+    let blocks = markdown::parse(&text, &markdown::Options::default());
+    preview.update(cx, |preview, cx| preview.set_blocks(blocks, cx));
+    cx.run_until_parked();
+    assert_eq!(top(cx, "markdown-text-p22"), before);
+    // The whole page is as high as if it were new.
+    let max = |preview: &Entity<MarkdownPreview>, cx: &mut VisualTestContext| {
+        preview.read_with(cx, |preview, _| preview.list.max_offset_for_scrollbar().y)
+    };
+    let changed = max(&preview, cx);
+    let (fresh, cx) = show(&text, cx);
+    assert_eq!(changed, max(&fresh, cx));
+}
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 1a6180e..2f72993 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -1,11 +1,12 @@
 //! Previews in tabs, through the window as the user works it.
 
 use std::fs;
+use std::time::Duration;
 
 use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
 
 use super::*;
-use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs};
+use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs, user_settings};
 
 /// The project of the editors' tests with two Markdown files.
 fn markdown_setup() -> Setup {
@@ -233,3 +234,163 @@ fn the_menu_of_a_markdown_tab_opens_its_preview(cx: &mut TestAppContext) {
         ["README.md", "a.txt", "Preview README.md"]
     );
 }
+
+/// A Markdown file of a hundred paragraphs, `p0` on line 0, `p1` on line 2 and so on.
+fn long(setup: &Setup) {
+    let text: String = (0..100).map(|n| format!("p{n}\n\n")).collect();
+    fs::write(setup.path("long.md"), text).unwrap();
+}
+
+fn near(a: f32, b: f32) -> bool {
+    (a - b).abs() <= 1.0
+}
+
+fn top(cx: &mut VisualTestContext, name: &'static str) -> f32 {
+    cx.debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"))
+        .top()
+        .as_f32()
+}
+
+/// The view of the first group.
+fn first_view(shell: &Entity<Shell>, cx: &VisualTestContext) -> Entity<EditorView> {
+    shell.read_with(cx, |shell, _| {
+        let group = shell.group_ids()[0];
+        shell.group_view(group).unwrap()
+    })
+}
+
+fn visible_line(shell: &Entity<Shell>, cx: &VisualTestContext) -> f64 {
+    first_view(shell, cx).read_with(cx, |view, _| view.visible_line().unwrap())
+}
+
+fn scroll_text(shell: &Entity<Shell>, line: f64, cx: &mut VisualTestContext) {
+    first_view(shell, cx).update(cx, |view, cx| view.show_line_at_top(line, cx));
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn a_preview_shows_an_edit_a_moment_later(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    cx.simulate_keystrokes("ctrl-end");
+    cx.simulate_input("more");
+    cx.run_until_parked();
+    assert!(!shows(cx, "markdown-text-more"));
+    // From the first edit on, not from the last.
+    cx.executor().advance_clock(Duration::from_millis(200));
+    cx.simulate_input("!");
+    cx.executor().advance_clock(Duration::from_millis(100));
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-text-text more!"));
+}
+
+#[gpui::test]
+fn the_text_and_its_preview_scroll_together(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    long(&setup);
+    let (shell, cx) = start(cx, &setup, &["long.md"]);
+    scroll_text(&shell, 60.0, cx);
+    // It opens where the text is.
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    let page = top(cx, "markdown-preview");
+    assert!(near(top(cx, "markdown-text-p30"), page));
+    // The text scrolls the preview.
+    scroll_text(&shell, 100.0, cx);
+    assert!(near(top(cx, "markdown-text-p50"), page));
+    // The preview scrolls the text, which does not scroll the preview back.
+    cx.simulate_keystrokes("pagedown");
+    cx.run_until_parked();
+    let line = visible_line(&shell, cx);
+    assert!((110.0..140.0).contains(&line), "{line}");
+    let before = top(cx, "markdown-text-p70");
+    first_view(&shell, cx).update(cx, |_, cx| cx.notify());
+    cx.run_until_parked();
+    assert_eq!(top(cx, "markdown-text-p70"), before);
+}
+
+#[gpui::test]
+fn a_double_click_goes_to_the_line_in_the_text(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    user_settings(
+        &setup,
+        r#"{ "markdown.preview.doubleClickToSwitchToEditor": true }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    let double_click = |cx: &mut VisualTestContext| {
+        let at = cx.debug_bounds("markdown-text-text").unwrap().center();
+        cx.simulate_event(gpui::MouseDownEvent {
+            position: at,
+            click_count: 2,
+            button: MouseButton::Left,
+            ..gpui::MouseDownEvent::default()
+        });
+        cx.run_until_parked();
+    };
+    let cursor = |cx: &mut VisualTestContext| {
+        shell.read_with(cx, |shell, cx| {
+            assert_eq!(shell.active_doc().unwrap().name(), "README.md");
+            let view = shell.active_view().unwrap();
+            view.read(cx).editor.selections()[0].head
+        })
+    };
+    double_click(cx);
+    assert_eq!(cursor(cx), Position::new(3, 1));
+    // The same when the file was closed.
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    double_click(cx);
+    assert_eq!(cursor(cx), Position::new(3, 1));
+}
+
+#[gpui::test]
+fn the_cursor_marks_its_block_in_the_preview(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    user_settings(
+        &setup,
+        r#"{ "markdown.preview.markEditorSelection": true }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-active-0"));
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    cx.simulate_keystrokes("down down");
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-active-2"));
+    assert!(!shows(cx, "markdown-active-0"));
+}
+
+#[gpui::test]
+fn a_preview_follows_a_file_that_is_renamed(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    let (from, to) = (setup.path("README.md"), setup.path("NEW.md"));
+    fs::rename(&from, &to).unwrap();
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx));
+    });
+    cx.run_until_parked();
+    assert_eq!(groups(&shell, cx), [vec!["NEW.md"], vec!["Preview NEW.md"]]);
+    // Not open, and changed by another program.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    fs::write(&to, "changed\n").unwrap();
+    let change = FileChange {
+        path: to,
+        kind: backend::ChangeKind::Updated,
+    };
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| shell.files_changed(&[change], window, cx));
+    });
+    cx.executor().advance_clock(Duration::from_millis(300));
+    cx.run_until_parked();
+    assert!(shows(cx, "markdown-text-changed"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p markdown -p ui --lib -- same markdown_preview previews`.
Expect: does not compile: "no method named `same` found for struct `html::Block`"; `ui`, which needs `reveal_line` and `select_line`, does not get that far.

Commit the tests alone:

```text
test(ui): the Markdown preview follows edits and scrolls with the text
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/markdown/src/same.rs b/crates/markdown/src/same.rs
index c58e37b..e4a8483 100644
--- a/crates/markdown/src/same.rs
+++ b/crates/markdown/src/same.rs
@@ -1,3 +1,60 @@
+//! Whether two parts of a document show the same, wherever they are in it: an edit draws only what
+//! it changed. VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/util/previewNodeEquality.ts` (MIT, Copyright (c)
+//! Microsoft Corporation).
+
+use crate::{Block, BlockKind, Item};
+
+impl Block {
+    /// `areNodesEqual`: the lines do not count, nor whether the user opened a `<details>`.
+    pub fn same(&self, other: &Block) -> bool {
+        self.ids == other.ids && self.align == other.align && same_kind(&self.kind, &other.kind)
+    }
+}
+
+impl Item {
+    /// The same for an item of a list.
+    pub fn same(&self, other: &Item) -> bool {
+        all_same(&self.blocks, &other.blocks)
+    }
+}
+
+fn all_same(left: &[Block], right: &[Block]) -> bool {
+    left.len() == right.len() && left.iter().zip(right).all(|(left, right)| left.same(right))
+}
+
+fn same_kind(left: &BlockKind, right: &BlockKind) -> bool {
+    match (left, right) {
+        (BlockKind::Quote(left), BlockKind::Quote(right)) => all_same(left, right),
+        (BlockKind::List(left), BlockKind::List(right)) => {
+            left.start == right.start
+                && left.items.len() == right.items.len()
+                && left
+                    .items
+                    .iter()
+                    .zip(&right.items)
+                    .all(|(left, right)| left.same(right))
+        }
+        (BlockKind::Table(left), BlockKind::Table(right)) => {
+            left.front_matter == right.front_matter
+                && left.rows.len() == right.rows.len()
+                && left.rows.iter().zip(&right.rows).all(|(left, right)| {
+                    left.head == right.head
+                        && left.cells.len() == right.cells.len()
+                        && left.cells.iter().zip(&right.cells).all(|(left, right)| {
+                            left.header == right.header
+                                && left.columns == right.columns
+                                && all_same(&left.blocks, &right.blocks)
+                        })
+                })
+        }
+        (BlockKind::Details(left), BlockKind::Details(right)) => {
+            all_same(&left.summary, &right.summary) && all_same(&left.blocks, &right.blocks)
+        }
+        _ => left == right,
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use crate::{Block, Options, parse};
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index af079d2..fcbf725 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -118,6 +118,8 @@ pub struct EditorView {
     /// the text is drawn next.
     pub(crate) preview_line: Option<usize>,
     pub(crate) center_line: Option<usize>,
+    /// A line of a Markdown preview, to bring to the top when the text is drawn next.
+    pub(crate) top_line: Option<f64>,
     /// A Search editor's matches, and the version of the text they are in: an edit leaves them.
     search_matches: Vec<buffer::Range>,
     search_matches_version: u64,
@@ -226,6 +228,7 @@ impl EditorView {
             search_matches: Vec::new(),
             search_matches_version: 0,
             center_line: None,
+            top_line: None,
             keep_top: None,
             focus: cx.focus_handle(),
             focused: false,
@@ -308,6 +311,9 @@ impl EditorView {
         if let Some(line) = self.center_line.take() {
             self.scroll_to_center(line);
         }
+        if let Some(line) = self.top_line.take() {
+            self.scroll_line_to_top(line);
+        }
 
         let text_left = content.left() - px(self.scroll.left() as f32);
         let numbers_left = bounds.left() + px(layout.line_numbers_left);
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index a930e75..7cadef4 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -75,6 +75,8 @@ pub struct Document {
     pub preview: Option<crate::previews::PreviewTab>,
     /// What shows in place of the text, by group.
     pub panes: Vec<crate::editors::panes::Pane>,
+    /// What the previews of the file last saw of its views.
+    pub(crate) seen_by_previews: std::collections::HashMap<gpui::EntityId, crate::previews::Seen>,
     /// The group `view` is in.
     pub group: GroupId,
     /// Its views in other groups: the same text, with cursors of their own.
@@ -348,6 +350,7 @@ impl Shell {
             }
             self.back_up_moved(id, window, cx);
         }
+        self.previews_moved(from, to, window, cx);
         self.editor_changed(window, cx);
     }
 
@@ -564,6 +567,7 @@ impl Shell {
             search: None,
             preview: None,
             panes: Vec::new(),
+            seen_by_previews: Default::default(),
             group: self.editors.active_group,
             twins: Vec::new(),
             subscriptions,
@@ -621,6 +625,7 @@ impl Shell {
                 }
             }
         }
+        self.sync_previews(id, changed, cx);
         self.refresh_untitled_name(id, cx);
         self.keep_if_dirty(id, cx);
         self.update_title(window, cx);
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index 5d2432f..2d826f8 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -8,6 +8,7 @@
 mod blocks;
 mod code;
 mod images;
+mod sync;
 mod text;
 
 #[cfg(test)]
@@ -17,6 +18,7 @@ use std::cell::{Cell, RefCell};
 use std::collections::HashMap;
 use std::path::Path;
 use std::rc::Rc;
+use std::time::Duration;
 
 use buffer::TextBuffer;
 use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
@@ -39,6 +41,8 @@ const SCROLLBAR_WIDTH: f32 = 10.0;
 const OVERDRAW: f32 = 200.0;
 /// What one press of an arrow key scrolls, as in a browser.
 const LINE_SCROLL: f32 = 40.0;
+/// How long after an edit the preview shows it: `#delay`.
+const REFRESH_DELAY: Duration = Duration::from_millis(300);
 
 /// A piece of the document that is laid out on its own.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
@@ -68,6 +72,12 @@ type Column = (f32, f32);
 pub enum PreviewEvent {
     /// A click on a link: its `href`.
     OpenLink(String),
+    /// The user scrolled: the line that is at the top now, from 0.
+    Scrolled(f64),
+    /// A double click, on this line of the document.
+    DoubleClicked(usize),
+    /// The text changed a moment ago: it is time to show it.
+    Refresh,
 }
 
 pub struct MarkdownPreview {
@@ -81,6 +91,8 @@ pub struct MarkdownPreview {
     /// The text it shows, and the reading of it.
     text: Option<TextBuffer>,
     reading: Option<Task<()>>,
+    /// Waits before it shows the text again.
+    refreshing: Option<Task<()>>,
     blocks: Rc<Vec<Block>>,
     pieces: Vec<Piece>,
     /// How many `<details>` come before each piece.
@@ -94,6 +106,7 @@ pub struct MarkdownPreview {
     columns: RefCell<HashMap<usize, Rc<Vec<Column>>>>,
     images: images::Images,
     code: code::CodeBlocks,
+    sync: sync::Sync,
     /// The link under the mouse: its text, and which of the text's links.
     hovered_link: Option<(TextId, usize)>,
     /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
@@ -107,6 +120,10 @@ impl MarkdownPreview {
         cx: &mut Context<Self>,
     ) -> Self {
         cx.on_release(Self::forget_images).detach();
+        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW)).measure_all();
+        let sync = sync::Sync::default();
+        let scrolled = sync.scrolled.clone();
+        list.set_scroll_handler(move |_, _, _| scrolled.set(true));
         Self {
             focus: cx.focus_handle(),
             options,
@@ -115,15 +132,17 @@ impl MarkdownPreview {
             scroll_beyond_last_line: editor.scroll_beyond_last_line,
             text: None,
             reading: None,
+            refreshing: None,
             blocks: Rc::default(),
             pieces: Vec::new(),
             details_before: Vec::new(),
-            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)).measure_all(),
+            list,
             page: Rc::default(),
             fonts: None,
             columns: RefCell::default(),
             images: images::Images::default(),
             code: code::CodeBlocks::default(),
+            sync,
             hovered_link: None,
             drag: None,
         }
@@ -132,8 +151,8 @@ impl MarkdownPreview {
     /// Shows the blocks of a document. The place on the page stays.
     pub fn set_blocks(&mut self, mut blocks: Vec<Block>, cx: &mut Context<Self>) {
         keep_details(&self.blocks, &mut blocks);
-        self.blocks = Rc::new(blocks);
-        self.pieces.clear();
+        let before = std::mem::replace(&mut self.blocks, Rc::new(blocks));
+        let pieces = std::mem::take(&mut self.pieces);
         self.details_before.clear();
         let mut details = 0;
         for (index, block) in self.blocks.iter().enumerate() {
@@ -154,19 +173,56 @@ impl MarkdownPreview {
         }
         self.pieces.push(Piece::End);
         self.details_before.push(details);
-        let top = self.list.logical_scroll_top();
-        self.list.reset(self.pieces.len());
-        self.list.scroll_to(ListOffset {
-            item_ix: top.item_ix.min(self.pieces.len() - 1),
-            offset_in_item: top.offset_in_item,
-        });
+        self.replace_pieces((&before, &pieces));
+        self.sync.above = vec![0.0; self.pieces.len()];
         self.columns.borrow_mut().clear();
+        self.forget_parts();
         self.hovered_link = None;
         self.load_images(cx);
         self.color_code(cx);
         cx.notify();
     }
 
+    /// Lays out only the pieces that changed, so that the rest stays where it is on the screen.
+    fn replace_pieces(&mut self, before: (&[Block], &[Piece])) {
+        let now: (&[Block], &[Piece]) = (&self.blocks, &self.pieces);
+        let (old, new) = (before.1.len(), now.1.len());
+        let same = |a: usize, b: usize| same_piece((before.0, before.1[a]), (now.0, now.1[b]));
+        let start = (0..old.min(new)).take_while(|at| same(*at, *at)).count();
+        if start == old && start == new {
+            return;
+        }
+        let end = (1..=old.min(new) - start)
+            .take_while(|from_end| same(old - from_end, new - from_end))
+            .count();
+        // The space above the first of those is by what was before it.
+        let end = end.saturating_sub(1);
+        let top = self.list.logical_scroll_top();
+        self.list.splice(start..old - end, new - end - start);
+        if (start..old - end).contains(&top.item_ix) {
+            self.list.scroll_to(ListOffset {
+                item_ix: top.item_ix.min(new - end - 1),
+                offset_in_item: top.offset_in_item,
+            });
+        }
+        // The new ones are measured too. This changes the list itself.
+        let _ = self.list.clone().measure_all();
+    }
+
+    /// The text changed: `refresh`. Edits that follow each other show together.
+    pub fn refresh(&mut self, cx: &mut Context<Self>) {
+        if self.refreshing.is_none() {
+            self.refreshing = Some(cx.spawn(async move |preview, cx| {
+                cx.background_executor().timer(REFRESH_DELAY).await;
+                // Fails only when the preview is gone.
+                let _ = preview.update(cx, |preview, cx| {
+                    preview.refreshing = None;
+                    cx.emit(PreviewEvent::Refresh);
+                });
+            }));
+        }
+    }
+
     /// Shows a text, read in the background.
     pub fn set_text(&mut self, text: TextBuffer, cx: &mut Context<Self>) {
         self.text = Some(text);
@@ -219,6 +275,7 @@ impl MarkdownPreview {
         self.scroll_beyond_last_line = editor.scroll_beyond_last_line;
         self.fonts = None;
         self.columns.borrow_mut().clear();
+        self.forget_parts();
         self.list.remeasure();
         if read {
             self.read_text(cx);
@@ -245,6 +302,7 @@ impl MarkdownPreview {
             left = left.wrapping_sub(1);
         });
         self.columns.borrow_mut().clear();
+        self.forget_parts();
         self.list.remeasure();
         cx.notify();
     }
@@ -290,6 +348,7 @@ impl MarkdownPreview {
 
     /// Scrolls by a distance.
     pub fn scroll_by(&mut self, distance: f32, cx: &mut Context<Self>) {
+        self.user_scrolls();
         self.scroll_to_offset(self.scroll_top() + distance, cx);
     }
 
@@ -372,6 +431,7 @@ impl MarkdownPreview {
                     let offset = f64::from((event.position.y - top).as_f32());
                     let slider = bar.slider_position();
                     if offset < slider || offset >= slider + bar.slider_size() {
+                        preview.user_scrolls();
                         preview.scroll_to_offset(bar.position_for_click(offset) as f32, cx);
                     }
                     preview.drag = Some((event.position.y.as_f32(), preview.scroll_top(), bar));
@@ -383,6 +443,23 @@ impl MarkdownPreview {
     }
 }
 
+/// Whether two pieces look the same.
+fn same_piece(left: (&[Block], Piece), right: (&[Block], Piece)) -> bool {
+    match (left.1, right.1) {
+        (Piece::Block(a), Piece::Block(b)) => left.0[a].same(&right.0[b]),
+        (Piece::Item(a, item), Piece::Item(b, other)) => {
+            match (&left.0[a].kind, &right.0[b].kind) {
+                (BlockKind::List(a), BlockKind::List(b)) => {
+                    a.start.is_some() == b.start.is_some() && a.items[item].same(&b.items[other])
+                }
+                _ => false,
+            }
+        }
+        (Piece::End, Piece::End) => true,
+        _ => false,
+    }
+}
+
 /// The `<details>` in these blocks, in the order of the document.
 fn each_details(blocks: &mut [Block], act: &mut dyn FnMut(&mut markdown::Details)) {
     for block in blocks {
@@ -461,6 +538,7 @@ impl Render for MarkdownPreview {
         self.check_theme(cx);
         let colors = active_theme::colors(cx);
         let page = self.page.clone();
+        let preview = cx.weak_entity();
         div()
             .id("markdown-preview")
             .debug_selector(|| "markdown-preview".into())
@@ -468,7 +546,12 @@ impl Render for MarkdownPreview {
             .track_focus(&self.focus)
             .on_mouse_down(
                 MouseButton::Left,
-                cx.listener(|preview, _, window, cx| window.focus(&preview.focus, cx)),
+                cx.listener(|preview, event: &gpui::MouseDownEvent, window, cx| {
+                    window.focus(&preview.focus, cx);
+                    if event.click_count == 2 {
+                        preview.double_clicked(event.position.y, cx);
+                    }
+                }),
             )
             .on_key_down(cx.listener(Self::key_down))
             .when(self.drag.is_some(), |page| {
@@ -477,6 +560,7 @@ impl Render for MarkdownPreview {
                         return;
                     };
                     let moved = bar.distance_for_drag((event.position.y.as_f32() - y).into());
+                    preview.user_scrolls();
                     preview.scroll_to_offset(top + moved as f32, cx);
                 }))
                 .on_mouse_up(
@@ -511,5 +595,22 @@ impl Render for MarkdownPreview {
                     .into_any_element(),
             )
             .children(self.render_scrollbar(cx))
+            .child(
+                canvas(
+                    move |_, _, cx| {
+                        cx.defer(move |cx| {
+                            // Fails only when the preview is gone.
+                            let _ = preview.update(cx, |preview, cx| {
+                                if preview.wants_drawn() {
+                                    preview.drawn(cx);
+                                }
+                            });
+                        });
+                    },
+                    |_, _, _, _| {},
+                )
+                .absolute()
+                .size_full(),
+            )
     }
 }
diff --git a/crates/ui/src/markdown_preview/blocks.rs b/crates/ui/src/markdown_preview/blocks.rs
index 1f4a5a1..f82e645 100644
--- a/crates/ui/src/markdown_preview/blocks.rs
+++ b/crates/ui/src/markdown_preview/blocks.rs
@@ -5,6 +5,7 @@ use std::rc::Rc;
 use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgba, svg};
 use markdown::{Align, Block, BlockKind, Cell, Inline, Item, Table};
 
+use super::sync::{BAR_LEFT, ITEM_BAR_LEFT};
 use super::text::{Face, element_id};
 use super::{Column, Fonts, MarkdownPreview, Piece, SCROLLBAR_WIDTH, SIDE_PADDING, TextId, code};
 use crate::active_theme;
@@ -38,6 +39,8 @@ pub(super) struct Painter<'a, 'b> {
     /// The next text's number, and the next `<details>`' in the document.
     pub texts: usize,
     pub details: usize,
+    /// The next part's number: a block, an item or a row that has a line.
+    pub parts: usize,
     pub window: &'a mut Window,
     pub cx: &'a mut Context<'b, MarkdownPreview>,
 }
@@ -134,6 +137,7 @@ impl MarkdownPreview {
             piece: index,
             texts: 0,
             details: self.details_before[index],
+            parts: 0,
             view: self,
             window,
             cx,
@@ -142,6 +146,7 @@ impl MarkdownPreview {
             let before = block.checked_sub(1).map(|before| &blocks[before]);
             gap(before, &blocks[block], place, em)
         };
+        let mark = painter.piece_mark();
         let (above, element) = match piece {
             Piece::Block(block) => (above(block), painter.block(&blocks[block], place)),
             Piece::Item(block, item) => {
@@ -172,10 +177,15 @@ impl MarkdownPreview {
         };
         // `body { padding-top: 1em }`
         let top = if index == 0 { em } else { 0.0 };
+        if let Some(space) = self.sync.above.get_mut(index) {
+            *space = top + above;
+        }
         div()
+            .relative()
             .w_full()
             .px(px(SIDE_PADDING))
             .pt(px(top + above))
+            .child(mark)
             .child(element)
             .into_any_element()
     }
@@ -247,6 +257,16 @@ impl Painter<'_, '_> {
     }
 
     pub(super) fn block(&mut self, block: &Block, place: Place) -> AnyElement {
+        let lines_of_code = match &block.kind {
+            BlockKind::Code { text, .. } => Some(text.matches('\n').count() + 1),
+            _ => None,
+        };
+        // The first item of a list has the list's line.
+        let line = match &block.kind {
+            BlockKind::List(_) => None,
+            _ => block.line,
+        };
+        let outside = self.part(div().w_full(), line, lines_of_code, Some(BAR_LEFT));
         let element = match &block.kind {
             BlockKind::Heading(level, inlines) => {
                 let face = self.heading_face(*level);
@@ -396,7 +416,7 @@ impl Painter<'_, '_> {
                     )
             }
         };
-        element.into_any_element()
+        outside.child(element).into_any_element()
     }
 
     /// An item of a list: its bullet or number at the left of its blocks.
@@ -421,6 +441,12 @@ impl Painter<'_, '_> {
             ..place
         };
         let name = marker.clone();
+        let content = self.part(
+            div().flex_1().min_w_0(),
+            item.line,
+            None,
+            Some(ITEM_BAR_LEFT),
+        );
         div()
             .w_full()
             .flex()
@@ -439,12 +465,7 @@ impl Painter<'_, '_> {
                     .line_height(px(face.line_height))
                     .child(marker),
             )
-            .child(
-                div()
-                    .flex_1()
-                    .min_w_0()
-                    .child(self.blocks(&item.blocks, inside)),
-            )
+            .child(content.child(self.blocks(&item.blocks, inside)))
             .into_any_element()
     }
 
@@ -547,7 +568,7 @@ impl Painter<'_, '_> {
         let mut body_rows = 0;
         let mut rows = Vec::new();
         for (number, row) in table.rows.iter().enumerate() {
-            let mut line = div().flex().flex_row();
+            let mut line = self.part(div().flex().flex_row(), row.line, None, None);
             let mut at = 0;
             for cell in &row.cells {
                 let end = (at + usize::from(cell.columns)).min(columns.len());
diff --git a/crates/ui/src/markdown_preview/images.rs b/crates/ui/src/markdown_preview/images.rs
index b1206e3..31417bb 100644
--- a/crates/ui/src/markdown_preview/images.rs
+++ b/crates/ui/src/markdown_preview/images.rs
@@ -2,7 +2,7 @@
 //! there, and get the size that `width`, `height` and `max-width: 100%` give them.
 
 use std::collections::{HashMap, HashSet};
-use std::path::PathBuf;
+use std::path::{Path, PathBuf};
 
 use gpui::{
     AnyElement, Context, ObjectFit, SharedString, Task, div, img, prelude::*, px, rgba, svg,
@@ -35,6 +35,8 @@ pub(super) struct Images {
     /// The theme is dark: which image of a `<picture>` shows.
     dark: bool,
     loads: HashMap<Source, Load>,
+    /// Files that changed, read again while the image as it was still shows.
+    again: HashMap<Source, Task<()>>,
 }
 
 impl Images {
@@ -170,9 +172,32 @@ impl MarkdownPreview {
         self.images.loads.insert(source, Load::Loading(task));
     }
 
+    /// Another program changed a file: an image of it loads again.
+    pub fn file_changed(&mut self, path: &Path, cx: &mut Context<Self>) {
+        let source = Source::File(path.to_owned());
+        if !self.images.loads.contains_key(&source) {
+            return;
+        }
+        let picture = pictures::load(source.clone(), cx);
+        let of = source.clone();
+        let task = cx.spawn(async move |preview, cx| {
+            let picture = picture.await;
+            // Fails only when the preview is gone.
+            let _ = preview.update(cx, |preview, cx| {
+                preview.images.again.remove(&of);
+                preview.forget_image(&of, cx);
+                let load = picture.map_or(Load::Failed, Load::Ready);
+                preview.images.loads.insert(of.clone(), load);
+                preview.measure_image(&of, cx);
+            });
+        });
+        self.images.again.insert(source, task);
+    }
+
     /// Lays the pieces with this image out again.
     fn measure_image(&mut self, source: &Source, cx: &mut Context<Self>) {
         self.columns.borrow_mut().clear();
+        self.forget_parts();
         for (index, piece) in self.pieces.iter().enumerate() {
             let blocks = match *piece {
                 Piece::Block(block) => std::slice::from_ref(&self.blocks[block]),
diff --git a/crates/ui/src/markdown_preview/sync.rs b/crates/ui/src/markdown_preview/sync.rs
new file mode 100644
index 0000000..42121f7
--- /dev/null
+++ b/crates/ui/src/markdown_preview/sync.rs
@@ -0,0 +1,411 @@
+//! Which line of the document is where on the page, so that the preview and the text scroll
+//! together, as VS Code 1.150.0's `extensions/markdown-language-features/preview-src/index.ts`,
+//! `scroll-sync.ts` and `activeLineMarker.ts` do (MIT, Copyright (c) Microsoft Corporation).
+
+use std::cell::Cell;
+use std::collections::HashMap;
+use std::rc::Rc;
+
+use gpui::{
+    AnyElement, Context, ListOffset, Pixels, SharedString, canvas, div, prelude::*, px, rgba,
+};
+use markdown::{Block, BlockKind, Drawn, Lines, line_at, offset_of};
+
+use super::blocks::Painter;
+use super::{MarkdownPreview, Piece, PreviewEvent, code};
+
+/// `.code-active-line:before` and `.code-line:hover:before`: the bar left of a block.
+const BAR_WIDTH: f32 = 3.0;
+pub(super) const BAR_LEFT: f32 = -12.0;
+/// The same of an item of a list, left of its bullet.
+pub(super) const ITEM_BAR_LEFT: f32 = -30.0;
+/// How often a line is looked for before its place is taken as it is: it is not drawn yet, or
+/// what is above it changed its height.
+const TRIES: usize = 4;
+
+/// The parts of a piece as they were last drawn, from its top.
+#[derive(Clone, Default)]
+struct Parts {
+    page_width: f32,
+    top: f32,
+    parts: Vec<Drawn>,
+}
+
+#[derive(Default)]
+pub(super) struct Sync {
+    drawn: Rc<std::cell::RefCell<HashMap<usize, Parts>>>,
+    /// The space above what is in each piece.
+    pub above: Vec<f32>,
+    /// The line that was last at the top: `#line`.
+    pub line: Option<f64>,
+    /// A line to show at the top once it is known where it is, and how often that was tried.
+    revealing: Option<(f64, usize)>,
+    /// The user scrolled since the last frame.
+    pub scrolled: Rc<Cell<bool>>,
+    /// The line of the cursor in the text.
+    selected: Option<usize>,
+    /// The part it is in: the piece, and which of the piece's parts.
+    active: Option<(usize, usize)>,
+}
+
+/// The lines of the parts of these blocks, in the order they are drawn.
+fn part_lines(blocks: &[Block], act: &mut dyn FnMut(usize)) {
+    for block in blocks {
+        // The first item of a list has the list's line.
+        if !matches!(block.kind, BlockKind::List(_)) {
+            block.line.into_iter().for_each(&mut *act);
+        }
+        match &block.kind {
+            BlockKind::Quote(blocks) => part_lines(blocks, act),
+            BlockKind::List(list) => {
+                for item in &list.items {
+                    item.line.into_iter().for_each(&mut *act);
+                    part_lines(&item.blocks, act);
+                }
+            }
+            BlockKind::Table(table) => {
+                for row in &table.rows {
+                    row.line.into_iter().for_each(&mut *act);
+                    for cell in &row.cells {
+                        part_lines(&cell.blocks, act);
+                    }
+                }
+            }
+            BlockKind::Details(details) => {
+                part_lines(&details.summary, act);
+                if details.open {
+                    part_lines(&details.blocks, act);
+                }
+            }
+            _ => {}
+        }
+    }
+}
+
+impl MarkdownPreview {
+    /// The first line of a piece.
+    fn piece_line(&self, piece: usize) -> Option<usize> {
+        match *self.pieces.get(piece)? {
+            Piece::Block(block) => self.blocks[block].line,
+            Piece::Item(block, item) => match &self.blocks[block].kind {
+                BlockKind::List(list) => list.items[item].line,
+                _ => None,
+            },
+            Piece::End => None,
+        }
+    }
+
+    /// What was drawn is not where it was.
+    pub(super) fn forget_parts(&mut self) {
+        self.sync.drawn.borrow_mut().clear();
+        self.mark_selected();
+    }
+
+    /// Whether the parts of a piece are known, at the width the page has.
+    fn was_drawn(&self, piece: usize) -> bool {
+        let width = self.page.get().width.as_f32();
+        let drawn = self.sync.drawn.borrow();
+        drawn
+            .get(&piece)
+            .is_some_and(|parts| parts.page_width == width)
+    }
+
+    /// The tops of pieces on the whole page, and their heights. `None` before they are measured.
+    fn piece_bounds(&self, pieces: &[usize]) -> Option<Vec<(f32, f32)>> {
+        // The list knows only where the pieces below the scroll position are.
+        let before = self.list.logical_scroll_top();
+        self.list.scroll_to(ListOffset {
+            item_ix: 0,
+            offset_in_item: px(0.0),
+        });
+        let top = self.list.viewport_bounds().top();
+        let bounds = pieces
+            .iter()
+            .map(|piece| {
+                let bounds = self.list.bounds_for_item(*piece)?;
+                Some(((bounds.top() - top).as_f32(), bounds.size.height.as_f32()))
+            })
+            .collect();
+        self.list.scroll_to(before);
+        bounds
+    }
+
+    /// The parts of these pieces on the whole page. A piece that was not drawn has one part, all
+    /// of it.
+    fn parts(&self, pieces: &[usize]) -> Option<Vec<Drawn>> {
+        let bounds = self.piece_bounds(pieces)?;
+        let drawn = self.sync.drawn.borrow();
+        let width = self.page.get().width.as_f32();
+        let mut parts = Vec::new();
+        for (piece, (top, height)) in pieces.iter().zip(bounds) {
+            match drawn.get(piece).filter(|parts| parts.page_width == width) {
+                Some(of) => parts.extend(of.parts.iter().map(|part| Drawn {
+                    top: part.top + top,
+                    ..*part
+                })),
+                None => {
+                    let above = self.sync.above.get(*piece).copied().unwrap_or(0.0);
+                    parts.extend(self.piece_line(*piece).map(|line| Drawn {
+                        line,
+                        top: top + above,
+                        height: height - above,
+                        ..Drawn::default()
+                    }));
+                }
+            }
+        }
+        Some(parts)
+    }
+
+    /// The nearest piece with a line, before or after one.
+    fn piece_with_line(&self, mut pieces: impl Iterator<Item = usize>) -> Option<usize> {
+        pieces.find(|piece| self.piece_line(*piece).is_some())
+    }
+
+    /// `getEditorLineNumberForPageOffset`: the line at a height of the page.
+    fn line_at_offset(&self, offset: f32) -> Option<f64> {
+        let from = self.scroll_top();
+        let top = self.list.logical_scroll_top().item_ix;
+        // Where the offset is: at the top of the view, or below it.
+        let mut at = top;
+        while at + 1 < self.pieces.len() {
+            let (start, _) = *self.piece_bounds(&[at + 1])?.first()?;
+            if start > offset.max(from) {
+                break;
+            }
+            at += 1;
+        }
+        let before = self.piece_with_line((0..at).rev());
+        let after = self.piece_with_line(at + 1..self.pieces.len());
+        let pieces: Vec<usize> = before.into_iter().chain([at]).chain(after).collect();
+        line_at(&self.parts(&pieces)?, offset)
+    }
+
+    /// The line at the top of the view.
+    pub(super) fn top_line(&self) -> Option<f64> {
+        self.line_at_offset(self.scroll_top())
+    }
+
+    /// `scrollTo`: shows this line of the document at the top, as the text does.
+    pub fn reveal_line(&mut self, line: f64, cx: &mut Context<Self>) {
+        self.sync.line = Some(line);
+        if self.options.scroll_preview_with_editor {
+            self.sync.revealing = Some((line, 0));
+            self.go_to_revealed(cx);
+            cx.notify();
+        }
+    }
+
+    /// `scrollToRevealSourceLine`
+    fn go_to_revealed(&mut self, cx: &mut Context<Self>) {
+        let Some((line, tries)) = self.sync.revealing else {
+            return;
+        };
+        // The text is still being read, or was never drawn.
+        if self.reading.is_some() || self.pieces.is_empty() || self.page.get().height == px(0.0) {
+            return;
+        }
+        if line <= 0.0 {
+            self.sync.revealing = None;
+            self.scroll_to_offset(0.0, cx);
+            return;
+        }
+        let last = self.pieces.len();
+        let at = (0..last)
+            .take_while(|piece| {
+                self.piece_line(*piece)
+                    .is_none_or(|start| start as f64 <= line.floor())
+            })
+            .filter(|piece| self.piece_line(*piece).is_some())
+            .last();
+        let after = self.piece_with_line(at.map_or(0, |at| at + 1)..last);
+        let pieces: Vec<usize> = at.into_iter().chain(after).collect();
+        // The piece itself first, so that it is drawn, and then the place in it.
+        if let Some(at) = at.filter(|at| tries < TRIES && !self.was_drawn(*at)) {
+            self.sync.revealing = Some((line, tries + 1));
+            self.list.scroll_to(ListOffset {
+                item_ix: at,
+                offset_in_item: px(0.0),
+            });
+            cx.notify();
+            return;
+        }
+        let Some(offset) = self
+            .parts(&pieces)
+            .and_then(|parts| offset_of(&parts, line))
+        else {
+            // Not measured yet, or a document without lines.
+            self.sync.revealing = (tries < TRIES).then_some((line, tries + 1));
+            cx.notify();
+            return;
+        };
+        self.sync.revealing = None;
+        self.scroll_to_offset(offset.max(1.0), cx);
+    }
+
+    /// After a frame: goes on to the line to show, and tells where the user scrolled to.
+    pub(super) fn drawn(&mut self, cx: &mut Context<Self>) {
+        self.go_to_revealed(cx);
+        if self.sync.scrolled.take()
+            && let Some(line) = self.top_line()
+        {
+            self.sync.line = Some(line);
+            cx.emit(PreviewEvent::Scrolled(line));
+        }
+    }
+
+    /// Whether [`Self::drawn`] has something to do.
+    pub(super) fn wants_drawn(&self) -> bool {
+        self.sync.revealing.is_some() || self.sync.scrolled.get()
+    }
+
+    /// The user scrolls: the text follows.
+    pub(super) fn user_scrolls(&mut self) {
+        self.sync.revealing = None;
+        self.sync.scrolled.set(true);
+    }
+
+    /// `onDidChangeTextEditorSelection`: the line the cursor is on, from 0.
+    pub fn select_line(&mut self, line: Option<usize>, cx: &mut Context<Self>) {
+        if self.sync.selected != line {
+            self.sync.selected = line;
+            let before = self.sync.active;
+            self.mark_selected();
+            if self.sync.active != before {
+                cx.notify();
+            }
+        }
+    }
+
+    /// Finds the part that the cursor is in.
+    fn mark_selected(&mut self) {
+        let mut lines = Vec::new();
+        let mut places = Vec::new();
+        if let Some(selected) = self
+            .sync
+            .selected
+            .filter(|_| self.options.mark_editor_selection)
+        {
+            for (index, piece) in self.pieces.iter().enumerate() {
+                let mut part = 0;
+                let mut act = |line| {
+                    lines.push(line);
+                    places.push((index, part));
+                    part += 1;
+                };
+                match *piece {
+                    Piece::Block(block) => {
+                        part_lines(std::slice::from_ref(&self.blocks[block]), &mut act);
+                    }
+                    Piece::Item(block, item) => {
+                        if let BlockKind::List(list) = &self.blocks[block].kind {
+                            let item = &list.items[item];
+                            item.line.into_iter().for_each(&mut act);
+                            part_lines(&item.blocks, &mut act);
+                        }
+                    }
+                    Piece::End => {}
+                }
+            }
+            let (before, _) = Lines::new(lines).around(selected as f64);
+            self.sync.active = before.map(|at| places[at]);
+        } else {
+            self.sync.active = None;
+        }
+    }
+
+    /// `dblclick`: the line that was clicked on, unless it was a link.
+    pub(super) fn double_clicked(&mut self, y: Pixels, cx: &mut Context<Self>) {
+        if !self.options.double_click_to_switch_to_editor || self.hovered_link.is_some() {
+            return;
+        }
+        let y = y - self.list.viewport_bounds().top();
+        if let Some(line) = self.line_at_offset(self.scroll_top() + y.as_f32()) {
+            cx.emit(PreviewEvent::DoubleClicked(line.max(0.0) as usize));
+        }
+    }
+}
+
+impl Painter<'_, '_> {
+    /// Notes where the piece starts. It goes in the piece before anything else.
+    pub(super) fn piece_mark(&self) -> AnyElement {
+        let drawn = self.view.sync.drawn.clone();
+        let (piece, width) = (self.piece, self.view.page.get().width.as_f32());
+        canvas(
+            move |bounds, _, _| {
+                let parts = Parts {
+                    page_width: width,
+                    top: bounds.top().as_f32(),
+                    parts: Vec::new(),
+                };
+                drawn.borrow_mut().insert(piece, parts);
+            },
+            |_, _, _, _| {},
+        )
+        .absolute()
+        .top_0()
+        .left_0()
+        .size_full()
+        .into_any_element()
+    }
+
+    /// Goes in the element of a part, before what is in it: notes where it is, and draws the bar
+    /// at its left while the mouse is on it or the cursor in its text.
+    pub(super) fn part(
+        &mut self,
+        element: gpui::Div,
+        line: Option<usize>,
+        lines_of_code: Option<usize>,
+        bar: Option<f32>,
+    ) -> gpui::Div {
+        let Some(line) = line else {
+            return element;
+        };
+        let part = self.parts;
+        self.parts += 1;
+        let drawn = self.view.sync.drawn.clone();
+        let piece = self.piece;
+        let mark = canvas(
+            move |bounds, _, _| {
+                if let Some(parts) = drawn.borrow_mut().get_mut(&piece) {
+                    let top = bounds.top().as_f32() - parts.top;
+                    parts.parts.push(Drawn {
+                        line,
+                        end_line: lines_of_code.map(|lines| line + lines),
+                        top,
+                        height: bounds.size.height.as_f32(),
+                        padding: lines_of_code.map_or(0.0, |_| code::PADDING),
+                    });
+                }
+            },
+            |_, _, _, _| {},
+        )
+        .absolute()
+        .top_0()
+        .left_0()
+        .size_full();
+        let element = element.relative().child(mark);
+        let Some(left) = bar.filter(|_| self.view.options.mark_editor_selection) else {
+            return element;
+        };
+        let group: SharedString = format!("part-{piece}-{part}").into();
+        let active = self.view.sync.active == Some((piece, part));
+        let (color, hover) = (
+            self.colors.markdown_active_block,
+            self.colors.markdown_hover_block,
+        );
+        let bar = div()
+            .absolute()
+            .top_0()
+            .left(px(left))
+            .w(px(BAR_WIDTH))
+            .h_full()
+            .when(active, |bar| {
+                bar.bg(rgba(color))
+                    .debug_selector(move || format!("markdown-active-{line}"))
+            })
+            .when(!active, |bar| bar.invisible())
+            .group_hover(group.clone(), move |bar| bar.visible().bg(rgba(hover)));
+        element.group(group).child(bar)
+    }
+}
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index e0473db..1f38847 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -5,17 +5,21 @@
 
 use std::path::{Path, PathBuf};
 
-use gpui::{AppContext, Context, Entity, Window};
+use backend::FileChange;
+use buffer::{Eol, Position, Selection};
+use editor::Affinity;
+use gpui::{AppContext, Context, Entity, EntityId, Window};
 use state::Resource;
 
+use crate::editor_view::EditorView;
 use crate::editors::group_model::OpenOptions;
 use crate::editors::panes::{Pane, PaneContent};
 use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
-use crate::files::{Document, Loaded, load, open};
+use crate::files::{Document, Loaded, load};
+use crate::go_to_file::select_in;
 use crate::markdown_preview::{MarkdownPreview, PreviewEvent};
 use crate::shell::Shell;
-use buffer::Eol;
 
 /// A Markdown preview with a tab of its own: VS Code's `DynamicMarkdownPreview`.
 #[derive(Debug, Clone, PartialEq)]
@@ -46,6 +50,75 @@ impl PreviewTab {
     }
 }
 
+/// What the previews of a file saw of one of its views, to know what changed.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub(crate) struct Seen {
+    version: u64,
+    line: Option<f64>,
+    selected: usize,
+}
+
+impl Seen {
+    fn of(view: &EditorView) -> Self {
+        Self {
+            version: view.editor.version(),
+            line: view.visible_line(),
+            // VS Code's first selection is the primary one.
+            selected: view.editor.selections()[0].head.line - 1,
+        }
+    }
+}
+
+impl Document {
+    /// The file that the previews in this tab show.
+    pub(crate) fn preview_source(&self) -> Resource {
+        match &self.preview {
+            Some(tab) => tab.source.clone(),
+            None => self.resource(),
+        }
+    }
+}
+
+impl EditorView {
+    /// `getVisibleLine`: the first line that shows all of its height, from 0, and how far into it
+    /// that is when it wraps. `None` before it is drawn.
+    pub(crate) fn visible_line(&self) -> Option<f64> {
+        let line_height = f64::from(self.font.as_ref()?.line_height);
+        let row = (self.scroll.top() / line_height - 1e-6).ceil().max(0.0) as usize + 1;
+        let row = self.editor.view_row(row);
+        let length = self.editor.buffer().line_len(row.line) as f64;
+        Some((row.line - 1) as f64 + (row.start_column - 1) as f64 / (length + 2.0))
+    }
+
+    /// `scrollEditorToLine`
+    fn show_line_at_top(&mut self, line: f64, cx: &mut Context<Self>) {
+        if self.font.is_some() {
+            self.scroll_line_to_top(line);
+        } else {
+            self.top_line = Some(line);
+        }
+        cx.notify();
+    }
+
+    /// `revealRange` with `AtTop`.
+    pub(crate) fn scroll_line_to_top(&mut self, line: f64) {
+        let Some(font) = &self.font else { return };
+        let line_height = f64::from(font.line_height);
+        let buffer = self.editor.buffer();
+        let line = line.max(0.0);
+        let at = if line as usize >= buffer.line_count() {
+            Position::new(buffer.line_count(), 1)
+        } else {
+            let number = line as usize + 1;
+            let column = (line.fract() * buffer.line_len(number) as f64) as usize;
+            Position::new(number, column + 1)
+        };
+        let row = self.editor.to_view(at, Affinity::Right).row;
+        self.scroll
+            .scroll_to(self.scroll.left(), (row - 1) as f64 * line_height);
+    }
+}
+
 /// `markdownLanguageIds`
 pub fn is_markdown(language_id: &str) -> bool {
     matches!(
@@ -127,12 +200,15 @@ impl Shell {
             locked,
             source_group,
         };
+        let line = self
+            .active_view()
+            .and_then(|view| view.read(cx).visible_line());
         let id = match self.matching_preview(group, &tab, None) {
             Some(id) => id,
             None => self.new_preview(group, tab, window, cx),
         };
         self.activate_editor_in(group, id, true, window, cx);
-        self.update_preview(id, source, window, cx);
+        self.update_preview(id, source, line, window, cx);
     }
 
     /// `matchesResource`: the preview of a group that shows this too, or that would once it
@@ -213,9 +289,9 @@ impl Shell {
 
     fn preview_event(
         &mut self,
-        _preview: &Entity<MarkdownPreview>,
+        preview: &Entity<MarkdownPreview>,
         event: &PreviewEvent,
-        _window: &mut Window,
+        window: &mut Window,
         cx: &mut Context<Self>,
     ) {
         match event {
@@ -224,36 +300,243 @@ impl Shell {
                     cx.open_url(href);
                 }
             }
+            PreviewEvent::Refresh => {
+                if let Some((_, source)) = self.previewed(preview) {
+                    self.feed_preview(preview, &source, window, cx);
+                }
+            }
+            PreviewEvent::Scrolled(line) => self.preview_scrolled(preview, *line, cx),
+            PreviewEvent::DoubleClicked(line) => {
+                let Some((id, source)) = self.previewed(preview) else {
+                    return;
+                };
+                let group = self.doc(id).map(|doc| match &doc.preview {
+                    Some(tab) => tab.source_group,
+                    None => doc.group,
+                });
+                let group = group.unwrap_or(self.editors.active_group);
+                self.open_source(&source, group, Some(*line), window, cx);
+            }
+        }
+    }
+
+    /// The tab a preview is in, and the file it shows.
+    fn previewed(&self, preview: &Entity<MarkdownPreview>) -> Option<(DocId, Resource)> {
+        let doc = self.documents.iter().find(|doc| {
+            let mut panes = doc.panes.iter();
+            panes.any(|pane| pane.content.entity_id() == preview.entity_id())
+        })?;
+        Some((doc.id, doc.preview_source()))
+    }
+
+    /// The previews of a file.
+    fn previews_of(&self, source: &Resource) -> Vec<Entity<MarkdownPreview>> {
+        self.documents
+            .iter()
+            .filter(|doc| !doc.panes.is_empty() && doc.preview_source() == *source)
+            .flat_map(|doc| &doc.panes)
+            .map(|pane| match &pane.content {
+                PaneContent::Markdown(preview) => preview.clone(),
+            })
+            .collect()
+    }
+
+    /// `#onDidScrollPreview`: the text of the file, where it shows, goes to the same line. The
+    /// file's other previews follow it.
+    fn preview_scrolled(
+        &mut self,
+        preview: &Entity<MarkdownPreview>,
+        line: f64,
+        cx: &mut Context<Self>,
+    ) {
+        if !self.settings.markdown_preview.scroll_editor_with_preview {
+            return;
+        }
+        let Some((_, source)) = self.previewed(preview) else {
+            return;
+        };
+        let Some(id) = self.doc_of(&source).map(|doc| doc.id) else {
+            return;
+        };
+        let mut views = Vec::new();
+        for group in self.editors.ids() {
+            let shown = self
+                .editors
+                .group(group)
+                .and_then(|group| group.model.active());
+            if shown == Some(&id) {
+                views.extend(self.group_view(group));
+            }
+        }
+        if views.is_empty() {
+            return;
+        }
+        for view in views {
+            let seen = view.update(cx, |view, cx| {
+                view.show_line_at_top(line, cx);
+                Seen::of(view)
+            });
+            // The preview does not follow the text that follows it.
+            if let Some(doc) = self.doc_mut(id) {
+                doc.seen_by_previews.insert(view.entity_id(), seen);
+            }
+        }
+        for other in self.previews_of(&source) {
+            if other != *preview {
+                other.update(cx, |other, cx| other.reveal_line(line, cx));
+            }
+        }
+    }
+
+    /// A view of a file changed: its previews show the edit, the line at the top of the view, and
+    /// where the cursor is.
+    pub(crate) fn sync_previews(&mut self, id: DocId, view: EntityId, cx: &mut Context<Self>) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        if doc.preview.is_some() || !is_markdown(doc.language_id) {
+            return;
+        }
+        let previews = self.previews_of(&doc.resource());
+        if previews.is_empty() {
+            return;
+        }
+        let Some(seen) = doc
+            .views()
+            .find(|of| of.entity_id() == view)
+            .map(|view| Seen::of(view.read(cx)))
+        else {
+            return;
+        };
+        let before = match self.doc_mut(id) {
+            Some(doc) => doc.seen_by_previews.insert(view, seen),
+            None => return,
+        };
+        for preview in previews {
+            preview.update(cx, |preview, cx| {
+                if before.is_some_and(|before| before.version != seen.version) {
+                    preview.refresh(cx);
+                }
+                if let Some(line) = seen.line
+                    && before.is_none_or(|before| before.line != seen.line)
+                {
+                    preview.reveal_line(line, cx);
+                }
+                if before.is_none_or(|before| before.selected != seen.selected) {
+                    preview.select_line(Some(seen.selected), cx);
+                }
+            });
+        }
+    }
+
+    /// Other programs changed files: a preview of one that is not open reads it again, and the
+    /// images load again.
+    pub(crate) fn preview_files_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
+        for doc in &self.documents {
+            for pane in &doc.panes {
+                let PaneContent::Markdown(preview) = &pane.content;
+                let source = doc.preview_source();
+                let open = self.doc_of(&source).is_some();
+                preview.update(cx, |preview, cx| {
+                    for change in changes {
+                        if !open && source == Resource::File(change.path.clone()) {
+                            preview.refresh(cx);
+                        }
+                        preview.file_changed(&change.path, cx);
+                    }
+                });
+            }
         }
     }
 
-    /// `update`: the preview shows this file from now on.
+    /// The explorer moved a file or a folder: the previews of what was in it show it where it is.
+    pub(crate) fn previews_moved(
+        &mut self,
+        from: &Path,
+        to: &Path,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        for doc in &mut self.documents {
+            if let Some(tab) = &mut doc.preview
+                && let Resource::File(path) = &tab.source
+                && let Some(rest) = backend::relative(from, path)
+            {
+                let path = if rest.as_os_str().is_empty() {
+                    to.to_owned()
+                } else {
+                    to.join(rest)
+                };
+                tab.source = Resource::File(path);
+            }
+        }
+        let previews: Vec<_> = self
+            .documents
+            .iter()
+            .filter(|doc| match doc.preview_source() {
+                Resource::File(path) => backend::relative(to, &path).is_some(),
+                Resource::Untitled(_) => false,
+            })
+            .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
+            .map(|(pane, source)| match &pane.content {
+                PaneContent::Markdown(preview) => (preview.clone(), source),
+            })
+            .collect();
+        for (preview, source) in previews {
+            self.feed_preview(&preview, &source, window, cx);
+        }
+    }
+
+    /// `update`: the preview shows this file from now on, with this line at the top.
     pub(crate) fn update_preview(
         &mut self,
         id: DocId,
         source: Resource,
+        line: Option<f64>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
         let Some(doc) = self.doc_mut(id) else {
             return;
         };
-        let Some(tab) = &mut doc.preview else {
+        let Some(PaneContent::Markdown(preview)) = doc.pane_in(doc.group).cloned() else {
             return;
         };
-        if tab.source == source {
-            return;
-        }
-        tab.source = source.clone();
-        let Some(PaneContent::Markdown(preview)) = doc.pane_in(doc.group).cloned() else {
+        let Some(tab) = &mut doc.preview else {
             return;
         };
-        preview.update(cx, |preview, cx| preview.scroll_to_top(cx));
-        self.feed_preview(&preview, &source, window, cx);
+        let other = tab.source != source;
+        tab.source = source.clone();
+        if other {
+            preview.update(cx, |preview, cx| preview.scroll_to_top(cx));
+            self.feed_preview(&preview, &source, window, cx);
+        }
+        self.previews_saw(&source, cx);
+        if let Some(line) = line {
+            preview.update(cx, |preview, cx| preview.reveal_line(line, cx));
+        }
         self.update_title(window, cx);
         cx.notify();
     }
 
+    /// The previews of a file know where its views are now.
+    fn previews_saw(&mut self, source: &Resource, cx: &mut Context<Self>) {
+        let Some(id) = self.doc_of(source).map(|doc| doc.id) else {
+            return;
+        };
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        doc.seen_by_previews = doc
+            .views()
+            .map(|view| (view.entity_id(), Seen::of(view.read(cx))))
+            .collect();
+        let selected = Seen::of(doc.view.read(cx)).selected;
+        for preview in self.previews_of(source) {
+            preview.update(cx, |preview, cx| preview.select_line(Some(selected), cx));
+        }
+    }
+
     /// The open file with this name.
     pub(crate) fn doc_of(&self, source: &Resource) -> Option<&Document> {
         self.documents
@@ -308,6 +591,9 @@ impl Shell {
             Some(doc) if is_markdown(doc.language_id) => doc.resource(),
             _ => return,
         };
+        let line = self
+            .active_view()
+            .and_then(|view| view.read(cx).visible_line());
         let following: Vec<DocId> = self
             .documents
             .iter()
@@ -319,7 +605,7 @@ impl Shell {
             .map(|doc| doc.id)
             .collect();
         for id in following {
-            self.update_preview(id, source.clone(), window, cx);
+            self.update_preview(id, source.clone(), line, window, cx);
         }
     }
 
@@ -354,17 +640,23 @@ impl Shell {
             None if doc.pane_in(group).is_some() => (doc.resource(), group),
             None => return,
         };
-        self.open_source(&source, group, window, cx);
+        self.open_source(&source, group, None, window, cx);
     }
 
-    /// Shows the text of a file in a group, or in the active one when that is gone.
+    /// Shows the text of a file in a group, or in the active one when that is gone, with the
+    /// cursor at the start of a line when there is one.
     pub(crate) fn open_source(
         &mut self,
         source: &Resource,
         group: GroupId,
+        line: Option<usize>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
+        let selection = line.map(|line| {
+            let start = Position::new(line + 1, 1);
+            Selection::new(start, start)
+        });
         let group = if self.editors.group(group).is_some() {
             group
         } else {
@@ -372,13 +664,14 @@ impl Shell {
         };
         if let Some(id) = self.doc_of(source).map(|doc| doc.id) {
             self.activate_editor_in(group, id, true, window, cx);
+            if let (Some(selection), Some(view)) = (selection, self.active_view()) {
+                view.update(cx, |view, cx| select_in(view, selection, cx));
+            }
             return;
         }
         if let Resource::File(path) = source.clone() {
             self.focus_group(group, window, cx);
-            self.start(window, cx, async move |shell, cx| {
-                open(&shell, path, false, cx).await;
-            });
+            self.open_file_selecting(path, selection, true, false, true, window, cx);
         }
     }
 }
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 52d34f9..0f65e43 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -261,6 +261,7 @@ impl Shell {
     ) {
         self.open_file_changed(changes, window, cx);
         self.file_index_changed(changes, cx);
+        self.preview_files_changed(changes, cx);
         let Some(workspace) = &self.workspace else {
             return;
         };
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p markdown -p ui --lib -- same markdown_preview previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): the Markdown preview follows edits and scrolls with the text
```

### Task 9: A Markdown file shows as its preview in its own tab; previews lock and refresh

Commits on `wip/p26-plan`: `79fa8d7` (tests) and `3b57edc` (feat(ui): a Markdown file as its preview in its own tab, locked previews and refresh).

Ctrl+Shift+V swaps the text and the preview in the same tab (VS Code's `vscode.markdown.preview.editor`), with Reopen as Preview and Reopen as Source. A locked preview stays at its file and has "[Preview]" in its title. Refresh reads the file and its images again.

**Files:**
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/dnd.rs`, `crates/ui/src/editors/groups.rs`, `crates/ui/src/editors/menu.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/files.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/markdown_preview/images.rs`, `crates/ui/src/markdown_preview/sync.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 7's `Pane`, `PreviewTab`; Task 8's scrolling.
- Produces: `previews::PREVIEW_EDITOR: &str`; `Shell::show_locked_preview_to_side()`, `toggle_preview_lock()`, `refresh_previews()`, `reopen_as_preview()`, `reopen_as_source()`, `toggle_preview()`, `show_as_preview(group, id, line: Option<f64>, …)`, `show_as_text()`, `copy_pane()`, `activate_as_text()`; `MarkdownPreview::line()`, `take_scrolled_line()`, `reload_images()`; `PreviewEvent::Refresh`; icon `EYE`; `activeCustomEditorId` for keys; `markdown.togglePreview` (Ctrl+Shift+V) and the other commands.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 2f72993..933617e 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -394,3 +394,122 @@ fn a_preview_follows_a_file_that_is_renamed(cx: &mut TestAppContext) {
     cx.run_until_parked();
     assert!(shows(cx, "markdown-text-changed"));
 }
+
+#[gpui::test]
+fn ctrl_shift_v_shows_the_preview_in_the_tab_and_the_text_again(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    long(&setup);
+    let (shell, cx) = start(cx, &setup, &["long.md"]);
+    scroll_text(&shell, 60.0, cx);
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["long.md"]);
+    let page = top(cx, "markdown-preview");
+    assert!(near(top(cx, "markdown-text-p30"), page));
+    assert!(!shows(cx, "editor"));
+    // Not scrolled: the text is where it was.
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    assert!(!shows(cx, "markdown-preview"));
+    assert_eq!(visible_line(&shell, cx), 60.0);
+    // Scrolled: the text goes there, and has the keyboard.
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("pagedown");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    let line = visible_line(&shell, cx);
+    assert!((80.0..100.0).contains(&line), "{line}");
+    cx.simulate_input("x");
+    assert!(shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx)));
+
+    // Not in a file that is not Markdown.
+    open_file(&shell, cx, &setup.path("a.txt"));
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    assert!(!shows(cx, "markdown-preview"));
+}
+
+#[gpui::test]
+fn a_file_shown_as_its_preview_can_be_split_and_opens_as_text(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    click(cx, "editor-action-markdown.reopenAsPreview-0");
+    assert!(shows(cx, "markdown-preview"));
+    run(&shell, cx, "workbench.action.splitEditor");
+    let panes = |cx: &VisualTestContext| {
+        shell.read_with(cx, |shell, _| shell.active_doc().unwrap().panes.len())
+    };
+    assert_eq!(groups(&shell, cx), [["README.md"], ["README.md"]]);
+    assert_eq!(panes(cx), 2);
+    // Opened from elsewhere, as in Quick Open: its text.
+    open_file(&shell, cx, &setup.path("README.md"));
+    assert_eq!(panes(cx), 1);
+    assert!(shell.read_with(cx, |shell, _| shell.active_view().is_some()));
+    click(cx, "editor-action-markdown.reopenAsSource-0");
+    assert_eq!(panes(cx), 0);
+    // It saves as its text does.
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    let saved = fs::read_to_string(setup.path("README.md")).unwrap();
+    assert_eq!(saved, "x# Title\n\ntext\n");
+}
+
+#[gpui::test]
+fn a_locked_preview_stays_at_its_file(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showLockedPreviewToSide");
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    open_file(&shell, cx, &setup.path("other.md"));
+    assert_eq!(groups(&shell, cx)[1], ["[Preview] README.md"]);
+    // One that follows opens beside it.
+    run(&shell, cx, "markdown.showPreviewToSide");
+    assert_eq!(
+        groups(&shell, cx)[1],
+        ["[Preview] README.md", "Preview other.md"]
+    );
+    // Unlocked, the locked one makes the other one needless.
+    run(&shell, cx, "workbench.action.openEditorAtIndex1");
+    assert_eq!(active(&shell, cx).as_deref(), Some("[Preview] README.md"));
+    run(&shell, cx, "markdown.preview.toggleLock");
+    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
+    run(&shell, cx, "markdown.preview.toggleLock");
+    assert_eq!(groups(&shell, cx)[1], ["[Preview] README.md"]);
+}
+
+#[gpui::test]
+fn refresh_reads_the_file_again(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showPreview");
+    run(&shell, cx, "workbench.action.openEditorAtIndex1");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    fs::write(setup.path("README.md"), "again\n").unwrap();
+    run(&shell, cx, "markdown.preview.refresh");
+    assert!(shows(cx, "markdown-text-again"));
+}
+
+// `topmostLineMonitor.test.ts`: "Hands the preview scroll line to the text editor only once".
+#[gpui::test]
+fn the_text_takes_the_line_of_the_preview_only_once(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    long(&setup);
+    let (shell, cx) = start(cx, &setup, &["long.md"]);
+    cx.simulate_keystrokes("ctrl-shift-v");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("pagedown");
+    cx.run_until_parked();
+    let lines = cx.update(|_, cx| {
+        let PaneContent::Markdown(preview) = shell.read(cx).active_pane().unwrap().clone();
+        preview.update(cx, |preview, _| {
+            [preview.take_scrolled_line(), preview.take_scrolled_line()]
+        })
+    });
+    assert!(lines[0].is_some());
+    assert_eq!(lines[1], None);
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib previews`.
Expect: does not compile: "no method named `take_scrolled_line` found for mutable reference `&mut markdown_preview::MarkdownPreview`".

Commit the tests alone:

```text
test(ui): a Markdown file as its preview in its own tab, locked previews and refresh
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 1628f63..38cfd04 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -330,5 +330,6 @@
     { "key": "pagedown", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
     { "key": "end", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
     { "key": "escape", "command": "notifications.hideToasts", "when": "notificationFocus && notificationToastsVisible" },
-    { "key": "ctrl+k v", "command": "markdown.showPreviewToSide", "when": "editorFocus && (resourceLangId == 'markdown' || resourceLangId == 'prompt' || resourceLangId == 'instructions' || resourceLangId == 'chatagent' || resourceLangId == 'skill')" }
+    { "key": "ctrl+k v", "command": "markdown.showPreviewToSide", "when": "editorFocus && (resourceLangId == 'markdown' || resourceLangId == 'prompt' || resourceLangId == 'instructions' || resourceLangId == 'chatagent' || resourceLangId == 'skill')" },
+    { "key": "ctrl+shift+v", "command": "markdown.togglePreview", "when": "!terminalFocus && ((editorFocus && (resourceLangId == 'markdown' || resourceLangId == 'prompt' || resourceLangId == 'instructions' || resourceLangId == 'chatagent' || resourceLangId == 'skill')) || activeCustomEditorId == 'vscode.markdown.preview.editor')" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index be28990..5757f78 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -53,6 +53,12 @@ pub enum Shown {
     MarkdownText,
     /// The active editor is a Markdown preview.
     MarkdownPreview,
+    /// The active editor shows a Markdown file as its preview, in the file's own tab.
+    MarkdownInPlace,
+    /// The active tab is a Markdown file's, as text or as its preview.
+    MarkdownFile,
+    /// The text of a Markdown file, or a preview.
+    MarkdownAny,
     /// `inSearchEditor`: the active editor is a Search editor.
     SearchEditor,
     /// `notificationCenterVisible`.
@@ -1114,12 +1120,48 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Open Preview to the Side",
         shown: Shown::MarkdownText,
     },
+    PaletteCommand {
+        id: "markdown.showLockedPreviewToSide",
+        category: Some("Markdown"),
+        title: "Open Locked Preview to the Side",
+        shown: Shown::MarkdownText,
+    },
     PaletteCommand {
         id: "markdown.showSource",
         category: Some("Markdown"),
         title: "Open Source File",
         shown: Shown::MarkdownPreview,
     },
+    PaletteCommand {
+        id: "markdown.reopenAsPreview",
+        category: Some("Markdown"),
+        title: "Open as Preview",
+        shown: Shown::MarkdownText,
+    },
+    PaletteCommand {
+        id: "markdown.reopenAsSource",
+        category: Some("Markdown"),
+        title: "Reopen as source file",
+        shown: Shown::MarkdownInPlace,
+    },
+    PaletteCommand {
+        id: "markdown.togglePreview",
+        category: Some("Markdown"),
+        title: "Toggle Preview",
+        shown: Shown::MarkdownFile,
+    },
+    PaletteCommand {
+        id: "markdown.preview.refresh",
+        category: Some("Markdown"),
+        title: "Refresh Preview",
+        shown: Shown::MarkdownAny,
+    },
+    PaletteCommand {
+        id: "markdown.preview.toggleLock",
+        category: Some("Markdown"),
+        title: "Toggle Preview Locking",
+        shown: Shown::MarkdownPreview,
+    },
 ];
 
 /// A command that matched: which, where its label matches, and how recently it was used.
@@ -1225,6 +1267,17 @@ impl Shell {
             Shown::MarkdownText => self
                 .active_text_doc()
                 .is_some_and(|doc| is_markdown(doc.language_id)),
+            Shown::MarkdownInPlace => {
+                self.palette_shows(Shown::MarkdownPreview, cx)
+                    && self.palette_shows(Shown::MarkdownFile, cx)
+            }
+            Shown::MarkdownFile => self
+                .active_doc()
+                .is_some_and(|doc| doc.preview.is_none() && is_markdown(doc.language_id)),
+            Shown::MarkdownAny => {
+                self.palette_shows(Shown::MarkdownText, cx)
+                    || self.palette_shows(Shown::MarkdownPreview, cx)
+            }
             Shown::MarkdownPreview => {
                 matches!(self.active_pane(), Some(PaneContent::Markdown(_)))
             }
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index ad7377a..b0b7f00 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -955,6 +955,30 @@ const COMMANDS: &[(&str, Command)] = &[
         "markdown.showPreviewToSide",
         Command::Window(Shell::show_preview_to_side),
     ),
+    (
+        "markdown.showLockedPreviewToSide",
+        Command::Window(Shell::show_locked_preview_to_side),
+    ),
+    (
+        "markdown.reopenAsPreview",
+        Command::Window(Shell::reopen_as_preview),
+    ),
+    (
+        "markdown.reopenAsSource",
+        Command::Window(Shell::reopen_as_source),
+    ),
+    (
+        "markdown.togglePreview",
+        Command::Window(Shell::toggle_preview),
+    ),
+    (
+        "markdown.preview.refresh",
+        Command::Window(Shell::refresh_previews),
+    ),
+    (
+        "markdown.preview.toggleLock",
+        Command::Window(Shell::toggle_preview_lock),
+    ),
     ("markdown.showSource", Command::Window(Shell::show_source)),
     // `status_pickers.rs`.
     (
diff --git a/crates/ui/src/editors/dnd.rs b/crates/ui/src/editors/dnd.rs
index 5978472..3d4cf0a 100644
--- a/crates/ui/src/editors/dnd.rs
+++ b/crates/ui/src/editors/dnd.rs
@@ -232,6 +232,7 @@ impl Shell {
         }
         if copy {
             self.open_in_group(to, id, true, window, cx);
+            self.copy_pane(id, from, to, window, cx);
             if let Some(group) = self.editors.group_mut(to) {
                 group.model.move_editor(&id, index);
             }
@@ -274,6 +275,7 @@ impl Shell {
         };
         if copy {
             self.open_in_group(target, id, true, window, cx);
+            self.copy_pane(id, from, target, window, cx);
         } else {
             self.move_editor_at(id, from, target, None, window, cx);
         }
diff --git a/crates/ui/src/editors/groups.rs b/crates/ui/src/editors/groups.rs
index 0f61239..61e2032 100644
--- a/crates/ui/src/editors/groups.rs
+++ b/crates/ui/src/editors/groups.rs
@@ -53,6 +53,7 @@ impl Shell {
         let new = self.editors.add_group(source, direction, sizing);
         if let Some(id) = editor {
             self.open_in_group(new, id, true, window, cx);
+            self.copy_pane(id, source, new, window, cx);
         }
         self.focus_group(new, window, cx);
     }
@@ -71,6 +72,7 @@ impl Shell {
             .and_then(|group| group.model.active().copied());
         if let Some(id) = active {
             self.open_in_group(to, id, true, window, cx);
+            self.copy_pane(id, from, to, window, cx);
         }
     }
 
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
index 2b24123..9349acc 100644
--- a/crates/ui/src/editors/menu.rs
+++ b/crates/ui/src/editors/menu.rs
@@ -12,6 +12,7 @@ use settings::Value;
 use super::grid::Direction;
 use super::part::{DocId, GroupId};
 use crate::context_menu::{MenuItem, entries};
+use crate::editors::panes::PaneContent;
 use crate::files::Document;
 use crate::icons;
 use crate::keymap;
@@ -151,14 +152,28 @@ impl Shell {
                 icon: icons::FILE_CODE,
             }];
         }
-        if doc.pane_in(group).is_none() && is_markdown(doc.language_id) {
+        if !is_markdown(doc.language_id) {
+            return Vec::new();
+        }
+        if doc.pane_in(group).is_some() {
             return vec![TitleAction {
+                command: "markdown.reopenAsSource",
+                alt: None,
+                icon: icons::FILE_CODE,
+            }];
+        }
+        vec![
+            TitleAction {
                 command: "markdown.showPreviewToSide",
                 alt: Some("markdown.showPreview"),
                 icon: icons::BOOK_OPEN,
-            }];
-        }
-        Vec::new()
+            },
+            TitleAction {
+                command: "markdown.reopenAsPreview",
+                alt: None,
+                icon: icons::EYE,
+            },
+        ]
     }
 
     /// A click on the More Actions of a group.
@@ -191,7 +206,15 @@ impl Shell {
                 "workbench.action.toggleMaximizeEditorGroup",
             ));
         }
-        let entries = entries(vec![close, vec![preview], operations]);
+        let mut markdown = Vec::new();
+        if matches!(self.group_pane(group), Some(PaneContent::Markdown(_))) {
+            markdown.push(item("Refresh Preview", "markdown.preview.refresh"));
+            markdown.push(item(
+                "Toggle Preview Locking",
+                "markdown.preview.toggleLock",
+            ));
+        }
+        let entries = entries(vec![markdown, close, vec![preview], operations]);
         let active = self
             .editors
             .group(group)
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index c0e5d6e..12c2620 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -616,6 +616,23 @@ impl Shell {
         self.group_focused(group, window, cx);
     }
 
+    /// A file is opened, and not only its tab chosen: its text shows, not a preview in its place.
+    pub(crate) fn activate_as_text(
+        &mut self,
+        id: DocId,
+        focus: bool,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        self.activate_editor(id, false, window, cx);
+        if self.show_as_text(self.editors.active_group, id, cx) {
+            self.editor_changed(window, cx);
+        }
+        if focus {
+            self.focus_active_editor(window, cx);
+        }
+    }
+
     /// Something in a group took the keyboard.
     pub(crate) fn group_focused(
         &mut self,
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 7cadef4..641b731 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -368,7 +368,7 @@ impl Shell {
             if focus_editor {
                 self.keep_editor_of(id, cx);
             }
-            self.activate_editor(id, focus_editor, window, cx);
+            self.activate_as_text(id, focus_editor, window, cx);
             return;
         }
         self.editor_takes_focus = focus_editor;
@@ -696,7 +696,7 @@ pub async fn open(
         if focus {
             shell.keep_editor_of(id, cx);
         }
-        shell.activate_editor(id, focus, window, cx);
+        shell.activate_as_text(id, focus, window, cx);
         Some(())
     });
     if !matches!(shown, Ok(None)) {
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 3734ff3..f738d36 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -18,6 +18,9 @@ pub const REFRESH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0
 /// Lucide's `copy`.
 pub const COPY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>"##;
 
+/// Lucide's `eye`, for a file shown as its preview.
+pub const EYE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/></svg>"##;
+
 /// Lucide's `file-code`, for the text of a preview.
 pub const FILE_CODE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 12.5 8 15l2 2.5"/><path d="m14 12.5 2 2.5-2 2.5"/></svg>"##;
 
diff --git a/crates/ui/src/markdown_preview/images.rs b/crates/ui/src/markdown_preview/images.rs
index 31417bb..ba6c06d 100644
--- a/crates/ui/src/markdown_preview/images.rs
+++ b/crates/ui/src/markdown_preview/images.rs
@@ -175,9 +175,20 @@ impl MarkdownPreview {
     /// Another program changed a file: an image of it loads again.
     pub fn file_changed(&mut self, path: &Path, cx: &mut Context<Self>) {
         let source = Source::File(path.to_owned());
-        if !self.images.loads.contains_key(&source) {
-            return;
+        if self.images.loads.contains_key(&source) {
+            self.load_again(source, cx);
         }
+    }
+
+    /// All images load again, those of the web too.
+    pub fn reload_images(&mut self, cx: &mut Context<Self>) {
+        let sources: Vec<Source> = self.images.loads.keys().cloned().collect();
+        for source in sources {
+            self.load_again(source, cx);
+        }
+    }
+
+    fn load_again(&mut self, source: Source, cx: &mut Context<Self>) {
         let picture = pictures::load(source.clone(), cx);
         let of = source.clone();
         let task = cx.spawn(async move |preview, cx| {
diff --git a/crates/ui/src/markdown_preview/sync.rs b/crates/ui/src/markdown_preview/sync.rs
index 42121f7..83214f1 100644
--- a/crates/ui/src/markdown_preview/sync.rs
+++ b/crates/ui/src/markdown_preview/sync.rs
@@ -37,9 +37,11 @@ pub(super) struct Sync {
     /// The space above what is in each piece.
     pub above: Vec<f32>,
     /// The line that was last at the top: `#line`.
-    pub line: Option<f64>,
+    line: Option<f64>,
     /// A line to show at the top once it is known where it is, and how often that was tried.
     revealing: Option<(f64, usize)>,
+    /// The user scrolled here, and the text does not know it yet.
+    unseen: Option<f64>,
     /// The user scrolled since the last frame.
     pub scrolled: Rc<Cell<bool>>,
     /// The line of the cursor in the text.
@@ -250,10 +252,22 @@ impl MarkdownPreview {
             && let Some(line) = self.top_line()
         {
             self.sync.line = Some(line);
+            self.sync.unseen = Some(line);
             cx.emit(PreviewEvent::Scrolled(line));
         }
     }
 
+    /// The line that is at the top.
+    pub fn line(&self) -> Option<f64> {
+        self.sync.line
+    }
+
+    /// `getPreviousStaticEditorLineByUri`: where the user scrolled to, for the text that shows
+    /// next. Only once.
+    pub fn take_scrolled_line(&mut self) -> Option<f64> {
+        self.sync.unseen.take()
+    }
+
     /// Whether [`Self::drawn`] has something to do.
     pub(super) fn wants_drawn(&self) -> bool {
         self.sync.revealing.is_some() || self.sync.scrolled.get()
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 1f38847..e1f8ea7 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -127,6 +127,9 @@ pub fn is_markdown(language_id: &str) -> bool {
     )
 }
 
+/// The id of the editor that shows a Markdown file as its preview, in the file's own tab.
+pub const PREVIEW_EDITOR: &str = "vscode.markdown.preview.editor";
+
 /// Whether a file is Markdown, by its name.
 pub fn is_markdown_file(path: &Path) -> bool {
     is_markdown(file_icons::language_id(path, None))
@@ -143,6 +146,147 @@ impl Shell {
         self.preview_of_editor(true, false, window, cx);
     }
 
+    /// `markdown.showLockedPreviewToSide`
+    pub fn show_locked_preview_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.preview_of_editor(true, true, window, cx);
+    }
+
+    /// `markdown.preview.toggleLock`: the active preview stays at its file, or follows again.
+    pub fn toggle_preview_lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (_, Some(id)) = self.command_target() else {
+            return;
+        };
+        let Some(tab) = self.doc_mut(id).and_then(|doc| doc.preview.as_mut()) else {
+            return;
+        };
+        tab.locked = !tab.locked;
+        self.close_redundant_previews(id, window, cx);
+        self.update_title(window, cx);
+        cx.notify();
+    }
+
+    /// `markdown.preview.refresh`: all previews read their file and their images again.
+    pub fn refresh_previews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let previews: Vec<_> = self
+            .documents
+            .iter()
+            .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
+            .map(|(pane, source)| match &pane.content {
+                PaneContent::Markdown(preview) => (preview.clone(), source),
+            })
+            .collect();
+        for (preview, source) in previews {
+            preview.update(cx, |preview, cx| preview.reload_images(cx));
+            self.feed_preview(&preview, &source, window, cx);
+        }
+    }
+
+    /// `markdown.reopenAsPreview`: the tab shows the preview of its file in place of the text.
+    pub fn reopen_as_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let line = match self.doc(id) {
+            Some(doc) if doc.pane_in(group).is_none() && is_markdown(doc.language_id) => doc
+                .view_in(group)
+                .and_then(|view| view.read(cx).visible_line()),
+            _ => return,
+        };
+        self.show_as_preview(group, id, line, window, cx);
+        self.focus_group(group, window, cx);
+    }
+
+    /// `markdown.reopenAsSource`: the tab shows the text of its file again.
+    pub fn reopen_as_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        if self.show_as_text(group, id, cx) {
+            self.focus_group(group, window, cx);
+        }
+    }
+
+    /// `markdown.togglePreview`
+    pub fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        if self.doc(id).is_some_and(|doc| doc.pane_in(group).is_some()) {
+            self.reopen_as_source(window, cx);
+        } else {
+            self.reopen_as_preview(window, cx);
+        }
+    }
+
+    /// Puts a preview in place of a file's text in a group, with this line at the top.
+    pub(crate) fn show_as_preview(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        line: Option<f64>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let pane = self.markdown_pane(id, group, window, cx);
+        let PaneContent::Markdown(preview) = pane.content.clone();
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        let source = doc.resource();
+        doc.panes.push(pane);
+        self.feed_preview(&preview, &source, window, cx);
+        self.previews_saw(&source, cx);
+        if let Some(line) = line {
+            preview.update(cx, |preview, cx| preview.reveal_line(line, cx));
+        }
+        cx.notify();
+    }
+
+    /// Takes the preview of a file's text away in a group. The text goes to where the user
+    /// scrolled in the preview. Returns whether there was one; a preview with a tab of its own
+    /// stays.
+    pub(crate) fn show_as_text(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        cx: &mut Context<Self>,
+    ) -> bool {
+        let Some(doc) = self.doc_mut(id).filter(|doc| doc.preview.is_none()) else {
+            return false;
+        };
+        let Some(at) = doc.panes.iter().position(|pane| pane.group == group) else {
+            return false;
+        };
+        let PaneContent::Markdown(preview) = doc.panes.remove(at).content;
+        let line = preview.update(cx, |preview, _| preview.take_scrolled_line());
+        if let (Some(line), Some(view)) = (line, doc.view_in(group)) {
+            view.update(cx, |view, cx| view.show_line_at_top(line, cx));
+        }
+        cx.notify();
+        true
+    }
+
+    /// A tab opened in another group too: it shows the preview there when it does here.
+    pub(crate) fn copy_pane(
+        &mut self,
+        id: DocId,
+        from: GroupId,
+        to: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        if doc.is_singleton() || doc.pane_in(to).is_some() {
+            return;
+        }
+        if let Some(PaneContent::Markdown(preview)) = doc.pane_in(from) {
+            let line = preview.read(cx).line();
+            self.show_as_preview(to, id, line, window, cx);
+        }
+    }
+
     /// `showPreview` of the file a command works on. In a preview it shows the file.
     fn preview_of_editor(
         &mut self,
@@ -157,11 +301,12 @@ impl Shell {
         let Some(doc) = self.doc(id) else {
             return;
         };
-        if doc.pane_in(group).is_some() {
+        // With no text editor active, VS Code shows the source.
+        if self.editors.menu_editor.is_none() && doc.pane_in(group).is_some() {
             self.show_source(window, cx);
             return;
         }
-        let source = doc.resource();
+        let source = doc.preview_source();
         if self.editors.active_group != group {
             self.focus_group(group, window, cx);
         }
@@ -663,6 +808,7 @@ impl Shell {
             self.editors.active_group
         };
         if let Some(id) = self.doc_of(source).map(|doc| doc.id) {
+            self.show_as_text(group, id, cx);
             self.activate_editor_in(group, id, true, window, cx);
             if let (Some(selection), Some(view)) = (selection, self.active_view()) {
                 view.update(cx, |view, cx| select_in(view, selection, cx));
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 00a4c52..e83478c 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -21,6 +21,7 @@ use crate::active_theme;
 use crate::activity_bar::{self, ActivityItem};
 use crate::context_menu::ContextMenu;
 use crate::editors::group_model::ModelOptions;
+use crate::editors::panes::PaneContent;
 use crate::editors::part::{DocId, EditorPart, GroupId};
 use crate::explorer::{Explorer, ExplorerEvent};
 use crate::files::Document;
@@ -34,6 +35,7 @@ use crate::notifications::model::{ItemId, Notification};
 use crate::notifications::{Notifications, NotificationsEvent};
 use crate::panel::{self, PanelAction};
 use crate::parts;
+use crate::previews::PREVIEW_EDITOR;
 use crate::quick_access::{Closing, QuickInput};
 use crate::sashes::SashDrag;
 use crate::search_view::SearchView;
@@ -439,6 +441,8 @@ impl Shell {
             context.set("resourceLangId", doc.language_id);
             if doc.preview.is_some() {
                 context.set("activeWebviewPanelId", "markdown.preview");
+            } else if let Some(PaneContent::Markdown(_)) = self.active_pane() {
+                context.set("activeCustomEditorId", PREVIEW_EDITOR);
             }
         }
         if self.active_editor_is_pinned() {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): a Markdown file as its preview in its own tab, locked previews and refresh
```

### Task 10: Links and anchors of the preview go where they go in VS Code

Commits on `wip/p26-plan`: `e71ae0f` (tests) and `3cea693` (feat(ui): the links and anchors of the Markdown preview).

`#heading` scrolls to the heading, a Markdown file shows in the preview or in the editor (`markdown.preview.openMarkdownLinks`), another file opens at its `#L3,5`, and an address of the web opens in the browser. Other schemes do nothing.

**Files:**
- Create: `crates/ui/src/links.rs`
- Modify: `crates/markdown/src/html.rs`, `crates/markdown/src/lib.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/sync.rs`, `crates/ui/src/pictures.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`
- Test: `crates/ui/src/links.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 8's `reveal_line`; Task 9's `show_as_preview`; Task 5's `pictures::resolve`.
- Produces: in `links.rs`: `enum Target`, `scheme(href) -> Option<String>`, `resolve(href, document, root) -> Option<Target>`, `selection_of(fragment) -> Option<Selection>`; `markdown::line_of_id(blocks, id) -> Option<usize>`; `MarkdownPreview::reveal_id()`, `wait_for()`; `pictures::path_of()`; `Shell::open_preview_link(preview, href, …)`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index b39bf43..4e30811 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -27,6 +27,7 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
+mod links;
 mod markdown_preview;
 mod notifications;
 mod open_recent;
diff --git a/crates/ui/src/links.rs b/crates/ui/src/links.rs
new file mode 100644
index 0000000..819d874
--- /dev/null
+++ b/crates/ui/src/links.rs
@@ -0,0 +1,84 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    // `openDocumentLink.test.ts`
+
+    #[test]
+    fn recognizes_absolute_links_without_treating_relative_links_as_uris() {
+        assert_eq!(
+            scheme("https://github.com/microsoft/vscode/issues/123").as_deref(),
+            Some("https")
+        );
+        assert_eq!(
+            scheme("agent-host-session://copilotcli/session-id?chat=chat-id").as_deref(),
+            Some("agent-host-session")
+        );
+        assert_eq!(
+            scheme("file:///workspace/readme.md").as_deref(),
+            Some("file")
+        );
+        assert_eq!(scheme("C:/workspace/readme.md"), None);
+        assert_eq!(scheme(r"C:\workspace\readme.md"), None);
+        assert_eq!(scheme("./readme.md"), None);
+    }
+
+    #[test]
+    fn converts_link_positions_and_ranges_to_selections() {
+        let select = |fragment: &str| {
+            selection_of(fragment).map(|selection| {
+                let (anchor, head) = (selection.anchor, selection.head);
+                [anchor.line, anchor.column, head.line, head.column]
+            })
+        };
+        assert_eq!(select("4,5"), Some([4, 5, 4, 5]));
+        assert_eq!(select("L6,7-L8,9"), Some([6, 7, 8, 9]));
+        assert_eq!(select("12"), Some([12, 1, 12, 1]));
+        assert_eq!(select("l12-14"), Some([12, 1, 14, 1]));
+        // Backwards.
+        assert_eq!(select("L8,9-L6,7"), Some([6, 7, 8, 9]));
+        assert_eq!(select("L0"), None);
+        assert_eq!(select("L3-L0"), None);
+        assert_eq!(select("usage"), None);
+        assert_eq!(select("L1,"), None);
+    }
+
+    #[test]
+    fn resolves_absolute_external_links() {
+        let document = Path::new("/workspace/readme.md");
+        let href = "https://example.com/docs#section";
+        assert_eq!(
+            resolve(href, Some(document), None),
+            Some(Target::External(href.to_owned()))
+        );
+        assert_eq!(resolve("vscode:extension/a", Some(document), None), None);
+    }
+
+    // `urlToUri.test.ts`: "Absolute File" and "Relative File". Its addresses of the web are not
+    // changed at all here.
+
+    #[test]
+    fn a_file_is_relative_to_the_document() {
+        let root = Path::new(if cfg!(windows) { r"C:\root" } else { "/root" });
+        let document = root.join("home").join("readme.md");
+        let path = |href: &str| match resolve(href, Some(&document), Some(root)) {
+            Some(Target::Path { path, fragment }) => (path, fragment),
+            other => panic!("{other:?}"),
+        };
+        let absolute = if cfg!(windows) {
+            "file:///C:/root/test.txt"
+        } else {
+            "file:///root/test.txt"
+        };
+        assert_eq!(path(absolute), (root.join("test.txt"), None));
+        assert_eq!(
+            path("./file.ext"),
+            (document.with_file_name("file.ext"), None)
+        );
+        assert_eq!(
+            path("../a%20b.md#caf%C3%A9"),
+            (root.join("a b.md"), Some("café".to_owned()))
+        );
+        assert_eq!(path("/docs/#"), (root.join("docs"), None));
+    }
+}
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 933617e..8485486 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -513,3 +513,102 @@ fn the_text_takes_the_line_of_the_preview_only_once(cx: &mut TestAppContext) {
     assert!(lines[0].is_some());
     assert_eq!(lines[1], None);
 }
+
+/// Clicks a link of the preview. The links of these tests are in centered text, where each word
+/// is an element.
+fn follow(cx: &mut VisualTestContext, href: &str) {
+    let name = format!("markdown-link-{href}");
+    click(cx, Box::leak(name.into_boxed_str()));
+}
+
+fn linked_setup(json: &str) -> Setup {
+    let setup = markdown_setup();
+    let fill = "x\n\n".repeat(60);
+    let links = "<p align=center><a href=\"#usage\">u</a> <a href=\"other.md#end\">o</a> \
+                 <a href=\"b.txt#L1,2-L1,3\">b</a> <a href=\"src\">s</a> <a href=\"other\">m</a> \
+                 <a href=\"https://example.com/a\">w</a></p>";
+    fs::write(
+        setup.path("README.md"),
+        format!("{links}\n\n{fill}# Usage\n\n{fill}"),
+    )
+    .unwrap();
+    fs::write(
+        setup.path("other.md"),
+        format!("# Other\n\n{fill}## End\n\n{fill}"),
+    )
+    .unwrap();
+    user_settings(&setup, json);
+    setup
+}
+
+#[gpui::test]
+fn a_link_in_the_page_scrolls_the_preview_and_the_text(cx: &mut TestAppContext) {
+    let setup = linked_setup("{}");
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    follow(cx, "#usage");
+    let page = top(cx, "markdown-preview");
+    assert!(near(top(cx, "markdown-text-Usage"), page));
+    assert_eq!(visible_line(&shell, cx), 122.0);
+}
+
+#[gpui::test]
+fn a_link_to_a_markdown_file_shows_it_in_the_preview(cx: &mut TestAppContext) {
+    let setup = linked_setup("{}");
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    cx.simulate_keystrokes("ctrl-k v");
+    cx.run_until_parked();
+    follow(cx, "other.md#end");
+    assert_eq!(groups(&shell, cx), [["README.md"], ["Preview other.md"]]);
+    let page = top(cx, "markdown-preview");
+    assert!(near(top(cx, "markdown-text-End"), page));
+
+    // From a file shown as its preview: a tab that is shown so too. The link needs no `.md`.
+    run(&shell, cx, "workbench.action.closeGroup");
+    run(&shell, cx, "markdown.togglePreview");
+    follow(cx, "other");
+    assert_eq!(active(&shell, cx).as_deref(), Some("other.md"));
+    assert!(shows(cx, "markdown-text-Other"));
+    assert!(shell.read_with(cx, |shell, _| shell.active_pane().is_some()));
+}
+
+#[gpui::test]
+fn a_link_to_another_file_opens_it_at_its_place(cx: &mut TestAppContext) {
+    let setup = linked_setup("{}");
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showPreview");
+    follow(cx, "b.txt#L1,2-L1,3");
+    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
+    let selection = shell.read_with(cx, |shell, cx| {
+        shell.active_view().unwrap().read(cx).editor.selections()[0]
+    });
+    let (start, end) = (Position::new(1, 2), Position::new(1, 3));
+    assert_eq!(selection, Selection::new(start, end));
+
+    run(&shell, cx, "workbench.action.openEditorAtIndex2");
+    follow(cx, "https://example.com/a");
+    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/a"));
+    follow(cx, "src");
+    let selected = shell.read_with(cx, |shell, cx| shell.explorer.read(cx).target_paths());
+    assert_eq!(selected, [setup.path("src")]);
+}
+
+#[gpui::test]
+fn links_can_open_in_the_editor_and_at_the_side(cx: &mut TestAppContext) {
+    let setup = linked_setup(
+        r#"{ "markdown.preview.openMarkdownLinks": "inEditor", "markdown.links.openLocation": "beside" }"#,
+    );
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showPreview");
+    follow(cx, "other.md#end");
+    assert_eq!(
+        groups(&shell, cx),
+        [vec!["README.md", "Preview other.md"], vec!["other.md"]]
+    );
+    let line = shell.read_with(cx, |shell, cx| {
+        let view = shell.active_view().unwrap();
+        view.read(cx).editor.selections()[0].head.line
+    });
+    assert_eq!(line, 123);
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib -- links previews`.
Expect: does not compile: "cannot find function `scheme` in this scope", and the same for `resolve`, `selection_of`, `Path` and `Target`.

Commit the tests alone:

```text
test(ui): the links and anchors of the Markdown preview
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/markdown/src/html.rs b/crates/markdown/src/html.rs
index 7618510..53242a0 100644
--- a/crates/markdown/src/html.rs
+++ b/crates/markdown/src/html.rs
@@ -141,6 +141,30 @@ pub struct Image {
     pub link: Option<Arc<Link>>,
 }
 
+/// The line of the block that a link to `#id` goes to: that of its heading, or of the text that
+/// the anchor is in.
+pub fn line_of_id(blocks: &[Block], id: &str) -> Option<usize> {
+    blocks.iter().find_map(|block| {
+        let inside = match &block.kind {
+            BlockKind::Quote(blocks) => line_of_id(blocks, id),
+            BlockKind::List(list) => list.items.iter().find_map(|item| {
+                line_of_id(&item.blocks, id).map(|line| line.max(item.line.unwrap_or(line)))
+            }),
+            BlockKind::Table(table) => table
+                .rows
+                .iter()
+                .flat_map(|row| &row.cells)
+                .find_map(|cell| line_of_id(&cell.blocks, id)),
+            BlockKind::Details(details) => {
+                line_of_id(&details.summary, id).or_else(|| line_of_id(&details.blocks, id))
+            }
+            _ => None,
+        };
+        let here = block.ids.iter().any(|other| other == id);
+        inside.or_else(|| here.then_some(block.line).flatten())
+    })
+}
+
 /// Reads the HTML of a preview.
 pub fn read(html: &str) -> Vec<Block> {
     let dom = parse_document(RcDom::default(), ParseOpts::default()).one(html);
diff --git a/crates/markdown/src/lib.rs b/crates/markdown/src/lib.rs
index f92f06c..d30188f 100644
--- a/crates/markdown/src/lib.rs
+++ b/crates/markdown/src/lib.rs
@@ -12,7 +12,7 @@ mod slug;
 
 pub use html::{
     Align, Block, BlockKind, Cell, Details, Image, Inline, Item, Length, Link, List, Row, Style,
-    Table,
+    Table, line_of_id,
 };
 pub use lines::{Drawn, Lines, line_at, offset_of};
 pub use render::render;
diff --git a/crates/ui/src/links.rs b/crates/ui/src/links.rs
index 819d874..39c0779 100644
--- a/crates/ui/src/links.rs
+++ b/crates/ui/src/links.rs
@@ -1,3 +1,89 @@
+//! Where a link of a Markdown preview goes, from VS Code 1.150.0's
+//! `extensions/markdown-language-features/src/util/openDocumentLink.ts` (MIT, Copyright (c)
+//! Microsoft Corporation).
+
+use std::path::{Path, PathBuf};
+
+use buffer::{Position, Selection};
+use percent_encoding::percent_decode_str;
+
+use crate::pictures::path_of;
+
+/// What a link leads to, before it is known whether a file or a folder is there.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Target {
+    /// An address for the browser or the mail program.
+    External(String),
+    Path {
+        path: PathBuf,
+        /// What is after the `#`.
+        fragment: Option<String>,
+    },
+}
+
+/// `getAbsoluteUri`: the scheme of a link that is a whole address. A Windows path has none.
+pub fn scheme(href: &str) -> Option<String> {
+    let (scheme, rest) = href.split_once(':')?;
+    let mut letters = scheme.chars();
+    let valid = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
+        && letters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
+    let drive = scheme.len() == 1 && rest.starts_with(['/', '\\']);
+    (valid && !drive).then(|| scheme.to_ascii_lowercase())
+}
+
+/// `resolveDocumentLink`: what the link of a document leads to. `None`: a scheme that is not
+/// opened from a preview, or a path with nothing to be relative to.
+pub fn resolve(href: &str, document: Option<&Path>, root: Option<&Path>) -> Option<Target> {
+    match scheme(href).as_deref() {
+        Some("http" | "https" | "mailto") => return Some(Target::External(href.to_owned())),
+        Some("file") | None => {}
+        Some(_) => return None,
+    }
+    let fragment = href
+        .split_once('#')
+        .map(|(_, fragment)| {
+            percent_decode_str(fragment)
+                .decode_utf8_lossy()
+                .into_owned()
+        })
+        .filter(|fragment| !fragment.is_empty());
+    // A file that was never saved is at the top of the open folder.
+    let nowhere = root.map(|root| root.join("Untitled"));
+    let path = path_of(href, document.or(nowhere.as_deref()), root)?;
+    Some(Target::Path { path, fragment })
+}
+
+/// `getSelectionFromLocationFragment`: `L12`, `12,3` or `L12-L14` as what it selects.
+pub fn selection_of(fragment: &str) -> Option<Selection> {
+    let place = |text: &str| -> Option<(usize, Option<usize>)> {
+        let number = |digits: &str| {
+            let digits = Some(digits).filter(|digits| !digits.is_empty())?;
+            digits
+                .chars()
+                .all(|c| c.is_ascii_digit())
+                .then(|| digits.parse().ok())?
+        };
+        let text = text.strip_prefix(['L', 'l']).unwrap_or(text);
+        match text.split_once(',') {
+            Some((line, column)) => Some((number(line)?, Some(number(column)?))),
+            None => Some((number(text)?, None)),
+        }
+    };
+    let (start, end) = match fragment.split_once('-') {
+        Some((start, end)) => (place(start)?, Some(place(end)?)),
+        None => (place(fragment)?, None),
+    };
+    let position = |(line, column): (usize, Option<usize>)| {
+        (line > 0).then(|| Position::new(line, column.unwrap_or(1).max(1)))
+    };
+    let start = position(start)?;
+    let end = match end {
+        Some(end) => position(end)?,
+        None => start,
+    };
+    Some(Selection::new(start.min(end), start.max(end)))
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index 2d826f8..bb88cb1 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -28,6 +28,7 @@ use gpui::{
     Render, Size, Task, Window, canvas, div, list, point, prelude::*, px, rgba,
 };
 use markdown::{Align, Block, BlockKind, Inline, Link, Style};
+use percent_encoding::percent_decode_str;
 use settings::MarkdownPreviewOptions;
 
 use crate::active_theme;
@@ -177,6 +178,7 @@ impl MarkdownPreview {
         self.sync.above = vec![0.0; self.pieces.len()];
         self.columns.borrow_mut().clear();
         self.forget_parts();
+        self.reveal_wanted_id(cx);
         self.hovered_link = None;
         self.load_images(cx);
         self.color_code(cx);
@@ -199,7 +201,10 @@ impl MarkdownPreview {
         let end = end.saturating_sub(1);
         let top = self.list.logical_scroll_top();
         self.list.splice(start..old - end, new - end - start);
-        if (start..old - end).contains(&top.item_ix) {
+        if top.item_ix == 0 && top.offset_in_item == px(0.0) {
+            // At the top it stays there, whatever comes before what was first.
+            self.list.scroll_to(top);
+        } else if (start..old - end).contains(&top.item_ix) {
             self.list.scroll_to(ListOffset {
                 item_ix: top.item_ix.min(new - end - 1),
                 offset_in_item: top.offset_in_item,
@@ -229,6 +234,11 @@ impl MarkdownPreview {
         self.read_text(cx);
     }
 
+    /// The text is on its way: lines and headings to show wait for it.
+    pub fn wait_for(&mut self, reading: Task<()>) {
+        self.reading = Some(reading);
+    }
+
     fn read_text(&mut self, cx: &mut Context<Self>) {
         let Some(text) = self.text.clone() else {
             return;
@@ -316,6 +326,11 @@ impl MarkdownPreview {
     }
 
     fn open_link(&mut self, link: &Link, _window: &mut Window, cx: &mut Context<Self>) {
+        if let Some(id) = link.href.strip_prefix('#') {
+            let id = percent_decode_str(id).decode_utf8_lossy().into_owned();
+            self.reveal_id(id, cx);
+            return;
+        }
         cx.emit(PreviewEvent::OpenLink(link.href.clone()));
     }
 
diff --git a/crates/ui/src/markdown_preview/sync.rs b/crates/ui/src/markdown_preview/sync.rs
index 83214f1..59b8699 100644
--- a/crates/ui/src/markdown_preview/sync.rs
+++ b/crates/ui/src/markdown_preview/sync.rs
@@ -9,7 +9,7 @@ use std::rc::Rc;
 use gpui::{
     AnyElement, Context, ListOffset, Pixels, SharedString, canvas, div, prelude::*, px, rgba,
 };
-use markdown::{Block, BlockKind, Drawn, Lines, line_at, offset_of};
+use markdown::{Block, BlockKind, Drawn, Lines, line_at, line_of_id, offset_of};
 
 use super::blocks::Painter;
 use super::{MarkdownPreview, Piece, PreviewEvent, code};
@@ -40,6 +40,10 @@ pub(super) struct Sync {
     line: Option<f64>,
     /// A line to show at the top once it is known where it is, and how often that was tried.
     revealing: Option<(f64, usize)>,
+    /// The user went there, by a link in the page: the text goes too.
+    followed: bool,
+    /// A heading or an anchor to show once the text is read.
+    wanted_id: Option<String>,
     /// The user scrolled here, and the text does not know it yet.
     unseen: Option<f64>,
     /// The user scrolled since the last frame.
@@ -198,6 +202,30 @@ impl MarkdownPreview {
         }
     }
 
+    /// Shows the heading or the anchor with this id at the top, as a browser does with `#id`. The
+    /// text that is being read can have it.
+    pub fn reveal_id(&mut self, id: String, cx: &mut Context<Self>) {
+        self.sync.wanted_id = Some(id);
+        if self.reading.is_none() {
+            self.reveal_wanted_id(cx);
+        }
+    }
+
+    pub(super) fn reveal_wanted_id(&mut self, cx: &mut Context<Self>) {
+        let Some(id) = self.sync.wanted_id.take() else {
+            return;
+        };
+        let line = match line_of_id(&self.blocks, &id) {
+            Some(line) => line as f64,
+            None if id.is_empty() || id.eq_ignore_ascii_case("top") => 0.0,
+            None => return,
+        };
+        self.sync.revealing = Some((line, 0));
+        self.sync.followed = true;
+        self.go_to_revealed(cx);
+        cx.notify();
+    }
+
     /// `scrollToRevealSourceLine`
     fn go_to_revealed(&mut self, cx: &mut Context<Self>) {
         let Some((line, tries)) = self.sync.revealing else {
@@ -209,6 +237,7 @@ impl MarkdownPreview {
         }
         if line <= 0.0 {
             self.sync.revealing = None;
+            self.arrived();
             self.scroll_to_offset(0.0, cx);
             return;
         }
@@ -243,6 +272,14 @@ impl MarkdownPreview {
         };
         self.sync.revealing = None;
         self.scroll_to_offset(offset.max(1.0), cx);
+        self.arrived();
+    }
+
+    /// The line to show is at the top. The text goes there too when a link led to it.
+    fn arrived(&mut self) {
+        if std::mem::take(&mut self.sync.followed) {
+            self.sync.scrolled.set(true);
+        }
     }
 
     /// After a frame: goes on to the line to show, and tells where the user scrolled to.
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 0705952..81a1621 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -13,6 +13,8 @@ use gpui::http_client::AsyncBody;
 use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, Task};
 use percent_encoding::percent_decode_str;
 
+use crate::links::scheme;
+
 /// The largest file that is read: 128 MiB.
 const MAX_FILE: u64 = 128 * 1024 * 1024;
 
@@ -38,42 +40,46 @@ pub struct Picture {
 /// Where the image of a document is. `document` is the document's file and `root` the open
 /// folder. `None`: it is not allowed, or nothing we know.
 pub fn resolve(src: &str, document: Option<&Path>, root: Option<&Path>) -> Option<Source> {
-    let scheme = src
-        .split_once(':')
-        .map(|(scheme, _)| scheme.to_ascii_lowercase())
-        .filter(|scheme| {
-            !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
-        });
-    let path = match scheme.as_deref() {
+    match scheme(src).as_deref() {
         // The content security policy of `strict`: `img-src 'self' https: data:`.
         Some("https") => return Some(Source::Web(src.to_owned())),
         Some("data") => return Some(Source::Data(src.to_owned())),
-        Some("file") => {
-            let path = decoded(&src["file:".len()..]);
-            // `/C:/a.png` is `C:/a.png`.
-            let path = path.trim_start_matches('/');
-            PathBuf::from(path)
-        }
+        Some("file") | None => {}
         Some(_) => return None,
-        None => {
-            let path = decoded(src);
-            let folder = document?.parent()?;
-            match path.strip_prefix(['/', '\\']) {
-                // From the open folder, if the document is in it.
-                Some(rest) => root
-                    .filter(|root| folder.starts_with(root))
-                    .unwrap_or(folder)
-                    .join(rest.trim_start_matches(['/', '\\'])),
-                None => folder.join(path),
-            }
-        }
-    };
-    let path = normalized(&path);
+    }
+    let path = path_of(src, document, root)?;
     roots(document?, root)
         .is_some_and(|root| path.starts_with(root))
         .then_some(Source::File(path))
 }
 
+/// The file that an address in a document names: a `file:` address or a path, from the document
+/// or, with a `/` at its start, from the open folder.
+pub fn path_of(address: &str, document: Option<&Path>, root: Option<&Path>) -> Option<PathBuf> {
+    let path = if scheme(address).is_some() {
+        let path = decoded(address.split_once(':')?.1);
+        // `/C:/a.png` is `C:/a.png`.
+        let short = path.trim_start_matches('/');
+        PathBuf::from(if short.get(1..2) == Some(":") {
+            short.to_owned()
+        } else {
+            format!("/{short}")
+        })
+    } else {
+        let path = decoded(address);
+        let folder = document?.parent()?;
+        match path.strip_prefix(['/', '\\']) {
+            // From the open folder, if the document is in it.
+            Some(rest) => root
+                .filter(|root| folder.starts_with(root))
+                .unwrap_or(folder)
+                .join(rest.trim_start_matches(['/', '\\'])),
+            None => folder.join(path),
+        }
+    };
+    Some(normalized(&path))
+}
+
 /// `getMarkdownLocalResourceRoots`: the images of a document come from the open folder, or, for a
 /// document outside of it, from the document's own folder.
 fn roots<'a>(document: &'a Path, root: Option<&'a Path>) -> Option<&'a Path> {
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index e1f8ea7..1f117dc 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -8,7 +8,7 @@ use std::path::{Path, PathBuf};
 use backend::FileChange;
 use buffer::{Eol, Position, Selection};
 use editor::Affinity;
-use gpui::{AppContext, Context, Entity, EntityId, Window};
+use gpui::{AppContext, AsyncWindowContext, Context, Entity, EntityId, WeakEntity, Window};
 use state::Resource;
 
 use crate::editor_view::EditorView;
@@ -18,6 +18,7 @@ use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
 use crate::files::{Document, Loaded, load};
 use crate::go_to_file::select_in;
+use crate::links::{self, Target};
 use crate::markdown_preview::{MarkdownPreview, PreviewEvent};
 use crate::shell::Shell;
 
@@ -440,11 +441,7 @@ impl Shell {
         cx: &mut Context<Self>,
     ) {
         match event {
-            PreviewEvent::OpenLink(href) => {
-                if href.starts_with("https:") || href.starts_with("http:") {
-                    cx.open_url(href);
-                }
-            }
+            PreviewEvent::OpenLink(href) => self.open_preview_link(preview, href, window, cx),
             PreviewEvent::Refresh => {
                 if let Some((_, source)) = self.previewed(preview) {
                     self.feed_preview(preview, &source, window, cx);
@@ -465,6 +462,61 @@ impl Shell {
         }
     }
 
+    /// `#onDidClickPreviewLink`
+    fn open_preview_link(
+        &mut self,
+        preview: &Entity<MarkdownPreview>,
+        href: &str,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some((id, source)) = self.previewed(preview) else {
+            return;
+        };
+        let document = match &source {
+            Resource::File(path) => Some(path.as_path()),
+            Resource::Untitled(_) => None,
+        };
+        let root = self
+            .workspace
+            .as_ref()
+            .map(|workspace| workspace.folder.as_path());
+        let (path, fragment) = match links::resolve(href, document, root) {
+            Some(Target::External(address)) => {
+                cx.open_url(&address);
+                return;
+            }
+            Some(Target::Path { path, fragment }) => (path, fragment),
+            None => return,
+        };
+        let backend = self.backend.clone();
+        self.start(window, cx, async move |shell, cx| {
+            let mut path = path;
+            let mut is_folder = false;
+            match backend.stat(&path).await {
+                Ok(stat) => is_folder = stat.is_folder,
+                // `[a](notes)` is `notes.md`.
+                Err(_) if path.extension().is_none() => {
+                    let with_extension = path.with_extension("md");
+                    if backend.stat(&with_extension).await.is_ok() {
+                        path = with_extension;
+                    }
+                }
+                Err(_) => {}
+            }
+            if is_folder {
+                let _ = shell.update_in(cx, |shell, window, cx| {
+                    shell.show_explorer(window, cx);
+                    shell
+                        .explorer
+                        .update(cx, |explorer, cx| explorer.reveal_file(&path, cx));
+                });
+            } else {
+                open_linked_file(&shell, id, path, fragment, cx).await;
+            }
+        });
+    }
+
     /// The tab a preview is in, and the file it shows.
     fn previewed(&self, preview: &Entity<MarkdownPreview>) -> Option<(DocId, Resource)> {
         let doc = self.documents.iter().find(|doc| {
@@ -664,6 +716,17 @@ impl Shell {
         cx.notify();
     }
 
+    /// Shows a heading or an anchor in the preview of a tab.
+    fn reveal_in_preview(&self, id: DocId, fragment: Option<String>, cx: &mut Context<Self>) {
+        let pane = self.doc(id).and_then(|doc| {
+            doc.pane_in(self.editors.active_group)
+                .or_else(|| doc.pane_in(doc.group))
+        });
+        if let (Some(PaneContent::Markdown(preview)), Some(fragment)) = (pane, fragment) {
+            preview.update(cx, |preview, cx| preview.reveal_id(fragment, cx));
+        }
+    }
+
     /// The previews of a file know where its views are now.
     fn previews_saw(&mut self, source: &Resource, cx: &mut Context<Self>) {
         let Some(id) = self.doc_of(source).map(|doc| doc.id) else {
@@ -719,15 +782,15 @@ impl Shell {
             return;
         };
         let weak = preview.downgrade();
-        cx.spawn_in(window, async move |shell, cx| {
+        let reading = cx.spawn_in(window, async move |shell, cx| {
             let loaded = load(&shell, &path, false, cx).await;
             // Fails only when the preview is gone.
             let _ = weak.update(cx, |preview, cx| match loaded {
                 Ok(loaded) => preview.set_text(loaded.into_buffer(), cx),
                 Err(_) => preview.not_found(&path, cx),
             });
-        })
-        .detach();
+        });
+        preview.update(cx, |preview, _| preview.wait_for(reading));
     }
 
     /// A Markdown file got the keyboard: the previews that follow show it.
@@ -822,5 +885,81 @@ impl Shell {
     }
 }
 
+/// A link of the preview in the tab `from` leads to a file: a Markdown file shows in the preview,
+/// another one in an editor.
+async fn open_linked_file(
+    shell: &WeakEntity<Shell>,
+    from: DocId,
+    path: PathBuf,
+    fragment: Option<String>,
+    cx: &mut AsyncWindowContext,
+) {
+    let in_place = shell.update_in(cx, |shell, window, cx| {
+        let options = &shell.settings.markdown_preview;
+        let in_preview = options.open_links_in_preview && is_markdown_file(&path);
+        let beside = options.open_links_beside;
+        if in_preview && shell.doc(from).is_some_and(|doc| doc.preview.is_some()) {
+            // `update`, also when it is the file it shows.
+            shell.update_preview(from, Resource::File(path.clone()), None, window, cx);
+            shell.reveal_in_preview(from, fragment.clone(), cx);
+            return None;
+        }
+        if !in_preview {
+            // Where its text shows already, or by `markdown.links.openLocation`.
+            let shown = shell.doc_by_path(&path).and_then(|id| {
+                let doc = shell.doc(id)?;
+                shell.editors.ids().into_iter().find(|group| {
+                    let has = shell
+                        .editors
+                        .group(*group)
+                        .is_some_and(|group| group.model.contains(&id));
+                    has && doc.pane_in(*group).is_none()
+                })
+            });
+            let group = match shown {
+                Some(group) => group,
+                None if beside => shell.side_group(),
+                None => shell.editors.active_group,
+            };
+            shell.editors.activate_group(group);
+        }
+        shell.open_pinned = Some(false);
+        Some(in_preview)
+    });
+    let Ok(Some(in_preview)) = in_place else {
+        return;
+    };
+    crate::files::open(shell, path.clone(), false, cx).await;
+    // Fails only when the window is gone.
+    let _ = shell.update_in(cx, |shell, window, cx| {
+        shell.open_pinned = None;
+        let Some(id) = shell.doc_by_path(&path) else {
+            return;
+        };
+        if in_preview {
+            let group = shell.editors.active_group;
+            shell.show_as_preview(group, id, None, window, cx);
+            shell.reveal_in_preview(id, fragment, cx);
+            shell.focus_active_editor(window, cx);
+            return;
+        }
+        let (Some(fragment), Some(view)) = (fragment, shell.active_view()) else {
+            return;
+        };
+        let selection = links::selection_of(&fragment).or_else(|| {
+            // A heading of the file.
+            let blocks = is_markdown_file(&path).then(|| {
+                let text = view.read(cx).editor.buffer().text();
+                markdown::parse(&text, &markdown::Options::default())
+            });
+            let start = Position::new(markdown::line_of_id(&blocks?, &fragment)? + 1, 1);
+            Some(Selection::new(start, start))
+        });
+        if let Some(selection) = selection {
+            view.update(cx, |view, cx| select_in(view, selection, cx));
+        }
+    });
+}
+
 #[cfg(test)]
 mod tests;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib -- links previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): the links and anchors of the Markdown preview
```

### Task 11: Images open in the tabs of their files

Commits on `wip/p26-plan`: `8686ebd` (tests) and `e81f8b9` (feat(ui): images in the tabs of their files).

An image file of the types that VS Code opens (an AVIF, which GPUI cannot decode, shows as a broken image) shows as a picture on a checkerboard, made smaller to fit. Its `Document` has `image_only`: no text, never saved. It is read again when it changes on disk, and a broken one offers to open as text. An SVG opens as text, as in VS Code.

**Files:**
- Create: `crates/ui/src/image_previews.rs`, `crates/ui/src/image_viewer.rs`, `crates/ui/src/image_viewer/tests.rs`
- Modify: `crates/ui/src/colors.rs`, `crates/ui/src/editors/panes.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/auto_save.rs`, `crates/ui/src/files/encoding_picker.rs`, `crates/ui/src/files/outside.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/pictures.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/image_viewer.rs`, `crates/ui/src/image_viewer/tests.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 7's `Pane`; Task 5's `Picture` and `decode`.
- Produces: in `image_viewer.rs`: `struct ImageViewer` (`new(path, backend, cx)`, `set_path()`, `files_changed()`), `enum ViewerEvent { OpenAsText }`; in `image_previews.rs`: `is_image_file()`, `Document::has_text()`, `load_for_tab(shell, path, create, cx) -> Result<Loaded, String>`, `Shell::add_image_pane()`, `images_changed()`, `image_moved()`; `PaneContent::Image`, `PaneContent::markdown()`, `image()`; `Document.image_only`, `Loaded::image()`; `pictures::decode(bytes, svg)`; `Colors.image_checker`. `show_again` keeps the file's tabs in the other groups, which it lost before.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/image_viewer.rs b/crates/ui/src/image_viewer.rs
new file mode 100644
index 0000000..87c2771
--- /dev/null
+++ b/crates/ui/src/image_viewer.rs
@@ -0,0 +1,2 @@
+#[cfg(test)]
+mod tests;
diff --git a/crates/ui/src/image_viewer/tests.rs b/crates/ui/src/image_viewer/tests.rs
new file mode 100644
index 0000000..9d5c3e8
--- /dev/null
+++ b/crates/ui/src/image_viewer/tests.rs
@@ -0,0 +1,268 @@
+//! Images in the tabs of their files, through the window as the user works it.
+
+use std::fs;
+
+use gpui::{Bounds, Entity, Modifiers, TestAppContext, VisualTestContext};
+
+use super::*;
+use crate::editors::tests::{Setup, active, open, setup, start, tabs, text};
+use crate::shell::Shell;
+
+/// A bitmap of this size, all in one color.
+pub(crate) fn bitmap(width: u32, height: u32) -> Vec<u8> {
+    let row = (width * 3).div_ceil(4) * 4;
+    let mut bytes = b"BM".to_vec();
+    for number in [54 + row * height, 0, 54, 40, width, height, 0x0018_0001, 0] {
+        bytes.extend(number.to_le_bytes());
+    }
+    bytes.extend([0; 20]);
+    bytes.resize((54 + row * height) as usize, 0x80);
+    bytes
+}
+
+/// The project of the editors' tests with a small image, a wide one and one that is broken.
+fn image_setup() -> Setup {
+    let setup = setup();
+    fs::write(setup.path("small.bmp"), bitmap(40, 20)).unwrap();
+    fs::write(setup.path("wide.bmp"), bitmap(3000, 1000)).unwrap();
+    fs::write(setup.path("broken.png"), "not an image").unwrap();
+    setup
+}
+
+fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
+    cx.debug_bounds(name)
+        .unwrap_or_else(|| panic!("no element {name}"))
+}
+
+/// The size the image shows at.
+fn image_size(cx: &mut VisualTestContext) -> (f32, f32) {
+    let size = bounds(cx, "image-viewer-image").size;
+    (size.width.as_f32(), size.height.as_f32())
+}
+
+fn click(cx: &mut VisualTestContext, name: &'static str) {
+    let at = bounds(cx, name).center();
+    cx.simulate_click(at, Modifiers::none());
+    cx.run_until_parked();
+}
+
+fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str) {
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| assert!(shell.run(command, window, cx)));
+    });
+    cx.run_until_parked();
+}
+
+/// Another program changed files.
+fn changed(shell: &Entity<Shell>, cx: &mut VisualTestContext, changes: &[FileChange]) {
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| shell.files_changed(changes, window, cx));
+    });
+    cx.executor().advance_clock(RELOAD_DELAY);
+    cx.run_until_parked();
+}
+
+#[test]
+fn an_image_is_made_smaller_to_fit_and_never_larger() {
+    assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
+    assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
+    assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
+    assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
+}
+
+#[gpui::test]
+fn an_image_shows_in_its_tab_in_the_middle(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["a.txt", "small.bmp"]);
+    assert_eq!(tabs(&shell, cx), ["a.txt", "small.bmp"]);
+    assert_eq!(image_size(cx), (40.0, 20.0));
+    let view = bounds(cx, "image-viewer");
+    let image = bounds(cx, "image-viewer-image");
+    assert_eq!(image.center(), view.center());
+    // Nothing of a text editor, not even in the status bar.
+    assert!(cx.debug_bounds("editor").is_none());
+    assert!(cx.debug_bounds("status-selection").is_none());
+
+    // A wide one keeps 10 pixels at its sides, and its shape.
+    open(&shell, cx, &setup.path("wide.bmp"));
+    let (width, height) = image_size(cx);
+    assert!((width - (view.size.width.as_f32() - 20.0)).abs() < 0.5);
+    assert!((height - width / 3.0).abs() < 0.5);
+
+    // Opened again, it is the same tab.
+    open(&shell, cx, &setup.path("small.bmp"));
+    assert_eq!(tabs(&shell, cx), ["a.txt", "small.bmp", "wide.bmp"]);
+    assert_eq!(image_size(cx), (40.0, 20.0));
+}
+
+/// `mediaPreviewEditorInputs.test.ts`: "is a read-only resource editor for the image preview".
+#[gpui::test]
+fn an_image_is_never_saved_as_text(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    run(&shell, cx, "workbench.action.files.save");
+    cx.simulate_input("x");
+    run(&shell, cx, "workbench.action.files.save");
+    assert_eq!(
+        fs::read(setup.path("small.bmp")).unwrap(),
+        bitmap(40, 20),
+        "the file is as it was"
+    );
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    assert!(!cx.has_pending_prompt());
+    assert!(tabs(&shell, cx).is_empty());
+}
+
+#[gpui::test]
+fn a_split_shows_the_image_in_both_groups(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    run(&shell, cx, "workbench.action.splitEditor");
+    let shown = shell.read_with(cx, |shell, _| {
+        let groups = shell.group_ids();
+        let panes = groups.iter().map(|group| shell.group_pane(*group));
+        panes.filter(|pane| pane.is_some()).count()
+    });
+    assert_eq!(shown, 2);
+    // The first goes, the other stays.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    assert_eq!(tabs(&shell, cx), ["small.bmp"]);
+    assert_eq!(image_size(cx), (40.0, 20.0));
+}
+
+/// `imagePreviewEditor.test.ts`: "reloads an image that changes while it is loading".
+#[gpui::test]
+fn an_image_that_changes_is_read_again(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    let path = setup.path("small.bmp");
+    let change = |kind| FileChange {
+        path: path.clone(),
+        kind,
+    };
+    fs::write(&path, bitmap(60, 30)).unwrap();
+    changed(&shell, cx, &[change(ChangeKind::Updated)]);
+    assert_eq!(image_size(cx), (60.0, 30.0));
+
+    // Gone: it still shows, struck through in its tab.
+    fs::remove_file(&path).unwrap();
+    changed(&shell, cx, &[change(ChangeKind::Deleted)]);
+    assert_eq!(image_size(cx), (60.0, 30.0));
+    let deleted = |cx: &mut VisualTestContext| {
+        shell.read_with(cx, |shell, _| shell.active_doc().unwrap().deleted)
+    };
+    assert!(deleted(cx));
+    // There again, with nothing to save.
+    fs::write(&path, bitmap(80, 40)).unwrap();
+    changed(&shell, cx, &[change(ChangeKind::Added)]);
+    assert_eq!(image_size(cx), (80.0, 40.0));
+    assert!(!deleted(cx));
+
+    // Not an image any more: it says so, until it is one again.
+    fs::write(&path, "text").unwrap();
+    changed(&shell, cx, &[change(ChangeKind::Updated)]);
+    assert!(cx.debug_bounds("image-viewer-message").is_some());
+    fs::write(&path, bitmap(40, 20)).unwrap();
+    changed(&shell, cx, &[change(ChangeKind::Updated)]);
+    assert_eq!(image_size(cx), (40.0, 20.0));
+}
+
+/// `mediaPreviewEditorInputs.test.ts`: "follows renamed files", and `imagePreviewEditor.test.ts`:
+/// "a pending reload does not replace a newer image".
+#[gpui::test]
+fn a_file_that_is_renamed_is_read_under_its_new_name(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    let (from, to) = (setup.path("small.bmp"), setup.path("other.bmp"));
+    let change = |path: &std::path::Path| FileChange {
+        path: path.to_owned(),
+        kind: ChangeKind::Updated,
+    };
+    // A reading of the old name waits; the new one takes its place.
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.files_changed(&[change(&from)], window, cx);
+        });
+    });
+    fs::rename(&from, &to).unwrap();
+    fs::write(&from, bitmap(10, 10)).unwrap();
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx));
+    });
+    cx.executor().advance_clock(RELOAD_DELAY);
+    cx.run_until_parked();
+    assert_eq!(active(&shell, cx).as_deref(), Some("other.bmp"));
+    assert_eq!(image_size(cx), (40.0, 20.0));
+    fs::write(&to, bitmap(60, 30)).unwrap();
+    changed(&shell, cx, &[change(&to)]);
+    assert_eq!(image_size(cx), (60.0, 30.0));
+}
+
+/// `mediaPreviewErrors.test.ts`: "replaces standalone previews and opens previews shown in diffs
+/// separately".
+#[gpui::test]
+fn a_broken_image_can_open_as_text(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["broken.png"]);
+    assert!(cx.debug_bounds("image-viewer-image").is_none());
+    assert!(cx.debug_bounds("image-viewer-message").is_some());
+    run(&shell, cx, "workbench.action.splitEditor");
+    let button = bounds(cx, "image-viewer-open-text").center();
+    cx.simulate_click(button, Modifiers::none());
+    cx.run_until_parked();
+    // In both groups, with the keyboard.
+    assert!(cx.debug_bounds("image-viewer").is_none());
+    for group in shell.read_with(cx, |shell, _| shell.group_ids()) {
+        shell.read_with(cx, |shell, _| assert!(shell.group_view(group).is_some()));
+    }
+    cx.simulate_input("x");
+    assert_eq!(text(&shell, cx), "xnot an image");
+    run(&shell, cx, "workbench.action.files.save");
+    let saved = fs::read_to_string(setup.path("broken.png")).unwrap();
+    assert_eq!(saved, "xnot an image");
+}
+
+#[gpui::test]
+fn a_binary_file_does_not_open_as_text(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    fs::write(setup.path("binary.png"), [0, 1, 2, 0, 0, 3]).unwrap();
+    let (shell, cx) = start(cx, &setup, &["binary.png"]);
+    click(cx, "image-viewer-open-text");
+    let (message, _) = cx.pending_prompt().unwrap();
+    assert_eq!(message, "Could not open 'binary.png'.");
+    cx.simulate_prompt_answer("OK");
+    cx.run_until_parked();
+    assert_eq!(tabs(&shell, cx), ["binary.png"]);
+    assert!(cx.debug_bounds("image-viewer-message").is_some());
+}
+
+#[gpui::test]
+fn an_image_that_is_not_there_does_not_open(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &[]);
+    let path = setup.path("none.png");
+    cx.update(|window, cx| {
+        shell.update(cx, |shell, cx| {
+            shell.open_from_explorer(path.clone(), true, window, cx);
+        });
+    });
+    cx.run_until_parked();
+    let (message, _) = cx.pending_prompt().unwrap();
+    assert_eq!(message, "Could not open 'none.png'.");
+    cx.simulate_prompt_answer("OK");
+    cx.run_until_parked();
+    assert!(tabs(&shell, cx).is_empty());
+    // From the command line it is a new file with this name, as with any other.
+    open(&shell, cx, &path);
+    assert_eq!(text(&shell, cx), "");
+}
+
+#[gpui::test]
+fn a_drawing_opens_as_text(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    fs::write(setup.path("a.svg"), "<svg/>").unwrap();
+    let (shell, cx) = start(cx, &setup, &["a.svg"]);
+    assert_eq!(text(&shell, cx), "<svg/>");
+    assert!(cx.debug_bounds("image-viewer").is_none());
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 4e30811..3585e8f 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -25,6 +25,7 @@ mod go_to_file;
 mod go_to_symbol;
 mod goto_line;
 mod icons;
+mod image_viewer;
 mod keymap;
 mod layout;
 mod links;
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 8485486..5bc6e8d 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -505,7 +505,8 @@ fn the_text_takes_the_line_of_the_preview_only_once(cx: &mut TestAppContext) {
     cx.simulate_keystrokes("pagedown");
     cx.run_until_parked();
     let lines = cx.update(|_, cx| {
-        let PaneContent::Markdown(preview) = shell.read(cx).active_pane().unwrap().clone();
+        let pane = shell.read(cx).active_pane().unwrap().clone();
+        let preview = pane.markdown().unwrap();
         preview.update(cx, |preview, _| {
             [preview.take_scrolled_line(), preview.take_scrolled_line()]
         })
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib -- image previews`.
Expect: does not compile: "cannot find function `fit` in this scope", and the same for `FileChange`, `ChangeKind`, `Pixels` and `RELOAD_DELAY`, and "no method named `markdown` found for enum `PaneContent`".

Commit the tests alone:

```text
test(ui): images in the tabs of their files
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 873a41b..9ef2dbf 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -549,6 +549,8 @@ pub struct Colors {
     pub markdown_line_strong: u32,
     pub markdown_active_block: u32,
     pub markdown_hover_block: u32,
+    /// Every other square of the checkerboard behind an image.
+    pub image_checker: u32,
     pub icon_passed: u32,
     pub editor_error_fg: u32,
     /// Buttons after the first, as in a notification; the border of every button (0 for none).
@@ -751,6 +753,7 @@ impl Colors {
             markdown_line_strong: opaque(BORDER_HOVER),
             markdown_active_block: opaque(BORDER_STRONG),
             markdown_hover_block: opaque(BORDER_HOVER),
+            image_checker: opaque(SURFACE_ELEVATED),
             icon_passed: opaque(SUCCESS),
             editor_error_fg: opaque(ERROR),
             button_border: 0,
@@ -807,6 +810,11 @@ impl Colors {
             ThemeKind::Light => [0x0000002e, 0x000000b0, 0x00000026, 0x00000066],
             _ => [foreground, foreground, 0xffa000b3, 0xffa000ff],
         };
+        // `imagePreview.css`: rgb(230) for light themes, rgb(20) for the others.
+        let image_checker = match theme.kind {
+            ThemeKind::Light | ThemeKind::HighContrastLight => 0xe6e6e6ff,
+            _ => 0x141414ff,
+        };
         Colors {
             title_bar_bg,
             title_bar_fg: color("titleBar.activeForeground"),
@@ -983,6 +991,7 @@ impl Colors {
             markdown_line_strong,
             markdown_active_block,
             markdown_hover_block,
+            image_checker,
             icon_passed: color("testing.iconPassed"),
             editor_error_fg: color("editorError.foreground"),
             button_border: color("button.border"),
diff --git a/crates/ui/src/editors/panes.rs b/crates/ui/src/editors/panes.rs
index 43aafcd..37e3a18 100644
--- a/crates/ui/src/editors/panes.rs
+++ b/crates/ui/src/editors/panes.rs
@@ -9,6 +9,7 @@ use gpui::{
 
 use super::part::{DocId, GroupId};
 use crate::files::Document;
+use crate::image_viewer::ImageViewer;
 use crate::markdown_preview::MarkdownPreview;
 use crate::shell::Shell;
 
@@ -23,24 +24,42 @@ pub struct Pane {
 #[derive(Clone)]
 pub enum PaneContent {
     Markdown(Entity<MarkdownPreview>),
+    Image(Entity<ImageViewer>),
 }
 
 impl PaneContent {
+    pub fn markdown(&self) -> Option<&Entity<MarkdownPreview>> {
+        match self {
+            PaneContent::Markdown(preview) => Some(preview),
+            PaneContent::Image(_) => None,
+        }
+    }
+
+    pub fn image(&self) -> Option<&Entity<ImageViewer>> {
+        match self {
+            PaneContent::Image(viewer) => Some(viewer),
+            PaneContent::Markdown(_) => None,
+        }
+    }
+
     pub fn focus(&self, cx: &App) -> FocusHandle {
         match self {
             PaneContent::Markdown(preview) => preview.focus_handle(cx),
+            PaneContent::Image(viewer) => viewer.focus_handle(cx),
         }
     }
 
     pub fn entity_id(&self) -> EntityId {
         match self {
             PaneContent::Markdown(preview) => preview.entity_id(),
+            PaneContent::Image(viewer) => viewer.entity_id(),
         }
     }
 
     pub fn element(&self) -> AnyElement {
         match self {
             PaneContent::Markdown(preview) => preview.clone().into_any_element(),
+            PaneContent::Image(viewer) => viewer.clone().into_any_element(),
         }
     }
 }
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 12c2620..04df0cd 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -696,6 +696,9 @@ impl Shell {
                 subscriptions,
             });
         }
+        if self.doc(id).is_some_and(|doc| doc.image_only) {
+            self.add_image_pane(id, group, window, cx);
+        }
     }
 
     /// A file's view in a group goes. When it was the file's first view, a view in another group
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 641b731..296695a 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -26,6 +26,7 @@ use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
 use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
+use crate::image_previews::load_for_tab;
 use crate::notifications::model::{Action, Actions, ItemId, Notification, Severity};
 use crate::shell::Shell;
 use editor::Editor;
@@ -73,6 +74,8 @@ pub struct Document {
     pub search: Option<crate::search_editor::SearchEditor>,
     /// A preview of another file, in a tab of its own. It has no text: `view` is empty.
     pub preview: Option<crate::previews::PreviewTab>,
+    /// It shows as an image, and its text was not read: `view` is empty.
+    pub image_only: bool,
     /// What shows in place of the text, by group.
     pub panes: Vec<crate::editors::panes::Pane>,
     /// What the previews of the file last saw of its views.
@@ -104,6 +107,8 @@ pub(crate) struct Loaded {
     encoding: Encoding,
     exact: bool,
     on_disk: Expected,
+    /// An image, whose text is not read.
+    image: bool,
 }
 
 impl Loaded {
@@ -118,6 +123,16 @@ impl Loaded {
             encoding: Encoding::UTF8,
             exact: true,
             on_disk: Expected::Missing,
+            image: false,
+        }
+    }
+
+    /// An image file, as it is on disk.
+    pub(crate) fn image(on_disk: Expected) -> Self {
+        Self {
+            on_disk,
+            image: true,
+            ..Self::new("", Eol::Lf)
         }
     }
 }
@@ -217,7 +232,7 @@ impl Document {
     }
 }
 
-fn name(path: &Path) -> String {
+pub(crate) fn name(path: &Path) -> String {
     let name = path.file_name().unwrap_or(path.as_os_str());
     name.to_string_lossy().into_owned()
 }
@@ -344,10 +359,11 @@ impl Shell {
             };
             let language = Language::for_path(&path);
             doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
-            doc.path = Some(path);
+            doc.path = Some(path.clone());
             for view in doc.views() {
                 view.update(cx, |view, cx| view.set_language(language, cx));
             }
+            self.image_moved(id, &path, cx);
             self.back_up_moved(id, window, cx);
         }
         self.previews_moved(from, to, window, cx);
@@ -499,11 +515,14 @@ impl Shell {
         };
         let doc = self.document(id, path, untitled, loaded, window, cx);
         self.documents.push(doc);
+        if self.doc(id).is_some_and(|doc| doc.image_only) {
+            self.add_image_pane(id, self.editors.active_group, window, cx);
+        }
         id
     }
 
     /// Shows the file again in its tab, as it was read now.
-    fn show_again(
+    pub(crate) fn show_again(
         &mut self,
         id: DocId,
         loaded: Loaded,
@@ -514,13 +533,22 @@ impl Shell {
             return;
         };
         let (path, untitled) = (old.path.clone(), old.untitled.clone());
+        let (first, others) = (old.group, old.twins.iter().map(|twin| twin.group));
+        let others: Vec<GroupId> = others.collect();
         let focused = old.view.focus_handle(cx).contains_focused(window, cx);
         let (loaded, search) = split_search_file(path.as_deref(), loaded);
         let doc = self.document(id, path, untitled, loaded, window, cx);
         if let Some(old) = self.doc_mut(id) {
-            let panes = std::mem::take(&mut old.panes);
+            let mut panes = std::mem::take(&mut old.panes);
+            if old.image_only {
+                panes.clear();
+            }
             *old = doc;
             old.panes = panes;
+            old.group = first;
+        }
+        for group in others {
+            self.add_twin(group, id, window, cx);
         }
         if let Some(config) = search {
             self.attach_search_editor(id, Some(&config), window, cx);
@@ -566,6 +594,7 @@ impl Shell {
             backup: None,
             search: None,
             preview: None,
+            image_only: loaded.image,
             panes: Vec::new(),
             seen_by_previews: Default::default(),
             group: self.editors.active_group,
@@ -702,7 +731,7 @@ pub async fn open(
     if !matches!(shown, Ok(None)) {
         return;
     }
-    match load(shell, &path, create, cx).await {
+    match load_for_tab(shell, &path, create, cx).await {
         Ok(loaded) => {
             // Fails only when the window is gone.
             let _ = shell.update_in(cx, |shell, window, cx| {
@@ -744,6 +773,7 @@ pub(crate) async fn load(
             encoding: decoded.encoding,
             exact: decoded.exact,
             on_disk: Expected::Same(content.stat),
+            image: false,
         })
     })
     .await
@@ -873,7 +903,7 @@ async fn save_in(
     let start = shell.read_with(cx, |shell, cx| {
         let doc = shell.doc(id)?;
         // A preview has nothing to save.
-        if doc.preview.is_some() {
+        if !doc.has_text() {
             return None;
         }
         let needed =
diff --git a/crates/ui/src/files/auto_save.rs b/crates/ui/src/files/auto_save.rs
index 097f96e..633756d 100644
--- a/crates/ui/src/files/auto_save.rs
+++ b/crates/ui/src/files/auto_save.rs
@@ -164,6 +164,7 @@ impl Shell {
             encoding,
             exact,
             on_disk,
+            image: false,
         };
         let untitled = match &resource {
             Resource::Untitled(name) => Some(name.clone()),
diff --git a/crates/ui/src/files/encoding_picker.rs b/crates/ui/src/files/encoding_picker.rs
index 1f53e1e..469329e 100644
--- a/crates/ui/src/files/encoding_picker.rs
+++ b/crates/ui/src/files/encoding_picker.rs
@@ -218,6 +218,7 @@ async fn reopen(
                 encoding: decoded.encoding,
                 exact: decoded.exact,
                 on_disk: Expected::Same(content.stat),
+                image: false,
             })
         })
         .await;
diff --git a/crates/ui/src/files/outside.rs b/crates/ui/src/files/outside.rs
index 7ced689..3d9acaf 100644
--- a/crates/ui/src/files/outside.rs
+++ b/crates/ui/src/files/outside.rs
@@ -8,7 +8,7 @@
 use std::path::{Path, PathBuf};
 use std::time::Duration;
 
-use backend::{ChangeKind, Expected, FileChange, FileError, relative};
+use backend::{ChangeKind, Expected, FileChange, FileError, FileStat, relative};
 use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
 
 use crate::editors::part::DocId;
@@ -79,19 +79,26 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
                 let doc = shell.doc(open(shell)?)?;
                 let known = matches!(doc.on_disk, Expected::Same(known)
                     if known.modified == stat.modified && known.size == stat.size);
-                Some((known && !doc.deleted, doc.is_dirty(cx)))
+                Some((known && !doc.deleted, doc.is_dirty(cx), doc.has_text()))
             });
-            let Ok(Some((same, dirty))) = same else {
+            let Ok(Some((same, dirty, has_text))) = same else {
                 return;
             };
             if same {
                 return;
             }
-            if dirty {
-                // The changes stay; saving says that the file changed. It is there again.
+            if dirty || !has_text {
+                // The changes stay; saving says that the file changed. It is there again. An
+                // image reads itself (`Shell::images_changed`).
                 let _ = shell.update(cx, |shell, cx| {
                     if let Some(doc) = open(shell).and_then(|id| shell.doc_mut(id)) {
                         doc.deleted = false;
+                        if !has_text {
+                            doc.on_disk = Expected::Same(FileStat {
+                                modified: stat.modified,
+                                size: stat.size,
+                            });
+                        }
                     }
                     cx.notify();
                 });
@@ -129,7 +136,9 @@ async fn read_again(
     cx: &mut AsyncWindowContext,
 ) -> Result<(), FileError> {
     let start = shell.read_with(cx, |shell, _| {
-        let doc = shell.doc(shell.doc_by_path(path)?)?;
+        let doc = shell
+            .doc(shell.doc_by_path(path)?)
+            .filter(|doc| doc.has_text())?;
         Some((shell.backend.read(path), doc.encoding))
     });
     let Ok(Some((read, encoding))) = start else {
diff --git a/crates/ui/src/image_previews.rs b/crates/ui/src/image_previews.rs
new file mode 100644
index 0000000..bbbc9b3
--- /dev/null
+++ b/crates/ui/src/image_previews.rs
@@ -0,0 +1,151 @@
+//! Images in the tabs of their files, as VS Code 1.150.0's
+//! `src/vs/workbench/contrib/mediaPreview/browser/mediaPreview.contribution.ts` and
+//! `imagePreviewEditor.ts` open them (MIT, Copyright (c) Microsoft Corporation).
+
+use std::path::Path;
+
+use backend::{Expected, FileChange, FileError, FileStat};
+use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window, prelude::*};
+
+use crate::editors::panes::{Pane, PaneContent};
+use crate::editors::part::{DocId, GroupId};
+use crate::files::{Document, Loaded, ask, load, name};
+use crate::image_viewer::{ImageViewer, ViewerEvent};
+use crate::shell::Shell;
+
+/// `imagePreviewFilenamePattern`, without `svg`, whose priority is `option`: it opens as text.
+const IMAGES: [&str; 9] = [
+    "jpg", "jpe", "jpeg", "png", "bmp", "gif", "ico", "webp", "avif",
+];
+
+/// Whether the file opens as an image.
+pub fn is_image_file(path: &Path) -> bool {
+    path.extension().is_some_and(|extension| {
+        IMAGES
+            .iter()
+            .any(|image| extension.eq_ignore_ascii_case(image))
+    })
+}
+
+impl Document {
+    /// Whether its text is known: not in the tab of a preview, nor for an image.
+    pub fn has_text(&self) -> bool {
+        self.preview.is_none() && !self.image_only
+    }
+}
+
+/// Reads a file for a tab: its text, or for an image only that it is there.
+pub(crate) async fn load_for_tab(
+    shell: &WeakEntity<Shell>,
+    path: &Path,
+    create: bool,
+    cx: &AsyncWindowContext,
+) -> Result<Loaded, String> {
+    if !is_image_file(path) {
+        return load(shell, path, create, cx).await;
+    }
+    let stat = shell.read_with(cx, |shell, _| shell.backend.stat(path));
+    match stat.map_err(|error| error.to_string())?.await {
+        // A new file with this name.
+        Err(FileError::NotFound) if create => load(shell, path, create, cx).await,
+        Err(error) => Err(error.to_string()),
+        Ok(stat) => Ok(Loaded::image(Expected::Same(FileStat {
+            modified: stat.modified,
+            size: stat.size,
+        }))),
+    }
+}
+
+impl Shell {
+    /// Shows a file's image in a group in place of its text.
+    pub(crate) fn add_image_pane(
+        &mut self,
+        id: DocId,
+        group: GroupId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(path) = self.doc(id).and_then(|doc| doc.path.clone()) else {
+            return;
+        };
+        let backend = self.backend.clone();
+        let viewer = cx.new(|cx| ImageViewer::new(path, backend, cx));
+        let events = cx.subscribe_in(&viewer, window, |shell, viewer, event, window, cx| {
+            shell.viewer_event(viewer, *event, window, cx);
+        });
+        let content = PaneContent::Image(viewer);
+        let focus = self.follow_pane(id, &content, window, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            doc.panes.push(Pane {
+                group,
+                content,
+                _subscriptions: vec![events, focus],
+            });
+        }
+    }
+
+    fn viewer_event(
+        &mut self,
+        viewer: &Entity<ImageViewer>,
+        event: ViewerEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let doc = self.documents.iter().find(|doc| {
+            let mut panes = doc.panes.iter();
+            panes.any(|pane| pane.content.entity_id() == viewer.entity_id())
+        });
+        match event {
+            ViewerEvent::OpenAsText => {
+                if let Some(id) = doc.map(|doc| doc.id) {
+                    self.image_as_text(id, window, cx);
+                }
+            }
+        }
+    }
+
+    /// Reads a file that shows as an image as text, and shows that in all groups.
+    fn image_as_text(&mut self, id: DocId, window: &mut Window, cx: &mut Context<Self>) {
+        self.start(window, cx, async move |shell, cx| {
+            let path = shell.read_with(cx, |shell, _| shell.doc(id)?.path.clone());
+            let Ok(Some(path)) = path else { return };
+            match load(&shell, &path, false, cx).await {
+                Ok(loaded) => {
+                    // Fails only when the window is gone.
+                    let _ = shell.update_in(cx, |shell, window, cx| {
+                        shell.show_again(id, loaded, window, cx);
+                        shell.focus_active_editor(window, cx);
+                    });
+                }
+                Err(error) => {
+                    let message = format!("Could not open '{}'.", name(&path));
+                    ask(cx, &message, Some(&error), &["OK"]).await;
+                }
+            }
+        });
+    }
+
+    /// Other programs changed files: the images among them are read again.
+    pub(crate) fn images_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
+        for viewer in self.viewers(|_| true) {
+            viewer.update(cx, |viewer, cx| viewer.files_changed(changes, cx));
+        }
+    }
+
+    /// A file has another name: its images are read there from now on.
+    pub(crate) fn image_moved(&mut self, id: DocId, path: &Path, cx: &mut Context<Self>) {
+        for viewer in self.viewers(|doc| doc.id == id) {
+            viewer.update(cx, |viewer, cx| viewer.set_path(path.to_owned(), cx));
+        }
+    }
+
+    /// The images that show for these files.
+    fn viewers(&self, of: impl Fn(&Document) -> bool) -> Vec<Entity<ImageViewer>> {
+        self.documents
+            .iter()
+            .filter(|doc| of(doc))
+            .flat_map(|doc| &doc.panes)
+            .filter_map(|pane| pane.content.image().cloned())
+            .collect()
+    }
+}
diff --git a/crates/ui/src/image_viewer.rs b/crates/ui/src/image_viewer.rs
index 87c2771..839e57d 100644
--- a/crates/ui/src/image_viewer.rs
+++ b/crates/ui/src/image_viewer.rs
@@ -1,2 +1,277 @@
+//! The image preview: a picture in the tab of its file, as VS Code 1.150.0's
+//! `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts` and `imagePreviewEditor.ts` with
+//! `media/imagePreview.css` (MIT, Copyright (c) Microsoft Corporation). It is made smaller to fit,
+//! stands in the middle on a checkerboard, and is read again when its file changes.
+
 #[cfg(test)]
 mod tests;
+
+use std::cell::Cell;
+use std::path::PathBuf;
+use std::rc::Rc;
+use std::sync::Arc;
+use std::time::Duration;
+
+use backend::{Backend, ChangeKind, FileChange, relative};
+use gpui::{
+    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton,
+    ObjectFit, Pixels, Render, Size, Task, Window, canvas, checkerboard, div, img, prelude::*, px,
+    rgba,
+};
+
+use crate::active_theme;
+use crate::colors::Colors;
+use crate::pictures::{self, Picture};
+
+/// `#scheduleReload`: how long after a change the file is read again.
+const RELOAD_DELAY: Duration = Duration::from_millis(100);
+/// The space that stays around an image that is made smaller to fit.
+const FIT_MARGIN: f32 = 10.0;
+/// The side of a square of the checkerboard.
+const SQUARE: f32 = 8.0;
+/// `.monaco-editor-pane-placeholder`: the widest its text gets, and the space between its parts.
+const MESSAGE_WIDTH: f32 = 450.0;
+const MESSAGE_GAP: f32 = 10.0;
+
+/// What the window does for the viewer.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ViewerEvent {
+    /// "Open in Text Editor" was clicked.
+    OpenAsText,
+}
+
+pub struct ImageViewer {
+    focus: FocusHandle,
+    path: PathBuf,
+    backend: Arc<dyn Backend>,
+    /// The image, once it is read.
+    shown: Option<Picture>,
+    /// What was read is no image that can be shown.
+    failed: bool,
+    /// The file being read. A newer reading takes its place.
+    reading: Option<Task<()>>,
+    /// The size of the viewer, as it was last drawn.
+    view: Rc<Cell<Size<Pixels>>>,
+}
+
+impl ImageViewer {
+    pub fn new(path: PathBuf, backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Self {
+        cx.on_release(|viewer, cx| {
+            if let Some(shown) = viewer.shown.take() {
+                forget(shown, cx);
+            }
+        })
+        .detach();
+        let mut viewer = Self {
+            focus: cx.focus_handle(),
+            path,
+            backend,
+            shown: None,
+            failed: false,
+            reading: None,
+            view: Rc::default(),
+        };
+        viewer.read(None, cx);
+        viewer
+    }
+
+    /// The file has another name now.
+    pub fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
+        if self.path != path {
+            self.path = path;
+            self.read(None, cx);
+        }
+    }
+
+    /// Other programs changed files: the image is read again a moment after its own did. One that
+    /// was deleted still shows.
+    pub fn files_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
+        let changed = changes.iter().any(|change| {
+            change.kind != ChangeKind::Deleted && relative(&change.path, &self.path).is_some()
+        });
+        if changed {
+            self.read(Some(RELOAD_DELAY), cx);
+        }
+    }
+
+    /// Reads the file, in place of a reading that still runs.
+    fn read(&mut self, after: Option<Duration>, cx: &mut Context<Self>) {
+        let svg = cx.svg_renderer();
+        self.reading = Some(cx.spawn(async move |viewer, cx| {
+            if let Some(after) = after {
+                cx.background_executor().timer(after).await;
+            }
+            let Ok(read) = viewer.read_with(cx, |viewer, _| viewer.backend.read(&viewer.path))
+            else {
+                return;
+            };
+            let decoded = cx.background_spawn(async move {
+                let content = read.await.ok()?;
+                Some(pictures::decode(content.bytes, svg))
+            });
+            let decoded = decoded.await;
+            // Fails only when the viewer is gone.
+            let _ = viewer.update(cx, |viewer, cx| viewer.arrived(decoded, cx));
+        }));
+    }
+
+    /// The file was read: `None` when it could not be.
+    fn arrived(&mut self, decoded: Option<Result<Picture, String>>, cx: &mut Context<Self>) {
+        self.reading = None;
+        let picture = match decoded {
+            Some(Ok(picture)) => Some(picture),
+            // The image as it was stays.
+            None if self.shown.is_some() => return,
+            _ => None,
+        };
+        self.failed = picture.is_none();
+        if let Some(old) = std::mem::replace(&mut self.shown, picture) {
+            forget(old, cx);
+        }
+        cx.notify();
+    }
+
+    /// The width and height the image shows at.
+    fn shown_size(&self, picture: &Picture) -> (f32, f32) {
+        let view = self.view.get();
+        let scale = fit(
+            (view.width.as_f32(), view.height.as_f32()),
+            (picture.width, picture.height),
+        );
+        (picture.width * scale, picture.height * scale)
+    }
+
+    fn render_image(&self, colors: &Colors) -> Option<AnyElement> {
+        let picture = self.shown.as_ref()?;
+        let view = self.view.get();
+        // Its place is known once the viewer was drawn.
+        if view.width <= px(0.0) || view.height <= px(0.0) {
+            return None;
+        }
+        let (width, height) = self.shown_size(picture);
+        Some(
+            div()
+                .debug_selector(|| "image-viewer-image".into())
+                .absolute()
+                .left(px((view.width.as_f32() - width) / 2.0))
+                .top(px((view.height.as_f32() - height) / 2.0))
+                .w(px(width))
+                .h(px(height))
+                .bg(checkerboard(rgba(colors.image_checker), SQUARE))
+                .child(
+                    img(picture.image.clone())
+                        // The frames of a moving image are counted by it.
+                        .id("image-viewer-picture")
+                        .object_fit(ObjectFit::Fill)
+                        .size_full(),
+                )
+                .into_any_element(),
+        )
+    }
+
+    /// `#showError`, laid out as an editor's placeholder.
+    fn render_message(&self, colors: &Colors, cx: &mut Context<Self>) -> AnyElement {
+        let hover = colors.button_hover_bg;
+        div()
+            .debug_selector(|| "image-viewer-message".into())
+            .size_full()
+            .px_4()
+            .flex()
+            .flex_col()
+            .items_center()
+            .justify_center()
+            .gap(px(MESSAGE_GAP))
+            .child(
+                div()
+                    .max_w(px(MESSAGE_WIDTH))
+                    .text_size(px(14.0))
+                    .text_center()
+                    .child("An error occurred while loading the image."),
+            )
+            .child(
+                div()
+                    .id("image-viewer-open-text")
+                    .debug_selector(|| "image-viewer-open-text".into())
+                    .mx(px(5.0))
+                    .my(px(4.0))
+                    .px(px(8.0))
+                    .py(px(4.0))
+                    .border_1()
+                    .border_color(rgba(colors.button_border))
+                    .rounded(px(4.0))
+                    .bg(rgba(colors.button_bg))
+                    .text_color(rgba(colors.button_fg))
+                    .text_size(px(12.0))
+                    .line_height(px(16.0))
+                    .hover(move |style| style.bg(rgba(hover)))
+                    .child("Open in Text Editor")
+                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewerEvent::OpenAsText))),
+            )
+            .into_any_element()
+    }
+}
+
+/// How much an image is made smaller to fit in the viewer; never larger.
+fn fit(view: (f32, f32), image: (f32, f32)) -> f32 {
+    let part = |view: f32, image: f32| (view - 2.0 * FIT_MARGIN).max(0.0) / image.max(1.0);
+    part(view.0, image.0).min(part(view.1, image.1)).min(1.0)
+}
+
+/// Out of the memory of the graphics card, once this frame is drawn.
+fn forget(picture: Picture, cx: &mut App) {
+    cx.defer(move |cx| cx.drop_image(picture.image, None));
+}
+
+impl EventEmitter<ViewerEvent> for ImageViewer {}
+
+impl Focusable for ImageViewer {
+    fn focus_handle(&self, _: &App) -> FocusHandle {
+        self.focus.clone()
+    }
+}
+
+impl Render for ImageViewer {
+    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        let colors = active_theme::colors(cx);
+        let content = if self.failed {
+            Some(self.render_message(&colors, cx))
+        } else {
+            self.render_image(&colors)
+        };
+        let view = self.view.clone();
+        let viewer = cx.weak_entity();
+        div()
+            .id("image-viewer")
+            .debug_selector(|| "image-viewer".into())
+            .key_context("imagePreview")
+            .track_focus(&self.focus)
+            .on_mouse_down(
+                MouseButton::Left,
+                cx.listener(|viewer, _, window, cx| window.focus(&viewer.focus, cx)),
+            )
+            .relative()
+            .size_full()
+            .overflow_hidden()
+            .bg(rgba(colors.editor_bg))
+            .text_color(rgba(colors.editor_fg))
+            .child(
+                canvas(
+                    move |bounds, _, cx| {
+                        if view.replace(bounds.size) != bounds.size {
+                            // Drawn again, for the size it has now.
+                            cx.defer(move |cx| {
+                                // Fails only when the viewer is gone.
+                                let _ = viewer.update(cx, |_, cx| cx.notify());
+                            });
+                        }
+                    },
+                    |_, _, _, _| {},
+                )
+                .absolute()
+                .top_0()
+                .left_0()
+                .size_full(),
+            )
+            .children(content)
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 3585e8f..3015324 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -25,6 +25,7 @@ mod go_to_file;
 mod go_to_symbol;
 mod goto_line;
 mod icons;
+mod image_previews;
 mod image_viewer;
 mod keymap;
 mod layout;
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 81a1621..50ab86e 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -10,7 +10,7 @@ use std::sync::Arc;
 use base64::Engine;
 use futures::AsyncReadExt;
 use gpui::http_client::AsyncBody;
-use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, Task};
+use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, SvgRenderer, Task};
 use percent_encoding::percent_decode_str;
 
 use crate::links::scheme;
@@ -186,22 +186,27 @@ pub fn load(source: Source, cx: &App) -> Task<Result<Picture, String>> {
                 bytes
             }
         };
-        let format = format_of(&bytes).ok_or("Not an image")?;
-        let image = Image::from_bytes(format, bytes)
-            .to_image_data(svg)
-            .map_err(|error| error.to_string())?;
-        // A drawing is made larger than it is, to be sharp.
-        let scale = if format == ImageFormat::Svg {
-            SMOOTH_SVG_SCALE_FACTOR
-        } else {
-            1.0
-        };
-        let size = image.size(0);
-        Ok(Picture {
-            image,
-            width: size.width.0 as f32 / scale,
-            height: size.height.0 as f32 / scale,
-        })
+        decode(bytes, svg)
+    })
+}
+
+/// Decodes the bytes of an image file.
+pub fn decode(bytes: Vec<u8>, svg: SvgRenderer) -> Result<Picture, String> {
+    let format = format_of(&bytes).ok_or("Not an image")?;
+    let image = Image::from_bytes(format, bytes)
+        .to_image_data(svg)
+        .map_err(|error| error.to_string())?;
+    // A drawing is made larger than it is, to be sharp.
+    let scale = if format == ImageFormat::Svg {
+        SMOOTH_SVG_SCALE_FACTOR
+    } else {
+        1.0
+    };
+    let size = image.size(0);
+    Ok(Picture {
+        image,
+        width: size.width.0 as f32 / scale,
+        height: size.height.0 as f32 / scale,
     })
 }
 
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 1f117dc..2c9bd67 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -172,9 +172,7 @@ impl Shell {
             .documents
             .iter()
             .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
-            .map(|(pane, source)| match &pane.content {
-                PaneContent::Markdown(preview) => (preview.clone(), source),
-            })
+            .filter_map(|(pane, source)| Some((pane.content.markdown()?.clone(), source)))
             .collect();
         for (preview, source) in previews {
             preview.update(cx, |preview, cx| preview.reload_images(cx));
@@ -228,8 +226,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let pane = self.markdown_pane(id, group, window, cx);
-        let PaneContent::Markdown(preview) = pane.content.clone();
+        let (preview, pane) = self.markdown_pane(id, group, window, cx);
         let Some(doc) = self.doc_mut(id) else {
             return;
         };
@@ -245,21 +242,25 @@ impl Shell {
 
     /// Takes the preview of a file's text away in a group. The text goes to where the user
     /// scrolled in the preview. Returns whether there was one; a preview with a tab of its own
-    /// stays.
+    /// stays, and an image whose text is not known.
     pub(crate) fn show_as_text(
         &mut self,
         group: GroupId,
         id: DocId,
         cx: &mut Context<Self>,
     ) -> bool {
-        let Some(doc) = self.doc_mut(id).filter(|doc| doc.preview.is_none()) else {
+        let Some(doc) = self.doc_mut(id).filter(|doc| doc.has_text()) else {
             return false;
         };
         let Some(at) = doc.panes.iter().position(|pane| pane.group == group) else {
             return false;
         };
-        let PaneContent::Markdown(preview) = doc.panes.remove(at).content;
-        let line = preview.update(cx, |preview, _| preview.take_scrolled_line());
+        let line = match doc.panes.remove(at).content {
+            PaneContent::Markdown(preview) => {
+                preview.update(cx, |preview, _| preview.take_scrolled_line())
+            }
+            PaneContent::Image(_) => None,
+        };
         if let (Some(line), Some(view)) = (line, doc.view_in(group)) {
             view.update(cx, |view, cx| view.show_line_at_top(line, cx));
         }
@@ -387,8 +388,7 @@ impl Shell {
         let source = tab.source.clone();
         // The text behind it stays empty.
         let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
-        let pane = self.markdown_pane(id, group, window, cx);
-        let PaneContent::Markdown(preview) = pane.content.clone();
+        let (preview, pane) = self.markdown_pane(id, group, window, cx);
         if let Some(doc) = self.doc_mut(id) {
             // Not a file that was never saved: it takes none of their names.
             doc.untitled = String::new();
@@ -417,20 +417,21 @@ impl Shell {
         group: GroupId,
         window: &mut Window,
         cx: &mut Context<Self>,
-    ) -> Pane {
+    ) -> (Entity<MarkdownPreview>, Pane) {
         let options = self.settings.markdown_preview.clone();
         let editor = self.settings.editor.clone();
         let preview = cx.new(|cx| MarkdownPreview::new(options, &editor, cx));
         let events = cx.subscribe_in(&preview, window, |shell, preview, event, window, cx| {
             shell.preview_event(preview, event, window, cx);
         });
-        let content = PaneContent::Markdown(preview);
+        let content = PaneContent::Markdown(preview.clone());
         let focus = self.follow_pane(id, &content, window, cx);
-        Pane {
+        let pane = Pane {
             group,
             content,
             _subscriptions: vec![events, focus],
-        }
+        };
+        (preview, pane)
     }
 
     fn preview_event(
@@ -532,9 +533,7 @@ impl Shell {
             .iter()
             .filter(|doc| !doc.panes.is_empty() && doc.preview_source() == *source)
             .flat_map(|doc| &doc.panes)
-            .map(|pane| match &pane.content {
-                PaneContent::Markdown(preview) => preview.clone(),
-            })
+            .filter_map(|pane| pane.content.markdown().cloned())
             .collect()
     }
 
@@ -630,8 +629,7 @@ impl Shell {
     /// images load again.
     pub(crate) fn preview_files_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
         for doc in &self.documents {
-            for pane in &doc.panes {
-                let PaneContent::Markdown(preview) = &pane.content;
+            for preview in doc.panes.iter().filter_map(|pane| pane.content.markdown()) {
                 let source = doc.preview_source();
                 let open = self.doc_of(&source).is_some();
                 preview.update(cx, |preview, cx| {
@@ -675,9 +673,7 @@ impl Shell {
                 Resource::Untitled(_) => false,
             })
             .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
-            .map(|(pane, source)| match &pane.content {
-                PaneContent::Markdown(preview) => (preview.clone(), source),
-            })
+            .filter_map(|(pane, source)| Some((pane.content.markdown()?.clone(), source)))
             .collect();
         for (preview, source) in previews {
             self.feed_preview(&preview, &source, window, cx);
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index b7aedd4..0b098be 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -15,7 +15,6 @@ use gpui::{Context, Window, prelude::*};
 use settings::{AutoSave, Settings, Value, set_setting, user_rules};
 
 use crate::active_theme;
-use crate::editors::panes::PaneContent;
 use crate::file_icons;
 use crate::files::{Document, open, save_doc};
 use crate::keymap;
@@ -202,8 +201,8 @@ impl Shell {
             let options = options.clone();
             view.update(cx, |view, cx| view.set_options(options, cx));
         }
-        for pane in self.documents.iter().flat_map(|doc| &doc.panes) {
-            let PaneContent::Markdown(preview) = &pane.content;
+        let panes = self.documents.iter().flat_map(|doc| &doc.panes);
+        for preview in panes.filter_map(|pane| pane.content.markdown()) {
             preview.update(cx, |preview, cx| {
                 preview.set_options(&settings.markdown_preview, &settings.editor, cx)
             });
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 0f65e43..d776eab 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -262,6 +262,7 @@ impl Shell {
         self.open_file_changed(changes, window, cx);
         self.file_index_changed(changes, cx);
         self.preview_files_changed(changes, cx);
+        self.images_changed(changes, cx);
         let Some(workspace) = &self.workspace else {
             return;
         };
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib -- image previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): images in the tabs of their files
```

### Task 12: Images zoom, scroll and copy, and drawings show as images

Commits on `wip/p26-plan`: `a0635a3` (tests) and `9eacfca` (feat(ui): zoom, copy and the menu of images, and drawings as images).

`zoom.rs` has VS Code's zoom levels and what a browser does for scrolling, as pure functions. `sharp.rs` makes the pixels: GPUI mixes the four nearest, so squares at 3x and up, and averages below half size, are made in the background. The status bar shows the size, the file's size and the scale, which opens a picker. Images copy as PNG from the menu, Ctrl+C and a Markdown preview's own image menu, and an SVG can be shown as an image.

**Files:**
- Create: `crates/ui/src/image_viewer/sharp.rs`, `crates/ui/src/image_viewer/zoom.rs`
- Modify: `Cargo.lock`, `crates/ui/Cargo.toml`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/menu.rs`, `crates/ui/src/image_previews.rs`, `crates/ui/src/image_viewer.rs`, `crates/ui/src/image_viewer/tests.rs`, `crates/ui/src/markdown_preview.rs`, `crates/ui/src/markdown_preview/images.rs`, `crates/ui/src/pictures.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`, `crates/ui/src/quick_access.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_bar.rs`, `crates/ui/src/workbench_layout.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/image_viewer/sharp.rs`, `crates/ui/src/image_viewer/zoom.rs`, `crates/ui/src/image_previews.rs`, `crates/ui/src/image_viewer.rs`, `crates/ui/src/image_viewer/tests.rs`, `crates/ui/src/pictures.rs`, `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 11's `ImageViewer`, `add_image_pane`; Task 5's `Picture`; Task 10's `open_preview_link` and `links::scheme`.
- Produces: in `image_viewer/zoom.rs`: `Pair`, `Scale { Fit, By(f32) }` (`label()`), `Zoom { scale, left, top }` (`layout()`, `set()`, `scroll_to()`), `Layout`, `next_level()`, `previous_level()`, `wheel()`; in `image_viewer/sharp.rs`: `Wanted`, `How`, `Region`, `make()`; `ImageViewer::{picture, file_size, scale, view_state, restore, set_scale, zoom_in, zoom_out, copy}`, `copy_picture(&Picture, cx)`, `ViewerEvent::{Changed, Menu(Point<Pixels>)}`; `Picture { source, format }`, `is_drawing()`, `png()`; in `image_previews.rs`: `is_svg_file()`, the six `imagePreview.*` commands, `image_status_items()`; `Purpose::ImageZoom`; `MenuImage { src, picture }`, `PreviewEvent::ImageMenu`, `Shell.menu_image`, the commands `_markdown.copyImage` and `_markdown.openImage`. `focus_editor` gives the keyboard to a preview or an image too.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 8dbc8ee..e37e96c 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -6166,6 +6166,7 @@ dependencies = [
  "gpui",
  "gpui_platform",
  "ignore",
+ "image",
  "markdown",
  "percent-encoding",
  "raw-window-handle",
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index 35c3ee4..fd5cf71 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -35,6 +35,8 @@ base64 = "0.23.1"
 globset = "0.4.22"
 ignore = "0.4.35"
 futures = "0.3.34"
+# The images that GPUI decodes are of this crate's types; the version is GPUI's.
+image = { version = "0.25.10", default-features = false, features = ["png"] }
 percent-encoding = "2.3.2"
 # The TLS and the certificates of the system: nothing to keep up to date, and little code.
 ureq = { version = "3.6.0", default-features = false, features = [
diff --git a/crates/ui/src/image_previews.rs b/crates/ui/src/image_previews.rs
index bbbc9b3..3c9d599 100644
--- a/crates/ui/src/image_previews.rs
+++ b/crates/ui/src/image_previews.rs
@@ -149,3 +149,28 @@ impl Shell {
             .collect()
     }
 }
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn an_image_is_known_by_its_name() {
+        for name in ["a.png", "a.PNG", "a.jpeg", "a.ico", "a.avif"] {
+            assert!(is_image_file(Path::new(name)), "{name}");
+        }
+        for name in ["a.svg", "png", "a.png.txt", "a.tiff"] {
+            assert!(!is_image_file(Path::new(name)), "{name}");
+        }
+        assert!(is_svg_file(Path::new("a.SVG")));
+    }
+
+    #[test]
+    fn a_size_has_two_decimals_from_a_kilobyte() {
+        assert_eq!(size_label(0), "0B");
+        assert_eq!(size_label(1023), "1023B");
+        assert_eq!(size_label(1024), "1.00KB");
+        assert_eq!(size_label(1_500_000), "1.43MB");
+        assert_eq!(size_label(3 << 30), "3.00GB");
+    }
+}
diff --git a/crates/ui/src/image_viewer.rs b/crates/ui/src/image_viewer.rs
index 839e57d..9658dd5 100644
--- a/crates/ui/src/image_viewer.rs
+++ b/crates/ui/src/image_viewer.rs
@@ -4,7 +4,9 @@
 //! stands in the middle on a checkerboard, and is read again when its file changes.
 
 #[cfg(test)]
+mod sharp;
 mod tests;
+pub mod zoom;
 
 use std::cell::Cell;
 use std::path::PathBuf;
diff --git a/crates/ui/src/image_viewer/sharp.rs b/crates/ui/src/image_viewer/sharp.rs
new file mode 100644
index 0000000..87e4f8e
--- /dev/null
+++ b/crates/ui/src/image_viewer/sharp.rs
@@ -0,0 +1,71 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::pictures::tests::picture;
+
+    fn wanted(size: (u32, u32), scale: f32, from: Pair, to: Pair) -> Option<Wanted> {
+        Wanted::new(&picture(size.0, size.1), scale, 1.0, from, to)
+    }
+
+    #[test]
+    fn an_image_near_its_own_size_is_right_as_it_is() {
+        for scale in [0.6, 1.0, 2.0] {
+            assert_eq!(wanted((40, 20), scale, (0.0, 0.0), (40.0, 20.0)), None);
+        }
+    }
+
+    #[test]
+    fn pixels_are_made_squares_around_what_shows() {
+        let of = |from, to| wanted((1000, 1000), 5.0, from, to).unwrap();
+        let first = of((100.5, 0.0), (300.5, 200.0));
+        assert_eq!(first.how, How::Squares(5));
+        let region = |x, y, width, height| Region {
+            x,
+            y,
+            width,
+            height,
+        };
+        assert_eq!(first.shown, region(100, 0, 201, 200));
+        assert_eq!(first.made, region(50, 0, 301, 250));
+        // A little further it still serves, and further on not.
+        assert!(first.serves(&of((140.0, 40.0), (340.0, 240.0))));
+        assert!(!first.serves(&of((240.0, 0.0), (440.0, 200.0))));
+    }
+
+    #[test]
+    fn an_image_too_large_for_a_texture_is_made_in_part() {
+        let of = |scale| wanted((20_000, 10), scale, (0.0, 0.0), (800.0, 10.0)).unwrap();
+        assert_eq!(of(1.0).how, How::Squares(1));
+        assert_eq!(of(1.0).made.width, 1000);
+        assert_eq!(of(0.1).how, How::Smaller(0.1));
+    }
+
+    #[test]
+    fn a_pixel_becomes_a_square() {
+        let pixels = [[1; 4], [2; 4], [3; 4], [4; 4]].concat();
+        let part = Region {
+            x: 1,
+            y: 0,
+            width: 1,
+            height: 2,
+        };
+        let made = squares(&pixels, 2, part, 2);
+        assert_eq!(made.dimensions(), (2, 4));
+        let rows: Vec<u8> = made.pixels().map(|pixel| pixel.0[0]).collect();
+        assert_eq!(rows, [2, 2, 2, 2, 4, 4, 4, 4]);
+    }
+
+    #[test]
+    fn pixels_that_do_not_show_have_no_color_in_a_smaller_image() {
+        let pixels = [[200, 100, 0, 255], [0, 0, 0, 0]].concat();
+        let part = Region {
+            x: 0,
+            y: 0,
+            width: 2,
+            height: 1,
+        };
+        let made = smaller(&pixels, 2, part, 0.5);
+        assert_eq!(made.dimensions(), (1, 1));
+        assert_eq!(made.get_pixel(0, 0).0, [200, 100, 0, 127]);
+    }
+}
diff --git a/crates/ui/src/image_viewer/tests.rs b/crates/ui/src/image_viewer/tests.rs
index 9d5c3e8..4bd82f6 100644
--- a/crates/ui/src/image_viewer/tests.rs
+++ b/crates/ui/src/image_viewer/tests.rs
@@ -2,7 +2,7 @@
 
 use std::fs;
 
-use gpui::{Bounds, Entity, Modifiers, TestAppContext, VisualTestContext};
+use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point};
 
 use super::*;
 use crate::editors::tests::{Setup, active, open, setup, start, tabs, text};
@@ -62,12 +62,53 @@ fn changed(shell: &Entity<Shell>, cx: &mut VisualTestContext, changes: &[FileCha
     cx.run_until_parked();
 }
 
-#[test]
-fn an_image_is_made_smaller_to_fit_and_never_larger() {
-    assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
-    assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
-    assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
-    assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
+/// The image of the active group.
+pub(crate) fn viewer(shell: &Entity<Shell>, cx: &VisualTestContext) -> Entity<ImageViewer> {
+    shell.read_with(cx, |shell, _| {
+        shell.active_pane().unwrap().image().unwrap().clone()
+    })
+}
+
+pub(crate) fn scale(shell: &Entity<Shell>, cx: &VisualTestContext) -> Scale {
+    viewer(shell, cx).read_with(cx, |viewer, _| viewer.scale())
+}
+
+/// The scroll of the image.
+fn scroll(shell: &Entity<Shell>, cx: &VisualTestContext) -> Pair {
+    viewer(shell, cx).read_with(cx, |viewer, _| viewer.layout().unwrap().scroll)
+}
+
+/// What the status bar says of the image.
+fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
+    shell.update(cx, |shell, cx| {
+        let items = shell.image_status_items(cx);
+        items.into_iter().map(|item| item.text).collect()
+    })
+}
+
+fn turn_wheel(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
+    let position = bounds(cx, "image-viewer").center();
+    cx.simulate_event(ScrollEvent {
+        position,
+        delta: ScrollDelta::Lines(point(x, y)),
+        modifiers,
+        ..Default::default()
+    });
+    cx.run_until_parked();
+}
+
+/// The image on the clipboard: its format, and its size and first pixel.
+fn copied(cx: &mut VisualTestContext) -> Option<(ImageFormat, (u32, u32), [u8; 4])> {
+    let item = cx.update(|_, cx| cx.read_from_clipboard())?;
+    let gpui::ClipboardEntry::Image(image) = item.entries().first()? else {
+        return None;
+    };
+    let decoded = image::load_from_memory(image.bytes()).unwrap().to_rgba8();
+    Some((
+        image.format(),
+        decoded.dimensions(),
+        decoded.get_pixel(0, 0).0,
+    ))
 }
 
 #[gpui::test]
@@ -266,3 +307,242 @@ fn a_drawing_opens_as_text(cx: &mut TestAppContext) {
     assert_eq!(text(&shell, cx), "<svg/>");
     assert!(cx.debug_bounds("image-viewer").is_none());
 }
+
+/// `imageViewer.test.ts`: "zooms from fit, pixelates large zoom levels, and resets to fit".
+#[gpui::test]
+fn zooms_from_fit_pixelates_large_zoom_levels_and_resets_to_fit(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    let sharp = |cx: &VisualTestContext| {
+        viewer(&shell, cx).read_with(cx, |viewer, _| viewer.sharp.is_some())
+    };
+    assert_eq!(scale(&shell, cx), Scale::Fit);
+    run(&shell, cx, "imagePreview.zoomIn");
+    assert_eq!(scale(&shell, cx), Scale::By(1.5));
+    assert_eq!(image_size(cx), (60.0, 30.0));
+    assert!(!sharp(cx));
+    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(5.0), cx));
+    cx.run_until_parked();
+    assert_eq!(image_size(cx), (200.0, 100.0));
+    assert!(sharp(cx));
+    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::Fit, cx));
+    cx.run_until_parked();
+    assert_eq!(image_size(cx), (40.0, 20.0));
+    assert!(!sharp(cx));
+    run(&shell, cx, "imagePreview.zoomOut");
+    assert_eq!(scale(&shell, cx), Scale::By(0.9));
+}
+
+#[gpui::test]
+fn a_click_zooms_in_and_one_with_ctrl_zooms_out(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    // The first click only gives the image the keyboard.
+    cx.update(|window, cx| shell.update(cx, |shell, cx| window.focus(&shell.focus, cx)));
+    click(cx, "image-viewer");
+    assert_eq!(scale(&shell, cx), Scale::Fit);
+    click(cx, "image-viewer");
+    assert_eq!(scale(&shell, cx), Scale::By(1.5));
+    let at = bounds(cx, "image-viewer").center();
+    cx.simulate_click(at, Modifiers::control());
+    cx.run_until_parked();
+    assert_eq!(scale(&shell, cx), Scale::By(1.0));
+    // The wheel, a little each turn.
+    turn_wheel(cx, 0.0, 3.0, Modifiers::control());
+    assert_eq!(scale(&shell, cx), Scale::By(1.075));
+    turn_wheel(cx, 0.0, -3.0, Modifiers::none());
+    assert_eq!(scale(&shell, cx), Scale::By(1.075));
+}
+
+#[gpui::test]
+fn a_large_image_scrolls_in_the_viewer(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["wide.bmp"]);
+    // All of it shows, made smaller: there is nothing to scroll.
+    assert!(cx.debug_bounds("image-viewer-scrollbar").is_none());
+    turn_wheel(cx, 0.0, -3.0, Modifiers::none());
+    assert_eq!(scroll(&shell, cx), (0.0, 0.0));
+
+    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(1.0), cx));
+    cx.run_until_parked();
+    let view = bounds(cx, "image-viewer").size;
+    let (width, height) = (
+        view.width.as_f32() - SCROLLBAR,
+        view.height.as_f32() - SCROLLBAR,
+    );
+    // Its middle stays in the middle.
+    assert_eq!(
+        scroll(&shell, cx),
+        (1500.0 - width / 2.0, 500.0 - height / 2.0)
+    );
+    cx.simulate_keystrokes("home");
+    let (left, _) = scroll(&shell, cx);
+    turn_wheel(cx, 3.0, -3.0, Modifiers::none());
+    let (now, top) = scroll(&shell, cx);
+    assert!((top - 100.0).abs() < 0.1, "{top}");
+    assert!((left - now - 100.0).abs() < 0.1, "{left} {now}");
+    cx.simulate_keystrokes("down right");
+    let (now, top) = scroll(&shell, cx);
+    assert!((top - 140.0).abs() < 0.1 && (left - now - 60.0).abs() < 0.1);
+    cx.simulate_keystrokes("end");
+    assert_eq!(scroll(&shell, cx).1, 1000.0 - height);
+
+    // The scrollbars: a click beside the slider goes there, and dragging moves it on.
+    let bar = bounds(cx, "image-viewer-scrollbar");
+    cx.simulate_mouse_down(bar.origin, MouseButton::Left, Modifiers::none());
+    assert_eq!(scroll(&shell, cx).1, 0.0);
+    cx.simulate_mouse_move(
+        point(bar.left(), bar.bottom() - px(1.0)),
+        MouseButton::Left,
+        Modifiers::none(),
+    );
+    assert!(scroll(&shell, cx).1 > 100.0);
+    cx.simulate_mouse_up(bar.origin, MouseButton::Left, Modifiers::none());
+    cx.run_until_parked();
+    // That was no click on the image.
+    assert_eq!(scale(&shell, cx), Scale::By(1.0));
+    let bar = bounds(cx, "image-viewer-scrollbar-horizontal");
+    // Not at the very edge, where the side bar's sash is.
+    cx.simulate_click(bar.origin + point(px(10.0), px(5.0)), Modifiers::none());
+    assert_eq!(scroll(&shell, cx).0, 0.0);
+}
+
+#[gpui::test]
+fn the_status_bar_says_what_the_image_is_and_picks_its_scale(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    assert_eq!(status(&shell, cx), ["Whole Image", "40x20", "2.40KB"]);
+    click(cx, "status-image-zoom");
+    let rows = shell.read_with(cx, |shell, cx| {
+        let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
+        let rows = pick.items().iter().map(|item| item.label.to_string());
+        rows.collect::<Vec<_>>()
+    });
+    assert_eq!(
+        rows,
+        ["1000%", "500%", "200%", "100%", "50%", "20%", "Whole Image"]
+    );
+    cx.simulate_keystrokes("down enter");
+    cx.run_until_parked();
+    assert_eq!(scale(&shell, cx), Scale::By(5.0));
+    assert_eq!(status(&shell, cx)[0], "500%");
+    // The image has the keyboard again.
+    let focused = viewer(&shell, cx);
+    cx.update(|window, cx| assert!(focused.focus_handle(cx).is_focused(window)));
+}
+
+/// `imageViewer.test.ts`: "does not zoom or show a context menu for images that fail to load".
+#[gpui::test]
+fn a_broken_image_does_not_zoom_or_show_a_menu(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["broken.png"]);
+    run(&shell, cx, "imagePreview.zoomIn");
+    let corner = bounds(cx, "image-viewer").origin + point(px(5.0), px(5.0));
+    cx.simulate_mouse_down(corner, MouseButton::Right, Modifiers::none());
+    cx.run_until_parked();
+    assert_eq!(scale(&shell, cx), Scale::Fit);
+    assert!(cx.debug_bounds("context-menu").is_none());
+    // Its size is still known.
+    assert_eq!(status(&shell, cx), ["12B"]);
+}
+
+/// `imageViewer.test.ts`: "shows the image context menu with the viewer as argument", "shows the
+/// image context menu from the keyboard when the focus target has focus" and "copies the image as
+/// a PNG".
+#[gpui::test]
+fn the_menu_copies_the_image_as_a_png(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    let at = bounds(cx, "image-viewer").center();
+    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
+    cx.run_until_parked();
+    let labels = shell.read_with(cx, |shell, cx| {
+        shell.context_menu.as_ref().unwrap().0.read(cx).labels()
+    });
+    assert_eq!(labels, ["Copy"]);
+    click(cx, "menu-item-imagePreview.copyImage");
+    let expected = (ImageFormat::Png, (40, 20), [0x80, 0x80, 0x80, 0xff]);
+    assert_eq!(copied(cx), Some(expected));
+    for keys in ["shift-f10", "menu"] {
+        cx.simulate_keystrokes(keys);
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("context-menu").is_some(), "{keys}");
+        cx.simulate_keystrokes("escape");
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("context-menu").is_none());
+    }
+}
+
+/// `imageViewer.test.ts`: "copies PNG sources as is and encodes other images in a worker" and
+/// "copies the image on the native copy event when focused", and `imagePreviewEditor.test.ts`:
+/// "copies the displayed image even if the file changed since".
+#[gpui::test]
+fn ctrl_c_copies_the_image_that_shows(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let dot = crate::pictures::tests::dot();
+    fs::write(setup.path("dot.png"), &dot).unwrap();
+    let (shell, cx) = start(cx, &setup, &["dot.png"]);
+    // It changed, which is not seen yet.
+    fs::write(setup.path("dot.png"), "text").unwrap();
+    cx.simulate_keystrokes("ctrl-c");
+    cx.run_until_parked();
+    let item = cx.update(|_, cx| cx.read_from_clipboard()).unwrap();
+    let Some(gpui::ClipboardEntry::Image(image)) = item.entries().first() else {
+        panic!("no image");
+    };
+    assert_eq!(image.bytes(), dot);
+    // Only with the keyboard in it.
+    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
+    cx.update(|window, cx| shell.update(cx, |shell, cx| window.focus(&shell.focus, cx)));
+    cx.simulate_keystrokes("ctrl-c");
+    cx.run_until_parked();
+    assert_eq!(copied(cx), None);
+}
+
+/// `imageViewer.test.ts`: "restores the zoom from a view state".
+#[gpui::test]
+fn a_split_and_a_reload_keep_the_zoom(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["wide.bmp"]);
+    viewer(&shell, cx).update(cx, |viewer, cx| {
+        viewer.set_scale(Scale::By(3.0), cx);
+        viewer.scroll_to(30.0, 40.0, cx);
+    });
+    run(&shell, cx, "workbench.action.splitEditor");
+    assert_eq!(scale(&shell, cx), Scale::By(3.0));
+    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
+    let change = FileChange {
+        path: setup.path("wide.bmp"),
+        kind: ChangeKind::Updated,
+    };
+    changed(&shell, cx, &[change]);
+    assert_eq!(scale(&shell, cx), Scale::By(3.0));
+    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
+}
+
+#[gpui::test]
+fn a_drawing_shows_as_an_image_and_as_its_text(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20"><rect width="30" height="20" fill="#f00"/></svg>"##;
+    fs::write(setup.path("a.svg"), svg).unwrap();
+    let (shell, cx) = start(cx, &setup, &["a.svg"]);
+    click(cx, "editor-action-imagePreview.reopenAsPreview-0");
+    assert_eq!(image_size(cx), (30.0, 20.0));
+    assert_eq!(status(&shell, cx)[1], "30x20");
+    // It is drawn anew at a large scale.
+    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(10.0), cx));
+    cx.run_until_parked();
+    let drawn = viewer(&shell, cx).read_with(cx, |viewer, _| {
+        let (_, image) = viewer.sharp.as_ref().unwrap();
+        image.size(0).width.0
+    });
+    // The screen of the tests has two pixels for one.
+    assert_eq!(drawn, 600);
+    cx.simulate_keystrokes("ctrl-c");
+    cx.run_until_parked();
+    let expected = (ImageFormat::Png, (30, 20), [255, 0, 0, 255]);
+    assert_eq!(copied(cx), Some(expected));
+    click(cx, "editor-action-imagePreview.reopenAsText-0");
+    assert_eq!(text(&shell, cx), svg);
+    assert!(cx.debug_bounds("image-viewer").is_none());
+}
diff --git a/crates/ui/src/image_viewer/zoom.rs b/crates/ui/src/image_viewer/zoom.rs
new file mode 100644
index 0000000..debc226
--- /dev/null
+++ b/crates/ui/src/image_viewer/zoom.rs
@@ -0,0 +1,78 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    /// `imageViewer.test.ts`: "steps through the predefined zoom levels".
+    #[test]
+    fn steps_through_the_predefined_zoom_levels() {
+        let scales = [0.05, 0.1, 0.95, 1.0, 2.5, 20.0, 25.0];
+        assert_eq!(
+            scales.map(next_level),
+            [0.1, 0.2, 1.0, 1.5, 3.0, 20.0, 20.0]
+        );
+        assert_eq!(
+            scales.map(previous_level),
+            [0.1, 0.1, 0.9, 0.9, 2.0, 15.0, 20.0]
+        );
+    }
+
+    #[test]
+    fn an_image_is_made_smaller_to_fit_and_never_larger() {
+        assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
+        assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
+        assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
+        assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
+    }
+
+    #[test]
+    fn a_scrollbar_can_make_the_other_one_needed() {
+        let at = |scale| Zoom {
+            scale: Scale::By(scale),
+            ..Zoom::default()
+        };
+        // Both fit.
+        let layout = at(1.0).layout((100.0, 100.0), (100.0, 100.0));
+        assert_eq!(layout.client, (100.0, 100.0));
+        // Too high alone: it still fits beside the scrollbar.
+        let layout = at(1.0).layout((100.0, 100.0), (90.0, 120.0));
+        assert_eq!(layout.client, (90.0, 100.0));
+        // Too high, and then too wide; and the other way round.
+        let layout = at(1.0).layout((100.0, 100.0), (95.0, 120.0));
+        assert_eq!(layout.client, (90.0, 90.0));
+        let layout = at(1.0).layout((100.0, 100.0), (120.0, 95.0));
+        assert_eq!(layout.client, (90.0, 90.0));
+    }
+
+    #[test]
+    fn what_is_in_the_middle_stays_there() {
+        let (view, image) = ((400.0, 300.0), (1000.0, 1000.0));
+        let mut zoom = Zoom::default();
+        zoom.set(Scale::By(1.0), view, image);
+        let layout = zoom.layout(view, image);
+        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
+        // Another place: at a quarter of the image.
+        zoom.scroll_to(250.0 - 195.0, 250.0 - 145.0, &layout);
+        zoom.set(Scale::By(2.0), view, image);
+        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
+        // Never past an edge.
+        zoom.set(Scale::By(0.4), view, image);
+        assert_eq!(zoom.left, 0.0);
+        zoom.set(Scale::By(25.0), view, image);
+        assert_eq!(zoom.scale, Scale::By(20.0));
+        zoom.set(Scale::Fit, view, image);
+        assert_eq!(zoom, Zoom::default());
+    }
+
+    #[test]
+    fn the_wheel_changes_the_scale_a_little() {
+        assert!((wheel(1.0, true) - 1.075).abs() < 1e-6);
+        assert!((wheel(1.0, false) - 0.925).abs() < 1e-6);
+    }
+
+    #[test]
+    fn scales_have_a_label() {
+        assert_eq!(Scale::Fit.label(), "Whole Image");
+        assert_eq!(Scale::By(1.5).label(), "150%");
+        assert_eq!(Scale::By(1.075).label(), "108%");
+    }
+}
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 50ab86e..a4c8b44 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -224,6 +224,18 @@ pub(crate) mod tests {
             .unwrap()
     }
 
+    /// An image of this size, which is no file.
+    pub(crate) fn picture(width: u32, height: u32) -> Picture {
+        let frame = image::Frame::new(image::RgbaImage::new(width, height));
+        Picture {
+            image: Arc::new(RenderImage::new(vec![frame])),
+            width: width as f32,
+            height: height as f32,
+            source: Arc::default(),
+            format: ImageFormat::Bmp,
+        }
+    }
+
     fn at(src: &str) -> Option<Source> {
         let document = Path::new(r"C:\work\docs\readme.md");
         resolve(src, Some(document), Some(Path::new(r"C:\work")))
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 5bc6e8d..3394d45 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -7,6 +7,7 @@ use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
 
 use super::*;
 use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs, user_settings};
+use crate::image_viewer::tests::bitmap;
 
 /// The project of the editors' tests with two Markdown files.
 fn markdown_setup() -> Setup {
@@ -613,3 +614,33 @@ fn links_can_open_in_the_editor_and_at_the_side(cx: &mut TestAppContext) {
     });
     assert_eq!(line, 123);
 }
+
+#[gpui::test]
+fn the_menu_of_an_image_copies_and_opens_it(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    fs::create_dir(setup.path("img")).unwrap();
+    fs::write(setup.path("img/a.bmp"), bitmap(40, 20)).unwrap();
+    fs::write(setup.path("README.md"), "![a](img/a.bmp)\n").unwrap();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.showPreview");
+    let menu = |cx: &mut VisualTestContext| {
+        let image = cx.debug_bounds("markdown-image-img/a.bmp").unwrap();
+        cx.simulate_mouse_down(image.center(), MouseButton::Right, Modifiers::none());
+        cx.run_until_parked();
+    };
+    menu(cx);
+    let labels = shell.read_with(cx, |shell, cx| {
+        shell.context_menu.as_ref().unwrap().0.read(cx).labels()
+    });
+    assert_eq!(labels, ["Copy Image", "Open Image"]);
+    click(cx, "menu-item-_markdown.copyImage");
+    let item = cx.update(|_, cx| cx.read_from_clipboard()).unwrap();
+    assert!(matches!(
+        item.entries().first(),
+        Some(gpui::ClipboardEntry::Image(_))
+    ));
+    menu(cx);
+    click(cx, "menu-item-_markdown.openImage");
+    assert_eq!(active(&shell, cx).as_deref(), Some("a.bmp"));
+    assert!(shows(cx, "image-viewer-image"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib -- image previews`.
Expect: does not compile, with 83 errors: "cannot find type `Zoom` in this scope", and the same for `Scale`, `Wanted`, `How`, `Region`, `size_label` and `is_svg_file`, and "no method named `set_scale` found".

Commit the tests alone:

```text
test(ui): zoom, copy and the menu of images, and drawings as images
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 5757f78..e931176 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -16,7 +16,9 @@ use settings::Value;
 use crate::commands::{self, Command};
 use crate::editors::panes::PaneContent;
 use crate::files;
+use crate::files::Document;
 use crate::icons;
+use crate::image_previews::is_svg_file;
 use crate::keymap::{self, RunCommand};
 use crate::previews::is_markdown;
 use crate::quick_access::Purpose;
@@ -59,6 +61,12 @@ pub enum Shown {
     MarkdownFile,
     /// The text of a Markdown file, or a preview.
     MarkdownAny,
+    /// The active editor is an image.
+    Image,
+    /// The active editor shows a drawing as an image.
+    SvgImage,
+    /// The active editor shows the text of a drawing.
+    SvgText,
     /// `inSearchEditor`: the active editor is a Search editor.
     SearchEditor,
     /// `notificationCenterVisible`.
@@ -1126,6 +1134,36 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Open Locked Preview to the Side",
         shown: Shown::MarkdownText,
     },
+    PaletteCommand {
+        id: "imagePreview.zoomIn",
+        category: Some("Image Preview"),
+        title: "Zoom In",
+        shown: Shown::Image,
+    },
+    PaletteCommand {
+        id: "imagePreview.zoomOut",
+        category: Some("Image Preview"),
+        title: "Zoom Out",
+        shown: Shown::Image,
+    },
+    PaletteCommand {
+        id: "imagePreview.selectZoomLevel",
+        category: Some("Image Preview"),
+        title: "Select Zoom Level",
+        shown: Shown::Image,
+    },
+    PaletteCommand {
+        id: "imagePreview.reopenAsText",
+        category: Some("Image Preview"),
+        title: "Reopen as Source Text",
+        shown: Shown::SvgImage,
+    },
+    PaletteCommand {
+        id: "imagePreview.reopenAsPreview",
+        category: Some("Image Preview"),
+        title: "Reopen as Image Preview",
+        shown: Shown::SvgText,
+    },
     PaletteCommand {
         id: "markdown.showSource",
         category: Some("Markdown"),
@@ -1222,6 +1260,10 @@ fn by_name(a: &str, b: &str) -> Ordering {
         .then_with(|| b.cmp(a))
 }
 
+fn is_svg(doc: &Document) -> bool {
+    doc.path.as_deref().is_some_and(is_svg_file)
+}
+
 fn ranges(positions: &[usize]) -> Vec<std::ops::Range<usize>> {
     let mut out: Vec<std::ops::Range<usize>> = Vec::new();
     for &at in positions {
@@ -1281,6 +1323,13 @@ impl Shell {
             Shown::MarkdownPreview => {
                 matches!(self.active_pane(), Some(PaneContent::Markdown(_)))
             }
+            Shown::Image => self
+                .active_pane()
+                .is_some_and(|pane| pane.image().is_some()),
+            Shown::SvgImage => {
+                self.palette_shows(Shown::Image, cx) && self.active_doc().is_some_and(is_svg)
+            }
+            Shown::SvgText => self.active_text_doc().is_some_and(is_svg),
             Shown::PreviewEditors => self.settings.editors.enable_preview,
             Shown::NotificationCenterVisible => self.notifications.read(cx).center_visible,
             Shown::NotificationToastsVisible => self.notifications.read(cx).toasts_visible(),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index b0b7f00..35911cf 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -980,6 +980,33 @@ const COMMANDS: &[(&str, Command)] = &[
         Command::Window(Shell::toggle_preview_lock),
     ),
     ("markdown.showSource", Command::Window(Shell::show_source)),
+    (
+        "_markdown.copyImage",
+        Command::Window(Shell::copy_preview_image),
+    ),
+    (
+        "_markdown.openImage",
+        Command::Window(Shell::open_preview_image),
+    ),
+    // `image_previews.rs`.
+    ("imagePreview.zoomIn", Command::Window(Shell::zoom_in_image)),
+    (
+        "imagePreview.zoomOut",
+        Command::Window(Shell::zoom_out_image),
+    ),
+    (
+        "imagePreview.selectZoomLevel",
+        Command::Window(Shell::select_image_zoom),
+    ),
+    ("imagePreview.copyImage", Command::Window(Shell::copy_image)),
+    (
+        "imagePreview.reopenAsText",
+        Command::Window(Shell::reopen_image_as_text),
+    ),
+    (
+        "imagePreview.reopenAsPreview",
+        Command::Window(Shell::reopen_as_image),
+    ),
     // `status_pickers.rs`.
     (
         "workbench.action.editor.changeEOL",
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
index 9349acc..af7c5c8 100644
--- a/crates/ui/src/editors/menu.rs
+++ b/crates/ui/src/editors/menu.rs
@@ -15,6 +15,7 @@ use crate::context_menu::{MenuItem, entries};
 use crate::editors::panes::PaneContent;
 use crate::files::Document;
 use crate::icons;
+use crate::image_previews::is_svg_file;
 use crate::keymap;
 use crate::previews::is_markdown;
 use crate::shell::Shell;
@@ -45,7 +46,12 @@ impl Shell {
         self.doc(self.command_target().1?)
     }
 
-    fn menu_item(&self, label: &str, command: &'static str, cx: &Context<Self>) -> MenuItem {
+    pub(crate) fn menu_item(
+        &self,
+        label: &str,
+        command: &'static str,
+        cx: &Context<Self>,
+    ) -> MenuItem {
         MenuItem {
             label: label.to_owned().into(),
             command,
@@ -152,6 +158,17 @@ impl Shell {
                 icon: icons::FILE_CODE,
             }];
         }
+        if doc.path.as_deref().is_some_and(is_svg_file) {
+            let (command, icon) = match doc.pane_in(group) {
+                Some(_) => ("imagePreview.reopenAsText", icons::FILE_CODE),
+                None => ("imagePreview.reopenAsPreview", icons::EYE),
+            };
+            return vec![TitleAction {
+                command,
+                alt: None,
+                icon,
+            }];
+        }
         if !is_markdown(doc.language_id) {
             return Vec::new();
         }
diff --git a/crates/ui/src/image_previews.rs b/crates/ui/src/image_previews.rs
index 3c9d599..6a64fa7 100644
--- a/crates/ui/src/image_previews.rs
+++ b/crates/ui/src/image_previews.rs
@@ -1,17 +1,27 @@
 //! Images in the tabs of their files, as VS Code 1.150.0's
 //! `src/vs/workbench/contrib/mediaPreview/browser/mediaPreview.contribution.ts` and
-//! `imagePreviewEditor.ts` open them (MIT, Copyright (c) Microsoft Corporation).
+//! `imagePreviewEditor.ts` open them, with the commands of `mediaPreviewActions.ts` and what
+//! `mediaPreviewStatusBar.ts` shows of them (MIT, Copyright (c) Microsoft Corporation).
 
 use std::path::Path;
 
 use backend::{Expected, FileChange, FileError, FileStat};
-use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window, prelude::*};
+use gpui::{
+    App, AsyncWindowContext, Context, Entity, Focusable, Pixels, Point, WeakEntity, Window,
+    prelude::*,
+};
 
+use crate::context_menu::entries;
 use crate::editors::panes::{Pane, PaneContent};
 use crate::editors::part::{DocId, GroupId};
 use crate::files::{Document, Loaded, ask, load, name};
+use crate::image_viewer::zoom::Scale;
 use crate::image_viewer::{ImageViewer, ViewerEvent};
+use crate::quick_access::Purpose;
+use crate::quick_pick::QuickItem;
 use crate::shell::Shell;
+use crate::status_bar::{Side, StatusItem};
+use crate::workspace::MenuOwner;
 
 /// `imagePreviewFilenamePattern`, without `svg`, whose priority is `option`: it opens as text.
 const IMAGES: [&str; 9] = [
@@ -27,6 +37,38 @@ pub fn is_image_file(path: &Path) -> bool {
     })
 }
 
+/// Whether the file is a drawing, which shows as text or as an image.
+pub fn is_svg_file(path: &Path) -> bool {
+    path.extension()
+        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
+}
+
+/// The rows of the zoom level picker.
+const ZOOM_PICKS: [Scale; 7] = [
+    Scale::By(10.0),
+    Scale::By(5.0),
+    Scale::By(2.0),
+    Scale::By(1.0),
+    Scale::By(0.5),
+    Scale::By(0.2),
+    Scale::Fit,
+];
+
+/// `ByteSize.formatSize`
+fn size_label(size: usize) -> String {
+    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
+    if size < 1024 {
+        return format!("{size}B");
+    }
+    let mut size = size as f64 / 1024.0;
+    let mut unit = 0;
+    while size >= 1024.0 && unit + 1 < UNITS.len() {
+        size /= 1024.0;
+        unit += 1;
+    }
+    format!("{size:.2}{}", UNITS[unit])
+}
+
 impl Document {
     /// Whether its text is known: not in the tab of a preview, nor for an image.
     pub fn has_text(&self) -> bool {
@@ -95,13 +137,165 @@ impl Shell {
             let mut panes = doc.panes.iter();
             panes.any(|pane| pane.content.entity_id() == viewer.entity_id())
         });
+        let Some(doc) = doc else { return };
+        let id = doc.id;
         match event {
-            ViewerEvent::OpenAsText => {
-                if let Some(id) = doc.map(|doc| doc.id) {
-                    self.image_as_text(id, window, cx);
+            // An image whose text is known shows it at once.
+            ViewerEvent::OpenAsText if doc.has_text() => {
+                for group in self.editors.ids() {
+                    self.show_as_text(group, id, cx);
                 }
+                self.focus_active_editor(window, cx);
             }
+            ViewerEvent::OpenAsText => self.image_as_text(id, window, cx),
+            ViewerEvent::Changed => cx.notify(),
+            ViewerEvent::Menu(position) => {
+                let group = doc.panes.iter().find_map(|pane| {
+                    (pane.content.entity_id() == viewer.entity_id()).then_some(pane.group)
+                });
+                if let Some(group) = group {
+                    self.open_image_menu(group, id, position, window, cx);
+                }
+            }
+        }
+    }
+
+    /// `ImageViewerContextMenuId`
+    fn open_image_menu(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        position: Point<Pixels>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let copy = self.menu_item("Copy", "imagePreview.copyImage", cx);
+        self.editors.menu_editor = Some((group, Some(id)));
+        let entries = entries(vec![vec![copy]]);
+        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
+    }
+
+    /// `getImageViewer`: the image a command works on.
+    fn command_viewer(&self) -> Option<Entity<ImageViewer>> {
+        let (group, id) = self.command_target();
+        self.doc(id?)?.pane_in(group)?.image().cloned()
+    }
+
+    /// `imagePreview.zoomIn`
+    pub fn zoom_in_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(viewer) = self.command_viewer() {
+            viewer.update(cx, |viewer, cx| viewer.zoom_in(cx));
+        }
+    }
+
+    /// `imagePreview.zoomOut`
+    pub fn zoom_out_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(viewer) = self.command_viewer() {
+            viewer.update(cx, |viewer, cx| viewer.zoom_out(cx));
+        }
+    }
+
+    /// `imagePreview.copyImage`
+    pub fn copy_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some(viewer) = self.command_viewer() {
+            viewer.update(cx, |viewer, cx| viewer.copy(cx));
+        }
+    }
+
+    /// `registerImageViewerCopyCommand`: the copy command with the keyboard in an image. Returns
+    /// whether it has it.
+    pub(crate) fn copy_focused_image(&self, window: &Window, cx: &mut Context<Self>) -> bool {
+        let viewer = self.active_pane().and_then(PaneContent::image).cloned();
+        let Some(viewer) = viewer.filter(|viewer| viewer.focus_handle(cx).is_focused(window))
+        else {
+            return false;
+        };
+        viewer.update(cx, |viewer, cx| viewer.copy(cx));
+        true
+    }
+
+    /// `imagePreview.selectZoomLevel`
+    pub fn select_image_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let Some(viewer) = self.command_viewer() else {
+            return;
+        };
+        let items = ZOOM_PICKS.map(|scale| QuickItem::new(scale.label()));
+        let purpose = Purpose::ImageZoom(viewer);
+        self.open_quick_pick("Select zoom level", items.into(), purpose, window, cx);
+    }
+
+    /// A zoom level was picked.
+    pub(crate) fn image_zoom_accepted(
+        &mut self,
+        index: usize,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let viewer = match self.quick_input.as_ref().map(|input| &input.purpose) {
+            Some(Purpose::ImageZoom(viewer)) => viewer.clone(),
+            _ => return,
+        };
+        self.close_quick_pick(false, window, cx);
+        if let Some(scale) = ZOOM_PICKS.get(index) {
+            viewer.update(cx, |viewer, cx| viewer.set_scale(*scale, cx));
+        }
+        self.focus_editor(window, cx);
+    }
+
+    /// `imagePreview.reopenAsText`: a drawing shows as its text again.
+    pub fn reopen_image_as_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.command_viewer().is_some() {
+            self.reopen_as_source(window, cx);
+        }
+    }
+
+    /// `imagePreview.reopenAsPreview`: a drawing shows as an image in place of its text.
+    pub fn reopen_as_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let (group, Some(id)) = self.command_target() else {
+            return;
+        };
+        let is_text = self.doc(id).is_some_and(|doc| {
+            doc.path.as_deref().is_some_and(is_svg_file) && doc.pane_in(group).is_none()
+        });
+        if is_text {
+            self.add_image_pane(id, group, window, cx);
+            self.focus_group(group, window, cx);
+            cx.notify();
+        }
+    }
+
+    /// `MediaPreviewStatusBarContribution`: the scale, the size in pixels and the size of the
+    /// file of the active image.
+    pub(crate) fn image_status_items(&self, cx: &App) -> Vec<StatusItem> {
+        let Some(viewer) = self.active_pane().and_then(PaneContent::image) else {
+            return Vec::new();
+        };
+        let viewer = viewer.read(cx);
+        let item = |name, text| StatusItem {
+            name,
+            side: Side::Right,
+            text,
+            icon: None,
+            tooltip: None,
+            command: None,
+            error: false,
+        };
+        let mut items = Vec::new();
+        if let Some(picture) = viewer.picture() {
+            items.push(StatusItem {
+                tooltip: Some("Select Zoom Level".into()),
+                command: Some("imagePreview.selectZoomLevel"),
+                ..item("status-image-zoom", viewer.scale().label())
+            });
+            items.push(item(
+                "status-image-dimensions",
+                format!("{}x{}", picture.width.round(), picture.height.round()),
+            ));
+        }
+        if let Some(size) = viewer.file_size() {
+            items.push(item("status-image-file-size", size_label(size)));
         }
+        items
     }
 
     /// Reads a file that shows as an image as text, and shows that in all groups.
diff --git a/crates/ui/src/image_viewer.rs b/crates/ui/src/image_viewer.rs
index 9658dd5..c6e9cc7 100644
--- a/crates/ui/src/image_viewer.rs
+++ b/crates/ui/src/image_viewer.rs
@@ -1,11 +1,13 @@
 //! The image preview: a picture in the tab of its file, as VS Code 1.150.0's
 //! `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts` and `imagePreviewEditor.ts` with
-//! `media/imagePreview.css` (MIT, Copyright (c) Microsoft Corporation). It is made smaller to fit,
-//! stands in the middle on a checkerboard, and is read again when its file changes.
+//! `media/imageViewer.css` and `media/imagePreviewEditor.css` (MIT, Copyright (c) Microsoft
+//! Corporation). It is made smaller to fit, stands in the middle on a checkerboard, and is read
+//! again when its file changes. A click makes it larger and a click with Ctrl smaller, as the
+//! wheel does with Ctrl.
 
-#[cfg(test)]
 mod sharp;
-mod tests;
+#[cfg(test)]
+pub(crate) mod tests;
 pub mod zoom;
 
 use std::cell::Cell;
@@ -15,31 +17,51 @@ use std::sync::Arc;
 use std::time::Duration;
 
 use backend::{Backend, ChangeKind, FileChange, relative};
+use editor::Scrollbar;
 use gpui::{
-    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton,
-    ObjectFit, Pixels, Render, Size, Task, Window, canvas, checkerboard, div, img, prelude::*, px,
-    rgba,
+    AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, EventEmitter, FocusHandle,
+    Focusable, Image, ImageFormat, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
+    MouseMoveEvent, ObjectFit, Pixels, Point, Render, RenderImage, ScrollDelta, ScrollEvent, Task,
+    Window, canvas, checkerboard, div, img, prelude::*, px, rgba,
 };
 
 use crate::active_theme;
 use crate::colors::Colors;
 use crate::pictures::{self, Picture};
+use sharp::{Region, Wanted};
+use zoom::{Layout, Pair, SCROLLBAR, Scale, Zoom};
 
 /// `#scheduleReload`: how long after a change the file is read again.
 const RELOAD_DELAY: Duration = Duration::from_millis(100);
-/// The space that stays around an image that is made smaller to fit.
-const FIT_MARGIN: f32 = 10.0;
 /// The side of a square of the checkerboard.
 const SQUARE: f32 = 8.0;
+/// What a line of the wheel scrolls: a turn is three, and 100 pixels in a browser.
+const WHEEL_LINE: f32 = 100.0 / 3.0;
+/// What one press of an arrow key scrolls, as in a browser.
+const LINE_SCROLL: f32 = 40.0;
 /// `.monaco-editor-pane-placeholder`: the widest its text gets, and the space between its parts.
 const MESSAGE_WIDTH: f32 = 450.0;
 const MESSAGE_GAP: f32 = 10.0;
 
 /// What the window does for the viewer.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, PartialEq)]
 pub enum ViewerEvent {
     /// "Open in Text Editor" was clicked.
     OpenAsText,
+    /// The image or its scale changed: what the status bar says of it.
+    Changed,
+    /// The context menu is asked for, here.
+    Menu(Point<Pixels>),
+}
+
+/// A scrollbar's slider being dragged.
+#[derive(Clone, Copy)]
+struct Drag {
+    vertical: bool,
+    /// Where the mouse went down, and the scroll then.
+    from: Point<Pixels>,
+    scroll: Pair,
+    bar: Scrollbar,
 }
 
 pub struct ImageViewer {
@@ -52,18 +74,23 @@ pub struct ImageViewer {
     failed: bool,
     /// The file being read. A newer reading takes its place.
     reading: Option<Task<()>>,
-    /// The size of the viewer, as it was last drawn.
-    view: Rc<Cell<Size<Pixels>>>,
+    file_size: Option<usize>,
+    zoom: Zoom,
+    /// The image made ready for its scale, and the making of it.
+    sharp: Option<(Wanted, Arc<RenderImage>)>,
+    sharpening: Option<(Wanted, Task<()>)>,
+    /// Where the viewer is in the window, as it was last drawn.
+    view: Rc<Cell<Bounds<Pixels>>>,
+    /// The mouse went down on the image: whether the click makes it smaller. `None` when it only
+    /// gives the viewer the keyboard.
+    click: Option<bool>,
+    drag: Option<Drag>,
 }
 
 impl ImageViewer {
     pub fn new(path: PathBuf, backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Self {
-        cx.on_release(|viewer, cx| {
-            if let Some(shown) = viewer.shown.take() {
-                forget(shown, cx);
-            }
-        })
-        .detach();
+        cx.on_release(|viewer, cx| viewer.forget_images(cx))
+            .detach();
         let mut viewer = Self {
             focus: cx.focus_handle(),
             path,
@@ -71,12 +98,44 @@ impl ImageViewer {
             shown: None,
             failed: false,
             reading: None,
+            file_size: None,
+            zoom: Zoom::default(),
+            sharp: None,
+            sharpening: None,
             view: Rc::default(),
+            click: None,
+            drag: None,
         };
         viewer.read(None, cx);
         viewer
     }
 
+    /// The image that shows.
+    pub fn picture(&self) -> Option<&Picture> {
+        self.shown.as_ref()
+    }
+
+    /// The size of the file that was read, an image or not.
+    pub fn file_size(&self) -> Option<usize> {
+        self.file_size
+    }
+
+    pub fn scale(&self) -> Scale {
+        self.zoom.scale
+    }
+
+    /// `getViewState`
+    pub fn view_state(&self) -> Zoom {
+        self.zoom
+    }
+
+    /// The size and the scroll it gets, also when it is not read yet.
+    pub fn restore(&mut self, state: Zoom, cx: &mut Context<Self>) {
+        self.zoom = state;
+        cx.emit(ViewerEvent::Changed);
+        cx.notify();
+    }
+
     /// The file has another name now.
     pub fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
         if self.path != path {
@@ -109,7 +168,7 @@ impl ImageViewer {
             };
             let decoded = cx.background_spawn(async move {
                 let content = read.await.ok()?;
-                Some(pictures::decode(content.bytes, svg))
+                Some((content.bytes.len(), pictures::decode(content.bytes, svg)))
             });
             let decoded = decoded.await;
             // Fails only when the viewer is gone.
@@ -117,60 +176,349 @@ impl ImageViewer {
         }));
     }
 
-    /// The file was read: `None` when it could not be.
-    fn arrived(&mut self, decoded: Option<Result<Picture, String>>, cx: &mut Context<Self>) {
+    /// The file was read: `None` when it could not be. The scale and the scroll stay.
+    fn arrived(
+        &mut self,
+        decoded: Option<(usize, Result<Picture, String>)>,
+        cx: &mut Context<Self>,
+    ) {
         self.reading = None;
-        let picture = match decoded {
-            Some(Ok(picture)) => Some(picture),
+        let (file_size, picture) = match decoded {
+            Some((size, picture)) => (Some(size), picture.ok()),
             // The image as it was stays.
             None if self.shown.is_some() => return,
-            _ => None,
+            None => (None, None),
         };
+        self.file_size = file_size;
         self.failed = picture.is_none();
-        if let Some(old) = std::mem::replace(&mut self.shown, picture) {
-            forget(old, cx);
+        if self.failed {
+            self.zoom = Zoom::default();
         }
+        self.forget_images(cx);
+        self.shown = picture;
+        cx.emit(ViewerEvent::Changed);
         cx.notify();
     }
 
-    /// The width and height the image shows at.
-    fn shown_size(&self, picture: &Picture) -> (f32, f32) {
-        let view = self.view.get();
-        let scale = fit(
-            (view.width.as_f32(), view.height.as_f32()),
-            (picture.width, picture.height),
-        );
-        (picture.width * scale, picture.height * scale)
+    /// Out of the memory of the graphics card, once this frame is drawn.
+    fn forget_images(&mut self, cx: &mut App) {
+        self.sharpening = None;
+        let sharp = self.sharp.take().map(|(_, image)| image);
+        for image in self
+            .shown
+            .take()
+            .map(|shown| shown.image)
+            .into_iter()
+            .chain(sharp)
+        {
+            cx.defer(move |cx| cx.drop_image(image, None));
+        }
+    }
+
+    fn view_size(&self) -> Pair {
+        let size = self.view.get().size;
+        (size.width.as_f32(), size.height.as_f32())
     }
 
-    fn render_image(&self, colors: &Colors) -> Option<AnyElement> {
+    /// Where the image is, once it and the size of the viewer are known.
+    fn layout(&self) -> Option<Layout> {
         let picture = self.shown.as_ref()?;
-        let view = self.view.get();
-        // Its place is known once the viewer was drawn.
-        if view.width <= px(0.0) || view.height <= px(0.0) {
-            return None;
+        let view = self.view_size();
+        (view.0 > 0.0 && view.1 > 0.0)
+            .then(|| self.zoom.layout(view, (picture.width, picture.height)))
+    }
+
+    pub fn set_scale(&mut self, scale: Scale, cx: &mut Context<Self>) {
+        let Some(picture) = &self.shown else {
+            return;
+        };
+        let size = (picture.width, picture.height);
+        self.zoom.set(scale, self.view_size(), size);
+        cx.emit(ViewerEvent::Changed);
+        cx.notify();
+    }
+
+    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
+        if let Some(layout) = self.layout() {
+            self.set_scale(Scale::By(zoom::next_level(layout.scale)), cx);
+        }
+    }
+
+    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
+        if let Some(layout) = self.layout() {
+            self.set_scale(Scale::By(zoom::previous_level(layout.scale)), cx);
+        }
+    }
+
+    /// `copyImage`: the image that shows goes to the clipboard as a PNG file, also when the file
+    /// changed since.
+    pub fn copy(&self, cx: &mut Context<Self>) {
+        if let Some(picture) = &self.shown {
+            copy_picture(picture, cx);
+        }
+    }
+
+    fn scroll_to(&mut self, left: f32, top: f32, cx: &mut Context<Self>) {
+        if let Some(layout) = self.layout() {
+            self.zoom.scroll_to(left, top, &layout);
+            cx.notify();
+        }
+    }
+
+    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
+        let delta = match event.delta {
+            ScrollDelta::Pixels(delta) => (delta.x.as_f32(), delta.y.as_f32()),
+            ScrollDelta::Lines(delta) => (delta.x * WHEEL_LINE, delta.y * WHEEL_LINE),
+        };
+        let Some(layout) = self.layout() else {
+            return;
+        };
+        if event.modifiers.control {
+            if delta.1 != 0.0 {
+                self.set_scale(Scale::By(zoom::wheel(layout.scale, delta.1 > 0.0)), cx);
+            }
+            return;
+        }
+        let (left, top) = layout.scroll;
+        self.scroll_to(left - delta.0, top - delta.1, cx);
+    }
+
+    /// The keys of the menu, and those that scroll a page in a browser.
+    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
+        let Some(layout) = self.layout() else {
+            return;
+        };
+        let modifiers = event.keystroke.modifiers;
+        let key = event.keystroke.key.as_str();
+        if key == "menu" || (key == "f10" && modifiers.shift) {
+            cx.stop_propagation();
+            cx.emit(ViewerEvent::Menu(self.view.get().center()));
+            return;
+        }
+        if modifiers.control || modifiers.alt || modifiers.platform {
+            return;
         }
-        let (width, height) = self.shown_size(picture);
+        let page = layout.client.1 * 0.875;
+        let (left, top) = layout.scroll;
+        let (left, top) = match key {
+            "up" => (left, top - LINE_SCROLL),
+            "down" => (left, top + LINE_SCROLL),
+            "left" => (left - LINE_SCROLL, top),
+            "right" => (left + LINE_SCROLL, top),
+            "pageup" => (left, top - page),
+            "pagedown" => (left, top + page),
+            "space" if modifiers.shift => (left, top - page),
+            "space" => (left, top + page),
+            "home" => (left, 0.0),
+            "end" => (left, f32::MAX),
+            _ => return,
+        };
+        cx.stop_propagation();
+        self.scroll_to(left, top, cx);
+    }
+
+    /// Has the image made ready for its scale, unless it is.
+    fn sharpen(&mut self, layout: &Layout, density: f32, cx: &mut Context<Self>) {
+        let Some(picture) = &self.shown else {
+            return;
+        };
+        // What shows, in pixels of the image.
+        let scale = layout.scale.max(f32::MIN_POSITIVE);
+        let start = |origin: f32| (-origin).max(0.0) / scale;
+        let from = (start(layout.origin.0), start(layout.origin.1));
+        let end = |from: f32, client: f32, size: f32| (from + client / scale).min(size);
+        let to = (
+            end(from.0, layout.client.0, picture.width),
+            end(from.1, layout.client.1, picture.height),
+        );
+        let wanted = Wanted::new(picture, layout.scale, density, from, to);
+        let Some(wanted) = wanted else {
+            self.sharpening = None;
+            if let Some((_, old)) = self.sharp.take() {
+                cx.defer(move |cx| cx.drop_image(old, None));
+            }
+            return;
+        };
+        if self
+            .sharp
+            .as_ref()
+            .is_some_and(|(made, _)| made.serves(&wanted))
+        {
+            self.sharpening = None;
+            return;
+        }
+        if self
+            .sharpening
+            .as_ref()
+            .is_some_and(|(made, _)| made.serves(&wanted))
+        {
+            return;
+        }
+        let (picture, svg) = (picture.clone(), cx.svg_renderer());
+        let made = cx.background_spawn(async move { sharp::make(&picture, &wanted, &svg) });
+        let task = cx.spawn(async move |viewer, cx| {
+            let made = made.await;
+            // Fails only when the viewer is gone.
+            let _ = viewer.update(cx, |viewer, cx| {
+                // One that is not made shows as it is; it is not tried again.
+                let Some(made) = made else { return };
+                viewer.sharpening = None;
+                if let Some((_, old)) = viewer.sharp.replace((wanted, Arc::new(made))) {
+                    cx.defer(move |cx| cx.drop_image(old, None));
+                }
+                cx.notify();
+            });
+        });
+        self.sharpening = Some((wanted, task));
+    }
+
+    fn render_image(&self, layout: &Layout, colors: &Colors) -> Option<AnyElement> {
+        let picture = self.shown.as_ref()?;
+        let (width, height) = layout.size;
+        let own = picture.image.size(0);
+        let whole = Region {
+            x: 0,
+            y: 0,
+            width: own.width.0 as u32,
+            height: own.height.0 as u32,
+        };
+        // The image made ready shows in its place, when it has all that is to be seen.
+        let shown = self.sharpening.as_ref().map(|(wanted, _)| wanted.shown);
+        let (part, image) = match &self.sharp {
+            Some((made, image)) if made.covers(shown) => (made.made, image.clone()),
+            _ => (whole, picture.image.clone()),
+        };
+        let across = |pixels: u32| pixels as f32 / whole.width.max(1) as f32 * width;
+        let down = |pixels: u32| pixels as f32 / whole.height.max(1) as f32 * height;
+        // `zoom` makes the checkerboard larger too.
+        let square = match self.zoom.scale {
+            Scale::Fit => SQUARE,
+            Scale::By(scale) => SQUARE * scale,
+        };
         Some(
             div()
                 .debug_selector(|| "image-viewer-image".into())
                 .absolute()
-                .left(px((view.width.as_f32() - width) / 2.0))
-                .top(px((view.height.as_f32() - height) / 2.0))
+                .left(px(layout.origin.0))
+                .top(px(layout.origin.1))
                 .w(px(width))
                 .h(px(height))
-                .bg(checkerboard(rgba(colors.image_checker), SQUARE))
+                .bg(checkerboard(rgba(colors.image_checker), square))
                 .child(
-                    img(picture.image.clone())
+                    img(image)
                         // The frames of a moving image are counted by it.
                         .id("image-viewer-picture")
                         .object_fit(ObjectFit::Fill)
-                        .size_full(),
+                        .absolute()
+                        .left(px(across(part.x)))
+                        .top(px(down(part.y)))
+                        .w(px(across(part.width)))
+                        .h(px(down(part.height))),
                 )
                 .into_any_element(),
         )
     }
 
+    fn render_scrollbar(
+        &self,
+        vertical: bool,
+        layout: &Layout,
+        colors: &Colors,
+        cx: &mut Context<Self>,
+    ) -> Option<AnyElement> {
+        let of = |pair: Pair| f64::from(if vertical { pair.1 } else { pair.0 });
+        let scroll = layout.scroll;
+        let bar = Scrollbar::new(of(layout.client), of(layout.content), of(scroll), 0.0)?;
+        let name = if vertical {
+            "image-viewer-scrollbar"
+        } else {
+            "image-viewer-scrollbar-horizontal"
+        };
+        let dragged = self.drag.is_some_and(|drag| drag.vertical == vertical);
+        let color = if dragged {
+            colors.scrollbar_slider_active
+        } else {
+            colors.scrollbar_slider
+        };
+        let hover = if dragged {
+            colors.scrollbar_slider_active
+        } else {
+            colors.scrollbar_slider_hover
+        };
+        let (at, long) = (
+            px(bar.slider_position() as f32),
+            px(bar.slider_size() as f32),
+        );
+        let slider = div()
+            .absolute()
+            .bg(rgba(color))
+            .hover(move |style| style.bg(rgba(hover)));
+        let track = div()
+            .id(name)
+            .debug_selector(move || name.into())
+            .absolute()
+            .cursor(CursorStyle::Arrow)
+            .on_mouse_down(
+                MouseButton::Left,
+                cx.listener(move |viewer, event: &MouseDownEvent, _, cx| {
+                    cx.stop_propagation();
+                    let origin = viewer.view.get().origin;
+                    let at = event.position - origin;
+                    let offset = f64::from(if vertical { at.y } else { at.x }.as_f32());
+                    let slider = bar.slider_position();
+                    let mut scroll = scroll;
+                    if offset < slider || offset >= slider + bar.slider_size() {
+                        let to = bar.position_for_click(offset).max(0.0) as f32;
+                        if vertical {
+                            scroll.1 = to;
+                        } else {
+                            scroll.0 = to;
+                        }
+                        viewer.scroll_to(scroll.0, scroll.1, cx);
+                    }
+                    viewer.drag = Some(Drag {
+                        vertical,
+                        from: event.position,
+                        scroll,
+                        bar,
+                    });
+                    cx.notify();
+                }),
+            );
+        Some(if vertical {
+            track
+                .top_0()
+                .right_0()
+                .w(px(SCROLLBAR))
+                .h(px(layout.client.1))
+                .child(slider.left_0().w_full().top(at).h(long))
+                .into_any_element()
+        } else {
+            track
+                .bottom_0()
+                .left_0()
+                .h(px(SCROLLBAR))
+                .w(px(layout.client.0))
+                .child(slider.top_0().h_full().left(at).w(long))
+                .into_any_element()
+        })
+    }
+
+    fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
+        let Some(drag) = self.drag else {
+            return;
+        };
+        let moved = event.position - drag.from;
+        let moved = if drag.vertical { moved.y } else { moved.x };
+        let moved = drag.bar.distance_for_drag(moved.as_f32().into()) as f32;
+        let (left, top) = drag.scroll;
+        if drag.vertical {
+            self.scroll_to(left, top + moved, cx);
+        } else {
+            self.scroll_to(left + moved, top, cx);
+        }
+    }
+
     /// `#showError`, laid out as an editor's placeholder.
     fn render_message(&self, colors: &Colors, cx: &mut Context<Self>) -> AnyElement {
         let hover = colors.button_hover_bg;
@@ -213,15 +561,19 @@ impl ImageViewer {
     }
 }
 
-/// How much an image is made smaller to fit in the viewer; never larger.
-fn fit(view: (f32, f32), image: (f32, f32)) -> f32 {
-    let part = |view: f32, image: f32| (view - 2.0 * FIT_MARGIN).max(0.0) / image.max(1.0);
-    part(view.0, image.0).min(part(view.1, image.1)).min(1.0)
-}
-
-/// Out of the memory of the graphics card, once this frame is drawn.
-fn forget(picture: Picture, cx: &mut App) {
-    cx.defer(move |cx| cx.drop_image(picture.image, None));
+/// Puts an image on the clipboard as a PNG file, once it is made one.
+pub fn copy_picture(picture: &Picture, cx: &mut App) {
+    let (picture, svg) = (picture.clone(), cx.svg_renderer());
+    let png = cx
+        .background_executor()
+        .spawn(async move { picture.png(&svg) });
+    cx.spawn(async move |cx| {
+        if let Some(png) = png.await {
+            let image = Image::from_bytes(ImageFormat::Png, png);
+            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
+        }
+    })
+    .detach();
 }
 
 impl EventEmitter<ViewerEvent> for ImageViewer {}
@@ -233,13 +585,18 @@ impl Focusable for ImageViewer {
 }
 
 impl Render for ImageViewer {
-    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
         let colors = active_theme::colors(cx);
-        let content = if self.failed {
-            Some(self.render_message(&colors, cx))
-        } else {
-            self.render_image(&colors)
-        };
+        let mut content = Vec::new();
+        if self.failed {
+            content.push(self.render_message(&colors, cx));
+        } else if let Some(layout) = self.layout() {
+            self.sharpen(&layout, window.scale_factor(), cx);
+            content.extend(self.render_image(&layout, &colors));
+            content.extend(self.render_scrollbar(true, &layout, &colors, cx));
+            content.extend(self.render_scrollbar(false, &layout, &colors, cx));
+        }
+        let ready = self.shown.is_some();
         let view = self.view.clone();
         let viewer = cx.weak_entity();
         div()
@@ -247,10 +604,54 @@ impl Render for ImageViewer {
             .debug_selector(|| "image-viewer".into())
             .key_context("imagePreview")
             .track_focus(&self.focus)
+            // Before the mouse gives it the keyboard.
+            .capture_any_mouse_down(cx.listener(|viewer, event: &MouseDownEvent, window, _| {
+                viewer.click = (event.button == MouseButton::Left
+                    && viewer.focus.is_focused(window))
+                .then_some(event.modifiers.control);
+            }))
             .on_mouse_down(
                 MouseButton::Left,
                 cx.listener(|viewer, _, window, cx| window.focus(&viewer.focus, cx)),
             )
+            .on_click(cx.listener(|viewer, _, _, cx| match viewer.click.take() {
+                Some(true) => viewer.zoom_out(cx),
+                Some(false) => viewer.zoom_in(cx),
+                None => {}
+            }))
+            .on_mouse_down(
+                MouseButton::Right,
+                cx.listener(|viewer, event: &MouseDownEvent, window, cx| {
+                    window.focus(&viewer.focus, cx);
+                    if viewer.shown.is_some() {
+                        cx.emit(ViewerEvent::Menu(event.position));
+                    }
+                }),
+            )
+            .on_scroll(cx.listener(|viewer, event: &ScrollEvent, _, cx| viewer.wheel(event, cx)))
+            .on_key_down(cx.listener(Self::key_down))
+            .when(self.drag.is_some(), |element| {
+                element
+                    .on_mouse_move(cx.listener(|viewer, event: &MouseMoveEvent, _, cx| {
+                        viewer.dragged(event, cx);
+                    }))
+                    .on_mouse_up(
+                        MouseButton::Left,
+                        cx.listener(|viewer, _, _, cx| {
+                            viewer.drag = None;
+                            cx.notify();
+                        }),
+                    )
+                    .on_mouse_up_out(
+                        MouseButton::Left,
+                        cx.listener(|viewer, _, _, cx| {
+                            viewer.drag = None;
+                            cx.notify();
+                        }),
+                    )
+            })
+            // GPUI has no `zoom-in` and `zoom-out`.
+            .when(ready, |element| element.cursor_pointer())
             .relative()
             .size_full()
             .overflow_hidden()
@@ -259,7 +660,7 @@ impl Render for ImageViewer {
             .child(
                 canvas(
                     move |bounds, _, cx| {
-                        if view.replace(bounds.size) != bounds.size {
+                        if view.replace(bounds).size != bounds.size {
                             // Drawn again, for the size it has now.
                             cx.defer(move |cx| {
                                 // Fails only when the viewer is gone.
diff --git a/crates/ui/src/image_viewer/sharp.rs b/crates/ui/src/image_viewer/sharp.rs
index 87e4f8e..9c0ff78 100644
--- a/crates/ui/src/image_viewer/sharp.rs
+++ b/crates/ui/src/image_viewer/sharp.rs
@@ -1,3 +1,222 @@
+//! The image made ready for the scale it shows at. GPUI draws an image of any size by mixing the
+//! four pixels nearest to each point: pixels that `image-rendering: pixelated` keeps square would
+//! blur, and an image made much smaller would flicker. So those are made here, in the
+//! background, and a drawing is drawn at its scale. Only the part around what shows is made of an
+//! image made larger.
+
+use gpui::{DevicePixels, RenderImage, SvgRenderer};
+use image::{Frame, RgbaImage};
+
+use super::zoom::{PIXELATED, Pair};
+use crate::pictures::Picture;
+
+/// The largest side a texture of the graphics card can have.
+const MAX_TEXTURE: u32 = 16_384;
+/// The most pixels that are made of an image, all its frames together.
+const MAX_PIXELS: u64 = 32 * 1024 * 1024;
+/// The most pixels a drawing is drawn with.
+const MAX_DRAWING: f32 = 16.0 * 1024.0 * 1024.0;
+/// Below this scale GPUI would skip pixels.
+const SMALL: f32 = 0.5;
+
+/// A part of an image, in its pixels.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Region {
+    pub x: u32,
+    pub y: u32,
+    pub width: u32,
+    pub height: u32,
+}
+
+impl Region {
+    fn contains(&self, other: &Region) -> bool {
+        self.x <= other.x
+            && self.y <= other.y
+            && self.x + self.width >= other.x + other.width
+            && self.y + self.height >= other.y + other.height
+    }
+
+    /// The pixels from `from` to `to`, with those a `part` of that further, of an image of this
+    /// size.
+    fn around(from: Pair, to: Pair, part: f32, size: (u32, u32)) -> Self {
+        let (width, height) = ((to.0 - from.0) * part, (to.1 - from.1) * part);
+        let start = |from: f32, more: f32| (from - more).floor().max(0.0) as u32;
+        let end = |to: f32, more: f32, size: u32| ((to + more).ceil().max(0.0) as u32).min(size);
+        let (x, y) = (start(from.0, width), start(from.1, height));
+        Region {
+            x,
+            y,
+            width: end(to.0, width, size.0).saturating_sub(x),
+            height: end(to.1, height, size.1).saturating_sub(y),
+        }
+    }
+}
+
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub enum How {
+    /// Each pixel a square of this many.
+    Squares(u32),
+    /// Made smaller, to this scale.
+    Smaller(f32),
+    /// Drawn at this scale.
+    Drawn(f32),
+}
+
+/// What is to be made of an image.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub struct Wanted {
+    pub how: How,
+    /// What shows.
+    pub shown: Region,
+    /// What is made.
+    pub made: Region,
+}
+
+impl Wanted {
+    /// What an image needs at this scale, on a screen with so many pixels for one of the page,
+    /// when the part from `from` to `to` of it shows. `None`: it is right as it is.
+    pub fn new(picture: &Picture, scale: f32, density: f32, from: Pair, to: Pair) -> Option<Self> {
+        let size = picture.image.size(0);
+        let (width, height) = (size.width.0.max(0) as u32, size.height.0.max(0) as u32);
+        let whole = Region {
+            x: 0,
+            y: 0,
+            width,
+            height,
+        };
+        let device = scale * density;
+        if picture.is_drawing() {
+            let (width, height) = (picture.width, picture.height);
+            let most = (MAX_DRAWING / (width * height).max(1.0)).sqrt();
+            let side = MAX_TEXTURE as f32 / width.max(height).max(1.0);
+            // What was drawn when it was read is twice as large as it is.
+            return (!(1.0..=2.0).contains(&device)).then_some(Self {
+                how: How::Drawn(device.min(most).min(side)),
+                shown: whole,
+                made: whole,
+            });
+        }
+        if scale >= PIXELATED || (device > SMALL && width.max(height) > MAX_TEXTURE) {
+            let shown = Region::around(from, to, 0.0, (width, height));
+            return Some(Self {
+                how: How::Squares((device.round() as u32).max(1)),
+                shown,
+                made: Region::around(from, to, 0.25, (width, height)),
+            });
+        }
+        (device <= SMALL).then_some(Self {
+            how: How::Smaller(device),
+            shown: whole,
+            made: whole,
+        })
+    }
+
+    /// Whether what was made has all of this part.
+    pub fn covers(&self, shown: Option<Region>) -> bool {
+        shown.is_none_or(|shown| self.made.contains(&shown))
+    }
+
+    /// Whether what was made for `self` is right for `other`.
+    pub fn serves(&self, other: &Wanted) -> bool {
+        self.how == other.how && self.made.contains(&other.shown)
+    }
+}
+
+/// Makes it. `None` when that is too large, or fails.
+pub fn make(picture: &Picture, wanted: &Wanted, svg: &SvgRenderer) -> Option<RenderImage> {
+    let image = &picture.image;
+    let make: &dyn Fn(&[u8], usize) -> RgbaImage = match &wanted.how {
+        How::Drawn(scale) => {
+            let factor = scale / gpui::SMOOTH_SVG_SCALE_FACTOR;
+            let drawn = svg.render_single_frame(&picture.source, factor).ok()?;
+            let size = drawn.size(0);
+            let pixels = drawn.as_bytes(0)?.to_vec();
+            let buffer = RgbaImage::from_raw(side(size.width), side(size.height), pixels)?;
+            return Some(RenderImage::new(vec![Frame::new(buffer)]));
+        }
+        How::Squares(times) => &|pixels, width| squares(pixels, width, wanted.made, *times),
+        How::Smaller(scale) => &|pixels, width| smaller(pixels, width, wanted.made, *scale),
+    };
+    let part = match wanted.how {
+        How::Squares(times) => u64::from(times * times),
+        _ => 1,
+    };
+    let pixels = u64::from(wanted.made.width) * u64::from(wanted.made.height) * part;
+    if wanted.made.width == 0
+        || wanted.made.height == 0
+        || pixels * image.frame_count() as u64 > MAX_PIXELS && matches!(wanted.how, How::Squares(_))
+    {
+        return None;
+    }
+    let width = side(image.size(0).width) as usize;
+    let frames: Option<Vec<Frame>> = (0..image.frame_count())
+        .map(|frame| {
+            let made = make(image.as_bytes(frame)?, width);
+            Some(Frame::from_parts(made, 0, 0, image.delay(frame)))
+        })
+        .collect();
+    Some(RenderImage::new(frames?))
+}
+
+fn side(side: DevicePixels) -> u32 {
+    side.0.max(0) as u32
+}
+
+/// A part of an image with each pixel made a square.
+fn squares(pixels: &[u8], width: usize, part: Region, times: u32) -> RgbaImage {
+    let times = times as usize;
+    let mut out =
+        Vec::with_capacity(part.width as usize * part.height as usize * times * times * 4);
+    for y in part.y..part.y + part.height {
+        let start = (y as usize * width + part.x as usize) * 4;
+        let row = out.len();
+        for pixel in pixels[start..start + part.width as usize * 4]
+            .as_chunks::<4>()
+            .0
+        {
+            for _ in 0..times {
+                out.extend_from_slice(pixel);
+            }
+        }
+        let end = out.len();
+        for _ in 1..times {
+            out.extend_from_within(row..end);
+        }
+    }
+    RgbaImage::from_raw(part.width * times as u32, part.height * times as u32, out)
+        .unwrap_or_default()
+}
+
+/// An image made smaller: each pixel is what the pixels it stands for are together. A pixel that
+/// is less opaque counts less.
+fn smaller(pixels: &[u8], width: usize, part: Region, scale: f32) -> RgbaImage {
+    let sized = |side: u32| ((side as f32 * scale).round() as u32).clamp(1, side.max(1));
+    let (to_width, to_height) = (sized(part.width), sized(part.height));
+    let range = |at: u32, to: u32, from: u32| {
+        let start = u64::from(at) * u64::from(from) / u64::from(to);
+        let end = u64::from(at + 1) * u64::from(from) / u64::from(to);
+        start as usize..end.max(start + 1) as usize
+    };
+    RgbaImage::from_fn(to_width, to_height, |x, y| {
+        let (mut colors, mut alpha, mut count) = ([0_u64; 3], 0_u64, 0_u64);
+        for y in range(y, to_height, part.height) {
+            let columns = range(x, to_width, part.width);
+            let row = &pixels[(y * width + columns.start) * 4..(y * width + columns.end) * 4];
+            for pixel in row.as_chunks::<4>().0 {
+                let opaque = u64::from(pixel[3]);
+                for (sum, color) in colors.iter_mut().zip(pixel) {
+                    *sum += u64::from(*color) * opaque;
+                }
+                alpha += opaque;
+                count += 1;
+            }
+        }
+        let color = |sum: u64| (sum / alpha.max(1)) as u8;
+        let [a, b, c] = colors.map(color);
+        image::Rgba([a, b, c, (alpha / count.max(1)) as u8])
+    })
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/ui/src/image_viewer/zoom.rs b/crates/ui/src/image_viewer/zoom.rs
index debc226..0806c9c 100644
--- a/crates/ui/src/image_viewer/zoom.rs
+++ b/crates/ui/src/image_viewer/zoom.rs
@@ -1,3 +1,168 @@
+//! How large an image shows and which part of it: `#applyScale` and the zoom levels of VS Code
+//! 1.150.0's `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts`, and what a browser
+//! does for `overflow: auto` (MIT, Copyright (c) Microsoft Corporation).
+
+/// The space that stays around an image that is made smaller to fit.
+const FIT_MARGIN: f32 = 10.0;
+/// `::-webkit-scrollbar`
+pub const SCROLLBAR: f32 = 10.0;
+
+const MIN_SCALE: f32 = 0.1;
+const MAX_SCALE: f32 = 20.0;
+const ZOOM_LEVELS: [f32; 18] = [
+    0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.5, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0,
+];
+/// `PIXELATION_THRESHOLD`: from here the pixels of the image show as squares.
+pub const PIXELATED: f32 = 3.0;
+/// What a turn of the wheel changes the scale by.
+const WHEEL_FACTOR: f32 = 0.075;
+
+/// A width and a height, or a place from the left and the top.
+pub type Pair = (f32, f32);
+
+/// `getNextZoomLevel`
+pub fn next_level(scale: f32) -> f32 {
+    let next = ZOOM_LEVELS.into_iter().find(|level| *level > scale);
+    next.unwrap_or(MAX_SCALE)
+}
+
+/// `getPreviousZoomLevel`
+pub fn previous_level(scale: f32) -> f32 {
+    let previous = ZOOM_LEVELS.into_iter().rfind(|level| *level < scale);
+    previous.unwrap_or(MIN_SCALE)
+}
+
+#[derive(Debug, Clone, Copy, PartialEq, Default)]
+pub enum Scale {
+    /// All of the image, made smaller when it has to be.
+    #[default]
+    Fit,
+    /// So many pixels of the page for one of the image.
+    By(f32),
+}
+
+impl Scale {
+    /// `getImageZoomLabel`
+    pub fn label(self) -> String {
+        match self {
+            Scale::Fit => "Whole Image".into(),
+            Scale::By(scale) => format!("{}%", (scale * 100.0).round()),
+        }
+    }
+}
+
+/// `IImageViewerViewState`: how large the image is, and how far it is scrolled.
+#[derive(Debug, Clone, Copy, PartialEq, Default)]
+pub struct Zoom {
+    pub scale: Scale,
+    pub left: f32,
+    pub top: f32,
+}
+
+/// Where an image is in the viewer.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub struct Layout {
+    /// The scale as a number: `#getNumericScale`.
+    pub scale: f32,
+    /// The size the image shows at.
+    pub size: Pair,
+    /// Its top left corner in the viewer.
+    pub origin: Pair,
+    /// How far it is scrolled: `scrollLeft` and `scrollTop`.
+    pub scroll: Pair,
+    /// The part of the viewer beside the scrollbars.
+    pub client: Pair,
+    /// What can be scrolled through: `scrollWidth` and `scrollHeight`.
+    pub content: Pair,
+}
+
+impl Zoom {
+    /// The place of an image of this size in a viewer of this size.
+    pub fn layout(&self, view: Pair, image: Pair) -> Layout {
+        let scale = match self.scale {
+            Scale::Fit => fit(view, image),
+            Scale::By(scale) => scale,
+        };
+        let size = (image.0 * scale, image.1 * scale);
+        let mut client = view;
+        if self.scale != Scale::Fit {
+            // A scrollbar takes space, which can make the other one needed.
+            let vertical = size.1 > view.1;
+            if vertical {
+                client.0 -= SCROLLBAR;
+            }
+            if size.0 > client.0 {
+                client.1 -= SCROLLBAR;
+                if !vertical && size.1 > client.1 {
+                    client.0 -= SCROLLBAR;
+                }
+            }
+        }
+        let client = (client.0.max(0.0), client.1.max(0.0));
+        let content = (size.0.max(client.0), size.1.max(client.1));
+        let left = self.left.clamp(0.0, content.0 - client.0);
+        let top = self.top.clamp(0.0, content.1 - client.1);
+        Layout {
+            scale,
+            size,
+            origin: (
+                (content.0 - size.0) / 2.0 - left,
+                (content.1 - size.1) / 2.0 - top,
+            ),
+            scroll: (left, top),
+            client,
+            content,
+        }
+    }
+
+    /// `#applyScale`: what is in the middle of the viewer stays there.
+    pub fn set(&mut self, scale: Scale, view: Pair, image: Pair) {
+        let before = self.layout(view, image);
+        let middle = |scroll: f32, client: f32, content: f32| {
+            if content > 0.0 {
+                (scroll + client / 2.0) / content
+            } else {
+                0.5
+            }
+        };
+        let x = middle(before.scroll.0, before.client.0, before.content.0);
+        let y = middle(before.scroll.1, before.client.1, before.content.1);
+        *self = match scale {
+            Scale::Fit => Self::default(),
+            Scale::By(scale) => Self {
+                scale: Scale::By(scale.clamp(MIN_SCALE, MAX_SCALE)),
+                ..Self::default()
+            },
+        };
+        if self.scale != Scale::Fit {
+            let after = self.layout(view, image);
+            self.scroll_to(
+                after.content.0 * x - after.client.0 / 2.0,
+                after.content.1 * y - after.client.1 / 2.0,
+                &after,
+            );
+        }
+    }
+
+    /// Scrolls to this place, or as near as it can.
+    pub fn scroll_to(&mut self, left: f32, top: f32, layout: &Layout) {
+        self.left = left.clamp(0.0, layout.content.0 - layout.client.0);
+        self.top = top.clamp(0.0, layout.content.1 - layout.client.1);
+    }
+}
+
+/// The scale after the wheel turned with Ctrl down, `up` or down.
+pub fn wheel(scale: f32, up: bool) -> f32 {
+    let delta = if up { -1.0 } else { 1.0 };
+    scale * (1.0 - delta * WHEEL_FACTOR)
+}
+
+/// How much an image is made smaller to fit in the viewer; never larger.
+fn fit(view: Pair, image: Pair) -> f32 {
+    let part = |view: f32, image: f32| (view - 2.0 * FIT_MARGIN).max(0.0) / image.max(1.0);
+    part(view.0, image.0).min(part(view.1, image.1)).min(1.0)
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index bb88cb1..9f6f46d 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -25,7 +25,7 @@ use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
 use gpui::{
     App, Context, EventEmitter, FocusHandle, Focusable, Font, FontFallbacks, FontFeatures,
     FontStyle, FontWeight, IntoElement, ListAlignment, ListOffset, ListState, MouseButton, Pixels,
-    Render, Size, Task, Window, canvas, div, list, point, prelude::*, px, rgba,
+    Point, Render, Size, Task, Window, canvas, div, list, point, prelude::*, px, rgba,
 };
 use markdown::{Align, Block, BlockKind, Inline, Link, Style};
 use percent_encoding::percent_decode_str;
@@ -33,6 +33,8 @@ use settings::MarkdownPreviewOptions;
 
 use crate::active_theme;
 use crate::editor_font::pick_families;
+use crate::links::scheme;
+use crate::pictures::Picture;
 
 /// `markdown.css`: the space at the left and right of the page.
 const SIDE_PADDING: f32 = 26.0;
@@ -68,6 +70,33 @@ type TextId = (usize, usize);
 /// The narrowest and the widest a column of a table can be.
 type Column = (f32, f32);
 
+/// The image a menu is of: `addImageContexts`.
+#[derive(Clone)]
+pub struct MenuImage {
+    /// Its address in the document.
+    pub src: String,
+    pub picture: Picture,
+}
+
+impl MenuImage {
+    /// Whether it is a file, and not of the web: `localImage`.
+    pub fn is_local(&self) -> bool {
+        !matches!(scheme(&self.src).as_deref(), Some("http" | "https"))
+    }
+}
+
+impl PartialEq for MenuImage {
+    fn eq(&self, other: &Self) -> bool {
+        self.src == other.src && self.picture.image.id == other.picture.image.id
+    }
+}
+
+impl std::fmt::Debug for MenuImage {
+    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
+        f.debug_tuple("MenuImage").field(&self.src).finish()
+    }
+}
+
 /// What the window does for a preview.
 #[derive(Debug, Clone, PartialEq)]
 pub enum PreviewEvent {
@@ -77,6 +106,8 @@ pub enum PreviewEvent {
     Scrolled(f64),
     /// A double click, on this line of the document.
     DoubleClicked(usize),
+    /// The menu of an image is asked for, here.
+    ImageMenu(MenuImage, Point<Pixels>),
     /// The text changed a moment ago: it is time to show it.
     Refresh,
 }
diff --git a/crates/ui/src/markdown_preview/images.rs b/crates/ui/src/markdown_preview/images.rs
index ba6c06d..9ea40a6 100644
--- a/crates/ui/src/markdown_preview/images.rs
+++ b/crates/ui/src/markdown_preview/images.rs
@@ -5,14 +5,15 @@ use std::collections::{HashMap, HashSet};
 use std::path::{Path, PathBuf};
 
 use gpui::{
-    AnyElement, Context, ObjectFit, SharedString, Task, div, img, prelude::*, px, rgba, svg,
+    AnyElement, Context, MouseButton, MouseDownEvent, ObjectFit, SharedString, Task, div, img,
+    prelude::*, px, rgba, svg,
 };
 use markdown::{Block, BlockKind, Image, Inline, Length};
 use theme::ThemeKind;
 
 use super::blocks::Painter;
 use super::text::Face;
-use super::{MarkdownPreview, Piece};
+use super::{MarkdownPreview, MenuImage, Piece, PreviewEvent};
 use crate::active_theme;
 use crate::icons;
 use crate::pictures::{self, Picture, Source};
@@ -250,6 +251,20 @@ impl Painter<'_, '_> {
     /// An image, in a line of text that has this much space.
     pub(super) fn image(&mut self, image: &Image, face: Face, max: f32) -> AnyElement {
         let name: SharedString = image.src.clone().into();
+        let menu = match self.view.images.load(image) {
+            Load::Ready(picture) => Some(MenuImage {
+                src: image.src.clone(),
+                picture: picture.clone(),
+            }),
+            _ => None,
+        };
+        let menu = menu.map(|image| {
+            self.cx
+                .listener(move |preview, event: &MouseDownEvent, window, cx| {
+                    window.focus(&preview.focus, cx);
+                    cx.emit(PreviewEvent::ImageMenu(image.clone(), event.position));
+                })
+        });
         let element = match self.view.images.load(image) {
             Load::Ready(picture) => {
                 let (width, height) = shown_size(image, (picture.width, picture.height), max);
@@ -294,6 +309,9 @@ impl Painter<'_, '_> {
             .debug_selector(move || format!("markdown-image-{name}"))
             .flex_none()
             .max_w_full()
+            .when_some(menu, |element, menu| {
+                element.on_mouse_down(MouseButton::Right, menu)
+            })
             // It stands on the line that the letters stand on.
             .mb(px(
                 (face.line_height - face.size * 1.33) / 2.0 + face.size * 0.25
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index a4c8b44..8c1d929 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -11,6 +11,8 @@ use base64::Engine;
 use futures::AsyncReadExt;
 use gpui::http_client::AsyncBody;
 use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, SvgRenderer, Task};
+use image::codecs::png::PngEncoder;
+use image::{ExtendedColorType, ImageEncoder};
 use percent_encoding::percent_decode_str;
 
 use crate::links::scheme;
@@ -35,6 +37,48 @@ pub struct Picture {
     /// In pixels of the page.
     pub width: f32,
     pub height: f32,
+    /// The file it was read from.
+    pub source: Arc<Vec<u8>>,
+    format: ImageFormat,
+}
+
+impl Picture {
+    /// Made of shapes, which can be drawn at any size.
+    pub fn is_drawing(&self) -> bool {
+        self.format == ImageFormat::Svg
+    }
+
+    /// `copyImage`: the image as a PNG file, for the clipboard. A PNG is copied as it is, and of
+    /// a moving image the first frame.
+    pub fn png(&self, svg: &SvgRenderer) -> Option<Vec<u8>> {
+        if self.format == ImageFormat::Png {
+            return Some(self.source.to_vec());
+        }
+        let own_size = self.is_drawing().then(|| {
+            let factor = 1.0 / SMOOTH_SVG_SCALE_FACTOR;
+            svg.render_single_frame(&self.source, factor)
+        });
+        let image = match own_size {
+            Some(drawn) => drawn.ok()?,
+            None => self.image.clone(),
+        };
+        let size = image.size(0);
+        let mut pixels = image.as_bytes(0)?.to_vec();
+        for pixel in pixels.as_chunks_mut::<4>().0 {
+            // GPUI's pixels have the blue first.
+            pixel.swap(0, 2);
+        }
+        let mut png = Vec::new();
+        PngEncoder::new(&mut png)
+            .write_image(
+                &pixels,
+                size.width.0 as u32,
+                size.height.0 as u32,
+                ExtendedColorType::Rgba8,
+            )
+            .ok()?;
+        Some(png)
+    }
 }
 
 /// Where the image of a document is. `document` is the document's file and `root` the open
@@ -193,6 +237,7 @@ pub fn load(source: Source, cx: &App) -> Task<Result<Picture, String>> {
 /// Decodes the bytes of an image file.
 pub fn decode(bytes: Vec<u8>, svg: SvgRenderer) -> Result<Picture, String> {
     let format = format_of(&bytes).ok_or("Not an image")?;
+    let source = Arc::new(bytes.clone());
     let image = Image::from_bytes(format, bytes)
         .to_image_data(svg)
         .map_err(|error| error.to_string())?;
@@ -207,6 +252,8 @@ pub fn decode(bytes: Vec<u8>, svg: SvgRenderer) -> Result<Picture, String> {
         image,
         width: size.width.0 as f32 / scale,
         height: size.height.0 as f32 / scale,
+        source,
+        format,
     })
 }
 
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 2c9bd67..07411f1 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -8,9 +8,12 @@ use std::path::{Path, PathBuf};
 use backend::FileChange;
 use buffer::{Eol, Position, Selection};
 use editor::Affinity;
-use gpui::{AppContext, AsyncWindowContext, Context, Entity, EntityId, WeakEntity, Window};
+use gpui::{
+    AppContext, AsyncWindowContext, Context, Entity, EntityId, Pixels, Point, WeakEntity, Window,
+};
 use state::Resource;
 
+use crate::context_menu::entries;
 use crate::editor_view::EditorView;
 use crate::editors::group_model::OpenOptions;
 use crate::editors::panes::{Pane, PaneContent};
@@ -18,9 +21,11 @@ use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
 use crate::files::{Document, Loaded, load};
 use crate::go_to_file::select_in;
+use crate::image_viewer::copy_picture;
 use crate::links::{self, Target};
-use crate::markdown_preview::{MarkdownPreview, PreviewEvent};
+use crate::markdown_preview::{MarkdownPreview, MenuImage, PreviewEvent};
 use crate::shell::Shell;
+use crate::workspace::MenuOwner;
 
 /// A Markdown preview with a tab of its own: VS Code's `DynamicMarkdownPreview`.
 #[derive(Debug, Clone, PartialEq)]
@@ -280,12 +285,27 @@ impl Shell {
         let Some(doc) = self.doc(id) else {
             return;
         };
-        if doc.is_singleton() || doc.pane_in(to).is_some() {
-            return;
-        }
-        if let Some(PaneContent::Markdown(preview)) = doc.pane_in(from) {
-            let line = preview.read(cx).line();
-            self.show_as_preview(to, id, line, window, cx);
+        let there = doc.pane_in(to).cloned();
+        match (doc.pane_in(from), there) {
+            _ if doc.is_singleton() => {}
+            (Some(PaneContent::Markdown(preview)), None) => {
+                let line = preview.read(cx).line();
+                self.show_as_preview(to, id, line, window, cx);
+            }
+            (Some(PaneContent::Image(viewer)), there) => {
+                let state = viewer.read(cx).view_state();
+                // An image that has no text is there already.
+                if there.is_none() {
+                    self.add_image_pane(id, to, window, cx);
+                }
+                let copy = self
+                    .doc(id)
+                    .and_then(|doc| doc.pane_in(to)?.image().cloned());
+                if let Some(copy) = copy {
+                    copy.update(cx, |copy, cx| copy.restore(state, cx));
+                }
+            }
+            _ => {}
         }
     }
 
@@ -443,6 +463,9 @@ impl Shell {
     ) {
         match event {
             PreviewEvent::OpenLink(href) => self.open_preview_link(preview, href, window, cx),
+            PreviewEvent::ImageMenu(image, position) => {
+                self.open_preview_image_menu(preview, image, *position, window, cx);
+            }
             PreviewEvent::Refresh => {
                 if let Some((_, source)) = self.previewed(preview) {
                     self.feed_preview(preview, &source, window, cx);
@@ -463,6 +486,38 @@ impl Shell {
         }
     }
 
+    /// The menu of an image in a preview.
+    fn open_preview_image_menu(
+        &mut self,
+        preview: &Entity<MarkdownPreview>,
+        image: &MenuImage,
+        position: Point<Pixels>,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let mut items = vec![self.menu_item("Copy Image", "_markdown.copyImage", cx)];
+        if image.is_local() {
+            items.push(self.menu_item("Open Image", "_markdown.openImage", cx));
+        }
+        self.menu_image = Some((preview.clone(), image.clone()));
+        let entries = entries(vec![items]);
+        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
+    }
+
+    /// `_markdown.copyImage`: the image the menu was opened on.
+    pub fn copy_preview_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        if let Some((_, image)) = &self.menu_image {
+            copy_picture(&image.picture, cx);
+        }
+    }
+
+    /// `_markdown.openImage`
+    pub fn open_preview_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if let Some((preview, image)) = self.menu_image.clone() {
+            self.open_preview_link(&preview, &image.src, window, cx);
+        }
+    }
+
     /// `#onDidClickPreviewLink`
     fn open_preview_link(
         &mut self,
diff --git a/crates/ui/src/quick_access.rs b/crates/ui/src/quick_access.rs
index 2b35c9f..e7ba5d1 100644
--- a/crates/ui/src/quick_access.rs
+++ b/crates/ui/src/quick_access.rs
@@ -15,6 +15,7 @@ use gpui::{
 use crate::go_to_file::FileRow;
 use crate::go_to_symbol::FlatSymbol;
 use crate::goto_line::ViewState;
+use crate::image_viewer::ImageViewer;
 use crate::keymap;
 use crate::open_recent::Recent;
 use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
@@ -62,6 +63,8 @@ pub enum Purpose {
         reopen: bool,
         keys: Vec<&'static str>,
     },
+    /// The zoom item, and the image it is of.
+    ImageZoom(Entity<ImageViewer>),
     /// File > Open Recent, and the folder or file of each row.
     Recent(Vec<Recent>),
 }
@@ -224,6 +227,10 @@ impl Shell {
                 let item = *item;
                 self.recent_button(item, cx);
             }
+            (QuickEvent::Accepted(Some(index), _), Purpose::ImageZoom(_)) => {
+                let index = *index;
+                self.image_zoom_accepted(index, window, cx);
+            }
             (QuickEvent::Accepted(Some(index), _), Purpose::Language(_)) => {
                 let index = *index;
                 self.language_pick_accepted(index, window, cx);
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index e83478c..6b59e53 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -31,6 +31,7 @@ use crate::keymap::{self, RunCommand};
 use crate::layout::{
     LayoutInput, PanelInput, SashTarget, Side, default_panel_size, default_side_bar_width,
 };
+use crate::markdown_preview::{MarkdownPreview, MenuImage};
 use crate::notifications::model::{ItemId, Notification};
 use crate::notifications::{Notifications, NotificationsEvent};
 use crate::panel::{self, PanelAction};
@@ -127,6 +128,8 @@ pub struct Shell {
     pub sash_hover_task: Option<Task<()>>,
     /// The explorer's context menu, while it is open.
     pub context_menu: Option<(Entity<ContextMenu>, gpui::Subscription)>,
+    /// The image of a Markdown preview that the open menu is of.
+    pub(crate) menu_image: Option<(Entity<MarkdownPreview>, MenuImage)>,
     /// The quick pick that is open, and the one that fades out.
     pub quick_input: Option<QuickInput>,
     pub quick_closing: Option<Closing>,
@@ -310,6 +313,7 @@ impl Shell {
             sash_hover: None,
             sash_hover_task: None,
             context_menu: None,
+            menu_image: None,
             quick_input: None,
             quick_closing: None,
             quick_opened: 0,
@@ -610,6 +614,11 @@ impl Render for Shell {
                 if shell.run(&command.id, window, cx) {
                     return;
                 }
+                if command.id == "editor.action.clipboardCopyAction"
+                    && shell.copy_focused_image(window, cx)
+                {
+                    return;
+                }
                 // Ctrl+F and Ctrl+H work in the open editor from anywhere in the window, through
                 // `editorIsOpen`. Other commands, such as undo and paste, stay where the keyboard is.
                 if !OPEN_EDITOR_COMMANDS.contains(&command.id.as_str()) {
diff --git a/crates/ui/src/status_bar.rs b/crates/ui/src/status_bar.rs
index bc78de5..7f2a640 100644
--- a/crates/ui/src/status_bar.rs
+++ b/crates/ui/src/status_bar.rs
@@ -149,6 +149,7 @@ impl Shell {
             items.push(item("status-message", Side::Left, message.to_owned()));
         }
         let (Some(doc), Some(view)) = (self.active_doc(), self.active_view()) else {
+            items.extend(self.image_status_items(cx));
             return items;
         };
         let editor = &view.read(cx).editor;
diff --git a/crates/ui/src/workbench_layout.rs b/crates/ui/src/workbench_layout.rs
index fbd3861..0e014de 100644
--- a/crates/ui/src/workbench_layout.rs
+++ b/crates/ui/src/workbench_layout.rs
@@ -29,11 +29,7 @@ impl Shell {
 
     /// Puts the keyboard in the open editor, or in the window when there is none.
     pub(crate) fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
-        let focus = match self.active_view() {
-            Some(view) => view.read(cx).focus.clone(),
-            None => self.focus.clone(),
-        };
-        window.focus(&focus, cx);
+        self.focus_active_editor(window, cx);
     }
 
     /// `workbench.view.explorer`: shows the explorer in the side bar and puts the keyboard in it.
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index d776eab..f101b91 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -374,6 +374,7 @@ impl Shell {
                 }
             }
             shell.editors.menu_editor = None;
+            shell.menu_image = None;
             explorer.update(cx, |explorer, _| explorer.menu_closed());
             cx.notify();
         });
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib -- image previews`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): zoom, copy and the menu of images, and drawings as images
```

### Task 13: Previews and images come back when the folder opens again

Commits on `wip/p26-plan`: `6edf587` (tests) and `6719cec` (feat(ui): previews and images come back when the folder opens again).

The state of an editor gets an optional `pane`: what shows in place of its text. State kept before P26 reads as before. Preview tabs come back with their lock, their line and the group of their file; files shown as their preview, images with their scale and scroll, and SVGs shown as images too. Reopen Closed Editor uses the same.

**Files:**
- Modify: `crates/state/src/editors.rs`, `crates/state/src/lib.rs`, `crates/ui/src/editors/group_model.rs`, `crates/ui/src/editors/navigation.rs`, `crates/ui/src/editors/panes.rs`, `crates/ui/src/editors/restore.rs`, `crates/ui/src/image_viewer/tests.rs`, `crates/ui/src/image_viewer/zoom.rs`, `crates/ui/src/previews.rs`, `crates/ui/src/previews/tests.rs`
- Test: `crates/state/src/editors.rs`, `crates/ui/src/editors/group_model.rs`, `crates/ui/src/image_viewer/tests.rs`, `crates/ui/src/previews/tests.rs`

**Interfaces:**
- Consumes: Task 9's `show_as_preview`; Task 12's `Zoom`, `ImageViewer::restore`; Task 11's `load_for_tab`.
- Produces: in `crates/state/src/editors.rs`: `EditorState.pane: Option<PaneState>`, `enum PaneState { Markdown { line, tab }, Image { scale, left, top } }`, `PreviewTabState { locked, source_group }`, `EditorState::preview_tab()`; `Shell::pane_state(id, group, cx) -> Option<PaneState>`, `restore_pane()`, `preview_document()`, `read_previewed()`; `Zoom::kept()`; `ClosedEditor.pane`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/state/src/editors.rs b/crates/state/src/editors.rs
index 1dfd4ac..fa0583e 100644
--- a/crates/state/src/editors.rs
+++ b/crates/state/src/editors.rs
@@ -214,6 +214,7 @@ mod tests {
         EditorState {
             resource: Resource::File(PathBuf::from(path)),
             view: None,
+            pane: None,
         }
     }
 
@@ -228,6 +229,7 @@ mod tests {
                 EditorState {
                     resource: Resource::Untitled("Untitled-1".into()),
                     view: None,
+                    pane: None,
                 },
             ],
             mru: vec![1, 0, 2],
@@ -244,6 +246,7 @@ mod tests {
                     scroll_left: 0.0,
                     folded: vec![10],
                 }),
+                pane: None,
             }],
             mru: vec![0],
             preview: None,
@@ -364,4 +367,35 @@ mod tests {
         assert_eq!(group.mru, [0]);
         assert_eq!(group.preview, Some(0));
     }
+
+    #[test]
+    fn what_shows_in_place_of_the_text_is_kept() {
+        let with = |pane| EditorState {
+            pane: Some(pane),
+            ..file("/p/a.md")
+        };
+        let locked = with(PaneState::Markdown {
+            line: Some(3.5),
+            tab: Some(PreviewTabState {
+                locked: true,
+                source_group: 2,
+            }),
+        });
+        let image = with(PaneState::Image {
+            scale: None,
+            left: 1.0,
+            top: 2.0,
+        });
+        for state in [&locked, &image] {
+            let json = serde_json::to_string(state).unwrap();
+            assert_eq!(serde_json::from_str::<EditorState>(&json).unwrap(), *state);
+        }
+        assert!(locked.preview_tab().is_some_and(|tab| tab.locked));
+        assert_eq!(image.preview_tab(), None);
+        // As it was kept before there were previews.
+        let before = r#"{ "resource": "file:///p/a.md", "view": null }"#;
+        let before: EditorState = serde_json::from_str(before).unwrap();
+        assert_eq!(before.pane, None);
+        assert!(!serde_json::to_string(&before).unwrap().contains("pane"));
+    }
 }
diff --git a/crates/ui/src/editors/group_model.rs b/crates/ui/src/editors/group_model.rs
index 6ef2ef7..c639025 100644
--- a/crates/ui/src/editors/group_model.rs
+++ b/crates/ui/src/editors/group_model.rs
@@ -548,6 +548,7 @@ mod tests {
         editor.serializable.then(|| EditorState {
             resource: Resource::Untitled(editor.id.clone()),
             view: None,
+            pane: None,
         })
     }
 
diff --git a/crates/ui/src/image_viewer/tests.rs b/crates/ui/src/image_viewer/tests.rs
index 4bd82f6..11a324c 100644
--- a/crates/ui/src/image_viewer/tests.rs
+++ b/crates/ui/src/image_viewer/tests.rs
@@ -5,7 +5,9 @@ use std::fs;
 use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point};
 
 use super::*;
-use crate::editors::tests::{Setup, active, open, setup, start, tabs, text};
+use crate::editors::tests::{
+    Setup, active, close_window, open, setup, start, start_again, tabs, text,
+};
 use crate::shell::Shell;
 
 /// A bitmap of this size, all in one color.
@@ -546,3 +548,60 @@ fn a_drawing_shows_as_an_image_and_as_its_text(cx: &mut TestAppContext) {
     assert_eq!(text(&shell, cx), svg);
     assert!(cx.debug_bounds("image-viewer").is_none());
 }
+
+#[gpui::test]
+fn images_come_back_when_the_folder_opens_again(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    fs::write(
+        setup.path("a.svg"),
+        "<svg xmlns='http://www.w3.org/2000/svg' width='30' height='20'/>",
+    )
+    .unwrap();
+    {
+        let (shell, cx) = start(
+            cx,
+            &setup,
+            &["a.svg", "broken.png", "wide.bmp", "small.bmp"],
+        );
+        run(&shell, cx, "workbench.action.openEditorAtIndex1");
+        run(&shell, cx, "imagePreview.reopenAsPreview");
+        // This one opens as its text.
+        run(&shell, cx, "workbench.action.openEditorAtIndex2");
+        click(cx, "image-viewer-open-text");
+        run(&shell, cx, "workbench.action.openEditorAtIndex3");
+        run(&shell, cx, "workbench.action.splitEditor");
+        viewer(&shell, cx).update(cx, |viewer, cx| {
+            viewer.set_scale(Scale::By(3.0), cx);
+            viewer.scroll_to(30.0, 40.0, cx);
+        });
+        close_window(&shell, cx);
+    }
+    fs::remove_file(setup.path("small.bmp")).unwrap();
+    let (shell, cx) = start_again(cx, &setup);
+    assert_eq!(tabs(&shell, cx), ["wide.bmp"]);
+    assert_eq!(scale(&shell, cx), Scale::By(3.0));
+    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    assert_eq!(tabs(&shell, cx), ["a.svg", "broken.png", "wide.bmp"]);
+    assert_eq!(scale(&shell, cx), Scale::Fit);
+    run(&shell, cx, "workbench.action.openEditorAtIndex1");
+    let drawing = viewer(&shell, cx);
+    let size = drawing.read_with(cx, |viewer, _| {
+        let picture = viewer.picture().unwrap();
+        (picture.width, picture.height)
+    });
+    assert_eq!(size, (30.0, 20.0));
+    run(&shell, cx, "workbench.action.openEditorAtIndex2");
+    assert_eq!(text(&shell, cx), "not an image");
+}
+
+#[gpui::test]
+fn a_closed_image_opens_again_at_its_scale(cx: &mut TestAppContext) {
+    let setup = image_setup();
+    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
+    run(&shell, cx, "imagePreview.zoomIn");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    run(&shell, cx, "workbench.action.reopenClosedEditor");
+    assert_eq!(scale(&shell, cx), Scale::By(1.5));
+    assert_eq!(image_size(cx), (60.0, 30.0));
+}
diff --git a/crates/ui/src/previews/tests.rs b/crates/ui/src/previews/tests.rs
index 3394d45..8c56053 100644
--- a/crates/ui/src/previews/tests.rs
+++ b/crates/ui/src/previews/tests.rs
@@ -6,7 +6,9 @@ use std::time::Duration;
 use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
 
 use super::*;
-use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs, user_settings};
+use crate::editors::tests::{
+    Setup, active, close_window, open as open_file, setup, start, start_again, tabs, user_settings,
+};
 use crate::image_viewer::tests::bitmap;
 
 /// The project of the editors' tests with two Markdown files.
@@ -644,3 +646,70 @@ fn the_menu_of_an_image_copies_and_opens_it(cx: &mut TestAppContext) {
     assert_eq!(active(&shell, cx).as_deref(), Some("a.bmp"));
     assert!(shows(cx, "image-viewer-image"));
 }
+
+/// VS Code's `deserializeWebviewPanel`, and the custom editor of the workbench.
+#[gpui::test]
+fn previews_come_back_when_the_folder_opens_again(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    long(&setup);
+    {
+        let (shell, cx) = start(cx, &setup, &["README.md", "long.md"]);
+        run(&shell, cx, "markdown.showLockedPreviewToSide");
+        cx.simulate_keystrokes("pagedown");
+        cx.run_until_parked();
+        run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+        run(&shell, cx, "markdown.showPreviewToSide");
+        run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+        open_file(&shell, cx, &setup.path("README.md"));
+        run(&shell, cx, "markdown.reopenAsPreview");
+        let expected = [
+            vec!["README.md", "long.md"],
+            vec!["[Preview] long.md", "Preview README.md"],
+        ];
+        assert_eq!(groups(&shell, cx), expected);
+        close_window(&shell, cx);
+    }
+    let (shell, cx) = start_again(cx, &setup);
+    let expected = [
+        vec!["README.md", "long.md"],
+        vec!["[Preview] long.md", "Preview README.md"],
+    ];
+    assert_eq!(groups(&shell, cx), expected);
+    // The file in its own tab, and the one that follows.
+    let shown = shell.read_with(cx, |shell, _| {
+        let ids = shell.group_ids();
+        let shown = ids.iter().map(|group| shell.group_pane(*group).is_some());
+        shown.collect::<Vec<_>>()
+    });
+    assert_eq!(shown, [true, true]);
+    assert!(shows(cx, "markdown-h1"));
+    // The locked one is where it was scrolled to.
+    run(&shell, cx, "workbench.action.focusSecondEditorGroup");
+    run(&shell, cx, "workbench.action.openEditorAtIndex1");
+    assert_eq!(active(&shell, cx).as_deref(), Some("[Preview] long.md"));
+    let line = cx.update(|_, cx| {
+        let pane = shell.read(cx).active_pane().unwrap().clone();
+        pane.markdown().unwrap().read(cx).line()
+    });
+    assert!(line.is_some_and(|line| line > 5.0), "{line:?}");
+    // It still follows its file, which is open.
+    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
+    run(&shell, cx, "markdown.reopenAsSource");
+    cx.simulate_input("# New\n\n");
+    cx.executor().advance_clock(Duration::from_millis(300));
+    cx.run_until_parked();
+    run(&shell, cx, "workbench.action.focusSecondEditorGroup");
+    run(&shell, cx, "workbench.action.openEditorAtIndex2");
+    assert!(shows(cx, "markdown-text-New"));
+}
+
+#[gpui::test]
+fn a_closed_file_opens_again_as_its_preview(cx: &mut TestAppContext) {
+    let setup = markdown_setup();
+    let (shell, cx) = start(cx, &setup, &["README.md"]);
+    run(&shell, cx, "markdown.reopenAsPreview");
+    run(&shell, cx, "workbench.action.closeActiveEditor");
+    run(&shell, cx, "workbench.action.reopenClosedEditor");
+    assert_eq!(tabs(&shell, cx), ["README.md"]);
+    assert!(shows(cx, "markdown-h1"));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p state -p ui --lib -- previews image_viewer text_is_kept`.
Expect: does not compile: "struct `editors::EditorState` has no field named `pane`", "no method named `preview_tab` found", and "cannot find" `PaneState` and `PreviewTabState`.

Commit the tests alone:

```text
test(ui): previews and images come back when the folder opens again
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/state/src/editors.rs b/crates/state/src/editors.rs
index fa0583e..ccc33d4 100644
--- a/crates/state/src/editors.rs
+++ b/crates/state/src/editors.rs
@@ -123,6 +123,52 @@ pub struct EditorState {
     pub resource: Resource,
     #[serde(default)]
     pub view: Option<ViewState>,
+    /// What shows in place of the text.
+    #[serde(default, skip_serializing_if = "Option::is_none")]
+    pub pane: Option<PaneState>,
+}
+
+/// A preview in a tab.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+#[serde(
+    tag = "kind",
+    rename_all = "camelCase",
+    rename_all_fields = "camelCase"
+)]
+pub enum PaneState {
+    /// A Markdown preview, and the line at its top.
+    Markdown {
+        line: Option<f64>,
+        /// The preview has a tab of its own, beside that of the file.
+        tab: Option<PreviewTabState>,
+    },
+    /// An image, `imagePreviewViewState`: its scale, or `None` when all of it shows, and how far
+    /// it is scrolled.
+    Image {
+        scale: Option<f32>,
+        left: f32,
+        top: f32,
+    },
+}
+
+/// VS Code's state of a `markdown.preview` web view.
+#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
+#[serde(rename_all = "camelCase")]
+pub struct PreviewTabState {
+    /// It stays at its file when another one is edited.
+    pub locked: bool,
+    /// The group its file opens in: `resourceColumn`.
+    pub source_group: u32,
+}
+
+impl EditorState {
+    /// The tab of a preview, which is not the tab of its file.
+    pub fn preview_tab(&self) -> Option<&PreviewTabState> {
+        match &self.pane {
+            Some(PaneState::Markdown { tab, .. }) => tab.as_ref(),
+            _ => None,
+        }
+    }
 }
 
 /// What VS Code's `textEditorViewState` keeps of a text editor.
@@ -164,6 +210,7 @@ impl EditorsState {
             editors: vec![EditorState {
                 resource,
                 view: None,
+                pane: None,
             }],
             mru: vec![0],
             preview: None,
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 5f3427c..e74cb45 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -13,7 +13,8 @@ pub mod workspace;
 
 pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
 pub use editors::{
-    EditorState, EditorsState, GroupState, Orientation, SerializedGrid, SerializedNode, ViewState,
+    EditorState, EditorsState, GroupState, Orientation, PaneState, PreviewTabState, SerializedGrid,
+    SerializedNode, ViewState,
 };
 pub use layout::{
     CenteredViewState, LayoutState, PanelPosition, SideBarView, ZenModeExitInfo, ZenModeWasVisible,
diff --git a/crates/ui/src/editors/navigation.rs b/crates/ui/src/editors/navigation.rs
index 8b76b2d..125bd11 100644
--- a/crates/ui/src/editors/navigation.rs
+++ b/crates/ui/src/editors/navigation.rs
@@ -11,6 +11,7 @@ use std::collections::HashMap;
 use std::path::PathBuf;
 
 use gpui::{App, Context, Window};
+use state::PaneState;
 
 use super::part::{DocId, GroupId};
 use crate::files::open;
@@ -43,6 +44,8 @@ pub struct ClosedEditor {
     pub sticky: bool,
     pub path: PathBuf,
     pub state: Option<ViewState>,
+    /// What showed in place of its text.
+    pub pane: Option<PaneState>,
 }
 
 #[derive(Debug, Default)]
@@ -245,6 +248,7 @@ impl Shell {
             sticky: model.is_sticky(&doc),
             path: path.clone(),
             state,
+            pane: self.pane_state(doc, group, cx),
         };
         let history = &mut self.editors.history;
         push_limited(&mut history.closed, closed, MAX_CLOSED);
@@ -264,7 +268,7 @@ impl Shell {
         self.editors.activate_group(group);
         self.start(window, cx, async move |shell, cx| {
             open(&shell, closed.path.clone(), false, cx).await;
-            let _ = shell.update(cx, |shell, cx| {
+            let _ = shell.update_in(cx, |shell, window, cx| {
                 let Some(doc) = shell.doc_by_path(&closed.path) else {
                     return;
                 };
@@ -275,6 +279,10 @@ impl Shell {
                     }
                 }
                 shell.restore(group, doc, closed.state.as_ref(), cx);
+                if let Some(pane) = &closed.pane {
+                    shell.restore_pane(group, doc, pane, window, cx);
+                    shell.focus_active_editor(window, cx);
+                }
                 cx.notify();
             });
         });
diff --git a/crates/ui/src/editors/panes.rs b/crates/ui/src/editors/panes.rs
index 37e3a18..36e43f1 100644
--- a/crates/ui/src/editors/panes.rs
+++ b/crates/ui/src/editors/panes.rs
@@ -7,10 +7,14 @@ use gpui::{
     Window,
 };
 
+use state::{PaneState, PreviewTabState};
+
 use super::part::{DocId, GroupId};
 use crate::files::Document;
 use crate::image_viewer::ImageViewer;
+use crate::image_viewer::zoom::Zoom;
 use crate::markdown_preview::MarkdownPreview;
+use crate::previews::is_markdown;
 use crate::shell::Shell;
 
 /// A preview in the tab of a file, in one group.
@@ -96,6 +100,55 @@ impl Shell {
         self.active_doc().filter(|_| self.active_pane().is_none())
     }
 
+    /// What shows in a group in place of a file's text, as it is kept.
+    pub(crate) fn pane_state(&self, id: DocId, group: GroupId, cx: &App) -> Option<PaneState> {
+        let doc = self.doc(id)?;
+        Some(match doc.pane_in(group)? {
+            PaneContent::Markdown(preview) => PaneState::Markdown {
+                line: preview.read(cx).line(),
+                tab: doc.preview.as_ref().map(|tab| PreviewTabState {
+                    locked: tab.locked,
+                    source_group: tab.source_group,
+                }),
+            },
+            PaneContent::Image(viewer) => viewer.read(cx).view_state().into(),
+        })
+    }
+
+    /// Shows a file in a group as it was kept.
+    pub(crate) fn restore_pane(
+        &mut self,
+        group: GroupId,
+        id: DocId,
+        state: &PaneState,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        match *state {
+            PaneState::Markdown { line, tab: None } => {
+                if doc.pane_in(group).is_none() && is_markdown(doc.language_id) {
+                    self.show_as_preview(group, id, line, window, cx);
+                }
+            }
+            // `EditorPart::restore_editors` makes a tab of its own.
+            PaneState::Markdown { .. } => {}
+            PaneState::Image { scale, left, top } => {
+                if doc.pane_in(group).is_none() {
+                    self.add_image_pane(id, group, window, cx);
+                }
+                let doc = self.doc(id);
+                let viewer = doc.and_then(|doc| doc.pane_in(group)?.image().cloned());
+                if let Some(viewer) = viewer {
+                    let zoom = Zoom::kept(scale, left, top);
+                    viewer.update(cx, |viewer, cx| viewer.restore(zoom, cx));
+                }
+            }
+        }
+    }
+
     /// Follows the focus of a preview: its group becomes the active one.
     pub(crate) fn follow_pane(
         &self,
diff --git a/crates/ui/src/editors/restore.rs b/crates/ui/src/editors/restore.rs
index e98ee60..39c5e6b 100644
--- a/crates/ui/src/editors/restore.rs
+++ b/crates/ui/src/editors/restore.rs
@@ -11,12 +11,14 @@ use std::path::PathBuf;
 
 use buffer::{Position, Selection};
 use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
-use state::{Backup, EditorState, EditorsState, Resource, ViewState as KeptView};
+use state::{Backup, EditorState, EditorsState, PaneState, Resource, ViewState as KeptView};
 
 use super::grid::Grid;
 use super::part::{DocId, EditorGroup, GroupId};
 use crate::files::{Loaded, load};
 use crate::goto_line::ViewState;
+use crate::image_previews::{is_image_file, load_for_tab};
+use crate::previews::PreviewTab;
 use crate::shell::Shell;
 
 /// A view's cursor and scroll as they are kept.
@@ -79,6 +81,17 @@ impl Shell {
             };
             state.model.to_state(group, |doc| {
                 let document = self.doc(*doc)?;
+                let pane = self.pane_state(*doc, group, cx);
+                if let Some(tab) = &document.preview {
+                    let source = self.doc_of(&tab.source);
+                    let kept = matches!(tab.source, Resource::File(_))
+                        || hot_exit && source.is_some_and(|source| source.is_dirty(cx));
+                    return kept.then(|| EditorState {
+                        resource: tab.source.clone(),
+                        view: None,
+                        pane,
+                    });
+                }
                 if document.path.is_none() && !(hot_exit && document.is_dirty(cx)) {
                     return None;
                 }
@@ -88,6 +101,7 @@ impl Shell {
                 Some(EditorState {
                     resource: document.resource(),
                     view,
+                    pane,
                 })
             })
         });
@@ -108,14 +122,17 @@ impl Shell {
         cx: &mut Context<Self>,
     ) {
         let mut ids: HashMap<Resource, DocId> = HashMap::new();
-        let mut views: Vec<(GroupId, Resource, KeptView)> = Vec::new();
+        // The previews with a tab of their own, by group; a group has one that follows, and one
+        // that is locked for each file.
+        let mut previews: Vec<(GroupId, &EditorState, DocId)> = Vec::new();
+        let mut views: Vec<(GroupId, &EditorState)> = Vec::new();
         if let Some(state) = &state
             && let Some(grid) = Grid::from_state(&state.grid)
         {
             let groups = state.grid.root.groups();
             // Each file once, made from its backup or from the file.
             for kept in groups.iter().flat_map(|group| &group.editors) {
-                if ids.contains_key(&kept.resource) {
+                if kept.preview_tab().is_some() || ids.contains_key(&kept.resource) {
                     continue;
                 }
                 let backup = backups
@@ -133,6 +150,19 @@ impl Shell {
                     ids.insert(kept.resource.clone(), id);
                 }
             }
+            for group in &groups {
+                for kept in &group.editors {
+                    if let Some(tab) = kept.preview_tab() {
+                        let tab = PreviewTab {
+                            source: kept.resource.clone(),
+                            locked: tab.locked,
+                            source_group: tab.source_group,
+                        };
+                        let id = self.preview_document(group.id, tab, window, cx);
+                        previews.push((group.id, kept, id));
+                    }
+                }
+            }
             let options = self.editors.model_options();
             let models: Vec<EditorGroup> = groups
                 .iter()
@@ -140,13 +170,16 @@ impl Shell {
                     let mut restored = EditorGroup::new(group.id, options);
                     restored.model =
                         super::group_model::GroupModel::from_state(group, options, |kept| {
-                            ids.get(&kept.resource).copied()
+                            if kept.preview_tab().is_some() {
+                                let mut previews = previews.iter();
+                                previews
+                                    .find(|(of, other, _)| *of == group.id && *other == kept)
+                                    .map(|(_, _, id)| *id)
+                            } else {
+                                ids.get(&kept.resource).copied()
+                            }
                         });
-                    for kept in &group.editors {
-                        if let Some(view) = &kept.view {
-                            views.push((group.id, kept.resource.clone(), view.clone()));
-                        }
-                    }
+                    views.extend(group.editors.iter().map(|kept| (group.id, kept)));
                     restored
                 })
                 .collect();
@@ -164,6 +197,10 @@ impl Shell {
                         self.add_twin(group, doc, window, cx);
                     } else if let Some(document) = self.doc_mut(doc) {
                         document.group = group;
+                        // An image is there already.
+                        for pane in &mut document.panes {
+                            pane.group = group;
+                        }
                     }
                 }
             }
@@ -181,14 +218,29 @@ impl Shell {
                 },
             );
         }
-        for (group, resource, kept) in views {
-            let view = ids
-                .get(&resource)
-                .and_then(|id| self.doc(*id))
-                .and_then(|document| document.view_in(group))
-                .cloned();
-            if let Some(view) = view {
-                view.update(cx, |view, cx| view.restore_view_state(&view_of(&kept), cx));
+        for (group, kept) in views {
+            let Some(id) = ids.get(&kept.resource).copied() else {
+                continue;
+            };
+            if kept.preview_tab().is_some() {
+                continue;
+            }
+            let view = self.doc(id).and_then(|document| document.view_in(group));
+            if let (Some(view), Some(kept)) = (view.cloned(), &kept.view) {
+                view.update(cx, |view, cx| view.restore_view_state(&view_of(kept), cx));
+            }
+            if let Some(pane) = &kept.pane {
+                self.restore_pane(group, id, pane, window, cx);
+            }
+        }
+        // Their files are open now, with their unsaved text.
+        for (_, kept, id) in previews {
+            self.read_previewed(id, window, cx);
+            if let Some(PaneState::Markdown {
+                line: Some(line), ..
+            }) = kept.pane
+            {
+                self.update_preview(id, kept.resource.clone(), Some(line), window, cx);
             }
         }
         self.editor_changed(window, cx);
@@ -212,26 +264,35 @@ pub(crate) async fn restore(
         None => Vec::new(),
     };
     let mut files = HashMap::new();
-    let wanted: Vec<PathBuf> = state
+    let wanted: Vec<(PathBuf, bool)> = state
         .iter()
         .flat_map(|state| state.grid.root.groups())
         .flat_map(|group| &group.editors)
+        .filter(|kept| kept.preview_tab().is_none())
         .filter_map(|kept| match &kept.resource {
-            Resource::File(path) => Some(path.clone()),
+            Resource::File(path) => Some((path.clone(), kept.pane.is_some())),
             Resource::Untitled(_) => None,
         })
-        .filter(|path| {
+        .filter(|(path, _)| {
             !backups
                 .iter()
                 .any(|b| b.resource == Resource::File(path.clone()))
         })
         .collect();
-    for path in wanted {
+    for (path, has_pane) in wanted {
         if files.contains_key(&path) {
             continue;
         }
+        // An image whose text showed shows it again.
+        let mut loaded = Err(String::new());
+        if !(has_pane && is_image_file(&path)) {
+            loaded = load(shell, &path, false, cx).await;
+        }
+        if loaded.is_err() && is_image_file(&path) {
+            loaded = load_for_tab(shell, &path, false, cx).await;
+        }
         // A file that is gone, or cannot be read, is left out.
-        if let Ok(loaded) = load(shell, &path, false, cx).await {
+        if let Ok(loaded) = loaded {
             files.insert(path, loaded);
         }
     }
diff --git a/crates/ui/src/image_viewer/zoom.rs b/crates/ui/src/image_viewer/zoom.rs
index 0806c9c..ca01a8b 100644
--- a/crates/ui/src/image_viewer/zoom.rs
+++ b/crates/ui/src/image_viewer/zoom.rs
@@ -2,6 +2,8 @@
 //! 1.150.0's `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts`, and what a browser
 //! does for `overflow: auto` (MIT, Copyright (c) Microsoft Corporation).
 
+use state::PaneState;
+
 /// The space that stays around an image that is made smaller to fit.
 const FIT_MARGIN: f32 = 10.0;
 /// `::-webkit-scrollbar`
@@ -76,7 +78,31 @@ pub struct Layout {
     pub content: Pair,
 }
 
+impl From<Zoom> for PaneState {
+    fn from(zoom: Zoom) -> Self {
+        PaneState::Image {
+            scale: match zoom.scale {
+                Scale::Fit => None,
+                Scale::By(scale) => Some(scale),
+            },
+            left: zoom.left,
+            top: zoom.top,
+        }
+    }
+}
+
 impl Zoom {
+    /// As it was kept. The scale can be anything there.
+    pub fn kept(scale: Option<f32>, left: f32, top: f32) -> Self {
+        Self {
+            scale: scale.map_or(Scale::Fit, |scale| {
+                Scale::By(scale.clamp(MIN_SCALE, MAX_SCALE))
+            }),
+            left,
+            top,
+        }
+    }
+
     /// The place of an image of this size in a viewer of this size.
     pub fn layout(&self, view: Pair, image: Pair) -> Layout {
         let scale = match self.scale {
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 07411f1..ac32a6e 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -405,17 +405,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> DocId {
-        let source = tab.source.clone();
-        // The text behind it stays empty.
-        let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
-        let (preview, pane) = self.markdown_pane(id, group, window, cx);
-        if let Some(doc) = self.doc_mut(id) {
-            // Not a file that was never saved: it takes none of their names.
-            doc.untitled = String::new();
-            doc.group = group;
-            doc.preview = Some(tab);
-            doc.panes.push(pane);
-        }
+        let id = self.preview_document(group, tab, window, cx);
         if let Some(group) = self.editors.group_mut(group) {
             group.model.open(
                 id,
@@ -426,10 +416,51 @@ impl Shell {
                 },
             );
         }
-        self.feed_preview(&preview, &source, window, cx);
+        self.read_previewed(id, window, cx);
         id
     }
 
+    /// A preview with a tab of its own, in no group yet, and without its text.
+    pub(crate) fn preview_document(
+        &mut self,
+        group: GroupId,
+        tab: PreviewTab,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> DocId {
+        // The text behind it stays empty.
+        let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
+        let (_, pane) = self.markdown_pane(id, group, window, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            // Not a file that was never saved: it takes none of their names.
+            doc.untitled = String::new();
+            doc.group = group;
+            doc.preview = Some(tab);
+            doc.panes.push(pane);
+        }
+        id
+    }
+
+    /// Gives a preview in a tab of its own the text of its file.
+    pub(crate) fn read_previewed(
+        &mut self,
+        id: DocId,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(doc) = self.doc(id) else {
+            return;
+        };
+        let source = doc.preview_source();
+        let preview = doc
+            .panes
+            .iter()
+            .find_map(|pane| pane.content.markdown().cloned());
+        if let Some(preview) = preview {
+            self.feed_preview(&preview, &source, window, cx);
+        }
+    }
+
     /// A Markdown preview for a file's tab.
     pub(crate) fn markdown_pane(
         &mut self,
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p state -p ui --lib -- previews image_viewer text_is_kept`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): previews and images come back when the folder opens again
```

### Task 14: Compare with VS Code in the app

No commit unless a difference is found. This is the first time the app runs with P26's code, and the first time it loads an image from the web.

**Files:** whatever a difference found needs.

**Interfaces:**
- Consumes: everything above.
- Produces: nothing new; fixes only.

- [ ] **Step 1: Build and open both**

Run `cargo build --release -p app`. Open the same folder (this repository) in VS Code 1.150.0 and in `target\release\app.exe`, side by side on the laptop screen, with the same window size and no extensions in VS Code (`code --disable-extensions`). Do it by hand: nothing drives the mouse or keyboard.

- [ ] **Step 2: Go through VS Code's previews in both**

1. `README.md`, then Ctrl+K V: the preview beside the text. Compare the centered title, the badges (images of the web in links), the screenshot, the tables, the code blocks, the alert's `> [!WARNING]` and the Mermaid block (its source here).
2. Scroll the text and then the preview, slowly and to the end, with the wheel, the scrollbar and the keys. Move the cursor (the bar at its block), double click in the preview, type in the text.
3. Ctrl+Shift+V twice; Reopen as Preview and as Source from the tab's menu and the palette; split it; the actions beside the tabs.
4. Open the design document with the preview beside: it follows. Toggle Preview Locking and open another file. Open Locked Preview to the Side. Refresh Preview.
5. Links: a heading in the page, another Markdown file, a `.rs` file with `#L10`, a page of the web, with `markdown.preview.openMarkdownLinks` and `markdown.links.openLocation` each way.
6. A file with front matter, with `markdown.preview.frontMatter` `hide`, `codeBlock` and `table`; `breaks`, `linkify`, `typographer`, `fontFamily`, `fontSize`, `lineHeight`, and the four settings of scrolling, marking and double clicking.
7. A file with `details`, `kbd`, `sub`, an `img` with `width="50%"`, a `picture` for dark and light, nested lists, task lists, a quote with a list, a wide table and a long line of code; in a dark, a light and a high contrast theme.
8. An `http:` image, an image that is not there, a page without a network connection.
9. `docs/images/editor.png`: a click and Ctrl+click, Ctrl+wheel, scrolling when large, the squares at 3x and up, the scale and size in the status bar, the zoom picker, the menu, copy and paste into another program; the image changed by another program; a text file named `.png`; an SVG with Reopen as Preview; a GIF that moves.
10. The menu of an image in the Markdown preview: Copy Image and Open Image.
11. Leave a preview beside its text, a locked preview, a file shown as its preview and a zoomed image open, and restart; Ctrl+Shift+T after closing each.
12. A Markdown file of 10,000 lines: typing in it and scrolling both sides stay smooth.

Take a screenshot of both for 1, 6, 7 and 9 into `D:\bench\p26`.

- [ ] **Step 3: Fix each difference**

For each difference: write a failing test in the module it concerns that shows VS Code's behaviour, fix it, and run `cargo test --workspace --no-fail-fast`. Note each one under "Changes made while building".

- [ ] **Step 4: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit each fix on its own with `fix(ui): <what now behaves as in VS Code>`.

### Task 15: Measure the app at the end of M3, and say what works

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`
- Outside the repo: `D:\bench\p26.json`, `D:\bench\p26-bench.ps1`

**Interfaces:**
- Consumes: the finished app and `crates/bench`.
- Produces: M3's numbers in both documents.

- [ ] **Step 1: Make the profile, by hand**

Until now one file was measured without its folder, as the app could not open one. The targets are for this repo open with one source file, so measure that. The app takes a folder or a file on the command line, so the file comes from the kept state:

```powershell
cargo build --release -p app -p bench
& target\release\app.exe --user-data-dir D:\bench\profiles\xscode\p26-user-data D:\dev\xscode
```

Ask the user to open `crates/editor/src/sticky.rs` (P18's file) in it from the explorer, with a double click so that it stays, to put the window on the laptop screen, and to close it. The harness ends the app with `taskkill`, so the profile stays as it is.

- [ ] **Step 2: Write the scenario and the script**

`D:\bench\p26.json`:

```json
{
  "scenarios": [
    {
      "name": "xscode-app",
      "exe": "D:\\dev\\xscode\\target\\release\\app.exe",
      "args": ["--user-data-dir", "D:\\bench\\profiles\\xscode\\p26-user-data", "D:\\dev\\xscode"],
      "title": "sticky.rs"
    }
  ]
}
```

`D:\bench\p26-bench.ps1`:

```powershell
$bench = 'D:\dev\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p26.json --scenario xscode-app --out D:\bench\results\p26.jsonl
& $bench idle --config D:\bench\p26.json --scenario xscode-app --out D:\bench\results\p26.jsonl
& $bench report D:\bench\results\p26.jsonl
```

- [ ] **Step 3: Run it**

Ask the user to close other programs, plug the laptop in and leave it alone for about 21 minutes. Then run it without a console window, in the background:

```powershell
Start-Process pwsh -WindowStyle Hidden -ArgumentList '-NoProfile','-File','D:\bench\p26-bench.ps1' -RedirectStandardOutput D:\bench\p26-run.log
```

Expect: 10 startups after a warm-up, 3 idle runs of 7 minutes, and a report. The targets for this repo: idle memory at most 279 MiB, idle CPU at most 0.59 % of a core, startup at most 3860 ms. If one is missed, stop and tell the user: do not write around it.

- [ ] **Step 4: The design document**

Under "Baselines and targets", after the P18 row, with the report's numbers in place of the letters:

```markdown
| Our app, P26 (the workbench of M3: this repo open and a Rust file) | S (Smin–Smax) | – | M | P | – | C | – |
```

Under "Workbench", after "Notifications and zen mode":

```markdown
- **Native previews, as built in P26:** Markdown and images are drawn with GPUI, without a web view. The `markdown` crate makes the HTML that VS Code's `markdown-it` makes, reads it as a browser does (`html5ever`) and gives the blocks to draw with their lines, so the raw HTML of a README works. A preview shows beside its text or in its tab, follows the file that is edited unless it is locked, scrolls with it both ways, and has VS Code's settings, links, front matter and copy button; code has the editor's colors. Images load from the folder and over `https:` only, which is the app's only network access. An image file opens as an image, with VS Code's zoom, status bar, menu and copy; an SVG opens as text or as an image. Previews and images come back at the next start. Not there: selecting and finding text in a preview, math, Mermaid, custom CSS and previews of diffs.
```

In the crates table, after `encoding`:

```markdown
| `markdown` | Markdown and its HTML to the blocks of a preview | `pulldown-cmark`, `html5ever` | App |
```

- [ ] **Step 5: The README**

- In the warning, replace "XSCode edits one file at a time, without tabs or folders. There are no releases." with "XSCode has no WSL support, language servers, terminal or Git yet. There are no releases."
- After the "Folders" line of "Works today", add:

```markdown
- Editor tabs, preview tabs, groups and splits; the command palette and Go to File (Ctrl+Shift+P, Ctrl+P); search and replace across files (Ctrl+Shift+F); notifications; zen mode
- Markdown previews beside the text or in its tab (Ctrl+K V, Ctrl+Shift+V), scrolling together, with README HTML, images, links and VS Code's settings; and image files, with zoom and copy
```

- Replace "**Next:** editor tabs and splits." with "**Next:** the WSL agent."
- In "Performance", put the report's medians in the "XSCode today" column.
- In "Architecture", replace "This is the design. Today the app only has the window, the editor view, the text buffer, local files, settings, find, syntax colors and color themes." with "This is the design. Today the app has the workbench and the editor on local files; the agent, the remote backend and language servers are to come."
- In the crates table, after `encoding`, add `` | [`markdown`](crates/markdown) | Markdown and its HTML to the blocks of a preview | Working | ``.
- In the roadmap, M3's state: "Done".

- [ ] **Step 6: Commit**

```text
docs: M3 is done, with its measurements
```

---

## Done when

- `README.md` previews side by side with its text (Ctrl+K V), and both scroll together, with its images, tables, badges and code.
- Ctrl+Shift+V, locked previews, refresh, Reopen as Preview and as Source, links, anchors, front matter and every `markdown.preview.*` setting behave as VS Code's.
- An image file opens as an image, with VS Code's zoom, scrolling, status bar, menu and copy, and is read again when it changes.
- Previews and images come back after a restart and with Reopen Closed Editor.
- Task 14 found no difference from VS Code that is left unfixed, apart from those listed below and in the decisions.
- M3 is measured, and its numbers are in the README and the design document.
- `cargo test --workspace --no-fail-fast` passes but for `backend --test watch excluded_paths_are_not_reported` (fails on `main` too); clippy, `cargo fmt --check`, `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` are clean.

## Not in this phase

- Selecting and copying text in a Markdown preview, and Find (Ctrl+F) in it: a web view gives VS Code both for free.
- Math (KaTeX) and Mermaid: a formula shows as its text and a diagram as its source.
- The Markdown Editor, `markdown.styles`, previews of diffs, and the preview's security picker: it is always "Strict".
- HTML beyond the tags in the decisions: `style` and `class`, floated images (`align="left"` on an `img`).
- Front matter's "Open Front Matter Settings" menu item: there is no Settings editor.
- AVIF, which GPUI does not decode; audio and video previews; "Save As" of an image; the zoom-in and zoom-out cursors. A moving image is copied as its first frame.
- Watching images outside the open folder: Refresh Preview reads them again.
- VS Code's message for a Git LFS pointer: it is for the `git:` files of a diff only.

## Changes made while building

The plan was written from its own build, so most of what was learned is already in the tasks. These are the places where the code does not follow VS Code one for one, or where a later task changed an earlier one:

1. **Task 5:** `rustls` needs `ring` and `webpki-roots`, whose licences `deny.toml` does not allow, so TLS is Windows' own (`native-tls`).
2. **Task 7:** a preview tab is a `Document` with an empty text. Every place that takes the active text uses `active_text_doc()`, or `has_text()` from Task 11 on, so that Save, the encoding and language pickers and auto-save leave it alone.
3. **Task 8:** GPUI's list calls `render_item` while its state is borrowed, so the lines' places are read after the frame (`cx.defer` from a canvas). Replacing pieces above the top moves the list, so an edit gives the top back.
4. **Task 10:** a link that opens a file waits until its text is read before it scrolls to the anchor (`wait_for`).
5. **Task 11:** `show_again` lost a file's tabs in the other groups; it adds them again now. `PaneContent` gets its second kind here, and `markdown_pane` returns the pane with the preview.
6. **Task 12:** a click on a scrollbar's first pixels is on the side bar's sash, so the test clicks 10 px in. A click on the status bar takes the keyboard, so the zoom picker gives it back with `focus_editor`, which handles panes now. An SVG that only has a `viewBox` uses its size, where a browser stretches it.
7. **Task 13:** a file whose image showed as text (a broken image opened with "Open in Text Editor") comes back as text, as its state has no `pane`. A preview's file is read again only after all documents are open, so that it shows their unsaved text.

8. **Task 5, found while executing:** `usvg` reads the file that an SVG's `<image>` names, from any path, so a drawing in a README, also one of the web, could show a file from outside the folder or make Windows sign in to another computer (`\\host\share`). `svg_links.rs` takes the links to anything outside of an SVG out before it is drawn, as a browser loads none for an image. New dependency: `roxmltree`, which `usvg` has already.

9. **Found by the code review of the finished tasks**, each with a test:
   - A table ends the paragraph it is in (`html5ever` was in quirks mode), and a heading keeps the text of the blocks in it.
   - The typographer leaves addresses as they are written.
   - A double click in a preview shows the text in the group it was clicked in; a preview opens at the line of its own file only, and forgets the line of the file before.
   - Previews follow Reopen with Encoding and Save As. A locked preview of a file that had no name goes with it.
   - Long text without spaces wraps in centered paragraphs and beside images, and Chinese, Japanese and Korean text breaks between characters.
   - An image with a side over 16384 pixels shows smaller in a preview and in part in the viewer. A drawing over 4096 units has its own size (`usvg`, a direct dependency now, in place of `roxmltree` in item 8).
   - Spaces in the address of an image of the web are encoded.

10. **Task 14:** the user compared the app with VS Code and found no differences, so there was nothing to fix. No screenshots were taken.
11. **Task 15:** the user asked for the profile to be made for them. A small program outside the repo wrote it with the `state` crate: the folder's one tab is `sticky.rs`, and the window is on the laptop screen. Other programs were open during the run, a browser and a dev server among them. Startup 139 ms (128–177), idle 58 MiB (peak 61) and 0.03 % of a core: all three targets are met.

## Self-review

1. **Spec coverage.** "Markdown preview in GPUI": Tasks 1 to 10. "Image preview in GPUI": Tasks 11 and 12. "README files preview side by side": Task 7, with README HTML (Task 2) and images (Task 5), compared in Task 14. The user's choices: all of the preview (Tasks 3 to 10), the README tags (Tasks 2 and 4), `https:` images (Task 5), the benchmark as the last task (Task 15). Restoring (Task 13) is part of behaving as VS Code.
2. **Placeholders.** None in the code: every step has its command or its block. The letters in Task 15's row are the measurements it makes. Task 14 is by hand and lists its steps.
3. **Names.** The Interfaces blocks list what each task's commits add; the blocks are the commits' own code. `PreviewEvent` grows in Tasks 8, 9 and 12, and `PaneContent` in Task 11. `Loaded::image` (Task 11) is what `load_for_tab` gives, and Task 13 uses it to restore.
4. **Order.** Each Step 1 is the test commit after the previous task's implementation commit; Step 3 brings the tree to that task's commit. The crate and settings (Tasks 1 to 3) come before what draws them (Tasks 4 to 6), tabs (Task 7) before what needs them (Tasks 8 to 13).
