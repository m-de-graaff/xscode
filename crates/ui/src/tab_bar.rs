//! The tab bar above the editor, with one tab: the file that is open, with its icon, its name and
//! a dot while it has unsaved changes. Tabs that close, move and split come in P22.
//!
//! Modern UI's connected tabs, from VS Code 1.150.0's `contrib/modernUI/browser/media/
//! connectedEditorTabs.css` and `tabs.css`: a 32 px strip, a row of 24 px tabs with 4 px above and
//! below less the 1 px line under the row; the active tab is a cap in the editor's color with a
//! 1 px line on its top and sides, 7 px corners at the top (`cornerRadius-medium` and the line),
//! and 7 px shoulders that curve into the line under the row, none left of the first tab. 6 px
//! before the icon (`tabs.css`), 16 px icons with 6 px after them (`iconlabel.css`), the 28 px
//! actions (`multieditortabscontrol.css`), at least 120 px wide.

use std::path::Path;

use gpui::{App, IntoElement, Window, div, prelude::*, px, rgba};
use theme::ItemKind;

use crate::colors::Colors;
use crate::file_icons;

pub const TAB_BAR_HEIGHT: f32 = 32.0;
const TAB_PADDING_LEFT: f32 = 6.0;
const TAB_MIN_WIDTH: f32 = 120.0;
const ICON_GAP: f32 = 6.0;
const ACTIONS_WIDTH: f32 = 28.0;
/// The dot of codicon `close-dirty`.
const DIRTY_DOT: f32 = 8.0;
const FONT_SIZE: f32 = 13.0;
/// The corners of the cap, and the shoulders beside it.
const CAP_RADIUS: f32 = 7.0;

/// What the tab shows of the open file.
pub struct TabInfo<'a> {
    /// The path, or only the name of a file that was never saved.
    pub path: &'a Path,
    pub dirty: bool,
    /// VS Code's language id of the file.
    pub language_id: &'a str,
}

pub fn tab_bar(
    tab: TabInfo,
    colors: &Colors,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let name = tab
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
    let icon = file_icons::icon(&item, window, cx).map(|icon| {
        div()
            .debug_selector(|| "tab-icon".into())
            .flex_none()
            .mr(px(ICON_GAP))
            .child(icon)
    });
    let actions = div()
        .flex_none()
        .w(px(ACTIONS_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .when(tab.dirty, |actions| {
            actions.child(
                div()
                    .debug_selector(|| "tab-dirty".into())
                    .size(px(DIRTY_DOT))
                    .rounded_full()
                    .bg(rgba(colors.tab_active_fg)),
            )
        });
    let border = colors.tab_connected_border;
    let cap = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(rgba(colors.editor_bg))
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(rgba(border))
        .rounded_t(px(CAP_RADIUS));
    // Right of the cap, the line under the row curves up into its side. The first tab has no
    // shoulder on its left.
    let shoulder = div()
        .debug_selector(|| "tab-shoulder-right".into())
        .absolute()
        .bottom_0()
        .left_full()
        .size(px(CAP_RADIUS))
        .bg(rgba(colors.editor_bg))
        .child(
            div()
                .size_full()
                .bg(rgba(colors.tabs_connected_bg))
                .border_b_1()
                .border_l_1()
                .border_color(rgba(border))
                .rounded_bl(px(CAP_RADIUS)),
        );
    let active_tab = div()
        .debug_selector(|| "tab".into())
        .relative()
        .flex_none()
        .min_w(px(TAB_MIN_WIDTH))
        .h_full()
        .child(cap)
        .child(shoulder)
        .child(
            div()
                .relative()
                .size_full()
                .pl(px(TAB_PADDING_LEFT))
                .flex()
                .flex_row()
                .items_center()
                .text_color(rgba(colors.tab_active_fg))
                .text_size(px(FONT_SIZE))
                .children(icon)
                .child(div().flex_1().whitespace_nowrap().child(name))
                .child(actions),
        );
    div()
        .debug_selector(|| "tab-bar".into())
        .relative()
        .flex_none()
        .w_full()
        .h(px(TAB_BAR_HEIGHT))
        .flex()
        .flex_row()
        .bg(rgba(colors.tabs_connected_bg))
        // The line under the row; the active tab covers it.
        .child(line(border).bottom_0())
        .child(active_tab)
}

/// A line of 1 px across an element, or nothing for a color of 0.
fn line(color: u32) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .w_full()
        .h(px(1.0))
        .when(color & 0xff != 0, |line| line.bg(rgba(color)))
}
