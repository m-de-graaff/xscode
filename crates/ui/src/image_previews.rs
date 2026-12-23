//! Images in the tabs of their files, as VS Code 1.150.0's
//! `src/vs/workbench/contrib/mediaPreview/browser/mediaPreview.contribution.ts` and
//! `imagePreviewEditor.ts` open them (MIT, Copyright (c) Microsoft Corporation).

use std::path::Path;

use backend::{Expected, FileChange, FileError, FileStat};
use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window, prelude::*};

use crate::editors::panes::{Pane, PaneContent};
use crate::editors::part::{DocId, GroupId};
use crate::files::{Document, Loaded, ask, load, name};
use crate::image_viewer::{ImageViewer, ViewerEvent};
use crate::shell::Shell;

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
        match event {
            ViewerEvent::OpenAsText => {
                if let Some(id) = doc.map(|doc| doc.id) {
                    self.image_as_text(id, window, cx);
                }
            }
        }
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
