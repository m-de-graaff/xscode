//! The custom title bar: a drag area with the window title, and the caption buttons.
//!
//! VS Code 1.150.0 draws its own title bar on Windows (`titlebarPart.ts`, 35 px high; buttons
//! 46 px wide in `titlebarpart.css`). Its buttons are the system's, through Electron's window
//! controls overlay; these use the same glyphs. Clicks on the buttons and the drag area are
//! handled by Windows itself: GPUI answers `WM_NCHITTEST` with the matching `HT*` code for each
//! `WindowControlArea`, which also gives the drag area double-click to maximize and the maximize
//! button Windows 11's snap layouts.

use gpui::{Window, WindowControlArea, div, prelude::*, px, rgb, rgba};

use crate::colors;
use crate::layout::TITLE_BAR_HEIGHT;

const CAPTION_BUTTON_WIDTH: f32 = 46.0;

/// Ships with Windows 11. These are its caption glyphs (ChromeMinimize, ChromeMaximize,
/// ChromeRestore, ChromeClose).
const ICON_FONT: &str = "Segoe Fluent Icons";
const MINIMIZE: &str = "\u{E921}";
const MAXIMIZE: &str = "\u{E922}";
const RESTORE: &str = "\u{E923}";
const CLOSE: &str = "\u{E8BB}";

pub fn title_bar(window: &Window) -> impl IntoElement {
    let (bg, fg) = if window.is_window_active() {
        (colors::TITLE_BAR_BG, colors::TITLE_BAR_FG)
    } else {
        (colors::TITLE_BAR_INACTIVE_BG, colors::TITLE_BAR_INACTIVE_FG)
    };
    let maximize = if window.is_maximized() {
        RESTORE
    } else {
        MAXIMIZE
    };

    div()
        .debug_selector(|| "title-bar".into())
        .flex_none()
        .flex()
        .flex_row()
        .w_full()
        .h(px(TITLE_BAR_HEIGHT))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .border_b_1()
        .border_color(rgb(colors::BORDER))
        .child(
            div()
                .id("title-drag")
                .debug_selector(|| "title-drag".into())
                .window_control_area(WindowControlArea::Drag)
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                // Not `window.window_title()`: GPUI 0.3.0's Windows backend does not implement
                // `get_title` and returns "".
                .child(crate::WINDOW_TITLE),
        )
        .child(caption_button(
            "caption-min",
            MINIMIZE,
            WindowControlArea::Min,
            false,
        ))
        .child(caption_button(
            "caption-max",
            maximize,
            WindowControlArea::Max,
            false,
        ))
        .child(caption_button(
            "caption-close",
            CLOSE,
            WindowControlArea::Close,
            true,
        ))
}

fn caption_button(
    id: &'static str,
    glyph: &'static str,
    area: WindowControlArea,
    close: bool,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .window_control_area(area)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(CAPTION_BUTTON_WIDTH))
        .h_full()
        .font_family(ICON_FONT)
        .text_size(px(10.0))
        .hover(move |style| {
            if close {
                style
                    .bg(rgb(colors::CAPTION_CLOSE_HOVER_BG))
                    .text_color(rgb(colors::CAPTION_CLOSE_HOVER_FG))
            } else {
                style.bg(rgba(colors::CAPTION_HOVER_BG))
            }
        })
        .child(glyph)
}
