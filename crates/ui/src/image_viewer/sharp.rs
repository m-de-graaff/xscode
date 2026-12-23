//! The image made ready for the scale it shows at. GPUI draws an image of any size by mixing the
//! four pixels nearest to each point: pixels that `image-rendering: pixelated` keeps square would
//! blur, and an image made much smaller would flicker. So those are made here, in the
//! background, and a drawing is drawn at its scale. Only the part around what shows is made of an
//! image made larger.

use gpui::{DevicePixels, RenderImage, SvgRenderer};
use image::{Frame, RgbaImage};

use super::zoom::{PIXELATED, Pair};
use crate::pictures::{MAX_DRAWN, Picture};

/// The largest side a texture of the graphics card can have.
const MAX_TEXTURE: u32 = 16_384;
/// The most pixels that are made of an image, all its frames together.
const MAX_PIXELS: u64 = 32 * 1024 * 1024;
/// The most pixels a drawing is drawn with.
const MAX_DRAWING: f32 = 16.0 * 1024.0 * 1024.0;
/// Below this scale GPUI would skip pixels.
const SMALL: f32 = 0.5;

/// A part of an image, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    fn contains(&self, other: &Region) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.x + self.width >= other.x + other.width
            && self.y + self.height >= other.y + other.height
    }

    /// The pixels from `from` to `to`, with those a `part` of that further, of an image of this
    /// size.
    fn around(from: Pair, to: Pair, part: f32, size: (u32, u32)) -> Self {
        let (width, height) = ((to.0 - from.0) * part, (to.1 - from.1) * part);
        let start = |from: f32, more: f32| (from - more).floor().max(0.0) as u32;
        let end = |to: f32, more: f32, size: u32| ((to + more).ceil().max(0.0) as u32).min(size);
        let (x, y) = (start(from.0, width), start(from.1, height));
        Region {
            x,
            y,
            width: end(to.0, width, size.0).saturating_sub(x),
            height: end(to.1, height, size.1).saturating_sub(y),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum How {
    /// Each pixel a square of this many.
    Squares(u32),
    /// Made smaller, to this scale.
    Smaller(f32),
    /// Drawn at this scale.
    Drawn(f32),
}

/// What is to be made of an image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub how: How,
    /// What shows.
    pub shown: Region,
    /// What is made.
    pub made: Region,
}

impl Wanted {
    /// What an image needs at this scale, on a screen with so many pixels for one of the page,
    /// when the part from `from` to `to` of it shows. `None`: it is right as it is.
    pub fn new(picture: &Picture, scale: f32, density: f32, from: Pair, to: Pair) -> Option<Self> {
        let size = picture.image.size(0);
        let (width, height) = (size.width.0.max(0) as u32, size.height.0.max(0) as u32);
        let whole = Region {
            x: 0,
            y: 0,
            width,
            height,
        };
        let device = scale * density;
        if picture.is_drawing() {
            let (width, height) = (picture.width, picture.height);
            let most = (MAX_DRAWING / (width * height).max(1.0)).sqrt();
            let side = MAX_DRAWN / width.max(height).max(1.0);
            // What was drawn when it was read is twice as large as it is.
            return (!(1.0..=2.0).contains(&device)).then_some(Self {
                how: How::Drawn(device.min(most).min(side)),
                shown: whole,
                made: whole,
            });
        }
        if scale >= PIXELATED || (device > SMALL && width.max(height) > MAX_TEXTURE) {
            let shown = Region::around(from, to, 0.0, (width, height));
            return Some(Self {
                how: How::Squares((device.round() as u32).max(1)),
                shown,
                made: Region::around(from, to, 0.25, (width, height)),
            });
        }
        if device > SMALL {
            return None;
        }
        let (shown, made) = if width.max(height) as f32 * device > MAX_TEXTURE as f32 {
            let shown = Region::around(from, to, 0.0, (width, height));
            (shown, Region::around(from, to, 0.25, (width, height)))
        } else {
            (whole, whole)
        };
        Some(Self {
            how: How::Smaller(device),
            shown,
            made,
        })
    }

    /// Whether what was made has all of this part.
    pub fn covers(&self, shown: Option<Region>) -> bool {
        shown.is_none_or(|shown| self.made.contains(&shown))
    }

    /// Whether what was made for `self` is right for `other`.
    pub fn serves(&self, other: &Wanted) -> bool {
        self.how == other.how && self.made.contains(&other.shown)
    }
}

/// Makes it. `None` when that is too large, or fails.
pub fn make(picture: &Picture, wanted: &Wanted, svg: &SvgRenderer) -> Option<RenderImage> {
    let image = &picture.image;
    let make: &dyn Fn(&[u8], usize) -> RgbaImage = match &wanted.how {
        How::Drawn(scale) => {
            let factor = scale / gpui::SMOOTH_SVG_SCALE_FACTOR;
            let drawn = svg.render_single_frame(&picture.source, factor).ok()?;
            let size = drawn.size(0);
            let pixels = drawn.as_bytes(0)?.to_vec();
            let buffer = RgbaImage::from_raw(side(size.width), side(size.height), pixels)?;
            return Some(RenderImage::new(vec![Frame::new(buffer)]));
        }
        How::Squares(times) => &|pixels, width| squares(pixels, width, wanted.made, *times),
        How::Smaller(scale) => &|pixels, width| smaller(pixels, width, wanted.made, *scale),
    };
    let part = match wanted.how {
        How::Squares(times) => u64::from(times * times),
        _ => 1,
    };
    let pixels = u64::from(wanted.made.width) * u64::from(wanted.made.height) * part;
    if wanted.made.width == 0
        || wanted.made.height == 0
        || pixels * image.frame_count() as u64 > MAX_PIXELS && matches!(wanted.how, How::Squares(_))
    {
        return None;
    }
    let width = side(image.size(0).width) as usize;
    let frames: Option<Vec<Frame>> = (0..image.frame_count())
        .map(|frame| {
            let made = make(image.as_bytes(frame)?, width);
            Some(Frame::from_parts(made, 0, 0, image.delay(frame)))
        })
        .collect();
    Some(RenderImage::new(frames?))
}

/// An image that is too large for a texture, made as large as one can be. `None`: it is not.
pub fn for_a_texture(image: &RenderImage) -> Option<RenderImage> {
    let size = image.size(0);
    let (width, height) = (side(size.width), side(size.height));
    let largest = width.max(height);
    if largest <= MAX_TEXTURE {
        return None;
    }
    let scale = MAX_TEXTURE as f32 / largest as f32;
    let whole = Region {
        x: 0,
        y: 0,
        width,
        height,
    };
    let frames: Option<Vec<Frame>> = (0..image.frame_count())
        .map(|frame| {
            let made = smaller(image.as_bytes(frame)?, width as usize, whole, scale);
            Some(Frame::from_parts(made, 0, 0, image.delay(frame)))
        })
        .collect();
    Some(RenderImage::new(frames?))
}

fn side(side: DevicePixels) -> u32 {
    side.0.max(0) as u32
}

/// A part of an image with each pixel made a square.
fn squares(pixels: &[u8], width: usize, part: Region, times: u32) -> RgbaImage {
    let times = times as usize;
    let mut out =
        Vec::with_capacity(part.width as usize * part.height as usize * times * times * 4);
    for y in part.y..part.y + part.height {
        let start = (y as usize * width + part.x as usize) * 4;
        let row = out.len();
        for pixel in pixels[start..start + part.width as usize * 4]
            .as_chunks::<4>()
            .0
        {
            for _ in 0..times {
                out.extend_from_slice(pixel);
            }
        }
        let end = out.len();
        for _ in 1..times {
            out.extend_from_within(row..end);
        }
    }
    RgbaImage::from_raw(part.width * times as u32, part.height * times as u32, out)
        .unwrap_or_default()
}

/// An image made smaller: each pixel is what the pixels it stands for are together. A pixel that
/// is less opaque counts less.
fn smaller(pixels: &[u8], width: usize, part: Region, scale: f32) -> RgbaImage {
    let sized = |side: u32| ((side as f32 * scale).round() as u32).clamp(1, side.max(1));
    let (to_width, to_height) = (sized(part.width), sized(part.height));
    let range = |at: u32, to: u32, from: u32| {
        let start = u64::from(at) * u64::from(from) / u64::from(to);
        let end = u64::from(at + 1) * u64::from(from) / u64::from(to);
        start as usize..end.max(start + 1) as usize
    };
    RgbaImage::from_fn(to_width, to_height, |x, y| {
        let (mut colors, mut alpha, mut count) = ([0_u64; 3], 0_u64, 0_u64);
        for y in range(y, to_height, part.height) {
            let columns = range(x, to_width, part.width);
            let row = &pixels[(y * width + columns.start) * 4..(y * width + columns.end) * 4];
            for pixel in row.as_chunks::<4>().0 {
                let opaque = u64::from(pixel[3]);
                for (sum, color) in colors.iter_mut().zip(pixel) {
                    *sum += u64::from(*color) * opaque;
                }
                alpha += opaque;
                count += 1;
            }
        }
        let color = |sum: u64| (sum / alpha.max(1)) as u8;
        let [a, b, c] = colors.map(color);
        image::Rgba([a, b, c, (alpha / count.max(1)) as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::tests::picture;

    fn wanted(size: (u32, u32), scale: f32, from: Pair, to: Pair) -> Option<Wanted> {
        Wanted::new(&picture(size.0, size.1), scale, 1.0, from, to)
    }

    #[test]
    fn an_image_near_its_own_size_is_right_as_it_is() {
        for scale in [0.6, 1.0, 2.0] {
            assert_eq!(wanted((40, 20), scale, (0.0, 0.0), (40.0, 20.0)), None);
        }
    }

    #[test]
    fn pixels_are_made_squares_around_what_shows() {
        let of = |from, to| wanted((1000, 1000), 5.0, from, to).unwrap();
        let first = of((100.5, 0.0), (300.5, 200.0));
        assert_eq!(first.how, How::Squares(5));
        let region = |x, y, width, height| Region {
            x,
            y,
            width,
            height,
        };
        assert_eq!(first.shown, region(100, 0, 201, 200));
        assert_eq!(first.made, region(50, 0, 301, 250));
        // A little further it still serves, and further on not.
        assert!(first.serves(&of((140.0, 40.0), (340.0, 240.0))));
        assert!(!first.serves(&of((240.0, 0.0), (440.0, 200.0))));
    }

    #[test]
    fn an_image_too_large_for_a_texture_is_made_in_part() {
        let of = |scale| wanted((20_000, 10), scale, (0.0, 0.0), (800.0, 10.0)).unwrap();
        assert_eq!(of(1.0).how, How::Squares(1));
        assert_eq!(of(1.0).made.width, 1000);
        assert_eq!(of(0.1).how, How::Smaller(0.1));
    }

    #[test]
    fn a_pixel_becomes_a_square() {
        let pixels = [[1; 4], [2; 4], [3; 4], [4; 4]].concat();
        let part = Region {
            x: 1,
            y: 0,
            width: 1,
            height: 2,
        };
        let made = squares(&pixels, 2, part, 2);
        assert_eq!(made.dimensions(), (2, 4));
        let rows: Vec<u8> = made.pixels().map(|pixel| pixel.0[0]).collect();
        assert_eq!(rows, [2, 2, 2, 2, 4, 4, 4, 4]);
    }

    #[test]
    fn pixels_that_do_not_show_have_no_color_in_a_smaller_image() {
        let pixels = [[200, 100, 0, 255], [0, 0, 0, 0]].concat();
        let part = Region {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        };
        let made = smaller(&pixels, 2, part, 0.5);
        assert_eq!(made.dimensions(), (1, 1));
        assert_eq!(made.get_pixel(0, 0).0, [200, 100, 0, 127]);
    }

    #[test]
    fn a_smaller_image_too_large_for_a_texture_is_made_in_part() {
        let wanted = wanted((10, 40_000), 0.5, (0.0, 1000.0), (10.0, 3000.0)).unwrap();
        assert_eq!(wanted.how, How::Smaller(0.5));
        assert_eq!((wanted.made.y, wanted.made.height), (500, 3000));
    }
}
