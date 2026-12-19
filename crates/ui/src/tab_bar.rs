//! The tab bar above the editor, with one tab: the file that is open, with its icon, its name and
//! a dot while it has unsaved changes. Sizes from VS Code 1.150.0's
//! `src/vs/workbench/browser/parts/editor/media/multieditortabscontrol.css` (`.tab` 35 px high,
//! 10 px before the icon, at least 120 px wide; `.tab-actions` 28 px) and
//! `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after them). Tabs that
//! close, move and split come in P22.

use std::path::Path;

use gpui::{App, IntoElement, Window, div, prelude::*, px, rgba};
use theme::ItemKind;

use crate::colors::Colors;
use crate::file_icons;

pub const TAB_BAR_HEIGHT: f32 = 35.0;
const TAB_PADDING_LEFT: f32 = 10.0;
const TAB_MIN_WIDTH: f32 = 120.0;
const ICON_GAP: f32 = 6.0;
const ACTIONS_WIDTH: f32 = 28.0;
/// The dot of codicon `close-dirty`.
const DIRTY_DOT: f32 = 8.0;
const FONT_SIZE: f32 = 13.0;

/// What the tab shows of the open file.
pub struct TabInfo<'a> {
    /// The path, or only the name of a file that was never saved.
    pub path: &'a Path,
    pub dirty: bool,
    /// VS Code's language id of the file.
    pub language_id: &'a str,
    /// Another program deleted the file: the name is struck through in `list.errorForeground`,
    /// VS Code's decoration of an orphaned file (`textFileService.ts`).
    pub deleted: bool,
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
    let active_tab = div()
        .debug_selector(|| "tab".into())
        .relative()
        .flex_none()
        .min_w(px(TAB_MIN_WIDTH))
        .h_full()
        .pl(px(TAB_PADDING_LEFT))
        .flex()
        .flex_row()
        .items_center()
        .bg(rgba(colors.tab_active_bg))
        .text_color(rgba(colors.tab_active_fg))
        .text_size(px(FONT_SIZE))
        .border_r_1()
        .border_color(rgba(colors.tab_border))
        .children(icon)
        .child(
            div()
                .debug_selector(|| "tab-name".into())
                .flex_1()
                .whitespace_nowrap()
                .when(tab.deleted, |name| {
                    name.line_through()
                        .when(colors.list_error_fg & 0xff != 0, |name| {
                            name.text_color(rgba(colors.list_error_fg))
                        })
                })
                .child(name),
        )
        .child(actions)
        // Over the tab, as VS Code draws them: a line at the top and at the bottom.
        .child(line(colors.tab_active_border_top).top_0())
        .child(line(colors.tab_active_border).bottom_0());
    div()
        .debug_selector(|| "tab-bar".into())
        .relative()
        .flex_none()
        .w_full()
        .h(px(TAB_BAR_HEIGHT))
        .flex()
        .flex_row()
        .bg(rgba(colors.tabs_bg))
        // Under the tab: the active tab joins the editor.
        .child(line(colors.tabs_border).bottom_0())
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
