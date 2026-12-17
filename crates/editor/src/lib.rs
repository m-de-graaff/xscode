//! Editor rules that need no window: settings, layout, scrolling and how a line is shown. Later
//! also cursors, selections, find and replace, and word wrap over a `buffer`.

mod display;
mod layout;
mod options;
mod scroll;
mod scrollbar;

pub use display::{MAX_LINE_CHARS, display_text};
pub use layout::{EditorLayout, LayoutInput};
pub use options::{EditorOptions, FontOptions};
pub use scroll::{Scroll, ScrollSize, visible_lines, wheel_pixels, wheel_scroll};
pub use scrollbar::Scrollbar;
