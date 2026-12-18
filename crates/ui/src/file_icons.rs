//! The file icon theme in use: the one `workbench.iconTheme` names, from the themes built into the
//! app (XSCode's Lucide icons, vscode-icons) or from the `.vsix` files and extension folders in the
//! `extensions` folder next to `User`, as `active_theme.rs` finds color themes. Draws the icon of
//! a file or folder as VS Code's `.monaco-icon-label::before` does: 16 by 16 pixels.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, DevicePixels, Global, Image, ImageFormat, ImageSource, IntoElement, RenderImage, Styled,
    SvgSize, Window, img, px, size,
};
use theme::{
    DEFAULT_ICON_THEME, FileIconTheme, IconId, IconImage, IconThemeEntry, Item, ItemKind,
    built_in_icon_themes, extension_icon_themes, find_icon_theme,
};

use crate::active_theme;

/// The size of a file icon, in pixels.
pub const ICON_SIZE: f32 = 16.0;

/// A loaded icon theme, and the images drawn from it so far.
pub struct Icons {
    /// What `workbench.iconTheme` names it by; `None` for no icons.
    pub settings_id: Option<String>,
    /// The theme and where its images are.
    theme: Option<(IconThemeEntry, FileIconTheme)>,
    /// Each image at each size in device pixels; `None` when it cannot be read or drawn.
    images: RefCell<HashMap<(IconId, i32), Drawn>>,
}

/// An image drawn at a size, or `None` when it cannot be read or drawn.
type Drawn = Option<Arc<RenderImage>>;

impl Icons {
    fn none() -> Icons {
        Icons {
            settings_id: None,
            theme: None,
            images: RefCell::new(HashMap::new()),
        }
    }

    fn new(entry: IconThemeEntry, theme: FileIconTheme) -> Icons {
        Icons {
            settings_id: Some(entry.settings_id.clone()),
            theme: Some((entry, theme)),
            images: RefCell::new(HashMap::new()),
        }
    }

    /// VS Code's `hasFileIcons`: without them, files get no icon and no room for one.
    pub fn has_file_icons(&self) -> bool {
        self.theme.as_ref().is_some_and(|(_, t)| t.has_file_icons)
    }

    /// VS Code's `hasFolderIcons`.
    pub fn has_folder_icons(&self) -> bool {
        self.theme.as_ref().is_some_and(|(_, t)| t.has_folder_icons)
    }

    /// VS Code's `hidesExplorerArrows`.
    pub fn hides_explorer_arrows(&self) -> bool {
        self.theme
            .as_ref()
            .is_some_and(|(_, t)| t.hides_explorer_arrows)
    }

    /// The image of an icon at a size in device pixels.
    fn image(&self, icon: IconId, pixels: i32, cx: &App) -> Option<Arc<RenderImage>> {
        let (entry, theme) = self.theme.as_ref()?;
        if let Some(image) = self.images.borrow().get(&(icon, pixels)) {
            return image.clone();
        }
        let image = match theme.image(icon) {
            IconImage::File(path) => draw(entry, path, pixels, cx),
            // Icon fonts are not drawn yet.
            IconImage::Font { .. } => None,
        };
        self.images
            .borrow_mut()
            .insert((icon, pixels), image.clone());
        image
    }
}

/// An image file of a theme, drawn at a size: an SVG is drawn at that size, any other image is
/// decoded and scaled when it is drawn.
fn draw(entry: &IconThemeEntry, path: &str, pixels: i32, cx: &App) -> Option<Arc<RenderImage>> {
    let bytes = entry.read(path).ok()?;
    let extension = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if extension == "svg" {
        let renderer = cx.svg_renderer();
        let svg = renderer.parse_svg(&bytes).ok()?;
        let device = size(DevicePixels(pixels), DevicePixels(pixels));
        return renderer
            .render_parsed(&svg, SvgSize::ExactSize(device))
            .ok();
    }
    let format = match extension.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::Webp,
        "bmp" => ImageFormat::Bmp,
        "ico" => ImageFormat::Ico,
        _ => return None,
    };
    Image::from_bytes(format, bytes)
        .to_image_data(cx.svg_renderer())
        .ok()
}

struct ActiveIcons(Rc<Icons>);

impl Global for ActiveIcons {}

thread_local! {
    /// The default theme, loaded when first used.
    static DEFAULT: Rc<Icons> = Rc::new(default_icons());
}

fn default_icons() -> Icons {
    let themes = built_in_icon_themes();
    let entry = find_icon_theme(&themes, DEFAULT_ICON_THEME).cloned();
    match entry.map(|entry| entry.load().map(|theme| (entry, theme))) {
        Some(Ok((entry, theme))) => Icons::new(entry, theme),
        _ => Icons::none(),
    }
}

/// The icon theme in use: the default one until another is set.
pub fn active(cx: &App) -> Rc<Icons> {
    match cx.try_global::<ActiveIcons>() {
        Some(icons) => icons.0.clone(),
        None => DEFAULT.with(Rc::clone),
    }
}

/// Uses the icon theme `workbench.iconTheme` names, from the built-in themes and those in
/// `extensions`; `None` turns file icons off. A theme that is not there is the default one, as
/// VS Code falls back to its default. The error is for the user: the theme in use stays then.
pub fn use_icon_theme(
    setting: Option<&str>,
    extensions: Option<&Path>,
    cx: &mut App,
) -> Result<(), String> {
    let current = active(cx);
    let Some(setting) = setting else {
        if current.settings_id.is_some() {
            cx.set_global(ActiveIcons(Rc::new(Icons::none())));
            cx.refresh_windows();
        }
        return Ok(());
    };
    if current.settings_id.as_deref() == Some(setting) {
        return Ok(());
    }
    let mut themes = built_in_icon_themes();
    if let Some(folder) = extensions {
        themes.extend(extension_icon_themes(folder));
    }
    let entry =
        find_icon_theme(&themes, setting).or_else(|| find_icon_theme(&themes, DEFAULT_ICON_THEME));
    let Some(entry) = entry.cloned() else {
        return Ok(());
    };
    if current.settings_id.as_deref() == Some(entry.settings_id.as_str()) {
        return Ok(());
    }
    let theme = entry
        .load()
        .map_err(|error| format!("Could not load the icon theme '{}': {error}", entry.label))?;
    cx.set_global(ActiveIcons(Rc::new(Icons::new(entry, theme))));
    cx.refresh_windows();
    Ok(())
}

/// The icon theme's description of a file or folder: its name, the folder it is in, and for a
/// file its language, from its name and first line, as VS Code's `getIconClasses` has them.
pub fn describe<'a>(
    path: &'a Path,
    kind: ItemKind,
    expanded: bool,
    language_id: Option<&'a str>,
) -> Item<'a> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let parent = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str());
    Item {
        kind,
        name,
        parent,
        expanded,
        language_id,
    }
}

/// The language id of a file for its icon.
pub fn language_id(path: &Path, first_line: Option<&str>) -> &'static str {
    syntax::language_id(&path.to_string_lossy(), first_line)
}

/// The icon of a file or folder at `ICON_SIZE`, or `None` when the theme gives it none.
pub fn icon(item: &Item, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
    let icons = active(cx);
    // VS Code shows no icon of a file, and leaves no room for it, in a theme without file icons.
    if item.kind == ItemKind::File && !icons.has_file_icons() {
        return None;
    }
    let (_, theme) = icons.theme.as_ref()?;
    let id = theme.icon(item, active_theme::active(cx).kind)?;
    let pixels = (ICON_SIZE * window.scale_factor()).round() as i32;
    let image = icons.image(id, pixels, cx)?;
    Some(
        img(ImageSource::Render(image))
            .flex_none()
            .size(px(ICON_SIZE)),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui::TestAppContext;

    use super::*;

    fn rust_file() -> PathBuf {
        PathBuf::from(r"D:\dev\xscode\crates\ui\src\lib.rs")
    }

    fn icon_of(path: &Path, cx: &App) -> Option<IconId> {
        let language = language_id(path, None);
        let item = describe(path, ItemKind::File, false, Some(language));
        let icons = active(cx);
        icons.theme.as_ref()?.1.icon(&item, theme::ThemeKind::Dark)
    }

    #[gpui::test]
    fn the_default_is_xscodes_lucide_icons(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let icons = active(cx);
            assert_eq!(icons.settings_id.as_deref(), Some("xscode-lucide"));
            assert!(icons.has_file_icons());
            let icon = icon_of(&rust_file(), cx).unwrap();
            // Drawn once per size, at that size.
            let image = icons.image(icon, 24, cx).unwrap();
            assert_eq!(image.size(0), size(DevicePixels(24), DevicePixels(24)));
            let again = icons.image(icon, 24, cx).unwrap();
            assert!(Arc::ptr_eq(&image, &again));
        });
    }

    #[gpui::test]
    fn the_setting_picks_the_theme(cx: &mut TestAppContext) {
        cx.update(|cx| {
            use_icon_theme(Some("vscode-icons"), None, cx).unwrap();
            assert_eq!(active(cx).settings_id.as_deref(), Some("vscode-icons"));
            assert!(icon_of(&rust_file(), cx).is_some());

            use_icon_theme(None, None, cx).unwrap();
            assert_eq!(active(cx).settings_id, None);
            assert!(!active(cx).has_file_icons());
            assert_eq!(icon_of(&rust_file(), cx), None);

            // VS Code's default is not built in: the app's default takes its place.
            use_icon_theme(Some("vs-seti"), None, cx).unwrap();
            assert_eq!(active(cx).settings_id.as_deref(), Some("xscode-lucide"));
        });
    }

    #[test]
    fn a_file_is_described_by_its_name_folder_and_language() {
        let path = rust_file();
        let item = describe(&path, ItemKind::File, false, Some(language_id(&path, None)));
        assert_eq!(item.name, "lib.rs");
        assert_eq!(item.parent, Some("src"));
        assert_eq!(item.language_id, Some("rust"));
        let script = PathBuf::from("run");
        assert_eq!(language_id(&script, Some("#!/bin/bash")), "shellscript");
    }
}
