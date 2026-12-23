//! How large an image shows and which part of it: `#applyScale` and the zoom levels of VS Code
//! 1.150.0's `src/vs/workbench/contrib/mediaPreview/browser/imageViewer.ts`, and what a browser
//! does for `overflow: auto` (MIT, Copyright (c) Microsoft Corporation).

use state::PaneState;

/// The space that stays around an image that is made smaller to fit.
const FIT_MARGIN: f32 = 10.0;
/// `::-webkit-scrollbar`
pub const SCROLLBAR: f32 = 10.0;

const MIN_SCALE: f32 = 0.1;
const MAX_SCALE: f32 = 20.0;
const ZOOM_LEVELS: [f32; 18] = [
    0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.5, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0,
];
/// `PIXELATION_THRESHOLD`: from here the pixels of the image show as squares.
pub const PIXELATED: f32 = 3.0;
/// What a turn of the wheel changes the scale by.
const WHEEL_FACTOR: f32 = 0.075;

/// A width and a height, or a place from the left and the top.
pub type Pair = (f32, f32);

/// `getNextZoomLevel`
pub fn next_level(scale: f32) -> f32 {
    let next = ZOOM_LEVELS.into_iter().find(|level| *level > scale);
    next.unwrap_or(MAX_SCALE)
}

/// `getPreviousZoomLevel`
pub fn previous_level(scale: f32) -> f32 {
    let previous = ZOOM_LEVELS.into_iter().rfind(|level| *level < scale);
    previous.unwrap_or(MIN_SCALE)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Scale {
    /// All of the image, made smaller when it has to be.
    #[default]
    Fit,
    /// So many pixels of the page for one of the image.
    By(f32),
}

impl Scale {
    /// `getImageZoomLabel`
    pub fn label(self) -> String {
        match self {
            Scale::Fit => "Whole Image".into(),
            Scale::By(scale) => format!("{}%", (scale * 100.0).round()),
        }
    }
}

/// `IImageViewerViewState`: how large the image is, and how far it is scrolled.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Zoom {
    pub scale: Scale,
    pub left: f32,
    pub top: f32,
}

/// Where an image is in the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The scale as a number: `#getNumericScale`.
    pub scale: f32,
    /// The size the image shows at.
    pub size: Pair,
    /// Its top left corner in the viewer.
    pub origin: Pair,
    /// How far it is scrolled: `scrollLeft` and `scrollTop`.
    pub scroll: Pair,
    /// The part of the viewer beside the scrollbars.
    pub client: Pair,
    /// What can be scrolled through: `scrollWidth` and `scrollHeight`.
    pub content: Pair,
}

impl From<Zoom> for PaneState {
    fn from(zoom: Zoom) -> Self {
        PaneState::Image {
            scale: match zoom.scale {
                Scale::Fit => None,
                Scale::By(scale) => Some(scale),
            },
            left: zoom.left,
            top: zoom.top,
        }
    }
}

impl Zoom {
    /// As it was kept. The scale can be anything there.
    pub fn kept(scale: Option<f32>, left: f32, top: f32) -> Self {
        Self {
            scale: scale.map_or(Scale::Fit, |scale| {
                Scale::By(scale.clamp(MIN_SCALE, MAX_SCALE))
            }),
            left,
            top,
        }
    }

    /// The place of an image of this size in a viewer of this size.
    pub fn layout(&self, view: Pair, image: Pair) -> Layout {
        let scale = match self.scale {
            Scale::Fit => fit(view, image),
            Scale::By(scale) => scale,
        };
        let size = (image.0 * scale, image.1 * scale);
        let mut client = view;
        if self.scale != Scale::Fit {
            // A scrollbar takes space, which can make the other one needed.
            let vertical = size.1 > view.1;
            if vertical {
                client.0 -= SCROLLBAR;
            }
            if size.0 > client.0 {
                client.1 -= SCROLLBAR;
                if !vertical && size.1 > client.1 {
                    client.0 -= SCROLLBAR;
                }
            }
        }
        let client = (client.0.max(0.0), client.1.max(0.0));
        let content = (size.0.max(client.0), size.1.max(client.1));
        let left = self.left.clamp(0.0, content.0 - client.0);
        let top = self.top.clamp(0.0, content.1 - client.1);
        Layout {
            scale,
            size,
            origin: (
                (content.0 - size.0) / 2.0 - left,
                (content.1 - size.1) / 2.0 - top,
            ),
            scroll: (left, top),
            client,
            content,
        }
    }

    /// `#applyScale`: what is in the middle of the viewer stays there.
    pub fn set(&mut self, scale: Scale, view: Pair, image: Pair) {
        let before = self.layout(view, image);
        let middle = |scroll: f32, client: f32, content: f32| {
            if content > 0.0 {
                (scroll + client / 2.0) / content
            } else {
                0.5
            }
        };
        let x = middle(before.scroll.0, before.client.0, before.content.0);
        let y = middle(before.scroll.1, before.client.1, before.content.1);
        *self = match scale {
            Scale::Fit => Self::default(),
            Scale::By(scale) => Self {
                scale: Scale::By(scale.clamp(MIN_SCALE, MAX_SCALE)),
                ..Self::default()
            },
        };
        if self.scale != Scale::Fit {
            let after = self.layout(view, image);
            self.scroll_to(
                after.content.0 * x - after.client.0 / 2.0,
                after.content.1 * y - after.client.1 / 2.0,
                &after,
            );
        }
    }

    /// Scrolls to this place, or as near as it can.
    pub fn scroll_to(&mut self, left: f32, top: f32, layout: &Layout) {
        self.left = left.clamp(0.0, layout.content.0 - layout.client.0);
        self.top = top.clamp(0.0, layout.content.1 - layout.client.1);
    }
}

/// The scale after the wheel turned with Ctrl down, `up` or down.
pub fn wheel(scale: f32, up: bool) -> f32 {
    let delta = if up { -1.0 } else { 1.0 };
    scale * (1.0 - delta * WHEEL_FACTOR)
}

/// How much an image is made smaller to fit in the viewer; never larger.
fn fit(view: Pair, image: Pair) -> f32 {
    let part = |view: f32, image: f32| (view - 2.0 * FIT_MARGIN).max(0.0) / image.max(1.0);
    part(view.0, image.0).min(part(view.1, image.1)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `imageViewer.test.ts`: "steps through the predefined zoom levels".
    #[test]
    fn steps_through_the_predefined_zoom_levels() {
        let scales = [0.05, 0.1, 0.95, 1.0, 2.5, 20.0, 25.0];
        assert_eq!(
            scales.map(next_level),
            [0.1, 0.2, 1.0, 1.5, 3.0, 20.0, 20.0]
        );
        assert_eq!(
            scales.map(previous_level),
            [0.1, 0.1, 0.9, 0.9, 2.0, 15.0, 20.0]
        );
    }

    #[test]
    fn an_image_is_made_smaller_to_fit_and_never_larger() {
        assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
        assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
        assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
        assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
    }

    #[test]
    fn a_scrollbar_can_make_the_other_one_needed() {
        let at = |scale| Zoom {
            scale: Scale::By(scale),
            ..Zoom::default()
        };
        // Both fit.
        let layout = at(1.0).layout((100.0, 100.0), (100.0, 100.0));
        assert_eq!(layout.client, (100.0, 100.0));
        // Too high alone: it still fits beside the scrollbar.
        let layout = at(1.0).layout((100.0, 100.0), (90.0, 120.0));
        assert_eq!(layout.client, (90.0, 100.0));
        // Too high, and then too wide; and the other way round.
        let layout = at(1.0).layout((100.0, 100.0), (95.0, 120.0));
        assert_eq!(layout.client, (90.0, 90.0));
        let layout = at(1.0).layout((100.0, 100.0), (120.0, 95.0));
        assert_eq!(layout.client, (90.0, 90.0));
    }

    #[test]
    fn what_is_in_the_middle_stays_there() {
        let (view, image) = ((400.0, 300.0), (1000.0, 1000.0));
        let mut zoom = Zoom::default();
        zoom.set(Scale::By(1.0), view, image);
        let layout = zoom.layout(view, image);
        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
        // Another place: at a quarter of the image.
        zoom.scroll_to(250.0 - 195.0, 250.0 - 145.0, &layout);
        zoom.set(Scale::By(2.0), view, image);
        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
        // Never past an edge.
        zoom.set(Scale::By(0.4), view, image);
        assert_eq!(zoom.left, 0.0);
        zoom.set(Scale::By(25.0), view, image);
        assert_eq!(zoom.scale, Scale::By(20.0));
        zoom.set(Scale::Fit, view, image);
        assert_eq!(zoom, Zoom::default());
    }

    #[test]
    fn the_wheel_changes_the_scale_a_little() {
        assert!((wheel(1.0, true) - 1.075).abs() < 1e-6);
        assert!((wheel(1.0, false) - 0.925).abs() < 1e-6);
    }

    #[test]
    fn scales_have_a_label() {
        assert_eq!(Scale::Fit.label(), "Whole Image");
        assert_eq!(Scale::By(1.5).label(), "150%");
        assert_eq!(Scale::By(1.075).label(), "108%");
    }
}
