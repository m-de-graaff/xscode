//! File icon themes: the rule VS Code's CSS would pick for each file and folder, and the built-in
//! and extension themes. The tests marked "VS Code" port VS Code 1.150.0's
//! `src/vs/workbench/services/themes/test/browser/fileIconThemeData.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation), which checks the CSS in a browser.

use std::io::Write;

use theme::{
    FileIconTheme, IconImage, IconThemeEntry, Item, ItemKind, ThemeKind, built_in_icon_themes,
    extension_icon_themes, find_icon_theme,
};

fn file<'a>(name: &'a str, language_id: Option<&'a str>) -> Item<'a> {
    Item {
        kind: ItemKind::File,
        name,
        parent: None,
        expanded: false,
        language_id,
    }
}

fn folder(name: &str, expanded: bool) -> Item<'_> {
    Item {
        kind: ItemKind::Folder,
        name,
        parent: None,
        expanded,
        language_id: None,
    }
}

/// The path of the image a theme gives an item, without the folder of the theme file.
fn image(theme: &FileIconTheme, item: &Item, kind: ThemeKind) -> Option<String> {
    let icon = theme.icon(item, kind)?;
    Some(match theme.image(icon) {
        IconImage::File(path) => path.rsplit('/').next().unwrap().to_owned(),
        IconImage::Font { character, .. } => format!("font {character}"),
    })
}

fn load(json: &str) -> FileIconTheme {
    FileIconTheme::load(json, "theme/icons.json").unwrap()
}

const SPECIFIC: &str = r#"{
    "iconDefinitions": {
        "file": { "iconPath": "./file.svg" },
        "folder": { "iconPath": "./folder.svg" },
        "open": { "iconPath": "./open.svg" },
        "ts": { "iconPath": "./ts.svg" },
        "dts": { "iconPath": "./dts.svg" },
        "lang": { "iconPath": "./lang.svg" },
        "json": { "iconPath": "./json.svg" },
        "package": { "iconPath": "./package.svg" },
        "src": { "iconPath": "./src.svg" },
        "in-src": { "iconPath": "./in-src.svg" },
        "light": { "iconPath": "./light.svg" },
        "none": { "iconPath": "" }
    },
    "file": "file",
    "folder": "folder",
    "folderExpanded": "open",
    "folderNames": { "src": "src" },
    "fileExtensions": { "ts": "ts", "d.ts": "dts", "src/rs": "in-src", "nothing": "none" },
    "fileNames": { "Package.json": "package" },
    "languageIds": { "typescript": "lang", "json": "json" },
    "light": { "fileExtensions": { "ts": "light" } }
}"#;

#[test]
fn the_most_specific_association_wins() {
    let theme = load(SPECIFIC);
    let dark = ThemeKind::Dark;
    assert!(theme.has_file_icons && theme.has_folder_icons);
    assert_eq!(
        image(&theme, &file("notes", None), dark).unwrap(),
        "file.svg"
    );
    // An extension beats a language, a longer extension a shorter one, a name an extension.
    assert_eq!(
        image(&theme, &file("a.ts", Some("typescript")), dark).unwrap(),
        "ts.svg"
    );
    assert_eq!(
        image(&theme, &file("a.d.ts", Some("typescript")), dark).unwrap(),
        "dts.svg"
    );
    assert_eq!(image(&theme, &file("A.TS", None), dark).unwrap(), "ts.svg");
    assert_eq!(
        image(&theme, &file("x.mts", Some("typescript")), dark).unwrap(),
        "lang.svg"
    );
    assert_eq!(
        image(&theme, &file("package.json", Some("json")), dark).unwrap(),
        "package.svg"
    );
    // A file named only by the extension has no extension.
    assert_eq!(image(&theme, &file("ts", None), dark).unwrap(), "file.svg");
    // `jsonc` takes `json`'s icon when the theme has none for it.
    assert_eq!(
        image(&theme, &file("a.jsonc", Some("jsonc")), dark).unwrap(),
        "json.svg"
    );
    // A definition without an image makes no rule.
    assert_eq!(
        image(&theme, &file("a.nothing", None), dark).unwrap(),
        "file.svg"
    );
}

#[test]
fn a_parent_folder_and_light_themes_add_to_the_score() {
    let theme = load(SPECIFIC);
    let in_src = Item {
        parent: Some("SRC"),
        ..file("main.rs", Some("rust"))
    };
    assert_eq!(
        image(&theme, &in_src, ThemeKind::Dark).unwrap(),
        "in-src.svg"
    );
    assert_eq!(
        image(&theme, &file("main.rs", None), ThemeKind::Dark).unwrap(),
        "file.svg"
    );
    assert_eq!(
        image(&theme, &file("a.ts", None), ThemeKind::Light).unwrap(),
        "light.svg"
    );
    assert_eq!(
        image(&theme, &file("a.ts", None), ThemeKind::HighContrastLight).unwrap(),
        "ts.svg"
    );
}

#[test]
fn folders_open_and_by_name() {
    let theme = load(SPECIFIC);
    let dark = ThemeKind::Dark;
    assert_eq!(
        image(&theme, &folder("docs", false), dark).unwrap(),
        "folder.svg"
    );
    assert_eq!(
        image(&theme, &folder("docs", true), dark).unwrap(),
        "open.svg"
    );
    assert_eq!(
        image(&theme, &folder("src", false), dark).unwrap(),
        "src.svg"
    );
    // An open folder's rule has more classes than a closed folder name's.
    assert_eq!(
        image(&theme, &folder("src", true), dark).unwrap(),
        "open.svg"
    );
    // A root folder takes the folder's icons when the theme has none of its own.
    let root = Item {
        kind: ItemKind::RootFolder,
        ..folder("xscode", true)
    };
    assert_eq!(image(&theme, &root, dark).unwrap(), "open.svg");
}

#[test]
fn of_two_rules_with_as_many_classes_the_later_one_wins() {
    // `.vs .show-file-icons .x-lang-file-icon.file-icon` and
    // `.show-file-icons .ts-ext-file-icon.ext-file-icon.file-icon` both have four classes: the
    // rule of the icon named later in the theme comes later in the style sheet.
    let theme = load(
        r#"{
            "iconDefinitions": { "ext": { "iconPath": "./ext.svg" }, "lang": { "iconPath": "./lang.svg" } },
            "fileExtensions": { "ts": "ext" },
            "light": { "languageIds": { "typescript": "lang" } }
        }"#,
    );
    let item = file("a.ts", Some("typescript"));
    assert_eq!(image(&theme, &item, ThemeKind::Light).unwrap(), "lang.svg");
    let theme = load(
        r#"{
            "iconDefinitions": { "ext": { "iconPath": "./ext.svg" }, "lang": { "iconPath": "./lang.svg" } },
            "languageIds": { "x": "lang" },
            "fileExtensions": { "ts": "ext" },
            "light": { "languageIds": { "typescript": "lang" } }
        }"#,
    );
    assert_eq!(image(&theme, &item, ThemeKind::Light).unwrap(), "ext.svg");
}

#[test]
fn specific_image_font_and_language_icons_override_a_default_mask() {
    // VS Code: "specific image, font and language icons override a default mask, including theme
    // variants". Its language icon comes from a language's own icon, which is not ported.
    let theme = load(
        r#"{
            "iconDefinitions": {
                "masked": { "iconMaskPath": "./neutral.svg" },
                "image": { "iconPath": "./color.svg" },
                "font": { "fontCharacter": "F" }
            },
            "file": "masked",
            "fileExtensions": { "image": "image", "font": "font" },
            "light": { "fileExtensions": { "image": "masked" } },
            "highContrast": { "fileExtensions": { "image": "masked" } }
        }"#,
    );
    let states: Vec<_> = [
        (ThemeKind::Dark, "file"),
        (ThemeKind::Dark, "file.image"),
        (ThemeKind::Dark, "file.font"),
        (ThemeKind::Light, "file.image"),
        (ThemeKind::HighContrastDark, "file.image"),
        (ThemeKind::HighContrastLight, "file.image"),
    ]
    .into_iter()
    .map(|(kind, name)| image(&theme, &file(name, None), kind).unwrap())
    .collect();
    assert_eq!(
        states,
        [
            "neutral.svg",
            "color.svg",
            "font F",
            "neutral.svg",
            "neutral.svg",
            "neutral.svg"
        ]
    );
}

#[test]
fn expanding_a_folder_replaces_its_icon_with_the_expanded_image() {
    // VS Code: "expanding a folder replaces its foreground layer with the expanded image".
    let theme = load(
        r#"{
            "iconDefinitions": { "masked": { "iconMaskPath": "./neutral.svg" }, "image": { "iconPath": "./color.svg" } },
            "folder": "masked",
            "folderExpanded": "image",
            "showLanguageModeIcons": false
        }"#,
    );
    let dark = ThemeKind::Dark;
    assert_eq!(
        image(&theme, &folder("folder", false), dark).unwrap(),
        "neutral.svg"
    );
    assert_eq!(
        image(&theme, &folder("folder", true), dark).unwrap(),
        "color.svg"
    );
}

#[test]
fn a_theme_without_definitions_has_no_icons() {
    let theme = load(r#"{ "file": "x" }"#);
    assert!(!theme.has_file_icons && !theme.has_folder_icons);
    assert_eq!(theme.icon(&file("a", None), ThemeKind::Dark), None);
    let error = FileIconTheme::load("[]", "icons.json").unwrap_err();
    assert!(error.contains("Object expected"), "{error}");
}

fn built_in(id: &str) -> IconThemeEntry {
    let themes = built_in_icon_themes();
    find_icon_theme(&themes, id).unwrap().clone()
}

#[test]
fn xscode_icons_are_lucide_in_the_color_of_each_kind_of_file() {
    let entry = built_in("xscode-lucide");
    assert_eq!(entry.label, "XSCode Icons (Lucide)");
    let theme = entry.load().unwrap();
    let dark = ThemeKind::Dark;
    // The same icons in light themes, but for plain files, which are a darker grey there.
    for kind in [dark, ThemeKind::Light] {
        let plain = |name: &'static str| match kind {
            ThemeKind::Light => name.replace(".svg", "light.svg"),
            _ => name.to_owned(),
        };
        for (item, expected) in [
            (file("main.rs", Some("rust")), "file-code-orange.svg".into()),
            (
                file("index.ts", Some("typescript")),
                "file-code-blue.svg".into(),
            ),
            (
                file("package.json", Some("json")),
                "file-braces-yellow.svg".into(),
            ),
            (
                file("Cargo.toml", Some("unknown")),
                "file-cog-grey.svg".into(),
            ),
            (
                file("Cargo.lock", Some("unknown")),
                "file-lock-grey.svg".into(),
            ),
            (
                file("LICENSE", Some("unknown")),
                "file-badge-yellow.svg".into(),
            ),
            (
                file("logo.png", Some("unknown")),
                "file-image-purple.svg".into(),
            ),
            (file("notes", Some("unknown")), plain("file-plain.svg")),
            (
                file("notes.txt", Some("plaintext")),
                plain("file-text-plain.svg"),
            ),
            (folder("crates", false), "folder-folder.svg".into()),
            (folder("crates", true), "folder-open-folder.svg".into()),
            (folder("src", true), "folder-code-folder.svg".into()),
        ] {
            assert_eq!(
                image(&theme, &item, kind).unwrap(),
                expected,
                "{} in {kind:?}",
                item.name
            );
        }
    }
    // Every icon is in the app, and is an SVG with Lucide's shape in a color.
    let icon = theme.icon(&file("main.rs", Some("rust")), dark).unwrap();
    let IconImage::File(path) = theme.image(icon) else {
        panic!("not an image")
    };
    let svg = String::from_utf8(entry.read(path).unwrap()).unwrap();
    assert!(svg.contains(r##"stroke="#e37933""##), "{svg}");
}

#[test]
fn vscode_icons_is_built_in() {
    let entry = built_in("vscode-icons");
    assert_eq!(entry.label, "VSCode Icons");
    let theme = entry.load().unwrap();
    let dark = ThemeKind::Dark;
    for (item, expected) in [
        (file("lib.rs", Some("rust")), "file_type_rust.svg"),
        (
            file("index.d.ts", Some("typescript")),
            "file_type_typescriptdef.svg",
        ),
        (file("package.json", Some("json")), "file_type_npm.svg"),
        (file("notes", Some("unknown")), "default_file.svg"),
        (folder("src", false), "folder_type_src.svg"),
        (folder("src", true), "folder_type_src_opened.svg"),
        (folder("crates", true), "folder_type_cargo_opened.svg"),
        (folder("notes", true), "default_folder_opened.svg"),
    ] {
        assert_eq!(
            image(&theme, &item, dark).unwrap(),
            expected,
            "{}",
            item.name
        );
    }
    let icon = theme.icon(&file("lib.rs", Some("rust")), dark).unwrap();
    let IconImage::File(path) = theme.image(icon) else {
        panic!("not an image")
    };
    assert_eq!(path, "icons/file_type_rust.svg");
    assert!(entry.read(path).unwrap().starts_with(b"<svg"));
}

const MANIFEST: &str = r#"{
    "name": "my-icons",
    "contributes": {
        "iconThemes": [{ "id": "my-icons", "label": "%label%", "path": "./theme/icons.json" }]
    }
}"#;
const THEME: &str = r#"{ "iconDefinitions": { "f": { "iconPath": "../f.svg" } }, "file": "f" }"#;

#[test]
fn icon_themes_of_extension_folders_and_vsix_files() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("me.my-icons-1.0.0");
    std::fs::create_dir_all(folder.join("theme")).unwrap();
    std::fs::write(folder.join("package.json"), MANIFEST).unwrap();
    std::fs::write(
        folder.join("package.nls.json"),
        r#"{ "label": "My Icons" }"#,
    )
    .unwrap();
    std::fs::write(folder.join("theme/icons.json"), THEME).unwrap();
    std::fs::write(folder.join("f.svg"), "<svg/>").unwrap();

    let vsix = std::fs::File::create(dir.path().join("other.vsix")).unwrap();
    let mut zip = zip::ZipWriter::new(vsix);
    let options = zip::write::SimpleFileOptions::default();
    let manifest = MANIFEST.replace("my-icons\"", "other-icons\"");
    for (name, text) in [
        ("extension/package.json", manifest.as_str()),
        ("extension/theme/icons.json", THEME),
        ("extension/f.svg", "<svg/>"),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let themes = extension_icon_themes(dir.path());
    let ids: Vec<_> = themes.iter().map(|t| t.settings_id.as_str()).collect();
    assert_eq!(ids, ["my-icons", "other-icons"]);
    assert_eq!(themes[0].label, "My Icons");
    for entry in &themes {
        let theme = entry.load().unwrap();
        let icon = theme.icon(&file("a", None), ThemeKind::Dark).unwrap();
        let IconImage::File(path) = theme.image(icon) else {
            panic!("not an image")
        };
        assert_eq!(path, "f.svg");
        assert_eq!(entry.read(path).unwrap(), b"<svg/>");
    }
}
