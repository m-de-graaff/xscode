//! A color theme: the workbench colors and the token colors. Follows `_loadColorTheme` and
//! `tokenColors` in VS Code 1.150.0's `src/vs/workbench/services/themes/common/colorThemeData.ts`.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::defaults;
use crate::{Color, TokenTheme};

/// The base a theme builds on: VS Code's `uiTheme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    /// `vs-dark`
    Dark,
    /// `vs`
    Light,
    /// `hc-black`
    HighContrastDark,
    /// `hc-light`
    HighContrastLight,
}

impl ThemeKind {
    pub fn from_ui_theme(ui_theme: &str) -> Option<ThemeKind> {
        match ui_theme {
            "vs-dark" => Some(ThemeKind::Dark),
            "vs" => Some(ThemeKind::Light),
            "hc-black" => Some(ThemeKind::HighContrastDark),
            "hc-light" => Some(ThemeKind::HighContrastLight),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ColorTheme {
    /// The name shown to the user.
    pub label: String,
    /// The name `workbench.colorTheme` gives it: its id, or its label when it has none.
    pub settings_id: String,
    pub kind: ThemeKind,
    colors: HashMap<String, Color>,
    pub tokens: TokenTheme,
}

impl ColorTheme {
    /// Reads a theme file of an extension, and the files it includes. `read` gives the text of a
    /// file of the extension by its path in it, such as `themes/dark.json`.
    pub fn load(
        label: &str,
        settings_id: &str,
        kind: ThemeKind,
        path: &str,
        read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<ColorTheme, String> {
        let mut colors = HashMap::new();
        let mut rules = Vec::new();
        load_file(path, read, &mut colors, &mut rules, 0)?;
        let mut theme = ColorTheme {
            label: label.to_owned(),
            settings_id: settings_id.to_owned(),
            kind,
            colors,
            tokens: TokenTheme::new(&[]),
        };
        // The default rule comes first, from the editor's colors. Other rules need a scope.
        let hex = |color: Option<Color>| color.map(|Color(value)| format!("#{value:08x}"));
        let mut token_rules = vec![json!({
            "settings": {
                "foreground": hex(theme.color("editor.foreground")),
                "background": hex(theme.color("editor.background")),
            }
        })];
        token_rules.extend(rules.into_iter().filter(|rule| {
            let scoped = match rule.get("scope") {
                Some(Value::String(scope)) => !scope.is_empty(),
                Some(Value::Array(_)) => true,
                _ => false,
            };
            scoped && rule.get("settings").is_some_and(Value::is_object)
        }));
        theme.tokens = TokenTheme::new(&token_rules);
        Ok(theme)
    }

    /// A workbench color, such as `editor.background`: the theme's, or VS Code's default.
    /// `None` for no color, which is not drawn.
    pub fn color(&self, id: &str) -> Option<Color> {
        self.color_at(id, 0)
    }

    fn color_at(&self, id: &str, depth: usize) -> Option<Color> {
        if let Some(color) = self.colors.get(id) {
            return Some(*color);
        }
        // Defaults refer to other colors, a few deep.
        if depth > 8 {
            return None;
        }
        defaults::default(id, self.kind)?.resolve(|other| self.color_at(other, depth + 1))
    }

    /// Whether the theme sets a color itself.
    pub fn defines(&self, id: &str) -> bool {
        self.colors.contains_key(id)
    }

    /// The ids of the workbench colors this app draws.
    pub fn known_colors() -> impl Iterator<Item = &'static str> {
        defaults::ids()
    }
}

/// Reads one theme file into `colors` and `rules`, after the file it includes.
fn load_file(
    path: &str,
    read: &dyn Fn(&str) -> Result<String, String>,
    colors: &mut HashMap<String, Color>,
    rules: &mut Vec<Value>,
    depth: usize,
) -> Result<(), String> {
    if depth > 8 {
        return Err(format!("'{path}' includes too many files."));
    }
    let text = read(path)?;
    let Some(Value::Object(theme)) =
        crate::json::parse(&text).map_err(|error| format!("Problems parsing '{path}': {error}"))?
    else {
        return Err(format!("'{path}' is not a theme: an object was expected."));
    };
    if let Some(Value::String(include)) = theme.get("include") {
        load_file(&join(path, include), read, colors, rules, depth + 1)?;
    }
    // The form `.tmTheme` files had: then the rest of the file is not read.
    if let Some(Value::Array(settings)) = theme.get("settings") {
        convert_settings(settings, colors, rules);
        return Ok(());
    }
    if let Some(Value::Object(theme_colors)) = theme.get("colors") {
        for (id, value) in theme_colors {
            match value.as_str() {
                // A theme can turn a color of the theme it includes back to the default.
                Some("default") => {
                    colors.remove(id);
                }
                Some(text) => {
                    if let Some(color) = Color::parse(text) {
                        colors.insert(id.clone(), color);
                    }
                }
                None => {}
            }
        }
    }
    if let Some(Value::Array(token_colors)) = theme.get("tokenColors") {
        rules.extend(token_colors.iter().cloned());
    }
    Ok(())
}

/// The `settings` of the old form, as VS Code's `themeCompatibility.ts` (MIT, Copyright (c)
/// Microsoft Corporation) converts them: every entry is a token rule, and the keys of a rule
/// without a scope are editor colors too.
fn convert_settings(
    settings: &[Value],
    colors: &mut HashMap<String, Color>,
    rules: &mut Vec<Value>,
) {
    const COLORS: &[(&str, &str)] = &[
        ("background", "editor.background"),
        ("foreground", "editor.foreground"),
        ("selection", "editor.selectionBackground"),
        ("inactiveSelection", "editor.inactiveSelectionBackground"),
        (
            "selectionHighlightColor",
            "editor.selectionHighlightBackground",
        ),
        ("findMatchHighlight", "editor.findMatchHighlightBackground"),
        ("currentFindMatchHighlight", "editor.findMatchBackground"),
        ("hoverHighlight", "editor.hoverHighlightBackground"),
        ("wordHighlight", "editor.wordHighlightBackground"),
        (
            "wordHighlightStrong",
            "editor.wordHighlightStrongBackground",
        ),
        ("findRangeHighlight", "editor.findRangeHighlightBackground"),
        (
            "findMatchHighlight",
            "peekViewResult.matchHighlightBackground",
        ),
        (
            "referenceHighlight",
            "peekViewEditor.matchHighlightBackground",
        ),
        ("lineHighlight", "editor.lineHighlightBackground"),
        ("rangeHighlight", "editor.rangeHighlightBackground"),
        ("caret", "editorCursor.foreground"),
        ("invisibles", "editorWhitespace.foreground"),
        ("guide", "editorIndentGuide.background1"),
        ("activeGuide", "editorIndentGuide.activeBackground1"),
    ];
    for rule in settings {
        rules.push(rule.clone());
        if rule.get("scope").is_some() {
            continue;
        }
        let Some(Value::Object(values)) = rule.get("settings") else {
            continue;
        };
        for (key, value) in values {
            let Some(color) = value.as_str().and_then(Color::parse) else {
                continue;
            };
            for (_, id) in COLORS.iter().filter(|(setting, _)| setting == key) {
                colors.insert((*id).to_owned(), color);
            }
        }
    }
}

/// A path next to another file: `join("themes/a.json", "./b.json")` is `themes/b.json`.
pub(crate) fn join(file: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}
