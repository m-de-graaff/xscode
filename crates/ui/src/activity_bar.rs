//! The activity bar's items: Explorer at the top, Manage at the bottom. Sizes from VS Code
//! 1.150.0 with Modern UI (`activitybarPart.ts`, `contrib/modernUI/browser/media/activityBar.css`):
//! 36 px items with 24 px icons, 8 px apart and 3 px in from the card's border; the active item,
//! and the one under the mouse, on a 32 px pill with 4 px corners, 2 px in from the item's left.

use gpui::{Div, ParentElement, SharedString, Styled, div, prelude::*, px, rgba, svg};

use crate::colors::Colors;
use crate::icons;

pub const ITEM_SIZE: f32 = 36.0;
const ICON_SIZE: f32 = 24.0;
const ITEM_GAP: f32 = 8.0;
/// Between the card's border and the first and last items.
const PADDING: f32 = 3.0;
const PILL_SIZE: f32 = 32.0;
const PILL_INSET: f32 = 2.0;
const PILL_RADIUS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityItem {
    Explorer,
    Manage,
}

impl ActivityItem {
    pub fn name(self) -> &'static str {
        match self {
            ActivityItem::Explorer => "activity-explorer",
            ActivityItem::Manage => "activity-manage",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            ActivityItem::Explorer => icons::FILES,
            ActivityItem::Manage => icons::SETTINGS,
        }
    }
}

/// One item; `active` while its view is open.
pub fn item(activity: ActivityItem, active: bool, colors: &Colors) -> gpui::Stateful<Div> {
    let name = activity.name();
    let group: SharedString = format!("{name}-group").into();
    let (pill_bg, icon_fg) = if active {
        (
            colors.activity_item_active_bg,
            colors.activity_item_active_fg,
        )
    } else {
        (0, colors.activity_bar_fg)
    };
    let hover_bg = colors.activity_item_hover_bg;
    let hover_fg = colors.activity_item_hover_fg;
    let pill_name: SharedString = format!("{name}-pill").into();
    let pill = div()
        .debug_selector(move || pill_name.to_string())
        .absolute()
        .top_0()
        .left(px(PILL_INSET))
        .size(px(PILL_SIZE))
        .rounded(px(PILL_RADIUS))
        .bg(rgba(pill_bg))
        .when(!active, |pill| {
            pill.group_hover(group.clone(), move |style| style.bg(rgba(hover_bg)))
        });
    let icon = svg()
        .relative()
        .data(activity.icon().as_bytes())
        .size(px(ICON_SIZE))
        .text_color(rgba(icon_fg))
        .when(!active, |icon| {
            icon.group_hover(group.clone(), move |style| style.text_color(rgba(hover_fg)))
        });
    div()
        .id(name)
        .debug_selector(move || name.into())
        .group(group.clone())
        .relative()
        .flex_none()
        .size(px(ITEM_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .child(pill)
        .child(icon)
}

/// The column of items, inside the card: `top` at the top, `bottom` at the bottom.
pub fn items(top: Vec<gpui::Stateful<Div>>, bottom: Vec<gpui::Stateful<Div>>) -> Div {
    let column = |items: Vec<_>| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(ITEM_GAP))
            .children(items)
    };
    div()
        .size_full()
        .py(px(PADDING))
        .flex()
        .flex_col()
        .justify_between()
        .items_center()
        .child(column(top))
        .child(column(bottom))
}
