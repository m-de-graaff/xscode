//! Previews in tabs, through the window as the user works it.

use std::fs;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

use super::*;
use crate::editors::tests::{Setup, active, open as open_file, setup, start, tabs};

/// The project of the editors' tests with two Markdown files.
fn markdown_setup() -> Setup {
    let setup = setup();
    fs::write(setup.path("README.md"), "# Title\n\ntext\n").unwrap();
    fs::write(setup.path("other.md"), "# Other\n").unwrap();
    setup
}

/// The tabs of each group, in the grid's order.
fn groups(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Vec<String>> {
    shell.read_with(cx, |shell, _| {
        let ids = shell.group_ids();
        ids.into_iter()
            .map(|group| shell.group_tab_labels(group))
            .collect()
    })
}

fn shows(cx: &mut VisualTestContext, name: &'static str) -> bool {
    cx.debug_bounds(name).is_some()
}

fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| assert!(shell.run(command, window, cx)));
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn ctrl_k_v_shows_a_readme_side_by_side_with_its_preview(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert_eq!(
        groups(&shell, cx),
        [vec!["README.md"], vec!["Preview README.md"]]
    );
    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
    assert!(shows(cx, "markdown-h1"));
    assert!(shows(cx, "markdown-text-text"));
    // The text is still there, at the left.
    let text = cx.debug_bounds("editor").unwrap();
    let preview = cx.debug_bounds("markdown-preview").unwrap();
    assert!(text.right() <= preview.left());

    // Again from the text: the same preview.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert_eq!(
        groups(&shell, cx),
        [vec!["README.md"], vec!["Preview README.md"]]
    );
    // In a file that is not Markdown the keys do nothing.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    open_file(&shell, cx, &setup.path("a.txt"));
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
    assert_eq!(active(&shell, cx).as_deref(), Some("a.txt"));
}

#[gpui::test]
fn a_preview_follows_the_markdown_file_that_is_edited(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    open_file(&shell, cx, &setup.path("a.txt"));
    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
    open_file(&shell, cx, &setup.path("other.md"));
    assert_eq!(groups(&shell, cx)[1], ["Preview other.md"]);
    assert!(shows(cx, "markdown-text-Other"));
    assert!(!shows(cx, "markdown-text-Title"));
}

#[gpui::test]
fn the_actions_beside_the_tabs_open_the_preview_and_the_source(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "README.md"]);
    click(cx, "editor-action-markdown.showPreviewToSide-0");
    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
    // Its own action goes back to the text, in the group it was in, also when that was closed.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    assert_eq!(
        groups(&shell, cx),
        [vec!["a.txt"], vec!["Preview README.md"]]
    );
    click(cx, "editor-action-markdown.showSource-1");
    assert_eq!(active(&shell, cx).as_deref(), Some("README.md"));
    assert_eq!(groups(&shell, cx)[0], ["a.txt", "README.md"]);
    // With Alt the preview opens in the same group.
    run(&shell, cx, "workbench.action.closeOtherEditors");
    let button = cx
        .debug_bounds("editor-action-markdown.showPreviewToSide-0")
        .unwrap();
    cx.simulate_click(button.center(), Modifiers::alt());
    cx.run_until_parked();
    assert_eq!(groups(&shell, cx)[0], ["README.md", "Preview README.md"]);
}

#[gpui::test]
fn a_preview_shows_unsaved_text_and_what_is_on_disk(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_input("New ");
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-New # Title"));
    // Ctrl+S in the preview saves nothing and asks nothing.
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(
        fs::read_to_string(setup.path("README.md")).unwrap(),
        "# Title\n\ntext\n"
    );
    // A new file still is the first one without a name.
    run(&shell, cx, "workbench.action.files.newUntitledFile");
    assert_eq!(active(&shell, cx).as_deref(), Some("Untitled-1"));

    // From the explorer the file need not be open.
    let other = setup.path("other.md");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.preview_files(vec![other], window, cx);
        });
    });
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-Other"));
    let missing = setup.path("missing.md");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.preview_files(vec![missing], window, cx);
        });
    });
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-missing.md cannot be found"));
}

#[gpui::test]
fn a_preview_is_in_one_group(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showPreview");
    assert_eq!(tabs(&shell, cx), ["README.md", "Preview README.md"]);
    // Split Editor makes an empty group: `EditorInputCapabilities.Singleton`.
    run(&shell, cx, "workbench.action.splitEditor");
    assert_eq!(
        groups(&shell, cx),
        [vec!["README.md", "Preview README.md"], vec![]]
    );
    open_file(&shell, cx, &setup.path("other.md"));
    run(&shell, cx, "markdown.showPreview");
    // Two that follow, one in each group. Moved to the other group, only one is left.
    assert_eq!(
        groups(&shell, cx),
        [
            vec!["README.md", "Preview other.md"],
            vec!["other.md", "Preview other.md"]
        ]
    );
    run(&shell, cx, "workbench.action.moveEditorToPreviousGroup");
    assert_eq!(
        groups(&shell, cx),
        [vec!["README.md", "Preview other.md"], vec!["other.md"]]
    );
    assert!(shows(cx, "markdown-preview"));
}

#[gpui::test]
fn a_click_in_a_preview_makes_its_group_the_active_one(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    assert_eq!(active(&shell, cx).as_deref(), Some("README.md"));
    click(cx, "markdown-preview");
    assert_eq!(active(&shell, cx).as_deref(), Some("Preview README.md"));
    // Closing it gives the keyboard back to the text.
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.simulate_input("x");
    let text = shell.read_with(cx, |shell, cx| {
        let view = shell.active_view().unwrap();
        view.read(cx).editor.buffer().text()
    });
    assert_eq!(text, "x# Title\n\ntext\n");
}

#[gpui::test]
fn the_menu_of_a_markdown_tab_opens_its_preview(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md", "a.txt"]);
    let labels = |cx: &mut VisualTestContext, tab: &'static str| -> Vec<String> {
        let tab = cx.debug_bounds(tab).unwrap().center();
        cx.simulate_mouse_down(tab, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(tab, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| {
            let (menu, _) = shell.context_menu.as_ref().unwrap();
            menu.read(cx).labels()
        })
    };
    assert!(!labels(cx, "tab-a.txt").contains(&"Open Preview".to_owned()));
    cx.simulate_keystrokes("escape");
    assert!(labels(cx, "tab-README.md").contains(&"Open Preview".to_owned()));
    run(&shell, cx, "markdown.showPreview");
    assert_eq!(
        tabs(&shell, cx),
        ["README.md", "a.txt", "Preview README.md"]
    );
}
