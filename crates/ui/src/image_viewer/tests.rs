//! Images in the tabs of their files, through the window as the user works it.

use std::fs;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point};

use super::*;
use crate::editors::tests::{
    Setup, active, close_window, open, setup, start, start_again, tabs, text,
};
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

/// The image of the active group.
pub(crate) fn viewer(shell: &Entity<Shell>, cx: &VisualTestContext) -> Entity<ImageViewer> {
    shell.read_with(cx, |shell, _| {
        shell.active_pane().unwrap().image().unwrap().clone()
    })
}

pub(crate) fn scale(shell: &Entity<Shell>, cx: &VisualTestContext) -> Scale {
    viewer(shell, cx).read_with(cx, |viewer, _| viewer.scale())
}

/// The scroll of the image.
fn scroll(shell: &Entity<Shell>, cx: &VisualTestContext) -> Pair {
    viewer(shell, cx).read_with(cx, |viewer, _| viewer.layout().unwrap().scroll)
}

/// What the status bar says of the image.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    shell.update(cx, |shell, cx| {
        let items = shell.image_status_items(cx);
        items.into_iter().map(|item| item.text).collect()
    })
}

fn turn_wheel(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
    let position = bounds(cx, "image-viewer").center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(x, y)),
        modifiers,
        ..Default::default()
    });
    cx.run_until_parked();
}

/// The image on the clipboard: its format, and its size and first pixel.
fn copied(cx: &mut VisualTestContext) -> Option<(ImageFormat, (u32, u32), [u8; 4])> {
    let item = cx.update(|_, cx| cx.read_from_clipboard())?;
    let gpui::ClipboardEntry::Image(image) = item.entries().first()? else {
        return None;
    };
    let decoded = image::load_from_memory(image.bytes()).unwrap().to_rgba8();
    Some((
        image.format(),
        decoded.dimensions(),
        decoded.get_pixel(0, 0).0,
    ))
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

/// `imageViewer.test.ts`: "zooms from fit, pixelates large zoom levels, and resets to fit".
#[gpui::test]
fn zooms_from_fit_pixelates_large_zoom_levels_and_resets_to_fit(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    let sharp = |cx: &VisualTestContext| {
        viewer(&shell, cx).read_with(cx, |viewer, _| viewer.sharp.is_some())
    };
    assert_eq!(scale(&shell, cx), Scale::Fit);
    run(&shell, cx, "imagePreview.zoomIn");
    assert_eq!(scale(&shell, cx), Scale::By(1.5));
    assert_eq!(image_size(cx), (60.0, 30.0));
    assert!(!sharp(cx));
    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(5.0), cx));
    cx.run_until_parked();
    assert_eq!(image_size(cx), (200.0, 100.0));
    assert!(sharp(cx));
    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::Fit, cx));
    cx.run_until_parked();
    assert_eq!(image_size(cx), (40.0, 20.0));
    assert!(!sharp(cx));
    run(&shell, cx, "imagePreview.zoomOut");
    assert_eq!(scale(&shell, cx), Scale::By(0.9));
}

#[gpui::test]
fn a_click_zooms_in_and_one_with_ctrl_zooms_out(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    // The first click only gives the image the keyboard.
    cx.update(|window, cx| shell.update(cx, |shell, cx| window.focus(&shell.focus, cx)));
    click(cx, "image-viewer");
    assert_eq!(scale(&shell, cx), Scale::Fit);
    click(cx, "image-viewer");
    assert_eq!(scale(&shell, cx), Scale::By(1.5));
    let at = bounds(cx, "image-viewer").center();
    cx.simulate_click(at, Modifiers::control());
    cx.run_until_parked();
    assert_eq!(scale(&shell, cx), Scale::By(1.0));
    // The wheel, a little each turn.
    turn_wheel(cx, 0.0, 3.0, Modifiers::control());
    assert_eq!(scale(&shell, cx), Scale::By(1.075));
    turn_wheel(cx, 0.0, -3.0, Modifiers::none());
    assert_eq!(scale(&shell, cx), Scale::By(1.075));
}

#[gpui::test]
fn a_large_image_scrolls_in_the_viewer(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["wide.bmp"]);
    // All of it shows, made smaller: there is nothing to scroll.
    assert!(cx.debug_bounds("image-viewer-scrollbar").is_none());
    turn_wheel(cx, 0.0, -3.0, Modifiers::none());
    assert_eq!(scroll(&shell, cx), (0.0, 0.0));

    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(1.0), cx));
    cx.run_until_parked();
    let view = bounds(cx, "image-viewer").size;
    let (width, height) = (
        view.width.as_f32() - SCROLLBAR,
        view.height.as_f32() - SCROLLBAR,
    );
    // Its middle stays in the middle.
    assert_eq!(
        scroll(&shell, cx),
        (1500.0 - width / 2.0, 500.0 - height / 2.0)
    );
    cx.simulate_keystrokes("home");
    let (left, _) = scroll(&shell, cx);
    turn_wheel(cx, 3.0, -3.0, Modifiers::none());
    let (now, top) = scroll(&shell, cx);
    assert!((top - 100.0).abs() < 0.1, "{top}");
    assert!((left - now - 100.0).abs() < 0.1, "{left} {now}");
    cx.simulate_keystrokes("down right");
    let (now, top) = scroll(&shell, cx);
    assert!((top - 140.0).abs() < 0.1 && (left - now - 60.0).abs() < 0.1);
    cx.simulate_keystrokes("end");
    assert_eq!(scroll(&shell, cx).1, 1000.0 - height);

    // The scrollbars: a click beside the slider goes there, and dragging moves it on.
    let bar = bounds(cx, "image-viewer-scrollbar");
    cx.simulate_mouse_down(bar.origin, MouseButton::Left, Modifiers::none());
    assert_eq!(scroll(&shell, cx).1, 0.0);
    cx.simulate_mouse_move(
        point(bar.left(), bar.bottom() - px(1.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert!(scroll(&shell, cx).1 > 100.0);
    cx.simulate_mouse_up(bar.origin, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    // That was no click on the image.
    assert_eq!(scale(&shell, cx), Scale::By(1.0));
    let bar = bounds(cx, "image-viewer-scrollbar-horizontal");
    // Not at the very edge, where the side bar's sash is.
    cx.simulate_click(bar.origin + point(px(10.0), px(5.0)), Modifiers::none());
    assert_eq!(scroll(&shell, cx).0, 0.0);
}

#[gpui::test]
fn the_status_bar_says_what_the_image_is_and_picks_its_scale(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    assert_eq!(status(&shell, cx), ["Whole Image", "40x20", "2.40KB"]);
    click(cx, "status-image-zoom");
    let rows = shell.read_with(cx, |shell, cx| {
        let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
        let rows = pick.items().iter().map(|item| item.label.to_string());
        rows.collect::<Vec<_>>()
    });
    assert_eq!(
        rows,
        ["1000%", "500%", "200%", "100%", "50%", "20%", "Whole Image"]
    );
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(scale(&shell, cx), Scale::By(5.0));
    assert_eq!(status(&shell, cx)[0], "500%");
    // The image has the keyboard again.
    let focused = viewer(&shell, cx);
    cx.update(|window, cx| assert!(focused.focus_handle(cx).is_focused(window)));
}

/// `imageViewer.test.ts`: "does not zoom or show a context menu for images that fail to load".
#[gpui::test]
fn a_broken_image_does_not_zoom_or_show_a_menu(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["broken.png"]);
    run(&shell, cx, "imagePreview.zoomIn");
    let corner = bounds(cx, "image-viewer").origin + point(px(5.0), px(5.0));
    cx.simulate_mouse_down(corner, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(scale(&shell, cx), Scale::Fit);
    assert!(cx.debug_bounds("context-menu").is_none());
    // Its size is still known.
    assert_eq!(status(&shell, cx), ["12B"]);
}

/// `imageViewer.test.ts`: "shows the image context menu with the viewer as argument", "shows the
/// image context menu from the keyboard when the focus target has focus" and "copies the image as
/// a PNG".
#[gpui::test]
fn the_menu_copies_the_image_as_a_png(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    let at = bounds(cx, "image-viewer").center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    let labels = shell.read_with(cx, |shell, cx| {
        shell.context_menu.as_ref().unwrap().0.read(cx).labels()
    });
    assert_eq!(labels, ["Copy"]);
    click(cx, "menu-item-imagePreview.copyImage");
    let expected = (ImageFormat::Png, (40, 20), [0x80, 0x80, 0x80, 0xff]);
    assert_eq!(copied(cx), Some(expected));
    for keys in ["shift-f10", "menu"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert!(cx.debug_bounds("context-menu").is_some(), "{keys}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("context-menu").is_none());
    }
}

/// `imageViewer.test.ts`: "copies PNG sources as is and encodes other images in a worker" and
/// "copies the image on the native copy event when focused", and `imagePreviewEditor.test.ts`:
/// "copies the displayed image even if the file changed since".
#[gpui::test]
fn ctrl_c_copies_the_image_that_shows(cx: &mut TestAppContext) {
    let setup = image_setup();
    let dot = crate::pictures::tests::dot();
    fs::write(setup.path("dot.png"), &dot).unwrap();
    let (shell, cx) = start(cx, &setup, &["dot.png"]);
    // It changed, which is not seen yet.
    fs::write(setup.path("dot.png"), "text").unwrap();
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    let item = cx.update(|_, cx| cx.read_from_clipboard()).unwrap();
    let Some(gpui::ClipboardEntry::Image(image)) = item.entries().first() else {
        panic!("no image");
    };
    assert_eq!(image.bytes(), dot);
    // Only with the keyboard in it.
    cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    cx.update(|window, cx| shell.update(cx, |shell, cx| window.focus(&shell.focus, cx)));
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    assert_eq!(copied(cx), None);
}

/// `imageViewer.test.ts`: "restores the zoom from a view state".
#[gpui::test]
fn a_split_and_a_reload_keep_the_zoom(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["wide.bmp"]);
    viewer(&shell, cx).update(cx, |viewer, cx| {
        viewer.set_scale(Scale::By(3.0), cx);
        viewer.scroll_to(30.0, 40.0, cx);
    });
    run(&shell, cx, "workbench.action.splitEditor");
    assert_eq!(scale(&shell, cx), Scale::By(3.0));
    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
    let change = FileChange {
        path: setup.path("wide.bmp"),
        kind: ChangeKind::Updated,
    };
    changed(&shell, cx, &[change]);
    assert_eq!(scale(&shell, cx), Scale::By(3.0));
    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
}

#[gpui::test]
fn a_drawing_shows_as_an_image_and_as_its_text(cx: &mut TestAppContext) {
    let setup = image_setup();
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20"><rect width="30" height="20" fill="#f00"/></svg>"##;
    fs::write(setup.path("a.svg"), svg).unwrap();
    let (shell, cx) = start(cx, &setup, &["a.svg"]);
    click(cx, "editor-action-imagePreview.reopenAsPreview-0");
    assert_eq!(image_size(cx), (30.0, 20.0));
    assert_eq!(status(&shell, cx)[1], "30x20");
    // It is drawn anew at a large scale.
    viewer(&shell, cx).update(cx, |viewer, cx| viewer.set_scale(Scale::By(10.0), cx));
    cx.run_until_parked();
    let drawn = viewer(&shell, cx).read_with(cx, |viewer, _| {
        let (_, image) = viewer.sharp.as_ref().unwrap();
        image.size(0).width.0
    });
    // The screen of the tests has two pixels for one.
    assert_eq!(drawn, 600);
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    let expected = (ImageFormat::Png, (30, 20), [255, 0, 0, 255]);
    assert_eq!(copied(cx), Some(expected));
    click(cx, "editor-action-imagePreview.reopenAsText-0");
    assert_eq!(text(&shell, cx), svg);
    assert!(cx.debug_bounds("image-viewer").is_none());
}

#[gpui::test]
fn images_come_back_when_the_folder_opens_again(cx: &mut TestAppContext) {
    let setup = image_setup();
    fs::write(
        setup.path("a.svg"),
        "<svg xmlns='http://www.w3.org/2000/svg' width='30' height='20'/>",
    )
    .unwrap();
    {
        let (shell, cx) = start(
            cx,
            &setup,
            &["a.svg", "broken.png", "wide.bmp", "small.bmp"],
        );
        run(&shell, cx, "workbench.action.openEditorAtIndex1");
        run(&shell, cx, "imagePreview.reopenAsPreview");
        // This one opens as its text.
        run(&shell, cx, "workbench.action.openEditorAtIndex2");
        click(cx, "image-viewer-open-text");
        run(&shell, cx, "workbench.action.openEditorAtIndex3");
        run(&shell, cx, "workbench.action.splitEditor");
        viewer(&shell, cx).update(cx, |viewer, cx| {
            viewer.set_scale(Scale::By(3.0), cx);
            viewer.scroll_to(30.0, 40.0, cx);
        });
        close_window(&shell, cx);
    }
    fs::remove_file(setup.path("small.bmp")).unwrap();
    let (shell, cx) = start_again(cx, &setup);
    assert_eq!(tabs(&shell, cx), ["wide.bmp"]);
    assert_eq!(scale(&shell, cx), Scale::By(3.0));
    assert_eq!(scroll(&shell, cx), (30.0, 40.0));
    run(&shell, cx, "workbench.action.focusFirstEditorGroup");
    assert_eq!(tabs(&shell, cx), ["a.svg", "broken.png", "wide.bmp"]);
    assert_eq!(scale(&shell, cx), Scale::Fit);
    run(&shell, cx, "workbench.action.openEditorAtIndex1");
    let drawing = viewer(&shell, cx);
    let size = drawing.read_with(cx, |viewer, _| {
        let picture = viewer.picture().unwrap();
        (picture.width, picture.height)
    });
    assert_eq!(size, (30.0, 20.0));
    run(&shell, cx, "workbench.action.openEditorAtIndex2");
    assert_eq!(text(&shell, cx), "not an image");
}

#[gpui::test]
fn a_closed_image_opens_again_at_its_scale(cx: &mut TestAppContext) {
    let setup = image_setup();
    let (shell, cx) = start(cx, &setup, &["small.bmp"]);
    run(&shell, cx, "imagePreview.zoomIn");
    run(&shell, cx, "workbench.action.closeActiveEditor");
    run(&shell, cx, "workbench.action.reopenClosedEditor");
    assert_eq!(scale(&shell, cx), Scale::By(1.5));
    assert_eq!(image_size(cx), (60.0, 30.0));
}
