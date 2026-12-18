//! Where themes come from: VS Code's own themes, which are built in, and the `contributes.themes`
//! of extensions, as `.vsix` files or as unpacked folders. Follows `ThemeRegistry` and
//! `ColorThemeData.fromExtensionTheme` in VS Code 1.150.0's
//! `src/vs/workbench/services/themes/common/themeExtensionPoints.ts` and `colorThemeData.ts`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::color_theme::join;
use crate::{ColorTheme, ThemeKind};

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
    BuiltIn,
    Folder(PathBuf),
    /// Its files are under `extension/` in the zip.
    Vsix(PathBuf),
}

impl Source {
    /// A file of the extension by its path in it.
    fn read(&self, path: &str) -> Result<String, String> {
        match self {
            Source::BuiltIn => built_in_file(path)
                .map(str::to_owned)
                .ok_or_else(|| format!("'{path}' is not a built-in theme.")),
            Source::Folder(folder) => std::fs::read_to_string(folder.join(path))
                .map_err(|error| format!("Could not read '{path}': {error}")),
            Source::Vsix(file) => read_vsix(file, &format!("extension/{path}")),
        }
    }
}

fn read_vsix(file: &Path, path: &str) -> Result<String, String> {
    let error = |error: &dyn std::fmt::Display| format!("Could not read '{path}': {error}");
    let file = File::open(file).map_err(|e| error(&e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| error(&e))?;
    let mut entry = zip.by_name(path).map_err(|e| error(&e))?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| error(&e))?;
    Ok(text)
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
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    let mut themes = Vec::new();
    for path in paths {
        let source = if path.is_dir() {
            Source::Folder(path)
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("vsix"))
        {
            Source::Vsix(path)
        } else {
            continue;
        };
        if let Ok(manifest) = source.read("package.json") {
            themes.extend(contributed_themes(&source, &manifest));
        }
    }
    themes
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
    let nls = source
        .read("package.nls.json")
        .ok()
        .and_then(|text| crate::json::parse(&text).ok().flatten());
    let localized = |text: &str| -> String {
        let key = text.strip_prefix('%').and_then(|t| t.strip_suffix('%'));
        key.and_then(|key| nls.as_ref()?.get(key)?.as_str().map(str::to_owned))
            .unwrap_or_else(|| text.to_owned())
    };
    themes
        .iter()
        .filter_map(|theme| {
            let path = theme.get("path")?.as_str()?;
            let kind = ThemeKind::from_ui_theme(theme.get("uiTheme")?.as_str()?)?;
            let label = theme
                .get("label")
                .and_then(Value::as_str)
                .map(localized)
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
