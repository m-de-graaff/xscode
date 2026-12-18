//! The color theme of the app.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, Global};
use syntax::{Language, Scope};
use theme::{ColorTheme, DEFAULT_THEME, TokenTheme, built_in_themes, find};

use crate::colors::Colors;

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
    pub colors: Colors,
    tokens: TokenTheme,
    /// The style of each scope seen, worked out once.
    styles: RefCell<HashMap<(Language, Scope), TokenStyle>>,
}

impl Theme {
    pub fn new(theme: &ColorTheme) -> Theme {
        Theme {
            colors: Colors::new(theme),
            tokens: theme.tokens.clone(),
            styles: RefCell::new(HashMap::new()),
        }
    }

    /// Text without a scope.
    pub fn plain(&self) -> TokenStyle {
        self.style_of(&[])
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
    /// The default theme, read once.
    static DEFAULT: Rc<Theme> = {
        let theme = find(&built_in_themes(), DEFAULT_THEME)
            .and_then(|entry| entry.load().ok())
            .expect("the built-in default theme loads");
        Rc::new(Theme::new(&theme))
    };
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
