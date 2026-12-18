//! The custom title bar: a drag area with the window title, and the caption buttons.
//!
//! VS Code 1.150.0 draws its own title bar on Windows (`titlebarPart.ts`, 35 px high; buttons
//! 46 px wide in `titlebarpart.css`). Its buttons are the system's, through Electron's window
//! controls overlay; these have icons of their own. Clicks on the buttons and the drag area are
//! handled by Windows itself: GPUI answers `WM_NCHITTEST` with the matching `HT*` code for each
//! `WindowControlArea`, which also gives the drag area double-click to maximize and the maximize
//! button Windows 11's snap layouts.

use gpui::{SharedString, Window, WindowControlArea, div, prelude::*, px, rgba, svg};

use crate::colors::{CAPTION_CLOSE_HOVER_BG, CAPTION_CLOSE_HOVER_FG, Colors};
use crate::layout::TITLE_BAR_HEIGHT;

const CAPTION_BUTTON_WIDTH: f32 = 46.0;

/// The size of the caption icons, and the width of their lines: the same as Windows' own.
const ICON_SIZE: f32 = 10.0;
const ICON_LINE: f32 = 1.0;

#[derive(Clone, Copy)]
enum Icon {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Icon {
    /// The icon as an SVG, and its size in device pixels. The shapes are Lucide's minus, square,
    /// copy and x (`icons/LICENSE-LUCIDE`). Scaled down as they are, their lines fall between
    /// pixels and blur, so they are drawn here on whole device pixels for the display's scale.
    fn svg(self, scale: f32) -> (String, f32) {
        let size = (ICON_SIZE * scale).round();
        let line = (ICON_LINE * scale).round().max(1.0);
        // Centres of the lines along the edges.
        let (near, far) = (line / 2.0, size - line / 2.0);
        let radius = scale.round().max(1.0);
        let shape = match self {
            Icon::Minimize => {
                let y = ((size - line) / 2.0).ceil() + near;
                format!(r#"<path d="M0 {y}H{size}"/>"#)
            }
            Icon::Maximize => {
                let side = far - near;
                format!(
                    r#"<rect x="{near}" y="{near}" width="{side}" height="{side}" rx="{radius}"/>"#
                )
            }
            Icon::Restore => {
                // Two squares, the front one lower and to the right. The back one stops before it.
                let offset = (size * 0.3).round();
                let side = far - near - offset;
                let (front, back) = (near + offset, near + side);
                let (start, end) = (near + radius, back - radius);
                format!(
                    r#"<rect x="{front}" y="{front}" width="{side}" height="{side}" rx="{radius}"/><path d="M{start} {back}A{radius} {radius} 0 0 1 {near} {end}V{start}A{radius} {radius} 0 0 1 {start} {near}H{end}A{radius} {radius} 0 0 1 {back} {start}"/>"#
                )
            }
            Icon::Close => {
                format!(r#"<path d="M{near} {near}L{far} {far}M{far} {near}L{near} {far}"/>"#)
            }
        };
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" fill="none" stroke="#000" stroke-width="{line}">{shape}</svg>"##
        );
        (svg, size)
    }
}

pub fn title_bar(title: SharedString, colors: &Colors, window: &Window) -> impl IntoElement {
    let (bg, fg) = if window.is_window_active() {
        (colors.title_bar_bg, colors.title_bar_fg)
    } else {
        (colors.title_bar_inactive_bg, colors.title_bar_inactive_fg)
    };
    let scale = window.scale_factor();
    let maximize = if window.is_maximized() {
        Icon::Restore
    } else {
        Icon::Maximize
    };

    div()
        .debug_selector(|| "title-bar".into())
        .flex_none()
        .flex()
        .flex_row()
        .w_full()
        .h(px(TITLE_BAR_HEIGHT))
        .bg(rgba(bg))
        .text_color(rgba(fg))
        .border_b_1()
        .border_color(rgba(colors.title_bar_border))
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
                .child(title),
        )
        .child(caption_button(
            "caption-min",
            Icon::Minimize,
            WindowControlArea::Min,
            (fg, colors.caption_hover_bg),
            scale,
            false,
        ))
        .child(caption_button(
            "caption-max",
            maximize,
            WindowControlArea::Max,
            (fg, colors.caption_hover_bg),
            scale,
            false,
        ))
        .child(caption_button(
            "caption-close",
            Icon::Close,
            WindowControlArea::Close,
            (fg, colors.caption_hover_bg),
            scale,
            true,
        ))
}

fn caption_button(
    id: &'static str,
    icon: Icon,
    area: WindowControlArea,
    (fg, hover): (u32, u32),
    scale: f32,
    close: bool,
) -> impl IntoElement {
    let (icon, size) = icon.svg(scale);
    div()
        .id(id)
        .group(id)
        .debug_selector(move || id.into())
        .window_control_area(area)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(CAPTION_BUTTON_WIDTH))
        .h_full()
        .hover(move |style| {
            if close {
                style.bg(rgba(CAPTION_CLOSE_HOVER_BG))
            } else {
                style.bg(rgba(hover))
            }
        })
        .child(
            svg()
                .data(icon.as_bytes())
                .size(px(size / scale))
                // An svg does not take over the colour of the element around it.
                .text_color(rgba(fg))
                .when(close, |icon| {
                    icon.group_hover(id, |style| style.text_color(rgba(CAPTION_CLOSE_HOVER_FG)))
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_lines_cover_whole_device_pixels() {
        for (scale, size, line, path) in [
            (1.0, 10.0, 1, "M0 5.5H10"),
            (1.25, 13.0, 1, "M0 6.5H13"),
            (1.5, 15.0, 2, "M0 8H15"),
            (2.0, 20.0, 2, "M0 10H20"),
        ] {
            let (svg, actual) = Icon::Minimize.svg(scale);
            assert_eq!(actual, size);
            assert!(svg.contains(path), "{scale}: {svg}");
            assert!(svg.contains(&format!("stroke-width=\"{line}\"")), "{svg}");
        }
    }
}
