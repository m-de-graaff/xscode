//! The image preview: a picture in the tab of its file, as VS Code 1.150.0's
//! `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts` and `imagePreviewEditor.ts` with
//! `media/imageViewer.css` and `media/imagePreviewEditor.css` (MIT, Copyright (c) Microsoft
//! Corporation). It is made smaller to fit, stands in the middle on a checkerboard, and is read
//! again when its file changes. A click makes it larger and a click with Ctrl smaller, as the
//! wheel does with Ctrl.

pub mod sharp;
#[cfg(test)]
pub(crate) mod tests;
pub mod zoom;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use backend::{Backend, ChangeKind, FileChange, relative};
use editor::Scrollbar;
use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, EventEmitter, FocusHandle,
    Focusable, Image, ImageFormat, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ObjectFit, Pixels, Point, Render, RenderImage, ScrollDelta, ScrollEvent, Task,
    Window, canvas, checkerboard, div, img, prelude::*, px, rgba,
};

use crate::active_theme;
use crate::colors::Colors;
use crate::pictures::{self, Picture};
use sharp::{Region, Wanted};
use zoom::{Layout, Pair, SCROLLBAR, Scale, Zoom};

/// `#scheduleReload`: how long after a change the file is read again.
const RELOAD_DELAY: Duration = Duration::from_millis(100);
/// The side of a square of the checkerboard.
const SQUARE: f32 = 8.0;
/// What a line of the wheel scrolls: a turn is three, and 100 pixels in a browser.
const WHEEL_LINE: f32 = 100.0 / 3.0;
/// What one press of an arrow key scrolls, as in a browser.
const LINE_SCROLL: f32 = 40.0;
/// `.monaco-editor-pane-placeholder`: the widest its text gets, and the space between its parts.
const MESSAGE_WIDTH: f32 = 450.0;
const MESSAGE_GAP: f32 = 10.0;

/// What the window does for the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewerEvent {
    /// "Open in Text Editor" was clicked.
    OpenAsText,
    /// The image or its scale changed: what the status bar says of it.
    Changed,
    /// The context menu is asked for, here.
    Menu(Point<Pixels>),
}

/// A scrollbar's slider being dragged.
#[derive(Clone, Copy)]
struct Drag {
    vertical: bool,
    /// Where the mouse went down, and the scroll then.
    from: Point<Pixels>,
    scroll: Pair,
    bar: Scrollbar,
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
    file_size: Option<usize>,
    zoom: Zoom,
    /// The image made ready for its scale, and the making of it.
    sharp: Option<(Wanted, Arc<RenderImage>)>,
    sharpening: Option<(Wanted, Task<()>)>,
    /// Where the viewer is in the window, as it was last drawn.
    view: Rc<Cell<Bounds<Pixels>>>,
    /// The mouse went down on the image: whether the click makes it smaller. `None` when it only
    /// gives the viewer the keyboard.
    click: Option<bool>,
    drag: Option<Drag>,
}

impl ImageViewer {
    pub fn new(path: PathBuf, backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Self {
        cx.on_release(|viewer, cx| viewer.forget_images(cx))
            .detach();
        let mut viewer = Self {
            focus: cx.focus_handle(),
            path,
            backend,
            shown: None,
            failed: false,
            reading: None,
            file_size: None,
            zoom: Zoom::default(),
            sharp: None,
            sharpening: None,
            view: Rc::default(),
            click: None,
            drag: None,
        };
        viewer.read(None, cx);
        viewer
    }

    /// The image that shows.
    pub fn picture(&self) -> Option<&Picture> {
        self.shown.as_ref()
    }

    /// The size of the file that was read, an image or not.
    pub fn file_size(&self) -> Option<usize> {
        self.file_size
    }

    pub fn scale(&self) -> Scale {
        self.zoom.scale
    }

    /// `getViewState`
    pub fn view_state(&self) -> Zoom {
        self.zoom
    }

    /// The size and the scroll it gets, also when it is not read yet.
    pub fn restore(&mut self, state: Zoom, cx: &mut Context<Self>) {
        self.zoom = state;
        cx.emit(ViewerEvent::Changed);
        cx.notify();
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
                Some((content.bytes.len(), pictures::decode(content.bytes, svg)))
            });
            let decoded = decoded.await;
            // Fails only when the viewer is gone.
            let _ = viewer.update(cx, |viewer, cx| viewer.arrived(decoded, cx));
        }));
    }

    /// The file was read: `None` when it could not be. The scale and the scroll stay.
    fn arrived(
        &mut self,
        decoded: Option<(usize, Result<Picture, String>)>,
        cx: &mut Context<Self>,
    ) {
        self.reading = None;
        let (file_size, picture) = match decoded {
            Some((size, picture)) => (Some(size), picture.ok()),
            // The image as it was stays.
            None if self.shown.is_some() => return,
            None => (None, None),
        };
        self.file_size = file_size;
        self.failed = picture.is_none();
        if self.failed {
            self.zoom = Zoom::default();
        }
        self.forget_images(cx);
        self.shown = picture;
        cx.emit(ViewerEvent::Changed);
        cx.notify();
    }

    /// Out of the memory of the graphics card, once this frame is drawn.
    fn forget_images(&mut self, cx: &mut App) {
        self.sharpening = None;
        let sharp = self.sharp.take().map(|(_, image)| image);
        for image in self
            .shown
            .take()
            .map(|shown| shown.image)
            .into_iter()
            .chain(sharp)
        {
            cx.defer(move |cx| cx.drop_image(image, None));
        }
    }

    fn view_size(&self) -> Pair {
        let size = self.view.get().size;
        (size.width.as_f32(), size.height.as_f32())
    }

    /// Where the image is, once it and the size of the viewer are known.
    fn layout(&self) -> Option<Layout> {
        let picture = self.shown.as_ref()?;
        let view = self.view_size();
        (view.0 > 0.0 && view.1 > 0.0)
            .then(|| self.zoom.layout(view, (picture.width, picture.height)))
    }

    pub fn set_scale(&mut self, scale: Scale, cx: &mut Context<Self>) {
        let Some(picture) = &self.shown else {
            return;
        };
        let size = (picture.width, picture.height);
        self.zoom.set(scale, self.view_size(), size);
        cx.emit(ViewerEvent::Changed);
        cx.notify();
    }

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        if let Some(layout) = self.layout() {
            self.set_scale(Scale::By(zoom::next_level(layout.scale)), cx);
        }
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        if let Some(layout) = self.layout() {
            self.set_scale(Scale::By(zoom::previous_level(layout.scale)), cx);
        }
    }

    /// `copyImage`: the image that shows goes to the clipboard as a PNG file, also when the file
    /// changed since.
    pub fn copy(&self, cx: &mut Context<Self>) {
        if let Some(picture) = &self.shown {
            copy_picture(picture, cx);
        }
    }

    fn scroll_to(&mut self, left: f32, top: f32, cx: &mut Context<Self>) {
        if let Some(layout) = self.layout() {
            self.zoom.scroll_to(left, top, &layout);
            cx.notify();
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = match event.delta {
            ScrollDelta::Pixels(delta) => (delta.x.as_f32(), delta.y.as_f32()),
            ScrollDelta::Lines(delta) => (delta.x * WHEEL_LINE, delta.y * WHEEL_LINE),
        };
        let Some(layout) = self.layout() else {
            return;
        };
        if event.modifiers.control {
            if delta.1 != 0.0 {
                self.set_scale(Scale::By(zoom::wheel(layout.scale, delta.1 > 0.0)), cx);
            }
            return;
        }
        let (left, top) = layout.scroll;
        self.scroll_to(left - delta.0, top - delta.1, cx);
    }

    /// The keys of the menu, and those that scroll a page in a browser.
    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = self.layout() else {
            return;
        };
        let modifiers = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if key == "menu" || (key == "f10" && modifiers.shift) {
            cx.stop_propagation();
            cx.emit(ViewerEvent::Menu(self.view.get().center()));
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let page = layout.client.1 * 0.875;
        let (left, top) = layout.scroll;
        let (left, top) = match key {
            "up" => (left, top - LINE_SCROLL),
            "down" => (left, top + LINE_SCROLL),
            "left" => (left - LINE_SCROLL, top),
            "right" => (left + LINE_SCROLL, top),
            "pageup" => (left, top - page),
            "pagedown" => (left, top + page),
            "space" if modifiers.shift => (left, top - page),
            "space" => (left, top + page),
            "home" => (left, 0.0),
            "end" => (left, f32::MAX),
            _ => return,
        };
        cx.stop_propagation();
        self.scroll_to(left, top, cx);
    }

    /// Has the image made ready for its scale, unless it is.
    fn sharpen(&mut self, layout: &Layout, density: f32, cx: &mut Context<Self>) {
        let Some(picture) = &self.shown else {
            return;
        };
        // What shows, in pixels of the image.
        let scale = layout.scale.max(f32::MIN_POSITIVE);
        let start = |origin: f32| (-origin).max(0.0) / scale;
        let from = (start(layout.origin.0), start(layout.origin.1));
        let end = |from: f32, client: f32, size: f32| (from + client / scale).min(size);
        let to = (
            end(from.0, layout.client.0, picture.width),
            end(from.1, layout.client.1, picture.height),
        );
        let wanted = Wanted::new(picture, layout.scale, density, from, to);
        let Some(wanted) = wanted else {
            self.sharpening = None;
            if let Some((_, old)) = self.sharp.take() {
                cx.defer(move |cx| cx.drop_image(old, None));
            }
            return;
        };
        if self
            .sharp
            .as_ref()
            .is_some_and(|(made, _)| made.serves(&wanted))
        {
            self.sharpening = None;
            return;
        }
        if self
            .sharpening
            .as_ref()
            .is_some_and(|(made, _)| made.serves(&wanted))
        {
            return;
        }
        let (picture, svg) = (picture.clone(), cx.svg_renderer());
        let made = cx.background_spawn(async move { sharp::make(&picture, &wanted, &svg) });
        let task = cx.spawn(async move |viewer, cx| {
            let made = made.await;
            // Fails only when the viewer is gone.
            let _ = viewer.update(cx, |viewer, cx| {
                // One that is not made shows as it is; it is not tried again.
                let Some(made) = made else { return };
                viewer.sharpening = None;
                if let Some((_, old)) = viewer.sharp.replace((wanted, Arc::new(made))) {
                    cx.defer(move |cx| cx.drop_image(old, None));
                }
                cx.notify();
            });
        });
        self.sharpening = Some((wanted, task));
    }

    fn render_image(&self, layout: &Layout, colors: &Colors) -> Option<AnyElement> {
        let picture = self.shown.as_ref()?;
        let (width, height) = layout.size;
        let own = picture.image.size(0);
        let whole = Region {
            x: 0,
            y: 0,
            width: own.width.0 as u32,
            height: own.height.0 as u32,
        };
        // The image made ready shows in its place, when it has all that is to be seen.
        let shown = self.sharpening.as_ref().map(|(wanted, _)| wanted.shown);
        let (part, image) = match &self.sharp {
            Some((made, image)) if made.covers(shown) => (made.made, image.clone()),
            _ => (whole, picture.image.clone()),
        };
        let across = |pixels: u32| pixels as f32 / whole.width.max(1) as f32 * width;
        let down = |pixels: u32| pixels as f32 / whole.height.max(1) as f32 * height;
        // `zoom` makes the checkerboard larger too.
        let square = match self.zoom.scale {
            Scale::Fit => SQUARE,
            Scale::By(scale) => SQUARE * scale,
        };
        Some(
            div()
                .debug_selector(|| "image-viewer-image".into())
                .absolute()
                .left(px(layout.origin.0))
                .top(px(layout.origin.1))
                .w(px(width))
                .h(px(height))
                .bg(checkerboard(rgba(colors.image_checker), square))
                .child(
                    img(image)
                        // The frames of a moving image are counted by it.
                        .id("image-viewer-picture")
                        .object_fit(ObjectFit::Fill)
                        .absolute()
                        .left(px(across(part.x)))
                        .top(px(down(part.y)))
                        .w(px(across(part.width)))
                        .h(px(down(part.height))),
                )
                .into_any_element(),
        )
    }

    fn render_scrollbar(
        &self,
        vertical: bool,
        layout: &Layout,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let of = |pair: Pair| f64::from(if vertical { pair.1 } else { pair.0 });
        let scroll = layout.scroll;
        let bar = Scrollbar::new(of(layout.client), of(layout.content), of(scroll), 0.0)?;
        let name = if vertical {
            "image-viewer-scrollbar"
        } else {
            "image-viewer-scrollbar-horizontal"
        };
        let dragged = self.drag.is_some_and(|drag| drag.vertical == vertical);
        let color = if dragged {
            colors.scrollbar_slider_active
        } else {
            colors.scrollbar_slider
        };
        let hover = if dragged {
            colors.scrollbar_slider_active
        } else {
            colors.scrollbar_slider_hover
        };
        let (at, long) = (
            px(bar.slider_position() as f32),
            px(bar.slider_size() as f32),
        );
        let slider = div()
            .absolute()
            .bg(rgba(color))
            .hover(move |style| style.bg(rgba(hover)));
        let track = div()
            .id(name)
            .debug_selector(move || name.into())
            .absolute()
            .cursor(CursorStyle::Arrow)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |viewer, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let origin = viewer.view.get().origin;
                    let at = event.position - origin;
                    let offset = f64::from(if vertical { at.y } else { at.x }.as_f32());
                    let slider = bar.slider_position();
                    let mut scroll = scroll;
                    if offset < slider || offset >= slider + bar.slider_size() {
                        let to = bar.position_for_click(offset).max(0.0) as f32;
                        if vertical {
                            scroll.1 = to;
                        } else {
                            scroll.0 = to;
                        }
                        viewer.scroll_to(scroll.0, scroll.1, cx);
                    }
                    viewer.drag = Some(Drag {
                        vertical,
                        from: event.position,
                        scroll,
                        bar,
                    });
                    cx.notify();
                }),
            );
        Some(if vertical {
            track
                .top_0()
                .right_0()
                .w(px(SCROLLBAR))
                .h(px(layout.client.1))
                .child(slider.left_0().w_full().top(at).h(long))
                .into_any_element()
        } else {
            track
                .bottom_0()
                .left_0()
                .h(px(SCROLLBAR))
                .w(px(layout.client.0))
                .child(slider.top_0().h_full().left(at).w(long))
                .into_any_element()
        })
    }

    fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        let moved = event.position - drag.from;
        let moved = if drag.vertical { moved.y } else { moved.x };
        let moved = drag.bar.distance_for_drag(moved.as_f32().into()) as f32;
        let (left, top) = drag.scroll;
        if drag.vertical {
            self.scroll_to(left, top + moved, cx);
        } else {
            self.scroll_to(left + moved, top, cx);
        }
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

/// Puts an image on the clipboard as a PNG file, once it is made one.
pub fn copy_picture(picture: &Picture, cx: &mut App) {
    let (picture, svg) = (picture.clone(), cx.svg_renderer());
    let png = cx
        .background_executor()
        .spawn(async move { picture.png(&svg) });
    cx.spawn(async move |cx| {
        if let Some(png) = png.await {
            let image = Image::from_bytes(ImageFormat::Png, png);
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
        }
    })
    .detach();
}

impl EventEmitter<ViewerEvent> for ImageViewer {}

impl Focusable for ImageViewer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ImageViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let mut content = Vec::new();
        if self.failed {
            content.push(self.render_message(&colors, cx));
        } else if let Some(layout) = self.layout() {
            self.sharpen(&layout, window.scale_factor(), cx);
            content.extend(self.render_image(&layout, &colors));
            content.extend(self.render_scrollbar(true, &layout, &colors, cx));
            content.extend(self.render_scrollbar(false, &layout, &colors, cx));
        }
        let ready = self.shown.is_some();
        let view = self.view.clone();
        let viewer = cx.weak_entity();
        div()
            .id("image-viewer")
            .debug_selector(|| "image-viewer".into())
            .key_context("imagePreview")
            .track_focus(&self.focus)
            // Before the mouse gives it the keyboard.
            .capture_any_mouse_down(cx.listener(|viewer, event: &MouseDownEvent, window, _| {
                viewer.click = (event.button == MouseButton::Left
                    && viewer.focus.is_focused(window))
                .then_some(event.modifiers.control);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|viewer, _, window, cx| window.focus(&viewer.focus, cx)),
            )
            .on_click(cx.listener(|viewer, _, _, cx| match viewer.click.take() {
                Some(true) => viewer.zoom_out(cx),
                Some(false) => viewer.zoom_in(cx),
                None => {}
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|viewer, event: &MouseDownEvent, window, cx| {
                    window.focus(&viewer.focus, cx);
                    if viewer.shown.is_some() {
                        cx.emit(ViewerEvent::Menu(event.position));
                    }
                }),
            )
            .on_scroll(cx.listener(|viewer, event: &ScrollEvent, _, cx| viewer.wheel(event, cx)))
            .on_key_down(cx.listener(Self::key_down))
            .when(self.drag.is_some(), |element| {
                element
                    .on_mouse_move(cx.listener(|viewer, event: &MouseMoveEvent, _, cx| {
                        viewer.dragged(event, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|viewer, _, _, cx| {
                            viewer.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|viewer, _, _, cx| {
                            viewer.drag = None;
                            cx.notify();
                        }),
                    )
            })
            // GPUI has no `zoom-in` and `zoom-out`.
            .when(ready, |element| element.cursor_pointer())
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgba(colors.editor_bg))
            .text_color(rgba(colors.editor_fg))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if view.replace(bounds).size != bounds.size {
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
