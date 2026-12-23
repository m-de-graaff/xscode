//! The image preview: a picture in the tab of its file, as VS Code 1.150.0's
//! `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts` and `imagePreviewEditor.ts` with
//! `media/imagePreview.css` (MIT, Copyright (c) Microsoft Corporation). It is made smaller to fit,
//! stands in the middle on a checkerboard, and is read again when its file changes.

#[cfg(test)]
mod sharp;
mod tests;
pub mod zoom;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use backend::{Backend, ChangeKind, FileChange, relative};
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton,
    ObjectFit, Pixels, Render, Size, Task, Window, canvas, checkerboard, div, img, prelude::*, px,
    rgba,
};

use crate::active_theme;
use crate::colors::Colors;
use crate::pictures::{self, Picture};

/// `#scheduleReload`: how long after a change the file is read again.
const RELOAD_DELAY: Duration = Duration::from_millis(100);
/// The space that stays around an image that is made smaller to fit.
const FIT_MARGIN: f32 = 10.0;
/// The side of a square of the checkerboard.
const SQUARE: f32 = 8.0;
/// `.monaco-editor-pane-placeholder`: the widest its text gets, and the space between its parts.
const MESSAGE_WIDTH: f32 = 450.0;
const MESSAGE_GAP: f32 = 10.0;

/// What the window does for the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerEvent {
    /// "Open in Text Editor" was clicked.
    OpenAsText,
}

pub struct ImageViewer {
    focus: FocusHandle,
    path: PathBuf,
    backend: Arc<dyn Backend>,
    /// The image, once it is read.
    shown: Option<Picture>,
    /// What was read is no image that can be shown.
    failed: bool,
    /// The file being read. A newer reading takes its place.
    reading: Option<Task<()>>,
    /// The size of the viewer, as it was last drawn.
    view: Rc<Cell<Size<Pixels>>>,
}

impl ImageViewer {
    pub fn new(path: PathBuf, backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Self {
        cx.on_release(|viewer, cx| {
            if let Some(shown) = viewer.shown.take() {
                forget(shown, cx);
            }
        })
        .detach();
        let mut viewer = Self {
            focus: cx.focus_handle(),
            path,
            backend,
            shown: None,
            failed: false,
            reading: None,
            view: Rc::default(),
        };
        viewer.read(None, cx);
        viewer
    }

    /// The file has another name now.
    pub fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.path != path {
            self.path = path;
            self.read(None, cx);
        }
    }

    /// Other programs changed files: the image is read again a moment after its own did. One that
    /// was deleted still shows.
    pub fn files_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
        let changed = changes.iter().any(|change| {
            change.kind != ChangeKind::Deleted && relative(&change.path, &self.path).is_some()
        });
        if changed {
            self.read(Some(RELOAD_DELAY), cx);
        }
    }

    /// Reads the file, in place of a reading that still runs.
    fn read(&mut self, after: Option<Duration>, cx: &mut Context<Self>) {
        let svg = cx.svg_renderer();
        self.reading = Some(cx.spawn(async move |viewer, cx| {
            if let Some(after) = after {
                cx.background_executor().timer(after).await;
            }
            let Ok(read) = viewer.read_with(cx, |viewer, _| viewer.backend.read(&viewer.path))
            else {
                return;
            };
            let decoded = cx.background_spawn(async move {
                let content = read.await.ok()?;
                Some(pictures::decode(content.bytes, svg))
            });
            let decoded = decoded.await;
            // Fails only when the viewer is gone.
            let _ = viewer.update(cx, |viewer, cx| viewer.arrived(decoded, cx));
        }));
    }

    /// The file was read: `None` when it could not be.
    fn arrived(&mut self, decoded: Option<Result<Picture, String>>, cx: &mut Context<Self>) {
        self.reading = None;
        let picture = match decoded {
            Some(Ok(picture)) => Some(picture),
            // The image as it was stays.
            None if self.shown.is_some() => return,
            _ => None,
        };
        self.failed = picture.is_none();
        if let Some(old) = std::mem::replace(&mut self.shown, picture) {
            forget(old, cx);
        }
        cx.notify();
    }

    /// The width and height the image shows at.
    fn shown_size(&self, picture: &Picture) -> (f32, f32) {
        let view = self.view.get();
        let scale = fit(
            (view.width.as_f32(), view.height.as_f32()),
            (picture.width, picture.height),
        );
        (picture.width * scale, picture.height * scale)
    }

    fn render_image(&self, colors: &Colors) -> Option<AnyElement> {
        let picture = self.shown.as_ref()?;
        let view = self.view.get();
        // Its place is known once the viewer was drawn.
        if view.width <= px(0.0) || view.height <= px(0.0) {
            return None;
        }
        let (width, height) = self.shown_size(picture);
        Some(
            div()
                .debug_selector(|| "image-viewer-image".into())
                .absolute()
                .left(px((view.width.as_f32() - width) / 2.0))
                .top(px((view.height.as_f32() - height) / 2.0))
                .w(px(width))
                .h(px(height))
                .bg(checkerboard(rgba(colors.image_checker), SQUARE))
                .child(
                    img(picture.image.clone())
                        // The frames of a moving image are counted by it.
                        .id("image-viewer-picture")
                        .object_fit(ObjectFit::Fill)
                        .size_full(),
                )
                .into_any_element(),
        )
    }

    /// `#showError`, laid out as an editor's placeholder.
    fn render_message(&self, colors: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let hover = colors.button_hover_bg;
        div()
            .debug_selector(|| "image-viewer-message".into())
            .size_full()
            .px_4()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(MESSAGE_GAP))
            .child(
                div()
                    .max_w(px(MESSAGE_WIDTH))
                    .text_size(px(14.0))
                    .text_center()
                    .child("An error occurred while loading the image."),
            )
            .child(
                div()
                    .id("image-viewer-open-text")
                    .debug_selector(|| "image-viewer-open-text".into())
                    .mx(px(5.0))
                    .my(px(4.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .border_1()
                    .border_color(rgba(colors.button_border))
                    .rounded(px(4.0))
                    .bg(rgba(colors.button_bg))
                    .text_color(rgba(colors.button_fg))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .hover(move |style| style.bg(rgba(hover)))
                    .child("Open in Text Editor")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewerEvent::OpenAsText))),
            )
            .into_any_element()
    }
}

/// How much an image is made smaller to fit in the viewer; never larger.
fn fit(view: (f32, f32), image: (f32, f32)) -> f32 {
    let part = |view: f32, image: f32| (view - 2.0 * FIT_MARGIN).max(0.0) / image.max(1.0);
    part(view.0, image.0).min(part(view.1, image.1)).min(1.0)
}

/// Out of the memory of the graphics card, once this frame is drawn.
fn forget(picture: Picture, cx: &mut App) {
    cx.defer(move |cx| cx.drop_image(picture.image, None));
}

impl EventEmitter<ViewerEvent> for ImageViewer {}

impl Focusable for ImageViewer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ImageViewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let content = if self.failed {
            Some(self.render_message(&colors, cx))
        } else {
            self.render_image(&colors)
        };
        let view = self.view.clone();
        let viewer = cx.weak_entity();
        div()
            .id("image-viewer")
            .debug_selector(|| "image-viewer".into())
            .key_context("imagePreview")
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|viewer, _, window, cx| window.focus(&viewer.focus, cx)),
            )
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgba(colors.editor_bg))
            .text_color(rgba(colors.editor_fg))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if view.replace(bounds.size) != bounds.size {
                            // Drawn again, for the size it has now.
                            cx.defer(move |cx| {
                                // Fails only when the viewer is gone.
                                let _ = viewer.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(content)
    }
}
