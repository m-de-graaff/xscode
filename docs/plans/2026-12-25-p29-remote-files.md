# P29 Remote Files and Watching Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** a folder in a WSL distro opens, shows, edits, saves and follows changes as a folder on this machine does, with the agent doing the work inside the distro.

**Architecture:** the app writes a path in a distro as Windows does, `\\wsl.localhost\<distro>\home\me`. A new backend, `Places`, looks at the path and gives the call to `LocalBackend` or to the `RemoteBackend` of that distro, so the UI never asks where a file is. `RemoteBackend` turns each call of `Backend` into a request over P27's protocol, and the agent answers with a `LocalBackend` of its own. On Linux, watching goes folder by folder and leaves out what is excluded.

**Tech stack:** Rust 1.100.1, edition 2024. No new crate in the graph: `state` now depends on `backend`, `ui`'s tests on `flume` 0.12.0, and the app's `tokio` 1.54.2 gets `rt-multi-thread`. `notify` 9.0.1 as before. WSL 2.

**Design source:** `docs/design/XSCode design document.md`: the P29 row ("`RemoteBackend` file operations; inotify watching with default excludes" / "Editing a WSL project feels the same as a local one"), and "WSL support", with its "File watching" row: "Exclude `node_modules`, `target` and `.git/objects` by default. Warn and degrade gracefully at the `max_user_watches` limit."

**This plan is a hypothesis.** Its code was built and tested on this machine, also against a real distro, but not in CI, and nobody has yet worked in a WSL project with the window. Where it turns out wrong, change it and note it under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **How this plan was made** | As P27 and P28: built and tested first in a scratch clone outside the repo, a test commit and an implementation commit per task, the blocks generated from those commits. |
| **How a path says that it is in WSL** | `\\wsl.localhost\<distro>\…`, and `\\wsl$\…`. Windows' file dialogs give it, and recent folders, backups and editors keep it without a new format. The app never reads through it, but for search (see below). |
| **How to open a WSL folder now** | Open Folder with the path, or `app \\wsl.localhost\Ubuntu-24.04\home\me\project`. The last folder and Open Recent work too. A list of distros is P31. |
| **Folder or file on the command line** | Guessed from the name, as VS Code does for remote paths: a name with a `.` is a file, unless a `/` or `\` follows. Looking would start the distro before there is a window. |
| **Names that Windows does not allow** | Shown as WSL shows them (`:` as U+F03A), and sent back as they are. A name that is not Unicode shows, and cannot be opened, as in VS Code. The app's own check of new names still follows Windows' rules. |
| **Case** | Counts in a distro (`backend::ignores_case`): `a.rs` and `A.rs` are two files in the explorer, the recent files and search. |
| **When it connects** | At the first call. Calls share the connection, and those who wait share its error. After a failure, or when the connection was closed, the next call tries again. Reconnecting by itself, also for the watching, is P34. |
| **Large files** | In parts of 256 KB, both ways, so a small request does not wait behind them. The agent writes only when all parts are there. A write that is given up is forgotten there. |
| **A write cut off by a lost connection** | `Incomplete`: it may have been written. The text then counts as unsaved. |
| **Folders that are not watched** | On Linux: what `files.watcherExclude` excludes (`.git/objects` by default), and what is in a package of `node_modules` or in a folder of `target`. The packages themselves are watched. So a change deep in `node_modules` does not show until the folder is listed again. Links are not followed. On Windows nothing changes. |
| **The limit of inotify** | The folders up to the limit are watched. VS Code's warning shows, with its Instructions button. |
| **The gap before watching** | The first changes of a remote watch say that the root changed, once it is watched. The explorer then lists again what changed before that. |
| **Recycle bin** | A distro has none (`Backend::has_trash`), so Delete asks at once whether it is for good, as VS Code does. |
| **Between Windows and WSL** | Copy and move read here and write there, as VS Code's `doMoveCopy`. A move deletes the source at the end. |
| **Folder settings** | Read through the backend. Those of a local folder apply at once, as before; those of a distro when they are there. The window does not wait. |
| **Search and Go to File** | Still walk `\\wsl.localhost`, on their background threads, until P30 puts them in the agent. They work, slowly. |
| **`--check-wsl`** | Also uses a few files in a new folder in `/tmp` of the distro and removes it, so the script checks the real path from app to distro. |

## VS Code tests ported

None fit: VS Code tests its remote file system through its own server. The guess on the command line (`doResolveRemotePath`), the id of a remote folder, the copy between file systems (`doMoveCopy`) and the watcher's warnings (`onDidWatchError`) follow its source, 1.150.0.

## Global Constraints

- Rust `1.100.1`, edition 2024. Do not change the pins.
- `backend`, `state` and `agent` stay free of GPUI and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass.
- No test that CI runs uses the network, a window or `wsl.exe`. A test that waits has a limit.
- The agent prints nothing on its standard output but the protocol.
- `wsl.exe` never opens a console window (`CREATE_NO_WINDOW`).
- The UI thread never waits for a distro.
- Do not install anything in the user's own distros while testing. Use a distro of your own, and remove it.
- Never drive the user's mouse, keyboard or focus. The behaviour of the window is checked with GPUI tests.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; the implementation step gives the rest. `Cargo.lock` is in the blocks.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no co-author trailers of any kind.
- No benchmark: P29 does not end a milestone. Leave the README's performance table alone.
- Commands are PowerShell 7 from `D:\dev\xscode`. Open no visible console window.
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, and prune.

## Starting state (checked 2026-12-25)

| Need | State |
| --- | --- |
| `main` | At `c933726` (P28), clean but for this plan. Work on `feat/p29-remote-files`. |
| `backend::Backend` | The calls that the UI makes, with `LocalBackend` alone behind them. |
| `backend::remote::connect` | Installs, starts and greets the agent. Only `--check-wsl` uses it. The agent answers `agent/about`. |
| Watching | `notify`, recursive. On Linux that watches every folder, `node_modules` included. |
| Known failure | `backend --test watch excluded_paths_are_not_reported` fails on this machine, on `main` too. It is about Windows' own reports of `.git\objects`. |
| Distros | `Ubuntu-24.04` (the default) and `docker-desktop`. |
| This plan | At the last commit: 2,029 tests passed on Windows, and one failed, the known one. The 162 Linux tests of `backend`, `agent` and `state` passed in an Alpine distro. `check-wsl-agent.ps1` passed with Alpine: a file was written in 4 ms, and its change came after 75 ms, which is the time that changes are gathered. Clippy (whole workspace), `cargo fmt --check`, `cargo deny` and the boundary check were clean. Of 18 deliberate mistakes 17 made a test fail; the one that did not makes the check of an upload's size weaker. With a limit of 6 watches (`unshare -Ur`, and `/proc/sys/user/max_inotify_watches`), the error came once and changes in the root still came. **Not tried:** CI, the window itself on a WSL folder, and a large project. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/backend/src/wsl.rs` (new) | Paths in a distro, as the app writes them and as Linux has them |
| `crates/backend/src/watch.rs` | Batches of changes, now with errors |
| `crates/backend/src/watch/each_folder.rs`, `whole_tree.rs` (new) | Which folders are watched, on Linux and elsewhere |
| `crates/backend/src/remote/files.rs` (new) | The requests about files, and the agent's answers |
| `crates/backend/src/remote/backend.rs` (new) | `RemoteBackend`: the app's side, and its connection |
| `crates/backend/src/time.rs` (new) | A time in a message |
| `crates/backend/src/places.rs` (new) | `Places`: which backend has a path, and copies between two |
| `crates/backend/src/lib.rs`, `local.rs`, `protocol/client.rs` | `has_trash`, new errors, `ignores_case`, `Connection::is_closed` |
| `crates/agent/src/main.rs` | Serves files |
| `crates/app/src/agent.rs`, `main.rs` | The backend of the window, the runtime, the command line, `--check-wsl` |
| `crates/state/src/workspace.rs`, `recent.rs`, `backup.rs` | Ids, recent files and backups of WSL paths |
| `crates/ui/src/workspace.rs`, `user_files.rs`, `explorer/…`, `pictures.rs`, … | No file system on the window's thread, and what went wrong as a notification |
| `crates/ui/src/workspace/distro_tests.rs` (new) | The window on a folder in a distro that is a fake |
| `scripts/check-wsl-agent.ps1`, `README.md`, `docs/…` | The check in a new distro, and what was built |

---

### Task 1: Paths in a WSL distro

The app gets a notion of a path in a distro: which distro, and which path in Linux. Case counts there, and a folder there has an id that does not need the folder to be read.

**Files:**
- Create: `crates/backend/src/wsl.rs`
- Modify: `crates/backend/src/lib.rs`, `crates/state/Cargo.toml`, `crates/state/src/backup.rs`, `crates/state/src/recent.rs`, `crates/state/src/workspace.rs`, `Cargo.lock`
- Test: in the same files

**Interfaces:**
- Consumes: `backend::relative(parent, child)`, `state::WorkspaceId::for_folder`, `state::Resource`.
- Produces: `backend::wsl::WslPath { pub distro: String, pub path: String }` with `parse(&Path) -> Option<Self>`; `backend::wsl::linux_path(&Path) -> Option<String>`; `backend::wsl::name_in_app(&str) -> String`; `backend::ignores_case(&Path) -> bool`.

- [ ] **Step 1: Make the branch and commit this plan**

```powershell
git switch -c feat/p29-remote-files
git add docs/plans/2026-12-25-p29-remote-files.md
git commit -m "docs(plans): P29, remote files and watching"
```

- [ ] **Step 2: Write the failing tests**

```diff
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index 6ecca19..57d8dfb 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -156,3 +156,22 @@ pub enum FileError {
     #[error("{0}")]
     Other(String),
 }
+
+#[cfg(all(test, windows))]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn case_counts_in_a_distro_only() {
+        let below = |parent: &str, child: &str| relative(Path::new(parent), Path::new(child));
+        assert_eq!(below(r"C:\Dev", r"c:\dev\A.rs"), Some("A.rs".into()));
+        let root = r"\\wsl.localhost\Ubuntu\home\me";
+        assert_eq!(
+            below(root, r"\\WSL.localhost\ubuntu\home\me\A.rs"),
+            Some("A.rs".into())
+        );
+        assert_eq!(below(root, r"\\wsl.localhost\Ubuntu\home\Me\A.rs"), None);
+        assert!(ignores_case(Path::new(r"C:\dev")));
+        assert!(!ignores_case(Path::new(root)));
+    }
+}
diff --git a/crates/backend/src/wsl.rs b/crates/backend/src/wsl.rs
new file mode 100644
index 0000000..d4cbd2b
--- /dev/null
+++ b/crates/backend/src/wsl.rs
@@ -0,0 +1,51 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn parse(path: &str) -> Option<(String, String)> {
+        WslPath::parse(Path::new(path)).map(|path| (path.distro, path.path))
+    }
+
+    #[test]
+    fn a_path_in_a_distro_has_a_path_in_linux() {
+        let at = |path: &str| Some(("Ubuntu-24.04".to_owned(), path.to_owned()));
+        assert_eq!(
+            parse(r"\\wsl.localhost\Ubuntu-24.04\home\me\a b.rs"),
+            at("/home/me/a b.rs")
+        );
+        assert_eq!(parse(r"\\WSL$\Ubuntu-24.04\home\me\"), at("/home/me"));
+        assert_eq!(
+            parse("//wsl.localhost/Ubuntu-24.04/home/me"),
+            at("/home/me")
+        );
+        assert_eq!(parse(r"\\wsl.localhost\Ubuntu-24.04"), at("/"));
+    }
+
+    #[test]
+    fn other_paths_are_not_in_a_distro() {
+        for path in [
+            r"C:\dev\wsl.localhost\Ubuntu",
+            r"\\server\share\a",
+            r"\\wsl.localhost\",
+            r"\\wsl.localhost",
+            "/home/me",
+            "",
+            "ééééééé",
+        ] {
+            assert_eq!(parse(path), None, "{path}");
+        }
+    }
+
+    #[test]
+    fn a_name_that_windows_does_not_allow_comes_back_the_same() {
+        let name = "a:b\\c?\u{1}\"é";
+        let shown = name_in_app(name);
+        assert_eq!(shown, "a\u{f03a}b\u{f05c}c\u{f03f}\u{f001}\u{f022}é");
+        assert_eq!(
+            parse(&format!(r"\\wsl.localhost\U\{shown}")),
+            Some(("U".into(), format!("/{name}")))
+        );
+        // One that stands for nothing, as an icon of a font, stays.
+        assert_eq!(name_in_linux("\u{f0e7}\u{f0}"), "\u{f0e7}\u{f0}");
+    }
+}
diff --git a/crates/state/src/backup.rs b/crates/state/src/backup.rs
index 29cec5c..e1cfcd6 100644
--- a/crates/state/src/backup.rs
+++ b/crates/state/src/backup.rs
@@ -399,4 +399,15 @@ mod tests {
         assert_eq!(resource.to_uri(), "untitled:Untitled-1");
         assert_eq!(Resource::from_uri("untitled:Untitled-1"), Some(resource));
     }
+
+    #[test]
+    #[cfg(windows)]
+    fn a_file_in_a_distro_comes_back_as_it_was_written() {
+        let path = r"\\wsl.localhost\Ubuntu\home\me\a b.rs";
+        let uri = Resource::File(path.into()).to_uri();
+        let Some(Resource::File(back)) = Resource::from_uri(&uri) else {
+            panic!("{uri}");
+        };
+        assert_eq!(back.to_str(), Some(path));
+    }
 }
diff --git a/crates/state/src/recent.rs b/crates/state/src/recent.rs
index 94456e7..82fa1c0 100644
--- a/crates/state/src/recent.rs
+++ b/crates/state/src/recent.rs
@@ -168,6 +168,16 @@ mod tests {
             .collect()
     }
 
+    #[test]
+    #[cfg(windows)]
+    fn case_counts_in_a_distro() {
+        let same = |a: &str, b: &str| same_path(Path::new(a), Path::new(b));
+        assert!(same(r"C:\Dev\a", r"c:\dev\A"));
+        let root = r"\\wsl.localhost\Ubuntu\home\me";
+        assert!(same(root, root));
+        assert!(!same(root, r"\\wsl.localhost\Ubuntu\home\Me"));
+    }
+
     #[test]
     fn the_one_opened_last_comes_first_and_only_once() {
         let mut recent = RecentlyOpened::default();
diff --git a/crates/state/src/workspace.rs b/crates/state/src/workspace.rs
index 2f5bc5f..0b99ee8 100644
--- a/crates/state/src/workspace.rs
+++ b/crates/state/src/workspace.rs
@@ -228,6 +228,16 @@ mod tests {
         assert_eq!(id.as_str(), md5_hex(format!("{lower}{millis}").as_bytes()));
     }
 
+    #[test]
+    #[cfg(windows)]
+    fn a_folder_in_a_distro_has_an_id_without_being_read() {
+        let id = |folder: &str| WorkspaceId::for_folder(Path::new(folder)).unwrap();
+        let folder = r"\\wsl.localhost\no-such-distro\home\me";
+        assert_eq!(id(folder).as_str(), md5_hex(folder.as_bytes()));
+        assert_eq!(id(r"\\wsl.localhost\no-such-distro\home\me\"), id(folder));
+        assert_ne!(id(r"\\wsl.localhost\no-such-distro\home\Me"), id(folder));
+    }
+
     #[test]
     fn a_missing_folder_has_no_id() {
         let dir = tempfile::tempdir().unwrap();
```

- [ ] **Step 3: Run them, confirm they fail**

```powershell
cargo test --locked -p backend --lib -p state
```

Expect: `error[E0425]: cannot find function `ignores_case` in this scope`, twice.

- [ ] **Step 4: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 3897317..936c040 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -5532,6 +5532,7 @@ checksum = "6ce2be8dc25455e1f91df71bfa12ad37d7af1092ae736f3a6cd0e37bc7810596"
 name = "state"
 version = "0.0.0"
 dependencies = [
+ "backend",
  "md-5",
  "redb",
  "serde",
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index 57d8dfb..ca58f3b 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -7,8 +7,9 @@ mod local;
 pub mod protocol;
 pub mod remote;
 mod watch;
+pub mod wsl;
 
-use std::path::{Path, PathBuf};
+use std::path::{Component, Path, PathBuf};
 use std::pin::Pin;
 use std::time::SystemTime;
 
@@ -63,8 +64,14 @@ pub struct Stat {
     pub size: u64,
 }
 
-/// The path of `child` below `parent`, or `None` when it is not below it. Case is ignored on
-/// Windows, as its file systems do.
+/// Whether names at this path that differ only in case are the same: on Windows, but not in a WSL
+/// distro.
+pub fn ignores_case(path: &Path) -> bool {
+    cfg!(windows) && wsl::WslPath::parse(path).is_none()
+}
+
+/// The path of `child` below `parent`, or `None` when it is not below it. Case is ignored where the
+/// file system does ([`ignores_case`]).
 pub fn relative(parent: &Path, child: &Path) -> Option<PathBuf> {
     if let Ok(rest) = child.strip_prefix(parent) {
         return Some(rest.to_owned());
@@ -72,13 +79,18 @@ pub fn relative(parent: &Path, child: &Path) -> Option<PathBuf> {
     if !cfg!(windows) {
         return None;
     }
+    let ignores_case = ignores_case(parent);
     let (mut parents, mut children) = (parent.components(), child.components());
     for part in parents.by_ref() {
         let other = children.next()?;
-        let same = part
-            .as_os_str()
-            .to_string_lossy()
-            .eq_ignore_ascii_case(&other.as_os_str().to_string_lossy());
+        // The name of a distro has no case either.
+        let same = if ignores_case || matches!(part, Component::Prefix(_)) {
+            part.as_os_str()
+                .to_string_lossy()
+                .eq_ignore_ascii_case(&other.as_os_str().to_string_lossy())
+        } else {
+            part == other
+        };
         if !same {
             return None;
         }
diff --git a/crates/backend/src/wsl.rs b/crates/backend/src/wsl.rs
index d4cbd2b..9871035 100644
--- a/crates/backend/src/wsl.rs
+++ b/crates/backend/src/wsl.rs
@@ -1,3 +1,78 @@
+//! How the app writes the paths of a WSL distro: as Windows does, `\\wsl.localhost\<distro>\home\me`
+//! for `/home/me`. So a path says by itself where it is, file dialogs and Explorer know it, and
+//! nothing else in the app has to. The files are never read through it: [`crate::RemoteBackend`]
+//! gives the agent in the distro the path of Linux.
+//!
+//! Linux allows characters in names that Windows does not. They are written as WSL itself writes
+//! them, as the character 0xF000 further on.
+
+use std::path::Path;
+
+const ROOTS: [&str; 2] = [r"\\wsl.localhost\", r"\\wsl$\"];
+
+/// What Windows does not allow in a name, besides the control characters. `/` is in no name.
+const FORBIDDEN: [char; 8] = ['\\', ':', '*', '?', '"', '<', '>', '|'];
+const SHIFT: u32 = 0xF000;
+
+/// A path in a distro.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct WslPath {
+    pub distro: String,
+    /// The path in Linux.
+    pub path: String,
+}
+
+impl WslPath {
+    /// `None` for a path that is not in a distro, and for one that is not Unicode.
+    pub fn parse(path: &Path) -> Option<Self> {
+        let text = path.to_str()?.replace('/', "\\");
+        let root = ROOTS.iter().find(|root| {
+            text.get(..root.len())
+                .is_some_and(|start| start.eq_ignore_ascii_case(root))
+        })?;
+        let mut parts = text[root.len()..]
+            .split('\\')
+            .filter(|part| !part.is_empty());
+        let distro = parts.next()?.to_owned();
+        let path: String = parts
+            .map(|part| format!("/{}", name_in_linux(part)))
+            .collect();
+        Some(WslPath {
+            distro,
+            path: if path.is_empty() { "/".into() } else { path },
+        })
+    }
+}
+
+/// The path that Linux has for a path in a distro.
+pub fn linux_path(path: &Path) -> Option<String> {
+    WslPath::parse(path).map(|path| path.path)
+}
+
+/// How the app writes the name of a file in Linux.
+pub fn name_in_app(name: &str) -> String {
+    name.chars()
+        .map(|c| {
+            if FORBIDDEN.contains(&c) || c < ' ' {
+                char::from_u32(SHIFT + u32::from(c)).unwrap_or(c)
+            } else {
+                c
+            }
+        })
+        .collect()
+}
+
+fn name_in_linux(name: &str) -> String {
+    name.chars()
+        .map(|c| {
+            let before = u32::from(c).checked_sub(SHIFT).and_then(char::from_u32);
+            before
+                .filter(|before| FORBIDDEN.contains(before) || ('\u{1}'..' ').contains(before))
+                .unwrap_or(c)
+        })
+        .collect()
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/state/Cargo.toml b/crates/state/Cargo.toml
index 335dd02..6a0068d 100644
--- a/crates/state/Cargo.toml
+++ b/crates/state/Cargo.toml
@@ -9,6 +9,7 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+backend.workspace = true
 md-5 = "0.11.0"
 redb = "5.0.1"
 serde = { version = "1.0.230", features = ["derive"] }
diff --git a/crates/state/src/backup.rs b/crates/state/src/backup.rs
index e1cfcd6..e2977a1 100644
--- a/crates/state/src/backup.rs
+++ b/crates/state/src/backup.rs
@@ -80,6 +80,9 @@ impl Resource {
             let windows = path.len() > 2 && path.as_bytes()[2] == b':';
             let path = if cfg!(windows) && windows {
                 path[1..].replace('/', "\\")
+            } else if cfg!(windows) && path.starts_with("//") {
+                // `\\server\share\a`, as a path in a WSL distro.
+                path.replace('/', "\\")
             } else {
                 path
             };
diff --git a/crates/state/src/recent.rs b/crates/state/src/recent.rs
index 82fa1c0..4aac8eb 100644
--- a/crates/state/src/recent.rs
+++ b/crates/state/src/recent.rs
@@ -17,9 +17,10 @@ pub const MAX_EDITOR_HISTORY: usize = 200;
 /// `COMMON_FILES_FILTER`: files git opens in an editor, which are not worth listing.
 const IGNORED_FILES: [&str; 3] = ["COMMIT_EDITMSG", "MERGE_MSG", "git-rebase-todo"];
 
-/// Whether two paths are the same; case is ignored on Windows, as `extUriBiasedIgnorePathCase`.
+/// Whether two paths are the same; case is ignored on Windows, but not in a WSL distro, as
+/// `extUriBiasedIgnorePathCase`.
 pub fn same_path(a: &Path, b: &Path) -> bool {
-    if cfg!(windows) {
+    if backend::ignores_case(a) {
         a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
             || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
     } else {
diff --git a/crates/state/src/workspace.rs b/crates/state/src/workspace.rs
index 0b99ee8..604cab7 100644
--- a/crates/state/src/workspace.rs
+++ b/crates/state/src/workspace.rs
@@ -6,6 +6,7 @@
 use std::fmt::Write as _;
 use std::path::{Path, PathBuf};
 
+use backend::wsl::WslPath;
 use md5::{Digest, Md5};
 use serde::{Deserialize, Serialize};
 
@@ -16,8 +17,15 @@ use crate::editors::{EditorsState, Resource};
 pub struct WorkspaceId(String);
 
 impl WorkspaceId {
-    /// The id of a folder on this machine. `None` when the folder cannot be read.
+    /// The id of a folder. `None` when it is on this machine and cannot be read. One in a WSL distro
+    /// is not looked at, as that would start the distro and wait for it: its path is the id, as
+    /// VS Code does for a remote folder.
     pub fn for_folder(folder: &Path) -> Option<Self> {
+        if WslPath::parse(folder).is_some() {
+            // Without a `\` at the end.
+            let folder: PathBuf = folder.components().collect();
+            return Some(Self::for_folder_path(&fs_path(&folder), None));
+        }
         let metadata = std::fs::metadata(folder).ok()?;
         if !metadata.is_dir() {
             return None;
```

- [ ] **Step 5: Run them, confirm they pass**

```powershell
cargo test --locked -p backend --lib -p state
```

Expect: 20 and 41 passed.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(backend): paths in a WSL distro"
```

---

### Task 2: Folders are watched one by one on Linux

inotify watches one folder at a time. `notify` can go through them all, but cannot leave any out, and a user may watch only so many. So on Linux the app goes through the folders itself. A folder whose content is excluded takes no watch. A folder that comes is watched, and what is already in it is reported. `Watch::next` can now give an error, and goes on after it.

The distro of Step 3 is used until Task 6.

**Files:**
- Create: `crates/backend/src/watch/each_folder.rs`, `crates/backend/src/watch/whole_tree.rs`
- Modify: `crates/backend/src/watch.rs`, `crates/backend/src/lib.rs`, `crates/ui/src/explorer.rs`
- Test: `crates/backend/tests/watch.rs`

**Interfaces:**
- Consumes: `notify::{RecommendedWatcher, EventKindMask, ErrorKind::MaxFilesWatch}`, `watch::excluded`.
- Produces: `pub type backend::Changes = Result<Vec<FileChange>, FileError>`; `Watch::new(flume::Receiver<Changes>, impl Send + Sync + 'static) -> Watch`; `Watch::next().await -> Option<Changes>`; `Watch::next_timeout(Duration) -> Option<Changes>`; `FileError::WatchLimit`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/backend/tests/watch.rs b/crates/backend/tests/watch.rs
index 299873e..bb73845 100644
--- a/crates/backend/tests/watch.rs
+++ b/crates/backend/tests/watch.rs
@@ -13,7 +13,7 @@ fn changes(watch: &Watch, wait: Duration) -> Vec<FileChange> {
     let mut all = Vec::new();
     while let Some(left) = end.checked_duration_since(Instant::now()) {
         match watch.next_timeout(left) {
-            Some(batch) => all.extend(batch),
+            Some(batch) => all.extend(batch.unwrap()),
             None => break,
         }
     }
@@ -30,7 +30,10 @@ fn started(root: &Path, watch: &Watch) {
     fs::write(&probe, "").unwrap();
     let end = Instant::now() + Duration::from_secs(5);
     while let Some(left) = end.checked_duration_since(Instant::now()) {
-        let batch = watch.next_timeout(left).expect("the watcher started");
+        let batch = watch
+            .next_timeout(left)
+            .expect("the watcher started")
+            .unwrap();
         if has(&batch, &probe, ChangeKind::Added) {
             // What else comes of the probe.
             changes(watch, Duration::from_millis(200));
@@ -154,3 +157,123 @@ fn coalescing_follows_vscode() {
     ]);
     assert_eq!(out, [change(&a, ChangeKind::Added)]);
 }
+
+/// What only inotify needs: it watches each folder by itself.
+#[cfg(target_os = "linux")]
+mod each_folder {
+    use std::os::unix::fs::{MetadataExt, symlink};
+
+    use super::*;
+
+    /// Whether this process watches a folder, as the kernel tells it.
+    fn is_watched(folder: &Path) -> bool {
+        let inode = format!(" ino:{:x} ", fs::metadata(folder).unwrap().ino());
+        fs::read_dir("/proc/self/fdinfo")
+            .unwrap()
+            .filter_map(|entry| fs::read_to_string(entry.unwrap().path()).ok())
+            .any(|info| {
+                info.lines()
+                    .any(|line| line.starts_with("inotify ") && line.contains(&inode))
+            })
+    }
+
+    #[test]
+    fn what_is_excluded_takes_no_watch() {
+        let dir = tempdir().unwrap();
+        let root = canonical(dir.path());
+        let folders = [
+            ("src/deep", true),
+            ("node_modules", true),
+            ("node_modules/a", false),
+            ("node_modules/a/node_modules", false),
+            ("web/node_modules/a/lib", false),
+            ("target/debug", false),
+            (".git/refs", true),
+            (".git/objects", false),
+            (".git/objects/ab", false),
+        ];
+        for (folder, _) in folders {
+            fs::create_dir_all(root.join(folder)).unwrap();
+        }
+        let excludes = [".git/objects/**".to_owned()];
+        let _watch = LocalBackend.watch(&root, &excludes).unwrap();
+        for (folder, watched) in folders {
+            assert_eq!(is_watched(&root.join(folder)), watched, "{folder}");
+        }
+    }
+
+    #[test]
+    fn what_is_in_a_new_folder_is_seen() {
+        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
+        let (root, other) = (canonical(dir.path()), canonical(other.path()));
+        fs::create_dir_all(other.join("new/deep")).unwrap();
+        fs::write(other.join("new/deep/a"), "").unwrap();
+        let watch = LocalBackend.watch(&root, &[]).unwrap();
+        fs::rename(other.join("new"), root.join("new")).unwrap();
+        let seen = changes(&watch, Duration::from_secs(1));
+        for path in ["new", "new/deep", "new/deep/a"] {
+            assert!(has(&seen, &root.join(path), ChangeKind::Added), "{seen:?}");
+        }
+        fs::write(root.join("new/deep/b"), "").unwrap();
+        let seen = changes(&watch, Duration::from_secs(1));
+        assert!(
+            has(&seen, &root.join("new/deep/b"), ChangeKind::Added),
+            "{seen:?}"
+        );
+    }
+
+    #[test]
+    fn a_folder_that_went_is_not_watched_any_more() {
+        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
+        let (root, other) = (canonical(dir.path()), canonical(other.path()));
+        fs::create_dir_all(root.join("old/deep")).unwrap();
+        let watch = LocalBackend.watch(&root, &[]).unwrap();
+        fs::rename(root.join("old"), other.join("old")).unwrap();
+        let seen = changes(&watch, Duration::from_secs(1));
+        assert!(
+            has(&seen, &root.join("old"), ChangeKind::Deleted),
+            "{seen:?}"
+        );
+        assert!(!is_watched(&other.join("old/deep")));
+        fs::write(other.join("old/deep/a"), "").unwrap();
+        assert_eq!(changes(&watch, Duration::from_millis(500)), []);
+
+        // One with the same name in its place is.
+        fs::create_dir_all(root.join("old/deep")).unwrap();
+        changes(&watch, Duration::from_millis(500));
+        assert!(is_watched(&root.join("old/deep")));
+    }
+
+    #[test]
+    fn a_link_is_not_followed() {
+        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
+        let root = canonical(dir.path());
+        fs::create_dir(other.path().join("deep")).unwrap();
+        symlink(other.path(), root.join("other")).unwrap();
+        symlink(&root, root.join("itself")).unwrap();
+        let watch = LocalBackend.watch(&root, &[]).unwrap();
+        symlink(other.path(), root.join("later")).unwrap();
+        let seen = changes(&watch, Duration::from_millis(500));
+        assert!(
+            has(&seen, &root.join("later"), ChangeKind::Added),
+            "{seen:?}"
+        );
+        assert!(is_watched(&root));
+        assert!(!is_watched(other.path()));
+        assert!(!is_watched(&other.path().join("deep")));
+    }
+
+    #[test]
+    fn dropping_the_watch_ends_it() {
+        let dir = tempdir().unwrap();
+        fs::create_dir(dir.path().join("src")).unwrap();
+        let watch = LocalBackend.watch(dir.path(), &[]).unwrap();
+        assert!(is_watched(&dir.path().join("src")));
+        drop(watch);
+        let end = Instant::now() + Duration::from_secs(5);
+        while is_watched(&dir.path().join("src")) {
+            assert!(Instant::now() < end, "it is still watched");
+            std::thread::sleep(Duration::from_millis(10));
+        }
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test --locked -p backend --test watch --no-run --target x86_64-unknown-linux-musl
```

Expect: `error[E0599]: no method named `unwrap` found for struct `Vec<FileChange>``.

- [ ] **Step 3: Make a distro for the Linux tests**

```powershell
$url = 'https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-minirootfs-3.25.1-x86_64.tar.gz'
New-Item -ItemType Directory "$env:TEMP\xscode-p29" | Out-Null
Invoke-WebRequest $url -OutFile "$env:TEMP\xscode-p29\alpine.tar.gz"
(Get-FileHash "$env:TEMP\xscode-p29\alpine.tar.gz").Hash -eq 'b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53'
wsl.exe --import xscode-p29 "$env:TEMP\xscode-p29\distro" "$env:TEMP\xscode-p29\alpine.tar.gz" --version 2
```

Expect: `True`, and that the operation completed.

- [ ] **Step 4: Implement**

The explorer only prints an error for now; Task 5 shows it.

```diff
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index ca58f3b..9492916 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -14,7 +14,7 @@ use std::pin::Pin;
 use std::time::SystemTime;
 
 pub use local::LocalBackend;
-pub use watch::{ChangeKind, FileChange, Watch, coalesce};
+pub use watch::{ChangeKind, Changes, FileChange, Watch, coalesce};
 
 /// The answer to a call. Dropping it before it is polled cancels the call.
 pub type Reply<T> = Pin<Box<dyn Future<Output = Result<T, FileError>> + Send>>;
@@ -164,6 +164,9 @@ pub enum FileError {
     /// The write failed after it had started.
     #[error("The file may now be incomplete. {0}")]
     Incomplete(String),
+    /// The system watches as many folders as it may. The folders after that are not watched.
+    #[error("The system has reached its limit of folders to watch.")]
+    WatchLimit,
     /// Anything else, in the words of the system.
     #[error("{0}")]
     Other(String),
diff --git a/crates/backend/src/watch.rs b/crates/backend/src/watch.rs
index 30e5981..0bc360f 100644
--- a/crates/backend/src/watch.rs
+++ b/crates/backend/src/watch.rs
@@ -12,7 +12,13 @@ use std::time::{Duration, Instant};
 
 use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
 use notify::event::{EventKind, ModifyKind, RenameMode};
-use notify::{RecommendedWatcher, RecursiveMode, Watcher};
+use notify::{ErrorKind, EventKindMask, RecommendedWatcher, Watcher};
+
+#[cfg_attr(target_os = "linux", path = "watch/each_folder.rs")]
+#[cfg_attr(not(target_os = "linux"), path = "watch/whole_tree.rs")]
+mod folders;
+
+use folders::Folders;
 
 use crate::{FileError, relative};
 
@@ -34,66 +40,88 @@ pub struct FileChange {
     pub kind: ChangeKind,
 }
 
+/// A batch of changes, or why a part of the folder is not watched.
+pub type Changes = Result<Vec<FileChange>, FileError>;
+
 /// A folder being watched. Dropping it stops the watching.
 pub struct Watch {
-    changes: flume::Receiver<Vec<FileChange>>,
-    _watcher: Box<dyn Send>,
+    changes: flume::Receiver<Changes>,
+    _watcher: Box<dyn Send + Sync>,
 }
 
 impl Watch {
-    /// Waits for the next batch of changes. `None` once the watching has stopped.
-    pub async fn next(&self) -> Option<Vec<FileChange>> {
+    /// The watching goes on until `watcher` is dropped.
+    pub fn new(changes: flume::Receiver<Changes>, watcher: impl Send + Sync + 'static) -> Self {
+        Watch {
+            changes,
+            _watcher: Box::new(watcher),
+        }
+    }
+
+    /// Waits for the next batch of changes. An error says that a part of the folder is not watched,
+    /// and the changes of the rest still come. `None` once the watching has stopped.
+    pub async fn next(&self) -> Option<Changes> {
         self.changes.recv_async().await.ok()
     }
 
     /// Waits for the next batch, for at most `wait`.
-    pub fn next_timeout(&self, wait: Duration) -> Option<Vec<FileChange>> {
+    pub fn next_timeout(&self, wait: Duration) -> Option<Changes> {
         self.changes.recv_timeout(wait).ok()
     }
 
-    /// A watch on this machine, with `notify` (`ReadDirectoryChangesW` on Windows).
+    /// A watch on this machine, with `notify`: `ReadDirectoryChangesW` on Windows, and inotify on
+    /// Linux, where it takes as long as going through the folders.
     pub(crate) fn local(root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
         let excludes = exclude_set(excludes);
         let (raw_sender, raw) = mpsc::channel::<notify::Result<notify::Event>>();
-        let mut watcher = RecommendedWatcher::new(raw_sender, notify::Config::default())
-            .map_err(|err| FileError::Other(err.to_string()))?;
-        watcher
-            .watch(root, RecursiveMode::Recursive)
-            .map_err(|err| FileError::Other(err.to_string()))?;
+        // Without the files that are only opened or read.
+        let config = notify::Config::default().with_event_kinds(EventKindMask::CORE);
+        let watcher = RecommendedWatcher::new(raw_sender, config).map_err(watch_error)?;
         let (sender, changes) = flume::unbounded();
-        let root = root.to_owned();
+        let (mut folders, watcher) = Folders::new(root, excludes, watcher)?;
         thread::Builder::new()
             .name("watcher".into())
-            .spawn(move || batch(&root, &excludes, &raw, &sender))
+            .spawn(move || batch(&mut folders, &raw, &sender))
             .map_err(|err| FileError::Other(err.to_string()))?;
-        Ok(Watch {
-            changes,
-            _watcher: Box::new(watcher),
-        })
+        Ok(Watch::new(changes, watcher))
+    }
+}
+
+fn watch_error(error: notify::Error) -> FileError {
+    match error.kind {
+        ErrorKind::MaxFilesWatch => FileError::WatchLimit,
+        ErrorKind::PathNotFound => FileError::NotFound,
+        _ => FileError::Other(error.to_string()),
     }
 }
 
 /// Gathers the system's changes into batches until the watcher or the [`Watch`] is dropped.
 fn batch(
-    root: &Path,
-    excludes: &GlobSet,
+    folders: &mut Folders,
     raw: &mpsc::Receiver<notify::Result<notify::Event>>,
-    sender: &flume::Sender<Vec<FileChange>>,
+    sender: &flume::Sender<Changes>,
 ) {
-    while let Ok(first) = raw.recv() {
+    loop {
+        if let Some(problem) = folders.problem()
+            && sender.send(Err(problem)).is_err()
+        {
+            return;
+        }
+        let Ok(first) = raw.recv() else { return };
         let mut changes = Vec::new();
-        add(root, first, &mut changes);
+        add(folders.root(), first, &mut changes);
         let end = Instant::now() + BATCH_DELAY;
         while let Some(left) = end.checked_duration_since(Instant::now()) {
             match raw.recv_timeout(left) {
-                Ok(event) => add(root, event, &mut changes),
+                Ok(event) => add(folders.root(), event, &mut changes),
                 Err(mpsc::RecvTimeoutError::Timeout) => break,
                 Err(mpsc::RecvTimeoutError::Disconnected) => return,
             }
         }
-        changes.retain(|change| !excluded(root, excludes, &change.path));
+        folders.follow(&mut changes);
+        changes.retain(|change| !excluded(folders.root(), folders.excludes(), &change.path));
         let changes = coalesce(changes);
-        if !changes.is_empty() && sender.send(changes).is_err() {
+        if !changes.is_empty() && sender.send(Ok(changes)).is_err() {
             return;
         }
     }
@@ -142,7 +170,8 @@ fn add(root: &Path, event: notify::Result<notify::Event>, changes: &mut Vec<File
 /// parts. A pattern that does not parse is left out.
 fn exclude_set(patterns: &[String]) -> GlobSet {
     let mut set = GlobSetBuilder::new();
-    for pattern in patterns {
+    let patterns = patterns.iter().map(String::as_str);
+    for pattern in patterns.chain(folders::NEVER) {
         let glob = GlobBuilder::new(pattern)
             .literal_separator(true)
             .case_insensitive(cfg!(windows))
diff --git a/crates/backend/src/watch/each_folder.rs b/crates/backend/src/watch/each_folder.rs
new file mode 100644
index 0000000..f018fa6
--- /dev/null
+++ b/crates/backend/src/watch/each_folder.rs
@@ -0,0 +1,161 @@
+//! The folders that are watched on Linux, where inotify watches one folder at a time. `notify` could
+//! go through them, but not leave any out, and a `node_modules` can have more folders than the
+//! system lets a user watch. So this goes through them: a folder whose content is excluded is not
+//! watched, and neither is what is in it.
+
+use std::collections::BTreeSet;
+use std::fs;
+use std::ops::Bound;
+use std::path::{Path, PathBuf};
+use std::sync::{Arc, Mutex, PoisonError, Weak};
+
+use globset::GlobSet;
+use notify::{ErrorKind, RecommendedWatcher, RecursiveMode, Watcher};
+
+use super::{excluded, watch_error};
+use crate::{ChangeKind, FileChange, FileError};
+
+/// What is not watched whatever the settings say: what is in the packages of `node_modules` and in
+/// the folders of cargo's `target`. The packages and folders themselves are.
+pub const NEVER: [&str; 2] = ["**/node_modules/*/**", "**/target/*/**"];
+
+pub struct Folders {
+    root: PathBuf,
+    excludes: GlobSet,
+    /// Gone when the [`crate::Watch`] is dropped.
+    watcher: Weak<Mutex<RecommendedWatcher>>,
+    watched: BTreeSet<PathBuf>,
+    problem: Option<FileError>,
+    /// The limit was reached, and that was said.
+    at_limit: bool,
+}
+
+impl Folders {
+    /// Also gives what keeps the watching going.
+    pub fn new(
+        root: &Path,
+        excludes: GlobSet,
+        watcher: RecommendedWatcher,
+    ) -> Result<(Self, Arc<Mutex<RecommendedWatcher>>), FileError> {
+        if !fs::metadata(root)?.is_dir() {
+            return Err(FileError::NotFolder);
+        }
+        let watcher = Arc::new(Mutex::new(watcher));
+        let mut folders = Folders {
+            root: root.to_owned(),
+            excludes,
+            watcher: Arc::downgrade(&watcher),
+            watched: BTreeSet::new(),
+            problem: None,
+            at_limit: false,
+        };
+        folders.add(root, None);
+        Ok((folders, watcher))
+    }
+
+    pub fn root(&self) -> &Path {
+        &self.root
+    }
+
+    pub fn excludes(&self) -> &GlobSet {
+        &self.excludes
+    }
+
+    /// What went wrong since the last call.
+    pub fn problem(&mut self) -> Option<FileError> {
+        self.problem.take()
+    }
+
+    /// Watches the folders that came, and no longer those that went. What is in a new folder may
+    /// have come before the folder was watched, so it is added to the changes.
+    pub fn follow(&mut self, changes: &mut Vec<FileChange>) {
+        let mut found = Vec::new();
+        for change in &*changes {
+            match change.kind {
+                ChangeKind::Deleted => self.remove(&change.path),
+                ChangeKind::Added => self.add(&change.path, Some(&mut found)),
+                // The system lost track: there may be folders that it did not tell of.
+                ChangeKind::Updated if change.path == self.root => {
+                    self.add(&change.path, None);
+                }
+                ChangeKind::Updated => {}
+            }
+        }
+        changes.append(&mut found);
+    }
+
+    /// Watches a folder and those in it. What is in them goes to `found`. A path that is not a
+    /// folder is left alone.
+    fn add(&mut self, path: &Path, mut found: Option<&mut Vec<FileChange>>) {
+        let Some(watcher) = self.watcher.upgrade() else {
+            return;
+        };
+        let mut watcher = watcher.lock().unwrap_or_else(PoisonError::into_inner);
+        let mut folders = vec![path.to_owned()];
+        while let Some(folder) = folders.pop() {
+            if self.is_left_out(&folder) {
+                continue;
+            }
+            // Not what a link points to, which can be anywhere, or the folder it is in.
+            let is_folder = fs::symlink_metadata(&folder).is_ok_and(|it| it.is_dir());
+            if !is_folder && folder != self.root {
+                continue;
+            }
+            if !self.watched.contains(&folder) {
+                match watcher.watch(&folder, RecursiveMode::NonRecursive) {
+                    Ok(()) => {
+                        self.watched.insert(folder.clone());
+                        self.at_limit = false;
+                    }
+                    Err(error) if matches!(error.kind, ErrorKind::MaxFilesWatch) => {
+                        // Each folder after this one would fail as well.
+                        if !self.at_limit {
+                            self.problem = Some(watch_error(error));
+                        }
+                        self.at_limit = true;
+                        return;
+                    }
+                    // It is gone, or not for this user to read.
+                    Err(_) => continue,
+                }
+            }
+            // After it is watched, so that nothing is missed in between.
+            let Ok(entries) = fs::read_dir(&folder) else {
+                continue;
+            };
+            for entry in entries.flatten() {
+                if let Some(found) = &mut found {
+                    found.push(FileChange {
+                        path: entry.path(),
+                        kind: ChangeKind::Added,
+                    });
+                }
+                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
+                    folders.push(entry.path());
+                }
+            }
+        }
+    }
+
+    /// Whether what is in a folder is excluded, as `**/a/**` does with everything in `a`.
+    fn is_left_out(&self, folder: &Path) -> bool {
+        folder != self.root
+            && (excluded(&self.root, &self.excludes, folder)
+                || excluded(&self.root, &self.excludes, &folder.join("\u{1}")))
+    }
+
+    /// `notify` has already stopped watching a folder that went, and those in it. One that comes in
+    /// its place is watched again.
+    fn remove(&mut self, path: &Path) {
+        let from = (Bound::Included(path), Bound::Unbounded);
+        let gone: Vec<PathBuf> = self
+            .watched
+            .range::<Path, _>(from)
+            .take_while(|folder| folder.starts_with(path))
+            .cloned()
+            .collect();
+        for folder in gone {
+            self.watched.remove(&folder);
+        }
+    }
+}
diff --git a/crates/backend/src/watch/whole_tree.rs b/crates/backend/src/watch/whole_tree.rs
new file mode 100644
index 0000000..0a72c5a
--- /dev/null
+++ b/crates/backend/src/watch/whole_tree.rs
@@ -0,0 +1,46 @@
+//! The folders that are watched, where the system watches a folder with everything in it.
+
+use std::path::{Path, PathBuf};
+
+use globset::GlobSet;
+use notify::{RecommendedWatcher, RecursiveMode, Watcher};
+
+use super::watch_error;
+use crate::{FileChange, FileError};
+
+/// What is not watched whatever the settings say.
+pub const NEVER: [&str; 0] = [];
+
+pub struct Folders {
+    root: PathBuf,
+    excludes: GlobSet,
+}
+
+impl Folders {
+    /// Also gives what keeps the watching going.
+    pub fn new(
+        root: &Path,
+        excludes: GlobSet,
+        mut watcher: RecommendedWatcher,
+    ) -> Result<(Self, RecommendedWatcher), FileError> {
+        watcher
+            .watch(root, RecursiveMode::Recursive)
+            .map_err(watch_error)?;
+        let root = root.to_owned();
+        Ok((Folders { root, excludes }, watcher))
+    }
+
+    pub fn root(&self) -> &Path {
+        &self.root
+    }
+
+    pub fn excludes(&self) -> &GlobSet {
+        &self.excludes
+    }
+
+    pub fn problem(&mut self) -> Option<FileError> {
+        None
+    }
+
+    pub fn follow(&mut self, _: &mut Vec<FileChange>) {}
+}
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 1fb646f..661a372 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -441,7 +441,10 @@ impl Explorer {
         };
         self.watching = Some(cx.spawn(async move |explorer, cx| {
             while let Some(changes) = watch.next().await {
-                let done = explorer.update(cx, |explorer, cx| explorer.changed(changes, cx));
+                let done = explorer.update(cx, |explorer, cx| match changes {
+                    Ok(changes) => explorer.changed(changes, cx),
+                    Err(err) => eprintln!("changes in the folder do not show: {err}"),
+                });
                 if done.is_err() {
                     break;
                 }
```

- [ ] **Step 5: Run them, confirm they pass**

```powershell
scripts/test-linux.ps1 -Distro xscode-p29 -Package backend -Filter each_folder
scripts/test-linux.ps1 -Distro xscode-p29 -Package backend
cargo test --locked -p backend --test watch
```

Expect: on Linux five `each_folder` tests pass, and then all tests. On Windows four pass, and `excluded_paths_are_not_reported` may fail, as on `main`.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(backend): folders are watched one by one on Linux"
```

---

### Task 3: Files through the agent

Each call of `Backend` gets a request, and the agent answers with its `LocalBackend`, on a thread that may block. `RemoteBackend` is the app's side: it connects when it is first used, on a tokio runtime that it is given, and its callers need not be in that runtime. The tests run both sides over a pipe in memory, on every system, and once with the real agent on Linux.

**Files:**
- Create: `crates/backend/src/remote/files.rs`, `crates/backend/src/remote/backend.rs`, `crates/backend/src/time.rs`
- Modify: `crates/backend/src/lib.rs`, `crates/backend/src/local.rs`, `crates/backend/src/remote.rs`, `crates/backend/src/watch.rs`, `crates/backend/src/protocol/client.rs`, `crates/agent/src/main.rs`, `crates/ui/src/explorer/operations.rs` (its test backend)
- Test: `crates/backend/tests/remote.rs`, `crates/agent/tests/connect.rs`, `crates/ui/src/files/tests.rs`

**Interfaces:**
- Consumes: Task 1's `wsl::name_in_app`; Task 2's `Changes`, `Watch::new`; P27's `Connection::{call, stream}`, `Service::{on_call, on_stream}`; P28's `ConnectError`.
- Produces: `backend::remote::serve_files(Service, Arc<dyn Backend>) -> Service`; `backend::RemoteBackend::new(tokio::runtime::Handle, fn(&Path) -> Option<String>, impl Fn() -> F) -> RemoteBackend`, where `F` gives `Result<Connection, ConnectError>`; `Backend::has_trash(&self, &Path) -> bool`; `FileError::NoConnection(String)`; `Connection::is_closed(&self) -> bool`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/agent/tests/connect.rs b/crates/agent/tests/connect.rs
index 0c3bda2..a798eaf 100644
--- a/crates/agent/tests/connect.rs
+++ b/crates/agent/tests/connect.rs
@@ -4,12 +4,15 @@
 
 use std::fs;
 use std::os::unix::fs::{MetadataExt, PermissionsExt};
-use std::path::PathBuf;
+use std::path::{Path, PathBuf};
+use std::sync::Arc;
 use std::time::{Duration, Instant};
 
 use backend::protocol::Connection;
 use backend::remote::{About, Agent, ConnectError, Host, connect};
+use backend::{Backend, ChangeKind, RemoteBackend, WriteOptions};
 use tempfile::TempDir;
+use tokio::runtime::Handle;
 
 struct System {
     home: TempDir,
@@ -201,3 +204,36 @@ async fn a_host_that_says_nothing_is_given_up() {
     assert_eq!(error, ConnectError::TimedOut);
     assert!(started.elapsed() < Duration::from_secs(20));
 }
+
+#[tokio::test]
+async fn it_has_the_files_of_its_system() {
+    let system = Arc::new(System::new());
+    let on = system.clone();
+    let path = |path: &Path| path.to_str().map(str::to_owned);
+    let files = RemoteBackend::new(Handle::current(), path, move || {
+        let on = on.clone();
+        async move { on.connect("1").await }
+    });
+    let root = fs::canonicalize(system.home.path()).unwrap();
+    let watch = files.watch(&root, &["**/.xscode-server/**".to_owned()]);
+    let watch = watch.unwrap();
+    let limit = Duration::from_secs(20);
+    let next = async || tokio::time::timeout(limit, watch.next()).await.unwrap();
+    // It is watched from here on.
+    next().await.unwrap().unwrap();
+
+    let file = root.join("a.txt");
+    let any = WriteOptions::default();
+    let stat = files.write(&file, b"text".to_vec(), any).await.unwrap();
+    assert_eq!(files.read(&file).await.unwrap().stat, stat);
+    assert_eq!(fs::read(&file).unwrap(), b"text");
+    loop {
+        let changes = next().await.unwrap().unwrap();
+        if changes
+            .iter()
+            .any(|c| c.path == file && c.kind == ChangeKind::Added)
+        {
+            break;
+        }
+    }
+}
diff --git a/crates/backend/src/time.rs b/crates/backend/src/time.rs
new file mode 100644
index 0000000..a06f358
--- /dev/null
+++ b/crates/backend/src/time.rs
@@ -0,0 +1,12 @@
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    #[test]
+    fn a_time_before_1970_comes_back_the_same() {
+        let day = Duration::from_secs(24 * 60 * 60);
+        for at in [UNIX_EPOCH - day, UNIX_EPOCH, UNIX_EPOCH + 20_000 * day] {
+            assert_eq!(time(nanoseconds(at)), at);
+        }
+    }
+}
diff --git a/crates/backend/tests/remote.rs b/crates/backend/tests/remote.rs
new file mode 100644
index 0000000..383941d
--- /dev/null
+++ b/crates/backend/tests/remote.rs
@@ -0,0 +1,291 @@
+//! The files of an agent, through a pipe in memory. The agent is on this machine, so its paths are
+//! those of this machine.
+
+use std::fs;
+use std::path::{Path, PathBuf};
+use std::sync::Arc;
+use std::sync::atomic::{AtomicUsize, Ordering};
+use std::time::Duration;
+
+use backend::protocol::{Connection, Service, serve};
+use backend::remote::{ConnectError, serve_files};
+use backend::{
+    Backend, ChangeKind, Expected, FileChange, FileError, LocalBackend, RemoteBackend, Watch,
+    WriteOptions,
+};
+use tempfile::{TempDir, tempdir};
+use tokio::runtime::Handle;
+use tokio::task::JoinHandle;
+use tokio::time::timeout;
+
+fn same_path(path: &Path) -> Option<String> {
+    path.to_str().map(str::to_owned)
+}
+
+/// An agent of its own for each connection. The task is the agent.
+async fn connect() -> (Connection, JoinHandle<()>) {
+    let (app, agent) = tokio::io::duplex(64 * 1024);
+    let agent = tokio::spawn(async move {
+        let service = serve_files(Service::new(), Arc::new(LocalBackend));
+        let (read, write) = tokio::io::split(agent);
+        let _ = serve(read, write, "agent 1", &service).await;
+    });
+    let (read, write) = tokio::io::split(app);
+    let connection = Connection::connect(read, write, "app 1").await.unwrap();
+    (connection, agent)
+}
+
+fn remote() -> RemoteBackend {
+    RemoteBackend::new(Handle::current(), same_path, || async {
+        Ok(connect().await.0)
+    })
+}
+
+async fn soon<T>(future: impl Future<Output = T>) -> T {
+    let limit = Duration::from_secs(20);
+    timeout(limit, future).await.expect("it takes too long")
+}
+
+fn write_options(expected: Expected) -> WriteOptions {
+    WriteOptions {
+        expected,
+        unlock: false,
+    }
+}
+
+#[tokio::test]
+async fn files_and_folders_are_as_on_this_machine() {
+    let (dir, remote) = (tempdir().unwrap(), remote());
+    let at = |name: &str| dir.path().join(name);
+    let any = WriteOptions::default();
+    let stat = soon(remote.write(&at("src/a é.rs"), b"fn a() {}".to_vec(), any)).await;
+    let content = soon(remote.read(&at("src/a é.rs"))).await.unwrap();
+    assert_eq!(content.bytes, b"fn a() {}");
+    assert_eq!(content.stat, stat.unwrap());
+
+    soon(remote.create_folder(&at("docs/deep"))).await.unwrap();
+    soon(remote.copy(&at("src"), &at("docs/src"), false))
+        .await
+        .unwrap();
+    soon(remote.rename(&at("docs/src/a é.rs"), &at("b.rs"), false))
+        .await
+        .unwrap();
+    soon(remote.delete(&at("src"), false)).await.unwrap();
+    assert_eq!(fs::read(at("b.rs")).unwrap(), b"fn a() {}");
+    assert!(!at("src").exists());
+
+    let mut listed = soon(remote.list(dir.path())).await.unwrap();
+    let mut local = LocalBackend.list(dir.path()).await.unwrap();
+    listed.sort_by(|a, b| a.name.cmp(&b.name));
+    local.sort_by(|a, b| a.name.cmp(&b.name));
+    assert_eq!(listed, local);
+    assert_eq!(listed.len(), 2);
+    let stat = soon(remote.stat(&at("docs"))).await;
+    assert_eq!(stat, LocalBackend.stat(&at("docs")).await);
+}
+
+#[tokio::test]
+async fn errors_come_through() {
+    let (dir, remote) = (tempdir().unwrap(), remote());
+    let file = dir.path().join("a.txt");
+    assert_eq!(soon(remote.read(&file)).await, Err(FileError::NotFound));
+    assert_eq!(
+        soon(remote.read(dir.path())).await,
+        Err(FileError::IsFolder)
+    );
+    fs::write(&file, "1").unwrap();
+    let missing = write_options(Expected::Missing);
+    let written = soon(remote.write(&file, b"2".to_vec(), missing)).await;
+    assert_eq!(written, Err(FileError::Exists));
+
+    let stat = soon(remote.read(&file)).await.unwrap().stat;
+    let later = stat.modified + Duration::from_secs(10);
+    fs::write(&file, "other").unwrap();
+    let open = fs::File::options().write(true).open(&file).unwrap();
+    open.set_modified(later).unwrap();
+    let same = write_options(Expected::Same(stat));
+    let written = soon(remote.write(&file, b"mine".to_vec(), same)).await;
+    assert_eq!(written, Err(FileError::Changed));
+    assert_eq!(fs::read(&file).unwrap(), b"other");
+}
+
+#[tokio::test]
+async fn a_large_file_goes_in_parts() {
+    let (dir, remote) = (tempdir().unwrap(), remote());
+    let file = dir.path().join("large");
+    let bytes: Vec<u8> = (0..3_000_001_u32).map(|i| (i % 251) as u8).collect();
+    let any = WriteOptions::default();
+    soon(remote.write(&file, bytes.clone(), any)).await.unwrap();
+    assert!(fs::read(&file).unwrap() == bytes);
+    // Another one does not get what was sent for the first.
+    soon(remote.write(&file, bytes[1..].to_vec(), any))
+        .await
+        .unwrap();
+    assert!(soon(remote.read(&file)).await.unwrap().bytes == bytes[1..]);
+}
+
+#[tokio::test]
+async fn there_is_no_recycle_bin() {
+    let (dir, remote) = (tempdir().unwrap(), remote());
+    let file = dir.path().join("a.txt");
+    fs::write(&file, "").unwrap();
+    assert!(!remote.has_trash(&file));
+    let deleted = soon(remote.delete(&file, true)).await;
+    assert!(matches!(deleted, Err(FileError::NoTrash(_))));
+    assert!(file.exists());
+}
+
+#[tokio::test]
+async fn many_calls_share_a_connection_and_its_error() {
+    let tries = Arc::new(AtomicUsize::new(0));
+    let count = tries.clone();
+    let remote = RemoteBackend::new(Handle::current(), same_path, move || {
+        let first = count.fetch_add(1, Ordering::Relaxed) == 0;
+        async move {
+            tokio::time::sleep(Duration::from_millis(50)).await;
+            if first {
+                return Err(ConnectError::Start("There is no such distro.".into()));
+            }
+            Ok(connect().await.0)
+        }
+    });
+    let dir = tempdir().unwrap();
+    let both = async { tokio::join!(remote.stat(dir.path()), remote.list(dir.path())) };
+    let (stat, list) = soon(both).await;
+    let expected = "The agent did not start. There is no such distro.";
+    assert_eq!(stat.unwrap_err().to_string(), expected);
+    assert_eq!(list.unwrap_err().to_string(), expected);
+    assert_eq!(tries.load(Ordering::Relaxed), 1);
+
+    // The next ones try again, together.
+    let both = async { tokio::join!(remote.stat(dir.path()), remote.list(dir.path())) };
+    let (stat, list) = soon(both).await;
+    assert!(stat.is_ok() && list.is_ok());
+    assert_eq!(tries.load(Ordering::Relaxed), 2);
+}
+
+#[tokio::test]
+async fn a_closed_connection_is_made_again() {
+    let agents = Arc::new(std::sync::Mutex::new(Vec::new()));
+    let started = agents.clone();
+    let remote = RemoteBackend::new(Handle::current(), same_path, move || {
+        let started = started.clone();
+        async move {
+            let (connection, agent) = connect().await;
+            started.lock().unwrap().push((connection.clone(), agent));
+            Ok(connection)
+        }
+    });
+    let dir = tempdir().unwrap();
+    soon(remote.stat(dir.path())).await.unwrap();
+    let watch = remote.watch(dir.path(), &[]).unwrap();
+    assert!(soon(watch.next()).await.unwrap().is_ok());
+
+    let (connection, agent) = agents.lock().unwrap().pop().unwrap();
+    agent.abort();
+    soon(connection.closed()).await;
+    // The watch says so, and ends.
+    assert!(soon(watch.next()).await.unwrap().is_err());
+    assert!(soon(watch.next()).await.is_none());
+    soon(remote.stat(dir.path())).await.unwrap();
+    assert_eq!(agents.lock().unwrap().len(), 1);
+}
+
+/// The changes until `done` says that they are all there.
+async fn changes(watch: &Watch, done: impl Fn(&[FileChange]) -> bool) -> Vec<FileChange> {
+    let mut all = Vec::new();
+    while !done(&all) {
+        all.extend(soon(watch.next()).await.unwrap().unwrap());
+    }
+    all
+}
+
+fn has(changes: &[FileChange], path: &Path, kind: ChangeKind) -> bool {
+    changes.iter().any(|c| c.path == path && c.kind == kind)
+}
+
+/// A folder whose path has no links in it, which the system would report another path for.
+fn folder() -> (TempDir, PathBuf) {
+    let dir = tempdir().unwrap();
+    let path = fs::canonicalize(dir.path()).unwrap();
+    let text = path.to_str().unwrap();
+    let path = PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text));
+    (dir, path)
+}
+
+#[tokio::test]
+async fn changes_come_from_the_agent() {
+    let ((_dir, root), remote) = (folder(), remote());
+    fs::create_dir(root.join("src")).unwrap();
+    let excludes = ["*.log".to_owned()];
+    let watch = remote.watch(&root, &excludes).unwrap();
+    // What changed before it was watched is not known.
+    let first = soon(watch.next()).await.unwrap().unwrap();
+    assert_eq!(first.len(), 1);
+    assert!(has(&first, &root, ChangeKind::Updated));
+
+    fs::write(root.join("a.log"), "").unwrap();
+    let file = root.join("src").join("a.rs");
+    fs::write(&file, "").unwrap();
+    let seen = changes(&watch, |seen| has(seen, &file, ChangeKind::Added)).await;
+    assert!(!seen.iter().any(|c| c.path.ends_with("a.log")), "{seen:?}");
+}
+
+#[tokio::test]
+async fn a_folder_that_cannot_be_watched_says_so() {
+    let ((_dir, root), remote) = (folder(), remote());
+    let watch = remote.watch(&root.join("missing"), &[]).unwrap();
+    assert!(soon(watch.next()).await.unwrap().is_err());
+    assert!(soon(watch.next()).await.is_none());
+}
+
+/// Waits as the app does: on a thread that tokio knows nothing of.
+fn wait<T>(future: impl Future<Output = T>) -> T {
+    struct Unpark(std::thread::Thread);
+    impl std::task::Wake for Unpark {
+        fn wake(self: Arc<Self>) {
+            self.0.unpark();
+        }
+    }
+    let waker = Arc::new(Unpark(std::thread::current())).into();
+    let mut context = std::task::Context::from_waker(&waker);
+    let mut future = std::pin::pin!(future);
+    let end = std::time::Instant::now() + Duration::from_secs(20);
+    loop {
+        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
+            return value;
+        }
+        let left = end.saturating_duration_since(std::time::Instant::now());
+        assert!(!left.is_zero(), "it takes too long");
+        std::thread::park_timeout(left);
+    }
+}
+
+#[test]
+fn the_caller_is_not_in_the_runtime() {
+    let mut runtime = tokio::runtime::Builder::new_current_thread();
+    let runtime = runtime.enable_all().build().unwrap();
+    let handle = runtime.handle().clone();
+    std::thread::spawn(move || runtime.block_on(std::future::pending::<()>()));
+    let connect = || async { Ok(connect().await.0) };
+    let remote = RemoteBackend::new(handle, same_path, connect);
+    let (_dir, root) = folder();
+    let watch = remote.watch(&root, &[]).unwrap();
+    assert!(wait(watch.next()).unwrap().is_ok());
+    let file = root.join("large");
+    let any = WriteOptions::default();
+    wait(remote.write(&file, vec![7; 1_000_000], any)).unwrap();
+    assert_eq!(wait(remote.read(&file)).unwrap().bytes.len(), 1_000_000);
+    assert_eq!(wait(remote.list(&root)).unwrap().len(), 1);
+    // A write that is given up halfway.
+    let mut write = remote.write(&file, vec![8; 1_000_000], any);
+    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
+    for _ in 0..20 {
+        if write.as_mut().poll(&mut context).is_ready() {
+            break;
+        }
+        std::thread::sleep(Duration::from_millis(1));
+    }
+    drop(write);
+    wait(remote.stat(&root)).unwrap();
+}
diff --git a/crates/ui/src/explorer/operations.rs b/crates/ui/src/explorer/operations.rs
index f2bd999..2aa4309 100644
--- a/crates/ui/src/explorer/operations.rs
+++ b/crates/ui/src/explorer/operations.rs
@@ -559,6 +559,10 @@ pub(crate) mod tests {
             LocalBackend.delete(path, false)
         }
 
+        fn has_trash(&self, _: &Path) -> bool {
+            true
+        }
+
         fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
             LocalBackend.watch(root, excludes)
         }
diff --git a/crates/ui/src/files/tests.rs b/crates/ui/src/files/tests.rs
index 6b85a85..b36ae44 100644
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -540,6 +540,10 @@ impl Backend for FullDisk {
         LocalBackend.delete(path, to_trash)
     }
 
+    fn has_trash(&self, path: &Path) -> bool {
+        LocalBackend.has_trash(path)
+    }
+
     fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
         LocalBackend.watch(root, excludes)
     }
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test --locked -p backend --test remote
```

Expect: `unresolved import `backend::RemoteBackend`` and `backend::remote::serve_files`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/agent/src/main.rs b/crates/agent/src/main.rs
index 5363589..5931946 100644
--- a/crates/agent/src/main.rs
+++ b/crates/agent/src/main.rs
@@ -2,8 +2,11 @@
 //! it with `--stdio` and talks to it over its standard input and output, so nothing else may be
 //! printed there.
 
+use std::sync::Arc;
+
+use backend::LocalBackend;
 use backend::protocol::{ProtocolError, Service, serve};
-use backend::remote::{About, AboutReply};
+use backend::remote::{About, AboutReply, serve_files};
 
 const VERSION: &str = env!("CARGO_PKG_VERSION");
 
@@ -18,7 +21,8 @@ fn banner() -> String {
 }
 
 fn service() -> Service {
-    Service::new().on_call(|_: About| async {
+    let service = serve_files(Service::new(), Arc::new(LocalBackend));
+    service.on_call(|_: About| async {
         let program = std::env::current_exe().map_err(|err| err.to_string())?;
         Ok(AboutReply {
             system: system(),
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index 9492916..306ca7c 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -6,6 +6,7 @@
 mod local;
 pub mod protocol;
 pub mod remote;
+mod time;
 mod watch;
 pub mod wsl;
 
@@ -13,7 +14,10 @@ use std::path::{Component, Path, PathBuf};
 use std::pin::Pin;
 use std::time::SystemTime;
 
+use serde::{Deserialize, Serialize};
+
 pub use local::LocalBackend;
+pub use remote::RemoteBackend;
 pub use watch::{ChangeKind, Changes, FileChange, Watch, coalesce};
 
 /// The answer to a call. Dropping it before it is polled cancels the call.
@@ -48,6 +52,9 @@ pub trait Backend: Send + Sync {
     /// otherwise. A recycle bin that fails gives [`FileError::NoTrash`].
     fn delete(&self, path: &Path, to_trash: bool) -> Reply<()>;
 
+    /// Whether what is at `path` can go to the recycle bin.
+    fn has_trash(&self, path: &Path) -> bool;
+
     /// Starts watching a folder and everything in it. The changes come in batches, at most
     /// [`watch::BATCH_DELAY`] after the first change of each. Paths that match one of `excludes`,
     /// VS Code's `files.watcherExclude` glob patterns relative to `root`, are left out. Dropping the
@@ -56,10 +63,11 @@ pub trait Backend: Send + Sync {
 }
 
 /// What is at a path.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
 pub struct Stat {
     /// A folder, or a link to one.
     pub is_folder: bool,
+    #[serde(with = "time")]
     pub modified: SystemTime,
     pub size: u64,
 }
@@ -99,18 +107,20 @@ pub fn relative(parent: &Path, child: &Path) -> Option<PathBuf> {
 }
 
 /// A file or folder in a folder.
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct DirEntry {
     pub name: String,
     /// A folder, or a link to one.
     pub is_folder: bool,
     /// When it last changed, for `explorer.sortOrder` `modified`. `None` when that is not known.
+    #[serde(with = "time::option")]
     pub modified: Option<SystemTime>,
 }
 
 /// Tells two versions of a file apart.
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
 pub struct FileStat {
+    #[serde(with = "time")]
     pub modified: SystemTime,
     pub size: u64,
 }
@@ -122,7 +132,7 @@ pub struct FileContent {
 }
 
 /// What a write may replace.
-#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
 pub enum Expected {
     /// Whatever is there.
     #[default]
@@ -134,14 +144,14 @@ pub enum Expected {
     Same(FileStat),
 }
 
-#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
 pub struct WriteOptions {
     pub expected: Expected,
     /// Make a read-only file writable.
     pub unlock: bool,
 }
 
-#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
+#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
 pub enum FileError {
     #[error("The file does not exist.")]
     NotFound,
@@ -167,6 +177,9 @@ pub enum FileError {
     /// The system watches as many folders as it may. The folders after that are not watched.
     #[error("The system has reached its limit of folders to watch.")]
     WatchLimit,
+    /// There is no connection to the system that has the file, and why.
+    #[error("{0}")]
+    NoConnection(String),
     /// Anything else, in the words of the system.
     #[error("{0}")]
     Other(String),
diff --git a/crates/backend/src/local.rs b/crates/backend/src/local.rs
index 47f9198..03f536c 100644
--- a/crates/backend/src/local.rs
+++ b/crates/backend/src/local.rs
@@ -70,6 +70,10 @@ impl Backend for LocalBackend {
         Box::pin(async move { delete(&path, to_trash) })
     }
 
+    fn has_trash(&self, _: &Path) -> bool {
+        true
+    }
+
     fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
         Watch::local(root, excludes)
     }
diff --git a/crates/backend/src/protocol/client.rs b/crates/backend/src/protocol/client.rs
index c968f96..2d50cd6 100644
--- a/crates/backend/src/protocol/client.rs
+++ b/crates/backend/src/protocol/client.rs
@@ -83,6 +83,11 @@ impl Connection {
         &self.agent
     }
 
+    /// Whether it is closed: every request then fails.
+    pub fn is_closed(&self) -> bool {
+        self.link.waiting.closed.borrow().is_some()
+    }
+
     /// Sends a request now, and gives its reply. Dropping the future cancels the request.
     pub fn call<T: Request>(
         &self,
diff --git a/crates/backend/src/remote.rs b/crates/backend/src/remote.rs
index a808235..ac11ea9 100644
--- a/crates/backend/src/remote.rs
+++ b/crates/backend/src/remote.rs
@@ -6,6 +6,9 @@
 //! installed at `~/.xscode-server/<id>/agent`, so an app never meets the agent of another build.
 //! An upgrade is an agent with an id that is not there yet, and it removes the ones before it.
 
+mod backend;
+mod files;
+
 use std::process::Stdio;
 use std::sync::{Arc, Mutex};
 use std::time::Duration;
@@ -18,6 +21,9 @@ use tokio::time::timeout;
 
 use crate::protocol::{Connection, ProtocolError, Request, plain_text};
 
+pub use backend::RemoteBackend;
+pub use files::serve_files;
+
 /// How long a step may take. A distro that is not running starts first, which takes seconds.
 const LIMIT: Duration = Duration::from_secs(60);
 
diff --git a/crates/backend/src/remote/backend.rs b/crates/backend/src/remote/backend.rs
new file mode 100644
index 0000000..4c369bc
--- /dev/null
+++ b/crates/backend/src/remote/backend.rs
@@ -0,0 +1,329 @@
+//! Files on another system, through the agent there.
+
+use std::path::{Path, PathBuf};
+use std::pin::Pin;
+use std::sync::Arc;
+use std::sync::atomic::{AtomicU64, Ordering};
+
+use tokio::runtime::Handle;
+use tokio::sync::Mutex;
+use tokio::task::JoinHandle;
+
+use super::ConnectError;
+use super::files::{
+    Content, Copy, CreateFolder, Delete, Forget, List, PART, Read, Rename, StatPath, Upload,
+    WatchFolder, Write,
+};
+use crate::protocol::{CallError, Connection, Request};
+use crate::watch::Changes;
+use crate::wsl::name_in_app;
+use crate::{
+    Backend, DirEntry, FileChange, FileContent, FileError, FileStat, Reply, Stat, Watch,
+    WriteOptions,
+};
+
+type Connecting = Pin<Box<dyn Future<Output = Result<Connection, ConnectError>> + Send>>;
+
+/// The files that an agent has. It is connected to when something is asked of it for the first
+/// time, and again after the connection was closed. A clone is the same.
+#[derive(Clone)]
+pub struct RemoteBackend(Arc<Remote>);
+
+struct Remote {
+    runtime: Handle,
+    path: fn(&Path) -> Option<String>,
+    connect: Box<dyn Fn() -> Connecting + Send + Sync>,
+    link: Mutex<Link>,
+    /// How often connecting has failed.
+    failures: AtomicU64,
+    uploads: AtomicU64,
+}
+
+#[derive(Default)]
+struct Link {
+    connection: Option<Connection>,
+    /// Why there is none, after the last try.
+    error: Option<ConnectError>,
+}
+
+impl RemoteBackend {
+    /// `connect` runs on `runtime`, which has to run as long as this is used. `path` gives the path
+    /// that the other system has for one of the app.
+    pub fn new<F>(
+        runtime: Handle,
+        path: fn(&Path) -> Option<String>,
+        connect: impl Fn() -> F + Send + Sync + 'static,
+    ) -> Self
+    where
+        F: Future<Output = Result<Connection, ConnectError>> + Send + 'static,
+    {
+        RemoteBackend(Arc::new(Remote {
+            runtime,
+            path,
+            connect: Box::new(move || Box::pin(connect())),
+            link: Mutex::default(),
+            failures: AtomicU64::new(0),
+            uploads: AtomicU64::new(0),
+        }))
+    }
+
+    fn path(&self, path: &Path) -> Result<String, FileError> {
+        (self.0.path)(path)
+            .ok_or_else(|| FileError::Other(format!("{} is not on that system.", path.display())))
+    }
+
+    /// Asks once there is a connection. `request` is made from the path in the other system.
+    fn ask<T: Request<Error = FileError>>(&self, request: Result<T, FileError>) -> Reply<T::Reply> {
+        let remote = self.0.clone();
+        Box::pin(async move {
+            let request = request?;
+            let connection = remote.connection().await?;
+            connection.call(&request).await.map_err(file_error)
+        })
+    }
+}
+
+impl Remote {
+    async fn connection(self: &Arc<Self>) -> Result<Connection, FileError> {
+        // The caller is not in the runtime, and may go before there is a connection. The next one
+        // then finds it.
+        let remote = self.clone();
+        let failures = self.failures.load(Ordering::Relaxed);
+        let connecting = self
+            .runtime
+            .spawn(async move { remote.link(failures).await });
+        let connected = connecting.await;
+        let connected = connected.map_err(|error| FileError::NoConnection(error.to_string()))?;
+        connected.map_err(|error| FileError::NoConnection(error.to_string()))
+    }
+
+    /// Connects, unless there is a connection. Those who waited while it failed, when `failures`
+    /// were behind them, get the same error, and do not each try again.
+    async fn link(&self, failures: u64) -> Result<Connection, ConnectError> {
+        let mut link = self.link.lock().await;
+        if let Some(connection) = link.connection.as_ref().filter(|it| !it.is_closed()) {
+            return Ok(connection.clone());
+        }
+        if self.failures.load(Ordering::Relaxed) != failures
+            && let Some(error) = &link.error
+        {
+            return Err(error.clone());
+        }
+        let connected = (self.connect)().await;
+        *link = match &connected {
+            Ok(connection) => Link {
+                connection: Some(connection.clone()),
+                error: None,
+            },
+            Err(error) => {
+                self.failures.fetch_add(1, Ordering::Relaxed);
+                Link {
+                    connection: None,
+                    error: Some(error.clone()),
+                }
+            }
+        };
+        connected
+    }
+}
+
+fn file_error(error: CallError<FileError>) -> FileError {
+    match error {
+        CallError::Failed(error) => error,
+        CallError::Closed(_) => FileError::NoConnection(error.to_string()),
+        CallError::Fault(_) => FileError::Other(error.to_string()),
+    }
+}
+
+/// Parts that the agent keeps for a write. Dropped before that, they go.
+struct Parts<'a> {
+    remote: &'a Remote,
+    connection: &'a Connection,
+    upload: u64,
+    done: bool,
+}
+
+impl Drop for Parts<'_> {
+    fn drop(&mut self) {
+        if !self.done {
+            let forget = self.connection.call(&Forget {
+                upload: self.upload,
+            });
+            self.remote.runtime.spawn(forget);
+        }
+    }
+}
+
+async fn write(
+    remote: Arc<Remote>,
+    path: String,
+    bytes: Vec<u8>,
+    options: WriteOptions,
+) -> Result<FileStat, FileError> {
+    let connection = remote.connection().await?;
+    let mut parts = None;
+    let content = if bytes.len() <= PART {
+        Content::Whole(bytes)
+    } else {
+        let upload = remote.uploads.fetch_add(1, Ordering::Relaxed);
+        parts = Some(Parts {
+            remote: &remote,
+            connection: &connection,
+            upload,
+            done: false,
+        });
+        for part in bytes.chunks(PART) {
+            let part = part.to_vec();
+            let sent = connection.call(&Upload { upload, part }).await;
+            sent.map_err(file_error)?;
+        }
+        Content::Uploaded(upload, bytes.len())
+    };
+    let write = Write {
+        path,
+        content,
+        options,
+    };
+    let written = connection.call(&write).await;
+    if let Some(parts) = &mut parts {
+        parts.done = true;
+    }
+    written.map_err(|error| match error {
+        // It may have been written, or a part of it.
+        CallError::Closed(_) => FileError::Incomplete(error.to_string()),
+        error => file_error(error),
+    })
+}
+
+async fn read(remote: Arc<Remote>, path: String) -> Result<FileContent, FileError> {
+    let connection = remote.connection().await?;
+    let mut parts = connection.stream(&Read { path });
+    let mut bytes = Vec::new();
+    while let Some(part) = parts.next().await {
+        bytes.extend(part);
+    }
+    let stat = parts.finish().await.map_err(file_error)?;
+    Ok(FileContent { bytes, stat })
+}
+
+/// Passes on the changes in `root` until the connection is closed.
+async fn follow(
+    remote: Arc<Remote>,
+    root: PathBuf,
+    request: WatchFolder,
+    sender: &flume::Sender<Changes>,
+) -> Result<(), FileError> {
+    let connection = remote.connection().await?;
+    let mut batches = connection.stream(&request);
+    // The changes themselves do not keep the connection open.
+    drop(connection);
+    while let Some(changes) = batches.next().await {
+        let changes = changes.map(|changes| {
+            let changes = changes.into_iter().map(|change| FileChange {
+                path: below(&root, &change.path),
+                kind: change.kind,
+            });
+            changes.collect()
+        });
+        if sender.send(changes).is_err() {
+            return Ok(());
+        }
+    }
+    batches.finish().await.map_err(file_error)
+}
+
+/// The path of the app for one that is `rest` below `root`.
+fn below(root: &Path, rest: &str) -> PathBuf {
+    let mut path = root.to_owned();
+    for part in rest.split('/').filter(|part| !part.is_empty()) {
+        path.push(name_in_app(part));
+    }
+    path
+}
+
+struct StopOnDrop(JoinHandle<()>);
+
+impl Drop for StopOnDrop {
+    fn drop(&mut self) {
+        self.0.abort();
+    }
+}
+
+impl Backend for RemoteBackend {
+    fn read(&self, path: &Path) -> Reply<FileContent> {
+        let (remote, path) = (self.0.clone(), self.path(path));
+        Box::pin(async move { read(remote, path?).await })
+    }
+
+    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
+        let (remote, path) = (self.0.clone(), self.path(path));
+        Box::pin(async move { write(remote, path?, bytes, options).await })
+    }
+
+    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
+        let listed = self.ask(self.path(path).map(|path| List { path }));
+        Box::pin(async move {
+            let mut entries = listed.await?;
+            for entry in &mut entries {
+                entry.name = name_in_app(&entry.name);
+            }
+            Ok(entries)
+        })
+    }
+
+    fn stat(&self, path: &Path) -> Reply<Stat> {
+        self.ask(self.path(path).map(|path| StatPath { path }))
+    }
+
+    fn create_folder(&self, path: &Path) -> Reply<()> {
+        self.ask(self.path(path).map(|path| CreateFolder { path }))
+    }
+
+    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        let paths = self.path(from).and_then(|from| Ok((from, self.path(to)?)));
+        self.ask(paths.map(|(from, to)| Rename {
+            from,
+            to,
+            overwrite,
+        }))
+    }
+
+    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        let paths = self.path(from).and_then(|from| Ok((from, self.path(to)?)));
+        self.ask(paths.map(|(from, to)| Copy {
+            from,
+            to,
+            overwrite,
+        }))
+    }
+
+    /// There is no recycle bin on the other side, as in VS Code.
+    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
+        if to_trash {
+            let error = FileError::NoTrash("There is no recycle bin on that system.".into());
+            return Box::pin(async { Err(error) });
+        }
+        self.ask(self.path(path).map(|path| Delete { path }))
+    }
+
+    fn has_trash(&self, _: &Path) -> bool {
+        false
+    }
+
+    /// The first changes come when the folder is watched, which is after this returns. An error
+    /// comes in their place.
+    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
+        let request = WatchFolder {
+            path: self.path(root)?,
+            excludes: excludes.to_vec(),
+        };
+        let (remote, root) = (self.0.clone(), root.to_owned());
+        let (sender, changes) = flume::unbounded();
+        let task = self.0.runtime.spawn(async move {
+            if let Err(error) = follow(remote, root, request, &sender).await {
+                let _ = sender.send(Err(error));
+            }
+        });
+        Ok(Watch::new(changes, StopOnDrop(task)))
+    }
+}
diff --git a/crates/backend/src/remote/files.rs b/crates/backend/src/remote/files.rs
new file mode 100644
index 0000000..c017432
--- /dev/null
+++ b/crates/backend/src/remote/files.rs
@@ -0,0 +1,219 @@
+//! What the app asks the agent about files, and how the agent answers: with a [`Backend`] of its own,
+//! which is a [`crate::LocalBackend`]. Paths go as text, with `/` between their parts. A name that is
+//! not Unicode does not get through whole, as in VS Code: it shows, and it cannot be opened.
+//!
+//! What can be large goes in parts, so that a small request never waits long for a large one.
+
+use std::collections::HashMap;
+use std::path::PathBuf;
+use std::sync::{Arc, Mutex, PoisonError};
+
+use serde::{Deserialize, Serialize};
+use tokio::runtime::Handle;
+use tokio::task::spawn_blocking;
+
+use crate::protocol::{Items, Request, Service, StreamRequest};
+use crate::{
+    Backend, ChangeKind, DirEntry, FileError, FileStat, Reply, Stat, WriteOptions, relative,
+};
+
+/// How much of a file goes in one frame.
+pub(crate) const PART: usize = 256 * 1024;
+
+/// A request with one reply, which can fail as a [`Backend`] does.
+macro_rules! request {
+    ($(#[$doc:meta])* $method:literal $name:ident { $($field:ident: $type:ty),* } -> $reply:ty) => {
+        $(#[$doc])*
+        #[derive(Debug, Clone, Serialize, Deserialize)]
+        pub(crate) struct $name {
+            $(pub $field: $type),*
+        }
+
+        impl Request for $name {
+            const METHOD: &'static str = $method;
+            type Reply = $reply;
+            type Error = FileError;
+        }
+    };
+}
+
+request!("files/stat" StatPath { path: String } -> Stat);
+request!("files/list" List { path: String } -> Vec<DirEntry>);
+request!(
+    /// Its items are the content, in parts.
+    "files/read" Read { path: String } -> FileStat
+);
+request!(
+    /// A part of the content of a [`Write`] that comes later.
+    "files/upload" Upload { upload: u64, part: Vec<u8> } -> ()
+);
+request!(
+    /// The [`Write`] does not come.
+    "files/forget" Forget { upload: u64 } -> ()
+);
+request!("files/write" Write { path: String, content: Content, options: WriteOptions } -> FileStat);
+request!("files/create-folder" CreateFolder { path: String } -> ());
+request!("files/rename" Rename { from: String, to: String, overwrite: bool } -> ());
+request!("files/copy" Copy { from: String, to: String, overwrite: bool } -> ());
+request!("files/delete" Delete { path: String } -> ());
+request!(
+    /// Goes on until it is cancelled. Its first item is there once the folder is watched, and says
+    /// that all of it may have changed: the app may have read it before that.
+    "files/watch" WatchFolder { path: String, excludes: Vec<String> } -> ()
+);
+
+#[derive(Debug, Clone, Serialize, Deserialize)]
+pub(crate) enum Content {
+    Whole(Vec<u8>),
+    /// What was sent with [`Upload`], and its size.
+    Uploaded(u64, usize),
+}
+
+/// A change, with its path relative to the folder that is watched.
+#[derive(Debug, Clone, Serialize, Deserialize)]
+pub(crate) struct Change {
+    pub path: String,
+    pub kind: ChangeKind,
+}
+
+impl StreamRequest for Read {
+    type Item = Vec<u8>;
+}
+
+impl StreamRequest for WatchFolder {
+    /// An error says what is not watched. The rest still is.
+    type Item = Result<Vec<Change>, FileError>;
+}
+
+type Uploads = Arc<Mutex<HashMap<u64, Vec<u8>>>>;
+
+/// Adds the answers to the requests about files.
+pub fn serve_files(service: Service, backend: Arc<dyn Backend>) -> Service {
+    /// Handles a request with a call of the backend.
+    macro_rules! on {
+        ($service:expr, $request:ident, |$backend:ident, $asked:ident| $call:expr) => {{
+            let backend = backend.clone();
+            $service.on_call(move |$asked: $request| {
+                let $backend = backend.clone();
+                work(move || $call)
+            })
+        }};
+    }
+    let service = on!(service, StatPath, |backend, asked| backend
+        .stat(asked.path.as_ref()));
+    let service = on!(service, List, |backend, asked| backend
+        .list(asked.path.as_ref()));
+    let service = on!(service, CreateFolder, |backend, asked| backend
+        .create_folder(asked.path.as_ref()));
+    let service = on!(service, Rename, |backend, asked| backend.rename(
+        asked.from.as_ref(),
+        asked.to.as_ref(),
+        asked.overwrite
+    ));
+    let service = on!(service, Copy, |backend, asked| backend.copy(
+        asked.from.as_ref(),
+        asked.to.as_ref(),
+        asked.overwrite
+    ));
+    let service = on!(service, Delete, |backend, asked| backend
+        .delete(asked.path.as_ref(), false));
+
+    let uploads = Uploads::default();
+    let (parts, forgotten) = (uploads.clone(), uploads.clone());
+    let (reads, writes) = (backend.clone(), backend.clone());
+    service
+        .on_stream(move |asked: Read, items| read(reads.clone(), asked, items))
+        .on_call(move |asked: Upload| {
+            let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
+            parts.entry(asked.upload).or_default().extend(asked.part);
+            async { Ok(()) }
+        })
+        .on_call(move |asked: Forget| {
+            let mut uploads = forgotten.lock().unwrap_or_else(PoisonError::into_inner);
+            uploads.remove(&asked.upload);
+            async { Ok(()) }
+        })
+        .on_call(move |asked: Write| write(writes.clone(), uploads.clone(), asked))
+        .on_stream(move |asked: WatchFolder, items| watch(backend.clone(), asked, items))
+}
+
+/// Does what a [`crate::LocalBackend`] does on the thread that polls it, on a thread that may
+/// block. It is finished also when the request is cancelled, so no file is left half written.
+async fn work<T: Send + 'static>(
+    call: impl FnOnce() -> Reply<T> + Send + 'static,
+) -> Result<T, FileError> {
+    let done = spawn_blocking(move || Handle::current().block_on(call())).await;
+    done.unwrap_or_else(|error| Err(FileError::Other(error.to_string())))
+}
+
+async fn read(
+    backend: Arc<dyn Backend>,
+    asked: Read,
+    items: Items<Vec<u8>>,
+) -> Result<FileStat, FileError> {
+    let content = work(move || backend.read(asked.path.as_ref())).await?;
+    for part in content.bytes.chunks(PART) {
+        if items.send(&part.to_vec()).await.is_err() {
+            break;
+        }
+    }
+    Ok(content.stat)
+}
+
+async fn write(
+    backend: Arc<dyn Backend>,
+    uploads: Uploads,
+    asked: Write,
+) -> Result<FileStat, FileError> {
+    let bytes = match asked.content {
+        Content::Whole(bytes) => bytes,
+        Content::Uploaded(upload, size) => {
+            let mut uploads = uploads.lock().unwrap_or_else(PoisonError::into_inner);
+            let bytes = uploads.remove(&upload).unwrap_or_default();
+            if bytes.len() != size {
+                return Err(FileError::Other("Only a part of it arrived.".into()));
+            }
+            bytes
+        }
+    };
+    work(move || backend.write(asked.path.as_ref(), bytes, asked.options)).await
+}
+
+async fn watch(
+    backend: Arc<dyn Backend>,
+    asked: WatchFolder,
+    items: Items<Result<Vec<Change>, FileError>>,
+) -> Result<(), FileError> {
+    let root = PathBuf::from(asked.path);
+    let folder = root.clone();
+    let watch = work(move || {
+        let watch = backend.watch(&folder, &asked.excludes);
+        Box::pin(async move { watch })
+    })
+    .await?;
+    let all = Change {
+        path: String::new(),
+        kind: ChangeKind::Updated,
+    };
+    if items.send(&Ok(vec![all])).await.is_err() {
+        return Ok(());
+    }
+    while let Some(changes) = watch.next().await {
+        let changes = changes.map(|changes| {
+            let changes = changes.into_iter().filter_map(|change| {
+                let path = relative(&root, &change.path)?;
+                Some(Change {
+                    path: path
+                        .to_string_lossy()
+                        .replace(std::path::MAIN_SEPARATOR, "/"),
+                    kind: change.kind,
+                })
+            });
+            changes.collect()
+        });
+        if items.send(&changes).await.is_err() {
+            break;
+        }
+    }
+    Ok(())
+}
diff --git a/crates/backend/src/time.rs b/crates/backend/src/time.rs
index a06f358..eda4b80 100644
--- a/crates/backend/src/time.rs
+++ b/crates/backend/src/time.rs
@@ -1,3 +1,51 @@
+//! A time as the agent sends it: the nanoseconds since 1970, or before it as a number below zero,
+//! which serde has no form for and which a file can have.
+
+use std::time::{Duration, SystemTime, UNIX_EPOCH};
+
+use serde::{Deserialize, Deserializer, Serialize, Serializer};
+
+/// From 1677 to 2262. A time outside of that is the nearest one in it.
+fn nanoseconds(time: SystemTime) -> i64 {
+    match time.duration_since(UNIX_EPOCH) {
+        Ok(since) => i64::try_from(since.as_nanos()).unwrap_or(i64::MAX),
+        Err(before) => {
+            i64::try_from(before.duration().as_nanos()).map_or(i64::MIN, |nanoseconds| -nanoseconds)
+        }
+    }
+}
+
+/// Windows keeps 100 nanoseconds at a time, and drops the rest.
+fn time(nanoseconds: i64) -> SystemTime {
+    let duration = Duration::from_nanos(nanoseconds.unsigned_abs());
+    let time = if nanoseconds < 0 {
+        UNIX_EPOCH.checked_sub(duration)
+    } else {
+        UNIX_EPOCH.checked_add(duration)
+    };
+    time.unwrap_or(UNIX_EPOCH)
+}
+
+pub fn serialize<S: Serializer>(time: &SystemTime, to: S) -> Result<S::Ok, S::Error> {
+    nanoseconds(*time).serialize(to)
+}
+
+pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<SystemTime, D::Error> {
+    i64::deserialize(from).map(time)
+}
+
+pub mod option {
+    use super::*;
+
+    pub fn serialize<S: Serializer>(time: &Option<SystemTime>, to: S) -> Result<S::Ok, S::Error> {
+        time.map(nanoseconds).serialize(to)
+    }
+
+    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<SystemTime>, D::Error> {
+        Ok(Option::deserialize(from)?.map(time))
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/backend/src/watch.rs b/crates/backend/src/watch.rs
index 0bc360f..e0a525f 100644
--- a/crates/backend/src/watch.rs
+++ b/crates/backend/src/watch.rs
@@ -13,6 +13,7 @@ use std::time::{Duration, Instant};
 use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
 use notify::event::{EventKind, ModifyKind, RenameMode};
 use notify::{ErrorKind, EventKindMask, RecommendedWatcher, Watcher};
+use serde::{Deserialize, Serialize};
 
 #[cfg_attr(target_os = "linux", path = "watch/each_folder.rs")]
 #[cfg_attr(not(target_os = "linux"), path = "watch/whole_tree.rs")]
@@ -25,7 +26,7 @@ use crate::{FileError, relative};
 /// `FILE_CHANGES_HANDLER_DELAY`: how long changes are gathered before they are sent.
 pub const BATCH_DELAY: Duration = Duration::from_millis(75);
 
-#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
 pub enum ChangeKind {
     Added,
     /// The content changed. For a folder: anything in it may have changed, as after the system
```

- [ ] **Step 4: Run them, confirm they pass**

```powershell
cargo test --locked -p backend --test remote --test protocol --lib
scripts/test-linux.ps1 -Distro xscode-p29 -Package backend
scripts/test-linux.ps1 -Distro xscode-p29 -Package agent
```

Expect: all pass. On Linux, `connect` has 12 tests, with `it_has_the_files_of_its_system`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(backend): files through the agent"
```

---

### Task 4: A path says where a file is

`Places` is the backend that the window gets. It holds a `LocalBackend` and one `RemoteBackend` per distro, made when a path there is first used. The app gives it a runtime that does not exist until then, so local work costs nothing more. `--check-wsl` uses files through it.

**Files:**
- Create: `crates/backend/src/places.rs`
- Modify: `crates/backend/src/lib.rs`, `crates/app/Cargo.toml`, `crates/app/src/agent.rs`, `crates/app/src/main.rs`
- Test: `crates/backend/tests/remote.rs`, `crates/app/src/main.rs`

**Interfaces:**
- Consumes: Task 1's `WslPath::parse`, `linux_path`; Task 3's `RemoteBackend::new`; P28's `Host::wsl`, `connect`, `AGENT`.
- Produces: `backend::Places::new(impl Fn(&str) -> Arc<dyn Backend> + Send + Sync + 'static) -> Places`, a `Backend`; in the app `agent::places() -> Places` and `is_folder(&Path) -> bool`; `app --check-wsl <distro>` prints a second line, `files work: …`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/app/src/main.rs b/crates/app/src/main.rs
index d1596a3..23e5a76 100644
--- a/crates/app/src/main.rs
+++ b/crates/app/src/main.rs
@@ -95,6 +95,25 @@ mod tests {
         assert_eq!(args.file, None);
     }
 
+    #[test]
+    #[cfg(windows)]
+    fn a_path_in_a_distro_is_guessed_from_its_name() {
+        let guess = |path: &str| is_folder(&absolute(path.into()).unwrap());
+        for folder in [
+            "",
+            r"\",
+            r"\home\me\project",
+            r"\home\me\.config\",
+            r"\home\me/a.b/",
+        ] {
+            let path = format!(r"\\wsl.localhost\no-such-distro{folder}");
+            assert!(guess(&path), "{path}");
+        }
+        assert!(!guess(r"\\wsl.localhost\no-such-distro\home\me\main.rs"));
+        assert!(guess(env!("CARGO_MANIFEST_DIR")));
+        assert!(!guess(concat!(env!("CARGO_MANIFEST_DIR"), r"\Cargo.toml")));
+    }
+
     #[test]
     fn unknown_flags_are_not_files() {
         assert_eq!(parse(&["--wait"]).file, None);
diff --git a/crates/backend/tests/remote.rs b/crates/backend/tests/remote.rs
index 383941d..a9dd762 100644
--- a/crates/backend/tests/remote.rs
+++ b/crates/backend/tests/remote.rs
@@ -239,6 +239,85 @@ async fn a_folder_that_cannot_be_watched_says_so() {
     assert!(soon(watch.next()).await.is_none());
 }
 
+/// A path in a distro that is a temporary folder.
+#[cfg(windows)]
+mod places {
+    use backend::{Places, wsl};
+
+    use super::*;
+
+    fn in_temp(path: &Path) -> Option<String> {
+        let path = wsl::WslPath::parse(path)?;
+        let folder = std::env::temp_dir().join(path.distro);
+        Some(format!("{}{}", folder.to_str()?, path.path))
+    }
+
+    fn places() -> (Places, Arc<AtomicUsize>) {
+        let (runtime, made) = (Handle::current(), Arc::new(AtomicUsize::new(0)));
+        let count = made.clone();
+        let places = Places::new(move |_| {
+            count.fetch_add(1, Ordering::Relaxed);
+            let connect = || async { Ok(connect().await.0) };
+            Arc::new(RemoteBackend::new(runtime.clone(), in_temp, connect))
+        });
+        (places, made)
+    }
+
+    /// The folder in the distro, as the app writes it.
+    fn distro(dir: &TempDir) -> PathBuf {
+        let name = dir.path().file_name().unwrap().to_str().unwrap();
+        PathBuf::from(format!(r"\\wsl.localhost\{name}"))
+    }
+
+    #[tokio::test]
+    async fn a_path_says_where_a_file_is() {
+        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
+        let (places, made) = places();
+        fs::write(here.path().join("a"), "here").unwrap();
+        fs::write(there.path().join("a"), "there").unwrap();
+        let read = async |path: PathBuf| soon(places.read(&path)).await.unwrap().bytes;
+        assert_eq!(read(here.path().join("a")).await, b"here");
+        assert_eq!(made.load(Ordering::Relaxed), 0);
+        assert_eq!(read(distro(&there).join("a")).await, b"there");
+        let upper = distro(&there).to_str().unwrap().to_uppercase();
+        assert_eq!(read(PathBuf::from(upper).join("a")).await, b"there");
+        assert_eq!(made.load(Ordering::Relaxed), 1);
+        assert!(places.has_trash(here.path()) && !places.has_trash(&distro(&there)));
+    }
+
+    #[tokio::test]
+    async fn folders_go_from_one_place_to_the_other() {
+        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
+        let places = places().0;
+        fs::create_dir_all(here.path().join("src/deep")).unwrap();
+        fs::write(here.path().join("src/deep/a.rs"), "a").unwrap();
+        fs::write(here.path().join("src/b.rs"), "b").unwrap();
+        let (from, to) = (here.path().join("src"), distro(&there).join("src"));
+        soon(places.copy(&from, &to, false)).await.unwrap();
+        assert_eq!(fs::read(there.path().join("src/deep/a.rs")).unwrap(), b"a");
+        assert!(from.join("b.rs").exists());
+
+        let again = soon(places.copy(&from, &to, false)).await;
+        assert_eq!(again, Err(FileError::Exists));
+        // The folder that is there goes as a whole.
+        fs::write(there.path().join("src/old"), "").unwrap();
+        soon(places.rename(&from, &to, true)).await.unwrap();
+        assert!(!from.exists() && !there.path().join("src/old").exists());
+        assert_eq!(fs::read(there.path().join("src/b.rs")).unwrap(), b"b");
+    }
+
+    #[tokio::test]
+    async fn a_source_that_is_not_there_deletes_nothing() {
+        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
+        fs::write(there.path().join("a"), "kept").unwrap();
+        let places = places().0;
+        let to = distro(&there).join("a");
+        let moved = soon(places.rename(&here.path().join("a"), &to, true)).await;
+        assert_eq!(moved, Err(FileError::NotFound));
+        assert_eq!(fs::read(there.path().join("a")).unwrap(), b"kept");
+    }
+}
+
 /// Waits as the app does: on a thread that tokio knows nothing of.
 fn wait<T>(future: impl Future<Output = T>) -> T {
     struct Unpark(std::thread::Thread);
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test --locked -p backend --test remote
cargo test --locked -p app
```

Expect: `unresolved import `backend::Places``, and `cannot find function `is_folder``.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/app/Cargo.toml b/crates/app/Cargo.toml
index 5c2b526..983ed8f 100644
--- a/crates/app/Cargo.toml
+++ b/crates/app/Cargo.toml
@@ -7,7 +7,7 @@ publish.workspace = true
 
 [dependencies]
 backend.workspace = true
-tokio = { version = "1.54.2", features = ["rt"] }
+tokio = { version = "1.54.2", features = ["rt", "rt-multi-thread"] }
 ui.workspace = true
 
 [build-dependencies]
diff --git a/crates/app/src/agent.rs b/crates/app/src/agent.rs
index 810cd5e..90b4418 100644
--- a/crates/app/src/agent.rs
+++ b/crates/app/src/agent.rs
@@ -1,18 +1,51 @@
 //! The agent that this app carries for the systems it connects to. `build.rs` builds it.
 
+use std::path::Path;
+use std::sync::{Arc, LazyLock};
+use std::time::{Duration, Instant};
+
 use backend::remote::{About, Agent, Host, connect};
+use backend::{Backend, ChangeKind, FileError, Places, RemoteBackend, WriteOptions, wsl};
+use tokio::runtime::{Handle, Runtime};
 
 pub const AGENT: Agent = Agent {
     id: env!("AGENT_ID"),
     bytes: include_bytes!(concat!(env!("OUT_DIR"), "/agent")),
 };
 
-/// Connects to the agent in a distro and prints what it says about itself, or why there is none.
-/// Gives the exit code.
+/// Where the connections are kept going. There is none until a path in a distro is used.
+static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
+    tokio::runtime::Builder::new_multi_thread()
+        .worker_threads(1)
+        .thread_name("remote")
+        .enable_all()
+        .build()
+        .expect("the system starts a thread")
+});
+
+/// The files of this machine and of its distros.
+pub fn places() -> Places {
+    Places::new(|distro| Arc::new(in_distro(distro, RUNTIME.handle().clone())))
+}
+
+fn in_distro(distro: &str, runtime: Handle) -> RemoteBackend {
+    let host = Arc::new(Host::wsl(distro));
+    RemoteBackend::new(runtime, wsl::linux_path, move || {
+        let host = host.clone();
+        async move { connect(&host, &AGENT, env!("CARGO_PKG_VERSION")).await }
+    })
+}
+
+/// Connects to the agent in a distro and prints what it says about itself, or why there is none. Then
+/// checks its files. Gives the exit code.
 pub fn check_wsl(distro: &str) -> i32 {
-    match about(&Host::wsl(distro)) {
-        Ok(about) => {
-            println!("{about}");
+    let checked = about(&Host::wsl(distro)).and_then(|about| {
+        println!("{about}");
+        Ok(RUNTIME.block_on(check_files(distro))?)
+    });
+    match checked {
+        Ok(files) => {
+            println!("{files}");
             0
         }
         Err(error) => {
@@ -22,6 +55,64 @@ pub fn check_wsl(distro: &str) -> i32 {
     }
 }
 
+/// Uses files in a new folder in `/tmp` as the app does, and removes it.
+async fn check_files(distro: &str) -> Result<String, FileError> {
+    let places = places();
+    let name = format!("xscode-check-{}", std::process::id());
+    let folder = Path::new(r"\\wsl.localhost")
+        .join(distro)
+        .join("tmp")
+        .join(name);
+    places.create_folder(&folder.join("src")).await?;
+    let checked = check_files_in(&places, &folder).await;
+    places.delete(&folder, false).await?;
+    checked
+}
+
+async fn check_files_in(places: &Places, folder: &Path) -> Result<String, FileError> {
+    let wrong = |what: &str| FileError::Other(format!("{what} is not as it was written"));
+    let watch = places.watch(folder, &[])?;
+    // The first changes say that it is watched.
+    let stopped = || FileError::Other("The watching stopped.".into());
+    watch.next().await.ok_or_else(stopped)??;
+
+    // Windows allows neither the `:` nor two names that differ only in case.
+    let file = folder.join("src").join("a\u{f03a}b.txt");
+    let started = Instant::now();
+    let any = WriteOptions::default();
+    let stat = places.write(&file, b"text".to_vec(), any).await?;
+    let written = started.elapsed();
+    let seen = async {
+        while let Some(changes) = watch.next().await {
+            let added = |change: &backend::FileChange| {
+                change.path == file && change.kind == ChangeKind::Added
+            };
+            if changes?.iter().any(added) {
+                return Ok(());
+            }
+        }
+        Err(stopped())
+    };
+    let seen = tokio::time::timeout(Duration::from_secs(10), seen).await;
+    seen.map_err(|_| FileError::Other("The change did not come.".into()))??;
+    let noticed = started.elapsed();
+
+    let content = places.read(&file).await?;
+    if content.bytes != b"text" || content.stat != stat {
+        return Err(wrong("The file"));
+    }
+    let upper = folder.join("src").join("A\u{f03a}B.txt");
+    places.copy(&file, &upper, false).await?;
+    if places.list(&folder.join("src")).await?.len() != 2 {
+        return Err(wrong("The folder"));
+    }
+    Ok(format!(
+        "files work: written in {} ms, noticed after {} ms",
+        written.as_millis(),
+        noticed.as_millis()
+    ))
+}
+
 fn about(host: &Host) -> Result<String, Box<dyn std::error::Error>> {
     let runtime = tokio::runtime::Builder::new_current_thread()
         .enable_all()
diff --git a/crates/app/src/main.rs b/crates/app/src/main.rs
index 23e5a76..97dab2f 100644
--- a/crates/app/src/main.rs
+++ b/crates/app/src/main.rs
@@ -4,9 +4,11 @@
 mod agent;
 
 use std::ffi::OsString;
-use std::path::PathBuf;
+use std::path::{Path, PathBuf};
 use std::sync::Arc;
 
+use backend::wsl::WslPath;
+
 #[derive(Debug, Default, PartialEq)]
 struct Args {
     user_data_dir: Option<PathBuf>,
@@ -22,7 +24,7 @@ fn main() {
     // A folder on the command line opens as the workspace, as `code <folder>` does.
     let path = args.file.and_then(absolute);
     let (folder, file) = match path {
-        Some(path) if path.is_dir() => (Some(path), None),
+        Some(path) if is_folder(&path) => (Some(path), None),
         path => (None, path),
     };
     let options = ui::RunOptions {
@@ -31,7 +33,19 @@ fn main() {
         folder,
         ..Default::default()
     };
-    ui::run(Arc::new(backend::LocalBackend), options);
+    ui::run(Arc::new(agent::places()), options);
+}
+
+/// Looking into a WSL distro would start it before there is a window. So a path there is guessed
+/// from its name, as `doResolveRemotePath` does in VS Code 1.150.0's `windowsMainService.ts` (MIT,
+/// Copyright (c) Microsoft Corporation): a name with a `.` is a file, unless a `/` follows it.
+fn is_folder(path: &Path) -> bool {
+    let Some(WslPath { path: inside, .. }) = WslPath::parse(path) else {
+        return path.is_dir();
+    };
+    let text = path.to_string_lossy();
+    let name = inside.rsplit('/').next().unwrap_or_default();
+    text.ends_with(['/', '\\']) || !name.contains('.')
 }
 
 /// A file dialog can change the current folder, and both paths are used after that too. Only an
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index 306ca7c..d7a2c6b 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -4,6 +4,7 @@
 //! own calls.
 
 mod local;
+mod places;
 pub mod protocol;
 pub mod remote;
 mod time;
@@ -17,6 +18,7 @@ use std::time::SystemTime;
 use serde::{Deserialize, Serialize};
 
 pub use local::LocalBackend;
+pub use places::Places;
 pub use remote::RemoteBackend;
 pub use watch::{ChangeKind, Changes, FileChange, Watch, coalesce};
 
diff --git a/crates/backend/src/places.rs b/crates/backend/src/places.rs
new file mode 100644
index 0000000..fbb1ac2
--- /dev/null
+++ b/crates/backend/src/places.rs
@@ -0,0 +1,130 @@
+//! The files of this machine and of its WSL distros, told apart by their path, as VS Code's
+//! `fileService.ts` has a provider for each scheme. What goes from one to the other is read here and
+//! written there (`doMoveCopy`). (MIT, Copyright (c) Microsoft Corporation.)
+
+use std::collections::HashMap;
+use std::path::{Path, PathBuf};
+use std::sync::{Arc, Mutex, PoisonError};
+
+use crate::wsl::WslPath;
+use crate::{
+    Backend, DirEntry, FileContent, FileError, FileStat, LocalBackend, Reply, Stat, Watch,
+    WriteOptions,
+};
+
+type Connect = Box<dyn Fn(&str) -> Arc<dyn Backend> + Send + Sync>;
+
+/// The backend of the app.
+pub struct Places {
+    local: Arc<dyn Backend>,
+    distros: Mutex<HashMap<String, Arc<dyn Backend>>>,
+    distro: Connect,
+}
+
+impl Places {
+    /// `distro` gives the backend of a WSL distro. It is called once for each, when a path in it is
+    /// used for the first time.
+    pub fn new(distro: impl Fn(&str) -> Arc<dyn Backend> + Send + Sync + 'static) -> Self {
+        Places {
+            local: Arc::new(LocalBackend),
+            distros: Mutex::default(),
+            distro: Box::new(distro),
+        }
+    }
+
+    fn at(&self, path: &Path) -> Arc<dyn Backend> {
+        let Some(WslPath { distro, .. }) = WslPath::parse(path) else {
+            return self.local.clone();
+        };
+        let mut distros = self.distros.lock().unwrap_or_else(PoisonError::into_inner);
+        // `wsl.exe` finds a distro without case as well.
+        let known = distros.entry(distro.to_lowercase());
+        known.or_insert_with(|| (self.distro)(&distro)).clone()
+    }
+}
+
+/// Copies between two places. As in VS Code, a link is copied as what it points to.
+async fn copy_across(
+    from: (Arc<dyn Backend>, PathBuf),
+    to: (Arc<dyn Backend>, PathBuf),
+    overwrite: bool,
+) -> Result<(), FileError> {
+    let ((there, from), (here, to)) = (from, to);
+    let is_folder = there.stat(&from).await?.is_folder;
+    match here.stat(&to).await {
+        Ok(_) if !overwrite => return Err(FileError::Exists),
+        Ok(_) => here.delete(&to, false).await?,
+        Err(FileError::NotFound) => {}
+        Err(error) => return Err(error),
+    }
+    let mut left = vec![(from, to, is_folder)];
+    while let Some((from, to, is_folder)) = left.pop() {
+        if is_folder {
+            here.create_folder(&to).await?;
+            for entry in there.list(&from).await? {
+                let (from, to) = (from.join(&entry.name), to.join(&entry.name));
+                left.push((from, to, entry.is_folder));
+            }
+        } else {
+            let content = there.read(&from).await?;
+            here.write(&to, content.bytes, WriteOptions::default())
+                .await?;
+        }
+    }
+    Ok(())
+}
+
+impl Backend for Places {
+    fn read(&self, path: &Path) -> Reply<FileContent> {
+        self.at(path).read(path)
+    }
+
+    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
+        self.at(path).write(path, bytes, options)
+    }
+
+    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
+        self.at(path).list(path)
+    }
+
+    fn stat(&self, path: &Path) -> Reply<Stat> {
+        self.at(path).stat(path)
+    }
+
+    fn create_folder(&self, path: &Path) -> Reply<()> {
+        self.at(path).create_folder(path)
+    }
+
+    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        let (there, here) = (self.at(from), self.at(to));
+        if Arc::ptr_eq(&there, &here) {
+            return here.rename(from, to, overwrite);
+        }
+        let (from, to) = (from.to_owned(), to.to_owned());
+        Box::pin(async move {
+            copy_across((there.clone(), from.clone()), (here, to), overwrite).await?;
+            there.delete(&from, false).await
+        })
+    }
+
+    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        let (there, here) = (self.at(from), self.at(to));
+        if Arc::ptr_eq(&there, &here) {
+            return here.copy(from, to, overwrite);
+        }
+        let (from, to) = (from.to_owned(), to.to_owned());
+        Box::pin(copy_across((there, from), (here, to), overwrite))
+    }
+
+    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
+        self.at(path).delete(path, to_trash)
+    }
+
+    fn has_trash(&self, path: &Path) -> bool {
+        self.at(path).has_trash(path)
+    }
+
+    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
+        self.at(root).watch(root, excludes)
+    }
+}
```

- [ ] **Step 4: Run them, confirm they pass**

```powershell
cargo test --locked -p backend --test remote
cargo test --locked -p app
cargo run --locked -p app -- --check-wsl xscode-p29
```

Expect: all pass, and two lines: `agent 0.0.0 on linux x86_64, /root/.xscode-server/…/agent` and `files work: written in 4 ms, noticed after 75 ms`, with other numbers.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(app): files in WSL by their path"
```

---

### Task 5: The window on a folder in a distro

What the UI still did with `std::fs` on the window's thread goes through the backend: the last folder, the folder's settings, whether a pasted item is a folder, and pictures. A folder that cannot be read, and a watcher that stops or reaches the limit, show as a notification. The tests use a fake distro whose answers never come at once and whose paths Windows does not know, so a direct use of the file system fails them.

**Files:**
- Create: `crates/ui/src/workspace/distro_tests.rs`
- Modify: `crates/ui/Cargo.toml`, `Cargo.lock`, and in `crates/ui/src`: `workspace.rs`, `user_files.rs`, `explorer.rs`, `explorer/{operations,dnd,undo,edit}.rs`, `shell.rs`, `pictures.rs`, `markdown_preview.rs`, `markdown_preview/images.rs`, `previews.rs`, `go_to_file.rs`, `quick_text_search.rs`, `search_view/run.rs`
- Test: `crates/ui/src/workspace/distro_tests.rs`, `crates/ui/src/markdown_preview/tests.rs`, `crates/ui/src/pictures.rs`

**Interfaces:**
- Consumes: `Backend::has_trash`, `FileError::{NoConnection, WatchLimit}`, `ignores_case`, `Watch::new`, `WslPath` from Tasks 1 to 3.
- Produces: `ExplorerEvent::{NotRead(PathBuf, FileError), NotWatched(FileError)}`; `explorer::operations::Transfer { from, to, is_folder }`; `Shell::file_search_options(&self) -> FileSearchOptions`; `pictures::load(Source, Arc<dyn Backend>, &App)`; `MarkdownPreview::new(Arc<dyn Backend>, MarkdownPreviewOptions, &EditorOptions, &mut Context<Self>)`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 936c040..cd61e82 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -6203,6 +6203,7 @@ dependencies = [
  "buffer",
  "editor",
  "encoding",
+ "flume",
  "futures",
  "fuzzy",
  "globset",
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index 3f00e0f..fad30b4 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -47,5 +47,6 @@ ureq = { version = "3.6.0", default-features = false, features = [
 ] }
 
 [dev-dependencies]
+flume = "0.12.0"
 gpui = { workspace = true, features = ["test-support"] }
 tempfile = "3.27.0"
diff --git a/crates/ui/src/markdown_preview/tests.rs b/crates/ui/src/markdown_preview/tests.rs
index 910cf79..75d2664 100644
--- a/crates/ui/src/markdown_preview/tests.rs
+++ b/crates/ui/src/markdown_preview/tests.rs
@@ -20,7 +20,12 @@ fn show_with<'a>(
 ) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
     let blocks = markdown::parse(text, &options.render);
     let (preview, cx) = cx.add_window_view(|_, cx| {
-        let mut preview = MarkdownPreview::new(options, &EditorOptions::default(), cx);
+        let mut preview = MarkdownPreview::new(
+            Arc::new(backend::LocalBackend),
+            options,
+            &EditorOptions::default(),
+            cx,
+        );
         preview.set_blocks(blocks, cx);
         preview
     });
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 80d12e9..417bd9e 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -417,7 +417,10 @@ pub(crate) mod tests {
         let folder = tempfile::tempdir().unwrap();
         let path = folder.path().join("long.bmp");
         std::fs::write(&path, crate::image_viewer::tests::bitmap(20, 20_000)).unwrap();
-        let picture = cx.update(|cx| load(Source::File(path), cx)).await.unwrap();
+        let picture = cx
+            .update(|cx| load(Source::File(path), Arc::new(backend::LocalBackend), cx))
+            .await
+            .unwrap();
         assert_eq!((picture.width, picture.height), (20.0, 20_000.0));
         assert_eq!(picture.shown().size(0).height.0, 16_384);
         // The copy is of the image itself.
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index f101b91..349a396 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -5,6 +5,9 @@
 //! `files.hotExit` `onExitAndWindowClose` and a folder open, and asked about otherwise
 //! (`workingCopyBackupTracker.ts`).
 
+#[cfg(all(test, windows))]
+mod distro_tests;
+
 use std::path::{Path, PathBuf};
 
 use backend::{FileChange, relative};
diff --git a/crates/ui/src/workspace/distro_tests.rs b/crates/ui/src/workspace/distro_tests.rs
new file mode 100644
index 0000000..af27c12
--- /dev/null
+++ b/crates/ui/src/workspace/distro_tests.rs
@@ -0,0 +1,280 @@
+//! A folder in a WSL distro as the workspace. The distro is a temporary folder, whose answers never
+//! come at once, and which Windows knows nothing of: what the UI does not ask the backend for is not
+//! there.
+
+use std::fs;
+use std::path::{Path, PathBuf};
+use std::rc::Rc;
+use std::sync::Arc;
+use std::sync::atomic::{AtomicBool, Ordering};
+use std::task::Poll;
+
+use backend::wsl::WslPath;
+use backend::{
+    Backend, DirEntry, FileContent, FileError, FileStat, LocalBackend, Reply, Stat, Watch,
+    WriteOptions,
+};
+use gpui::{Entity, TestAppContext, VisualTestContext};
+use state::StateStore;
+use tempfile::{TempDir, tempdir};
+
+use crate::notifications::testing::{Listed, listed};
+use crate::pictures::{Source, load};
+use crate::shell::Shell;
+
+const PROJECT: &str = r"\\wsl.localhost\xscode-test\project";
+
+#[derive(Clone)]
+struct Distro {
+    folder: PathBuf,
+    gone: Arc<AtomicBool>,
+}
+
+impl Distro {
+    fn at(&self, path: &Path) -> PathBuf {
+        let path = WslPath::parse(path).expect("only paths in the distro are asked for");
+        self.folder.join(&path.path[1..])
+    }
+
+    /// The answer, but not at once.
+    fn later<T: 'static>(&self, reply: Reply<T>) -> Reply<T> {
+        let gone = self.gone.load(Ordering::Relaxed);
+        let mut asked = false;
+        Box::pin(async move {
+            std::future::poll_fn(|cx| {
+                if std::mem::replace(&mut asked, true) {
+                    return Poll::Ready(());
+                }
+                cx.waker().wake_by_ref();
+                Poll::Pending
+            })
+            .await;
+            if gone {
+                return Err(FileError::NoConnection("The agent did not start.".into()));
+            }
+            reply.await
+        })
+    }
+}
+
+impl Backend for Distro {
+    fn read(&self, path: &Path) -> Reply<FileContent> {
+        self.later(LocalBackend.read(&self.at(path)))
+    }
+
+    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
+        self.later(LocalBackend.write(&self.at(path), bytes, options))
+    }
+
+    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
+        self.later(LocalBackend.list(&self.at(path)))
+    }
+
+    fn stat(&self, path: &Path) -> Reply<Stat> {
+        self.later(LocalBackend.stat(&self.at(path)))
+    }
+
+    fn create_folder(&self, path: &Path) -> Reply<()> {
+        self.later(LocalBackend.create_folder(&self.at(path)))
+    }
+
+    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        self.later(LocalBackend.rename(&self.at(from), &self.at(to), overwrite))
+    }
+
+    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
+        self.later(LocalBackend.copy(&self.at(from), &self.at(to), overwrite))
+    }
+
+    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
+        assert!(!to_trash, "there is no recycle bin");
+        self.later(LocalBackend.delete(&self.at(path), false))
+    }
+
+    fn has_trash(&self, _: &Path) -> bool {
+        false
+    }
+
+    /// Reaches the limit at once.
+    fn watch(&self, _: &Path, _: &[String]) -> Result<Watch, FileError> {
+        let (sender, changes) = flume::unbounded();
+        sender.send(Err(FileError::WatchLimit)).unwrap();
+        Ok(Watch::new(changes, sender))
+    }
+}
+
+struct Setup {
+    user: TempDir,
+    distro: TempDir,
+    gone: Arc<AtomicBool>,
+}
+
+impl Setup {
+    /// A user data folder, and a distro with a project in it.
+    fn new() -> Self {
+        let distro = tempdir().unwrap();
+        fs::create_dir_all(distro.path().join("project/src")).unwrap();
+        fs::write(distro.path().join("project/README.md"), "readme").unwrap();
+        Setup {
+            user: tempdir().unwrap(),
+            distro,
+            gone: Arc::default(),
+        }
+    }
+
+    fn file(&self, name: &str) -> PathBuf {
+        self.distro.path().join("project").join(name)
+    }
+
+    fn backend(&self) -> Distro {
+        Distro {
+            folder: self.distro.path().to_owned(),
+            gone: self.gone.clone(),
+        }
+    }
+
+    fn start<'a>(
+        &self,
+        cx: &'a mut TestAppContext,
+        folder: Option<&str>,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        cx.update(crate::keymap::install);
+        let (user, backend) = (self.user.path().to_owned(), self.backend());
+        let folder = folder.map(PathBuf::from);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            let store = Rc::new(StateStore::open(&user).unwrap());
+            let mut shell = Shell::new(Arc::new(backend), Some(store), window, cx);
+            shell.use_files_in(&user, window, cx);
+            shell.start_up(folder, None, window, cx);
+            shell
+        });
+        cx.run_until_parked();
+        (shell, cx)
+    }
+}
+
+fn click(cx: &mut VisualTestContext, name: &'static str) {
+    let at = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
+    cx.simulate_click(at.center(), gpui::Modifiers::none());
+    cx.run_until_parked();
+}
+
+fn messages(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Listed> {
+    listed(shell, cx)
+}
+
+#[gpui::test]
+fn the_last_folder_opens_again(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    {
+        let (shell, cx) = setup.start(cx, Some(PROJECT));
+        assert!(cx.debug_bounds("explorer-row-src").is_some());
+        cx.update(|window, _| window.remove_window());
+        cx.run_until_parked();
+        drop(shell);
+    }
+    cx.run_until_parked();
+    let (shell, cx) = setup.start(cx, None);
+    shell.read_with(cx, |shell, _| {
+        let workspace = shell.workspace.as_ref().unwrap();
+        assert_eq!(workspace.folder, Path::new(PROJECT));
+        assert!(!shell.file_search_options().ignore_case);
+    });
+    assert!(cx.debug_bounds("explorer-row-README.md").is_some());
+}
+
+#[gpui::test]
+fn the_settings_of_the_folder_are_used_once_they_are_there(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    fs::create_dir(setup.file(".vscode")).unwrap();
+    let settings = r#"{ "editor.tabSize": 7 }"#;
+    fs::write(setup.file(".vscode/settings.json"), settings).unwrap();
+    let (shell, cx) = setup.start(cx, Some(PROJECT));
+    let tab_size =
+        |cx: &VisualTestContext| shell.read_with(cx, |shell, _| shell.settings.editor.tab_size);
+    assert_eq!(tab_size(cx), 7);
+
+    // They stay when the connection goes.
+    setup.gone.store(true, Ordering::Relaxed);
+    shell.update_in(cx, |shell, window, cx| shell.reload_user_files(window, cx));
+    cx.run_until_parked();
+    assert_eq!(tab_size(cx), 7);
+
+    // They go with the folder, also when they were on their way.
+    setup.gone.store(false, Ordering::Relaxed);
+    shell.update_in(cx, |shell, window, cx| {
+        shell.reload_user_files(window, cx);
+        shell.use_folder(None, window, cx);
+    });
+    cx.run_until_parked();
+    assert_eq!(tab_size(cx), 4);
+}
+
+#[gpui::test]
+fn a_folder_without_a_connection_says_so_once(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    setup.gone.store(true, Ordering::Relaxed);
+    let (shell, cx) = setup.start(cx, Some(PROJECT));
+    let said = messages(&shell, cx);
+    assert_eq!(said.len(), 1, "{said:?}");
+    let expected = format!("Could not read the folder '{PROJECT}'. The agent did not start.");
+    assert_eq!(said[0].message, expected);
+}
+
+#[gpui::test]
+fn too_many_folders_to_watch_is_a_warning_with_instructions(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    let (shell, cx) = setup.start(cx, Some(PROJECT));
+    assert!(messages(&shell, cx).is_empty());
+    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
+    explorer.update(cx, |explorer, cx| explorer.watch_in_test(cx));
+    cx.run_until_parked();
+    let said = messages(&shell, cx);
+    assert_eq!(said.len(), 1, "{said:?}");
+    assert!(
+        said[0]
+            .message
+            .starts_with("Unable to watch for file changes.")
+    );
+    assert_eq!(said[0].buttons, ["Instructions"]);
+}
+
+#[gpui::test]
+fn delete_asks_at_once_whether_it_is_for_good(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    let (_shell, cx) = setup.start(cx, Some(PROJECT));
+    click(cx, "explorer-row-src");
+    cx.simulate_keystrokes("delete");
+    cx.run_until_parked();
+    cx.simulate_prompt_answer("Delete");
+    cx.run_until_parked();
+    assert!(!setup.file("src").exists());
+    assert!(!cx.has_pending_prompt());
+}
+
+#[gpui::test]
+fn a_pasted_file_opens(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    let (shell, cx) = setup.start(cx, Some(PROJECT));
+    click(cx, "explorer-row-README.md");
+    cx.simulate_keystrokes("ctrl-c");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-v");
+    cx.run_until_parked();
+    assert!(setup.file("README copy.md").is_file());
+    shell.read_with(cx, |shell, _| {
+        let path = shell.active_doc().unwrap().path.clone();
+        assert_eq!(path, Some(Path::new(PROJECT).join("README copy.md")));
+    });
+}
+
+#[gpui::test]
+async fn a_picture_comes_from_the_distro(cx: &mut TestAppContext) {
+    let setup = Setup::new();
+    let bitmap = crate::image_viewer::tests::bitmap(20, 10);
+    fs::write(setup.file("a.bmp"), bitmap).unwrap();
+    let source = Source::File(Path::new(PROJECT).join("a.bmp"));
+    let backend = Arc::new(setup.backend());
+    let picture = cx.update(|cx| load(source, backend, cx)).await.unwrap();
+    assert_eq!((picture.width, picture.height), (20.0, 10.0));
+}
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test --locked -p ui --no-run
```

Expect: `no method named `file_search_options``, and `this function takes 2 arguments but 3 arguments were supplied` for `load`.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/explorer.rs b/crates/ui/src/explorer.rs
index 661a372..cee6a89 100644
--- a/crates/ui/src/explorer.rs
+++ b/crates/ui/src/explorer.rs
@@ -39,7 +39,7 @@ use std::path::{Path, PathBuf};
 use std::rc::Rc;
 use std::sync::Arc;
 
-use backend::{Backend, ChangeKind, FileChange};
+use backend::{Backend, ChangeKind, FileChange, FileError};
 use editor::Scrollbar;
 use gpui::{
     App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyContext, Modifiers,
@@ -74,7 +74,7 @@ const ICON_GAP: f32 = 6.0;
 const SMALL_FONT: f32 = 11.0;
 const FONT_SIZE: f32 = 13.0;
 
-/// Names compare as the file system does: without case on Windows.
+/// Patterns of the settings match without case on Windows.
 const IGNORE_CASE: bool = cfg!(windows);
 
 /// Lucide's chevrons (`icons/LICENSE-LUCIDE`), as `editor_folding.rs` draws them.
@@ -151,6 +151,10 @@ pub enum ExplorerEvent {
     OpenFolder,
     /// Other programs changed files in the folder.
     Changed(Vec<FileChange>),
+    /// The folder shown could not be read.
+    NotRead(PathBuf, FileError),
+    /// Changes in the folder, or in a part of it, do not come in any more.
+    NotWatched(FileError),
     /// The explorer moved or renamed a file or folder.
     Moved { from: PathBuf, to: PathBuf },
     /// The explorer deleted these files and folders.
@@ -443,7 +447,11 @@ impl Explorer {
             while let Some(changes) = watch.next().await {
                 let done = explorer.update(cx, |explorer, cx| match changes {
                     Ok(changes) => explorer.changed(changes, cx),
-                    Err(err) => eprintln!("changes in the folder do not show: {err}"),
+                    // Without a connection the folder is not read either, which is said.
+                    Err(error) if explorer.root_is_listed() => {
+                        cx.emit(ExplorerEvent::NotWatched(error));
+                    }
+                    Err(_) => {}
                 });
                 if done.is_err() {
                     break;
@@ -452,6 +460,11 @@ impl Explorer {
         }));
     }
 
+    fn root_is_listed(&self) -> bool {
+        let tree = self.tree.as_ref();
+        tree.is_some_and(|tree| tree.is_listed(tree.root()))
+    }
+
     /// Lists again the folders that other programs changed.
     fn changed(&mut self, changes: Vec<FileChange>, cx: &mut Context<Self>) {
         self.list_changed(&changes, cx);
@@ -633,7 +646,18 @@ impl Explorer {
                     explorer.list(folder, cx);
                     return;
                 }
-                let Ok(entries) = listed else { return };
+                let entries = match listed {
+                    Ok(entries) => entries,
+                    Err(error) => {
+                        let tree = explorer.tree.as_ref();
+                        if tree.is_some_and(|tree| *tree.root() == folder)
+                            && !explorer.root_is_listed()
+                        {
+                            cx.emit(ExplorerEvent::NotRead(folder, error));
+                        }
+                        return;
+                    }
+                };
                 let has_git_ignore = entries.iter().any(|entry| entry.name == ".gitignore");
                 let Some(tree) = &mut explorer.tree else {
                     return;
diff --git a/crates/ui/src/explorer/dnd.rs b/crates/ui/src/explorer/dnd.rs
index 2b00f93..41262b1 100644
--- a/crates/ui/src/explorer/dnd.rs
+++ b/crates/ui/src/explorer/dnd.rs
@@ -16,7 +16,7 @@ use gpui::{
     Window, div, prelude::*, px, rgba,
 };
 
-use super::operations::{Clipboard, Item, distinct_parents, file_names, paste_items};
+use super::operations::{Clipboard, Item, Transfer, distinct_parents, file_names, paste_items};
 use super::tree::Row;
 use super::{Explorer, ExplorerEvent, ROW_HEIGHT, undo};
 use crate::active_theme;
@@ -262,7 +262,7 @@ impl Explorer {
                 let _ = explorer.update(cx, |explorer, cx| {
                     let items: Vec<(PathBuf, bool)> = copied
                         .iter()
-                        .map(|(_, to)| (to.clone(), to.is_dir()))
+                        .map(|item| (item.to.clone(), item.is_folder))
                         .collect();
                     let label = format!("Copy {}", undo::suffix(&items));
                     explorer.record_transfer(label, false, &copied);
@@ -276,12 +276,11 @@ impl Explorer {
     }
 
     /// Copies were dropped: they show, and the last file opens (`openEditors`).
-    fn copied(&mut self, copied: &[(PathBuf, PathBuf)], cx: &mut Context<Self>) {
+    fn copied(&mut self, copied: &[Transfer], cx: &mut Context<Self>) {
         self.transferred(false, copied, cx);
-        let file = copied.iter().rev().find(|(_, target)| !target.is_dir());
-        if let Some((_, file)) = file {
+        if let Some(file) = copied.iter().rev().find(|item| !item.is_folder) {
             cx.emit(ExplorerEvent::OpenFile {
-                path: file.clone(),
+                path: file.to.clone(),
                 focus_editor: true,
             });
         }
@@ -337,7 +336,11 @@ async fn move_items(
     for (source, to) in moves {
         let done = backend.rename(&source.path, &to, overwrite);
         match cx.background_spawn(done).await {
-            Ok(()) => moved.push((source.path, to)),
+            Ok(()) => moved.push(Transfer {
+                from: source.path,
+                to,
+                is_folder: source.is_folder,
+            }),
             Err(err) => {
                 failed = Some(err);
                 break;
diff --git a/crates/ui/src/explorer/edit.rs b/crates/ui/src/explorer/edit.rs
index bba37f1..17fff12 100644
--- a/crates/ui/src/explorer/edit.rs
+++ b/crates/ui/src/explorer/edit.rs
@@ -15,7 +15,7 @@ use gpui::{
 };
 
 use super::names::{self, Message, Severity};
-use super::{Explorer, ExplorerEvent, IGNORE_CASE, undo};
+use super::{Explorer, ExplorerEvent, undo};
 use crate::colors::Colors;
 use crate::notifications::{
     self,
@@ -168,8 +168,9 @@ impl Explorer {
         let Some(edit) = &self.edit else { return };
         let name = edit.field.read(cx).text();
         let tree = self.tree.as_ref();
+        let ignore_case = backend::ignores_case(&edit.parent);
         let exists =
-            |name: &str| tree.is_some_and(|tree| tree.has_child(&edit.parent, name, IGNORE_CASE));
+            |name: &str| tree.is_some_and(|tree| tree.has_child(&edit.parent, name, ignore_case));
         let message = names::validate(&name, &edit.original(), exists, cfg!(windows));
         if let Some(edit) = &mut self.edit {
             edit.message = message;
diff --git a/crates/ui/src/explorer/operations.rs b/crates/ui/src/explorer/operations.rs
index 2aa4309..ed305ee 100644
--- a/crates/ui/src/explorer/operations.rs
+++ b/crates/ui/src/explorer/operations.rs
@@ -34,6 +34,14 @@ pub struct Item {
     pub is_folder: bool,
 }
 
+/// An item that was moved or copied: where from, and where to.
+#[derive(Debug, Clone, PartialEq)]
+pub struct Transfer {
+    pub from: PathBuf,
+    pub to: PathBuf,
+    pub is_folder: bool,
+}
+
 fn name(path: &Path) -> String {
     path.file_name()
         .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
@@ -179,6 +187,8 @@ impl Explorer {
             })
             .count();
         let confirm = self.options.confirm_delete;
+        // As VS Code asks each file system (`FileSystemProviderCapabilities.Trash`).
+        let to_trash = to_trash && items.iter().all(|item| self.backend.has_trash(&item.path));
         cx.spawn_in(window, async move |explorer, cx| {
             delete_items(&explorer, items, to_trash, dirty, confirm, cx).await;
         })
@@ -236,7 +246,7 @@ impl Explorer {
                 if clipboard.cut {
                     explorer.clipboard = None;
                 }
-                let targets: Vec<PathBuf> = pasted.iter().map(|(_, to)| to.clone()).collect();
+                let targets: Vec<PathBuf> = pasted.iter().map(|item| item.to.clone()).collect();
                 let label = undo::label(if clipboard.cut { "Move" } else { "Paste" }, &targets);
                 explorer.record_transfer(label, clipboard.cut, &pasted);
                 explorer.pasted(&clipboard, &pasted, cx);
@@ -246,23 +256,18 @@ impl Explorer {
     }
 
     /// Shows what was pasted, selected; one file opens without taking the keyboard.
-    fn pasted(
-        &mut self,
-        clipboard: &Clipboard,
-        pasted: &[(PathBuf, PathBuf)],
-        cx: &mut Context<Self>,
-    ) {
+    fn pasted(&mut self, clipboard: &Clipboard, pasted: &[Transfer], cx: &mut Context<Self>) {
         self.transferred(clipboard.cut, pasted, cx);
-        if let Some((_, first)) = pasted.first() {
+        if let Some(Transfer { to, is_folder, .. }) = pasted.first() {
             if let Some(tree) = &mut self.tree {
-                tree.reveal(first);
+                tree.reveal(to);
             }
             self.list_wanted(cx);
-            self.selection.set(first);
-            self.pending_reveal = Some(first.clone());
-            if pasted.len() == 1 && !first.is_dir() {
+            self.selection.set(to);
+            self.pending_reveal = Some(to.clone());
+            if pasted.len() == 1 && !is_folder {
                 cx.emit(ExplorerEvent::OpenFile {
-                    path: first.clone(),
+                    path: to.clone(),
                     focus_editor: false,
                 });
             }
@@ -272,29 +277,24 @@ impl Explorer {
 
     /// Items were moved (`moved`) or copied: the tree shows them where they are now, and the
     /// window learns where moved ones went.
-    pub(super) fn transferred(
-        &mut self,
-        moved: bool,
-        pairs: &[(PathBuf, PathBuf)],
-        cx: &mut Context<Self>,
-    ) {
+    pub(super) fn transferred(&mut self, moved: bool, items: &[Transfer], cx: &mut Context<Self>) {
         let mut changes = Vec::new();
-        for (source, target) in pairs {
+        for item in items {
             if moved {
                 if let Some(tree) = &mut self.tree {
-                    tree.moved(source, target);
+                    tree.moved(&item.from, &item.to);
                 }
                 changes.push(FileChange {
-                    path: source.clone(),
+                    path: item.from.clone(),
                     kind: ChangeKind::Deleted,
                 });
                 cx.emit(ExplorerEvent::Moved {
-                    from: source.clone(),
-                    to: target.clone(),
+                    from: item.from.clone(),
+                    to: item.to.clone(),
                 });
             }
             changes.push(FileChange {
-                path: target.clone(),
+                path: item.to.clone(),
                 kind: ChangeKind::Added,
             });
         }
@@ -448,7 +448,7 @@ pub(super) async fn paste_items(
     clipboard: &Clipboard,
     naming: IncrementalNaming,
     cx: &mut AsyncWindowContext,
-) -> Vec<(PathBuf, PathBuf)> {
+) -> Vec<Transfer> {
     let mut pasted = Vec::new();
     for source in &clipboard.paths {
         if element.path != *source && relative(source, &element.path).is_some() {
@@ -496,7 +496,11 @@ pub(super) async fn paste_items(
                 .await
         };
         match done {
-            Ok(()) => pasted.push((source.clone(), target)),
+            Ok(()) => pasted.push(Transfer {
+                from: source.clone(),
+                to: target,
+                is_folder: stat.is_folder,
+            }),
             Err(err) => {
                 notifications::show(notifications::error(err.to_string()), cx);
                 return pasted;
diff --git a/crates/ui/src/explorer/undo.rs b/crates/ui/src/explorer/undo.rs
index a1fb6eb..a91cc63 100644
--- a/crates/ui/src/explorer/undo.rs
+++ b/crates/ui/src/explorer/undo.rs
@@ -15,6 +15,7 @@ use backend::{Backend, ChangeKind, Expected, FileChange, FileError, WriteOptions
 use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
 use settings::UndoConfirm;
 
+use super::operations::Transfer;
 use super::{Explorer, ExplorerEvent};
 use crate::files::ask;
 use crate::notifications;
@@ -240,29 +241,30 @@ impl Explorer {
         });
     }
 
-    /// Items were moved or copied by a paste or a drop: `pairs` are where from and where to.
-    pub(super) fn record_transfer(
-        &mut self,
-        label: String,
-        moved: bool,
-        pairs: &[(PathBuf, PathBuf)],
-    ) {
-        let ops = pairs
+    /// Items were moved or copied by a paste or a drop.
+    pub(super) fn record_transfer(&mut self, label: String, moved: bool, items: &[Transfer]) {
+        let ops = items
             .iter()
-            .map(|(from, to)| {
-                if moved {
-                    FileOp::Move {
-                        from: to.clone(),
-                        to: from.clone(),
+            .map(
+                |Transfer {
+                     from,
+                     to,
+                     is_folder,
+                 }| {
+                    if moved {
+                        FileOp::Move {
+                            from: to.clone(),
+                            to: from.clone(),
+                        }
+                    } else {
+                        FileOp::Uncopy {
+                            from: from.clone(),
+                            to: to.clone(),
+                            folder: *is_folder,
+                        }
                     }
-                } else {
-                    FileOp::Uncopy {
-                        from: from.clone(),
-                        to: to.clone(),
-                        folder: to.is_dir(),
-                    }
-                }
-            })
+                },
+            )
             .collect();
         let kind = if moved { Kind::Move } else { Kind::Copy };
         self.record(label, kind, ops);
diff --git a/crates/ui/src/go_to_file.rs b/crates/ui/src/go_to_file.rs
index c6b2c99..90285f2 100644
--- a/crates/ui/src/go_to_file.rs
+++ b/crates/ui/src/go_to_file.rs
@@ -169,7 +169,7 @@ impl Shell {
             return;
         };
         let root = workspace.folder.clone();
-        let options = FileSearchOptions::new(&self.settings);
+        let options = self.file_search_options();
         let listed = Some((root.clone(), options.clone()));
         if self.file_search.listed == listed {
             return;
diff --git a/crates/ui/src/markdown_preview.rs b/crates/ui/src/markdown_preview.rs
index f49cdb6..2d63195 100644
--- a/crates/ui/src/markdown_preview.rs
+++ b/crates/ui/src/markdown_preview.rs
@@ -18,8 +18,10 @@ use std::cell::{Cell, RefCell};
 use std::collections::HashMap;
 use std::path::Path;
 use std::rc::Rc;
+use std::sync::Arc;
 use std::time::Duration;
 
+use backend::Backend;
 use buffer::TextBuffer;
 use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
 use gpui::{
@@ -114,6 +116,7 @@ pub enum PreviewEvent {
 
 pub struct MarkdownPreview {
     pub focus: FocusHandle,
+    backend: Arc<dyn Backend>,
     options: MarkdownPreviewOptions,
     /// `editor.fontFamily`, which code has too.
     code_font: FontOptions,
@@ -146,7 +149,9 @@ pub struct MarkdownPreview {
 }
 
 impl MarkdownPreview {
+    /// The images come from `backend`.
     pub fn new(
+        backend: Arc<dyn Backend>,
         options: MarkdownPreviewOptions,
         editor: &EditorOptions,
         cx: &mut Context<Self>,
@@ -158,6 +163,7 @@ impl MarkdownPreview {
         list.set_scroll_handler(move |_, _, _| scrolled.set(true));
         Self {
             focus: cx.focus_handle(),
+            backend,
             options,
             code_font: editor.font.clone(),
             wrap_code: editor.word_wrap != WordWrap::Off,
diff --git a/crates/ui/src/markdown_preview/images.rs b/crates/ui/src/markdown_preview/images.rs
index 033c7dd..d387e0e 100644
--- a/crates/ui/src/markdown_preview/images.rs
+++ b/crates/ui/src/markdown_preview/images.rs
@@ -157,7 +157,7 @@ impl MarkdownPreview {
     }
 
     fn load_image(&mut self, source: Source, cx: &mut Context<Self>) {
-        let picture = pictures::load(source.clone(), cx);
+        let picture = pictures::load(source.clone(), self.backend.clone(), cx);
         let of = source.clone();
         let task = cx.spawn(async move |preview, cx| {
             let picture = picture.await;
@@ -190,7 +190,7 @@ impl MarkdownPreview {
     }
 
     fn load_again(&mut self, source: Source, cx: &mut Context<Self>) {
-        let picture = pictures::load(source.clone(), cx);
+        let picture = pictures::load(source.clone(), self.backend.clone(), cx);
         let of = source.clone();
         let task = cx.spawn(async move |preview, cx| {
             let picture = picture.await;
diff --git a/crates/ui/src/pictures.rs b/crates/ui/src/pictures.rs
index 417bd9e..4cf7d9e 100644
--- a/crates/ui/src/pictures.rs
+++ b/crates/ui/src/pictures.rs
@@ -7,6 +7,7 @@
 use std::path::{Component, Path, PathBuf};
 use std::sync::Arc;
 
+use backend::Backend;
 use base64::Engine;
 use futures::AsyncReadExt;
 use gpui::http_client::{AsyncBody, Url};
@@ -216,17 +217,19 @@ fn web_address(address: &str) -> Option<String> {
 }
 
 /// Reads and decodes an image, away from the window.
-pub fn load(source: Source, cx: &App) -> Task<Result<Picture, String>> {
+pub fn load(source: Source, backend: Arc<dyn Backend>, cx: &App) -> Task<Result<Picture, String>> {
     let client = cx.http_client();
     let svg = cx.svg_renderer();
     cx.background_executor().spawn(async move {
         let bytes = match source {
             Source::File(path) => {
-                let file = std::fs::metadata(&path).map_err(|error| error.to_string())?;
-                if !file.is_file() || file.len() > MAX_FILE {
+                let file = backend.stat(&path).await;
+                let file = file.map_err(|error| error.to_string())?;
+                if file.is_folder || file.size > MAX_FILE {
                     return Err("Not a file, or too large a file".into());
                 }
-                std::fs::read(&path).map_err(|error| error.to_string())?
+                let content = backend.read(&path).await;
+                content.map_err(|error| error.to_string())?.bytes
             }
             Source::Data(address) => data_bytes(&address).ok_or("Not a data: address")?,
             Source::Web(address) => {
diff --git a/crates/ui/src/previews.rs b/crates/ui/src/previews.rs
index 3cf6d6e..1f66b55 100644
--- a/crates/ui/src/previews.rs
+++ b/crates/ui/src/previews.rs
@@ -474,7 +474,8 @@ impl Shell {
     ) -> (Entity<MarkdownPreview>, Pane) {
         let options = self.settings.markdown_preview.clone();
         let editor = self.settings.editor.clone();
-        let preview = cx.new(|cx| MarkdownPreview::new(options, &editor, cx));
+        let backend = self.backend.clone();
+        let preview = cx.new(|cx| MarkdownPreview::new(backend, options, &editor, cx));
         let events = cx.subscribe_in(&preview, window, |shell, preview, event, window, cx| {
             shell.preview_event(preview, event, window, cx);
         });
diff --git a/crates/ui/src/quick_text_search.rs b/crates/ui/src/quick_text_search.rs
index 9173543..40d75e1 100644
--- a/crates/ui/src/quick_text_search.rs
+++ b/crates/ui/src/quick_text_search.rs
@@ -13,7 +13,7 @@ use std::time::Duration;
 use buffer::{Position, Selection};
 use futures::future::{self, Either};
 use gpui::{AppContext, Context, Task, Window};
-use search::{FileResult, FileSearchOptions, PreviewOptions, TextQuery, TextRange, TextSearch};
+use search::{FileResult, PreviewOptions, TextQuery, TextRange, TextSearch};
 
 use crate::icons;
 use crate::quick_access::Purpose;
@@ -177,7 +177,7 @@ impl Shell {
         }
         let options = &self.settings.search;
         let query = TextQuery::new(text, false, false, false, options.smart_case);
-        let mut search = TextSearch::new(query, folder, FileSearchOptions::new(&self.settings));
+        let mut search = TextSearch::new(query, folder, self.file_search_options());
         search.max_results = options.max_results;
         search.preview = PreviewOptions::for_view(false);
         let open = self.open_texts(cx);
diff --git a/crates/ui/src/search_view/run.rs b/crates/ui/src/search_view/run.rs
index e4936de..0d043d1 100644
--- a/crates/ui/src/search_view/run.rs
+++ b/crates/ui/src/search_view/run.rs
@@ -13,9 +13,7 @@ use std::time::Duration;
 
 use futures::future::{self, Either};
 use gpui::{AppContext, Context, Entity, Task, Window};
-use search::{
-    FileResult, FileSearchOptions, OpenText, PreviewOptions, TextSearch, parse_search_paths,
-};
+use search::{FileResult, OpenText, PreviewOptions, TextSearch, parse_search_paths};
 
 use super::message::{Found, MessageLink, Scope};
 use super::results::SearchResults;
@@ -136,11 +134,7 @@ impl Shell {
             only_open_editors: view.only_open_editors,
             use_excludes: view.use_excludes,
         };
-        let mut search = TextSearch::new(
-            query,
-            folder.clone(),
-            FileSearchOptions::new(&self.settings),
-        );
+        let mut search = TextSearch::new(query, folder.clone(), self.file_search_options());
         search.includes = parse_search_paths(&scope.includes, folder.as_deref(), home.as_deref());
         search.excludes = parse_search_paths(&scope.excludes, folder.as_deref(), home.as_deref());
         search.use_excludes_and_ignore_files = scope.use_excludes;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 6b59e53..684640c 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -192,6 +192,8 @@ impl Shell {
                 }
                 ExplorerEvent::OpenFolder => shell.choose_folder(window, cx),
                 ExplorerEvent::Changed(changes) => shell.files_changed(changes, window, cx),
+                ExplorerEvent::NotRead(folder, error) => shell.folder_not_read(folder, error, cx),
+                ExplorerEvent::NotWatched(error) => shell.folder_not_watched(error, cx),
                 ExplorerEvent::Moved { from, to } => shell.file_moved(from, to, window, cx),
                 ExplorerEvent::Deleted(paths) => shell.files_deleted(paths, window, cx),
                 ExplorerEvent::OpenEditor {
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 0b098be..114b93f 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -1,7 +1,7 @@
 //! The user's `settings.json` and `keybindings.json`: reads them, applies them, and opens them in
 //! the editor. They are on this machine, whatever backend the other files come from. The open
 //! folder's `.vscode/settings.json` goes over the user's settings, as VS Code's workspace
-//! settings.
+//! settings, and comes from the backend of that folder.
 
 #[cfg(test)]
 mod tests;
@@ -9,8 +9,11 @@ mod tests;
 use std::fs::{self, File};
 use std::io::{self, Write};
 use std::path::{Path, PathBuf};
+use std::sync::Arc;
 
+use backend::{Backend, FileError};
 use buffer::{Edit, TextBuffer};
+use futures::FutureExt;
 use gpui::{Context, Window, prelude::*};
 use settings::{AutoSave, Settings, Value, set_setting, user_rules};
 
@@ -50,7 +53,7 @@ struct Texts {
 }
 
 impl Texts {
-    fn read(folder: &Path, workspace: Option<&Path>) -> Self {
+    fn read(folder: &Path, folder_settings: Result<String, String>) -> Self {
         let read = |path: PathBuf| match fs::read(path) {
             Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
             Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
@@ -59,13 +62,27 @@ impl Texts {
         Self {
             settings: read(folder.join(SETTINGS)),
             keybindings: read(folder.join(KEYBINDINGS)),
-            folder_settings: workspace.map_or(Ok(String::new()), |workspace| {
-                read(workspace.join(FOLDER_SETTINGS))
-            }),
+            folder_settings,
         }
     }
 }
 
+/// The settings of a folder. `None` when there is no connection to it, which the explorer says.
+async fn read_folder_settings(
+    backend: Arc<dyn Backend>,
+    workspace: Option<PathBuf>,
+) -> Option<Result<String, String>> {
+    let Some(workspace) = workspace else {
+        return Some(Ok(String::new()));
+    };
+    match backend.read(&workspace.join(FOLDER_SETTINGS)).await {
+        Ok(content) => Some(Ok(String::from_utf8_lossy(&content.bytes).into_owned())),
+        Err(FileError::NotFound) => Some(Ok(String::new())),
+        Err(FileError::NoConnection(_)) => None,
+        Err(error) => Some(Err(error.to_string())),
+    }
+}
+
 impl Shell {
     /// Reads the user's files and applies them, before anything is drawn. `user_data_dir` is the
     /// app's folder; they are in `User` in it, as in VS Code.
@@ -75,29 +92,33 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let folder = user_data_dir.join("User");
-        let workspace = self.workspace.as_ref().map(|w| w.folder.clone());
-        let texts = Texts::read(&folder, workspace.as_deref());
         // As if the files were empty until now.
         self.user_files = Some(UserFiles {
-            folder,
+            folder: user_data_dir.join("User"),
             texts: Texts {
                 settings: Ok(String::new()),
                 keybindings: Ok(String::new()),
                 folder_settings: Ok(String::new()),
             },
         });
-        self.apply(texts, window, cx);
+        self.read_folder_settings(window, cx);
     }
 
-    /// Reads the files again now, as when the folder changed.
+    /// Reads the files again now, as when the folder changed. The settings of a folder that is not on
+    /// this machine follow once they are there: the window does not wait for them.
     pub fn read_folder_settings(&mut self, window: &Window, cx: &mut Context<Self>) {
         let Some(files) = &self.user_files else {
             return;
         };
         let workspace = self.workspace.as_ref().map(|w| w.folder.clone());
-        let texts = Texts::read(&files.folder, workspace.as_deref());
+        // The local backend is done when it is asked for the first time.
+        let now = read_folder_settings(self.backend.clone(), workspace).now_or_never();
+        let is_there = now.is_some();
+        let texts = Texts::read(&files.folder, now.flatten().unwrap_or(Ok(String::new())));
         self.apply(texts, window, cx);
+        if !is_there {
+            self.reload_user_files(window, cx);
+        }
     }
 
     /// Reads the files again, in the background, and applies what changed.
@@ -107,12 +128,28 @@ impl Shell {
         };
         let folder = files.folder.clone();
         let workspace = self.workspace.as_ref().map(|w| w.folder.clone());
+        let backend = self.backend.clone();
         self.start(window, cx, async move |shell, cx| {
-            let read =
-                cx.background_spawn(async move { Texts::read(&folder, workspace.as_deref()) });
-            let texts = read.await;
+            let of = workspace.clone();
+            let (mut texts, has_folder) = cx
+                .background_spawn(async move {
+                    let settings = read_folder_settings(backend, workspace).await;
+                    let has_folder = settings.is_some();
+                    let settings = settings.unwrap_or(Ok(String::new()));
+                    (Texts::read(&folder, settings), has_folder)
+                })
+                .await;
             // Fails only when the window is gone.
-            let _ = shell.update_in(cx, |shell, window, cx| shell.apply(texts, window, cx));
+            let _ = shell.update_in(cx, |shell, window, cx| {
+                // Another folder was opened meanwhile, and its settings were read.
+                if shell.workspace.as_ref().map(|w| &w.folder) != of.as_ref() {
+                    return;
+                }
+                if let Some(files) = shell.user_files.as_ref().filter(|_| !has_folder) {
+                    texts.folder_settings = files.texts.folder_settings.clone();
+                }
+                shell.apply(texts, window, cx);
+            });
         });
     }
 
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index 349a396..f3bea45 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -10,11 +10,12 @@ mod distro_tests;
 
 use std::path::{Path, PathBuf};
 
-use backend::{FileChange, relative};
+use backend::{FileChange, FileError, relative};
 use gpui::{
     AppContext, AsyncWindowContext, ClipboardItem, Context, Focusable, PathPromptOptions, Pixels,
     Point, WeakEntity, Window,
 };
+use search::FileSearchOptions;
 use settings::HotExit;
 use state::{Backups, EditorHistory, EditorsState, FindState, WorkspaceId, WorkspaceState};
 
@@ -23,6 +24,10 @@ use crate::editor_view::EditorView;
 use crate::editors::part::DocId;
 use crate::explorer::path_label;
 use crate::files::{auto_save, may_discard};
+use crate::notifications::{
+    self,
+    model::{Action, Actions, Notification, Severity},
+};
 use crate::shell::Shell;
 
 /// The folder open in the window.
@@ -88,7 +93,7 @@ impl Shell {
         let last = || {
             let store = self.store.as_ref()?;
             let folder = store.load_last_folder().ok().flatten()?;
-            folder.is_dir().then_some(folder)
+            WorkspaceId::for_folder(&folder).map(|_| folder)
         };
         let folder = folder.or_else(|| if file.is_none() { last() } else { None });
         let kept = match folder {
@@ -278,6 +283,46 @@ impl Shell {
         }
     }
 
+    /// How the files of the folder are searched: with its case.
+    pub fn file_search_options(&self) -> FileSearchOptions {
+        let mut options = FileSearchOptions::new(&self.settings);
+        if let Some(workspace) = &self.workspace {
+            options.ignore_case = backend::ignores_case(&workspace.folder);
+        }
+        options
+    }
+
+    /// The folder is open, and what is in it does not show.
+    pub fn folder_not_read(&mut self, folder: &Path, error: &FileError, cx: &mut Context<Self>) {
+        let message = match error {
+            FileError::NotFound => format!("The folder '{}' does not exist.", folder.display()),
+            error => format!("Could not read the folder '{}'. {error}", folder.display()),
+        };
+        let notification = notifications::error(message).with_id("folder-not-read");
+        self.notify(notification, cx);
+    }
+
+    /// `WorkspaceWatcher.onDidWatchError` (`workspaceWatcher.ts`).
+    pub fn folder_not_watched(&mut self, error: &FileError, cx: &mut Context<Self>) {
+        let mut notification = if *error == FileError::WatchLimit {
+            let message = "Unable to watch for file changes. Please follow the instructions link \
+                           to resolve this issue.";
+            let instructions = Action::new("instructions", "Instructions", |_, _, cx| {
+                cx.open_url("https://go.microsoft.com/fwlink/?linkid=867693");
+            });
+            Notification::new(Severity::Warning, message)
+                .with_actions(Actions::primary(vec![instructions]))
+        } else {
+            let message = format!(
+                "File changes watcher stopped unexpectedly. Opening the folder again may enable \
+                 it again. {error}"
+            );
+            Notification::new(Severity::Warning, message)
+        };
+        notification.sticky = true;
+        self.notify(notification.with_id("folder-not-watched"), cx);
+    }
+
     /// `files.autoSaveWorkspaceFilesOnly`: whether a file may save itself where it is.
     pub fn may_auto_save_at(&self, path: &Path) -> bool {
         !self.settings.files.auto_save_workspace_files_only
```

- [ ] **Step 4: Run them, confirm they pass**

```powershell
cargo test --locked -p ui --lib distro_tests
cargo test --locked -p ui
```

Expect: 7 passed, then 860 passed and 1 ignored.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(ui): a folder in a WSL distro"
```

---

### Task 6: A new distro, the documents and the pull request

The script that checks a new distro now sees the files work too.

**Files:**
- Modify: `scripts/check-wsl-agent.ps1`, `README.md`, `docs/design/XSCode design document.md`, `docs/reference/dev-environment.md`

**Interfaces:**
- Consumes: Task 4's second line of `--check-wsl`.
- Produces: nothing for code.

- [ ] **Step 1: Check files in a new distro**

```diff
diff --git a/scripts/check-wsl-agent.ps1 b/scripts/check-wsl-agent.ps1
index 416ac8a..3a18fd6 100644
--- a/scripts/check-wsl-agent.ps1
+++ b/scripts/check-wsl-agent.ps1
@@ -1,6 +1,7 @@
 <#
 .SYNOPSIS
-Checks that the app connects to a WSL distro that has never seen it, and upgrades its agent there.
+Checks that the app connects to a WSL distro that has never seen it, upgrades its agent there, and uses
+the files there.
 
 .DESCRIPTION
 Makes a new distro, xscode-check, from a root file system, and removes it at the end. No other distro
@@ -51,11 +52,12 @@ try {
     wsl.exe --import $distro (Join-Path $folder 'distro') $RootFs --version 2 | Out-Null
     if ($LASTEXITCODE -ne 0) { throw 'wsl --import failed' }
 
-    $expected = '^agent \S+ on linux x86_64, (/root/\.xscode-server/[^/]+)/agent$'
+    $expected = '^agent \S+ on linux x86_64, (/root/\.xscode-server/[^/]+)/agent\nfiles work: (.+)$'
     $first = Connect-Agent
     Test-That "a new distro connects ($($first.Ms) ms)" ($first.Code -eq 0 -and $first.Said -match $expected) $first.Said
     if ($script:failed) { exit 1 }
     $current = $Matches[1]
+    "    files: $($Matches[2])"
 
     $inode = Invoke-Distro "stat -c %i $current/agent"
     $second = Connect-Agent
@@ -71,6 +73,9 @@ try {
     $repair = Connect-Agent
     Test-That 'a damaged agent is installed again' ($repair.Code -eq 0) $repair.Said
 
+    $left = Invoke-Distro 'ls /tmp'
+    Test-That 'the check leaves no files behind' (-not $left) $left
+
     Start-Sleep -Milliseconds 500
     $running = Invoke-Distro 'ls -l /proc/[0-9]*/exe 2>/dev/null | grep xscode-server'
     Test-That 'no agent stays behind' (-not $running) $running
```

- [ ] **Step 2: Run it**

```powershell
cargo build --locked -p app
scripts/check-wsl-agent.ps1
```

Expect, with other times:

```text
OK: a new distro connects (1292 ms)
    files: written in 4 ms, noticed after 75 ms
OK: it connects again without installing (259 ms)
OK: an older agent is replaced (383 ms)
OK: a damaged agent is installed again
OK: the check leaves no files behind
OK: no agent stays behind
OK: a distro that is not there is an error
```

- [ ] **Step 3: Commit**

```powershell
git add -A
git commit -m "test(scripts): files in a new WSL distro"
```

- [ ] **Step 4: Say what was built**

````diff
diff --git a/README.md b/README.md
index 68bcdf0..16bc603 100644
--- a/README.md
+++ b/README.md
@@ -17,13 +17,13 @@ A native code editor for Windows, written from scratch in Rust, that looks and b
 XSCode is for people who like how VS Code works but not what it costs to keep open. The plan is
 one native process on the GPU-rendered [GPUI](https://github.com/zed-industries/zed) framework,
 with VS Code's layout, keybindings, `settings.json` keys and, later, its extensions. Projects in
-WSL are the main use case: a small Linux agent will work next to the code while the Windows app
+WSL are the main use case: a small Linux agent works next to the code while the Windows app
 only draws.
 
 ## Status
 
 > [!WARNING]
-> XSCode has no WSL support, language servers, terminal or Git yet. There are no releases.
+> XSCode has no language servers, terminal or Git yet, and WSL support has only begun. There are no releases.
 
 **Works today**
 
@@ -45,8 +45,9 @@ only draws.
 - Folders: open one (Ctrl+K Ctrl+O) and the explorer shows it as VS Code does, with its sort orders, `files.exclude`, file nesting and compact folders, and changes other programs make within a second; new, rename, delete, cut, copy, paste, drag and drop, undo, a context menu and find in the tree; settings, state and backups kept per folder
 - Editor tabs, preview tabs, groups and splits; the command palette and Go to File (Ctrl+Shift+P, Ctrl+P); search and replace across files (Ctrl+Shift+F); notifications; zen mode
 - Markdown previews beside the text or in its tab (Ctrl+K V, Ctrl+Shift+V), scrolling together, with README HTML, images, links and VS Code's settings; and image files, with zoom and copy
+- Folders and files in WSL, by their Windows path (`\\wsl.localhost\<distro>\home\me\project`): a small Linux agent reads, writes and watches them inside the distro. Search still goes through Windows
 
-**Next:** the WSL agent. See the [roadmap](#roadmap).
+**Next:** search inside WSL, and opening a distro's folder from a list. See the [roadmap](#roadmap).
 
 ## Build and run
 
@@ -66,9 +67,9 @@ The first build takes a few minutes. It also builds the agent for Linux, which n
 
 | Argument | What it does |
 | --- | --- |
-| `<file>` | Opens this file, or a new one with this name |
+| `<file>` | Opens this file, or a new one with this name. A folder opens as the workspace. In a WSL distro, a name without a `.` is a folder |
 | `--user-data-dir <dir>` | Keeps the app's state and settings in `<dir>` instead of `%LOCALAPPDATA%\xscode` |
-| `--check-wsl <distro>` | Installs and starts the agent in a WSL distro, prints what it says, and stops, without a window. A release build has no console: add `2>&1 \| Out-Host` to see it |
+| `--check-wsl <distro>` | Installs and starts the agent in a WSL distro, prints what it says, uses a few files in its `/tmp`, and stops, without a window. A release build has no console: add `2>&1 \| Out-Host` to see it |
 
 If linking fails with `could not open 'msvcrt.lib'`, see the fix in
 [the development environment guide](docs/reference/dev-environment.md#linking-fails-with-could-not-open-msvcrtlib).
@@ -98,7 +99,7 @@ has the results for all three test projects.
 
 ## Architecture
 
-This is the design. Today the app has the workbench and the editor on local files; the agent, the remote backend and language servers are to come.
+This is the design. Today the app has the workbench and the editor, on local files and on those in WSL; search in the agent, git, terminals and language servers are to come.
 
 ```mermaid
 flowchart LR
@@ -134,13 +135,13 @@ flowchart LR
 | [`buffer`](crates/buffer) | Text in a rope, edits, undo and redo | Working |
 | [`encoding`](crates/encoding) | Bytes of a file to text and back, and guessing the encoding | Working |
 | [`markdown`](crates/markdown) | Markdown and its HTML to the blocks of a preview | Working |
-| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Local files; starts the agent in WSL and talks to it |
+| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Files, here and in WSL |
 | [`settings`](crates/settings) | `settings.json`, `keybindings.json` and VS Code's default keys | Working |
 | [`state`](crates/state) | What is kept between runs, such as the window's place | Working |
 | [`syntax`](crates/syntax) | tree-sitter parsing and highlighting, and TextMate scopes for each token | Rust, TypeScript, JavaScript, JSON |
 | [`theme`](crates/theme) | VS Code color themes from the built-in set, `.vsix` files and extension folders, and their token colors | Working |
 | [`bench`](crates/bench) | Measures startup, memory and CPU of XSCode and VS Code | Working |
-| [`agent`](crates/agent) | The Linux program that runs inside WSL. The app carries it and installs it | Says what it is; files are next |
+| [`agent`](crates/agent) | The Linux program that runs inside WSL. The app carries it and installs it | Files and watching; search is next |
 | `workbench`, `search`, `git`, `lsp`, `terminal`, `fuzzy`, `exthost`, `ai` | See the [design document](docs/design/XSCode%20design%20document.md#crates) | Empty |
 
 [`vendor/gpui_platform_windows`](vendor/gpui_platform_windows) is GPUI's Windows backend with two
@@ -156,7 +157,7 @@ has the details.
 | M1 | Foundation: editing, files, settings, find and replace, auto-save | Done: 9 of 9 phases |
 | M2 | Syntax highlighting, folding, VS Code color and icon themes | Done |
 | M3 | Workbench: explorer, tabs, splits, command palette, search | Done |
-| M4 | WSL agent | In progress: 2 of 8 phases done |
+| M4 | WSL agent | In progress: 3 of 8 phases done |
 | M5 | Language servers, after which it should be usable every day | |
 | M6 | Terminal | |
 | M7 | Git | |
diff --git a/docs/design/XSCode design document.md b/docs/design/XSCode design document.md
index 7f35e44..b27836e 100644
--- a/docs/design/XSCode design document.md	
+++ b/docs/design/XSCode design document.md	
@@ -160,7 +160,7 @@ Every operation that touches the workspace goes through one `Backend` trait, fro
 - The UI never knows which backend it is talking to. No `if wsl` in UI code.
 - All calls are async and cancellable. The UI thread never waits on a backend.
 - One message protocol for every remote transport: length-prefixed binary frames of MessagePack, with request ids, streaming responses and cancellation.
-- **The protocol, as built in P27** (`crates/backend/src/protocol`): a frame has a header of 13 bytes (size, kind, request id) and up to 1 GiB of MessagePack with field names, so a field can be added without a new version. A request is a Rust type with the name of its method; its answer is any number of items, then a reply or an error. Dropping the answer cancels the request in the agent. A request that the agent does not know or that panics ends alone, not the connection. The agent stops making items while the connection is behind. A frame is not cut up, so a large one holds up the others: large files are to be read in parts (P29).
+- **The protocol, as built in P27** (`crates/backend/src/protocol`): a frame has a header of 13 bytes (size, kind, request id) and up to 1 GiB of MessagePack with field names, so a field can be added without a new version. A request is a Rust type with the name of its method; its answer is any number of items, then a reply or an error. Dropping the answer cancels the request in the agent. A request that the agent does not know or that panics ends alone, not the connection. The agent stops making items while the connection is behind. A frame is not cut up, so a large one holds up the others: large files are read and written in parts (P29).
 - The protocol is versioned. App and agent check versions in the handshake, and the app upgrades the agent when they differ. Another version of the protocol is refused by both sides; another version of the program is only told, for the upgrade (P28).
 - Calls are added to the trait in the phase that first uses them. P09 has `read` and `write` for whole files. They return boxed futures, so the trait needs no async runtime; `LocalBackend` does its work on the thread that polls them.
 
@@ -174,6 +174,7 @@ WSL is the primary way of working, not an add-on: the code lives in the distro,
 - Installed by the app on first connect to `~/.xscode-server/<version>-<hash>/agent` and replaced automatically when the app updates. Old versions are cleaned up.
 - Started with `wsl.exe -d <distro> --cd ~ --exec /bin/sh -c <script>`. One agent per distro, shared by all windows on that distro.
 - **The agent, as built in P28** (`crates/backend/src/remote.rs`, `crates/agent`): `app.exe` carries the agent, about 1 MB, which its build script builds. The hash is that of the program, so an app only ever meets the agent it carries, and an upgrade is an agent that is not there yet. The script starts the agent or says that it is missing or has the wrong size; the app then sends it over standard input, and it gets its name only when it is whole. Installations take turns, with `flock`. A new distro takes one to three seconds, and one that has the agent 0.1 to 0.2 s. Errors of `wsl.exe` and the shell are shown in their own words. Sharing one agent between windows comes with the windows on a distro (P31).
+- **Remote files and watching, as built in P29** (`crates/backend/src/remote/`, `places.rs`, `wsl.rs`, `watch/`): the app writes a path in a distro as Windows does, `\\wsl.localhost\<distro>\home\me`, and only `Places`, the backend of the window, looks at it: it gives the call to `LocalBackend` or to the `RemoteBackend` of that distro. So the UI does not know where a file is. `RemoteBackend` connects at the first call, and again at the next call after the connection was closed. Its calls are those of `Backend`; the agent answers them with a `LocalBackend` of its own. Files go in parts of 256 KB. Names that Windows does not allow are shown as WSL shows them. What goes from one place to another is read here and written there. There is no recycle bin in a distro, so delete asks whether it is for good, as VS Code does. On Linux each folder is watched by itself, without those whose content is excluded, by `files.watcherExclude` or because it is in a package of `node_modules` or a folder of `target`. At the limit of the system the rest is still watched, and VS Code's warning shows. Search still reads through `\\wsl.localhost` until P30.
 - Transport: stdio through `wsl.exe` first. Later, Hyper-V sockets (AF\_VSOCK), a direct host-to-VM socket that doesn't depend on WSL networking mode.
 
 ### Features that make it feel local
diff --git a/docs/reference/dev-environment.md b/docs/reference/dev-environment.md
index 6184eb8..b55308d 100644
--- a/docs/reference/dev-environment.md
+++ b/docs/reference/dev-environment.md
@@ -56,7 +56,7 @@ Enter-VsDevShell -VsInstallPath 'C:\Program Files (x86)\Microsoft Visual Studio\
 cargo run -p app                                      # the GPUI window
 cargo build -p agent --target x86_64-unknown-linux-musl   # the agent alone
 scripts/test-linux.ps1 -Distro Ubuntu-24.04 -Package agent   # its Linux tests, in a distro
-scripts/check-wsl-agent.ps1                           # install and upgrade it in a new distro
+scripts/check-wsl-agent.ps1                           # install, upgrade and use it in a new distro
 ```
 
 `app` builds the agent too, as a release, and carries it. Rust's own `rust-lld` and musl link it, so
````

- [ ] **Step 5: Commit**

```powershell
git add -A
git commit -m "docs: files in WSL"
```

- [ ] **Step 6: Run what CI runs, and remove the distro**

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo deny check bans licenses sources
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --no-fail-fast
foreach ($package in 'backend', 'agent', 'state') { scripts/test-linux.ps1 -Distro xscode-p29 -Package $package }
wsl.exe --unregister xscode-p29
Remove-Item -Recurse "$env:TEMP\xscode-p29"
wsl.exe --list
```

Expect: all clean but for the known failure in the starting state. The list has no `xscode` distro any more.

- [ ] **Step 7: Open the pull request**

```powershell
git push -u origin feat/p29-remote-files
gh pr create --title "feat(backend): P29, remote files and watching" --body-file <a file outside the repo>
```

The body says how a WSL folder is opened, what is not watched, that search still goes through Windows, and how it was tested. Wait for `fmt`, `linux`, `windows` and `deny`. New ground for `linux`: the inotify tests on Ubuntu, which read `/proc/self/fdinfo`.

- [ ] **Step 8: Ask the user to try it, and before merging**

This is the only check of "feels the same" with the real window, and it is the user's to make: it installs the agent in their distro. Give them this, with a project of theirs:

```powershell
cargo run --release -p app -- \\wsl.localhost\Ubuntu-24.04\home\<user>\<project>
```

To look at: the tree shows, a file opens and saves, a file made in the distro's shell shows within a second, Delete asks whether it is for good. Then ask whether to merge. After the merge (`gh pr merge --squash --delete-branch`), run `git fetch --prune` and delete the local branch.

---

## Done when

- A folder in a distro opens from the command line, Open Folder, Open Recent and at the next start, and the user finds that editing in it feels as on a local one.
- `scripts/check-wsl-agent.ps1` passes, with files written, read, copied, listed and watched in a distro that has never seen the app.
- `node_modules`, `target` and `.git/objects` take no watches beyond their first level, and the limit of inotify gives a warning and not a stop.
- The Linux tests pass in a distro and in CI's `linux` job. On Windows nothing fails that did not fail before.
- Clippy, `cargo fmt --check`, `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` are clean.

## Not in this phase

- Search and Go to File in the agent: P30. Until then they read through `\\wsl.localhost`.
- A list of distros, the distro in the title and status bar, Linux paths in Copy Path and labels, and one agent for several windows: P31.
- The environment of the login shell: P33. Connecting and watching again by itself after `wsl --shutdown` or sleep: P34. Until then the next call connects again, and opening the folder again watches it.
- inotify on `/mnt/c`, which Linux does not tell of changes made by Windows.
- Linux' own rules for new names in the explorer. Those of Windows apply.
- SSH and containers: P64 and P65.

## Self-review

1. **Spec coverage.** `RemoteBackend` file operations: Task 3, in use from Task 4. inotify with default excludes: Task 2, `.git/objects` by `files.watcherExclude`. The warning at the limit: Tasks 2 and 5. "Feels the same": Task 5's tests, Task 6's script, and the user in Task 6.
2. **Placeholders.** None in the code. The body of the pull request is written when it is opened, and `<user>` and `<project>` are the user's.
3. **Names.** The blocks are the commits' own code, so the names agree. `lib.rs` and `watch.rs` grow in Tasks 1 to 4.
4. **Order.** Each block applies to the tree after the block before it, and each implementation commit passes Clippy. Task 2's distro serves Tasks 3, 4 and 6.

## Changes made while building

The blocks above went in as they are. A code review of the whole branch then led to these fixes, each with a test that failed before it:

- **Copy and move between Windows and WSL could lose files.** The old target was deleted before the source was read. The copy is now made beside the target, and takes its place when it is whole. This differs from VS Code's `doMoveCopy`.
  - `C:\a` and `/mnt/c/a` in a distro are one file. `Places` finds that out by looking for the copy from the other side, as the place of a drive in a distro can be changed. A folder that would go into itself this way is an error.
  - Two names that differ only in case were written to one file on Windows. That is an error now, and so is a link to nothing; the error names the file.
- **`LocalBackend` moves across file systems**, as from `/mnt/c` to `/home`. Links stay links on Linux. What a move or copy replaces comes back when it fails.
- **Devices and pipes are not read**: a picture that is a link to `/dev/zero` would have filled the memory of the agent.
- **After inotify lost track, a folder made again was not watched.**
- **Go to File lists the folder again when all of it may have changed**, as the first changes of a remote watch say.
- **A folder has one id however its distro is written**, and `\\wsl$` becomes `\\wsl.localhost`.
- **A start without a connection forgot the open tabs of the folder.** They are kept, and the files after the first one do not each wait for a connection.
- **The settings of a folder in a distro that does not answer held up all other work**, and closing the window. They are read apart from it now. Opening the kept tabs still waits for the distro, at most a minute.
- **A watch that failed before the folder was read was not told.** It is now, or starts again when there is a connection.

Left as it is: a link to a folder that it is in is copied some 40 levels deep until Linux refuses, and the copy then fails, as in VS Code.
