//! VS Code color themes: the workbench colors and the colors of TextMate scopes, from VS Code's
//! own themes and from extensions.

mod color;
mod color_theme;
mod defaults;
mod extensions;
mod json;
mod token_theme;

pub use color::Color;
pub use color_theme::{ColorTheme, ThemeKind};
pub use extensions::{DEFAULT_THEME, ThemeEntry, built_in_themes, extension_themes, find};
pub use token_theme::{FontStyle, Match, Style, TokenTheme};
