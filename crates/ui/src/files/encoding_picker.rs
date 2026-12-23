//! The status bar's encoding item: reopen the file with another encoding, or save it with one.
//! Follows VS Code 1.150.0's `ChangeEncodingAction` in
//! `src/vs/workbench/browser/parts/editor/editorStatus.ts` (MIT, Copyright (c) Microsoft
//! Corporation). `files.encoding` is not a setting yet: UTF-8 is the configured encoding.

use backend::Expected;
use buffer::TextBuffer;
use encoding::Encoding;
use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};

use super::{Loaded, ask, may_discard_for_reopen, save_in};
use crate::editors::part::DocId;
use crate::quick_access::Purpose;
use crate::quick_pick::QuickItem;
use crate::shell::Shell;

/// `files.encoding`'s default.
const CONFIGURED: &str = "utf8";
/// Written, never read: a file in UTF-8 with a byte order mark is read as that anyway.
const ENCODE_ONLY: &str = "utf8bom";

/// The rows of the encoding list: their keys, and the row of the encoding in use. The configured
/// encoding comes first; one guessed from the content that is not the configured one comes before
/// that, apart.
pub fn encoding_items(
    reopen: bool,
    guessed: Option<&str>,
    current: Option<&str>,
) -> (Vec<QuickItem>, Vec<&'static str>, Option<usize>) {
    let guessed = guessed
        .filter(|guessed| *guessed != CONFIGURED)
        .and_then(|guessed| encoding::supported().into_iter().find(|e| e.key == guessed));
    let mut entries = encoding::supported();
    entries.sort_by_key(|entry| (entry.key != CONFIGURED, entry.order));
    entries.retain(|entry| {
        Some(entry.key) != guessed.map(|guessed| guessed.key)
            && !(reopen && entry.key == ENCODE_ONLY)
    });
    let mut items: Vec<QuickItem> = entries
        .iter()
        .map(|entry| QuickItem::new(entry.label_long).with_description(entry.key))
        .collect();
    let mut keys: Vec<&'static str> = entries.iter().map(|entry| entry.key).collect();
    let mut active = keys.iter().position(|key| Some(*key) == current);
    if let Some(guessed) = guessed {
        if let Some(first) = items.first_mut() {
            first.separator = Some(String::new());
        }
        items.insert(
            0,
            QuickItem::new(guessed.label_long).with_description("Guessed from content"),
        );
        keys.insert(0, guessed.key);
        active = active.map(|row| row + 1);
    }
    (items, keys, active)
}

pub(crate) fn encoding_of(key: &str) -> Option<Encoding> {
    encoding::supported()
        .into_iter()
        .find(|entry| entry.key == key)
        .map(|entry| entry.encoding)
}

impl Shell {
    /// `workbench.action.editor.changeEncoding`: reopen or save, then the encoding. A file that
    /// was never saved can only be saved with one.
    pub fn change_encoding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.active_text_doc() else {
            return;
        };
        if doc.path.is_none() {
            self.read_and_pick_encoding(false, window, cx);
            return;
        }
        let items = vec![
            QuickItem::new("Reopen with Encoding"),
            QuickItem::new("Save with Encoding"),
        ];
        self.open_quick_pick("Select Action", items, Purpose::EncodingAction, window, cx);
    }

    /// Reads the file to guess its encoding, then lists the encodings.
    fn read_and_pick_encoding(
        &mut self,
        reopen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = self.active_text_doc().and_then(|doc| doc.path.clone());
        let read = path.map(|path| self.backend.read(&path));
        self.start(window, cx, async move |shell, cx| {
            let guessed = match read {
                Some(read) => {
                    cx.background_spawn(async move {
                        let content = read.await.ok()?;
                        let decoded = encoding::decode(content.bytes)?;
                        Some(decoded.encoding.supported()?.key)
                    })
                    .await
                }
                None => None,
            };
            let _ = shell.update_in(cx, |shell, window, cx| {
                shell.pick_encoding(reopen, guessed, window, cx);
            });
        });
    }

    fn pick_encoding(
        &mut self,
        reopen: bool,
        guessed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.active_text_doc() else {
            return;
        };
        let current = doc.encoding().supported().map(|entry| entry.key);
        let (items, keys, active) = encoding_items(reopen, guessed, current);
        let placeholder = if reopen {
            "Select File Encoding to Reopen File"
        } else {
            "Select File Encoding to Save with"
        };
        let purpose = Purpose::Encoding { reopen, keys };
        let pick = self.open_quick_pick(placeholder, items, purpose, window, cx);
        if let Some(active) = active {
            pick.update(cx, |pick, _| pick.set_active_item(active));
        }
    }

    /// A row of the action or the encoding list was chosen.
    pub(crate) fn encoding_pick_accepted(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let chosen = match &input.purpose {
            Purpose::EncodingAction => None,
            Purpose::Encoding { reopen, keys } => Some((*reopen, keys.get(index).copied())),
            _ => return,
        };
        self.close_quick_pick(false, window, cx);
        match chosen {
            None => self.read_and_pick_encoding(index == 0, window, cx),
            Some((reopen, Some(key))) => {
                if let Some(encoding) = encoding_of(key) {
                    if reopen {
                        self.reopen_with(encoding, window, cx);
                    } else {
                        self.save_with(encoding, window, cx);
                    }
                }
                self.focus_editor(window, cx);
            }
            Some((_, None)) => {}
        }
    }

    /// The file again, read with this encoding. Unsaved changes are given up after a question.
    pub(crate) fn reopen_with(
        &mut self,
        encoding: Encoding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.active_doc_id() else {
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            if !may_discard_for_reopen(&shell, id, cx).await {
                return;
            }
            reopen(&shell, id, encoding, cx).await;
        });
    }

    /// VS Code's `setEncoding` in encode mode: the file is saved in the encoding, which the
    /// document takes once it is written; a save that fails or is cancelled leaves it as it was.
    /// A file that was never saved keeps the encoding for when it is.
    fn save_with(&mut self, encoding: Encoding, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.active_doc_mut() else {
            return;
        };
        let id = doc.id;
        if doc.path.is_none() {
            doc.encoding = encoding;
            cx.notify();
            return;
        }
        self.start(window, cx, async move |shell, cx| {
            save_in(&shell, id, false, Some(encoding), None, cx).await;
        });
    }
}

async fn reopen(
    shell: &WeakEntity<Shell>,
    id: DocId,
    encoding: Encoding,
    cx: &mut AsyncWindowContext,
) {
    let start = shell.read_with(cx, |shell, _| {
        let path = shell.doc(id)?.path.clone()?;
        Some((shell.backend.read(&path), path, shell.settings.eol))
    });
    let Ok(Some((read, path, eol))) = start else {
        return;
    };
    let loaded = cx
        .background_spawn(async move {
            let content = read.await.map_err(|err| err.to_string())?;
            let decoded = encoding::decode_as(&content.bytes, encoding);
            Ok::<_, String>(Loaded {
                buffer: TextBuffer::exact(&decoded.text, eol),
                encoding: decoded.encoding,
                exact: decoded.exact,
                on_disk: Expected::Same(content.stat),
                image: false,
            })
        })
        .await;
    match loaded {
        Ok(loaded) => {
            let _ = shell.update_in(cx, |shell, window, cx| {
                // The unsaved text the user gave up, and its backup, go now.
                shell.throw_away_backup(id, cx);
                shell.show_again(id, loaded, window, cx);
            });
        }
        Err(err) => {
            let message = format!("Could not open '{}'.", super::name(&path));
            ask(cx, &message, Some(&err), &["OK"]).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    use backend::LocalBackend;
    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
    use tempfile::tempdir;

    use super::*;
    use crate::notifications::testing::{listed, press};

    #[test]
    fn the_configured_encoding_comes_first_and_a_guess_before_it() {
        let (items, keys, active) = encoding_items(false, None, Some("windows1252"));
        assert_eq!(keys[..3], ["utf8", "utf8bom", "utf16le"]);
        assert_eq!(items[0].label, "UTF-8");
        assert_eq!(items[0].description.as_deref(), Some("utf8"));
        assert_eq!(active, Some(4));
        // Reading leaves out UTF-8 with BOM; the guess goes first.
        let (items, keys, active) = encoding_items(true, Some("windows1252"), Some("utf8"));
        assert_eq!(keys[..3], ["windows1252", "utf8", "utf16le"]);
        assert_eq!(
            items[0].description.as_deref(),
            Some("Guessed from content")
        );
        assert_eq!(items[1].separator.as_deref(), Some(""));
        assert_eq!(active, Some(1));
        assert_eq!(keys.iter().filter(|key| **key == "windows1252").count(), 1);
        // A guess of the configured encoding is no guess.
        let (_, keys, _) = encoding_items(true, Some("utf8"), None);
        assert_eq!(keys[0], "utf8");
    }

    fn open<'a>(
        bytes: &[u8],
        cx: &'a mut TestAppContext,
    ) -> (
        tempfile::TempDir,
        std::path::PathBuf,
        Entity<Shell>,
        &'a mut VisualTestContext,
    ) {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.txt");
        fs::write(&path, bytes).unwrap();
        cx.update(crate::keymap::install);
        let file = path.clone();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
            shell.open(file, window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (dir, path, shell, cx)
    }

    fn text(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
        shell.read_with(cx, |shell, cx| {
            shell
                .active_doc()
                .unwrap()
                .view
                .read(cx)
                .editor
                .buffer()
                .text()
        })
    }

    fn encoding_label(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
        shell.update(cx, |shell, cx| {
            shell
                .status_items(cx)
                .into_iter()
                .find(|item| item.name == "status-encoding")
                .map(|item| item.text)
                .unwrap_or_default()
        })
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds(name).unwrap();
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    }

    fn dirty(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
        shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx))
    }

    #[gpui::test]
    fn a_save_with_an_encoding_that_does_not_happen_keeps_the_old_one(cx: &mut TestAppContext) {
        let (_dir, path, shell, cx) = open("日本".as_bytes(), cx);
        let windows_1252 = encoding_of("windows1252").unwrap();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.save_with(windows_1252, window, cx))
        });
        cx.run_until_parked();
        // The text has no Windows 1252: Save as UTF-8, or Cancel.
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        assert_eq!(fs::read(&path).unwrap(), "日本".as_bytes());
        assert_eq!(encoding_label(&shell, cx), "UTF-8");
        assert!(!dirty(&shell, cx));
    }

    /// Saves a read-only file with Windows 1252, which fails.
    fn fail_to_save_with(shell: &Entity<Shell>, path: &Path, cx: &mut VisualTestContext) {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions).unwrap();
        let windows_1252 = encoding_of("windows1252").unwrap();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.save_with(windows_1252, window, cx))
        });
        cx.run_until_parked();
        assert_eq!(fs::read(path).unwrap(), "é".as_bytes());
    }

    #[gpui::test]
    fn overwrite_after_a_failed_save_with_an_encoding_uses_that_encoding(cx: &mut TestAppContext) {
        let (_dir, path, shell, cx) = open("é".as_bytes(), cx);
        fail_to_save_with(&shell, &path, cx);
        press(&shell, "Overwrite", cx);
        assert_eq!(fs::read(&path).unwrap(), [0xe9]);
        assert_ne!(encoding_label(&shell, cx), "UTF-8");
    }

    #[gpui::test]
    fn save_as_after_a_failed_save_with_an_encoding_uses_that_encoding(cx: &mut TestAppContext) {
        let (dir, path, shell, cx) = open("é".as_bytes(), cx);
        fail_to_save_with(&shell, &path, cx);
        press(&shell, "Save As...", cx);
        let other = dir.path().join("b.txt");
        cx.simulate_new_path_selection(|_| Some(other.clone()));
        cx.run_until_parked();
        assert_eq!(fs::read(&other).unwrap(), [0xe9]);
    }

    #[gpui::test]
    fn a_preview_that_is_replaced_takes_its_save_error_with_it(cx: &mut TestAppContext) {
        let (dir, _path, shell, cx) = open(b"first", cx);
        let preview = |path: &Path, cx: &mut VisualTestContext| {
            let path = path.to_owned();
            cx.update(|window, cx| {
                shell.update(cx, |shell, cx| {
                    shell.open_from_explorer(path, false, window, cx)
                })
            });
            cx.run_until_parked();
        };
        let (one, two) = (dir.path().join("b.txt"), dir.path().join("c.txt"));
        fs::write(&one, "é").unwrap();
        fs::write(&two, "two").unwrap();
        preview(&one, cx);
        fail_to_save_with(&shell, &one, cx);
        assert_eq!(listed(&shell, cx).len(), 1);
        preview(&two, cx);
        assert_eq!(listed(&shell, cx), []);
    }

    #[gpui::test]
    fn a_reopen_that_fails_keeps_the_backup(cx: &mut TestAppContext) {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.txt");
        fs::write(&path, "one").unwrap();
        let user = dir.path().join("user");
        cx.update(crate::keymap::install);
        let (file, folder) = (path.clone(), user.clone());
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
            shell.keep_backups_in(&folder);
            shell.open(file, window, cx);
            shell
        });
        cx.run_until_parked();
        cx.simulate_input("x");
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.back_up_now(cx));
        cx.run_until_parked();
        let backups = state::Backups::new(&user);
        assert_eq!(backups.list().len(), 1);
        fs::remove_file(&path).unwrap();
        let windows_1252 = encoding_of("windows1252").unwrap();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.reopen_with(windows_1252, window, cx))
        });
        cx.run_until_parked();
        cx.simulate_prompt_answer("Discard Changes and Reopen");
        cx.run_until_parked();
        // Could not open 'a.txt'.
        cx.simulate_prompt_answer("OK");
        cx.run_until_parked();
        assert!(text(&shell, cx).contains('x'));
        assert!(dirty(&shell, cx));
        assert_eq!(backups.list().len(), 1);
    }

    #[gpui::test]
    fn a_file_reopens_and_saves_with_the_encoding_picked(cx: &mut TestAppContext) {
        let (_dir, path, shell, cx) = open("café".as_bytes(), cx);
        assert_eq!(encoding_label(&shell, cx), "UTF-8");
        // Reopen with Encoding, Western (Windows 1252).
        click("status-encoding", cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_input("1252");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(text(&shell, cx), "cafÃ©");
        assert_eq!(encoding_label(&shell, cx), "Windows 1252");
        // Save with Encoding, UTF-16 LE: the file is written again.
        click("status-encoding", cx);
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        cx.simulate_input("16 le");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let mut expected = vec![0xff, 0xfe];
        expected.extend("cafÃ©".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(fs::read(&path).unwrap(), expected);
        assert_eq!(encoding_label(&shell, cx), "UTF-16 LE");
        let dirty = shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx));
        assert!(!dirty);
    }
}
