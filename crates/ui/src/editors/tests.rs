//! Tabs in the editor area, through the window as the user works it.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use state::{Backups, StateStore, WorkspaceId};
use tempfile::{TempDir, tempdir};

use crate::shell::Shell;

pub(crate) struct Setup {
    pub user: TempDir,
    pub project: TempDir,
}

impl Setup {
    pub fn path(&self, name: &str) -> PathBuf {
        self.project.path().join(name)
    }
}

/// A user data folder, and a project with `a.txt`, `b.txt` and `src/c.rs`.
pub(crate) fn setup() -> Setup {
    let project = tempdir().unwrap();
    fs::write(project.path().join("a.txt"), "aaa").unwrap();
    fs::write(project.path().join("b.txt"), "bbb").unwrap();
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(project.path().join("src/c.rs"), "fn c() {}").unwrap();
    Setup {
        user: tempdir().unwrap(),
        project,
    }
}

/// The project open in a 1200 by 800 window, these files opened in turn.
pub(crate) fn start<'a>(
    cx: &'a mut TestAppContext,
    setup: &Setup,
    files: &[&str],
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    cx.update(crate::keymap::install);
    let user = setup.user.path().to_owned();
    let folder = setup.project.path().to_owned();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let store = Rc::new(StateStore::open(&user).unwrap());
        let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
        shell.use_files_in(&user, window, cx);
        shell.keep_backups_in(&user);
        shell.start_up(Some(folder), None, window, cx);
        shell
    });
    cx.simulate_resize(size(px(1200.0), px(800.0)));
    cx.run_until_parked();
    for file in files {
        open(&shell, cx, &setup.path(file));
    }
    (shell, cx)
}

pub(crate) fn open(shell: &Entity<Shell>, cx: &mut VisualTestContext, path: &Path) {
    let path = path.to_owned();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path, window, cx)));
    cx.run_until_parked();
}

/// The tabs of the active group, as they read.
pub(crate) fn tabs(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, _| shell.tab_labels())
}

/// The name of the active editor's file.
pub(crate) fn active(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<String> {
    shell.read_with(cx, |shell, _| shell.active_doc().map(|doc| doc.name()))
}

pub(crate) fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.active_doc().unwrap();
        doc.view.read(cx).editor.buffer().text()
    })
}

fn title(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, _| shell.title.to_string())
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
    let bounds = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_second_file_opens_in_a_tab_of_its_own(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    assert_eq!(text(&shell, cx), "bbb");
    // Side by side in the tab bar, the second to the right of the first.
    let a = cx.debug_bounds("tab-a.txt").unwrap();
    let b = cx.debug_bounds("tab-b.txt").unwrap();
    assert_eq!(a.origin.y, b.origin.y);
    assert!(b.origin.x >= a.origin.x + a.size.width);
}

#[gpui::test]
fn opening_an_open_file_shows_its_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_input("x");
    open(&shell, cx, &setup.path("a.txt"));
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    // Nothing was asked: the unsaved b.txt stays open.
    assert!(!cx.has_pending_prompt());
    open(&shell, cx, &setup.path("b.txt"));
    assert_eq!(text(&shell, cx), "xbbb");
}

#[gpui::test]
fn a_click_on_a_tab_shows_its_file_with_its_cursor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("end");
    click(cx, "tab-a.txt");
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    assert_eq!(title(&shell, cx).split(" - ").next(), Some("a.txt"));
    // The editor has the keyboard.
    cx.simulate_input("1");
    assert_eq!(text(&shell, cx), "1aaa");
    click(cx, "tab-b.txt");
    cx.simulate_input("2");
    assert_eq!(text(&shell, cx), "bbb2");
}

#[gpui::test]
fn ctrl_w_closes_the_tab_and_shows_the_one_used_before(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    click(cx, "tab-a.txt");
    click(cx, "tab-c.rs");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    cx.simulate_keystrokes("ctrl-f4");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert!(tabs(&shell, cx).is_empty());
    assert!(cx.debug_bounds("tab-bar").is_none());
    assert!(!title(&shell, cx).contains(".txt"));
}

#[gpui::test]
fn closing_a_tab_with_unsaved_changes_asks_first(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);

    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(setup.path("b.txt")).unwrap(), "xbbb");
    assert_eq!(tabs(&shell, cx), ["a.txt"]);

    cx.simulate_input("y");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "aaa");
    assert!(tabs(&shell, cx).is_empty());
}

#[gpui::test]
fn new_untitled_files_take_the_first_free_number(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &[]);
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["Untitled-1", "Untitled-2"]);
    click(cx, "tab-Untitled-1");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["Untitled-2", "Untitled-1"]);
}

#[gpui::test]
fn closing_the_window_asks_about_every_unsaved_file(cx: &mut TestAppContext) {
    let setup = setup();
    fs::create_dir_all(setup.user.path().join("User")).unwrap();
    fs::write(
        setup.user.path().join("User/settings.json"),
        r#"{ "files.hotExit": "off" }"#,
    )
    .unwrap();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_input("x");
    click(cx, "tab-a.txt");
    cx.simulate_input("y");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.close_window(window, cx)));
    cx.run_until_parked();
    let prompt = cx.pending_prompt().unwrap();
    assert_eq!(
        prompt.0,
        "Do you want to save the changes to the following 2 files?"
    );
    assert_eq!(
        prompt.1,
        "a.txt\nb.txt\n\nYour changes will be lost if you don't save them."
    );
    cx.simulate_prompt_answer("Save All");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "yaaa");
    assert_eq!(fs::read_to_string(setup.path("b.txt")).unwrap(), "xbbb");
}

#[gpui::test]
fn each_unsaved_file_is_backed_up(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_input("x");
    click(cx, "tab-a.txt");
    cx.simulate_input("y");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    let id = WorkspaceId::for_folder(setup.project.path()).unwrap();
    let backups = Backups::for_workspace(setup.user.path(), Some(&id));
    let mut texts: Vec<String> = backups.list().into_iter().map(|b| b.text).collect();
    texts.sort();
    assert_eq!(texts, ["xbbb", "yaaa"]);
    drop(shell);
}

#[gpui::test]
fn deleting_a_file_in_the_explorer_closes_only_its_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.files_deleted(&[setup.path("a.txt")], window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn moving_a_folder_moves_the_files_open_from_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["src/c.rs", "a.txt"]);
    let (from, to) = (setup.path("src"), setup.path("lib"));
    fs::rename(&from, &to).unwrap();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx)));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        let paths: Vec<_> = shell.documents.iter().map(|doc| doc.path.clone()).collect();
        assert!(paths.contains(&Some(to.join("c.rs"))), "{paths:?}");
    });
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt"]);
}

#[gpui::test]
fn a_file_in_a_tab_behind_is_read_again_when_another_program_changes_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
    crate::explorer::tests::watch(&explorer, cx);
    fs::write(setup.path("a.txt"), "theirs").unwrap();
    crate::explorer::tests::until(cx, |cx| {
        shell.read_with(cx, |shell, cx| {
            shell
                .documents
                .iter()
                .any(|doc| doc.view.read(cx).editor.buffer().text() == "theirs")
        })
    });
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn close_saved_and_close_all_in_the_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    click(cx, "tab-b.txt");
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-k u");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    open(&shell, cx, &setup.path("a.txt"));
    // Close All asks about b.txt, and closes nothing when cancelled.
    cx.simulate_keystrokes("ctrl-k w");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt", "a.txt"]);
    cx.simulate_keystrokes("ctrl-k ctrl-w");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Don't Save");
    cx.run_until_parked();
    assert!(tabs(&shell, cx).is_empty());
}
