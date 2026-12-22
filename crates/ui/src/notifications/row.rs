//! A notification as a row: VS Code 1.150.0's `NotificationRenderer` and
//! `NotificationTemplateRenderer` in `notificationsViewer.ts`, its height from
//! `NotificationsListDelegate`, and its sizes from `media/notificationsList.css` and
//! `notificationsActions.css` (MIT, Copyright (c) Microsoft Corporation). A row is 42 px: 10 px
//! above and below a 22 px line with the severity's icon, the message and, under the mouse or
//! while expanded, the toolbar (expand or collapse, close). Expanded, the message wraps, and a
//! second row of 42 px shows the source and the buttons. A 2 px bar along the bottom shows the
//! progress.

use std::ops::Range;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Context, HighlightStyle, InteractiveText, IntoElement,
    SharedString, StyledText, Window, div, prelude::*, px, rgba, svg,
};
use settings::NotificationsPosition;

use crate::colors::Colors;
use crate::icons;
use crate::notifications::Notifications;
use crate::notifications::model::{Item, ItemId, Node, Severity};

/// `NotificationsListDelegate.ROW_HEIGHT` and `LINE_HEIGHT`.
pub const ROW_HEIGHT: f32 = 42.0;
pub const LINE_HEIGHT: f32 = 22.0;
/// The width VS Code measures a message at: the notifications' widest.
const MEASURE_WIDTH: f32 = 450.0;
const PADDING_X: f32 = 5.0;
const PADDING_Y: f32 = 10.0;
const ICON_WIDTH: f32 = 16.0;
const ICON_MARGIN: f32 = 4.0;
const ACTION_SIZE: f32 = 22.0;
const ACTION_ICON: f32 = 16.0;
const ACTION_MARGIN: f32 = 4.0;
const FONT_SIZE: f32 = 13.0;
const SOURCE_FONT_SIZE: f32 = 12.0;
/// `.monaco-text-button`: 4 px by 8 px inside, a 1 px border, 16 px lines of 12 px text; 4 px
/// by 5 px around it.
const BUTTON_PADDING_X: f32 = 8.0;
const BUTTON_PADDING_Y: f32 = 4.0;
const BUTTON_MARGIN_X: f32 = 5.0;
const BUTTON_MARGIN_Y: f32 = 4.0;
const BUTTON_LINE: f32 = 16.0;
const BUTTON_RADIUS: f32 = 4.0;
const PROGRESS_HEIGHT: f32 = 2.0;
/// The moving part of a progress bar without a total: 2% of it, across in 4 s
/// (`progressbar.css`).
const PROGRESS_BIT: f32 = 0.02;
const PROGRESS_DURATION: Duration = Duration::from_secs(4);

/// What a row needs from the text before it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowLayout {
    /// The message's lines, wrapped as when expanded.
    pub lines: usize,
}

impl RowLayout {
    /// The message is longer than its line, so it can be expanded.
    pub fn overflows(&self) -> bool {
        self.lines > 1
    }
}

/// The buttons of the toolbar: `computePreferredHeight` counts them to know the message's
/// width.
fn toolbar_actions(item: &Item) -> usize {
    usize::from(!item.has_active_progress())
        + usize::from(item.can_collapse())
        + usize::from(!item.actions.secondary.is_empty())
}

/// Wraps the message as `computePreferredHeight` does: at 450 px less the padding, the icon and
/// the toolbar.
pub fn measure(item: &Item, window: &mut Window) -> RowLayout {
    let actions = toolbar_actions(item) as f32;
    let width = MEASURE_WIDTH - (10.0 + 30.0 + actions * 30.0 - (actions - 1.0).max(0.0) * 4.0);
    let text: SharedString = item.message.to_string().into();
    let run = window.text_style().to_run(text.len());
    let lines = window
        .text_system()
        .shape_text(text, px(FONT_SIZE), &[run], Some(px(width)), None)
        .map(|lines| {
            lines
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum()
        })
        .unwrap_or(1);
    RowLayout { lines }
}

/// `NotificationsListDelegate.getHeight`: one row; expanded, the message's other lines, and a
/// second row for the source and the buttons.
pub fn height(item: &Item, layout: RowLayout) -> f32 {
    if !item.expanded() {
        return ROW_HEIGHT;
    }
    let mut height = ROW_HEIGHT + LINE_HEIGHT * layout.lines.saturating_sub(1) as f32;
    if item.source.is_some() || !item.actions.primary.is_empty() {
        height += ROW_HEIGHT;
    }
    height
}

/// Whether the expand or collapse button shows: when collapsing is possible and there is
/// something more to show (`renderSecondaryActions`).
fn shows_expand_collapse(item: &Item, layout: RowLayout) -> bool {
    item.can_collapse() && (item.expanded() || item.source.is_some() || layout.overflows())
}

fn part(part: &str, id: ItemId) -> SharedString {
    format!("notification-{part}-{}", id.0).into()
}

fn severity_icon(severity: Severity, colors: &Colors) -> (&'static str, u32) {
    match severity {
        Severity::Info => (icons::INFO, colors.notifications_info_icon),
        Severity::Warning => (icons::WARNING, colors.notifications_warning_icon),
        Severity::Error => (icons::ERROR, colors.notifications_error_icon),
    }
}

/// A notification's row, `width` wide.
pub fn row(
    item: &Item,
    layout: RowLayout,
    toolbar: bool,
    focused: bool,
    position: NotificationsPosition,
    colors: &Colors,
    cx: &mut Context<Notifications>,
) -> AnyElement {
    let id = item.id;
    let expanded = item.expanded();
    let (icon, icon_color) = severity_icon(item.severity, colors);
    let icon = div()
        .debug_selector(move || part("icon", id).into())
        .flex_none()
        .w(px(ICON_WIDTH))
        .h(px(LINE_HEIGHT))
        .mx(px(ICON_MARGIN))
        .flex()
        .items_center()
        .child(
            svg()
                .data(icon.as_bytes())
                .size(px(ICON_WIDTH))
                .text_color(rgba(icon_color)),
        );
    let message = div()
        .debug_selector(move || part("message", id).into())
        .flex_1()
        .min_w_0()
        .line_height(px(LINE_HEIGHT))
        .when(!expanded, |message| message.truncate())
        .child(message_text(item, colors, cx));
    let main = div()
        .flex()
        .flex_row()
        .flex_1()
        .child(icon)
        .child(message)
        .when(toolbar || expanded, |main| {
            main.child(toolbar_buttons(item, layout, position, colors, cx))
        });
    let details = expanded.then(|| details_row(item, colors, cx));
    div()
        .relative()
        .size_full()
        .px(px(PADDING_X))
        .py(px(PADDING_Y))
        .flex()
        .flex_col()
        .child(main)
        .children(details)
        .children(progress_bar(item, colors))
        // `.monaco-list:focus .monaco-list-row.focused`: a 1 px outline inside the row.
        .when(focused && colors.list_focus_outline & 0xff != 0, |row| {
            row.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .border_1()
                    .border_color(rgba(colors.list_focus_outline)),
            )
        })
        .into_any_element()
}

/// The message, with its links in their color; a click on one opens it.
fn message_text(item: &Item, colors: &Colors, cx: &mut Context<Notifications>) -> AnyElement {
    let id = item.id;
    let mut text = String::new();
    let mut links: Vec<Range<usize>> = Vec::new();
    for node in &item.message.nodes {
        let start = text.len();
        match node {
            Node::Text(value) => text.push_str(value),
            Node::Link(link) => {
                text.push_str(&link.label);
                links.push(start..text.len());
            }
        }
    }
    if links.is_empty() {
        return SharedString::from(text).into_any_element();
    }
    let link_color = colors.notification_link_fg;
    let styled = StyledText::new(text).with_highlights(links.iter().map(|range| {
        (
            range.clone(),
            HighlightStyle {
                color: Some(rgba(link_color).into()),
                ..HighlightStyle::default()
            },
        )
    }));
    let this = cx.weak_entity();
    InteractiveText::new(part("text", id), styled)
        .on_click(links, move |index, _, cx| {
            let _ = this.update(cx, |notifications, cx| {
                notifications.open_link(id, index, cx)
            });
        })
        .into_any_element()
}

/// The toolbar at the end of the first row: expand or collapse, and close unless the progress
/// runs. Each 22 px button has 4 px after it, the first 4 px before it too.
fn toolbar_buttons(
    item: &Item,
    layout: RowLayout,
    position: NotificationsPosition,
    colors: &Colors,
    cx: &mut Context<Notifications>,
) -> AnyElement {
    let id = item.id;
    let top = position == NotificationsPosition::TopRight;
    let mut buttons = Vec::new();
    if shows_expand_collapse(item, layout) {
        if item.expanded() {
            let icon = if top {
                icons::CHEVRON_UP
            } else {
                icons::CHEVRON_DOWN
            };
            buttons.push(
                action_button(part("collapse", id), icon, colors)
                    .on_click(
                        cx.listener(move |notifications, _, _, cx| notifications.collapse(id, cx)),
                    )
                    .into_any_element(),
            );
        } else {
            let icon = if top {
                icons::CHEVRON_DOWN
            } else {
                icons::CHEVRON_UP
            };
            buttons.push(
                action_button(part("expand", id), icon, colors)
                    .on_click(
                        cx.listener(move |notifications, _, _, cx| notifications.expand(id, cx)),
                    )
                    .into_any_element(),
            );
        }
    }
    if !item.has_active_progress() {
        buttons.push(
            action_button(part("close", id), icons::CLOSE, colors)
                .on_click(cx.listener(move |notifications, _, _, cx| notifications.close(id, cx)))
                .into_any_element(),
        );
    }
    div()
        .flex_none()
        .h(px(ACTION_SIZE))
        .pl(px(ACTION_MARGIN))
        .flex()
        .flex_row()
        .children(buttons)
        .into_any_element()
}

fn action_button(
    name: SharedString,
    icon: &'static str,
    colors: &Colors,
) -> gpui::Stateful<gpui::Div> {
    let hover = colors.toolbar_hover;
    let selector = name.clone();
    div()
        .id(name)
        .debug_selector(move || selector.to_string())
        .flex_none()
        .size(px(ACTION_SIZE))
        .mr(px(ACTION_MARGIN))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(rgba(hover)))
        .child(
            svg()
                .data(icon.as_bytes())
                .size(px(ACTION_ICON))
                .text_color(rgba(colors.icon)),
        )
}

/// The second row, while expanded: the source at the start, the buttons at the end.
fn details_row(item: &Item, colors: &Colors, cx: &mut Context<Notifications>) -> AnyElement {
    let id = item.id;
    let source = item.source_label().map(|label| {
        div()
            .debug_selector(move || part("source", id).into())
            .text_size(px(SOURCE_FONT_SIZE))
            .truncate()
            .child(SharedString::from(format!("Source: {label}")))
    });
    let buttons: Vec<AnyElement> = item
        .actions
        .primary
        .iter()
        .enumerate()
        .map(|(index, action)| {
            let (bg, fg, hover, border) = if index == 0 {
                (
                    colors.button_bg,
                    colors.button_fg,
                    colors.button_hover_bg,
                    colors.button_border,
                )
            } else {
                (
                    colors.button_secondary_bg,
                    colors.button_secondary_fg,
                    colors.button_secondary_hover_bg,
                    colors.button_secondary_border,
                )
            };
            let name: SharedString = format!("notification-button-{}-{index}", id.0).into();
            let selector = name.clone();
            div()
                .id(name)
                .debug_selector(move || selector.to_string())
                .flex_none()
                .mx(px(BUTTON_MARGIN_X))
                .my(px(BUTTON_MARGIN_Y))
                .px(px(BUTTON_PADDING_X))
                .py(px(BUTTON_PADDING_Y))
                .border_1()
                .border_color(rgba(border))
                .rounded(px(BUTTON_RADIUS))
                .bg(rgba(bg))
                .text_color(rgba(fg))
                .text_size(px(SOURCE_FONT_SIZE))
                .line_height(px(BUTTON_LINE))
                .truncate()
                .when(!action.enabled, |button| button.opacity(0.4))
                .when(action.enabled, |button| {
                    button.hover(move |style| style.bg(rgba(hover)))
                })
                .child(SharedString::from(action.label.clone()))
                .on_click(cx.listener(move |notifications, _, _, cx| {
                    notifications.run_button(id, index, cx)
                }))
                .into_any_element()
        })
        .collect();
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .pl(px(PADDING_X))
        .overflow_hidden()
        .child(div().flex_1().min_w_0().children(source))
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .overflow_hidden()
                .children(buttons),
        )
        .into_any_element()
}

/// The bar along the bottom while the progress runs: as far as it is with a total, a part that
/// moves across without one.
fn progress_bar(item: &Item, colors: &Colors) -> Option<AnyElement> {
    if !item.has_active_progress() {
        return None;
    }
    let state = item.progress()?;
    let id = item.id;
    let bar = div()
        .debug_selector(move || part("progress", id).into())
        .absolute()
        .bottom_0()
        .h(px(PROGRESS_HEIGHT))
        .bg(rgba(colors.progress_bar_bg));
    if state.infinite {
        return Some(
            bar.left_0()
                .w(gpui::relative(PROGRESS_BIT))
                .with_animation(
                    ("notification-progress", id.0),
                    Animation::new(PROGRESS_DURATION).repeat(),
                    |bar, delta| bar.left(gpui::relative(delta * (1.0 - PROGRESS_BIT))),
                )
                .into_any_element(),
        );
    }
    let total = state.total.unwrap_or(100).max(1) as f32;
    let worked = (state.worked.unwrap_or(0) as f32 / total).min(1.0);
    Some(bar.left_0().w(gpui::relative(worked)).into_any_element())
}
