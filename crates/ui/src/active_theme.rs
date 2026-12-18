//! The colors of the app: XSCode's palette (`colors.rs`), or the VS Code color theme that
//! `workbench.colorTheme` names, from VS Code's own themes or from the `.vsix` files and extension
//! folders in the `extensions` folder next to `User`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gpui::{App, Global};
use syntax::{Language, Scope};
use theme::{ColorTheme, ThemeKind, TokenTheme, built_in_themes, extension_themes, find};

use crate::colors::{self, Colors};

/// `workbench.colorTheme`'s default, and its value for XSCode's own palette.
pub const PALETTE_THEME: &str = "XSCode";

/// How a part of the text looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenStyle {
    /// 0xRRGGBBAA
    pub color: u32,
    pub italic: bool,
    pub bold: bool,
    pub underline: bool,
    pub strikethrough: bool,
}

pub struct Theme {
    /// What `workbench.colorTheme` names it by.
    pub settings_id: String,
    /// Dark, light or high contrast: icon themes can differ by it.
    pub kind: ThemeKind,
    pub colors: Colors,
    tokens: TokenTheme,
    /// The style of each scope seen, worked out once.
    styles: RefCell<HashMap<(Language, Scope), TokenStyle>>,
}

impl Theme {
    /// XSCode's own colors.
    pub fn palette() -> Theme {
        Theme {
            settings_id: PALETTE_THEME.to_owned(),
            kind: ThemeKind::Dark,
            colors: Colors::palette(),
            tokens: colors::syntax_tokens(),
            styles: RefCell::new(HashMap::new()),
        }
    }

    /// A VS Code theme.
    pub fn new(theme: &ColorTheme) -> Theme {
        Theme {
            settings_id: theme.settings_id.clone(),
            kind: theme.kind,
            colors: Colors::new(theme),
            tokens: theme.tokens.clone(),
            styles: RefCell::new(HashMap::new()),
        }
    }

    /// Text without a scope: in a file of a language, it still has the language's root scope,
    /// such as `source.rust`.
    pub fn plain(&self, language: Option<Language>) -> TokenStyle {
        match language {
            Some(language) => self.style(language, Scope::default()),
            None => self.style_of(&[]),
        }
    }

    /// A part of the text of a language.
    pub fn style(&self, language: Language, scope: Scope) -> TokenStyle {
        if let Some(style) = self.styles.borrow().get(&(language, scope)) {
            return *style;
        }
        let scopes = language.scopes(scope);
        let path: Vec<&str> = scopes.iter().map(String::as_str).collect();
        let style = self.style_of(&path);
        self.styles.borrow_mut().insert((language, scope), style);
        style
    }

    fn style_of(&self, path: &[&str]) -> TokenStyle {
        let style = self.tokens.style(path);
        TokenStyle {
            color: style.foreground.0,
            italic: style.font_style.italic(),
            bold: style.font_style.bold(),
            underline: style.font_style.underline(),
            strikethrough: style.font_style.strikethrough(),
        }
    }
}

struct ActiveTheme(Rc<Theme>);

impl Global for ActiveTheme {}

thread_local! {
    /// The default: XSCode's palette.
    static DEFAULT: Rc<Theme> = Rc::new(Theme::palette());
}

/// The theme in use: the default one until another is set.
pub fn active(cx: &App) -> Rc<Theme> {
    match cx.try_global::<ActiveTheme>() {
        Some(theme) => theme.0.clone(),
        None => DEFAULT.with(Rc::clone),
    }
}

/// The colors of the theme in use.
pub fn colors(cx: &App) -> Colors {
    active(cx).colors
}

/// Starts with the default theme, before anything is drawn.
pub fn install(cx: &mut App) {
    cx.set_global(ActiveTheme(DEFAULT.with(Rc::clone)));
}

/// Uses the theme `workbench.colorTheme` names, from the built-in themes and those in
/// `extensions`. A theme that is not there is the palette, as VS Code falls back to its default.
/// The error is for the user: the theme in use stays then.
pub fn use_theme(setting: &str, extensions: Option<&Path>, cx: &mut App) -> Result<(), String> {
    if active(cx).settings_id == setting {
        return Ok(());
    }
    let mut themes = built_in_themes();
    if let Some(folder) = extensions {
        themes.extend(extension_themes(folder));
    }
    let Some(entry) = find(&themes, setting) else {
        if active(cx).settings_id != PALETTE_THEME {
            cx.set_global(ActiveTheme(DEFAULT.with(Rc::clone)));
            cx.refresh_windows();
        }
        return Ok(());
    };
    if active(cx).settings_id == entry.settings_id {
        return Ok(());
    }
    let theme = entry
        .load()
        .map_err(|error| format!("Could not load the color theme '{}': {error}", entry.label))?;
    cx.set_global(ActiveTheme(Rc::new(Theme::new(&theme))));
    cx.refresh_windows();
    Ok(())
}
