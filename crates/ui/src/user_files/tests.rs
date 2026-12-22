use std::sync::Arc;

use crate::notifications::model::Severity;
use crate::notifications::testing::{Listed, listed, press};
use backend::LocalBackend;
use editor::{EditorOptions, LineNumbers};
use gpui::{Entity, TestAppContext, VisualTestContext};
use tempfile::{TempDir, tempdir};

use super::*;

/// A window with these user files and an empty text. `None` is a file that does not exist.
fn start<'a>(
    cx: &'a mut TestAppContext,
    settings: Option<&str>,
    keybindings: Option<&str>,
) -> (TempDir, Entity<Shell>, &'a mut VisualTestContext) {
    let dir = tempdir().unwrap();
    for (name, text) in [(SETTINGS, settings), (KEYBINDINGS, keybindings)] {
        if let Some(text) = text {
            write(&dir, name, text);
        }
    }
    cx.update(keymap::install);
    let folder = dir.path().to_owned();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.use_files_in(&folder, window, cx);
        shell.show_text("", window, cx);
        shell
    });
    cx.run_until_parked();
    (dir, shell, cx)
}

fn path(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join("User").join(name)
}

fn write(dir: &TempDir, name: &str, text: &str) {
    fs::create_dir_all(dir.path().join("User")).unwrap();
    fs::write(path(dir, name), text).unwrap();
}

fn options(shell: &Entity<Shell>, cx: &VisualTestContext) -> EditorOptions {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.active_doc().unwrap();
        doc.view.read(cx).editor.options().clone()
    })
}

fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.active_doc().unwrap();
        doc.view.read(cx).editor.buffer().text()
    })
}

/// Goes to another program and comes back.
fn come_back(cx: &mut VisualTestContext) {
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

#[gpui::test]
fn the_files_are_used_from_the_start(cx: &mut TestAppContext) {
    let settings = r#"{ "editor.lineNumbers": "off", "editor.tabSize": 2, "files.eol": "\n" }"#;
    let keys = r#"[{ "key": "ctrl+e", "command": "type", "args": { "text": "é\n" } }]"#;
    let (_dir, shell, cx) = start(cx, Some(settings), Some(keys));
    assert_eq!(options(&shell, cx).line_numbers, LineNumbers::Off);
    cx.simulate_keystrokes("tab ctrl-e");
    assert_eq!(text(&shell, cx), "  é\n  ");
}

#[gpui::test]
fn missing_files_are_fine(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    assert!(!cx.has_pending_prompt());
    assert_eq!(options(&shell, cx), EditorOptions::default());
    assert!(!dir.path().join("User").exists(), "nothing is created");
}

#[gpui::test]
fn a_saved_settings_file_works_at_once(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    assert_eq!(text(&shell, cx), NEW_SETTINGS);
    let line_height = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| {
            let view = shell.active_doc().unwrap().view.read(cx);
            view.font.as_ref().unwrap().line_height
        })
    };
    assert_eq!(line_height(cx), 19.0);
    cx.simulate_keystrokes("end");
    cx.simulate_input("\"editor.lineHeight\": 30");
    assert_eq!(line_height(cx), 19.0);
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(line_height(cx), 30.0);
    let saved = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert_eq!(saved, "{\"editor.lineHeight\": 30\n}");
    // It is also there for the next file.
    cx.simulate_keystrokes("ctrl-n");
    assert_eq!(line_height(cx), 30.0);
}

#[gpui::test]
fn saved_keybindings_work_at_once(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    cx.simulate_keystrokes("ctrl-k ctrl-s");
    cx.run_until_parked();
    assert_eq!(text(&shell, cx), NEW_KEYBINDINGS);
    let rules = r#"[{ "key": "ctrl+e", "command": "editor.action.selectAll" }]"#;
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(rules);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(path(&dir, KEYBINDINGS)).unwrap(), rules);
    cx.simulate_keystrokes("ctrl-e delete");
    assert_eq!(text(&shell, cx), "");
}

#[gpui::test]
fn changes_by_another_program_are_read_on_return(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    write(&dir, SETTINGS, r#"{ "editor.tabSize": 3 }"#);
    assert_eq!(options(&shell, cx).tab_size, 2);
    come_back(cx);
    assert_eq!(options(&shell, cx).tab_size, 3);
    fs::remove_file(path(&dir, SETTINGS)).unwrap();
    come_back(cx);
    assert_eq!(options(&shell, cx).tab_size, 4);
}

#[gpui::test]
fn a_mistake_is_reported_once_and_changes_nothing(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    write(&dir, SETTINGS, "{\n  \"editor.tabSize\": \n}");
    come_back(cx);
    // An error notification, not a question.
    assert!(!cx.has_pending_prompt());
    let problems = listed(&shell, cx);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].severity, Severity::Error);
    let message = &problems[0].message;
    assert!(
        message.starts_with("There is a problem in 'settings.json': "),
        "{message}"
    );
    assert!(message.contains("line 3"), "{message}");
    assert_eq!(options(&shell, cx).tab_size, 2);
    come_back(cx);
    assert_eq!(listed(&shell, cx).len(), 1);
}

#[gpui::test]
fn one_bad_keybinding_does_not_stop_the_others(cx: &mut TestAppContext) {
    let keys = r#"[
        { "key": "ctrl+numpad1", "command": "undo" },
        { "key": "ctrl+e", "command": "type", "args": { "text": "x" } }
    ]"#;
    let (_dir, shell, cx) = start(cx, None, Some(keys));
    assert!(!cx.has_pending_prompt());
    assert_eq!(
        listed(&shell, cx)[0].message,
        "There is a problem in 'keybindings.json': Keybinding 1: The key 'ctrl+numpad1' is not \
         supported."
    );
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(text(&shell, cx), "x");
}

fn theme_id(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| crate::active_theme::active(cx).settings_id.clone())
}

#[gpui::test]
fn the_color_theme_follows_the_setting(cx: &mut TestAppContext) {
    let (dir, _shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Light+" }"#), None);
    assert_eq!(theme_id(cx), "Light+");
    let editor_bg = cx.update(|_, cx| crate::active_theme::colors(cx).editor_bg);
    assert_eq!(editor_bg, 0xffffffff);
    // An old name of a built-in theme.
    write(
        &dir,
        SETTINGS,
        r#"{ "workbench.colorTheme": "Default Dark+" }"#,
    );
    come_back(cx);
    assert_eq!(theme_id(cx), "Dark+");
    // A theme that is not there is the default, XSCode's palette, as VS Code falls back to its own.
    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Monokai" }"#);
    come_back(cx);
    assert_eq!(theme_id(cx), "XSCode");
    let editor_bg = cx.update(|_, cx| crate::active_theme::colors(cx).editor_bg);
    assert_eq!(editor_bg, 0x0d0d12ff);
    assert!(!cx.has_pending_prompt());
}

/// An extension with one theme, `Night`, in the `extensions` folder next to `User`.
fn write_night(dir: &TempDir, theme: &str) {
    let folder = dir.path().join("extensions").join("someone.night-1.0.0");
    fs::create_dir_all(&folder).unwrap();
    let manifest = r#"{ "contributes": { "themes": [
        { "label": "Night", "uiTheme": "vs-dark", "path": "./night.json" }
    ] } }"#;
    fs::write(folder.join("package.json"), manifest).unwrap();
    fs::write(folder.join("night.json"), theme).unwrap();
}

#[gpui::test]
fn a_theme_of_an_extension_is_used(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    write_night(
        &dir,
        r##"{ "colors": { "editor.background": "#000010" } }"##,
    );
    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Night" }"#);
    cx.update(keymap::install);
    let folder = dir.path().to_owned();
    let (_shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.use_files_in(&folder, window, cx);
        shell
    });
    cx.run_until_parked();
    assert_eq!(theme_id(cx), "Night");
    let editor_bg = cx.update(|_, cx| crate::active_theme::colors(cx).editor_bg);
    assert_eq!(editor_bg, 0x000010ff);
}

#[gpui::test]
fn a_theme_that_cannot_be_read_is_reported_and_the_old_one_stays(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Dark+" }"#), None);
    write_night(&dir, "{ \"include\": \"./missing.json\" }");
    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Night" }"#);
    come_back(cx);
    assert!(!cx.has_pending_prompt());
    let problem = listed(&shell, cx).remove(0);
    assert_eq!(problem.severity, Severity::Error);
    assert!(
        problem
            .message
            .starts_with("Could not load the color theme 'Night'"),
        "{}",
        problem.message
    );
    assert_eq!(theme_id(cx), "Dark+");
}

fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn toggling_sticky_scroll_writes_the_setting(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(
        cx,
        Some("{\n    // mine\n    \"editor.tabSize\": 2\n}"),
        None,
    );
    run(&shell, "editor.action.toggleStickyScroll", cx);
    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert_eq!(
        written,
        "{\n    // mine\n    \"editor.tabSize\": 2,\n    \"editor.stickyScroll.enabled\": false\n}"
    );
    assert!(!options(&shell, cx).sticky_scroll.enabled);
    assert_eq!(options(&shell, cx).tab_size, 2);
    run(&shell, "editor.action.toggleStickyScroll", cx);
    assert!(options(&shell, cx).sticky_scroll.enabled);
}

#[gpui::test]
fn toggling_without_a_settings_file_makes_one(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    run(&shell, "editor.action.toggleStickyScroll", cx);
    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert!(
        written.contains("\"editor.stickyScroll.enabled\": false"),
        "{written}"
    );
    assert!(!options(&shell, cx).sticky_scroll.enabled);
}

#[gpui::test]
fn save_and_retry_writes_the_settings_and_not_the_active_file(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    let other = dir.path().join("a.txt");
    fs::write(&other, "one").unwrap();
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-end enter");
    let file = other.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(file, window, cx)));
    cx.run_until_parked();
    cx.simulate_input("x");
    run(&shell, "editor.action.toggleStickyScroll", cx);
    press(&shell, "Save and Retry", cx);
    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert!(
        written.contains(r#""editor.stickyScroll.enabled": false"#),
        "{written}"
    );
    assert_eq!(fs::read_to_string(&other).unwrap(), "one");
}

#[gpui::test]
fn settings_with_a_mistake_or_unsaved_changes_are_not_written(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-end enter");
    run(&shell, "editor.action.toggleStickyScroll", cx);
    assert!(!cx.has_pending_prompt());
    assert_eq!(
        listed(&shell, cx),
        [Listed {
            severity: Severity::Error,
            message: "Unable to write into user settings because the file has unsaved changes. \
                      Please save the user settings file first and then try again."
                .to_owned(),
            buttons: vec!["Save and Retry".to_owned(), "Open Settings".to_owned()],
        }]
    );
    assert_eq!(
        fs::read_to_string(path(&dir, SETTINGS)).unwrap(),
        r#"{ "editor.tabSize": 2 }"#
    );
    // Save and Retry saves the file, then writes the setting.
    press(&shell, "Save and Retry", cx);
    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert!(
        written.contains(r#""editor.stickyScroll.enabled": false"#),
        "{written}"
    );
    assert_eq!(listed(&shell, cx), []);

    write(&dir, SETTINGS, "{ \"a\": ");
    shell.update(cx, |shell, cx| shell.forget_editors(cx));
    run(&shell, "editor.action.toggleStickyScroll", cx);
    assert!(!cx.has_pending_prompt());
    let mistake = listed(&shell, cx).remove(0);
    assert_eq!(
        mistake.message,
        "Unable to write into user settings. Please open the user settings to correct \
         errors/warnings in it and try again."
    );
    assert_eq!(mistake.buttons, ["Open Settings"]);
    // Open Settings opens the file.
    press(&shell, "Open Settings", cx);
    let title = shell.read_with(cx, |shell, _| shell.title.clone());
    assert!(title.starts_with("settings.json"), "{title}");
}

/// An open `settings.json` with nothing unsaved takes the change and is saved, as VS Code's
/// `ConfigurationEditing` edits its open model: what it shows is what is on disk, and saving it
/// later keeps the setting.
#[gpui::test]
fn toggling_with_the_settings_file_open_changes_it_there(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some("{\n    \"editor.tabSize\": 2\n}"), None);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    run(&shell, "editor.action.toggleStickyScroll", cx);
    let expected = "{\n    \"editor.tabSize\": 2,\n    \"editor.stickyScroll.enabled\": false\n}";
    assert_eq!(text(&shell, cx), expected);
    assert_eq!(fs::read_to_string(path(&dir, SETTINGS)).unwrap(), expected);
    assert!(!shell.read_with(cx, |shell, cx| { shell.active_doc().unwrap().is_dirty(cx) }));
    assert!(!options(&shell, cx).sticky_scroll.enabled);
}
