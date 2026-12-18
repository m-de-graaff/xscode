//! Loading themes: VS Code's own, with the files they include, and those of extensions.

use std::fs;
use std::io::Write;
use std::path::Path;

use theme::{Color, ColorTheme, DEFAULT_THEME, ThemeKind, built_in_themes, extension_themes, find};

fn built_in(name: &str) -> ColorTheme {
    find(&built_in_themes(), name).unwrap().load().unwrap()
}

#[test]
fn every_built_in_theme_loads() {
    let themes = built_in_themes();
    assert_eq!(themes.len(), 10);
    for entry in &themes {
        let theme = entry.load().unwrap();
        assert!(
            theme.color("editor.background").is_some(),
            "{}",
            entry.label
        );
    }
}

#[test]
fn dark_2026_is_the_default_and_has_its_colors() {
    let theme = built_in(DEFAULT_THEME);
    assert_eq!(theme.label, "Dark 2026");
    assert_eq!(theme.kind, ThemeKind::Dark);
    assert_eq!(theme.color("editor.background"), Color::parse("#121314"));
    assert_eq!(theme.color("editor.foreground"), Color::parse("#BBBEBF"));
    // Plain text has the editor's colors.
    assert_eq!(theme.tokens.defaults().foreground, Color(0xbbbebfff));
    let keyword = theme.tokens.style(&["source.rust", "keyword.other.rust"]);
    assert_eq!(keyword.foreground, Color(0xff7b72ff));
}

#[test]
fn an_included_theme_comes_first() {
    // Dark 2026 includes Dark Modern, which includes Dark+, which includes Dark (Visual Studio).
    let theme = built_in("Dark 2026");
    // Dark+'s rule, which Dark 2026 does not change.
    let namespace = theme
        .tokens
        .style(&["source.rust", "entity.name.namespace.rust"]);
    assert_eq!(namespace.foreground, Color(0x4ec9b0ff));
    // Dark Modern's color, which Dark 2026 sets again.
    assert_eq!(theme.color("statusBar.background"), Color::parse("#191A1B"));
}

#[test]
fn status_bar_error_items_darken_the_error_color() {
    // VS Code's `darken(errorForeground, .4)`: the default #F48771 at 40 % less lightness.
    let load = |name: &str| {
        theme::find(&theme::built_in_themes(), name)
            .unwrap()
            .load()
            .unwrap()
    };
    let dark = load("Dark+");
    let color = |id: &str| dark.color(id).map(|color| color.0);
    assert_eq!(color("statusBarItem.errorBackground"), Some(0xc72e0fff));
    assert_eq!(color("statusBarItem.warningBackground"), Some(0x7a6400ff));
    assert_eq!(color("statusBarItem.errorForeground"), Some(0xffffffff));
    // Dark Modern's own #F85149.
    let modern = load("Dark Modern");
    assert_eq!(
        modern
            .color("statusBarItem.errorBackground")
            .map(|color| color.0),
        Some(0xb91007ff)
    );
}

#[test]
fn modern_ui_colors_come_from_the_older_ones() {
    // Night sets none of Modern UI's colors.
    let dir = tempfile::tempdir().unwrap();
    write_extension(&dir.path().join("night"));
    let themes = extension_themes(dir.path());
    let theme = find(&themes, "Night Sky").unwrap().load().unwrap();
    // The title bar, opaque over the workbench's background.
    assert_eq!(
        theme.color("modernUI.shellBackground"),
        Color::parse("#3C3C3C")
    );
    // The side bar, and `foreground` at 15 % over it.
    assert_eq!(theme.color("surface.background"), Color::parse("#101010"));
    assert_eq!(theme.color("surface.border"), Color::parse("#2C2C2C"));
    assert_eq!(theme.color("editor.border"), theme.color("surface.border"));
    // The activity bar's items look like the selected row of a list without the focus.
    assert_eq!(
        theme.color("modernActivityBarItem.activeBackground"),
        Color::parse("#37373D")
    );
    assert_eq!(
        theme.color("modernActivityBarItem.activeForeground"),
        Color::parse("#CCCCCC")
    );
    // Dark 2026 sets its own.
    let theme = built_in(DEFAULT_THEME);
    assert_eq!(theme.color("surface.border"), Color::parse("#2A2B2C"));
    assert_eq!(
        theme.color("modernUI.shellBackground"),
        Color::parse("#191A1B")
    );
}

#[test]
fn colors_a_theme_does_not_set_have_vs_codes_defaults() {
    let theme = built_in("Visual Studio Dark");
    // Not in the theme: the dark default.
    assert!(!theme.defines("editor.lineHighlightBorder"));
    assert_eq!(
        theme.color("editor.lineHighlightBorder"),
        Color::parse("#282828")
    );
    assert_eq!(theme.color("editor.lineHighlightBackground"), None);
    // A default made from another color.
    let focus = theme.color("focusBorder").unwrap();
    assert!(!theme.defines("inputOption.activeBackground"));
    assert_eq!(
        theme.color("inputOption.activeBackground"),
        Some(focus.transparent(0.4))
    );
    let light = built_in("Visual Studio Light");
    assert_eq!(
        light.color("titleBar.activeBackground"),
        Color::parse("#DDDDDD")
    );
}

#[test]
fn tabs_and_lists_have_vs_codes_defaults() {
    let theme = built_in("Visual Studio Dark");
    assert!(!theme.defines("tab.activeBackground"));
    assert_eq!(
        theme.color("tab.activeBackground"),
        theme.color("editor.background")
    );
    assert_eq!(theme.color("list.hoverBackground"), Color::parse("#2A2D2E"));
    assert_eq!(theme.color("sideBar.foreground"), None);
    let high_contrast = built_in("Default High Contrast");
    assert_eq!(high_contrast.color("sideBarSectionHeader.background"), None);
    assert_eq!(
        high_contrast.color("tab.border"),
        high_contrast.color("contrastBorder")
    );
    let light = built_in("Visual Studio Light");
    assert_eq!(light.color("tab.activeForeground"), Color::parse("#333333"));
}

#[test]
fn guides_and_folding_have_vs_codes_defaults() {
    // Each id falls back on the one it replaced, and that on the color of whitespace.
    let chain = [
        "editorIndentGuide.background1",
        "editorIndentGuide.background",
        "editorWhitespace.foreground",
    ];
    let active_chain = [
        "editorIndentGuide.activeBackground1",
        "editorIndentGuide.activeBackground",
        "editorWhitespace.foreground",
    ];
    for entry in &built_in_themes() {
        let theme = entry.load().unwrap();
        for chain in [chain, active_chain] {
            for pair in chain.windows(2) {
                if !theme.defines(pair[0]) {
                    assert_eq!(
                        theme.color(pair[0]),
                        theme.color(pair[1]),
                        "{}",
                        entry.label
                    );
                }
            }
        }
        if !theme.defines("editorWhitespace.foreground") && theme.kind == ThemeKind::Dark {
            let whitespace = theme.color("editorWhitespace.foreground");
            assert_eq!(whitespace, Color::parse("#e3e4e229"), "{}", entry.label);
        }
    }
    let theme = built_in("Visual Studio Dark");
    let selection = theme.color("editor.selectionBackground").unwrap();
    assert_eq!(
        theme.color("editor.foldBackground"),
        Some(selection.transparent(0.3))
    );
    assert_eq!(
        theme.color("editor.foldPlaceholderForeground"),
        Color::parse("#808080")
    );
    assert_eq!(
        theme.color("editorGutter.foldingControlForeground"),
        theme.color("icon.foreground")
    );
    let high_contrast = built_in("Default High Contrast");
    assert_eq!(high_contrast.color("editor.foldBackground"), None);
}

#[test]
fn old_names_of_the_built_in_themes_still_work() {
    let themes = built_in_themes();
    assert_eq!(find(&themes, "Default Dark+").unwrap().label, "Dark+");
    assert_eq!(find(&themes, "VS Code Dark").unwrap().label, "Dark 2026");
    assert!(find(&themes, "Monokai").is_none());
}

const MANIFEST: &str = r#"{
    "name": "night",
    "contributes": {
        "themes": [
            { "label": "%night%", "uiTheme": "vs-dark", "path": "./themes/night.json" },
            { "id": "Day Light", "label": "Day", "uiTheme": "vs", "path": "./themes/day.json" },
            { "label": "Broken", "uiTheme": "nonsense", "path": "./themes/day.json" }
        ]
    }
}"#;

const NIGHT: &str = r##"{
    // Comments and a comma too many, as VS Code allows.
    "include": "./base.json",
    "colors": { "editor.background": "#000010", "editor.foreground": "default", },
    "tokenColors": [{ "scope": "keyword", "settings": { "foreground": "#ff0000" } }],
}"##;

const BASE: &str = r##"{
    "colors": { "editor.foreground": "#eeeeee", "sideBar.background": "#101010" },
    "tokenColors": [{ "scope": "keyword", "settings": { "foreground": "#00ff00", "fontStyle": "bold" } }]
}"##;

const DAY: &str = r##"{ "colors": { "editor.background": "#fffff0" } }"##;

fn write_extension(folder: &Path) {
    fs::create_dir_all(folder.join("themes")).unwrap();
    fs::write(folder.join("package.json"), MANIFEST).unwrap();
    fs::write(
        folder.join("package.nls.json"),
        r#"{ "night": "Night Sky" }"#,
    )
    .unwrap();
    fs::write(folder.join("themes/night.json"), NIGHT).unwrap();
    fs::write(folder.join("themes/base.json"), BASE).unwrap();
    fs::write(folder.join("themes/day.json"), DAY).unwrap();
}

fn write_vsix(file: &Path) {
    let mut zip = zip::ZipWriter::new(fs::File::create(file).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, text) in [
        ("extension/package.json", MANIFEST),
        ("extension/package.nls.json", r#"{ "night": "Night Sky" }"#),
        ("extension/themes/night.json", NIGHT),
        ("extension/themes/base.json", BASE),
        ("extension/themes/day.json", DAY),
    ] {
        zip.start_file(path, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[track_caller]
fn assert_night_and_day(folder: &Path) {
    let themes = extension_themes(folder);
    let labels: Vec<&str> = themes.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["Night Sky", "Day"]);
    // Without an id, the label is the setting's name.
    let night = find(&themes, "Night Sky").unwrap().load().unwrap();
    assert_eq!(night.kind, ThemeKind::Dark);
    assert_eq!(night.color("editor.background"), Color::parse("#000010"));
    // `default` takes back what the included file set.
    assert_eq!(night.color("editor.foreground"), Color::parse("#BBBBBB"));
    assert_eq!(night.color("sideBar.background"), Color::parse("#101010"));
    // The later rule sets the color; the style of the earlier one stays.
    let keyword = night.tokens.style(&["source.rust", "keyword.control.rust"]);
    assert_eq!(keyword.foreground, Color(0xff0000ff));
    assert!(keyword.font_style.bold());
    let day = find(&themes, "Day Light").unwrap().load().unwrap();
    assert_eq!(day.kind, ThemeKind::Light);
    assert_eq!(day.color("editor.background"), Color::parse("#fffff0"));
}

#[test]
fn a_theme_in_the_old_settings_form_loads() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("old");
    write_extension(&folder);
    // As `.tmTheme` files were converted: the rules in `settings`, the editor colors in the
    // first rule.
    let old = r##"{ "settings": [
        { "settings": { "background": "#101820", "foreground": "#c0c0c0", "caret": "#ff00ff" } },
        { "scope": "keyword", "settings": { "foreground": "#ff0000" } }
    ] }"##;
    fs::write(folder.join("themes/day.json"), old).unwrap();
    let themes = extension_themes(dir.path());
    let theme = find(&themes, "Day Light").unwrap().load().unwrap();
    assert_eq!(theme.color("editor.background"), Color::parse("#101820"));
    assert_eq!(
        theme.color("editorCursor.foreground"),
        Color::parse("#ff00ff")
    );
    let keyword = theme.tokens.style(&["source.rust", "keyword.control.rust"]);
    assert_eq!(keyword.foreground, Color(0xff0000ff));
    assert_eq!(theme.tokens.defaults().foreground, Color(0xc0c0c0ff));
}

#[test]
fn themes_of_an_extension_folder_load() {
    let dir = tempfile::tempdir().unwrap();
    write_extension(&dir.path().join("someone.night-1.0.0"));
    assert_night_and_day(dir.path());
}

#[test]
fn themes_of_a_vsix_load() {
    let dir = tempfile::tempdir().unwrap();
    write_vsix(&dir.path().join("night-1.0.0.vsix"));
    assert_night_and_day(dir.path());
}

#[test]
fn what_is_not_an_extension_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), "hello").unwrap();
    fs::write(dir.path().join("broken.vsix"), "not a zip").unwrap();
    fs::create_dir(dir.path().join("empty")).unwrap();
    assert!(extension_themes(dir.path()).is_empty());
    assert!(extension_themes(&dir.path().join("missing")).is_empty());
}

#[test]
fn a_theme_that_cannot_be_read_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("night");
    write_extension(&folder);
    fs::write(folder.join("themes/base.json"), "[1, 2]").unwrap();
    let themes = extension_themes(dir.path());
    let error = find(&themes, "Night Sky").unwrap().load().unwrap_err();
    assert!(error.contains("base.json"), "{error}");
}
