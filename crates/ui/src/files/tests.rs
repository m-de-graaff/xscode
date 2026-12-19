use std::fs;
use std::sync::Arc;
use std::time::Duration;

use backend::{Backend, DirEntry, FileContent, FileStat, LocalBackend, Reply, Stat, Watch};
use gpui::{EntityInputHandler, TestAppContext, VisualTestContext};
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
        let doc = shell.document.as_ref().unwrap();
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
    shows(&shell, cx, "\u{25cf} Untitled-1", "x");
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
        explorer.update(cx, |explorer, cx| explorer.set_root(Some(root), &[], cx));
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("x");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.document.as_ref().unwrap().language_id, "plaintext");
    });
    cx.simulate_keystrokes("ctrl-s");
    // In the folder the explorer shows.
    let path = dir.path().join("main.rs");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    shows(&shell, cx, "main.rs", "x");
    let explorer = shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref().unwrap();
        assert_eq!(doc.language_id, "rust");
        let language = doc.view.read(cx).editor.language();
        assert_eq!(language, Some(syntax::Language::Rust));
        shell.explorer.clone()
    });
    explorer.read_with(cx, |explorer, _| {
        assert_eq!(explorer.selected(), Some(path.as_path()));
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

#[gpui::test]
fn a_changed_file_is_overwritten_only_after_a_question(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    change(&path, b"theirs");
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    shows(&shell, cx, "\u{25cf} a.txt", "xone");
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Overwrite");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone");
    shows(&shell, cx, "a.txt", "xone");
}

#[gpui::test]
fn a_read_only_file_is_overwritten_after_a_question(cx: &mut TestAppContext) {
    let (_dir, path, _, cx) = open(cx, Some(b"one"));
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(fs::read(&path).unwrap(), b"one");
    cx.simulate_prompt_answer("Overwrite");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"xone");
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
    shell.read_with(cx, |shell, _| assert!(shell.document.is_none()));
    // The keys still work.
    cx.simulate_keystrokes("ctrl-n");
    shows(&shell, cx, "Untitled-1", "");
}

#[gpui::test]
fn opening_another_file_asks_about_changes(cx: &mut TestAppContext) {
    let (dir, path, shell, cx) = open(cx, Some(b"one"));
    let other = dir.path().join("b.txt");
    fs::write(&other, "two").unwrap();
    cx.simulate_input("x");
    for (answer, title, text) in [
        ("Cancel", "\u{25cf} a.txt", "xone"),
        ("Save", "b.txt", "two"),
    ] {
        cx.simulate_keystrokes("ctrl-o");
        cx.simulate_path_prompt_response(|_| Some(vec![other.clone()]));
        cx.run_until_parked();
        cx.simulate_prompt_answer(answer);
        cx.run_until_parked();
        shows(&shell, cx, title, text);
    }
    assert_eq!(fs::read(&path).unwrap(), b"xone");
}

#[gpui::test]
fn opening_the_same_file_shows_what_was_just_saved(cx: &mut TestAppContext) {
    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-o");
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    cx.run_until_parked();
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    shows(&shell, cx, "a.txt", "xone");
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
    let view = shell.read_with(cx, |shell, _| shell.document.as_ref().unwrap().view.clone());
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
    let (_dir, path, _, cx) = open(cx, None);
    fs::write(&path, "theirs").unwrap();
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_prompt_answer("Overwrite");
    cx.run_until_parked();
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
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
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
        assert_eq!(
            explorer.selected(),
            Some(dir.path().join("b.txt").as_path())
        );
    });
}
