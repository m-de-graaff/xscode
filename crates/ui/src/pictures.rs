//! Loading the images that the previews show: which file or page an image of a document is, from
//! `#toResourceUri` in VS Code 1.150.0's
//! `extensions/markdown-language-features/src/markdownEngine.ts` with the folders of
//! `src/util/resources.ts` (MIT, Copyright (c) Microsoft Corporation), and reading and decoding
//! it.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use backend::Backend;
use base64::Engine;
use futures::AsyncReadExt;
use gpui::http_client::{AsyncBody, Url};
use gpui::{App, Image, ImageFormat, RenderImage, SMOOTH_SVG_SCALE_FACTOR, SvgRenderer, Task};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use percent_encoding::percent_decode_str;

use crate::image_viewer::sharp;
use crate::links::scheme;
use crate::svg_links::without_outside_links;

/// The largest side GPUI draws an SVG with, in pixels: a larger one is made smaller.
pub const MAX_DRAWN: f32 = 8192.0;
/// The largest file that is read: 128 MiB.
const MAX_FILE: u64 = 128 * 1024 * 1024;

/// Where an image is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    File(PathBuf),
    /// An `https:` address.
    Web(String),
    /// A `data:` address.
    Data(String),
}

/// An image, decoded.
#[derive(Clone)]
pub struct Picture {
    pub image: Arc<RenderImage>,
    /// The image made smaller, when it is too large for the graphics card.
    small: Option<Arc<RenderImage>>,
    /// In pixels of the page.
    pub width: f32,
    pub height: f32,
    /// The file it was read from; a drawing is without its links to other files.
    pub source: Arc<Vec<u8>>,
    format: ImageFormat,
}

impl Picture {
    /// The image for the graphics card, all of it.
    pub fn shown(&self) -> &Arc<RenderImage> {
        self.small.as_ref().unwrap_or(&self.image)
    }

    /// Made of shapes, which can be drawn at any size.
    pub fn is_drawing(&self) -> bool {
        self.format == ImageFormat::Svg
    }

    /// `copyImage`: the image as a PNG file, for the clipboard. A PNG is copied as it is, and of
    /// a moving image the first frame.
    pub fn png(&self, svg: &SvgRenderer) -> Option<Vec<u8>> {
        if self.format == ImageFormat::Png {
            return Some(self.source.to_vec());
        }
        let own_size = self.is_drawing().then(|| {
            let factor = 1.0 / SMOOTH_SVG_SCALE_FACTOR;
            svg.render_single_frame(&self.source, factor)
        });
        let image = match own_size {
            Some(drawn) => drawn.ok()?,
            None => self.image.clone(),
        };
        let size = image.size(0);
        let mut pixels = image.as_bytes(0)?.to_vec();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            // GPUI's pixels have the blue first.
            pixel.swap(0, 2);
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(
                &pixels,
                size.width.0 as u32,
                size.height.0 as u32,
                ExtendedColorType::Rgba8,
            )
            .ok()?;
        Some(png)
    }
}

/// Where the image of a document is. `document` is the document's file and `root` the open
/// folder. `None`: it is not allowed, or nothing we know.
pub fn resolve(src: &str, document: Option<&Path>, root: Option<&Path>) -> Option<Source> {
    match scheme(src).as_deref() {
        // The content security policy of `strict`: `img-src 'self' https: data:`.
        Some("https") => return Some(Source::Web(src.to_owned())),
        Some("data") => return Some(Source::Data(src.to_owned())),
        Some("file") | None => {}
        Some(_) => return None,
    }
    let path = path_of(src, document, root)?;
    roots(document?, root)
        .is_some_and(|root| path.starts_with(root))
        .then_some(Source::File(path))
}

/// The file that an address in a document names: a `file:` address or a path, from the document
/// or, with a `/` at its start, from the open folder.
pub fn path_of(address: &str, document: Option<&Path>, root: Option<&Path>) -> Option<PathBuf> {
    let path = if scheme(address).is_some() {
        let path = decoded(address.split_once(':')?.1);
        // `/C:/a.png` is `C:/a.png`.
        let short = path.trim_start_matches('/');
        PathBuf::from(if short.get(1..2) == Some(":") {
            short.to_owned()
        } else {
            format!("/{short}")
        })
    } else {
        let path = decoded(address);
        let folder = document?.parent()?;
        match path.strip_prefix(['/', '\\']) {
            // From the open folder, if the document is in it.
            Some(rest) => root
                .filter(|root| folder.starts_with(root))
                .unwrap_or(folder)
                .join(rest.trim_start_matches(['/', '\\'])),
            None => folder.join(path),
        }
    };
    Some(normalized(&path))
}

/// `getMarkdownLocalResourceRoots`: the images of a document come from the open folder, or, for a
/// document outside of it, from the document's own folder.
fn roots<'a>(document: &'a Path, root: Option<&'a Path>) -> Option<&'a Path> {
    root.filter(|root| document.starts_with(root))
        .or_else(|| document.parent())
}

/// The path in an address, without its query and fragment.
fn decoded(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or(address);
    percent_decode_str(path).decode_utf8_lossy().into_owned()
}

/// The path without `.` and `..`.
fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// The kind of image these bytes are, as a browser looks at them.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, 0xff, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', b'8', ..] => ImageFormat::Gif,
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => ImageFormat::Webp,
        [b'B', b'M', ..] => ImageFormat::Bmp,
        [0, 0, 1, 0, ..] => ImageFormat::Ico,
        _ => {
            let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
            if !start.contains("<svg") {
                return None;
            }
            ImageFormat::Svg
        }
    })
}

/// The bytes of a `data:` address.
fn data_bytes(address: &str) -> Option<Vec<u8>> {
    let (kind, data) = address.get("data:".len()..)?.split_once(',')?;
    let data: Vec<u8> = percent_decode_str(data).collect();
    if !kind.to_ascii_lowercase().ends_with(";base64") {
        return Some(data);
    }
    let data: Vec<u8> = data
        .into_iter()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

/// An address of the web as it is asked for: what may not be in one is encoded.
fn web_address(address: &str) -> Option<String> {
    Url::parse(address).ok().map(String::from)
}

/// Reads and decodes an image, away from the window.
pub fn load(source: Source, backend: Arc<dyn Backend>, cx: &App) -> Task<Result<Picture, String>> {
    let client = cx.http_client();
    let svg = cx.svg_renderer();
    cx.background_executor().spawn(async move {
        let bytes = match source {
            Source::File(path) => {
                let file = backend.stat(&path).await;
                let file = file.map_err(|error| error.to_string())?;
                if file.is_folder || file.size > MAX_FILE {
                    return Err("Not a file, or too large a file".into());
                }
                let content = backend.read(&path).await;
                content.map_err(|error| error.to_string())?.bytes
            }
            Source::Data(address) => data_bytes(&address).ok_or("Not a data: address")?,
            Source::Web(address) => {
                let address = web_address(&address).ok_or("Not an address")?;
                let mut response = client
                    .get(&address, AsyncBody::empty(), true)
                    .await
                    .map_err(|error| error.to_string())?;
                if !response.status().is_success() {
                    return Err(response.status().to_string());
                }
                let mut bytes = Vec::new();
                response
                    .body_mut()
                    .read_to_end(&mut bytes)
                    .await
                    .map_err(|error| error.to_string())?;
                bytes
            }
        };
        let mut picture = decode(bytes, svg)?;
        picture.small = sharp::for_a_texture(&picture.image).map(Arc::new);
        Ok(picture)
    })
}

/// The size that a drawing says it has.
fn drawing_size(bytes: &[u8]) -> Option<(f32, f32)> {
    let size = usvg::Tree::from_data(bytes, &usvg::Options::default())
        .ok()?
        .size();
    Some((size.width(), size.height()))
}

/// Decodes the bytes of an image file.
pub fn decode(bytes: Vec<u8>, svg: SvgRenderer) -> Result<Picture, String> {
    let format = format_of(&bytes).ok_or("Not an image")?;
    let bytes = if format == ImageFormat::Svg {
        without_outside_links(bytes)?
    } else {
        bytes
    };
    let source = Arc::new(bytes.clone());
    let image = Image::from_bytes(format, bytes)
        .to_image_data(svg)
        .map_err(|error| error.to_string())?;
    // A drawing is made larger than it is, to be sharp.
    let scale = if format == ImageFormat::Svg {
        SMOOTH_SVG_SCALE_FACTOR
    } else {
        1.0
    };
    let size = image.size(0);
    let mut own = (size.width.0 as f32 / scale, size.height.0 as f32 / scale);
    if format == ImageFormat::Svg && size.width.max(size.height).0 as f32 >= MAX_DRAWN {
        // It can be larger than it was drawn.
        own = drawing_size(&source).unwrap_or(own);
    }
    Ok(Picture {
        image,
        small: None,
        width: own.0,
        height: own.1,
        source,
        format,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A picture of 1 by 1 pixel.
    pub(crate) const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk\
                                  +M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    pub(crate) fn dot() -> Vec<u8> {
        base64::engine::general_purpose::STANDARD
            .decode(DOT)
            .unwrap()
    }

    /// An image of this size, which is no file.
    pub(crate) fn picture(width: u32, height: u32) -> Picture {
        let frame = image::Frame::new(image::RgbaImage::new(width, height));
        Picture {
            image: Arc::new(RenderImage::new(vec![frame])),
            small: None,
            width: width as f32,
            height: height as f32,
            source: Arc::default(),
            format: ImageFormat::Bmp,
        }
    }

    fn at(src: &str) -> Option<Source> {
        let document = Path::new(r"C:\work\docs\readme.md");
        resolve(src, Some(document), Some(Path::new(r"C:\work")))
    }

    fn file(path: &str) -> Option<Source> {
        Some(Source::File(path.into()))
    }

    #[test]
    fn a_path_is_from_the_document_or_from_the_folder() {
        assert_eq!(at("a.png"), file(r"C:\work\docs\a.png"));
        assert_eq!(
            at("./b/a%20b.png?raw=true#x"),
            file(r"C:\work\docs\b\a b.png")
        );
        assert_eq!(at("../a.png"), file(r"C:\work\a.png"));
        assert_eq!(at("/img/a.png"), file(r"C:\work\img\a.png"));
        assert_eq!(at("file:///C:/work/a.png"), file(r"C:\work\a.png"));
    }

    #[test]
    fn only_the_open_folder_and_safe_addresses_are_allowed() {
        assert_eq!(at("../../a.png"), None);
        assert_eq!(at("file:///C:/other/a.png"), None);
        assert_eq!(at("http://example.com/a.png"), None);
        assert_eq!(at("vscode:a"), None);
        let web = "https://example.com/a.png?b#c";
        assert_eq!(at(web), Some(Source::Web(web.into())));
    }

    /// `resources.test.ts`: "Uses the document directory outside a workspace".
    #[test]
    fn uses_the_document_directory_outside_a_workspace() {
        let document = Path::new(r"C:\outside\docs\readme.md");
        let at = |src: &str| resolve(src, Some(document), Some(Path::new(r"C:\work")));
        assert_eq!(at("a.png"), file(r"C:\outside\docs\a.png"));
        assert_eq!(at("/a.png"), file(r"C:\outside\docs\a.png"));
        assert_eq!(at("../a.png"), None);
        assert_eq!(at("file:///C:/work/a.png"), None);
        // A document that is not saved has no folder.
        assert_eq!(resolve("a.png", None, None), None);
    }

    #[test]
    fn data_is_base64_or_text() {
        assert_eq!(
            data_bytes(&format!("data:image/png;base64,{DOT}")),
            Some(dot())
        );
        let svg = data_bytes("data:image/svg+xml,%3Csvg%3E").unwrap();
        assert_eq!(svg, b"<svg>");
        assert_eq!(format_of(&svg), Some(ImageFormat::Svg));
        assert_eq!(format_of(&dot()), Some(ImageFormat::Png));
        assert_eq!(format_of(b"text"), None);
    }

    /// `usvg` would read the file, also one on another computer.
    #[gpui::test]
    fn a_drawing_reads_no_other_file(cx: &mut gpui::TestAppContext) {
        let folder = tempfile::tempdir().unwrap();
        let red = folder.path().join("red.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
            .save(&red)
            .unwrap();
        let renderer = cx.update(|cx| cx.svg_renderer());
        let drawn = |href: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><image width="4" height="4" href="{href}"/></svg>"#
            );
            let picture = decode(svg.into_bytes(), renderer.clone()).unwrap();
            let pixels = picture.image.as_bytes(0).unwrap();
            pixels.iter().any(|byte| *byte != 0)
        };
        assert!(!drawn(&red.to_string_lossy()));
        // What is in the drawing itself still shows.
        let bytes = std::fs::read(&red).unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        assert!(drawn(&format!("data:image/png;base64,{data}")));
    }

    #[gpui::test]
    fn a_large_drawing_has_its_own_size(cx: &mut gpui::TestAppContext) {
        let renderer = cx.update(|cx| cx.svg_renderer());
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="10000"/>"#;
        let picture = decode(svg.into(), renderer).unwrap();
        assert_eq!((picture.width, picture.height), (800.0, 10_000.0));
    }

    /// A texture of the graphics card has at most 16384 pixels a side.
    #[gpui::test]
    async fn an_image_too_large_for_a_texture_shows_smaller(cx: &mut gpui::TestAppContext) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("long.bmp");
        std::fs::write(&path, crate::image_viewer::tests::bitmap(20, 20_000)).unwrap();
        let picture = cx
            .update(|cx| load(Source::File(path), Arc::new(backend::LocalBackend), cx))
            .await
            .unwrap();
        assert_eq!((picture.width, picture.height), (20.0, 20_000.0));
        assert_eq!(picture.shown().size(0).height.0, 16_384);
        // The copy is of the image itself.
        assert_eq!(picture.image.size(0).height.0, 20_000);
    }

    #[test]
    fn an_address_of_the_web_is_encoded_as_a_browser_does() {
        assert_eq!(
            web_address("https://example.com/Screen Shot é.png?a b").as_deref(),
            Some("https://example.com/Screen%20Shot%20%C3%A9.png?a%20b")
        );
        assert_eq!(web_address("https://"), None);
    }
}
