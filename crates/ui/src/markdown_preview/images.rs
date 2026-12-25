//! The images of the preview: they are loaded when the document is, take no space until they are
//! there, and get the size that `width`, `height` and `max-width: 100%` give them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, ObjectFit, SharedString, Task, div, img,
    prelude::*, px, rgba, svg,
};
use markdown::{Block, BlockKind, Image, Inline, Length};
use theme::ThemeKind;

use super::blocks::Painter;
use super::text::Face;
use super::{MarkdownPreview, MenuImage, Piece, PreviewEvent};
use crate::active_theme;
use crate::icons;
use crate::pictures::{self, Picture, Source};

/// The side of the picture for an image that cannot be shown.
const BROKEN_ICON: f32 = 16.0;

/// An image of the document.
pub(super) enum Load {
    Loading(#[expect(dead_code, reason = "dropping it stops the loading")] Task<()>),
    Ready(Picture),
    Failed,
}

/// The images, and where the document is that they are in.
#[derive(Default)]
pub(super) struct Images {
    document: Option<PathBuf>,
    root: Option<PathBuf>,
    /// The theme is dark: which image of a `<picture>` shows.
    dark: bool,
    loads: HashMap<Source, Load>,
    /// Files that changed, read again while the image as it was still shows.
    again: HashMap<Source, Task<()>>,
}

impl Images {
    /// The address of the image that shows in this theme.
    fn source(&self, image: &Image) -> Option<Source> {
        let other = if self.dark { &image.dark } else { &image.light };
        let src = other.as_ref().unwrap_or(&image.src);
        pictures::resolve(src, self.document.as_deref(), self.root.as_deref())
    }

    fn load(&self, image: &Image) -> &Load {
        self.source(image)
            .and_then(|source| self.loads.get(&source))
            .unwrap_or(&Load::Failed)
    }
}

/// The images in these blocks.
fn each_image<'a>(blocks: &'a [Block], act: &mut dyn FnMut(&'a Image)) {
    for block in blocks {
        match &block.kind {
            BlockKind::Heading(_, inlines)
            | BlockKind::Paragraph(inlines)
            | BlockKind::Text(inlines) => {
                for inline in inlines {
                    if let Inline::Image(image) = inline {
                        act(image);
                    }
                }
            }
            BlockKind::Quote(blocks) => each_image(blocks, act),
            BlockKind::List(list) => {
                for item in &list.items {
                    each_image(&item.blocks, act);
                }
            }
            BlockKind::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    each_image(&cell.blocks, act);
                }
            }
            BlockKind::Details(details) => {
                each_image(&details.summary, act);
                each_image(&details.blocks, act);
            }
            BlockKind::Code { .. } | BlockKind::Rule | BlockKind::Error { .. } => {}
        }
    }
}

/// The width and height an image shows at: its own size, unless `width` or `height` say
/// otherwise, and never wider than `max`.
pub(super) fn shown_size(image: &Image, own: (f32, f32), max: f32) -> (f32, f32) {
    let ratio = if own.0 > 0.0 { own.1 / own.0 } else { 0.0 };
    let width = image.width.map(|width| match width {
        Length::Pixels(width) => width,
        Length::Part(part) => max * part,
    });
    // A part of a height that is not known is no height.
    let height = match image.height {
        Some(Length::Pixels(height)) => Some(height),
        _ => None,
    };
    let width = width
        .or_else(|| height.filter(|_| ratio > 0.0).map(|height| height / ratio))
        .unwrap_or(own.0)
        .min(max);
    (width, height.unwrap_or(width * ratio))
}

impl MarkdownPreview {
    /// Where the document is: its images are beside it, or in the open folder.
    pub fn set_document(
        &mut self,
        document: Option<PathBuf>,
        root: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if (&self.images.document, &self.images.root) != (&document, &root) {
            self.images.document = document;
            self.images.root = root;
            self.load_images(cx);
        }
    }

    /// The theme can have changed, and with it the images of a `<picture>`.
    pub(super) fn check_theme(&mut self, cx: &mut Context<Self>) {
        let kind = active_theme::active(cx).kind;
        let dark = matches!(kind, ThemeKind::Dark | ThemeKind::HighContrastDark);
        if self.images.dark != dark {
            self.images.dark = dark;
            self.load_images(cx);
        }
    }

    /// Loads the images that are new, and forgets those that are gone.
    pub(super) fn load_images(&mut self, cx: &mut Context<Self>) {
        let mut wanted = HashSet::new();
        each_image(&self.blocks, &mut |image| {
            wanted.extend(self.images.source(image));
        });
        let gone: Vec<Source> = self
            .images
            .loads
            .keys()
            .filter(|source| !wanted.contains(*source))
            .cloned()
            .collect();
        for source in gone {
            self.forget_image(&source, cx);
        }
        for source in wanted {
            if !self.images.loads.contains_key(&source) {
                self.load_image(source, cx);
            }
        }
    }

    fn load_image(&mut self, source: Source, cx: &mut Context<Self>) {
        let picture = pictures::load(source.clone(), self.backend.clone(), cx);
        let of = source.clone();
        let task = cx.spawn(async move |preview, cx| {
            let picture = picture.await;
            let _ = preview.update(cx, |preview, cx| {
                let load = match picture {
                    Ok(picture) => Load::Ready(picture),
                    Err(_) => Load::Failed,
                };
                preview.images.loads.insert(of.clone(), load);
                preview.measure_image(&of, cx);
            });
        });
        self.images.loads.insert(source, Load::Loading(task));
    }

    /// Another program changed a file: an image of it loads again.
    pub fn file_changed(&mut self, path: &Path, cx: &mut Context<Self>) {
        let source = Source::File(path.to_owned());
        if self.images.loads.contains_key(&source) {
            self.load_again(source, cx);
        }
    }

    /// All images load again, those of the web too.
    pub fn reload_images(&mut self, cx: &mut Context<Self>) {
        let sources: Vec<Source> = self.images.loads.keys().cloned().collect();
        for source in sources {
            self.load_again(source, cx);
        }
    }

    fn load_again(&mut self, source: Source, cx: &mut Context<Self>) {
        let picture = pictures::load(source.clone(), self.backend.clone(), cx);
        let of = source.clone();
        let task = cx.spawn(async move |preview, cx| {
            let picture = picture.await;
            // Fails only when the preview is gone.
            let _ = preview.update(cx, |preview, cx| {
                preview.images.again.remove(&of);
                preview.forget_image(&of, cx);
                let load = picture.map_or(Load::Failed, Load::Ready);
                preview.images.loads.insert(of.clone(), load);
                preview.measure_image(&of, cx);
            });
        });
        self.images.again.insert(source, task);
    }

    /// Lays the pieces with this image out again.
    fn measure_image(&mut self, source: &Source, cx: &mut Context<Self>) {
        self.columns.borrow_mut().clear();
        self.forget_parts();
        for (index, piece) in self.pieces.iter().enumerate() {
            let blocks = match *piece {
                Piece::Block(block) => std::slice::from_ref(&self.blocks[block]),
                Piece::Item(block, item) => match &self.blocks[block].kind {
                    BlockKind::List(list) => list.items[item].blocks.as_slice(),
                    _ => continue,
                },
                Piece::End => continue,
            };
            let mut found = false;
            each_image(blocks, &mut |image| {
                found |= self.images.source(image).as_ref() == Some(source);
            });
            if found {
                self.list.remeasure_items(index..index + 1);
            }
        }
        cx.notify();
    }

    fn forget_image(&mut self, source: &Source, cx: &mut Context<Self>) {
        if let Some(Load::Ready(picture)) = self.images.loads.remove(source) {
            // Out of the memory of the graphics card, once this frame is drawn.
            cx.defer(move |cx| cx.drop_image(picture.shown().clone(), None));
        }
    }

    /// Forgets all images: the preview is closed.
    pub(super) fn forget_images(&mut self, cx: &mut gpui::App) {
        for (_, load) in self.images.loads.drain() {
            if let Load::Ready(picture) = load {
                cx.defer(move |cx| cx.drop_image(picture.shown().clone(), None));
            }
        }
    }
}

impl Painter<'_, '_> {
    /// An image, in a line of text that has this much space.
    pub(super) fn image(&mut self, image: &Image, face: Face, max: f32) -> AnyElement {
        let name: SharedString = image.src.clone().into();
        let menu = match self.view.images.load(image) {
            Load::Ready(picture) => Some(MenuImage {
                src: image.src.clone(),
                picture: picture.clone(),
            }),
            _ => None,
        };
        let menu = menu.map(|image| {
            self.cx
                .listener(move |preview, event: &MouseDownEvent, window, cx| {
                    window.focus(&preview.focus, cx);
                    cx.emit(PreviewEvent::ImageMenu(image.clone(), event.position));
                })
        });
        let element = match self.view.images.load(image) {
            Load::Ready(picture) => {
                let (width, height) = shown_size(image, (picture.width, picture.height), max);
                let id = self.next_text();
                img(picture.shown().clone())
                    // The frames of a moving image are counted by it.
                    .id(super::text::element_id("image", id))
                    .object_fit(ObjectFit::Fill)
                    .w(px(width))
                    .h(px(height))
                    .into_any_element()
            }
            // The space that is asked for, and nothing else, until it is there.
            Load::Loading(_) => {
                let (width, height) = shown_size(image, (0.0, 0.0), max);
                div().w(px(width)).h(px(height)).into_any_element()
            }
            Load::Failed => div()
                .debug_selector({
                    let name = name.clone();
                    move || format!("markdown-broken-{name}")
                })
                .flex()
                .flex_row()
                .items_center()
                .child(
                    svg()
                        .flex_none()
                        .data(icons::IMAGE_OFF.as_bytes())
                        .size(px(BROKEN_ICON))
                        .text_color(rgba(self.colors.editor_fg)),
                )
                .child(
                    div()
                        .min_w_0()
                        .font(self.fonts.body.clone())
                        .child(image.alt.clone()),
                )
                .into_any_element(),
        };
        div()
            .debug_selector(move || format!("markdown-image-{name}"))
            .flex_none()
            .max_w_full()
            .when_some(menu, |element, menu| {
                element.on_mouse_down(MouseButton::Right, menu)
            })
            // It stands on the line that the letters stand on.
            .mb(px(
                (face.line_height - face.size * 1.33) / 2.0 + face.size * 0.25
            ))
            .child(element)
            .into_any_element()
    }

    /// How wide an image wants to be. It can always be less.
    pub(super) fn image_width(&self, image: &Image) -> f32 {
        let own = match self.view.images.load(image) {
            Load::Ready(picture) => (picture.width, picture.height),
            Load::Loading(_) => (0.0, 0.0),
            Load::Failed => (BROKEN_ICON, BROKEN_ICON),
        };
        match image.width {
            Some(Length::Part(_)) => own.0,
            _ => shown_size(image, own, f32::MAX).0,
        }
    }
}
