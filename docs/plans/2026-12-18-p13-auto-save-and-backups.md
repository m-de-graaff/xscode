# P13 Auto-Save and Backups Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Files save themselves as VS Code's `files.autoSave` says, and unsaved text survives the app: closing the window keeps it without asking, and killing the process loses no edits, as VS Code's hot exit.

**Architecture:** The `state` crate gets `backup.rs`, a port of the file format of VS Code's `workingCopyBackupService.ts`: one file per unsaved text under `<user data>/Backups/main/<scheme>/<hash>`, whose first line names the text and its meta, then the text. In `ui`, `files/auto_save.rs` follows `editorAutoSave.ts` and `workingCopyBackupTracker.ts`: after every change of the text it starts the auto-save timer (`afterDelay`) and the backup timer (1 s, or 2 s while files save themselves often), saves when the editor or the window loses the focus (`onFocusChange`, `onWindowChange`), deletes the backup when the text is saved, writes it when the window closes instead of asking, and shows it again at the next start. The `encoding` crate gets a name for each encoding, so a backup of a file keeps it; `settings` reads `files.autoSave`, `files.autoSaveDelay` and `files.hotExit`.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `encoding`, `state`, `settings` and `ui` crates. No new dependency.

**Design source:** `docs/design/XSCode design document.md`: P13 row ("Auto-save modes, hot-exit backups" / "Killing the process loses no edits"), Features ("auto-save (delay, focus change)"), Resilience ("keep hot-exit backups of unsaved edits on the Windows side") and the architecture drawing ("local state: backups, history").

## Decisions made while planning

From the design document and VS Code's source. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **Auto-save modes** | `files.autoSave` `off` (default, as on desktop), `afterDelay`, `onFocusChange` and `onWindowChange`, and `files.autoSaveDelay` (default 1000 ms; a negative value is the default). `afterDelay` saves `autoSaveDelay` after the last change of the text, as `EditorAutoSave` (every change starts the timer again). `onFocusChange` saves when the focus leaves the editor (`on_focus_out`, so the find widget inside the editor does not count, as VS Code's editor blur) and when the window loses the focus; `onWindowChange` only for the window. Turning auto-save on saves at once. `autoSaveWorkspaceFilesOnly` and `autoSaveWhenNoErrors` wait for folders (P21) and diagnostics (M5). |
| What is not saved without asking | Untitled text, as in VS Code. Files whose bytes were not all valid text: saving loses them, which the save that is asked for warns about first; VS Code has no such files, it reads them as UTF-8 with replacement characters. |
| A failed auto-save | Asks nothing and shows nothing; the title keeps its dot. No auto-save follows until a save the user asked for works, as VS Code's error mode. VS Code shows a notification; this app has no notifications yet (P20 has the status bar). |
| Backups while typing | One second after the last change of the text, two while `afterDelay` saves at most a second after a change (`hasShortAutoSaveDelay`), as `DEFAULT_BACKUP_SCHEDULE_DELAYS`. The backup goes when the text is the saved one again: saved, or undone to it. Written in the background, to another file first and then renamed, so a backup is whole or not there. |
| Backup format | VS Code's: `<scheme>/<hash>` with VS Code's 32-bit hash of the file's path (`hashIdentifier`, its test values are ported), a first line `<uri> <json meta>`, then the text in UTF-8 with its own line endings. The folder is `Backups/main`, as there is one window; VS Code names an empty window's folder after the time it opened. Meta: `mtime` and `size` as VS Code, and `encoding`, which VS Code finds again from the file instead. |
| `files.hotExit` | `off`, `onExit` (default) and `onExitAndWindowClose`. Closing the only window quits the app, and VS Code then backs up on Windows with either; so both keep a backup when the window closes with unsaved text, and ask nothing. With auto-save on, files save first. `off` asks as before. If the backup fails: VS Code's question, "OK" (stay) or "Quit Anyway". |
| Windows ends the session | The backup is written at once, while the app quits (`on_app_quit`), as the window placement since P05. |
| Killing the process | Loses at most the last second of typing, as in VS Code: what the backup timer wrote is there. `scripts/check-hot-exit.ps1` checks it on the real app. |
| The next start | Shows the newest backup, unsaved; with a file on the command line, its backup if it has one, else the file. A file is not read for its backup: if it changed since, saving says so and asks before it overwrites, as VS Code (its conflict shows at save time too). Backups that are not shown stay for a later start, as VS Code keeps backups it did not restore. |
| Two apps on one user data folder | Only the app that has the folder's `state.redb` open keeps backups; the second app asks on close, as before. |
| Untitled text | Its backup is `untitled:Untitled-1`, and it comes back as `Untitled-1`. Clearing untitled text does not make it clean, unlike VS Code. |

## VS Code tests not ported

- `workingCopyBackupService.test.ts`: the hash tests with a type id, the custom-scheme resource tests, and the tests of the backup model, cancellation and the I/O queue. Ported, in `crates/state`: the hash values without a type id, "text file (with meta)", whitespace and Unicode in the name, the meta that is too large or broken, and the invalid backups (empty, no first line).
- `workingCopyBackupTracker.test.ts` (both): they run the workbench's lifecycle service with several editors and windows. Their cases that apply to one window (back up on close, ask when hot exit is off, save first with auto-save, discard on save) are tests of this app's own in `files/auto_save/tests.rs`.
- `editorAutoSave.test.ts`: its two cases ("after short delay", "on focus change") are covered by `after_a_delay_the_file_saves_itself_after_the_last_change` and `the_editor_losing_the_focus_saves_on_focus_change`.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `encoding`, `state` and `settings` stay UI-free and build on Linux.
- The UI thread never waits for a file, except for the backup while Windows ends the session.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- The user allowed opening and merging the PR once CI passes (2026-12-18).

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `129c7ad` (P12). |
| `crates/ui/src/files.rs` | One `Document` per window. `may_close` asks Save, Don't Save or Cancel for unsaved text; `write` saves and keeps `on_disk` (`Expected::Same(FileStat)`) for the change check. `Shell::start` runs work one after another. |
| `crates/state` | `StateStore` on `state.redb`, which fails to open while another app has it (`DatabaseAlreadyOpen`); then `Shell::store` is `None`. |
| `crates/encoding` | `Encoding` has `Display` names (`UTF-8`, `windows-1252`) but no way back from a name. |
| `crates/backend` | `LocalBackend::write` with `Expected::Same` fails with `Changed` only when the file is newer and its size differs: a time kept to the millisecond still matches. |
| GPUI | `Context::on_focus_out` and `observe_window_activation` report focus changes when an active window draws; `Context::on_app_quit` runs when Windows ends the session. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/encoding/src/lib.rs` | `Encoding::id` and `Encoding::from_id` |
| `crates/state/src/backup.rs` (new) | `Resource`, `hash`, `Meta`, `Backup`, `Backups`: the backup files |
| `crates/state/tests/backups.rs` (new) | Writing, reading, listing and deleting backups |
| `crates/settings/src/values.rs` | `FileOptions`, `AutoSave`, `HotExit` and their settings |
| `crates/ui/src/files/auto_save.rs` (new) | Auto-save, backups while typing, backup on close and on quit, restore at start |
| `crates/ui/src/files/auto_save/tests.rs` (new) | The tests of all of that, in a test window |
| `crates/ui/src/files.rs` | The new `Document` fields; `may_close` backs up instead of asking |
| `crates/ui/src/shell.rs`, `lib.rs`, `user_files.rs` | Window focus, `on_app_quit`, `open_or_restore` at start, turning auto-save on |
| `scripts/check-hot-exit.ps1` (new) | The "done when" on the real app |

---

### Task 1: A name to keep an encoding by

**Files:**
- Modify: `crates/encoding/src/lib.rs`
- Test: `crates/encoding/tests/encoding.rs`

**Interfaces:**
- Consumes: `Encoding` as it is on `main`.
- Produces: `Encoding::id(self) -> String` (`utf8`, `utf8bom`, `utf16le`, `utf16lebom`, `utf16be`, `windows-1252`, `shift_jis` and so on) and `Encoding::from_id(id: &str) -> Option<Encoding>`.

- [ ] **Step 1: Write the failing test**

`crates/encoding/tests/encoding.rs`:

```diff
diff --git a/crates/encoding/tests/encoding.rs b/crates/encoding/tests/encoding.rs
index 1822056..4f6dc73 100644
--- a/crates/encoding/tests/encoding.rs
+++ b/crates/encoding/tests/encoding.rs
@@ -156,3 +156,33 @@ proptest! {
         }
     }
 }
+
+#[test]
+fn an_encoding_is_found_again_by_its_id() {
+    let mut ids = Vec::new();
+    for name in [
+        "some_utf8.css",
+        "some.css.qwoff",
+        "some_utf16le.css",
+        "utf16_be_nobom.txt",
+        "some.cp1252.txt",
+        "some.shiftjis.txt",
+    ] {
+        let encoding = decode(fixture(name)).unwrap().encoding;
+        assert_eq!(Encoding::from_id(&encoding.id()), Some(encoding), "{name}");
+        ids.push(encoding.id());
+    }
+    assert_eq!(
+        ids,
+        [
+            "utf8",
+            "utf8bom",
+            "utf16lebom",
+            "utf16be",
+            "windows-1252",
+            "shift_jis"
+        ]
+    );
+    assert_eq!(Encoding::from_id("klingon"), None);
+    assert_eq!(Encoding::from_id("windows-1252bom"), None);
+}
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p encoding an_encoding_is_found_again_by_its_id`
Expect: a build error, `no function or associated item named from_id`.

- [ ] **Step 3: Implement**

`crates/encoding/src/lib.rs`:

```diff
diff --git a/crates/encoding/src/lib.rs b/crates/encoding/src/lib.rs
index ed2c99e..927f423 100644
--- a/crates/encoding/src/lib.rs
+++ b/crates/encoding/src/lib.rs
@@ -72,6 +72,34 @@ impl Encoding {
         self.bom
     }
 
+    /// A name to keep the encoding by, such as `utf8`, `utf8bom` or `windows-1252`.
+    pub fn id(self) -> String {
+        let name = match self.charset {
+            Charset::Utf8 => "utf8",
+            Charset::Utf16Le => "utf16le",
+            Charset::Utf16Be => "utf16be",
+            Charset::Legacy(encoding) => encoding.name(),
+        };
+        let bom = if self.bom { "bom" } else { "" };
+        format!("{}{bom}", name.to_ascii_lowercase())
+    }
+
+    /// The encoding of an [`Encoding::id`]. `None` for a name this app does not know.
+    pub fn from_id(id: &str) -> Option<Self> {
+        let (name, bom) = match id.strip_suffix("bom") {
+            Some(name) => (name, true),
+            None => (id, false),
+        };
+        let charset = match name {
+            "utf8" => Charset::Utf8,
+            "utf16le" => Charset::Utf16Le,
+            "utf16be" => Charset::Utf16Be,
+            _ if bom => return None,
+            _ => Charset::Legacy(encoding_rs::Encoding::for_label(name.as_bytes())?),
+        };
+        Some(Self { charset, bom })
+    }
+
     /// The bytes of a file with this text, which comes in pieces.
     pub fn encode<'a>(
         self,
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p encoding`
Expect: all pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/encoding
git commit -m "feat(encoding): a name to keep an encoding by"
```

---

### Task 2: Backups of unsaved text, in VS Code's format

**Files:**
- Create: `crates/state/src/backup.rs`
- Modify: `crates/state/src/lib.rs`
- Test: `crates/state/tests/backups.rs` (new), and the tests at the bottom of `backup.rs`

**Interfaces:**
- Consumes: nothing new; `serde` and `serde_json` are already dependencies of `state`.
- Produces:
  - `BACKUPS_DIR: &str` (`"Backups"`)
  - `Resource { File(PathBuf), Untitled(String) }` with `to_uri(&self) -> String`, `from_uri(&str) -> Option<Resource>` and `hash(&self) -> String`
  - `hash(text: &str) -> String`: VS Code's `hash(text).toString(16)`
  - `Meta { mtime: Option<u64>, size: Option<u64>, encoding: Option<String>, type_id: String }` (serde, `Default`)
  - `Backup { resource: Resource, meta: Meta, text: String }`
  - `Backups::new(user_data_dir: &Path) -> Backups`, and on it `path(&Resource) -> PathBuf`, `write(&Resource, &Meta, text: impl IntoIterator<Item = &str>) -> io::Result<()>`, `read(&Path) -> Option<Backup>`, `read_of(&Resource) -> Option<Backup>`, `list() -> Vec<Backup>` (newest first) and `discard(&Resource) -> io::Result<()>`

- [ ] **Step 1: Write the failing tests**

`crates/state/tests/backups.rs` (new):

```rust
//! Writing and reading backups. Partly ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft
//! Corporation): `src/vs/workbench/services/workingCopy/test/electron-browser/workingCopyBackupService.test.ts`.

use std::fs;
use std::path::PathBuf;

use state::{Backup, Backups, Meta, Resource};
use tempfile::{TempDir, tempdir};

fn backups() -> (TempDir, Backups) {
    let dir = tempdir().unwrap();
    let backups = Backups::new(dir.path());
    (dir, backups)
}

fn file(name: &str) -> Resource {
    let root = if cfg!(windows) { "c:\\" } else { "/" };
    Resource::File(PathBuf::from(format!("{root}{name}")))
}

#[test]
fn text_file_with_meta() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let meta = Meta {
        mtime: Some(1_000),
        size: Some(4),
        encoding: Some("utf8".into()),
        ..Meta::default()
    };
    backups.write(&resource, &meta, ["te", "st"]).unwrap();
    let path = backups.path(&resource);
    assert!(path.ends_with(PathBuf::from("file").join(resource.hash())));
    let written = fs::read_to_string(&path).unwrap();
    let expected = format!(
        "{} {{\"mtime\":1000,\"size\":4,\"encoding\":\"utf8\",\"typeId\":\"\"}}\ntest",
        resource.to_uri()
    );
    assert_eq!(written, expected);
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(
        backup,
        Backup {
            resource,
            meta,
            text: "test".into()
        }
    );
}

#[test]
fn untitled_text_without_meta() {
    let (_dir, backups) = backups();
    let resource = Resource::Untitled("Untitled-1".into());
    backups
        .write(&resource, &Meta::default(), ["a\r\nb\n"])
        .unwrap();
    let written = fs::read_to_string(backups.path(&resource)).unwrap();
    assert_eq!(written, "untitled:Untitled-1 {\"typeId\":\"\"}\na\r\nb\n");
    assert_eq!(backups.read_of(&resource).unwrap().text, "a\r\nb\n");
}

#[test]
fn whitespace_and_unicode_in_the_name() {
    let (_dir, backups) = backups();
    for name in ["Foo \n Bar", "Foo 🚀 Bar"] {
        let resource = file(name);
        backups
            .write(&resource, &Meta::default(), ["test"])
            .unwrap();
        let backup = backups.read_of(&resource).unwrap();
        assert_eq!(backup.resource, resource);
        assert_eq!(backup.text, "test");
    }
}

#[test]
fn a_backup_replaces_the_one_before() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups.write(&resource, &Meta::default(), ["one"]).unwrap();
    backups.write(&resource, &Meta::default(), ["two"]).unwrap();
    assert_eq!(backups.read_of(&resource).unwrap().text, "two");
    assert_eq!(backups.list().len(), 1);
}

#[test]
fn too_large_meta_is_left_out() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let meta = Meta {
        encoding: Some("x".repeat(10_000)),
        ..Meta::default()
    };
    backups.write(&resource, &meta, ["test"]).unwrap();
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(backup.meta, Meta::default());
    assert_eq!(backup.text, "test");
}

#[test]
fn broken_meta_is_no_meta() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups
        .write(&resource, &Meta::default(), ["test"])
        .unwrap();
    let path = backups.path(&resource);
    fs::write(&path, format!("{} {{broken\ntest", resource.to_uri())).unwrap();
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(backup.meta, Meta::default());
    assert_eq!(backup.text, "test");
}

#[test]
fn invalid_backups_are_ignored() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups
        .write(&resource, &Meta::default(), ["test\nand more stuff"])
        .unwrap();
    let path = backups.path(&resource);
    // Empty.
    fs::write(&path, "").unwrap();
    assert_eq!(backups.read_of(&resource), None);
    // No first line.
    fs::write(&path, "testand more stuff").unwrap();
    assert_eq!(backups.read_of(&resource), None);
    assert!(backups.list().is_empty());
}

#[test]
fn discarded_backups_are_gone() {
    let (_dir, backups) = backups();
    let resource = Resource::Untitled("Untitled-1".into());
    backups.discard(&resource).unwrap();
    backups
        .write(&resource, &Meta::default(), ["test"])
        .unwrap();
    backups.discard(&resource).unwrap();
    assert_eq!(backups.read_of(&resource), None);
    assert!(backups.list().is_empty());
}

#[test]
fn the_list_has_the_newest_first() {
    let (_dir, backups) = backups();
    let (a, b) = (file("a.txt"), Resource::Untitled("Untitled-1".into()));
    backups.write(&a, &Meta::default(), ["a"]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    backups.write(&b, &Meta::default(), ["b"]).unwrap();
    let texts: Vec<String> = backups
        .list()
        .into_iter()
        .map(|backup| backup.text)
        .collect();
    assert_eq!(texts, ["b", "a"]);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p state --test backups`
Expect: a build error, `unresolved imports state::Backup, state::Backups, state::Meta, state::Resource`.

- [ ] **Step 3: Implement**

The tests at the bottom of `backup.rs` check the hash values of VS Code's `workingCopyBackupService.test.ts` ("If these hashes change people will lose their backed up files").

`crates/state/src/backup.rs` (new):

```rust
//! Backups of text that is not saved, for hot exit. Follows the file format of VS Code 1.150.0's
//! `src/vs/workbench/services/workingCopy/common/workingCopyBackupService.ts`: one file per text,
//! `<folder>/<scheme>/<hash>`, whose first line names the text and its meta, and the text after
//! it in UTF-8.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The backups folder's name in the user data folder.
pub const BACKUPS_DIR: &str = "Backups";

/// The folder of the main window's backups, in [`BACKUPS_DIR`]. VS Code names an empty window's
/// folder after the time it opened; this app has one window.
const MAIN_WINDOW: &str = "main";

/// `PREAMBLE_MAX_LENGTH`: a first line this long or longer goes without its meta.
const PREAMBLE_MAX_LENGTH: usize = 10_000;

/// What a backup is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    /// A file, by its absolute path.
    File(PathBuf),
    /// Text that is in no file, by its name, such as `Untitled-1`.
    Untitled(String),
}

impl Resource {
    fn scheme(&self) -> &'static str {
        match self {
            Resource::File(_) => "file",
            Resource::Untitled(_) => "untitled",
        }
    }

    /// `URI.fsPath`, which VS Code hashes for files and untitled text.
    fn fs_path(&self) -> String {
        match self {
            Resource::File(path) => {
                let path = path.to_string_lossy();
                if cfg!(windows) {
                    lower_drive(&path.replace('/', "\\"))
                } else {
                    path.into_owned()
                }
            }
            Resource::Untitled(name) => name.clone(),
        }
    }

    /// `URI.toString()`, the first part of a backup's first line.
    pub fn to_uri(&self) -> String {
        match self {
            Resource::File(path) => {
                let path = path.to_string_lossy().replace('\\', "/");
                let path = lower_drive(&path);
                let path = if path.starts_with('/') {
                    path
                } else {
                    format!("/{path}")
                };
                format!("file://{}", encode(&path))
            }
            Resource::Untitled(name) => format!("untitled:{}", encode(name)),
        }
    }

    /// The other way round. `None` for what this app does not back up.
    pub fn from_uri(uri: &str) -> Option<Self> {
        if let Some(path) = uri.strip_prefix("file://") {
            let path = decode(path)?;
            // `/c:/a` is `c:\a` on Windows.
            let windows = path.len() > 2 && path.as_bytes()[2] == b':';
            let path = if cfg!(windows) && windows {
                path[1..].replace('/', "\\")
            } else {
                path
            };
            Some(Resource::File(PathBuf::from(path)))
        } else {
            uri.strip_prefix("untitled:")
                .and_then(decode)
                .map(Resource::Untitled)
        }
    }

    /// `hashIdentifier` without a type id: the backup's file name.
    pub fn hash(&self) -> String {
        hash(&self.fs_path())
    }
}

/// A drive letter is lower case in a VS Code URI.
fn lower_drive(path: &str) -> String {
    let bytes = path.as_bytes();
    let at = usize::from(bytes.first() == Some(&b'/'));
    if bytes.len() > at + 1 && bytes[at].is_ascii_alphabetic() && bytes[at + 1] == b':' {
        let mut path = path.to_owned();
        path[at..=at].make_ascii_lowercase();
        path
    } else {
        path.to_owned()
    }
}

/// Percent-encodes all but the characters that VS Code's `encodeURIComponentFast` keeps in a path.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                encoded.push(char::from(byte));
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        if byte == b'%' {
            let hex = after.get(..2)?;
            bytes.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            rest = &after[2..];
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    String::from_utf8(bytes).ok()
}

/// `hash(text).toString(16)` from VS Code's `src/vs/base/common/hash.ts`: a 32-bit hash of the
/// UTF-16 units, negative ones with a `-`.
pub fn hash(text: &str) -> String {
    let step = |hash: i32, value: i32| hash.wrapping_mul(31).wrapping_add(value);
    let mut hash = step(0, 149_417);
    for unit in text.encode_utf16() {
        hash = step(hash, i32::from(unit));
    }
    if hash < 0 {
        format!("-{:x}", hash.unsigned_abs())
    } else {
        format!("{hash:x}")
    }
}

/// What a backup of a file knows about the file when the backup was made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// When the file was changed last, in milliseconds since 1970, as VS Code's `mtime`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// The file's encoding, by its `files.encoding` name. VS Code finds it again from the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    /// Always empty: text files have no type id.
    #[serde(rename = "typeId", default)]
    pub type_id: String,
}

/// A backup as it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub resource: Resource,
    pub meta: Meta,
    pub text: String,
}

/// The backups of the main window.
#[derive(Debug, Clone)]
pub struct Backups {
    folder: PathBuf,
}

impl Backups {
    /// The backups in a user data folder. Nothing is created until a backup is written.
    pub fn new(user_data_dir: &Path) -> Self {
        Self {
            folder: user_data_dir.join(BACKUPS_DIR).join(MAIN_WINDOW),
        }
    }

    /// `toBackupResource`: where the backup of `resource` is.
    pub fn path(&self, resource: &Resource) -> PathBuf {
        self.folder.join(resource.scheme()).join(resource.hash())
    }

    /// Writes the backup of a text, in place of the one before. The text is written to another
    /// file first, so a backup is whole or not there.
    pub fn write<'a>(
        &self,
        resource: &Resource,
        meta: &Meta,
        text: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<()> {
        let path = self.path(resource);
        let folder = path.parent().unwrap_or(&self.folder);
        fs::create_dir_all(folder)?;
        let mut preamble = resource.to_uri();
        let meta = serde_json::to_string(meta).map_err(io::Error::other)?;
        if preamble.len() + 1 + meta.len() < PREAMBLE_MAX_LENGTH {
            preamble.push(' ');
            preamble.push_str(&meta);
        }
        preamble.push('\n');
        let temp = path.with_extension("tmp");
        {
            let mut file = io::BufWriter::new(fs::File::create(&temp)?);
            file.write_all(preamble.as_bytes())?;
            for chunk in text {
                file.write_all(chunk.as_bytes())?;
            }
            file.into_inner()
                .map_err(|err| err.into_error())?
                .sync_all()?;
        }
        fs::rename(&temp, &path)
    }

    /// Reads a backup. `None` when there is none, or when it is not a backup: empty, or without
    /// a first line that names a text.
    pub fn read(&self, path: &Path) -> Option<Backup> {
        let bytes = fs::read(path).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let (preamble, text) = text.split_once('\n')?;
        let (uri, meta) = match preamble.split_once(' ') {
            Some((uri, meta)) if !uri.is_empty() => (uri, Some(meta)),
            _ => (preamble, None),
        };
        let resource = Resource::from_uri(uri)?;
        // Meta that does not parse is no meta, as in VS Code.
        let meta = meta
            .and_then(|meta| serde_json::from_str(meta).ok())
            .unwrap_or_default();
        Some(Backup {
            resource,
            meta,
            text: text.to_owned(),
        })
    }

    /// Reads the backup of `resource`, if there is one.
    pub fn read_of(&self, resource: &Resource) -> Option<Backup> {
        self.read(&self.path(resource))
            .filter(|backup| backup.resource.fs_path() == resource.fs_path())
    }

    /// The backups there are, newest first.
    pub fn list(&self) -> Vec<Backup> {
        let mut found = Vec::new();
        for scheme in ["file", "untitled"] {
            let Ok(entries) = fs::read_dir(self.folder.join(scheme)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "tmp") {
                    continue;
                }
                let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
                if let Some(backup) = self.read(&path) {
                    found.push((modified, backup));
                }
            }
        }
        found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        found.into_iter().map(|(_, backup)| backup).collect()
    }

    /// `discardBackup`. Missing backups are no error.
    pub fn discard(&self, resource: &Resource) -> io::Result<()> {
        match fs::remove_file(self.path(resource)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hashes from VS Code's `workingCopyBackupService.test.ts`. "If these hashes change
    /// people will lose their backed up files."
    #[test]
    fn hashes_are_vs_codes() {
        assert_eq!(Resource::Untitled("Untitled-1".into()).hash(), "-7f9c1a2e");
        assert_eq!(hash("\\foo"), "20ffaa13");
        assert_eq!(hash("/foo"), "20eb3560");
        assert_eq!(hash("vscode-custom:somePath"), "-44972d98");
    }

    #[cfg(windows)]
    #[test]
    fn files_are_hashed_and_named_as_in_vs_code() {
        let resource = Resource::File(PathBuf::from(r"C:\Foo \n Bar"));
        assert_eq!(resource.fs_path(), r"c:\Foo \n Bar");
        let resource = Resource::File(PathBuf::from("C:\\Foo \n Bar"));
        assert_eq!(resource.to_uri(), "file:///c%3A/Foo%20%0A%20Bar");
        assert_eq!(
            Resource::from_uri(&resource.to_uri()),
            Some(Resource::File(PathBuf::from("c:\\Foo \n Bar")))
        );
    }

    #[test]
    fn untitled_text_round_trips() {
        let resource = Resource::Untitled("Untitled-1".into());
        assert_eq!(resource.to_uri(), "untitled:Untitled-1");
        assert_eq!(Resource::from_uri("untitled:Untitled-1"), Some(resource));
    }
}
```

`crates/state/src/lib.rs`:

```diff
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index b98fb89..b0abc0a 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -1,9 +1,11 @@
-//! App state kept between runs: the main window's placement now; recent projects and the local
-//! history index later. UI-free, so it builds and is tested on Linux.
+//! App state kept between runs: the main window's placement and the backups of unsaved text now;
+//! recent projects and the local history index later. UI-free, so it builds and is tested on Linux.
 
+pub mod backup;
 pub mod store;
 pub mod window;
 
+pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
 pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
 pub use window::{
     DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p state`
Expect: all pass, among them the 9 of `backups.rs` and `hashes_are_vs_codes`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/state
git commit -m "feat(state): backups of unsaved text, in VS Code's format"
```

---

### Task 3: `files.autoSave`, `files.autoSaveDelay` and `files.hotExit`

**Files:**
- Modify: `crates/settings/src/values.rs`, `crates/settings/src/lib.rs`
- Test: the tests of `values.rs`

**Interfaces:**
- Consumes: `Settings` as it is on `main`.
- Produces: `Settings::files: FileOptions`; `FileOptions { auto_save: AutoSave, auto_save_delay: u64, hot_exit: HotExit }` (defaults `Off`, 1000, `OnExit`) with `short_auto_save_delay(&self) -> bool`; `AutoSave { Off, AfterDelay, OnFocusChange, OnWindowChange }`; `HotExit { Off, OnExit, OnExitAndWindowClose }`. All exported from `settings`.

- [ ] **Step 1: Write the failing tests**

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index ef3ed6d..824e220 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -241,6 +325,9 @@ mod tests {
             "editor.find.loop": false,
             "editor.find.closeOnResult": true,
             "files.eol": "\n",
+            "files.autoSave": "afterDelay",
+            "files.autoSaveDelay": 500,
+            "files.hotExit": "off",
         }"#;
         let expected = Settings {
             editor: EditorOptions {
@@ -275,6 +362,11 @@ mod tests {
                 },
             },
             eol: Eol::Lf,
+            files: FileOptions {
+                auto_save: AutoSave::AfterDelay,
+                auto_save_delay: 500,
+                hot_exit: HotExit::Off,
+            },
         };
         assert_eq!(Settings::parse(text), Ok(expected));
     }
@@ -328,4 +420,40 @@ mod tests {
         );
         assert_eq!(find.auto_find_in_selection, AutoFindInSelection::Always);
     }
+
+    #[test]
+    fn auto_save_and_hot_exit_take_vs_codes_values() {
+        let files = |text: &str| Settings::parse(text).unwrap().files;
+        assert_eq!(files("{}"), FileOptions::default());
+        let text =
+            r#"{ "files.autoSave": "onFocusChange", "files.hotExit": "onExitAndWindowClose" }"#;
+        assert_eq!(files(text).auto_save, AutoSave::OnFocusChange);
+        assert_eq!(files(text).hot_exit, HotExit::OnExitAndWindowClose);
+        assert_eq!(
+            files(r#"{ "files.autoSave": "onWindowChange" }"#).auto_save,
+            AutoSave::OnWindowChange
+        );
+        // Unknown values keep the default; a negative delay is the default.
+        assert_eq!(
+            files(r#"{ "files.autoSave": "sometimes" }"#).auto_save,
+            AutoSave::Off
+        );
+        assert_eq!(
+            files(r#"{ "files.autoSaveDelay": -5 }"#).auto_save_delay,
+            1000
+        );
+        assert_eq!(files(r#"{ "files.autoSaveDelay": 0 }"#).auto_save_delay, 0);
+    }
+
+    #[test]
+    fn backups_wait_longer_when_saves_come_often() {
+        let options = |auto_save, auto_save_delay| FileOptions {
+            auto_save,
+            auto_save_delay,
+            ..FileOptions::default()
+        };
+        assert!(options(AutoSave::AfterDelay, 1000).short_auto_save_delay());
+        assert!(!options(AutoSave::AfterDelay, 1001).short_auto_save_delay());
+        assert!(!options(AutoSave::OnFocusChange, 0).short_auto_save_delay());
+    }
 }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings`
Expect: a build error, `cannot find type FileOptions`.

- [ ] **Step 3: Implement**

`crates/settings/src/lib.rs`:

```diff
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 879e670..3da3481 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -12,5 +12,5 @@ pub use chord::{Chord, parse_chords};
 pub use keybindings::{Rule, default_rules, user_rules};
 pub use resolver::{Resolution, Resolver};
 pub use serde_json::Value;
-pub use values::Settings;
+pub use values::{AutoSave, FileOptions, HotExit, Settings};
 pub use when::{Context, When};
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index ef3ed6d..824e220 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -15,6 +15,7 @@ pub struct Settings {
     pub editor: EditorOptions,
     /// `files.eol`: for new files, and for files without a line break.
     pub eol: Eol,
+    pub files: FileOptions,
 }
 
 impl Default for Settings {
@@ -22,10 +23,63 @@ impl Default for Settings {
         Self {
             editor: EditorOptions::default(),
             eol: if cfg!(windows) { Eol::CrLf } else { Eol::Lf },
+            files: FileOptions::default(),
         }
     }
 }
 
+/// When files save themselves, and what is kept of unsaved text when the app quits. The settings
+/// of VS Code 1.150.0's `src/vs/workbench/contrib/files/browser/files.contribution.ts`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct FileOptions {
+    /// `files.autoSave`
+    pub auto_save: AutoSave,
+    /// `files.autoSaveDelay`, in milliseconds.
+    pub auto_save_delay: u64,
+    /// `files.hotExit`
+    pub hot_exit: HotExit,
+}
+
+impl Default for FileOptions {
+    fn default() -> Self {
+        Self {
+            auto_save: AutoSave::Off,
+            auto_save_delay: 1000,
+            hot_exit: HotExit::OnExit,
+        }
+    }
+}
+
+impl FileOptions {
+    /// `hasShortAutoSaveDelay`: saves come so often that backups wait longer, so they do not
+    /// race them.
+    pub fn short_auto_save_delay(&self) -> bool {
+        self.auto_save == AutoSave::AfterDelay && self.auto_save_delay <= 1000
+    }
+}
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum AutoSave {
+    Off,
+    /// `files.autoSaveDelay` after the last change.
+    AfterDelay,
+    /// When the editor or the window loses the focus.
+    OnFocusChange,
+    /// When the window loses the focus.
+    OnWindowChange,
+}
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum HotExit {
+    /// Ask to save unsaved text when the window closes.
+    Off,
+    /// Keep a backup of unsaved text when the app quits, and show it again at the next start.
+    /// Closing the only window quits the app.
+    OnExit,
+    /// The same, also when a window with a folder closes. With one window, as `OnExit`.
+    OnExitAndWindowClose,
+}
+
 impl Settings {
     /// Reads the text of `settings.json`. What is not in it, not known or not valid has its
     /// default. The error is for the user.
@@ -56,6 +110,36 @@ impl Settings {
                 Some("\r\n") => self.eol = Eol::CrLf,
                 _ => {}
             },
+            "files.autoSave" => {
+                let auto_save = match value.as_str() {
+                    Some("off") => Some(AutoSave::Off),
+                    Some("afterDelay") => Some(AutoSave::AfterDelay),
+                    Some("onFocusChange") => Some(AutoSave::OnFocusChange),
+                    Some("onWindowChange") => Some(AutoSave::OnWindowChange),
+                    _ => None,
+                };
+                set(&mut self.files.auto_save, auto_save);
+            }
+            // A negative delay is the default, as in `FilesConfigurationService`.
+            "files.autoSaveDelay" => set(
+                &mut self.files.auto_save_delay,
+                number(value).map(|delay| {
+                    if delay < 0.0 {
+                        1000
+                    } else {
+                        delay.min(1e12) as u64
+                    }
+                }),
+            ),
+            "files.hotExit" => {
+                let hot_exit = match value.as_str() {
+                    Some("off") => Some(HotExit::Off),
+                    Some("onExit") => Some(HotExit::OnExit),
+                    Some("onExitAndWindowClose") => Some(HotExit::OnExitAndWindowClose),
+                    _ => None,
+                };
+                set(&mut self.files.hot_exit, hot_exit);
+            }
             "editor.fontFamily" => set(&mut editor.font.family, text(value)),
             "editor.fontSize" => set(&mut editor.font.size, number(value).map(|n| n as f32)),
             "editor.fontWeight" => set(&mut editor.font.weight, weight(value)),
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass. `ui` builds unchanged: it uses `Settings::default()` and never builds a `Settings` field by field.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings
git commit -m "feat(settings): files.autoSave, autoSaveDelay and hotExit"
```

---

### Task 4: Auto-save, and hot exit with backups of unsaved text

**Files:**
- Create: `crates/ui/src/files/auto_save.rs`, `scripts/check-hot-exit.ps1`
- Modify: `crates/ui/src/files.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/user_files.rs`
- Test: `crates/ui/src/files/auto_save/tests.rs` (new)

**Interfaces:**
- Consumes: `Encoding::id`, `Encoding::from_id` (Task 1); `Backups`, `Backup`, `Meta`, `Resource` (Task 2); `FileOptions`, `AutoSave`, `HotExit` (Task 3); `files::write` and `files::open` from P09.
- Produces:
  - `Shell::backups: Option<Backups>`, `Shell::closed: bool`
  - `Shell::keep_backups_in(&mut self, user_data_dir: &Path)`, `Shell::open_or_restore(&mut self, file: Option<PathBuf>, window, cx)`, `Shell::window_deactivated(&mut self, window: &Window, cx)`, `Shell::back_up_now(&mut self, cx)`, `Shell::auto_save(&mut self, window: &Window, cx)` (crate-private)
  - `files::auto_save::{BACKUP_DELAY, BACKUP_DELAY_LONG}`: 1 s and 2 s
  - On `Document` (private): `save_failed`, `backed_up: Option<(Resource, u64)>`, `seen_version`, the two timer tasks, and the focus-out subscription

- [ ] **Step 1: Write the failing tests and the check**

`crates/ui/src/files/auto_save/tests.rs` (new):

```rust
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use backend::LocalBackend;
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use settings::{AutoSave, FileOptions, HotExit};
use state::{Backups, Resource};
use tempfile::{TempDir, tempdir};

use super::{BACKUP_DELAY, BACKUP_DELAY_LONG};
use crate::shell::Shell;

const DIRTY: &str = "\u{25cf} ";

/// A window with backups in `<dir>/user`, showing `<dir>/a.txt` or its backup.
fn window<'a>(
    cx: &'a mut TestAppContext,
    dir: &Path,
    file: Option<PathBuf>,
    files: FileOptions,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    cx.update(crate::keymap::install);
    let user = dir.join("user");
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.settings.files = files;
        shell.keep_backups_in(&user);
        shell.open_or_restore(file, window, cx);
        shell
    });
    cx.run_until_parked();
    (shell, cx)
}

fn options(auto_save: AutoSave, hot_exit: HotExit) -> FileOptions {
    FileOptions {
        auto_save,
        hot_exit,
        ..FileOptions::default()
    }
}

fn file(dir: &TempDir, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join("a.txt");
    fs::write(&path, bytes).unwrap();
    path
}

fn backups(dir: &TempDir) -> Backups {
    Backups::new(&dir.path().join("user"))
}

fn wait(cx: &mut VisualTestContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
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
fn after_a_delay_the_file_saves_itself_after_the_last_change(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = options(AutoSave::AfterDelay, HotExit::OnExit);
    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    cx.simulate_input("x");
    wait(cx, Duration::from_millis(600));
    cx.simulate_input("y");
    wait(cx, Duration::from_millis(600));
    // 1.2 s after the first change, but 0.6 s after the last one.
    assert_eq!(fs::read(&path).unwrap(), b"one");
    wait(cx, Duration::from_millis(500));
    assert_eq!(fs::read(&path).unwrap(), b"xyone");
    shows(&shell, cx, "a.txt", "xyone");
}

#[gpui::test]
fn untitled_text_is_not_saved_by_itself(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let files = options(AutoSave::AfterDelay, HotExit::OnExit);
    let (shell, cx) = window(cx, dir.path(), None, files);
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("x");
    wait(cx, Duration::from_secs(5));
    assert!(!cx.has_pending_prompt());
    shows(&shell, cx, &format!("{DIRTY}Untitled-1"), "x");
}

#[gpui::test]
fn the_window_losing_the_focus_saves(cx: &mut TestAppContext) {
    for auto_save in [AutoSave::OnFocusChange, AutoSave::OnWindowChange] {
        let dir = tempdir().unwrap();
        let path = file(&dir, b"one");
        let files = options(auto_save, HotExit::OnExit);
        let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.simulate_input("x");
        wait(cx, Duration::from_secs(5));
        assert_eq!(fs::read(&path).unwrap(), b"one", "{auto_save:?}");
        cx.deactivate_window();
        assert_eq!(fs::read(&path).unwrap(), b"xone", "{auto_save:?}");
        shows(&shell, cx, "a.txt", "xone");
    }
}

#[gpui::test]
fn the_editor_losing_the_focus_saves_on_focus_change(cx: &mut TestAppContext) {
    for (auto_save, saved) in [
        (AutoSave::OnFocusChange, &b"xone"[..]),
        (AutoSave::OnWindowChange, b"one"),
    ] {
        let dir = tempdir().unwrap();
        let path = file(&dir, b"one");
        let files = options(auto_save, HotExit::OnExit);
        let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
        // Focus changes are noticed when an active window draws.
        cx.update(|window, _| window.activate_window());
        cx.simulate_resize(size(px(800.0), px(600.0)));
        cx.simulate_input("x");
        cx.update(|window, cx| window.blur(cx));
        cx.simulate_resize(size(px(801.0), px(600.0)));
        cx.run_until_parked();
        assert_eq!(fs::read(&path).unwrap(), saved, "{auto_save:?}");
    }
}

#[gpui::test]
fn after_a_failed_auto_save_only_a_save_that_was_asked_for_saves(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let files = options(AutoSave::AfterDelay, HotExit::OnExit);
    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    cx.simulate_input("x");
    wait(cx, Duration::from_secs(2));
    // No question: it failed quietly.
    assert!(!cx.has_pending_prompt());
    shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone");
    cx.simulate_input("y");
    wait(cx, Duration::from_secs(2));
    assert!(!cx.has_pending_prompt());
    assert_eq!(fs::read(&path).unwrap(), b"one");
    // A save that was asked for asks, and can make the file writable.
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Overwrite");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xyone");
    // And then it saves itself again.
    cx.simulate_input("z");
    wait(cx, Duration::from_secs(2));
    assert_eq!(fs::read(&path).unwrap(), b"xyzone");
}

#[gpui::test]
fn turning_auto_save_on_saves_at_once(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    cx.simulate_input("x");
    let user = dir.path().join("user").join("User");
    fs::create_dir_all(&user).unwrap();
    fs::write(
        user.join("settings.json"),
        r#"{ "files.autoSave": "onFocusChange" }"#,
    )
    .unwrap();
    shell.update_in(cx, |shell, window, cx| {
        shell.use_files_in(&dir.path().join("user"), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone");
}

#[gpui::test]
fn a_backup_is_written_a_second_after_the_last_change(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    let resource = Resource::File(path.clone());
    cx.simulate_input("x");
    wait(cx, BACKUP_DELAY - Duration::from_millis(100));
    assert_eq!(backups(&dir).read_of(&resource), None);
    wait(cx, Duration::from_millis(100));
    assert_eq!(backups(&dir).read_of(&resource).unwrap().text, "xone");
    // Back to the saved text: no backup.
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(backups(&dir).read_of(&resource), None);
    // A save takes it away too.
    cx.simulate_input("y");
    wait(cx, BACKUP_DELAY);
    assert!(backups(&dir).read_of(&resource).is_some());
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(backups(&dir).read_of(&resource), None);
}

#[gpui::test]
fn backups_wait_longer_while_files_save_themselves_often(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = FileOptions {
        auto_save: AutoSave::AfterDelay,
        auto_save_delay: 1000,
        ..FileOptions::default()
    };
    let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    // Read-only, so the auto-save fails and the text stays unsaved.
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let resource = Resource::File(path.clone());
    cx.simulate_input("x");
    wait(cx, BACKUP_DELAY_LONG - Duration::from_millis(100));
    assert_eq!(backups(&dir).read_of(&resource), None);
    wait(cx, Duration::from_millis(100));
    assert!(backups(&dir).read_of(&resource).is_some());
}

#[gpui::test]
fn closing_keeps_a_backup_and_the_next_start_shows_it(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one\r\n");
    let (_shell, window_cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    window_cx.simulate_input("x");
    assert!(!window_cx.simulate_close());
    window_cx.run_until_parked();
    // No question, and the file is as it was.
    assert!(!window_cx.has_pending_prompt());
    assert_eq!(fs::read(&path).unwrap(), b"one\r\n");
    assert_eq!(
        backups(&dir)
            .read_of(&Resource::File(path.clone()))
            .unwrap()
            .text,
        "xone\r\n"
    );

    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone\r\n");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone\r\n");
    assert!(backups(&dir).list().is_empty());
}

#[gpui::test]
fn untitled_text_comes_back_at_the_next_start(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let (_shell, window_cx) = window(cx, dir.path(), None, FileOptions::default());
    window_cx.simulate_keystrokes("ctrl-n");
    window_cx.simulate_input("hello");
    window_cx.simulate_close();
    window_cx.run_until_parked();
    assert!(!window_cx.has_pending_prompt());

    let (shell, cx) = window(cx, dir.path(), None, FileOptions::default());
    shows(&shell, cx, &format!("{DIRTY}Untitled-1"), "hello");
}

#[gpui::test]
fn without_hot_exit_closing_asks(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = options(AutoSave::Off, HotExit::Off);
    let (_shell, cx) = window(cx, dir.path(), Some(path), files);
    cx.simulate_input("x");
    cx.simulate_close();
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert!(backups(&dir).list().is_empty());
}

#[gpui::test]
fn with_auto_save_closing_saves_instead(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = options(AutoSave::OnFocusChange, HotExit::OnExit);
    let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    cx.simulate_input("x");
    cx.simulate_close();
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(fs::read(&path).unwrap(), b"xone");
    assert!(backups(&dir).list().is_empty());
}

#[gpui::test]
fn a_file_changed_since_its_backup_asks_before_it_is_overwritten(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let (_shell, window_cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    window_cx.simulate_input("x");
    window_cx.simulate_close();
    window_cx.run_until_parked();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path, b"theirs").unwrap();
    let changed = fs::File::options().write(true).open(&path).unwrap();
    changed
        .set_modified(modified + Duration::from_secs(2))
        .unwrap();

    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Overwrite");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone");
}

#[gpui::test]
fn the_backup_of_another_file_stays(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let (_shell, window_cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    window_cx.simulate_input("x");
    window_cx.simulate_close();
    window_cx.run_until_parked();
    let other = dir.path().join("b.txt");
    fs::write(&other, b"two").unwrap();

    let (shell, cx) = window(cx, dir.path(), Some(other), FileOptions::default());
    shows(&shell, cx, "b.txt", "two");
    cx.simulate_close();
    cx.run_until_parked();
    assert_eq!(backups(&dir).list().len(), 1);
}
```

`scripts/check-hot-exit.ps1` (new):

```
<#
.SYNOPSIS
Checks that killing the app loses no edits (the P13 "done when").

.DESCRIPTION
Starts the app with a new, empty --user-data-dir on a new file, types into it, waits for the
backup, and kills the process. Starts it again and checks that the text is back, unsaved, with the
file on disk as it was. Then closes the window the way the close button does (WM_CLOSE) and checks
that it closes without a question and keeps the backup. Prints one PASS or FAIL line per case and
exits 1 on any FAIL.
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\debug\app.exe')
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class XsKeys {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
'@

$WM_CHAR = 0x0102
$WM_CLOSE = 0x0010
$DIRTY = [char]0x25CF
$Exe = (Resolve-Path $Exe).Path

$root = Join-Path ([IO.Path]::GetTempPath()) "xscode-hot-exit-$PID"
$dataDir = Join-Path $root 'user-data'
$file = Join-Path $root 'a.txt'
New-Item -ItemType Directory -Force $root | Out-Null
[IO.File]::WriteAllText($file, 'one')

function Start-App {
    $p = Start-Process -FilePath $Exe -ArgumentList @('--user-data-dir', "`"$dataDir`"", "`"$file`"") -PassThru
    $deadline = (Get-Date).AddSeconds(30)
    while ($p.MainWindowHandle -eq [IntPtr]::Zero) {
        if ($p.HasExited) { throw "the app exited with code $($p.ExitCode) before showing a window" }
        if ((Get-Date) -gt $deadline) { throw 'no window within 30 s' }
        Start-Sleep -Milliseconds 100
        $p.Refresh()
    }
    $p
}

# Waits until the window title is this, and returns whether it got there.
function Wait-Title($p, [string]$title) {
    $deadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $deadline) {
        $p.Refresh()
        if ($p.MainWindowTitle -eq $title) { return $true }
        Start-Sleep -Milliseconds 100
    }
    Write-Host "  the title is '$($p.MainWindowTitle)'"
    $false
}

$failures = 0
function Report([string]$name, [bool]$passed) {
    if ($passed) { Write-Host "PASS $name" } else { Write-Host "FAIL $name"; $script:failures++ }
}

try {
    $p = Start-App
    [void](Wait-Title $p 'a.txt - xscode')
    foreach ($c in 'typed '.ToCharArray()) {
        [void][XsKeys]::PostMessage($p.MainWindowHandle, $WM_CHAR, [IntPtr][int]$c, [IntPtr]1)
    }
    $typed = Wait-Title $p "$DIRTY a.txt - xscode"
    # The backup is written a second after the last change.
    Start-Sleep -Seconds 3
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit()
    $backups = Get-ChildItem (Join-Path $dataDir 'Backups') -Recurse -File -ErrorAction SilentlyContinue
    $backedUp = $typed -and ($backups | Where-Object { (Get-Content -Raw $_.FullName) -match 'typed one$' })
    Report 'a backup is written while typing' ([bool]$backedUp)

    $p = Start-App
    $restored = Wait-Title $p "$DIRTY a.txt - xscode"
    $unchanged = [IO.File]::ReadAllText($file) -eq 'one'
    Report 'killing the process loses no edits' ($restored -and $unchanged)

    [void][XsKeys]::PostMessage($p.MainWindowHandle, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    $closed = $p.WaitForExit(10000)
    if (-not $closed) { $p.Kill() }
    $kept = @(Get-ChildItem (Join-Path $dataDir 'Backups') -Recurse -File -ErrorAction SilentlyContinue).Count -eq 1
    Report 'closing keeps the backup and asks nothing' ($closed -and $kept)
} finally {
    Get-Process -Id $p.Id -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}

if ($failures -gt 0) { exit 1 }
```

- [ ] **Step 2: Run them, confirm they fail**

The tests are compiled through `mod tests;` in `auto_save.rs`, which comes with the code, so they do not run yet: `cargo test -p ui auto_save` runs 0 tests. The real check fails on the app as it is:

```powershell
cargo build -p app
pwsh -NoProfile -File scripts/check-hot-exit.ps1
```

Expect: `FAIL a backup is written while typing`, `FAIL killing the process loses no edits` (the text comes back as it is in the file) and `FAIL closing keeps the backup and asks nothing` (there is no backup), and exit code 1.

- [ ] **Step 3: Implement**

`crates/ui/src/files.rs`:

```diff
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 42b4a63..f0312e2 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -3,6 +3,7 @@
 //! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts` and
 //! `src/vs/workbench/services/dialogs/browser/abstractFileDialogService.ts`.
 
+mod auto_save;
 #[cfg(test)]
 mod tests;
 
@@ -13,8 +14,9 @@ use buffer::{Eol, TextBuffer};
 use encoding::{Encoding, Unmappable};
 use gpui::{
     App, AsyncWindowContext, Context, Entity, Focusable, PathPromptOptions, PromptLevel,
-    Subscription, WeakEntity, Window, prelude::*,
+    Subscription, Task, WeakEntity, Window, prelude::*,
 };
+use state::Resource;
 
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
@@ -36,7 +38,17 @@ pub struct Document {
     on_disk: Expected,
     /// `Editor::alternative_version` when the text was the same as the file.
     saved_version: u64,
+    /// The last save without asking failed: no more of them until a save the user asked for
+    /// works. VS Code's error mode.
+    save_failed: bool,
+    /// What the backup is of, and the version it has.
+    backed_up: Option<(Resource, u64)>,
+    /// The version the timers of auto-save and of the backup were started for.
+    seen_version: u64,
+    auto_save: Option<Task<()>>,
+    backup: Option<Task<()>>,
     _changes: Subscription,
+    _focus_out: Subscription,
 }
 
 /// The text of a file, ready to show.
@@ -165,18 +177,27 @@ impl Shell {
 
     /// Whether the window may close now. If not, it closes later, when the running saves are done
     /// and the question about unsaved changes is answered.
+    /// With `files.hotExit`, unsaved text is backed up instead: closing the only window quits the
+    /// app, and VS Code then keeps a backup of all unsaved text.
     pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
         let dirty = self.document.as_ref().is_some_and(|doc| doc.is_dirty(cx));
         if !dirty && self.running == 0 {
+            self.closed = true;
             return true;
         }
         if !self.closing {
             self.closing = true;
-            self.start(window, cx, async |shell, cx| {
-                let close = may_discard(&shell, cx).await;
+            let hot_exit = self.hot_exit();
+            self.start(window, cx, async move |shell, cx| {
+                let close = if hot_exit {
+                    auto_save::back_up_for_exit(&shell, cx).await
+                } else {
+                    may_discard(&shell, cx).await
+                };
                 let _ = shell.update_in(cx, |shell, window, cx| {
                     shell.closing = false;
                     if close {
+                        shell.closed = true;
                         shell.save_placement(window, cx);
                         window.remove_window();
                     }
@@ -214,15 +235,28 @@ impl Shell {
     ) -> Entity<EditorView> {
         let options = self.settings.editor.clone();
         let view = cx.new(|cx| EditorView::new(loaded.buffer, options, cx));
-        window.focus(&view.focus_handle(cx), cx);
+        let focus = view.focus_handle(cx);
+        window.focus(&focus, cx);
+        let version = view.read(cx).editor.alternative_version();
+        // The backup of the text that was shown before stays, as VS Code keeps the backups of
+        // editors it did not restore.
         self.document = Some(Document {
             path,
             encoding: loaded.encoding,
             exact: loaded.exact,
             on_disk: loaded.on_disk,
-            saved_version: view.read(cx).editor.alternative_version(),
+            saved_version: version,
+            save_failed: false,
+            backed_up: None,
+            seen_version: version,
+            auto_save: None,
+            backup: None,
             _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
                 shell.update_title(window, cx);
+                shell.text_changed(window, cx);
+            }),
+            _focus_out: cx.on_focus_out(&focus, window, |shell, _, window, cx| {
+                shell.focus_left_editor(window, cx);
             }),
             view: view.clone(),
         });
@@ -491,8 +525,10 @@ async fn write(
         doc.on_disk = Expected::Same(stat);
         doc.exact = true;
         doc.saved_version = version;
+        doc.save_failed = false;
         let saved = !doc.is_dirty(cx);
         shell.update_title(window, cx);
+        shell.text_changed(window, cx);
         shell.saved(path, window, cx);
         Some(saved)
     });
```

`crates/ui/src/files/auto_save.rs` (new):

```rust
//! Saving without being asked, and keeping a backup of unsaved text so that it survives the app.
//! Follows VS Code 1.150.0's `src/vs/workbench/browser/parts/editor/editorAutoSave.ts`,
//! `src/vs/workbench/services/workingCopy/common/workingCopyBackupTracker.ts` and its
//! `electron-browser` part, which backs up at exit.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use backend::{Expected, FileStat, WriteOptions};
use buffer::TextBuffer;
use encoding::Encoding;
use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
use settings::{AutoSave, HotExit};
use state::{Backup, Backups, Meta, Resource};

use super::{Document, Loaded, UNTITLED, ask, open, write};

#[cfg(test)]
mod tests;
use crate::shell::Shell;

/// `DEFAULT_BACKUP_SCHEDULE_DELAYS`: how long after the last change a backup is written.
pub const BACKUP_DELAY: Duration = Duration::from_millis(1000);
/// The same while files save themselves often, so the backup does not race the save.
pub const BACKUP_DELAY_LONG: Duration = Duration::from_millis(2000);

impl Document {
    /// What the backup of this text is of.
    pub(super) fn resource(&self) -> Resource {
        match &self.path {
            Some(path) => Resource::File(path.clone()),
            None => Resource::Untitled(UNTITLED.into()),
        }
    }

    /// What a backup keeps of the file: what it was like, and its encoding.
    fn meta(&self) -> Meta {
        if self.path.is_none() {
            return Meta::default();
        }
        let stat = match self.on_disk {
            Expected::Same(stat) => Some(stat),
            _ => None,
        };
        Meta {
            mtime: stat.and_then(|stat| {
                let since = stat.modified.duration_since(UNIX_EPOCH).ok()?;
                u64::try_from(since.as_millis()).ok()
            }),
            size: stat.map(|stat| stat.size),
            encoding: Some(self.encoding.id()),
            ..Meta::default()
        }
    }

    /// Untitled text, files whose bytes were not all valid text, and files whose last
    /// auto-save failed are not saved without being asked.
    fn can_auto_save(&self) -> bool {
        self.path.is_some() && self.exact && !self.save_failed
    }
}

impl Shell {
    /// Keeps backups in the user data folder. Only the app that has the folder's state file open
    /// does: two apps on one folder would overwrite each other's.
    pub fn keep_backups_in(&mut self, user_data_dir: &std::path::Path) {
        self.backups = Some(Backups::new(user_data_dir));
    }

    /// Whether unsaved text is kept when the window closes, without asking.
    pub(super) fn hot_exit(&self) -> bool {
        self.settings.files.hot_exit != HotExit::Off && self.backups.is_some()
    }

    /// Shows the newest backup, or the one of `file`. Without one, opens `file`.
    pub fn open_or_restore(
        &mut self,
        file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(backups) = self.backups.clone() else {
            if let Some(file) = file {
                self.open(file, window, cx);
            }
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            let wanted = file.clone().map(Resource::File);
            let found = cx
                .background_spawn(async move {
                    match wanted {
                        Some(resource) => backups.read_of(&resource),
                        None => backups.list().into_iter().next(),
                    }
                })
                .await;
            match found {
                Some(backup) => {
                    // Fails only when the window is gone.
                    let _ = shell.update_in(cx, |shell, window, cx| {
                        shell.show_backup(backup, window, cx);
                    });
                }
                None => {
                    if let Some(file) = file {
                        open(&shell, file, true, cx).await;
                    }
                }
            }
        });
    }

    /// Shows the text of a backup, unsaved. A file is not read: if it changed since, saving says
    /// so, as in VS Code.
    fn show_backup(&mut self, backup: Backup, window: &mut Window, cx: &mut Context<Self>) {
        let Backup {
            resource,
            meta,
            text,
        } = backup;
        let (path, encoding, on_disk) = match &resource {
            Resource::File(path) => {
                let encoding = meta.encoding.as_deref().and_then(Encoding::from_id);
                let on_disk = match (meta.mtime, meta.size) {
                    (Some(mtime), Some(size)) => Expected::Same(FileStat {
                        modified: UNIX_EPOCH + Duration::from_millis(mtime),
                        size,
                    }),
                    _ => Expected::Anything,
                };
                (
                    Some(path.clone()),
                    encoding.unwrap_or(Encoding::UTF8),
                    on_disk,
                )
            }
            Resource::Untitled(_) => (None, Encoding::UTF8, Expected::Missing),
        };
        let loaded = Loaded {
            buffer: TextBuffer::exact(&text, self.settings.eol),
            encoding,
            exact: true,
            on_disk,
        };
        let view = self.show(path, loaded, window, cx);
        let version = view.read(cx).editor.alternative_version();
        if let Some(doc) = &mut self.document {
            // No version is the saved one: the text is not in the file.
            doc.saved_version = u64::MAX;
            doc.seen_version = version;
            doc.backed_up = Some((resource, version));
        }
        self.update_title(window, cx);
    }

    /// The editor changed: maybe its text. Starts the timers of auto-save and of the backup
    /// again, or stops them when the text is the saved one.
    pub(super) fn text_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        let files = self.settings.files;
        let can_back_up = self.backups.is_some();
        let Some(doc) = &mut self.document else {
            return;
        };
        if !doc.is_dirty(cx) {
            doc.auto_save = None;
            doc.backup = None;
            if let Some((resource, _)) = doc.backed_up.take() {
                self.discard_backup(resource, cx);
            }
            return;
        }
        let version = doc.view.read(cx).editor.alternative_version();
        if version == doc.seen_version {
            return;
        }
        doc.seen_version = version;
        if files.auto_save == AutoSave::AfterDelay && doc.can_auto_save() {
            let delay = Duration::from_millis(files.auto_save_delay);
            doc.auto_save = Some(cx.spawn_in(window, async move |shell, cx| {
                cx.background_executor().timer(delay).await;
                let _ = shell.update_in(cx, |shell, window, cx| shell.auto_save(window, cx));
            }));
        }
        if can_back_up {
            let delay = if files.short_auto_save_delay() && doc.path.is_some() {
                BACKUP_DELAY_LONG
            } else {
                BACKUP_DELAY
            };
            doc.backup = Some(cx.spawn_in(window, async move |shell, cx| {
                cx.background_executor().timer(delay).await;
                if let Err(err) = back_up(&shell, cx).await {
                    eprintln!("could not back up the unsaved text: {err}");
                }
            }));
        }
    }

    fn discard_backup(&self, resource: Resource, cx: &mut Context<Self>) {
        if let Some(backups) = self.backups.clone() {
            cx.background_spawn(async move {
                if let Err(err) = backups.discard(&resource) {
                    eprintln!("could not delete the backup: {err}");
                }
            })
            .detach();
        }
    }

    /// Saves the file if it may be saved without being asked. Asks nothing, also when it fails.
    pub(crate) fn auto_save(&mut self, window: &Window, cx: &mut Context<Self>) {
        let wanted = self
            .document
            .as_ref()
            .is_some_and(|doc| doc.can_auto_save() && doc.is_dirty(cx));
        if wanted {
            self.start(window, cx, async |shell, cx| save_quietly(&shell, cx).await);
        }
    }

    /// The focus left the editor: `files.autoSave` `onFocusChange` saves.
    pub(super) fn focus_left_editor(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.settings.files.auto_save == AutoSave::OnFocusChange {
            self.auto_save(window, cx);
        }
    }

    /// The window lost the focus: `onFocusChange` and `onWindowChange` save.
    pub fn window_deactivated(&mut self, window: &Window, cx: &mut Context<Self>) {
        if matches!(
            self.settings.files.auto_save,
            AutoSave::OnFocusChange | AutoSave::OnWindowChange
        ) {
            self.auto_save(window, cx);
        }
    }

    /// Writes the backup now, waiting for it, when the app quits with the window open: Windows
    /// ends the session.
    pub fn back_up_now(&mut self, cx: &mut Context<Self>) {
        if self.closed || !self.hot_exit() {
            return;
        }
        let (Some(backups), Some(doc)) = (&self.backups, &mut self.document) else {
            return;
        };
        let editor = &doc.view.read(cx).editor;
        let version = editor.alternative_version();
        let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
        if !doc.is_dirty(cx) || up_to_date {
            return;
        }
        let resource = doc.resource();
        match backups.write(&resource, &doc.meta(), editor.buffer().chunks()) {
            Ok(()) => doc.backed_up = Some((resource, version)),
            Err(err) => eprintln!("could not back up the unsaved text: {err}"),
        }
    }
}

/// Writes the backup of the text as it is now, unless the one there is of this version. A backup
/// of text that was saved meanwhile is deleted again.
async fn back_up(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> std::io::Result<()> {
    let job = shell.read_with(cx, |shell, cx| {
        let backups = shell.backups.clone()?;
        let doc = shell.document.as_ref()?;
        let editor = &doc.view.read(cx).editor;
        let version = editor.alternative_version();
        let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
        if !doc.is_dirty(cx) || up_to_date {
            return None;
        }
        Some((
            backups,
            doc.resource(),
            doc.meta(),
            editor.buffer().clone(),
            version,
        ))
    });
    let Ok(Some((backups, resource, meta, buffer, version))) = job else {
        return Ok(());
    };
    let written = resource.clone();
    let keep = backups.clone();
    cx.background_spawn(async move { keep.write(&written, &meta, buffer.chunks()) })
        .await?;
    let stale = shell.update(cx, |shell, cx| {
        // The window is gone: the backup stays.
        let doc = shell.document.as_mut()?;
        // Saved or saved under another name meanwhile: this backup is of nothing now.
        if !doc.is_dirty(cx) || doc.resource() != resource {
            return Some(resource);
        }
        let before = doc.backed_up.replace((resource.clone(), version));
        before.map(|(old, _)| old).filter(|old| *old != resource)
    });
    if let Ok(Some(stale)) = stale {
        backups.discard(&stale)?;
    }
    Ok(())
}

/// Saves the file without asking anything. When that fails, the file is not saved without being
/// asked again until a save the user asked for works: VS Code's error mode.
async fn save_quietly(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) {
    let start = shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref()?;
        if !doc.can_auto_save() || !doc.is_dirty(cx) {
            return None;
        }
        Some((doc.path.clone()?, doc.on_disk, doc.encoding))
    });
    let Ok(Some((path, on_disk, encoding))) = start else {
        return;
    };
    let options = WriteOptions {
        expected: on_disk,
        unlock: false,
    };
    if let Some(Err(_)) = write(shell, &path, encoding, options, cx).await {
        let _ = shell.update(cx, |shell, _| {
            if let Some(doc) = &mut shell.document {
                doc.save_failed = true;
            }
        });
    }
}

/// Before the window closes with unsaved text: saves what may be saved without asking, then
/// backs up the rest. Returns whether the window may close.
pub(super) async fn back_up_for_exit(
    shell: &WeakEntity<Shell>,
    cx: &mut AsyncWindowContext,
) -> bool {
    let auto_save = shell.read_with(cx, |shell, _| shell.settings.files.auto_save);
    if auto_save.is_ok_and(|auto_save| auto_save != AutoSave::Off) {
        save_quietly(shell, cx).await;
    }
    let Err(err) = back_up(shell, cx).await else {
        return true;
    };
    let name = shell
        .read_with(cx, |shell, _| shell.document.as_ref().map(Document::name))
        .ok()
        .flatten()
        .unwrap_or_default();
    let message =
        "The following editors with unsaved changes could not be saved to the backup location.";
    let detail = format!(
        "{name}\nTry saving or reverting the editors with unsaved changes first and then try \
         again.\n\n{err}"
    );
    ask(cx, message, Some(&detail), &["OK", "Quit Anyway"]).await == 1
}
```

`crates/ui/src/lib.rs`:

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index c531c10..4bbf769 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -86,12 +86,15 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
                     let mut shell = Shell::new(backend, store, window, cx);
                     if let Some(dir) = &user_data_dir {
                         shell.use_files_in(dir, window, cx);
+                        if shell.store.is_some() {
+                            shell.keep_backups_in(dir);
+                        }
                     }
                     if let Some((text, duration)) = scroll_test {
                         let view = shell.show_text(&text, window, cx);
                         scroll_test::start(view, duration, window);
-                    } else if let Some(file) = file {
-                        shell.open(file, window, cx);
+                    } else {
+                        shell.open_or_restore(file, window, cx);
                     }
                     shell
                 })
```

`crates/ui/src/shell.rs`:

```diff
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 43ae38e..a835ded 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -10,7 +10,7 @@ use gpui::{
     px, rgb,
 };
 use settings::Settings;
-use state::StateStore;
+use state::{Backups, StateStore};
 
 use crate::colors;
 use crate::files::Document;
@@ -43,6 +43,10 @@ pub struct Shell {
     pub running: usize,
     /// The question whether the window may close was asked, or waits for other work.
     pub closing: bool,
+    /// The window closes: what is unsaved was saved, backed up or given up.
+    pub closed: bool,
+    /// Where unsaved text is backed up. `None` without a user data folder of this app's own.
+    pub backups: Option<Backups>,
     /// Has the focus when no editor is open, so that keys work.
     focus: FocusHandle,
 }
@@ -61,6 +65,8 @@ impl Shell {
             // Another program can have changed them.
             if window.is_window_active() {
                 shell.reload_user_files(window, cx);
+            } else {
+                shell.window_deactivated(window, cx);
             }
             cx.notify();
         })
@@ -78,6 +84,12 @@ impl Shell {
             });
             close.unwrap_or(true)
         });
+        // Windows ends the session with the window open.
+        cx.on_app_quit(|shell, cx| {
+            shell.back_up_now(cx);
+            async {}
+        })
+        .detach();
         let focus = cx.focus_handle();
         window.focus(&focus, cx);
         Self {
@@ -90,6 +102,8 @@ impl Shell {
             last_work: None,
             running: 0,
             closing: false,
+            closed: false,
+            backups: None,
             focus,
         }
     }
```

`crates/ui/src/user_files.rs`:

```diff
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 2b05652..2c79612 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -9,7 +9,7 @@ use std::io::{self, Write};
 use std::path::{Path, PathBuf};
 
 use gpui::{Context, Window, prelude::*};
-use settings::{Settings, user_rules};
+use settings::{AutoSave, Settings, user_rules};
 
 use crate::files::{ask, open};
 use crate::keymap;
@@ -103,7 +103,7 @@ impl Shell {
         let mut problems = Vec::new();
         if texts.settings != before.settings {
             match texts.settings.and_then(|text| Settings::parse(&text)) {
-                Ok(settings) => self.set_settings(settings, cx),
+                Ok(settings) => self.set_settings(settings, window, cx),
                 Err(error) => problems.push((SETTINGS, error)),
             }
         }
@@ -128,13 +128,19 @@ impl Shell {
         }
     }
 
-    fn set_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
+    fn set_settings(&mut self, settings: Settings, window: &Window, cx: &mut Context<Self>) {
         if let Some(doc) = &self.document {
             let options = settings.editor.clone();
             doc.view
                 .update(cx, |view, cx| view.set_options(options, cx));
         }
+        // Turning auto-save on saves what is unsaved, as in VS Code.
+        let auto_save_on = self.settings.files.auto_save == AutoSave::Off
+            && settings.files.auto_save != AutoSave::Off;
         self.settings = settings;
+        if auto_save_on {
+            self.auto_save(window, cx);
+        }
     }
 
     /// `workbench.action.openSettingsJson`
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass, among them the 14 of `files::auto_save::tests`.

Then the real app:

```powershell
cargo build -p app
pwsh -NoProfile -File scripts/check-hot-exit.ps1
pwsh -NoProfile -File scripts/check-window-restore.ps1
```

Expect: three `PASS` lines from the first, two from the second.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/ui scripts
git commit -m "feat(ui): auto-save, and hot exit with backups of unsaved text"
```

---

### Task 5: Review, measure, update the documents, open and merge the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, this plan ("Changes made while building")

**Interfaces:**
- Consumes: the app from Task 4; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07; `D:\bench\p12.json`.
- Produces: the measured P13 row, and the merged PR.

- [ ] **Step 1: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test that fails first, in one commit, and record it under "Changes made while building". Check a finding against VS Code's source before acting on it.

- [ ] **Step 2: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time.

- [ ] **Step 3: Measure startup and idle use**

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p13.jsonl
& $bench idle --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p13.jsonl
& $bench report D:\bench\results\p13.jsonl
```

Expect: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P12 had 652 ms, 68 MiB and 0.36 %. The idle runs take about 21 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P12, 100 MB file" row, with the measured values:

```markdown
| Our app, P13 (auto-save and backups) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Auto-save (`files.autoSave`, `files.autoSaveDelay`) and hot exit (`files.hotExit`): unsaved text is kept when the window closes or the app is killed, and comes back at the next start
```

- Replace "**Next:** auto-save and backups." with "**Next:** syntax highlighting with tree-sitter."
- In the performance table, put the new startup, memory and CPU.
- In the roadmap, change "In progress: 8 of 9 phases done" to "Done: 9 of 9 phases", for M1.

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1; pwsh -NoProfile -File scripts/check-hot-exit.ps1`.

- [ ] **Step 6: Commit, push, open the PR, merge**

```powershell
git add README.md docs
git commit -m "docs: record the P13 auto-save and backup decisions and measurements"
git push -u origin feat/p13-auto-save-and-backups
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the differences from VS Code under "Decisions made while planning", and the measurements. Wait for CI (fmt, linux, windows, deny, advisories). When it passes, squash-merge with the title "P13: auto-save and backups (#<number>)", delete the branch, and pull `main`.

---

## Done when

- `files.autoSave` `afterDelay`, `onFocusChange` and `onWindowChange` save as in VS Code, and a failed auto-save asks nothing and stops until a save that was asked for works.
- Closing the window with unsaved text keeps a backup and asks nothing (`files.hotExit` `onExit`), the next start shows the text again, unsaved, and saving it deletes the backup.
- `scripts/check-hot-exit.ps1` passes: killing the process loses no edits.
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **P20 (status bar):** a notification for a failed auto-save.
- **P21 (explorer, folders):** `files.autoSaveWorkspaceFilesOnly`, and a backup folder per workspace instead of `Backups/main`.
- **P22 (tabs and groups):** several unsaved texts at once, and restoring all backups at the start instead of the newest.
- **M5 (language servers):** `files.autoSaveWhenNoErrors`.
- **Local history** (`workbench.localHistory`), which the design document puts with the state store, has no phase yet.

## Changes made while building

- Builds ran in the Visual Studio dev shell (`msvcrt.lib` and `excpt.h` otherwise).
- GPUI reports focus leaving the editor only for an active window that draws, so the focus tests activate the test window and draw it with `simulate_resize`.
- Clippy forbids `set_readonly(false)` (it makes a file world-writable on Unix), so the test of a failed auto-save makes the file writable through the save question's "Overwrite".
- The review found seven problems, fixed in two commits (one per crate, not the one the plan said), each with a test that failed first, except the order of the buttons, which GPUI's test prompt cannot close without an answer:
  - "Don't Save" left the backup, so thrown-away text came back at the next start. It now deletes the backup and stops the timers.
  - A backup whose task the next keystroke dropped could finish writing without being recorded, and stay after a save. Saving now deletes the backup of the file whatever was recorded.
  - Writes of one backup could overlap, and an older one could land last. `Backups` now writes and deletes one at a time, and drops a write or delete whose ticket (`Backups::ticket`, taken with the text) is older than the last one done.
  - A backup of a file with bytes that are not text came back as exact text, and auto-save then saved it. The meta keeps `lossy`.
  - A waiting `afterDelay` save still ran after auto-save was turned off.
  - Closing the backup-failed question took "Quit Anyway", the last button. "OK" is now last, so closing it keeps the window, as in VS Code.

## Self-review (2026-12-18)

1. **Spec coverage.** "Auto-save modes": Tasks 3 and 4 (`afterDelay`, `onFocusChange`, `onWindowChange`, delay). "Hot-exit backups": Tasks 1, 2 and 4. "Killing the process loses no edits": the backup timer in Task 4, checked by `scripts/check-hot-exit.ps1`. "Backups on the Windows side" (Resilience): they are in the user data folder, on Windows.
2. **Placeholders.** Only the `<…>` values in Task 5 Step 4, which are measured in Step 3.
3. **Names.** The code blocks were generated from the four task commits, whose last state was built and tested (733 tests, clippy clean, the three checks of `check-hot-exit.ps1` pass), so the names in them match. The Interfaces blocks were checked against them.
4. **Order.** Tasks 1, 2 and 3 stand alone; Task 4 needs all three.
