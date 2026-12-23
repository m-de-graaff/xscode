//! Images in the tabs of their files, through the window as the user works it.

use std::fs;

use gpui::{Bounds, Entity, Modifiers, TestAppContext, VisualTestContext};

use super::*;
use crate::editors::tests::{Setup, active, open, setup, start, tabs, text};
use crate::shell::Shell;

/// A bitmap of this size, all in one color.
pub(crate) fn bitmap(width: u32, height: u32) -> Vec<u8> {
    let row = (width * 3).div_ceil(4) * 4;
    let mut bytes = b"BM".to_vec();
    for number in [54 + row * height, 0, 54, 40, width, height, 0x0018_0001, 0] {
        bytes.extend(number.to_le_bytes());
    }
    bytes.extend([0; 20]);
    bytes.resize((54 + row * height) as usize, 0x80);
    bytes
}

/// The project of the editors' tests with a small image, a wide one and one that is broken.
fn image_setup() -> Setup {
    let setup = setup();
    fs::write(setup.path("small.bmp"), bitmap(40, 20)).unwrap();
    fs::write(setup.path("wide.bmp"), bitmap(3000, 1000)).unwrap();
    fs::write(setup.path("broken.png"), "not an image").unwrap();
    setup
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"))
}

/// The size the image shows at.
fn image_size(cx: &mut VisualTestContext) -> (f32, f32) {
    let size = bounds(cx, "image-viewer-image").size;
    (size.width.as_f32(), size.height.as_f32())
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let at = bounds(cx, name).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| assert!(shell.run(command, window, cx)));
    });
    cx.run_until_parked();
}

/// Another program changed files.
fn changed(shell: &Entity<Shell>, cx: &mut VisualTestContext, changes: &[FileChange]) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.files_changed(changes, window, cx));
    });
    cx.executor().advance_clock(RELOAD_DELAY);
    cx.run_until_parked();
}

#[test]
fn an_image_is_made_smaller_to_fit_and_never_larger() {
    assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
    assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
    assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
    assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
}

#[gpui::test]
fn an_image_shows_in_its_tab_in_the_middle(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["a.txt", "small.bmp"]);
    assert_eq!(tabs(&shell, cx), ["a.txt", "small.bmp"]);
    assert_eq!(image_size(cx), (40.0, 20.0));
    let view = bounds(cx, "image-viewer");
    let image = bounds(cx, "image-viewer-image");
    assert_eq!(image.center(), view.center());
    // Nothing of a text editor, not even in the status bar.
    assert!(cx.debug_bounds("editor").is_none());
    assert!(cx.debug_bounds("status-selection").is_none());

    // A wide one keeps 10 pixels at its sides, and its shape.
    open(&shell, cx, &setup.path("wide.bmp"));
    let (width, height) = image_size(cx);
    assert!((width - (view.size.width.as_f32() - 20.0)).abs() < 0.5);
    assert!((height - width / 3.0).abs() < 0.5);

    // Opened again, it is the same tab.
    open(&shell, cx, &setup.path("small.bmp"));
    assert_eq!(tabs(&shell, cx), ["a.txt", "small.bmp", "wide.bmp"]);
    assert_eq!(image_size(cx), (40.0, 20.0));
}

/// `mediaPreviewEditorInputs.test.ts`: "is a read-only resource editor for the image preview".
#[gpui::test]
fn an_image_is_never_saved_as_text(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    run(&shell, cx, "workbench.action.files.save");
    cx.simulate_input("x");
    run(&shell, cx, "workbench.action.files.save");
    assert_eq!(
        fs::read(setup.path("small.bmp")).unwrap(),
        bitmap(40, 20),
        "the file is as it was"
    );
    run(&shell, cx, "workbench.action.closeActiveEditor");
    assert!(!cx.has_pending_prompt());
    assert!(tabs(&shell, cx).is_empty());
}

#[gpui::test]
fn a_split_shows_the_image_in_both_groups(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    run(&shell, cx, "workbench.action.splitEditor");
    let shown = shell.read_with(cx, |shell, _| {
        let groups = shell.group_ids();
        let panes = groups.iter().map(|group| shell.group_pane(*group));
        panes.filter(|pane| pane.is_some()).count()
    });
    assert_eq!(shown, 2);
    // The first goes, the other stays.
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    assert_eq!(tabs(&shell, cx), ["small.bmp"]);
    assert_eq!(image_size(cx), (40.0, 20.0));
}

/// `imagePreviewEditor.test.ts`: "reloads an image that changes while it is loading".
#[gpui::test]
fn an_image_that_changes_is_read_again(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    let path = setup.path("small.bmp");
    let change = |kind| FileChange {
        path: path.clone(),
        kind,
    };
    fs::write(&path, bitmap(60, 30)).unwrap();
    changed(&shell, cx, &[change(ChangeKind::Updated)]);
    assert_eq!(image_size(cx), (60.0, 30.0));

    // Gone: it still shows, struck through in its tab.
    fs::remove_file(&path).unwrap();
    changed(&shell, cx, &[change(ChangeKind::Deleted)]);
    assert_eq!(image_size(cx), (60.0, 30.0));
    let deleted = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.active_doc().unwrap().deleted)
    };
    assert!(deleted(cx));
    // There again, with nothing to save.
    fs::write(&path, bitmap(80, 40)).unwrap();
    changed(&shell, cx, &[change(ChangeKind::Added)]);
    assert_eq!(image_size(cx), (80.0, 40.0));
    assert!(!deleted(cx));

    // Not an image any more: it says so, until it is one again.
    fs::write(&path, "text").unwrap();
    changed(&shell, cx, &[change(ChangeKind::Updated)]);
    assert!(cx.debug_bounds("image-viewer-message").is_some());
    fs::write(&path, bitmap(40, 20)).unwrap();
    changed(&shell, cx, &[change(ChangeKind::Updated)]);
    assert_eq!(image_size(cx), (40.0, 20.0));
}

/// `mediaPreviewEditorInputs.test.ts`: "follows renamed files", and `imagePreviewEditor.test.ts`:
/// "a pending reload does not replace a newer image".
#[gpui::test]
fn a_file_that_is_renamed_is_read_under_its_new_name(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    let (from, to) = (setup.path("small.bmp"), setup.path("other.bmp"));
    let change = |path: &std::path::Path| FileChange {
        path: path.to_owned(),
        kind: ChangeKind::Updated,
    };
    // A reading of the old name waits; the new one takes its place.
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.files_changed(&[change(&from)], window, cx);
        });
    });
    fs::rename(&from, &to).unwrap();
    fs::write(&from, bitmap(10, 10)).unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.file_moved(&from, &to, window, cx));
    });
    cx.executor().advance_clock(RELOAD_DELAY);
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).as_deref(), Some("other.bmp"));
    assert_eq!(image_size(cx), (40.0, 20.0));
    fs::write(&to, bitmap(60, 30)).unwrap();
    changed(&shell, cx, &[change(&to)]);
    assert_eq!(image_size(cx), (60.0, 30.0));
}

/// `mediaPreviewErrors.test.ts`: "replaces standalone previews and opens previews shown in diffs
/// separately".
#[gpui::test]
fn a_broken_image_can_open_as_text(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["broken.png"]);
    assert!(cx.debug_bounds("image-viewer-image").is_none());
    assert!(cx.debug_bounds("image-viewer-message").is_some());
    run(&shell, cx, "workbench.action.splitEditor");
    let button = bounds(cx, "image-viewer-open-text").center();
    cx.simulate_click(button, Modifiers::none());
    cx.run_until_parked();
    // In both groups, with the keyboard.
    assert!(cx.debug_bounds("image-viewer").is_none());
    for group in shell.read_with(cx, |shell, _| shell.group_ids()) {
        shell.read_with(cx, |shell, _| assert!(shell.group_view(group).is_some()));
    }
    cx.simulate_input("x");
    assert_eq!(text(&shell, cx), "xnot an image");
    run(&shell, cx, "workbench.action.files.save");
    let saved = fs::read_to_string(setup.path("broken.png")).unwrap();
    assert_eq!(saved, "xnot an image");
}

#[gpui::test]
fn a_binary_file_does_not_open_as_text(cx: &mut TestAppContext) {
    let setup = image_setup();
    fs::write(setup.path("binary.png"), [0, 1, 2, 0, 0, 3]).unwrap();
    let (shell, cx) = start(cx, &setup, &["binary.png"]);
    click(cx, "image-viewer-open-text");
    let (message, _) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not open 'binary.png'.");
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
    assert_eq!(tabs(&shell, cx), ["binary.png"]);
    assert!(cx.debug_bounds("image-viewer-message").is_some());
}

#[gpui::test]
fn an_image_that_is_not_there_does_not_open(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &[]);
    let path = setup.path("none.png");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_from_explorer(path.clone(), true, window, cx);
        });
    });
    cx.run_until_parked();
    let (message, _) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not open 'none.png'.");
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
    assert!(tabs(&shell, cx).is_empty());
    // From the command line it is a new file with this name, as with any other.
    open(&shell, cx, &path);
    assert_eq!(text(&shell, cx), "");
}

#[gpui::test]
fn a_drawing_opens_as_text(cx: &mut TestAppContext) {
    let setup = image_setup();
    fs::write(setup.path("a.svg"), "<svg/>").unwrap();
    let (shell, cx) = start(cx, &setup, &["a.svg"]);
    assert_eq!(text(&shell, cx), "<svg/>");
    assert!(cx.debug_bounds("image-viewer").is_none());
}
