//! Previews in tabs, through the window as the user works it.

use std::fs;
use std::time::Duration;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

use super::*;
use crate::editors::tests::{
    Setup, active, close_window, open as open_file, setup, start, start_again, tabs, user_settings,
};
use crate::image_viewer::tests::bitmap;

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

/// A Markdown file of a hundred paragraphs, `p0` on line 0, `p1` on line 2 and so on.
fn long(setup: &Setup) {
    let text: String = (0..100).map(|n| format!("p{n}\n\n")).collect();
    fs::write(setup.path("long.md"), text).unwrap();
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

fn top(cx: &mut VisualTestContext, name: &'static str) -> f32 {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"))
        .top()
        .as_f32()
}

/// The view of the first group.
fn first_view(shell: &Entity<Shell>, cx: &VisualTestContext) -> Entity<EditorView> {
    shell.read_with(cx, |shell, _| {
        let group = shell.group_ids()[0];
        shell.group_view(group).unwrap()
    })
}

fn visible_line(shell: &Entity<Shell>, cx: &VisualTestContext) -> f64 {
    first_view(shell, cx).read_with(cx, |view, _| view.visible_line().unwrap())
}

fn scroll_text(shell: &Entity<Shell>, line: f64, cx: &mut VisualTestContext) {
    first_view(shell, cx).update(cx, |view, cx| view.show_line_at_top(line, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_preview_shows_an_edit_a_moment_later(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input("more");
    cx.run_until_parked();
    assert!(!shows(cx, "markdown-text-more"));
    // From the first edit on, not from the last.
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.simulate_input("!");
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-text more!"));
}

#[gpui::test]
fn the_text_and_its_preview_scroll_together(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    let (shell, cx) = start(cx, &setup, &["long.md"]);
    scroll_text(&shell, 60.0, cx);
    // It opens where the text is.
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    let page = top(cx, "markdown-preview");
    assert!(near(top(cx, "markdown-text-p30"), page));
    // The text scrolls the preview.
    scroll_text(&shell, 100.0, cx);
    assert!(near(top(cx, "markdown-text-p50"), page));
    // The preview scrolls the text, which does not scroll the preview back.
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    let line = visible_line(&shell, cx);
    assert!((110.0..140.0).contains(&line), "{line}");
    let before = top(cx, "markdown-text-p70");
    first_view(&shell, cx).update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(top(cx, "markdown-text-p70"), before);
}

#[gpui::test]
fn a_double_click_goes_to_the_line_in_the_text(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    user_settings(
        &setup,
        r#"{ "markdown.preview.doubleClickToSwitchToEditor": true }"#,
    );
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    let double_click = |cx: &mut VisualTestContext| {
        let at = cx.debug_bounds("markdown-text-text").unwrap().center();
        cx.simulate_event(gpui::MouseDownEvent {
            position: at,
            click_count: 2,
            button: MouseButton::Left,
            ..gpui::MouseDownEvent::default()
        });
        cx.run_until_parked();
    };
    let cursor = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, cx| {
            assert_eq!(shell.active_doc().unwrap().name(), "README.md");
            let view = shell.active_view().unwrap();
            view.read(cx).editor.selections()[0].head
        })
    };
    double_click(cx);
    assert_eq!(cursor(cx), Position::new(3, 1));
    // The same when the file was closed.
    run(&shell, cx, "workbench.action.closeActiveEditor");
    double_click(cx);
    assert_eq!(cursor(cx), Position::new(3, 1));
}

#[gpui::test]
fn the_cursor_marks_its_block_in_the_preview(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    user_settings(
        &setup,
        r#"{ "markdown.preview.markEditorSelection": true }"#,
    );
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert!(shows(cx, "markdown-active-0"));
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    cx.simulate_keystrokes("down down");
    cx.run_until_parked();
    assert!(shows(cx, "markdown-active-2"));
    assert!(!shows(cx, "markdown-active-0"));
}

#[gpui::test]
fn a_preview_follows_a_file_that_is_renamed(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    let (from, to) = (setup.path("README.md"), setup.path("NEW.md"));
    fs::rename(&from, &to).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(groups(&shell, cx), [vec!["NEW.md"], vec!["Preview NEW.md"]]);
    // Not open, and changed by another program.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    fs::write(&to, "changed\n").unwrap();
    let change = FileChange {
        path: to,
        kind: backend::ChangeKind::Updated,
    };
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.files_changed(&[change], window, cx));
    });
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-changed"));
}

#[gpui::test]
fn ctrl_shift_v_shows_the_preview_in_the_tab_and_the_text_again(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    let (shell, cx) = start(cx, &setup, &["long.md"]);
    scroll_text(&shell, 60.0, cx);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["long.md"]);
    let page = top(cx, "markdown-preview");
    assert!(near(top(cx, "markdown-text-p30"), page));
    assert!(!shows(cx, "editor"));
    // Not scrolled: the text is where it was.
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    assert!(!shows(cx, "markdown-preview"));
    assert_eq!(visible_line(&shell, cx), 60.0);
    // Scrolled: the text goes there, and has the keyboard.
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    let line = visible_line(&shell, cx);
    assert!((80.0..100.0).contains(&line), "{line}");
    cx.simulate_input("x");
    assert!(shell.read_with(cx, |shell, cx| shell.active_doc().unwrap().is_dirty(cx)));

    // Not in a file that is not Markdown.
    open_file(&shell, cx, &setup.path("a.txt"));
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    assert!(!shows(cx, "markdown-preview"));
}

#[gpui::test]
fn a_file_shown_as_its_preview_can_be_split_and_opens_as_text(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    click(cx, "editor-action-markdown.reopenAsPreview-0");
    assert!(shows(cx, "markdown-preview"));
    run(&shell, cx, "workbench.action.splitEditor");
    let panes = |cx: &VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.active_doc().unwrap().panes.len())
    };
    assert_eq!(groups(&shell, cx), [["README.md"], ["README.md"]]);
    assert_eq!(panes(cx), 2);
    // Opened from elsewhere, as in Quick Open: its text.
    open_file(&shell, cx, &setup.path("README.md"));
    assert_eq!(panes(cx), 1);
    assert!(shell.read_with(cx, |shell, _| shell.active_view().is_some()));
    click(cx, "editor-action-markdown.reopenAsSource-0");
    assert_eq!(panes(cx), 0);
    // It saves as its text does.
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let saved = fs::read_to_string(setup.path("README.md")).unwrap();
    assert_eq!(saved, "x# Title\n\ntext\n");
}

#[gpui::test]
fn a_locked_preview_stays_at_its_file(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showLockedPreviewToSide");
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    open_file(&shell, cx, &setup.path("other.md"));
    assert_eq!(groups(&shell, cx)[1], ["[Preview] README.md"]);
    // One that follows opens beside it.
    run(&shell, cx, "markdown.showPreviewToSide");
    assert_eq!(
        groups(&shell, cx)[1],
        ["[Preview] README.md", "Preview other.md"]
    );
    // Unlocked, the locked one makes the other one needless.
    run(&shell, cx, "workbench.action.openEditorAtIndex1");
    assert_eq!(active(&shell, cx).as_deref(), Some("[Preview] README.md"));
    run(&shell, cx, "markdown.preview.toggleLock");
    assert_eq!(groups(&shell, cx)[1], ["Preview README.md"]);
    run(&shell, cx, "markdown.preview.toggleLock");
    assert_eq!(groups(&shell, cx)[1], ["[Preview] README.md"]);
}

#[gpui::test]
fn refresh_reads_the_file_again(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showPreview");
    run(&shell, cx, "workbench.action.openEditorAtIndex1");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    fs::write(setup.path("README.md"), "again\n").unwrap();
    run(&shell, cx, "markdown.preview.refresh");
    assert!(shows(cx, "markdown-text-again"));
}

// `topmostLineMonitor.test.ts`: "Hands the preview scroll line to the text editor only once".
#[gpui::test]
fn the_text_takes_the_line_of_the_preview_only_once(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    let (shell, cx) = start(cx, &setup, &["long.md"]);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    let lines = cx.update(|_, cx| {
        let pane = shell.read(cx).active_pane().unwrap().clone();
        let preview = pane.markdown().unwrap();
        preview.update(cx, |preview, _| {
            [preview.take_scrolled_line(), preview.take_scrolled_line()]
        })
    });
    assert!(lines[0].is_some());
    assert_eq!(lines[1], None);
}

/// Clicks a link of the preview. The links of these tests are in centered text, where each word
/// is an element.
fn follow(cx: &mut VisualTestContext, href: &str) {
    let name = format!("markdown-link-{href}");
    click(cx, Box::leak(name.into_boxed_str()));
}

fn linked_setup(json: &str) -> Setup {
    let setup = markdown_setup();
    let fill = "x\n\n".repeat(60);
    let links = "<p align=center><a href=\"#usage\">u</a> <a href=\"other.md#end\">o</a> \
                 <a href=\"b.txt#L1,2-L1,3\">b</a> <a href=\"src\">s</a> <a href=\"other\">m</a> \
                 <a href=\"https://example.com/a\">w</a></p>";
    fs::write(
        setup.path("README.md"),
        format!("{links}\n\n{fill}# Usage\n\n{fill}"),
    )
    .unwrap();
    fs::write(
        setup.path("other.md"),
        format!("# Other\n\n{fill}## End\n\n{fill}"),
    )
    .unwrap();
    user_settings(&setup, json);
    setup
}

#[gpui::test]
fn a_link_in_the_page_scrolls_the_preview_and_the_text(cx: &mut TestAppContext) {
    let setup = linked_setup("{}");
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    follow(cx, "#usage");
    let page = top(cx, "markdown-preview");
    assert!(near(top(cx, "markdown-text-Usage"), page));
    assert_eq!(visible_line(&shell, cx), 122.0);
}

#[gpui::test]
fn a_link_to_a_markdown_file_shows_it_in_the_preview(cx: &mut TestAppContext) {
    let setup = linked_setup("{}");
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    follow(cx, "other.md#end");
    assert_eq!(groups(&shell, cx), [["README.md"], ["Preview other.md"]]);
    let page = top(cx, "markdown-preview");
    assert!(near(top(cx, "markdown-text-End"), page));

    // From a file shown as its preview: a tab that is shown so too. The link needs no `.md`.
    run(&shell, cx, "workbench.action.closeGroup");
    run(&shell, cx, "markdown.togglePreview");
    follow(cx, "other");
    assert_eq!(active(&shell, cx).as_deref(), Some("other.md"));
    assert!(shows(cx, "markdown-text-Other"));
    assert!(shell.read_with(cx, |shell, _| shell.active_pane().is_some()));
}

#[gpui::test]
fn a_link_to_another_file_opens_it_at_its_place(cx: &mut TestAppContext) {
    let setup = linked_setup("{}");
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showPreview");
    follow(cx, "b.txt#L1,2-L1,3");
    assert_eq!(active(&shell, cx).as_deref(), Some("b.txt"));
    let selection = shell.read_with(cx, |shell, cx| {
        shell.active_view().unwrap().read(cx).editor.selections()[0]
    });
    let (start, end) = (Position::new(1, 2), Position::new(1, 3));
    assert_eq!(selection, Selection::new(start, end));

    run(&shell, cx, "workbench.action.openEditorAtIndex2");
    follow(cx, "https://example.com/a");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/a"));
    follow(cx, "src");
    let selected = shell.read_with(cx, |shell, cx| shell.explorer.read(cx).target_paths());
    assert_eq!(selected, [setup.path("src")]);
}

#[gpui::test]
fn links_can_open_in_the_editor_and_at_the_side(cx: &mut TestAppContext) {
    let setup = linked_setup(
        r#"{ "markdown.preview.openMarkdownLinks": "inEditor", "markdown.links.openLocation": "beside" }"#,
    );
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showPreview");
    follow(cx, "other.md#end");
    assert_eq!(
        groups(&shell, cx),
        [vec!["README.md", "Preview other.md"], vec!["other.md"]]
    );
    let line = shell.read_with(cx, |shell, cx| {
        let view = shell.active_view().unwrap();
        view.read(cx).editor.selections()[0].head.line
    });
    assert_eq!(line, 123);
}

#[gpui::test]
fn the_menu_of_an_image_copies_and_opens_it(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    fs::create_dir(setup.path("img")).unwrap();
    fs::write(setup.path("img/a.bmp"), bitmap(40, 20)).unwrap();
    fs::write(setup.path("README.md"), "![a](img/a.bmp)\n").unwrap();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.showPreview");
    let menu = |cx: &mut VisualTestContext| {
        let image = cx.debug_bounds("markdown-image-img/a.bmp").unwrap();
        cx.simulate_mouse_down(image.center(), MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
    };
    menu(cx);
    let labels = shell.read_with(cx, |shell, cx| {
        shell.context_menu.as_ref().unwrap().0.read(cx).labels()
    });
    assert_eq!(labels, ["Copy Image", "Open Image"]);
    click(cx, "menu-item-_markdown.copyImage");
    let item = cx.update(|_, cx| cx.read_from_clipboard()).unwrap();
    assert!(matches!(
        item.entries().first(),
        Some(gpui::ClipboardEntry::Image(_))
    ));
    menu(cx);
    click(cx, "menu-item-_markdown.openImage");
    assert_eq!(active(&shell, cx).as_deref(), Some("a.bmp"));
    assert!(shows(cx, "image-viewer-image"));
}

/// VS Code's `deserializeWebviewPanel`, and the custom editor of the workbench.
#[gpui::test]
fn previews_come_back_when_the_folder_opens_again(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    {
        let (shell, cx) = start(cx, &setup, &["README.md", "long.md"]);
        run(&shell, cx, "markdown.showLockedPreviewToSide");
        cx.simulate_keystrokes("pagedown");
        cx.run_until_parked();
        run(&shell, cx, "workbench.action.focusFirstEditorGroup");
        run(&shell, cx, "markdown.showPreviewToSide");
        run(&shell, cx, "workbench.action.focusFirstEditorGroup");
        open_file(&shell, cx, &setup.path("README.md"));
        run(&shell, cx, "markdown.reopenAsPreview");
        let expected = [
            vec!["README.md", "long.md"],
            vec!["[Preview] long.md", "Preview README.md"],
        ];
        assert_eq!(groups(&shell, cx), expected);
        close_window(&shell, cx);
    }
    let (shell, cx) = start_again(cx, &setup);
    let expected = [
        vec!["README.md", "long.md"],
        vec!["[Preview] long.md", "Preview README.md"],
    ];
    assert_eq!(groups(&shell, cx), expected);
    // The file in its own tab, and the one that follows.
    let shown = shell.read_with(cx, |shell, _| {
        let ids = shell.group_ids();
        let shown = ids.iter().map(|group| shell.group_pane(*group).is_some());
        shown.collect::<Vec<_>>()
    });
    assert_eq!(shown, [true, true]);
    assert!(shows(cx, "markdown-h1"));
    // The locked one is where it was scrolled to.
    run(&shell, cx, "workbench.action.focusSecondEditorGroup");
    run(&shell, cx, "workbench.action.openEditorAtIndex1");
    assert_eq!(active(&shell, cx).as_deref(), Some("[Preview] long.md"));
    let line = cx.update(|_, cx| {
        let pane = shell.read(cx).active_pane().unwrap().clone();
        pane.markdown().unwrap().read(cx).line()
    });
    assert!(line.is_some_and(|line| line > 5.0), "{line:?}");
    // It still follows its file, which is open.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    run(&shell, cx, "markdown.reopenAsSource");
    cx.simulate_input("# New\n\n");
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    run(&shell, cx, "workbench.action.focusSecondEditorGroup");
    run(&shell, cx, "workbench.action.openEditorAtIndex2");
    assert!(shows(cx, "markdown-text-New"));
}

#[gpui::test]
fn a_closed_file_opens_again_as_its_preview(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "markdown.reopenAsPreview");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    run(&shell, cx, "workbench.action.reopenClosedEditor");
    assert_eq!(tabs(&shell, cx), ["README.md"]);
    assert!(shows(cx, "markdown-h1"));
}

/// The preview that shows in a group.
fn preview_in(
    shell: &Entity<Shell>,
    group: usize,
    cx: &VisualTestContext,
) -> Option<Entity<MarkdownPreview>> {
    shell.read_with(cx, |shell, _| {
        let group = shell.group_ids()[group];
        shell.group_pane(group)?.markdown().cloned()
    })
}

#[gpui::test]
fn a_double_click_shows_the_text_where_it_was_clicked(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    cx.simulate_keystrokes("ctrl-shift-v");
    run(&shell, cx, "workbench.action.splitEditor");
    let preview = preview_in(&shell, 1, cx).unwrap();
    preview.update(cx, |_, cx| cx.emit(PreviewEvent::DoubleClicked(2)));
    cx.run_until_parked();
    assert!(preview_in(&shell, 0, cx).is_some());
    assert!(preview_in(&shell, 1, cx).is_none());
}

#[gpui::test]
fn a_preview_opens_at_the_top_when_another_file_is_scrolled(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    fs::write(setup.path("long.txt"), "line\n".repeat(200)).unwrap();
    let (shell, cx) = start(cx, &setup, &["long.txt"]);
    scroll_text(&shell, 60.0, cx);
    let path = setup.path("long.md");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.preview_files(vec![path], window, cx);
        });
    });
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-p0"));
}

#[gpui::test]
fn a_preview_shows_a_file_reopened_with_another_encoding(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    fs::write(setup.path("old.md"), "café\n").unwrap();
    let (shell, cx) = start(cx, &setup, &["old.md"]);
    cx.simulate_keystrokes("ctrl-k v");
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-café"));
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    let encoding = crate::files::encoding_picker::encoding_of("windows1252").unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.reopen_with(encoding, window, cx));
    });
    cx.run_until_parked();
    assert!(shows(cx, "markdown-text-cafÃ©"));
}

#[gpui::test]
fn a_preview_of_another_file_forgets_its_line(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    long(&setup);
    let (shell, cx) = start(cx, &setup, &["long.md"]);
    run(&shell, cx, "markdown.showPreview");
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    let preview = preview_in(&shell, 0, cx).unwrap();
    let line = |cx: &VisualTestContext| preview.read_with(cx, |preview, _| preview.line());
    assert!(line(cx).is_some_and(|line| line > 1.0));
    let other = Resource::File(setup.path("other.md"));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let id = shell.active_doc().unwrap().id;
            shell.update_preview(id, other, None, window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(line(cx), None);
}

fn save_as(shell: &Entity<Shell>, path: PathBuf, cx: &mut VisualTestContext) {
    run(shell, cx, "workbench.action.files.saveAs");
    cx.simulate_new_path_selection(|_| Some(path));
    cx.run_until_parked();
}

#[gpui::test]
fn a_file_saved_under_another_name_has_the_images_beside_it(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    fs::write(setup.path("pictures.md"), "![x](dot.bmp)\n").unwrap();
    fs::create_dir(setup.path("docs")).unwrap();
    fs::write(setup.path("docs/dot.bmp"), bitmap(4, 4)).unwrap();
    let (shell, cx) = start(cx, &setup, &["pictures.md"]);
    cx.simulate_keystrokes("ctrl-shift-v");
    cx.run_until_parked();
    assert!(shows(cx, "markdown-broken-dot.bmp"));
    save_as(&shell, setup.path("docs/pictures.md"), cx);
    assert!(shows(cx, "markdown-image-dot.bmp"));
    assert!(!shows(cx, "markdown-broken-dot.bmp"));
}

#[gpui::test]
fn a_locked_preview_goes_with_a_new_file_that_is_saved(cx: &mut TestAppContext) {
    let setup = markdown_setup();
    let (shell, cx) = start(cx, &setup, &["README.md"]);
    run(&shell, cx, "workbench.action.files.newUntitledFile");
    cx.simulate_input("new");
    run(&shell, cx, "markdown.showLockedPreviewToSide");
    assert_eq!(groups(&shell, cx)[1], ["[Preview] Untitled-1"]);
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    save_as(&shell, setup.path("new.md"), cx);
    assert_eq!(groups(&shell, cx)[1], ["[Preview] new.md"]);
}
