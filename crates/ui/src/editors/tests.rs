//! Tabs in the editor area, through the window as the user works it.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Entity, Focusable, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size,
};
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

/// The user's `settings.json`, before the window starts.
pub(crate) fn user_settings(setup: &Setup, json: &str) {
    fs::create_dir_all(setup.user.path().join("User")).unwrap();
    fs::write(setup.user.path().join("User/settings.json"), json).unwrap();
}

/// Files `f01.txt` to `fNN.txt`, with names long enough to fill the tab bar.
fn many_files(setup: &Setup, count: usize) -> Vec<String> {
    (1..=count)
        .map(|n| {
            let name = format!("a-file-with-a-long-name-{n:02}.txt");
            fs::write(setup.path(&name), "x").unwrap();
            name
        })
        .collect()
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> gpui::Bounds<gpui::Pixels> {
    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"))
}

fn exists(cx: &mut VisualTestContext, name: &str) -> bool {
    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
    cx.debug_bounds(name).is_some()
}

#[gpui::test]
fn the_same_name_in_two_folders_shows_where_each_file_is(cx: &mut TestAppContext) {
    let setup = setup();
    for folder in ["src/x", "src/y"] {
        fs::create_dir_all(setup.path(folder)).unwrap();
        fs::write(setup.path(&format!("{folder}/mod.rs")), "").unwrap();
    }
    let (shell, cx) = start(cx, &setup, &["a.txt", "src/x/mod.rs", "src/y/mod.rs"]);
    let labels = shell.read_with(cx, |shell, _| shell.tab_descriptions());
    let expected = [("a.txt", ""), ("mod.rs", "…\\x"), ("mod.rs", "…\\y")];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(name, description)| ((*name).into(), (*description).into()))
        .collect();
    assert_eq!(labels, expected);
    let x = bounds(cx, "tab-description-mod.rs-…\\x");
    assert!(x.origin.x > bounds(cx, "tab-name-mod.rs-…\\x").origin.x);
    // A name no other tab has has none.
    assert!(!exists(cx, "tab-description-a.txt-"));
}

#[gpui::test]
fn an_untitled_tab_reads_the_first_words_of_its_text(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &[]);
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_input("  hello   world");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("more");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["hello world"]);
    assert!(title(&shell, cx).starts_with("\u{25cf} hello world"));
    // Its backup keeps the name it was given.
    let untitled = shell.read_with(cx, |shell, _| shell.active_doc().unwrap().untitled.clone());
    assert_eq!(untitled, "Untitled-1");
    // Once the text is gone, so is that name.
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["Untitled-1"]);
}

#[gpui::test]
fn untitled_label_format_name_keeps_the_number(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.untitled.labelFormat": "name" }"#,
    );
    let (shell, cx) = start(cx, &setup, &[]);
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("hello");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["Untitled-1"]);
}

#[gpui::test]
fn the_close_button_closes_its_own_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    // On the active tab it shows; on another one when the mouse is over it.
    assert!(exists(cx, "tab-close-b.txt"));
    let a = bounds(cx, "tab-a.txt");
    cx.simulate_mouse_move(a.center(), None, Modifiers::none());
    cx.run_until_parked();
    click(cx, "tab-close-a.txt");
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn a_middle_click_closes_the_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    let a = bounds(cx, "tab-a.txt").center();
    cx.simulate_mouse_down(a, gpui::MouseButton::Middle, Modifiers::none());
    cx.simulate_mouse_up(a, gpui::MouseButton::Middle, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
}

#[gpui::test]
fn an_unsaved_tab_shows_a_dot_that_turns_into_the_close_button(cx: &mut TestAppContext) {
    let setup = setup();
    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(exists(cx, "tab-dirty-b.txt"));
    assert!(!exists(cx, "tab-close-b.txt"));
    let dot = bounds(cx, "tab-dirty-b.txt");
    cx.simulate_mouse_move(dot.center(), None, Modifiers::none());
    cx.run_until_parked();
    assert!(exists(cx, "tab-close-b.txt"));
    assert!(!exists(cx, "tab-dirty-b.txt"));
}

#[gpui::test]
fn the_close_button_can_be_left_of_the_name_or_off(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.tabActionLocation": "left" }"#,
    );
    let (_shell, cx) = start(cx, &setup, &["a.txt"]);
    assert!(bounds(cx, "tab-close-a.txt").origin.x < bounds(cx, "tab-name-a.txt").origin.x);

    let setup = self::setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.tabActionCloseVisibility": false }"#,
    );
    let mut app = cx.cx.clone();
    let (_shell, cx) = start(&mut app, &setup, &["a.txt"]);
    assert!(!exists(cx, "tab-close-a.txt"));
    // An unsaved file still shows its dot.
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(exists(cx, "tab-dirty-a.txt"));
}

#[gpui::test]
fn tabs_that_do_not_fit_scroll_to_show_the_active_one(cx: &mut TestAppContext) {
    let setup = setup();
    let files = many_files(&setup, 15);
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let (shell, cx) = start(cx, &setup, &names);
    let bar = bounds(cx, "tab-bar");
    let last = bounds(cx, &format!("tab-{}", files[14]));
    assert!(last.right() <= bar.right() && last.origin.x >= bar.origin.x);
    assert!(bounds(cx, &format!("tab-{}", files[0])).origin.x < bar.origin.x);
    // Showing the first file brings its tab back.
    let first = shell.read_with(cx, |shell, _| {
        shell.doc_by_path(&setup.path(&files[0])).unwrap()
    });
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.activate_editor(first, true, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(
        bounds(cx, &format!("tab-{}", files[0])).origin.x,
        bar.origin.x
    );
    // The wheel scrolls the tabs sideways.
    let before = bounds(cx, &format!("tab-{}", files[0])).origin.x;
    cx.simulate_event(gpui::ScrollEvent {
        position: bar.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-200.0))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(bounds(cx, &format!("tab-{}", files[0])).origin.x < before);
}

#[gpui::test]
fn wrapped_tabs_take_as_many_rows_as_they_need(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(&setup, r#"{ "workbench.editor.wrapTabs": true }"#);
    let files = many_files(&setup, 15);
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let (_shell, cx) = start(cx, &setup, &names);
    let bar = bounds(cx, "tab-bar");
    assert!(bar.size.height >= px(70.0));
    assert_eq!(bar.size.height % px(35.0), px(0.0));
    for file in &files {
        let tab = bounds(cx, &format!("tab-{file}"));
        assert!(
            tab.origin.x >= bar.origin.x && tab.right() <= bar.right(),
            "{file}"
        );
    }
    assert_eq!(bounds(cx, "editor").origin.y, bar.bottom());
}

#[gpui::test]
fn shrinking_tabs_fit_the_bar_and_fixed_ones_are_all_as_wide(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(&setup, r#"{ "workbench.editor.tabSizing": "shrink" }"#);
    let files = many_files(&setup, 8);
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let (_shell, cx) = start(cx, &setup, &names);
    let bar = bounds(cx, "tab-bar");
    for file in &files {
        let tab = bounds(cx, &format!("tab-{file}"));
        assert!(tab.right() <= bar.right(), "{file}");
        assert!(tab.size.width >= px(80.0), "{file}");
    }

    let setup = self::setup();
    user_settings(&setup, r#"{ "workbench.editor.tabSizing": "fixed" }"#);
    let files = many_files(&setup, 3);
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut app = cx.cx.clone();
    let (_shell, cx) = start(&mut app, &setup, &names);
    let widths: Vec<_> = files
        .iter()
        .map(|file| bounds(cx, &format!("tab-{file}")).size.width)
        .collect();
    assert!(widths.iter().all(|width| *width == widths[0]));
    assert!(widths[0] >= px(50.0) && widths[0] <= px(160.0));
}

#[gpui::test]
fn show_tabs_single_shows_only_the_active_file_and_none_no_bar(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(&setup, r#"{ "workbench.editor.showTabs": "single" }"#);
    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    assert!(exists(cx, "tab-bar"));
    assert!(exists(cx, "tab-b.txt"));
    assert!(!exists(cx, "tab-a.txt"));

    let setup = self::setup();
    user_settings(&setup, r#"{ "workbench.editor.showTabs": "none" }"#);
    let mut app = cx.cx.clone();
    let (_shell, cx) = start(&mut app, &setup, &["a.txt", "b.txt"]);
    assert!(!exists(cx, "tab-bar"));
    assert_eq!(
        bounds(cx, "editor").origin.y,
        bounds(cx, "editor-area").origin.y
    );
}

#[gpui::test]
fn highlight_modified_tabs_marks_the_unsaved_ones(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.highlightModifiedTabs": true }"#,
    );
    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    assert!(!exists(cx, "tab-modified-b.txt"));
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(exists(cx, "tab-modified-b.txt"));
    assert!(!exists(cx, "tab-modified-a.txt"));
}

/// A file chosen in the explorer: a click keeps the keyboard there, Enter does not.
fn from_explorer(shell: &Entity<Shell>, cx: &mut VisualTestContext, path: PathBuf, enter: bool) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_from_explorer(path, enter, window, cx)
        });
    });
    cx.run_until_parked();
}

/// The name of the active group's preview tab.
fn preview(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<String> {
    shell.read_with(cx, |shell, _| {
        let id = *shell.editors.active().model.preview()?;
        shell.doc(id).map(|doc| doc.name())
    })
}

/// The names of the active group's pinned tabs.
fn pinned(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, _| {
        let model = &shell.editors.active().model;
        model
            .editors()
            .iter()
            .filter(|id| model.is_sticky(id))
            .filter_map(|id| shell.doc(*id).map(|doc| doc.name()))
            .collect()
    })
}

fn double_click(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    for click_count in [1, 2] {
        cx.simulate_event(gpui::MouseDownEvent {
            position,
            button: gpui::MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position,
            button: gpui::MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count,
        });
    }
    cx.run_until_parked();
}

#[gpui::test]
fn a_click_in_the_explorer_opens_a_preview_the_next_click_replaces(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &[]);
    from_explorer(&shell, cx, setup.path("a.txt"), false);
    assert_eq!(tabs(&shell, cx), ["a.txt"]);
    assert_eq!(preview(&shell, cx).as_deref(), Some("a.txt"));
    assert!(exists(cx, "tab-preview-a.txt"));
    from_explorer(&shell, cx, setup.path("b.txt"), false);
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
    // The file it replaced is closed.
    assert_eq!(shell.read_with(cx, |shell, _| shell.documents.len()), 1);
}

#[gpui::test]
fn enter_in_the_explorer_and_other_ways_of_opening_keep_the_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["src/c.rs"]);
    assert_eq!(preview(&shell, cx), None);
    from_explorer(&shell, cx, setup.path("a.txt"), true);
    assert_eq!(preview(&shell, cx), None);
    assert!(!exists(cx, "tab-preview-a.txt"));
    from_explorer(&shell, cx, setup.path("b.txt"), false);
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
}

#[gpui::test]
fn typing_in_a_preview_keeps_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &[]);
    from_explorer(&shell, cx, setup.path("a.txt"), false);
    click(cx, "tab-a.txt");
    cx.simulate_input("x");
    cx.run_until_parked();
    assert_eq!(preview(&shell, cx), None);
    from_explorer(&shell, cx, setup.path("b.txt"), false);
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
}

#[gpui::test]
fn a_double_click_on_the_tab_or_ctrl_k_enter_keeps_a_preview(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &[]);
    from_explorer(&shell, cx, setup.path("a.txt"), false);
    let a = bounds(cx, "tab-a.txt").center();
    double_click(cx, a);
    assert_eq!(preview(&shell, cx), None);
    from_explorer(&shell, cx, setup.path("b.txt"), false);
    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
    click(cx, "tab-b.txt");
    cx.simulate_keystrokes("ctrl-k enter");
    cx.run_until_parked();
    assert_eq!(preview(&shell, cx), None);
    from_explorer(&shell, cx, setup.path("src/c.rs"), false);
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
}

#[gpui::test]
fn without_enable_preview_every_file_keeps_its_tab(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(&setup, r#"{ "workbench.editor.enablePreview": false }"#);
    let (shell, cx) = start(cx, &setup, &[]);
    from_explorer(&shell, cx, setup.path("a.txt"), false);
    from_explorer(&shell, cx, setup.path("b.txt"), false);
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt"]);
    assert_eq!(preview(&shell, cx), None);
}

#[gpui::test]
fn a_double_click_beside_the_tabs_opens_a_new_file(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    let bar = bounds(cx, "tab-bar");
    // Left of the actions at the end of the bar.
    let actions = bounds(cx, "editor-actions-split");
    double_click(cx, gpui::point(actions.origin.x - px(20.0), bar.center().y));
    assert_eq!(tabs(&shell, cx), ["a.txt", "Untitled-1"]);
    assert_eq!(preview(&shell, cx), None);
}

#[gpui::test]
fn a_pinned_tab_goes_first_and_shows_a_pin(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    assert_eq!(pinned(&shell, cx), ["c.rs"]);
    assert!(exists(cx, "tab-pinned-c.rs"));
    assert!(!exists(cx, "tab-close-c.rs"));
    // The same keys unpin it; it stays where it is.
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    assert!(pinned(&shell, cx).is_empty());
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    // The pin is a button that unpins.
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    click(cx, "tab-pinned-c.rs");
    assert!(pinned(&shell, cx).is_empty());
}

#[gpui::test]
fn ctrl_w_and_a_middle_click_leave_a_pinned_tab_open(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    // Ctrl+W shows the file used last that is not pinned instead.
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    let c = bounds(cx, "tab-c.rs").center();
    cx.simulate_mouse_down(c, gpui::MouseButton::Middle, Modifiers::none());
    cx.simulate_mouse_up(c, gpui::MouseButton::Middle, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    // Closing all leaves it too.
    cx.simulate_keystrokes("ctrl-k w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["c.rs"]);
}

#[gpui::test]
fn prevent_pinned_editor_close_never_lets_ctrl_w_close_it(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.preventPinnedEditorClose": "never" }"#,
    );
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt"]);
}

#[gpui::test]
fn compact_pinned_tabs_show_only_their_icon(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.pinnedTabSizing": "compact" }"#,
    );
    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    assert_eq!(bounds(cx, "tab-b.txt").size.width, px(38.0));
    assert!(!exists(cx, "tab-name-b.txt"));
}

#[gpui::test]
fn pinned_tabs_can_have_a_row_of_their_own(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.pinnedTabsOnSeparateRow": true }"#,
    );
    let (_shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k shift-enter");
    cx.run_until_parked();
    let pinned = bounds(cx, "tab-b.txt");
    let other = bounds(cx, "tab-a.txt");
    assert!(pinned.bottom() <= other.origin.y);
    assert_eq!(bounds(cx, "tab-bar").size.height, px(70.0));
}

/// The groups, in the grid's order.
fn groups(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<u32> {
    shell.read_with(cx, |shell, _| shell.group_ids())
}

fn active_group(shell: &Entity<Shell>, cx: &VisualTestContext) -> u32 {
    shell.read_with(cx, |shell, _| shell.editors.active_group)
}

/// The tabs of a group, as they read.
fn group_tabs(shell: &Entity<Shell>, cx: &VisualTestContext, group: u32) -> Vec<String> {
    shell.read_with(cx, |shell, _| shell.group_tab_labels(group))
}

/// The text and the cursor (line, column, from 1) of a group's active editor.
fn group_view(shell: &Entity<Shell>, cx: &VisualTestContext, group: u32) -> (String, (u32, u32)) {
    shell.read_with(cx, |shell, cx| {
        let view = shell.group_view(group).unwrap();
        let editor = &view.read(cx).editor;
        let cursor = editor.selections()[0].head;
        (
            editor.buffer().text(),
            (cursor.line as u32, cursor.column as u32),
        )
    })
}

fn run_command(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| assert!(shell.run(id, window, cx), "{id}"));
    });
    cx.run_until_parked();
}

#[gpui::test]
fn ctrl_backslash_splits_the_editor_to_the_side(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    let area = bounds(cx, "editor-area");
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(active_group(&shell, cx), ids[1]);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
    assert_eq!(left.origin, area.origin);
    assert_eq!(left.size.height, area.size.height);
    assert_eq!(right.origin.x, left.right());
    assert_eq!(left.size.width + right.size.width, area.size.width);
    assert!((left.size.width - right.size.width).abs() <= px(1.0));
    // The keyboard is in the new group.
    cx.simulate_input("x");
    assert_eq!(group_view(&shell, cx, ids[1]).0, "xaaa");
}

#[gpui::test]
fn split_editor_follows_open_side_by_side_direction(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.openSideBySideDirection": "down" }"#,
    );
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
    assert_eq!(top.origin.x, bottom.origin.x);
    assert_eq!(bottom.origin.y, top.bottom());
    // Ctrl+K Ctrl+\ splits the other way.
    cx.simulate_keystrokes("ctrl-k ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 3);
    let new = bounds(cx, &format!("editor-group-{}", ids[2]));
    assert_eq!(new.origin.y, bottom.origin.y);
    assert!(new.origin.x > bottom.origin.x);
}

#[gpui::test]
fn the_same_file_in_two_groups_is_one_text_with_two_cursors(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    cx.simulate_keystrokes("end");
    cx.simulate_input("x");
    cx.run_until_parked();
    assert_eq!(group_view(&shell, cx, ids[1]), ("aaax".into(), (1, 5)));
    // The other view has the text, with its own cursor.
    assert_eq!(group_view(&shell, cx, ids[0]), ("aaax".into(), (1, 1)));
    // Undo in the other group undoes it in both.
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(group_view(&shell, cx, ids[1]).0, "aaa");
    assert_eq!(group_view(&shell, cx, ids[0]).0, "aaa");
    // Typing in either makes the file unsaved once; saving from the other saves it. The view
    // that undid took the undo's cursor, where it was before the edit, as VS Code's focused
    // editor does.
    cx.simulate_input("y");
    cx.simulate_keystrokes("ctrl-2");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(setup.path("a.txt")).unwrap(), "aaay");
    let dirty = shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx));
    assert!(!dirty);
}

#[gpui::test]
fn closing_a_file_shown_in_another_group_does_not_ask(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    // The group closed with its last tab, and the text is still unsaved in the first group.
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 1);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
    assert_eq!(group_view(&shell, cx, ids[0]).0, "xbbb");
    // Closing it there asks.
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
}

#[gpui::test]
fn ctrl_number_focuses_a_group_or_makes_the_next_one(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(active_group(&shell, cx), ids[1]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
    cx.simulate_input("1");
    assert_eq!(group_view(&shell, cx, ids[0]), ("1aaa".into(), (1, 2)));
    // Past the next group, nothing happens.
    cx.simulate_keystrokes("ctrl-4");
    cx.run_until_parked();
    assert_eq!(groups(&shell, cx).len(), 2);
    // Ctrl+K Ctrl+Right and Left go to the group beside.
    cx.simulate_keystrokes("ctrl-k ctrl-right");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[1]);
    cx.simulate_keystrokes("ctrl-k ctrl-left");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
}

#[gpui::test]
fn a_click_in_a_groups_editor_makes_it_the_active_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
    cx.simulate_click(left.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
    // A tab of the other group too.
    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
    let tab = gpui::point(right.origin.x + px(40.0), right.origin.y + px(17.0));
    cx.simulate_click(tab, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[1]);
}

#[gpui::test]
fn ctrl_alt_arrows_move_the_editor_to_the_group_beside(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
    assert_eq!(active_group(&shell, cx), ids[1]);
    cx.simulate_keystrokes("ctrl-alt-left");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 1);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn an_empty_group_stays_without_close_empty_groups_and_ctrl_w_closes_it(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(&setup, r#"{ "workbench.editor.closeEmptyGroups": false }"#);
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert!(group_tabs(&shell, cx, ids[1]).is_empty());
    assert_eq!(active_group(&shell, cx), ids[1]);
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert_eq!(groups(&shell, cx), [ids[0]]);
}

#[gpui::test]
fn the_sash_between_groups_resizes_them_and_ctrl_k_equals_evens_them(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    let before = bounds(cx, &format!("editor-group-{}", ids[0]));
    let sash = bounds(cx, "editor-sash-0").center();
    cx.simulate_mouse_down(sash, gpui::MouseButton::Left, Modifiers::none());
    let to = gpui::point(sash.x + px(100.0), sash.y);
    cx.simulate_mouse_move(to, Some(gpui::MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let after = bounds(cx, &format!("editor-group-{}", ids[0]));
    assert_eq!(after.size.width, before.size.width + px(100.0));
    cx.simulate_keystrokes("ctrl-k =");
    cx.run_until_parked();
    assert_eq!(bounds(cx, &format!("editor-group-{}", ids[0])), before);
    // Shift+Alt+0 lays the groups out the other way.
    cx.simulate_keystrokes("shift-alt-0");
    cx.run_until_parked();
    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
    assert_eq!(bottom.origin.y, top.bottom());
}

#[gpui::test]
fn maximizing_a_group_hides_the_others_until_it_is_toggled_back(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    let area = bounds(cx, "editor-area");
    cx.simulate_keystrokes("ctrl-k ctrl-m");
    cx.run_until_parked();
    assert_eq!(bounds(cx, &format!("editor-group-{}", ids[1])), area);
    assert!(!exists(cx, &format!("editor-group-{}", ids[0])));
    cx.simulate_keystrokes("ctrl-k ctrl-m");
    cx.run_until_parked();
    assert!(exists(cx, &format!("editor-group-{}", ids[0])));
}

#[gpui::test]
fn joining_groups_brings_their_editors_together(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    open(&shell, cx, &setup.path("src/c.rs"));
    run_command(&shell, cx, "workbench.action.joinAllGroups");
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 1);
    // Into the active group, after its own tabs, as VS Code's `mergeAllGroups`.
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["b.txt", "c.rs", "a.txt"]);
    // Moving a group swaps it with its neighbour.
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    let before = groups(&shell, cx);
    cx.simulate_keystrokes("ctrl-k left");
    cx.run_until_parked();
    let after = groups(&shell, cx);
    assert_eq!(after, [before[1], before[0]]);
}

/// Presses on the middle of `from` and drags to `to`, holding `modifiers` there.
fn drag_to(
    cx: &mut VisualTestContext,
    from: &str,
    to: gpui::Point<gpui::Pixels>,
    modifiers: Modifiers,
) {
    let start = bounds(cx, from).center();
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    let mid = gpui::point(start.x + px(3.0), start.y);
    cx.simulate_mouse_move(mid, Some(MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_move(to, Some(MouseButton::Left), modifiers);
    cx.run_until_parked();
}

fn drop_at(cx: &mut VisualTestContext, to: gpui::Point<gpui::Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

/// A point at a share of the width of an element, halfway down.
fn across(cx: &mut VisualTestContext, name: &str, share: f32) -> gpui::Point<gpui::Pixels> {
    let b = bounds(cx, name);
    gpui::point(b.origin.x + b.size.width * share, b.center().y)
}

fn ctrl() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::none()
    }
}

fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::none()
    }
}

#[gpui::test]
fn a_tab_dragged_onto_another_tab_goes_before_or_after_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    let to = across(cx, "tab-a.txt", 0.25);
    drag_to(cx, "tab-c.rs", to, Modifiers::none());
    assert!(exists(cx, "tab-drag-image"));
    // A line in tab.dragAndDropBorder where the tab would go: before a.txt.
    let line = bounds(cx, "tab-drop-indicator");
    assert!((line.origin.x - bounds(cx, "tab-a.txt").origin.x).abs() <= px(2.0));
    drop_at(cx, to, Modifiers::none());
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
    assert!(!exists(cx, "tab-drop-indicator"));
    // The right half of a tab: after it.
    let to = across(cx, "tab-b.txt", 0.75);
    drag_to(cx, "tab-c.rs", to, Modifiers::none());
    drop_at(cx, to, Modifiers::none());
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
    // The empty part of the bar: at the end.
    let actions = bounds(cx, "editor-actions-split");
    let to = gpui::point(actions.origin.x - px(20.0), actions.center().y);
    drag_to(cx, "tab-a.txt", to, Modifiers::none());
    drop_at(cx, to, Modifiers::none());
    assert_eq!(tabs(&shell, cx), ["b.txt", "c.rs", "a.txt"]);
}

#[gpui::test]
fn a_tab_dropped_on_another_groups_tabs_moves_there_and_ctrl_copies_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    open(&shell, cx, &setup.path("src/c.rs"));
    let ids = groups(&shell, cx);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt", "c.rs"]);
    let to = across(cx, "tab-a.txt", 0.25);
    drag_to(cx, "tab-c.rs", to, Modifiers::none());
    drop_at(cx, to, Modifiers::none());
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["c.rs", "a.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
    assert_eq!(active_group(&shell, cx), ids[0]);
    // Ctrl at the drop copies: the file shows in both groups, one text.
    let to = across(cx, "tab-a.txt", 0.75);
    drag_to(cx, "tab-b.txt", to, ctrl());
    drop_at(cx, to, ctrl());
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["c.rs", "a.txt", "b.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
    cx.simulate_input("z");
    cx.run_until_parked();
    assert_eq!(group_view(&shell, cx, ids[1]).0, "zbbb");
}

#[gpui::test]
fn a_tab_dropped_on_the_edge_of_an_editor_splits_the_group_there(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    let first = groups(&shell, cx)[0];
    let group = bounds(cx, &format!("editor-group-{first}"));
    let tabs_height = bounds(cx, "tab-bar").size.height;
    let to = gpui::point(group.right() - px(5.0), group.center().y);
    drag_to(cx, "tab-b.txt", to, Modifiers::none());
    // The overlay shows the half the new group takes, below the tabs.
    let overlay = bounds(cx, "editor-drop-overlay");
    assert!((overlay.origin.x - (group.origin.x + group.size.width / 2.0)).abs() <= px(1.0));
    assert!((overlay.right() - group.right()).abs() <= px(1.0));
    assert_eq!(overlay.origin.y, group.origin.y + tabs_height);
    drop_at(cx, to, Modifiers::none());
    assert!(!exists(cx, "editor-drop-overlay"));
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
    assert_eq!(active_group(&shell, cx), ids[1]);
    // The bottom edge of the new group: a group below it, and the emptied group closes.
    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
    let to = gpui::point(right.center().x, right.bottom() - px(5.0));
    drag_to(cx, "tab-a.txt", to, Modifiers::none());
    let overlay = bounds(cx, "editor-drop-overlay");
    assert!((overlay.bottom() - right.bottom()).abs() <= px(1.0));
    assert_eq!(overlay.size.width, right.size.width);
    drop_at(cx, to, Modifiers::none());
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["b.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
    let top = bounds(cx, &format!("editor-group-{}", ids[0]));
    let bottom = bounds(cx, &format!("editor-group-{}", ids[1]));
    assert_eq!(bottom.origin.y, top.bottom());
}

#[gpui::test]
fn a_tab_dropped_in_the_middle_of_another_editor_moves_into_that_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    open(&shell, cx, &setup.path("src/c.rs"));
    let ids = groups(&shell, cx);
    let target = bounds(cx, &format!("editor-group-{}", ids[0]));
    let to = target.center();
    drag_to(cx, "tab-c.rs", to, Modifiers::none());
    let overlay = bounds(cx, "editor-drop-overlay");
    assert_eq!(overlay.size.width, target.size.width);
    assert_eq!(overlay.bottom(), target.bottom());
    drop_at(cx, to, Modifiers::none());
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "c.rs"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt"]);
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
}

#[gpui::test]
fn without_split_on_drag_and_drop_a_drop_splits_only_with_alt(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{ "workbench.editor.splitOnDragAndDrop": false }"#,
    );
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    let first = groups(&shell, cx)[0];
    let group = bounds(cx, &format!("editor-group-{first}"));
    let to = gpui::point(group.right() - px(5.0), group.center().y);
    drag_to(cx, "tab-b.txt", to, Modifiers::none());
    assert_eq!(
        bounds(cx, "editor-drop-overlay").size.width,
        group.size.width
    );
    drop_at(cx, to, Modifiers::none());
    assert_eq!(groups(&shell, cx).len(), 1);
    drag_to(cx, "tab-b.txt", to, alt());
    let overlay = bounds(cx, "editor-drop-overlay");
    assert!((overlay.size.width - group.size.width / 2.0).abs() <= px(1.0));
    drop_at(cx, to, alt());
    assert_eq!(groups(&shell, cx).len(), 2);
}

#[gpui::test]
fn a_file_dragged_from_the_explorer_onto_an_editor_opens_there(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    let target = bounds(cx, &format!("editor-group-{}", ids[0])).center();
    drag_to(cx, "explorer-row-b.txt", target, Modifiers::none());
    assert!(exists(cx, "editor-drop-overlay"));
    drop_at(cx, target, Modifiers::none());
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["a.txt"]);
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

fn right_click(cx: &mut VisualTestContext, name: &str) {
    let at = bounds(cx, name).center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

fn menu(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<Vec<String>> {
    shell.read_with(cx, |shell, cx| {
        let (menu, _) = shell.context_menu.as_ref()?;
        Some(menu.read(cx).labels())
    })
}

fn pick(cx: &mut VisualTestContext, command: &str) {
    click(cx, &format!("menu-item-{command}"));
}

#[gpui::test]
fn right_click_on_a_tab_shows_vscodes_items_for_that_tab(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    right_click(cx, "tab-a.txt");
    // The menu is the tab's; the tab shown stays.
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    let reveal = if cfg!(windows) {
        "Reveal in File Explorer"
    } else {
        "Reveal in Finder"
    };
    assert_eq!(
        menu(&shell, cx).unwrap(),
        [
            "Close (Ctrl+F4)".to_owned(),
            "Close Others".into(),
            "Close to the Right".into(),
            "Close Saved (Ctrl+K U)".into(),
            "Close All (Ctrl+K W)".into(),
            "-".into(),
            "Copy Path (Shift+Alt+C)".into(),
            "Copy Relative Path (Ctrl+K Ctrl+Shift+C)".into(),
            "-".into(),
            format!("{reveal} (Shift+Alt+R)"),
            "Reveal in Explorer View".into(),
            "-".into(),
            "Keep Open (Ctrl+K Enter) (disabled)".into(),
            "Pin (Ctrl+K Shift+Enter)".into(),
            "-".into(),
            "Split Right (Ctrl+\\)".into(),
        ]
    );
    pick(cx, "copyRelativeFilePath");
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "a.txt");
    assert!(menu(&shell, cx).is_none());
    // The last tab, unsaved: nothing to its right, and Save and Save As.
    cx.simulate_input("x");
    cx.run_until_parked();
    right_click(cx, "tab-b.txt");
    let items = menu(&shell, cx).unwrap();
    assert_eq!(items[2], "Close to the Right (disabled)");
    assert_eq!(
        items[5..9],
        ["-", "Save (Ctrl+S)", "Save As... (Ctrl+Shift+S)", "-"]
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(menu(&shell, cx).is_none());
}

#[gpui::test]
fn close_others_and_close_to_the_right_keep_the_tab_clicked(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    right_click(cx, "tab-b.txt");
    pick(cx, "workbench.action.closeOtherEditors");
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    open(&shell, cx, &setup.path("a.txt"));
    open(&shell, cx, &setup.path("src/c.rs"));
    right_click(cx, "tab-b.txt");
    pick(cx, "workbench.action.closeEditorsToTheRight");
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    // Close on a tab behind closes that one, and the shown tab stays.
    open(&shell, cx, &setup.path("a.txt"));
    right_click(cx, "tab-b.txt");
    pick(cx, "workbench.action.closeActiveEditor");
    assert_eq!(tabs(&shell, cx), ["a.txt"]);
}

#[gpui::test]
fn pin_and_reveal_from_the_menu_work_on_the_tab_clicked(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    right_click(cx, "tab-b.txt");
    pick(cx, "workbench.action.pinEditor");
    open(&shell, cx, &setup.path("a.txt"));
    assert_eq!(pinned(&shell, cx), ["b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    right_click(cx, "tab-b.txt");
    assert!(
        menu(&shell, cx)
            .unwrap()
            .contains(&"Unpin (Ctrl+K Shift+Enter)".to_owned())
    );
    pick(cx, "revealInExplorer");
    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
    cx.update(|window, cx| assert!(explorer.read(cx).focus_handle(cx).is_focused(window)));
    let selected = explorer.read_with(cx, |explorer, _| explorer.selected().to_vec());
    assert_eq!(selected, [setup.path("b.txt")]);
}

#[gpui::test]
fn the_actions_beside_the_tabs_split_and_show_more(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    // Split Editor Right, at the right end of the bar.
    let bar = bounds(cx, "tab-bar");
    let split = bounds(cx, "editor-actions-split");
    assert!(split.right() <= bar.right() && split.right() > bar.right() - px(60.0));
    click(cx, "editor-actions-split");
    assert_eq!(groups(&shell, cx).len(), 2);
    click(cx, "editor-actions-more-1");
    assert_eq!(
        menu(&shell, cx).unwrap(),
        [
            "Close All (Ctrl+K W)",
            "Close Saved (Ctrl+K U)",
            "-",
            "Enable Preview Editors",
            "-",
            "Maximize Group (Ctrl+K Ctrl+M)",
        ]
    );
    let checked = shell.read_with(cx, |shell, cx| {
        let (menu, _) = shell.context_menu.as_ref().unwrap();
        menu.read(cx).checked()
    });
    assert_eq!(checked, ["workbench.action.toggleKeepEditors"]);
    pick(cx, "workbench.action.toggleKeepEditors");
    let settings = fs::read_to_string(setup.user.path().join("User/settings.json")).unwrap();
    assert!(
        settings.contains(r#""workbench.editor.enablePreview": false"#),
        "{settings}"
    );
}

/// The rows of the open quick pick, and the one with the keyboard.
fn picker(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<(Vec<String>, Option<usize>)> {
    shell.read_with(cx, |shell, cx| {
        let pick = shell.quick_input.as_ref()?.pick.read(cx);
        let labels = pick.shown_labels().into_iter().map(str::to_owned).collect();
        Some((labels, pick.active_item()))
    })
}

fn hold_ctrl(cx: &mut VisualTestContext, held: bool) {
    let modifiers = if held { ctrl() } else { Modifiers::none() };
    cx.simulate_modifiers_change(modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn ctrl_tab_lists_the_groups_editors_by_use_and_letting_go_opens_one(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    hold_ctrl(cx, true);
    cx.simulate_keystrokes("ctrl-tab");
    cx.run_until_parked();
    // The one used before is chosen.
    assert_eq!(
        picker(&shell, cx).unwrap(),
        (vec!["c.rs".into(), "b.txt".into(), "a.txt".into()], Some(1))
    );
    cx.simulate_keystrokes("ctrl-tab");
    cx.run_until_parked();
    assert_eq!(picker(&shell, cx).unwrap().1, Some(2));
    hold_ctrl(cx, false);
    assert!(picker(&shell, cx).is_none());
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    // Ctrl+Shift+Tab starts at the one used longest ago.
    hold_ctrl(cx, true);
    cx.simulate_keystrokes("ctrl-shift-tab");
    cx.run_until_parked();
    assert_eq!(
        picker(&shell, cx).unwrap(),
        (vec!["a.txt".into(), "c.rs".into(), "b.txt".into()], Some(2))
    );
    hold_ctrl(cx, false);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn ctrl_k_ctrl_p_lists_the_editors_of_every_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-k ctrl-p");
    cx.run_until_parked();
    assert_eq!(picker(&shell, cx).unwrap().0, ["a.txt", "b.txt"]);
    // Enter on the first: it shows in its group, the first.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
}

#[gpui::test]
fn an_editor_pickers_row_closes_its_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("ctrl-k ctrl-p");
    cx.run_until_parked();
    assert_eq!(picker(&shell, cx).unwrap().0, ["a.txt", "b.txt", "c.rs"]);
    // Each row has its file's icon and a close button.
    assert!(cx.debug_bounds("quick-input-icon-1").is_some());
    // The button shows on the row under the mouse.
    let row = cx.debug_bounds("quick-input-row-1").unwrap();
    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
    cx.run_until_parked();
    click(cx, "quick-input-button-1-0");
    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs"]);
    assert_eq!(
        picker(&shell, cx).unwrap(),
        (vec!["a.txt".into(), "c.rs".into()], Some(0))
    );
}

/// The text in the open quick pick's box.
fn picker_text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| {
        shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
    })
}

#[gpui::test]
fn the_editor_pickers_are_quick_access_with_edt(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("ctrl-k ctrl-p");
    cx.run_until_parked();
    assert_eq!(picker_text(&shell, cx), "edt ");
    // The folder of each editor matches too.
    cx.simulate_input("src");
    cx.run_until_parked();
    assert_eq!(picker(&shell, cx).unwrap().0, ["c.rs"]);
    // Without `edt `, it is Go to File.
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("b");
    cx.run_until_parked();
    let provider = shell.read_with(cx, |shell, _| {
        match &shell.quick_input.as_ref().unwrap().purpose {
            crate::quick_access::Purpose::QuickAccess(access) => access.provider,
            _ => None,
        }
    });
    assert_eq!(
        provider,
        Some(crate::quick_access::providers::Provider::Files)
    );
}

#[gpui::test]
fn edt_mru_lists_every_editor_the_last_active_first(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    // b.txt went to the second group; the first group's a.txt is active now.
    let by_use = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        run_command(
            shell,
            cx,
            "workbench.action.showAllEditorsByMostRecentlyUsed",
        );
        let rows = picker(shell, cx).unwrap().0;
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        rows
    };
    assert_eq!(by_use(&shell, cx), ["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    assert_eq!(by_use(&shell, cx), ["b.txt", "a.txt"]);
    run_command(
        &shell,
        cx,
        "workbench.action.showAllEditorsByMostRecentlyUsed",
    );
    assert_eq!(picker_text(&shell, cx), "edt mru ");
    let separators = shell.read_with(cx, |shell, cx| {
        let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
        pick.shown_separators()
            .into_iter()
            .map(|(row, label)| (row, label.to_owned()))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        separators,
        [(0, "Group 2".to_owned()), (1, "Group 1".to_owned())]
    );
}

#[gpui::test]
fn open_view_shows_the_explorer_and_its_views(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    run_command(&shell, cx, "workbench.action.openView");
    assert_eq!(
        picker(&shell, cx).unwrap().0,
        ["Explorer", "Open Editors", "Folders"]
    );
    cx.simulate_input("open");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(picker(&shell, cx).is_none());
    let focused = cx.update(|window, cx| {
        let explorer = shell.read(cx).explorer.read(cx);
        explorer.open_editors_focused(window)
    });
    assert!(focused);
}

#[gpui::test]
fn right_in_an_editor_picker_shows_the_editor_and_keeps_the_picker(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k ctrl-p");
    cx.run_until_parked();
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    assert!(picker(&shell, cx).is_some());
    cx.simulate_keystrokes("down right");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    // The keyboard stayed in the box.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(picker(&shell, cx).is_none());
}

#[gpui::test]
fn ctrl_page_down_goes_through_the_tabs_and_on_to_the_next_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-\\");
    cx.run_until_parked();
    let ids = groups(&shell, cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-pageup");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    cx.simulate_keystrokes("ctrl-pagedown ctrl-pagedown");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[1]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    // Past the last group, round to the first.
    cx.simulate_keystrokes("ctrl-pagedown");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    // In the group only, round its own tabs.
    cx.simulate_keystrokes("ctrl-k ctrl-pageup");
    cx.run_until_parked();
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn alt_number_shows_the_tab_at_that_place_and_ctrl_shift_page_moves_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("alt-1");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    cx.simulate_keystrokes("alt-0");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
    cx.simulate_keystrokes("alt-2 ctrl-shift-pageup");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt", "a.txt", "c.rs"]);
    cx.simulate_keystrokes("ctrl-shift-pagedown ctrl-shift-pagedown");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs", "b.txt"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    // A place with no tab: nothing.
    cx.simulate_keystrokes("alt-5");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

#[gpui::test]
fn alt_left_goes_back_to_the_editor_and_the_place_before(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt"]);
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    open(&shell, cx, &setup.path("b.txt"));
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    let group = active_group(&shell, cx);
    assert_eq!(group_view(&shell, cx, group).1, (1, 4));
    cx.simulate_keystrokes("alt-right");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    // Back to an editor that was closed opens it again.
    cx.simulate_keystrokes("alt-left ctrl-w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["b.txt"]);
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
}

#[gpui::test]
fn ctrl_shift_t_opens_the_last_closed_editor_where_it_was(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt", "src/c.rs"]);
    cx.simulate_keystrokes("alt-2 ctrl-w");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt"]);
    cx.simulate_keystrokes("ctrl-shift-t");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt", "c.rs"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("c.rs"));
    cx.simulate_keystrokes("ctrl-shift-t");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
}

/// The project open again in a new window, without the keymap installed a second time.
pub(crate) fn start_again<'a>(
    cx: &'a mut TestAppContext,
    setup: &Setup,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    // Effects run: the window before is gone, with its hold on the state.
    cx.update(|_| {});
    let user = setup.user.path().to_owned();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let store = Rc::new(StateStore::open(&user).unwrap());
        let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
        shell.use_files_in(&user, window, cx);
        shell.keep_backups_in(&user);
        shell.start_up(None, None, window, cx);
        shell
    });
    cx.simulate_resize(size(px(1200.0), px(800.0)));
    cx.run_until_parked();
    (shell, cx)
}

pub(crate) fn close_window(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.close_window(window, cx)));
    cx.run_until_parked();
}

/// The text of a file, whether it has unsaved changes, and the cursor of its view in a group.
fn doc_in(
    shell: &Entity<Shell>,
    cx: &VisualTestContext,
    name: &str,
    group: u32,
) -> (String, bool, (u32, u32)) {
    shell.read_with(cx, |shell, cx| {
        let doc = shell
            .documents
            .iter()
            .find(|doc| doc.name() == name)
            .unwrap();
        let view = doc.view_in(group).unwrap().read(cx);
        let cursor = view.editor.selections()[0].head;
        (
            view.editor.buffer().text(),
            doc.is_dirty(cx),
            (cursor.line as u32, cursor.column as u32),
        )
    })
}

#[gpui::test]
fn groups_tabs_and_unsaved_text_come_back_after_a_restart(cx: &mut TestAppContext) {
    let setup = setup();
    {
        let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
        cx.simulate_input("x");
        cx.simulate_keystrokes("ctrl-\\ ctrl-n");
        cx.simulate_input("hello");
        cx.simulate_keystrokes("ctrl-1 alt-1");
        cx.run_until_parked();
        close_window(&shell, cx);
        drop(shell);
    }
    cx.run_until_parked();
    let (shell, cx) = start_again(cx, &setup);
    let ids = groups(&shell, cx);
    assert_eq!(ids.len(), 2);
    assert_eq!(group_tabs(&shell, cx, ids[0]), ["a.txt", "b.txt"]);
    assert_eq!(group_tabs(&shell, cx, ids[1]), ["b.txt", "hello"]);
    assert_eq!(active_group(&shell, cx), ids[0]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    // The unsaved text, in both views of b.txt, and the new file with its name.
    assert_eq!(doc_in(&shell, cx, "b.txt", ids[0]).0, "xbbb");
    assert!(doc_in(&shell, cx, "b.txt", ids[1]).1);
    let (text, dirty, _) = doc_in(&shell, cx, "hello", ids[1]);
    assert_eq!((text.as_str(), dirty), ("hello", true));
    let untitled = shell.read_with(cx, |shell, _| {
        let doc = shell
            .documents
            .iter()
            .find(|doc| doc.path.is_none())
            .unwrap();
        doc.untitled.clone()
    });
    assert_eq!(untitled, "Untitled-1");
    // One text in two views still.
    assert_eq!(shell.read_with(cx, |shell, _| shell.documents.len()), 3);
    let left = bounds(cx, &format!("editor-group-{}", ids[0]));
    let right = bounds(cx, &format!("editor-group-{}", ids[1]));
    assert!((left.size.width - right.size.width).abs() <= px(1.0));
}

#[gpui::test]
fn cursors_previews_and_pins_come_back(cx: &mut TestAppContext) {
    let setup = setup();
    {
        let (shell, cx) = start(cx, &setup, &["a.txt", "src/c.rs"]);
        // Pinned, c.rs is the first tab and a.txt the second.
        cx.simulate_keystrokes("ctrl-k shift-enter alt-2 end");
        cx.run_until_parked();
        from_explorer(&shell, cx, setup.path("b.txt"), false);
        close_window(&shell, cx);
        drop(shell);
    }
    cx.run_until_parked();
    let (shell, cx) = start_again(cx, &setup);
    assert_eq!(tabs(&shell, cx), ["c.rs", "a.txt", "b.txt"]);
    assert_eq!(pinned(&shell, cx), ["c.rs"]);
    assert_eq!(preview(&shell, cx).as_deref(), Some("b.txt"));
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    let group = active_group(&shell, cx);
    assert_eq!(doc_in(&shell, cx, "a.txt", group).2, (1, 4));
}

#[gpui::test]
fn every_backup_opens_even_without_the_tabs_kept(cx: &mut TestAppContext) {
    let setup = setup();
    {
        let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
        cx.simulate_input("x");
        click(cx, "tab-a.txt");
        cx.simulate_input("y");
        cx.executor().advance_clock(Duration::from_secs(3));
        cx.run_until_parked();
        // The window goes without keeping anything, as when the app crashes.
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        drop(shell);
    }
    cx.run_until_parked();
    let (shell, cx) = start_again(cx, &setup);
    let mut open = tabs(&shell, cx);
    open.sort();
    assert_eq!(open, ["a.txt", "b.txt"]);
    let group = active_group(&shell, cx);
    assert_eq!(doc_in(&shell, cx, "a.txt", group).0, "yaaa");
    assert_eq!(doc_in(&shell, cx, "b.txt", group).0, "xbbb");
}

/// The rows of the Open Editors view: a group's label, or a file's name.
fn open_editor_rows(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, cx| shell.explorer.read(cx).open_editor_rows())
}

#[gpui::test]
fn ctrl_k_e_shows_the_open_editors(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    // As in VS Code, the view is hidden until it is asked for.
    assert!(cx.debug_bounds("open-editors-header").is_none());
    cx.simulate_keystrokes("ctrl-k e");
    cx.run_until_parked();
    assert!(cx.debug_bounds("open-editors-header").is_some());
    assert_eq!(open_editor_rows(&shell, cx), ["a.txt", "b.txt"]);
    let header = bounds(cx, "open-editors-header");
    let folder = bounds(cx, "explorer-header");
    assert!(header.origin.y < folder.origin.y);
    // Two rows of 22 pixels.
    assert_eq!(bounds(cx, "open-editors-list").size.height, px(44.0));
}

#[gpui::test]
fn with_two_groups_the_open_editors_show_each_group(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-\\ ctrl-k e");
    cx.run_until_parked();
    assert_eq!(
        open_editor_rows(&shell, cx),
        ["GROUP 1", "a.txt", "b.txt", "GROUP 2", "b.txt"]
    );
}

#[gpui::test]
fn an_open_editor_row_opens_and_closes_its_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k e");
    cx.run_until_parked();
    let group = active_group(&shell, cx);
    click(cx, &format!("open-editor-{group}-a.txt"));
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
    // The close action shows while the row is under the mouse.
    let row = bounds(cx, &format!("open-editor-{group}-b.txt"));
    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
    cx.run_until_parked();
    click(cx, &format!("open-editor-close-{group}-b.txt"));
    assert_eq!(tabs(&shell, cx), ["a.txt"]);
    assert_eq!(open_editor_rows(&shell, cx), ["a.txt"]);
}

#[gpui::test]
fn the_open_editors_count_the_unsaved_files(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "b.txt"]);
    cx.simulate_keystrokes("ctrl-k e");
    cx.run_until_parked();
    assert!(cx.debug_bounds("open-editors-dirty-count").is_none());
    // Ctrl+K E puts the keyboard in the view: back to the editor.
    click(cx, "tab-b.txt");
    cx.simulate_input("x");
    cx.run_until_parked();
    let count = shell.read_with(cx, |shell, cx| shell.explorer.read(cx).dirty_count());
    assert_eq!(count, 1);
    assert!(cx.debug_bounds("open-editors-dirty-count").is_some());
}

#[gpui::test]
fn the_open_editors_follow_their_settings(cx: &mut TestAppContext) {
    let setup = setup();
    user_settings(
        &setup,
        r#"{
            "explorer.openEditors.sortOrder": "alphabetical",
            "explorer.openEditors.visible": 2
        }"#,
    );
    let (shell, cx) = start(cx, &setup, &["b.txt", "src/c.rs", "a.txt"]);
    cx.simulate_keystrokes("ctrl-k e");
    cx.run_until_parked();
    assert_eq!(open_editor_rows(&shell, cx), ["a.txt", "b.txt", "c.rs"]);
    // Two rows show; the third scrolls.
    assert_eq!(bounds(cx, "open-editors-list").size.height, px(44.0));
}
