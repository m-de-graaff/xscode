//! The activity bar's items: Explorer and Search at the top, Manage at the bottom. Sizes from VS Code
//! 1.150.0 without Modern UI (`activitybarPart.ts`, `parts/activitybar/media/activityaction.css`):
//! 48 px items with 24 px icons, edge to edge; the active item with a 2 px line on the window's
//! side of it, in `activityBar.activeBorder`. Its icon, and the one under the mouse, in
//! `activityBar.foreground`, the others in `activityBar.inactiveForeground`.

use gpui::{Div, ParentElement, SharedString, Styled, div, prelude::*, px, rgba, svg};

use crate::colors::Colors;
use crate::icons;
use crate::layout::{ACTIVITY_BAR_WIDTH, Side};

pub const ITEM_SIZE: f32 = ACTIVITY_BAR_WIDTH;
const ICON_SIZE: f32 = 24.0;
const INDICATOR_WIDTH: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityItem {
    Explorer,
    Search,
    Manage,
}

impl ActivityItem {
    pub fn name(self) -> &'static str {
        match self {
            ActivityItem::Explorer => "activity-explorer",
            ActivityItem::Search => "activity-search",
            ActivityItem::Manage => "activity-manage",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            ActivityItem::Explorer => icons::FILES,
            ActivityItem::Search => icons::SEARCH,
            ActivityItem::Manage => icons::SETTINGS,
        }
    }
}

/// One item; `active` while its view is open. The bar is on `side` of the window.
pub fn item(
    activity: ActivityItem,
    active: bool,
    side: Side,
    colors: &Colors,
) -> gpui::Stateful<Div> {
    let name = activity.name();
    let group: SharedString = format!("{name}-group").into();
    let icon_fg = if active {
        colors.activity_item_active_fg
    } else {
        colors.activity_bar_fg
    };
    let hover_fg = colors.activity_item_active_fg;
    let indicator_name: SharedString = format!("{name}-indicator").into();
    let indicator = div()
        .debug_selector(move || indicator_name.to_string())
        .absolute()
        .top_0()
        .h_full()
        .w(px(INDICATOR_WIDTH))
        .map(|indicator| match side {
            Side::Left => indicator.left_0(),
            Side::Right => indicator.right_0(),
        })
        .bg(rgba(colors.activity_item_active_border));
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
        .when(active, |item| {
            item.bg(rgba(colors.activity_item_active_bg))
                .child(indicator)
        })
        .child(icon)
}

/// The column of items: `top` at the top, `bottom` at the bottom.
pub fn items(top: Vec<gpui::Stateful<Div>>, bottom: Vec<gpui::Stateful<Div>>) -> Div {
    let column = |items: Vec<_>| div().flex().flex_col().children(items);
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_between()
        .child(column(top))
        .child(column(bottom))
}
