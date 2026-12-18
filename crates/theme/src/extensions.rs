//! Where themes come from: VS Code's own color themes and XSCode's icon themes, which are built
//! in, and the `contributes.themes` and `contributes.iconThemes` of extensions, as `.vsix` files or
//! as unpacked folders. Follows `ThemeRegistry`, `ColorThemeData.fromExtensionTheme` and
//! `FileIconThemeData.fromExtensionTheme` in VS Code 1.150.0's
//! `src/vs/workbench/services/themes/common/themeExtensionPoints.ts`, `colorThemeData.ts` and
//! `fileIconThemeData.ts`.

use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::color_theme::join;
use crate::{ColorTheme, FileIconTheme, ThemeKind};

/// `workbench.colorTheme`'s default.
pub const DEFAULT_THEME: &str = "Dark 2026";

/// VS Code's `theme-defaults` extension, built in: id, label, kind and file.
const BUILT_IN: &[(&str, &str, ThemeKind, &str)] = &[
    (
        "Light 2026",
        "Light 2026",
        ThemeKind::Light,
        "2026-light.json",
    ),
    ("Dark 2026", "Dark 2026", ThemeKind::Dark, "2026-dark.json"),
    ("Dark+", "Dark+", ThemeKind::Dark, "dark_plus.json"),
    (
        "Dark Modern",
        "Dark Modern",
        ThemeKind::Dark,
        "dark_modern.json",
    ),
    ("Light+", "Light+", ThemeKind::Light, "light_plus.json"),
    (
        "Light Modern",
        "Light Modern",
        ThemeKind::Light,
        "light_modern.json",
    ),
    (
        "Visual Studio Dark",
        "Dark (Visual Studio)",
        ThemeKind::Dark,
        "dark_vs.json",
    ),
    (
        "Visual Studio Light",
        "Light (Visual Studio)",
        ThemeKind::Light,
        "light_vs.json",
    ),
    (
        "Default High Contrast",
        "Dark High Contrast",
        ThemeKind::HighContrastDark,
        "hc_black.json",
    ),
    (
        "Default High Contrast Light",
        "Light High Contrast",
        ThemeKind::HighContrastLight,
        "hc_light.json",
    ),
];

/// The files of the built-in themes, by name.
fn built_in_file(name: &str) -> Option<&'static str> {
    Some(match name {
        "2026-dark.json" => include_str!("../themes/2026-dark.json"),
        "2026-light.json" => include_str!("../themes/2026-light.json"),
        "dark_modern.json" => include_str!("../themes/dark_modern.json"),
        "dark_plus.json" => include_str!("../themes/dark_plus.json"),
        "dark_vs.json" => include_str!("../themes/dark_vs.json"),
        "light_modern.json" => include_str!("../themes/light_modern.json"),
        "light_plus.json" => include_str!("../themes/light_plus.json"),
        "light_vs.json" => include_str!("../themes/light_vs.json"),
        "hc_black.json" => include_str!("../themes/hc_black.json"),
        "hc_light.json" => include_str!("../themes/hc_light.json"),
        _ => return None,
    })
}

/// Where the files of an extension are.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// VS Code's color themes.
    BuiltIn,
    /// Files built into the app, by path.
    Files(&'static [(&'static str, &'static [u8])]),
    /// A `.vsix` built into the app.
    EmbeddedVsix(&'static [u8]),
    Folder(PathBuf),
    /// Its files are under `extension/` in the zip.
    Vsix(PathBuf),
}

impl Source {
    /// A text file of the extension by its path in it.
    fn read(&self, path: &str) -> Result<String, String> {
        if *self == Source::BuiltIn {
            return built_in_file(path)
                .map(str::to_owned)
                .ok_or_else(|| format!("'{path}' is not a built-in theme."));
        }
        let bytes = self.read_bytes(path)?;
        String::from_utf8(bytes).map_err(|error| format!("Could not read '{path}': {error}"))
    }

    /// A file of the extension by its path in it.
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let error = |error: &dyn std::fmt::Display| format!("Could not read '{path}': {error}");
        match self {
            Source::BuiltIn => self.read(path).map(String::into_bytes),
            Source::Files(files) => files
                .iter()
                .find(|(name, _)| *name == path)
                .map(|(_, bytes)| bytes.to_vec())
                .ok_or_else(|| error(&"there is no such file")),
            Source::EmbeddedVsix(bytes) => {
                read_vsix(Cursor::new(*bytes), path).map_err(|e| error(&e))
            }
            Source::Folder(folder) => std::fs::read(folder.join(path)).map_err(|e| error(&e)),
            Source::Vsix(file) => {
                let file = File::open(file).map_err(|e| error(&e))?;
                read_vsix(file, path).map_err(|e| error(&e))
            }
        }
    }
}

fn read_vsix(file: impl Read + Seek, path: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut zip = zip::ZipArchive::new(file)?;
    let mut entry = zip.by_name(&format!("extension/{path}"))?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A theme that can be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeEntry {
    pub label: String,
    /// What `workbench.colorTheme` names it by.
    pub settings_id: String,
    pub kind: ThemeKind,
    source: Source,
    /// The theme file, in the extension.
    path: String,
}

impl ThemeEntry {
    pub fn load(&self) -> Result<ColorTheme, String> {
        let read = |path: &str| self.source.read(path);
        ColorTheme::load(&self.label, &self.settings_id, self.kind, &self.path, &read)
    }
}

/// VS Code's own themes.
pub fn built_in_themes() -> Vec<ThemeEntry> {
    BUILT_IN
        .iter()
        .map(|&(id, label, kind, file)| ThemeEntry {
            label: label.to_owned(),
            settings_id: id.to_owned(),
            kind,
            source: Source::BuiltIn,
            path: file.to_owned(),
        })
        .collect()
}

/// The themes of the extensions in a folder: `.vsix` files, and folders with a `package.json`,
/// as VS Code keeps them. What cannot be read is left out.
pub fn extension_themes(folder: &Path) -> Vec<ThemeEntry> {
    let mut themes = Vec::new();
    for source in extensions_in(folder) {
        if let Ok(manifest) = source.read("package.json") {
            themes.extend(contributed_themes(&source, &manifest));
        }
    }
    themes
}

/// The extensions in a folder: `.vsix` files, and folders with a `package.json`, as VS Code
/// keeps them, in the order VS Code reads them.
fn extensions_in(folder: &Path) -> Vec<Source> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            if path.is_dir() {
                Some(Source::Folder(path))
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("vsix"))
            {
                Some(Source::Vsix(path))
            } else {
                None
            }
        })
        .collect()
}

/// `contributes.themes` of a `package.json`. A label like `%name%` is looked up in
/// `package.nls.json`.
fn contributed_themes(source: &Source, manifest: &str) -> Vec<ThemeEntry> {
    let Ok(Some(manifest)) = crate::json::parse(manifest) else {
        return Vec::new();
    };
    let Some(Value::Array(themes)) = manifest.pointer("/contributes/themes") else {
        return Vec::new();
    };
    let localized = localizer(source);
    themes
        .iter()
        .filter_map(|theme| {
            let path = theme.get("path")?.as_str()?;
            let kind = ThemeKind::from_ui_theme(theme.get("uiTheme")?.as_str()?)?;
            let label = theme
                .get("label")
                .and_then(Value::as_str)
                .map(&localized)
                .unwrap_or_else(|| path.to_owned());
            let id = theme.get("id").and_then(Value::as_str);
            Some(ThemeEntry {
                settings_id: id.map(str::to_owned).unwrap_or_else(|| label.clone()),
                label,
                kind,
                source: source.clone(),
                path: join("package.json", path),
            })
        })
        .collect()
}

/// Looks up a label like `%name%` in the extension's `package.nls.json`.
fn localizer(source: &Source) -> impl Fn(&str) -> String {
    let nls = source
        .read("package.nls.json")
        .ok()
        .and_then(|text| crate::json::parse(&text).ok().flatten());
    move |text: &str| -> String {
        let key = text.strip_prefix('%').and_then(|t| t.strip_suffix('%'));
        key.and_then(|key| nls.as_ref()?.get(key)?.as_str().map(str::to_owned))
            .unwrap_or_else(|| text.to_owned())
    }
}

/// `migrateThemeSettingsId`: older names of the built-in themes.
fn migrate(settings_id: &str) -> &str {
    match settings_id {
        "Default Dark Modern" => "Dark Modern",
        "Default Light Modern" => "Light Modern",
        "Default Dark+" => "Dark+",
        "Default Light+" => "Light+",
        "Experimental Dark" | "VS Code Dark" => "Dark 2026",
        "Experimental Light" | "VS Code Light" => "Light 2026",
        other => other,
    }
}

/// The theme `workbench.colorTheme` names.
pub fn find<'a>(themes: &'a [ThemeEntry], setting: &str) -> Option<&'a ThemeEntry> {
    let setting = migrate(setting);
    themes.iter().find(|theme| theme.settings_id == setting)
}

/// `workbench.iconTheme`'s default: XSCode's own icons.
pub const DEFAULT_ICON_THEME: &str = "xscode-lucide";

/// XSCode's icon theme, made of Lucide's icons (`scripts/lucide-icon-theme.ps1`).
const LUCIDE: Source = Source::Files(crate::lucide::FILES);

/// vscode-icons, as on Open VSX without its code (`scripts/vscode-icons.ps1`).
const VSCODE_ICONS: Source =
    Source::EmbeddedVsix(include_bytes!("../icon-themes/vscode-icons.vsix"));

/// An icon theme that can be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconThemeEntry {
    pub label: String,
    /// What `workbench.iconTheme` names it by.
    pub settings_id: String,
    source: Source,
    /// The theme file, in the extension.
    path: String,
}

impl IconThemeEntry {
    pub fn load(&self) -> Result<FileIconTheme, String> {
        let text = self.source.read(&self.path)?;
        FileIconTheme::load(&text, &self.path)
            .map_err(|error| format!("Problems parsing file icons file: {error}"))
    }

    /// An image of the theme, by the path `IconImage::File` gives.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.source.read_bytes(path)
    }
}

/// The icon themes built into the app: XSCode's, then vscode-icons.
pub fn built_in_icon_themes() -> Vec<IconThemeEntry> {
    let mut themes = Vec::new();
    for source in [LUCIDE, VSCODE_ICONS] {
        if let Ok(manifest) = source.read("package.json") {
            themes.extend(contributed_icon_themes(&source, &manifest));
        }
    }
    themes
}

/// The icon themes of the extensions in a folder.
pub fn extension_icon_themes(folder: &Path) -> Vec<IconThemeEntry> {
    let mut themes = Vec::new();
    for source in extensions_in(folder) {
        if let Ok(manifest) = source.read("package.json") {
            themes.extend(contributed_icon_themes(&source, &manifest));
        }
    }
    themes
}

/// `contributes.iconThemes` of a `package.json`: an `id` and a `path` each.
fn contributed_icon_themes(source: &Source, manifest: &str) -> Vec<IconThemeEntry> {
    let Ok(Some(manifest)) = crate::json::parse(manifest) else {
        return Vec::new();
    };
    let Some(Value::Array(themes)) = manifest.pointer("/contributes/iconThemes") else {
        return Vec::new();
    };
    let localized = localizer(source);
    themes
        .iter()
        .filter_map(|theme| {
            let id = theme.get("id")?.as_str()?;
            let path = theme.get("path")?.as_str()?;
            let label = theme
                .get("label")
                .and_then(Value::as_str)
                .map(&localized)
                .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_owned());
            Some(IconThemeEntry {
                label,
                settings_id: id.to_owned(),
                source: source.clone(),
                path: join("package.json", path),
            })
        })
        .collect()
}

/// The icon theme `workbench.iconTheme` names.
pub fn find_icon_theme<'a>(
    themes: &'a [IconThemeEntry],
    setting: &str,
) -> Option<&'a IconThemeEntry> {
    themes.iter().find(|theme| theme.settings_id == setting)
}
