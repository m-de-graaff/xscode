//! VS Code color themes (the workbench colors and the colors of TextMate scopes) and file icon
//! themes, built in and from extensions.

mod color;
mod color_theme;
mod defaults;
mod extensions;
mod icon_theme;
mod json;
mod lucide;
mod token_theme;

pub use color::Color;
pub use color_theme::{ColorTheme, ThemeKind};
pub use defaults::WORKBENCH_BACKGROUND;
pub use extensions::{
    DEFAULT_ICON_THEME, DEFAULT_THEME, IconThemeEntry, ThemeEntry, built_in_icon_themes,
    built_in_themes, extension_icon_themes, extension_themes, find, find_icon_theme,
};
pub use icon_theme::{FileIconTheme, IconId, IconImage, Item, ItemKind};
pub use token_theme::{FontStyle, Match, Style, TokenTheme};
