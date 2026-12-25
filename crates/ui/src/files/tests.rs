use std::fs;
use std::sync::Arc;
use std::time::Duration;

use backend::{Backend, DirEntry, FileContent, FileStat, LocalBackend, Reply, Stat, Watch};
use gpui::{EntityInputHandler, TestAppContext, VisualTestContext};
use tempfile::{TempDir, tempdir};

use super::*;
use crate::notifications::model::Severity;
use crate::notifications::testing::{Listed, listed, press};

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
    cx.update(crate::keymap::install);
    let file = path.clone();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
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
        let doc = shell.active_doc().unwrap();
        assert_eq!(doc.view.read(cx).editor.buffer().text(), text);
    });
}

/// Another program writes the file, later than the app did.
fn change(path: &Path, bytes: &[u8]) {
    let modified = fs::metadata(path).unwrap().modified().unwrap();
    fs::write(path, bytes).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(modified + Duration::from_secs(2))
        .unwrap();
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
fn an_edit_is_saved_and_undone(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"\xEF\xBB\xBFone\r\ntwo\n"));
    shows(&shell, cx, "a.txt", "one\r\ntwo\n");
    cx.simulate_input("x");
    shows(&shell, cx, "\u{25cf} a.txt", "xone\r\ntwo\n");
    cx.simulate_keystrokes("ctrl-s");
    shows(&shell, cx, "a.txt", "xone\r\ntwo\n");
    assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBFxone\r\ntwo\n");
    // Typing after a save is undone on its own, back to the saved text.
    cx.simulate_input("y");
    cx.simulate_keystrokes("ctrl-z");
    shows(&shell, cx, "a.txt", "xone\r\ntwo\n");
    cx.simulate_keystrokes("ctrl-z");
    shows(&shell, cx, "\u{25cf} a.txt", "one\r\ntwo\n");
}

#[gpui::test]
fn saving_without_a_change_does_not_write(cx: &mut TestAppContext) {
    let (_dir, path, _, cx) = open(cx, Some(b"one"));
    change(&path, b"theirs");
    cx.simulate_keystrokes("ctrl-s");
    assert!(!cx.has_pending_prompt());
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
}

#[gpui::test]
fn a_missing_file_is_created_by_saving(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, None);
    shows(&shell, cx, "a.txt", "");
    assert!(!path.exists());
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"");
}

#[gpui::test]
fn a_new_file_asks_for_a_name(cx: &mut TestAppContext) {
    let (dir, _, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("x");
    shows(&shell, cx, "\u{25cf} x", "x");
    cx.simulate_keystrokes("ctrl-s");
    let path = dir.path().join("b.txt");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    shows(&shell, cx, "b.txt", "x");
    assert_eq!(fs::read(&path).unwrap(), b"x");
}

#[gpui::test]
fn a_file_saved_under_a_name_takes_its_language_and_shows_in_the_explorer(cx: &mut TestAppContext) {
    let (dir, _, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(800.0)));
    let root = dir.path().to_owned();
    shell.update(cx, |shell, cx| {
        let explorer = shell.explorer.clone();
        explorer.update(cx, |explorer, cx| {
            explorer.set_root(Some(root), &[], 0.0, cx)
        });
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("x");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.active_doc().unwrap().language_id, "plaintext");
    });
    cx.simulate_keystrokes("ctrl-s");
    // In the folder the explorer shows.
    let path = dir.path().join("main.rs");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    shows(&shell, cx, "main.rs", "x");
    let explorer = shell.read_with(cx, |shell, cx| {
        let doc = shell.active_doc().unwrap();
        assert_eq!(doc.language_id, "rust");
        let language = doc.view.read(cx).editor.language();
        assert_eq!(language, Some(syntax::Language::Rust));
        shell.explorer.clone()
    });
    explorer.read_with(cx, |explorer, _| {
        assert_eq!(explorer.selected(), std::slice::from_ref(&path));
    });
    assert!(cx.debug_bounds("explorer-row-main.rs").is_some());
}

#[gpui::test]
fn saving_under_another_name_leaves_the_first_file(cx: &mut TestAppContext) {
    let (dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-shift-s");
    let other = dir.path().join("b.txt");
    cx.simulate_new_path_selection(|folder| {
        assert_eq!(folder, dir.path());
        Some(other.clone())
    });
    cx.run_until_parked();
    shows(&shell, cx, "b.txt", "xone");
    assert_eq!(fs::read(&path).unwrap(), b"one");
    assert_eq!(fs::read(&other).unwrap(), b"xone");
}

/// VS Code's `staleSaveError`.
const NEWER: &str = "Failed to save 'a.txt': The content of the file is newer. Please compare \
                     your version with the file contents or overwrite the content of the file \
                     with your changes.";

fn read_only(path: &Path, on: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(on);
    fs::set_permissions(path, permissions).unwrap();
}

#[gpui::test]
fn a_changed_file_is_overwritten_only_from_the_notification(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    change(&path, b"theirs");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    // An error notification, not a question.
    assert!(!cx.has_pending_prompt());
    assert_eq!(
        listed(&shell, cx),
        [Listed {
            severity: Severity::Error,
            message: NEWER.to_owned(),
            buttons: vec!["Overwrite".to_owned()],
        }]
    );
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    shows(&shell, cx, "\u{25cf} a.txt", "xone");
    press(&shell, "Overwrite", cx);
    assert_eq!(fs::read(&path).unwrap(), b"xone");
    shows(&shell, cx, "a.txt", "xone");
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn a_read_only_file_is_overwritten_from_the_notification(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"one");
    assert_eq!(
        listed(&shell, cx),
        [Listed {
            severity: Severity::Error,
            message: "Failed to save 'a.txt': File is read-only. Select 'Overwrite' to attempt \
                      to make it writeable."
                .to_owned(),
            buttons: vec![
                "Overwrite".to_owned(),
                "Save As...".to_owned(),
                "Revert".to_owned()
            ],
        }]
    );
    press(&shell, "Overwrite", cx);
    assert_eq!(fs::read(&path).unwrap(), b"xone");
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn revert_takes_the_text_of_the_file(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    press(&shell, "Revert", cx);
    shows(&shell, cx, "a.txt", "one");
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn save_as_saves_under_another_name(cx: &mut TestAppContext) {
    let (dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    press(&shell, "Save As...", cx);
    let other = dir.path().join("b.txt");
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    shows(&shell, cx, "b.txt", "xone");
    assert_eq!(fs::read(&other).unwrap(), b"xone");
    assert_eq!(fs::read(&path).unwrap(), b"one");
}

#[gpui::test]
fn the_notification_closes_when_the_file_is_saved(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    // A second failure is the same notification.
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(listed(&shell, cx).len(), 1);
    read_only(&path, false);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone");
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn the_notification_closes_when_the_file_is_closed_without_saving(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(listed(&shell, cx).len(), 1);
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.active_doc().is_none()));
    // Its buttons would have no file to act on.
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn revert_is_not_offered_when_save_as_failed_for_another_file(cx: &mut TestAppContext) {
    let (dir, _path, shell, cx) = open(cx, Some(b"one"));
    let other = dir.path().join("b.txt");
    fs::write(&other, b"two").unwrap();
    read_only(&other, true);
    cx.simulate_input("x");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.run("workbench.action.files.saveAs", window, cx)
        })
    });
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(other.clone()));
    cx.run_until_parked();
    // It would throw away the changes of a.txt.
    assert_eq!(
        listed(&shell, cx).remove(0).buttons,
        ["Overwrite", "Save As..."]
    );
    // Overwrite still means the file that was chosen.
    press(&shell, "Overwrite", cx);
    assert_eq!(fs::read(&other).unwrap(), b"xone");
}

#[gpui::test]
fn overwrite_after_a_rename_writes_the_file_under_its_new_name(cx: &mut TestAppContext) {
    let (dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let renamed = dir.path().join("b.txt");
    fs::rename(&path, &renamed).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.file_moved(&path, &renamed, window, cx)
        })
    });
    cx.run_until_parked();
    press(&shell, "Overwrite", cx);
    assert_eq!(fs::read(&renamed).unwrap(), b"xone");
    assert!(!path.exists());
    shows(&shell, cx, "b.txt", "xone");
}

#[gpui::test]
fn the_notification_closes_when_the_window_changes_folder(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(listed(&shell, cx).len(), 1);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.use_folder(None, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(listed(&shell, cx), []);
}

#[gpui::test]
fn a_revert_that_cannot_read_the_file_says_so(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    read_only(&path, true);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    read_only(&path, false);
    fs::remove_file(&path).unwrap();
    press(&shell, "Revert", cx);
    let error = listed(&shell, cx).remove(0);
    assert!(
        error.message.starts_with("Failed to revert 'a.txt': "),
        "{}",
        error.message
    );
    // The changes stay.
    let text = shell.read_with(cx, |shell, cx| {
        let doc = shell.active_doc().unwrap();
        doc.view.read(cx).editor.buffer().text()
    });
    assert_eq!(text, "xone");
}

#[gpui::test]
fn a_character_the_encoding_lacks_is_never_replaced(cx: &mut TestAppContext) {
    let (_dir, path, _, cx) = open(cx, Some(b"caf\xE9 cr\xE8me"));
    cx.simulate_input("\u{20AC}");
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"\x80caf\xE9 cr\xE8me");
    cx.simulate_input("🐶");
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"\x80caf\xE9 cr\xE8me");
    cx.simulate_prompt_answer("Save as UTF-8");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), "€🐶café crème".as_bytes());
}

#[gpui::test]
fn bytes_that_are_not_text_are_lost_only_after_a_question(cx: &mut TestAppContext) {
    let bytes = b"\xEF\xBB\xBFa\xFF";
    let (_dir, path, _, cx) = open(cx, Some(bytes));
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Save Anyway");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), "\u{FEFF}xa\u{FFFD}".as_bytes());
}

#[gpui::test]
fn a_binary_file_is_not_shown(cx: &mut TestAppContext) {
    let (_dir, _, shell, cx) = open(cx, Some(b"\0\0\x01"));
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not open 'a.txt'.");
    assert!(detail.starts_with("It is a binary file"));
    cx.simulate_prompt_answer("OK");
    shell.read_with(cx, |shell, _| assert!(shell.active_doc().is_none()));
    // The keys still work.
    cx.simulate_keystrokes("ctrl-n");
    shows(&shell, cx, "Untitled-1", "");
}

#[gpui::test]
fn another_file_opens_in_its_own_tab_and_the_changes_stay(cx: &mut TestAppContext) {
    let (dir, path, shell, cx) = open(cx, Some(b"one"));
    let other = dir.path().join("b.txt");
    fs::write(&other, "two").unwrap();
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-o");
    cx.simulate_path_prompt_response(|_| Some(vec![other.clone()]));
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    shows(&shell, cx, "b.txt", "two");
    let dirty = shell.read_with(cx, |shell, cx| {
        let id = shell.doc_by_path(&path).unwrap();
        shell.doc(id).unwrap().is_dirty(cx)
    });
    assert!(dirty);
    assert_eq!(fs::read(&path).unwrap(), b"one");
}

#[gpui::test]
fn opening_an_open_file_shows_its_tab_with_the_changes(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-o");
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    shows(&shell, cx, "\u{25cf} a.txt", "xone");
}

#[gpui::test]
fn the_window_closes_after_the_question(cx: &mut TestAppContext) {
    let (_dir, path, _, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    assert!(!cx.simulate_close());
    cx.run_until_parked();
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    // The same with a key.
    cx.simulate_keystrokes("ctrl-shift-w");
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0);
    assert_eq!(fs::read(&path).unwrap(), b"xone");
}

#[gpui::test]
fn the_window_closes_while_an_input_method_composes(cx: &mut TestAppContext) {
    let (_dir, _path, shell, cx) = open(cx, Some(b"one"));
    let view = shell.read_with(cx, |shell, _| shell.active_doc().unwrap().view.clone());
    view.update_in(cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "k", Some(1..1), window, cx);
    });
    cx.simulate_keystrokes("ctrl-s");
    assert!(view.read_with(cx, |view, _| view.composing.is_some()));
    cx.simulate_keystrokes("alt-f4");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "asks about the changes");
}

#[gpui::test]
fn the_window_waits_for_a_running_save(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    shell.update_in(cx, |shell, window, cx| {
        assert!(shell.run("workbench.action.files.save", window, cx));
        assert!(!shell.may_close(window, cx));
    });
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(cx.windows().len(), 0);
    assert_eq!(fs::read(&path).unwrap(), b"xone");
}

#[gpui::test]
fn a_file_created_by_another_program_is_not_overwritten(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, None);
    fs::write(&path, "theirs").unwrap();
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    assert_eq!(listed(&shell, cx)[0].message, NEWER);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    press(&shell, "Overwrite", cx);
    assert_eq!(fs::read(&path).unwrap(), b"x");
}

/// Every write stops halfway.
struct FullDisk;

impl Backend for FullDisk {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        LocalBackend.read(path)
    }

    fn write(&self, path: &Path, _: Vec<u8>, _: WriteOptions) -> Reply<FileStat> {
        fs::write(path, "").unwrap();
        Box::pin(async { Err(FileError::Incomplete("The disk is full.".into())) })
    }

    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
        LocalBackend.list(path)
    }

    fn stat(&self, path: &Path) -> Reply<Stat> {
        LocalBackend.stat(path)
    }

    fn create_folder(&self, path: &Path) -> Reply<()> {
        LocalBackend.create_folder(path)
    }

    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        LocalBackend.rename(from, to, overwrite)
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        LocalBackend.copy(from, to, overwrite)
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
        LocalBackend.delete(path, to_trash)
    }

    fn has_trash(&self, path: &Path) -> bool {
        LocalBackend.has_trash(path)
    }

    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        LocalBackend.watch(root, excludes)
    }
}

#[gpui::test]
fn after_a_failed_write_the_text_counts_as_unsaved(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    shell.update(cx, |shell, _| shell.backend = Arc::new(FullDisk));
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let message = "Failed to save 'a.txt': The file may now be incomplete. The disk is full.";
    assert_eq!(listed(&shell, cx)[0].message, message);
    assert_eq!(
        listed(&shell, cx)[0].buttons,
        ["Retry", "Save As...", "Revert"]
    );
    // The text is as it was opened, but the file is not.
    cx.simulate_keystrokes("ctrl-z");
    shows(&shell, cx, "\u{25cf} a.txt", "one");
    shell.update(cx, |shell, _| shell.backend = Arc::new(LocalBackend));
    cx.simulate_keystrokes("ctrl-s");
    assert!(!cx.has_pending_prompt());
    shows(&shell, cx, "a.txt", "one");
    assert_eq!(fs::read(&path).unwrap(), b"one");
}

#[gpui::test]
fn a_file_clicked_in_the_explorer_opens_in_the_editor(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "one").unwrap();
    fs::write(dir.path().join("b.txt"), "two").unwrap();
    let file = dir.path().join("a.txt");
    let root = dir.path().to_owned();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.use_folder(Some(root), window, cx);
        shell.open(file, window, cx);
        shell
    });
    cx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(800.0)));
    cx.run_until_parked();
    let folder = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    shows(&shell, cx, &format!("a.txt - {folder}"), "one");

    let row = cx.debug_bounds("explorer-row-b.txt").unwrap();
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    shows(&shell, cx, &format!("b.txt - {folder}"), "two");
    // Still the same folder, with the new file selected.
    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
    explorer.read_with(cx, |explorer, _| {
        assert_eq!(explorer.root(), Some(dir.path()));
        assert_eq!(explorer.selected(), [dir.path().join("b.txt")]);
    });
}
