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
