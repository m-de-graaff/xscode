//! The tab bar above the editor: a tab per file of the group, each with its icon, its name and a dot
//! while it has unsaved changes; a click shows the file. Sizes from VS Code 1.150.0's
//! `src/vs/workbench/browser/parts/editor/media/multieditortabscontrol.css` (`.tab` 35 px high,
//! 10 px before the icon, at least 120 px wide; `.tab-actions` 28 px) and
//! `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after them).

use std::path::Path;

use gpui::{Context, IntoElement, Window, div, prelude::*, px, rgba};
use theme::ItemKind;

use crate::colors::Colors;
use crate::editors::part::DocId;
use crate::file_icons;
use crate::shell::Shell;

pub const TAB_BAR_HEIGHT: f32 = 35.0;
const TAB_PADDING_LEFT: f32 = 10.0;
const TAB_MIN_WIDTH: f32 = 120.0;
const ICON_GAP: f32 = 6.0;
const ACTIONS_WIDTH: f32 = 28.0;
/// The dot of codicon `close-dirty`.
const DIRTY_DOT: f32 = 8.0;
const FONT_SIZE: f32 = 13.0;

/// What a tab shows of its file.
pub struct TabInfo<'a> {
    pub id: DocId,
    /// The path, or only the name of a file that was never saved.
    pub path: &'a Path,
    /// What the tab reads.
    pub label: String,
    pub active: bool,
    pub dirty: bool,
    /// VS Code's language id of the file.
    pub language_id: &'a str,
    /// Another program deleted the file: the name is struck through in `list.errorForeground`,
    /// VS Code's decoration of an orphaned file (`textFileService.ts`).
    pub deleted: bool,
}

pub fn tab_bar(
    tabs: Vec<TabInfo>,
    colors: &Colors,
    window: &Window,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let tabs: Vec<_> = tabs
        .into_iter()
        .map(|info| tab(info, colors, window, cx))
        .collect();
    div()
        .debug_selector(|| "tab-bar".into())
        .relative()
        .flex_none()
        .w_full()
        .h(px(TAB_BAR_HEIGHT))
        .flex()
        .flex_row()
        .bg(rgba(colors.tabs_bg))
        // Under the tabs: the active tab joins the editor.
        .child(line(colors.tabs_border).bottom_0())
        .children(tabs)
}

fn tab(
    tab: TabInfo,
    colors: &Colors,
    window: &Window,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let label = tab.label.clone();
    let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
    let icon_name = format!("tab-icon-{label}");
    let icon = file_icons::icon(&item, window, cx).map(|icon| {
        div()
            .debug_selector(move || icon_name)
            .flex_none()
            .mr(px(ICON_GAP))
            .child(icon)
    });
    let (bg, fg) = if tab.active {
        (colors.tab_active_bg, colors.tab_active_fg)
    } else {
        (colors.tab_inactive_bg, colors.tab_inactive_fg)
    };
    let dirty_name = format!("tab-dirty-{label}");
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
                    .debug_selector(move || dirty_name)
                    .size(px(DIRTY_DOT))
                    .rounded_full()
                    .bg(rgba(fg)),
            )
        });
    let id = tab.id;
    let tab_name = format!("tab-{label}");
    let name_name = format!("tab-name-{label}");
    div()
        .id(gpui::ElementId::Integer(id))
        .debug_selector(move || tab_name)
        .relative()
        .flex_none()
        .min_w(px(TAB_MIN_WIDTH))
        .h_full()
        .pl(px(TAB_PADDING_LEFT))
        .flex()
        .flex_row()
        .items_center()
        .bg(rgba(bg))
        .text_color(rgba(fg))
        .text_size(px(FONT_SIZE))
        .border_r_1()
        .border_color(rgba(colors.tab_border))
        .on_click(cx.listener(move |shell, _, window, cx| {
            shell.activate_editor(id, true, window, cx);
        }))
        .children(icon)
        .child(
            div()
                .debug_selector(move || name_name)
                .flex_1()
                .whitespace_nowrap()
                .when(tab.deleted, |name| {
                    name.line_through()
                        .when(colors.list_error_fg & 0xff != 0, |name| {
                            name.text_color(rgba(colors.list_error_fg))
                        })
                })
                .child(label),
        )
        .child(actions)
        // Over the active tab, as VS Code draws them: a line at the top and at the bottom.
        .when(tab.active, |tab| {
            tab.child(line(colors.tab_active_border_top).top_0())
                .child(line(colors.tab_active_border).bottom_0())
        })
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
