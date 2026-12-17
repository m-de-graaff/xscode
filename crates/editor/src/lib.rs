//! Editor rules that need no window: settings, layout, scrolling and how a line is shown. Later
//! also cursors, selections, find and replace, and word wrap over a `buffer`.

mod display;
mod layout;
mod options;

pub use display::display_text;
pub use layout::{EditorLayout, LayoutInput};
pub use options::{EditorOptions, FontOptions};
