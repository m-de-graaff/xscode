use crate::notifications::testing::{listed, press};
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
        shell.open_or_restore(file, None, window, cx);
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
        let doc = shell.active_doc().unwrap();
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
    shows(&shell, cx, &format!("{DIRTY}x"), "x");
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
    // No question: a notification.
    assert!(!cx.has_pending_prompt());
    assert_eq!(listed(&shell, cx).len(), 1);
    shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone");
    cx.simulate_input("y");
    wait(cx, Duration::from_secs(2));
    assert!(!cx.has_pending_prompt());
    assert_eq!(fs::read(&path).unwrap(), b"one");
    // A save that was asked for can make the file writable.
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    press(&shell, "Overwrite", cx);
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
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    press(&shell, "Overwrite", cx);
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

#[gpui::test]
fn text_that_was_thrown_away_does_not_come_back(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = options(AutoSave::Off, HotExit::Off);
    let (_shell, cx) = window(cx, dir.path(), Some(path), files);
    cx.simulate_input("x");
    wait(cx, BACKUP_DELAY);
    assert_eq!(backups(&dir).list().len(), 1);
    cx.simulate_close();
    cx.run_until_parked();
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert!(backups(&dir).list().is_empty());
}

#[gpui::test]
fn saving_deletes_a_backup_that_was_not_recorded(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    // As a backup whose write finished after the next keystroke dropped its task.
    let resource = Resource::File(path);
    backups(&dir)
        .write(&resource, &state::Meta::default(), ["xone"])
        .unwrap();
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    wait(cx, BACKUP_DELAY);
    assert!(backups(&dir).list().is_empty());
}

#[gpui::test]
fn a_backup_of_bytes_that_are_not_text_is_not_saved_by_itself(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    // The mark makes it UTF-8, where \xFF is not text.
    let path = file(&dir, b"\xEF\xBB\xBFa\xFF");
    let (_shell, window_cx) = window(cx, dir.path(), Some(path.clone()), FileOptions::default());
    window_cx.simulate_input("x");
    window_cx.simulate_close();
    window_cx.run_until_parked();

    let files = options(AutoSave::AfterDelay, HotExit::OnExit);
    let (_shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    cx.simulate_input("y");
    wait(cx, Duration::from_millis(files.auto_save_delay));
    assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBFa\xFF");
}

#[gpui::test]
fn turning_auto_save_off_stops_a_waiting_save(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = options(AutoSave::AfterDelay, HotExit::OnExit);
    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    cx.simulate_input("x");
    shell.update(cx, |shell, _| {
        shell.settings.files.auto_save = AutoSave::Off
    });
    wait(cx, Duration::from_millis(files.auto_save_delay));
    assert_eq!(fs::read(&path).unwrap(), b"one");
}

#[gpui::test]
fn a_backup_that_fails_keeps_the_window_unless_told_otherwise(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    // The backups folder cannot be made.
    fs::create_dir_all(dir.path().join("user")).unwrap();
    fs::write(dir.path().join("user").join("Backups"), b"").unwrap();
    let (shell, cx) = window(cx, dir.path(), Some(path), FileOptions::default());
    cx.simulate_input("x");
    cx.simulate_close();
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
    assert!(!shell.read_with(cx, |shell, _| shell.closed));
    cx.simulate_close();
    cx.run_until_parked();
    cx.simulate_prompt_answer("Quit Anyway");
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.closed));
}

#[gpui::test]
fn a_failed_auto_save_is_a_notification_until_a_save_works(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = file(&dir, b"one");
    let files = FileOptions {
        auto_save: AutoSave::AfterDelay,
        auto_save_delay: 1000,
        ..FileOptions::default()
    };
    let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).unwrap();
    cx.simulate_input("x");
    wait(cx, Duration::from_millis(1000));
    let error = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        listed(shell, cx)
            .first()
            .map(|listed| listed.message.clone())
    };
    assert_eq!(
        error(&shell, cx).as_deref(),
        Some(
            "Failed to save 'a.txt': File is read-only. Select 'Overwrite' to attempt to make \
             it writeable."
        )
    );
    // Not in the status bar.
    shell.update(cx, |shell, cx| {
        assert!(shell.status_items(cx).iter().all(|item| !item.error));
    });
    // More typing does not take it away; a save that works does.
    cx.simulate_input("y");
    wait(cx, Duration::from_millis(1000));
    assert!(error(&shell, cx).is_some());
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(error(&shell, cx), None);
    assert_eq!(fs::read(&path).unwrap(), b"xyone");
}
