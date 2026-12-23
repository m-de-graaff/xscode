//! Images in the tabs of their files, as VS Code 1.150.0's
//! `src/vs/workbench/contrib/mediaPreview/browser/mediaPreview.contribution.ts` and
//! `imagePreviewEditor.ts` open them, with the commands of `mediaPreviewActions.ts` and what
//! `mediaPreviewStatusBar.ts` shows of them (MIT, Copyright (c) Microsoft Corporation).

use std::path::Path;

use backend::{Expected, FileChange, FileError, FileStat};
use gpui::{
    App, AsyncWindowContext, Context, Entity, Focusable, Pixels, Point, WeakEntity, Window,
    prelude::*,
};

use crate::context_menu::entries;
use crate::editors::panes::{Pane, PaneContent};
use crate::editors::part::{DocId, GroupId};
use crate::files::{Document, Loaded, ask, load, name};
use crate::image_viewer::zoom::Scale;
use crate::image_viewer::{ImageViewer, ViewerEvent};
use crate::quick_access::Purpose;
use crate::quick_pick::QuickItem;
use crate::shell::Shell;
use crate::status_bar::{Side, StatusItem};
use crate::workspace::MenuOwner;

/// `imagePreviewFilenamePattern`, without `svg`, whose priority is `option`: it opens as text.
const IMAGES: [&str; 9] = [
    "jpg", "jpe", "jpeg", "png", "bmp", "gif", "ico", "webp", "avif",
];

/// Whether the file opens as an image.
pub fn is_image_file(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        IMAGES
            .iter()
            .any(|image| extension.eq_ignore_ascii_case(image))
    })
}

/// Whether the file is a drawing, which shows as text or as an image.
pub fn is_svg_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

/// The rows of the zoom level picker.
const ZOOM_PICKS: [Scale; 7] = [
    Scale::By(10.0),
    Scale::By(5.0),
    Scale::By(2.0),
    Scale::By(1.0),
    Scale::By(0.5),
    Scale::By(0.2),
    Scale::Fit,
];

/// `ByteSize.formatSize`
fn size_label(size: usize) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if size < 1024 {
        return format!("{size}B");
    }
    let mut size = size as f64 / 1024.0;
    let mut unit = 0;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    format!("{size:.2}{}", UNITS[unit])
}

impl Document {
    /// Whether its text is known: not in the tab of a preview, nor for an image.
    pub fn has_text(&self) -> bool {
        self.preview.is_none() && !self.image_only
    }
}

/// Reads a file for a tab: its text, or for an image only that it is there.
pub(crate) async fn load_for_tab(
    shell: &WeakEntity<Shell>,
    path: &Path,
    create: bool,
    cx: &AsyncWindowContext,
) -> Result<Loaded, String> {
    if !is_image_file(path) {
        return load(shell, path, create, cx).await;
    }
    let stat = shell.read_with(cx, |shell, _| shell.backend.stat(path));
    match stat.map_err(|error| error.to_string())?.await {
        // A new file with this name.
        Err(FileError::NotFound) if create => load(shell, path, create, cx).await,
        Err(error) => Err(error.to_string()),
        Ok(stat) => Ok(Loaded::image(Expected::Same(FileStat {
            modified: stat.modified,
            size: stat.size,
        }))),
    }
}

impl Shell {
    /// Shows a file's image in a group in place of its text.
    pub(crate) fn add_image_pane(
        &mut self,
        id: DocId,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.doc(id).and_then(|doc| doc.path.clone()) else {
            return;
        };
        let backend = self.backend.clone();
        let viewer = cx.new(|cx| ImageViewer::new(path, backend, cx));
        let events = cx.subscribe_in(&viewer, window, |shell, viewer, event, window, cx| {
            shell.viewer_event(viewer, *event, window, cx);
        });
        let content = PaneContent::Image(viewer);
        let focus = self.follow_pane(id, &content, window, cx);
        if let Some(doc) = self.doc_mut(id) {
            doc.panes.push(Pane {
                group,
                content,
                _subscriptions: vec![events, focus],
            });
        }
    }

    fn viewer_event(
        &mut self,
        viewer: &Entity<ImageViewer>,
        event: ViewerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let doc = self.documents.iter().find(|doc| {
            let mut panes = doc.panes.iter();
            panes.any(|pane| pane.content.entity_id() == viewer.entity_id())
        });
        let Some(doc) = doc else { return };
        let id = doc.id;
        match event {
            // An image whose text is known shows it at once.
            ViewerEvent::OpenAsText if doc.has_text() => {
                for group in self.editors.ids() {
                    self.show_as_text(group, id, cx);
                }
                self.focus_active_editor(window, cx);
            }
            ViewerEvent::OpenAsText => self.image_as_text(id, window, cx),
            ViewerEvent::Changed => cx.notify(),
            ViewerEvent::Menu(position) => {
                let group = doc.panes.iter().find_map(|pane| {
                    (pane.content.entity_id() == viewer.entity_id()).then_some(pane.group)
                });
                if let Some(group) = group {
                    self.open_image_menu(group, id, position, window, cx);
                }
            }
        }
    }

    /// `ImageViewerContextMenuId`
    fn open_image_menu(
        &mut self,
        group: GroupId,
        id: DocId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let copy = self.menu_item("Copy", "imagePreview.copyImage", cx);
        self.editors.menu_editor = Some((group, Some(id)));
        let entries = entries(vec![vec![copy]]);
        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
    }

    /// `getImageViewer`: the image a command works on.
    fn command_viewer(&self) -> Option<Entity<ImageViewer>> {
        let (group, id) = self.command_target();
        self.doc(id?)?.pane_in(group)?.image().cloned()
    }

    /// `imagePreview.zoomIn`
    pub fn zoom_in_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(viewer) = self.command_viewer() {
            viewer.update(cx, |viewer, cx| viewer.zoom_in(cx));
        }
    }

    /// `imagePreview.zoomOut`
    pub fn zoom_out_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(viewer) = self.command_viewer() {
            viewer.update(cx, |viewer, cx| viewer.zoom_out(cx));
        }
    }

    /// `imagePreview.copyImage`
    pub fn copy_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(viewer) = self.command_viewer() {
            viewer.update(cx, |viewer, cx| viewer.copy(cx));
        }
    }

    /// `registerImageViewerCopyCommand`: the copy command with the keyboard in an image. Returns
    /// whether it has it.
    pub(crate) fn copy_focused_image(&self, window: &Window, cx: &mut Context<Self>) -> bool {
        let viewer = self.active_pane().and_then(PaneContent::image).cloned();
        let Some(viewer) = viewer.filter(|viewer| viewer.focus_handle(cx).is_focused(window))
        else {
            return false;
        };
        viewer.update(cx, |viewer, cx| viewer.copy(cx));
        true
    }

    /// `imagePreview.selectZoomLevel`
    pub fn select_image_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(viewer) = self.command_viewer() else {
            return;
        };
        let items = ZOOM_PICKS.map(|scale| QuickItem::new(scale.label()));
        let purpose = Purpose::ImageZoom(viewer);
        self.open_quick_pick("Select zoom level", items.into(), purpose, window, cx);
    }

    /// A zoom level was picked.
    pub(crate) fn image_zoom_accepted(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let viewer = match self.quick_input.as_ref().map(|input| &input.purpose) {
            Some(Purpose::ImageZoom(viewer)) => viewer.clone(),
            _ => return,
        };
        self.close_quick_pick(false, window, cx);
        if let Some(scale) = ZOOM_PICKS.get(index) {
            viewer.update(cx, |viewer, cx| viewer.set_scale(*scale, cx));
        }
        self.focus_editor(window, cx);
    }

    /// `imagePreview.reopenAsText`: a drawing shows as its text again.
    pub fn reopen_image_as_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.command_viewer().is_some() {
            self.reopen_as_source(window, cx);
        }
    }

    /// `imagePreview.reopenAsPreview`: a drawing shows as an image in place of its text.
    pub fn reopen_as_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let is_text = self.doc(id).is_some_and(|doc| {
            doc.path.as_deref().is_some_and(is_svg_file) && doc.pane_in(group).is_none()
        });
        if is_text {
            self.add_image_pane(id, group, window, cx);
            self.focus_group(group, window, cx);
            cx.notify();
        }
    }

    /// `MediaPreviewStatusBarContribution`: the scale, the size in pixels and the size of the
    /// file of the active image.
    pub(crate) fn image_status_items(&self, cx: &App) -> Vec<StatusItem> {
        let Some(viewer) = self.active_pane().and_then(PaneContent::image) else {
            return Vec::new();
        };
        let viewer = viewer.read(cx);
        let item = |name, text| StatusItem {
            name,
            side: Side::Right,
            text,
            icon: None,
            tooltip: None,
            command: None,
            error: false,
        };
        let mut items = Vec::new();
        if let Some(picture) = viewer.picture() {
            items.push(StatusItem {
                tooltip: Some("Select Zoom Level".into()),
                command: Some("imagePreview.selectZoomLevel"),
                ..item("status-image-zoom", viewer.scale().label())
            });
            items.push(item(
                "status-image-dimensions",
                format!("{}x{}", picture.width.round(), picture.height.round()),
            ));
        }
        if let Some(size) = viewer.file_size() {
            items.push(item("status-image-file-size", size_label(size)));
        }
        items
    }

    /// Reads a file that shows as an image as text, and shows that in all groups.
    fn image_as_text(&mut self, id: DocId, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async move |shell, cx| {
            let path = shell.read_with(cx, |shell, _| shell.doc(id)?.path.clone());
            let Ok(Some(path)) = path else { return };
            match load(&shell, &path, false, cx).await {
                Ok(loaded) => {
                    // Fails only when the window is gone.
                    let _ = shell.update_in(cx, |shell, window, cx| {
                        shell.show_again(id, loaded, window, cx);
                        shell.focus_active_editor(window, cx);
                    });
                }
                Err(error) => {
                    let message = format!("Could not open '{}'.", name(&path));
                    ask(cx, &message, Some(&error), &["OK"]).await;
                }
            }
        });
    }

    /// Other programs changed files: the images among them are read again.
    pub(crate) fn images_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
        for viewer in self.viewers(|_| true) {
            viewer.update(cx, |viewer, cx| viewer.files_changed(changes, cx));
        }
    }

    /// A file has another name: its images are read there from now on.
    pub(crate) fn image_moved(&mut self, id: DocId, path: &Path, cx: &mut Context<Self>) {
        for viewer in self.viewers(|doc| doc.id == id) {
            viewer.update(cx, |viewer, cx| viewer.set_path(path.to_owned(), cx));
        }
    }

    /// The images that show for these files.
    fn viewers(&self, of: impl Fn(&Document) -> bool) -> Vec<Entity<ImageViewer>> {
        self.documents
            .iter()
            .filter(|doc| of(doc))
            .flat_map(|doc| &doc.panes)
            .filter_map(|pane| pane.content.image().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_known_by_its_name() {
        for name in ["a.png", "a.PNG", "a.jpeg", "a.ico", "a.avif"] {
            assert!(is_image_file(Path::new(name)), "{name}");
        }
        for name in ["a.svg", "png", "a.png.txt", "a.tiff"] {
            assert!(!is_image_file(Path::new(name)), "{name}");
        }
        assert!(is_svg_file(Path::new("a.SVG")));
    }

    #[test]
    fn a_size_has_two_decimals_from_a_kilobyte() {
        assert_eq!(size_label(0), "0B");
        assert_eq!(size_label(1023), "1023B");
        assert_eq!(size_label(1024), "1.00KB");
        assert_eq!(size_label(1_500_000), "1.43MB");
        assert_eq!(size_label(3 << 30), "3.00GB");
    }
}
