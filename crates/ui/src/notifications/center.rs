//! The notification center: VS Code 1.150.0's `notificationsCenter.ts` and
//! `media/notificationsCenter.css`, and the status bar's bell, `notificationsStatus.ts` (MIT,
//! Copyright (c) Microsoft Corporation). The center shows every notification, newest first, below
//! a 35 px header with its title and its actions, 7 px from the window's side and above the status
//! bar; the bell at the end of the status bar shows and hides it, with a dot while there are new
//! ones.

use gpui::{
    AnyElement, BoxShadow, Context, IntoElement, SharedString, Window, div, point, prelude::*, px,
    rgba, svg,
};
use settings::{NotificationsPosition, Value};

use crate::active_theme;
use crate::colors::Colors;
use crate::context_menu::{MenuItem, entries};
use crate::icons;
use crate::layout::TITLE_BAR_HEIGHT;
use crate::notifications::{Notifications, NotificationsEvent, row};
use crate::shell::Shell;
use crate::status_bar::{Side, StatusItem};

/// `NotificationsCenter.MAX_DIMENSIONS`.
const MAX_WIDTH: f32 = 450.0;
const MAX_HEIGHT: f32 = 400.0;
const HEADER_HEIGHT: f32 = 35.0;
/// From the window's side, and from the status bar (`notificationsCenter.css`).
const INSET: f32 = 7.0;
const STATUS_BAR_HEIGHT: f32 = 22.0;
const HEADER_PADDING_LEFT: f32 = 8.0;
const HEADER_PADDING_RIGHT: f32 = 5.0;
const TITLE_FONT_SIZE: f32 = 11.0;
/// An action of the header: a 16 px icon, 3 px around it.
const ACTION_SIZE: f32 = 22.0;
const ACTION_ICON: f32 = 16.0;
const RADIUS: f32 = 4.0;
const SHADOW_BLUR: f32 = 12.0;
const SHADOW: u32 = 0x00000024;

impl Notifications {
    /// `NotificationsCenter.show`, after `toasts.hide()`: every notification shows in the center,
    /// and none is new any more.
    pub fn show_center(&mut self, cx: &mut Context<Self>) {
        for id in std::mem::take(&mut self.toasts) {
            self.model.update_visibility(id, false);
        }
        self.purges.clear();
        self.waiting.clear();
        self.hovered = None;
        self.center_visible = true;
        self.new_count = 0;
        // `focusFirst`.
        self.focused_id = self.model.notifications().first().map(|item| item.id);
        self.list_scroll.scroll_to_item(0);
        let ids: Vec<_> = self
            .model
            .notifications()
            .iter()
            .map(|item| item.id)
            .collect();
        for id in ids {
            self.model.update_visibility(id, true);
        }
        cx.notify();
    }

    pub fn hide_center(&mut self, cx: &mut Context<Self>) {
        if !self.center_visible {
            return;
        }
        self.center_visible = false;
        self.new_count = 0;
        self.hovered = None;
        self.focused_id = None;
        self.last_focused = None;
        cx.emit(NotificationsEvent::FocusEditor);
        let ids: Vec<_> = self
            .model
            .notifications()
            .iter()
            .map(|item| item.id)
            .collect();
        for id in ids {
            self.model.update_visibility(id, false);
        }
        cx.notify();
    }

    /// `clearAll`: hides the center and closes every notification without progress running.
    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.hide_center(cx);
        let ids: Vec<_> = self
            .model
            .notifications()
            .iter()
            .filter(|item| !item.has_active_progress())
            .map(|item| item.id)
            .collect();
        for id in ids {
            self.model.close(id);
        }
        self.changed(cx);
    }

    /// Clear All is enabled while a notification has no progress running.
    pub fn can_clear_all(&self) -> bool {
        self.model
            .notifications()
            .iter()
            .any(|item| !item.has_active_progress())
    }

    /// `updateTitle`.
    pub fn center_title(&self) -> String {
        if self.model.notifications().is_empty() {
            "No new notifications".to_owned()
        } else {
            "Notifications".to_owned()
        }
    }

    /// `updateNotificationsCenterStatusItem`: the bell, the first item on the left for
    /// notifications at the bottom left, the last on the right for those at the bottom right,
    /// and none for those at the top right.
    pub fn bell(&self, position: NotificationsPosition) -> Option<StatusItem> {
        let side = match position {
            NotificationsPosition::TopRight => return None,
            NotificationsPosition::BottomLeft => Side::Left,
            NotificationsPosition::BottomRight => Side::Right,
        };
        // Progress counts only while nothing else shows it.
        let in_progress = if !self.center_visible && self.toasts.is_empty() {
            self.model
                .notifications()
                .iter()
                .filter(|item| item.has_active_progress())
                .count()
        } else {
            0
        };
        let icon = if self.do_not_disturb() {
            icons::BELL_OFF
        } else if in_progress > 0 || self.new_count > 0 {
            icons::BELL_DOT
        } else {
            icons::BELL
        };
        let command = if self.center_visible {
            "notifications.hideList"
        } else {
            "notifications.showList"
        };
        Some(StatusItem {
            name: "status-notifications",
            side,
            text: "Notifications".to_owned(),
            icon: Some(icon),
            tooltip: Some(if self.do_not_disturb() {
                "Do Not Disturb Mode is Enabled".to_owned()
            } else {
                self.bell_tooltip(in_progress)
            }),
            command: Some(command),
            error: false,
        })
    }

    /// `getTooltip`.
    fn bell_tooltip(&self, in_progress: usize) -> String {
        if self.center_visible {
            return "Hide Notifications".to_owned();
        }
        if self.model.notifications().is_empty() {
            return "No Notifications".to_owned();
        }
        let new = match self.new_count {
            0 => "No New Notifications".to_owned(),
            1 => "1 New Notification".to_owned(),
            count => format!("{count} New Notifications"),
        };
        if in_progress == 0 {
            new
        } else {
            format!("{new} ({in_progress} in progress)")
        }
    }

    /// The position dropdown: `MenuId.NotificationsCenterPositionMenu`, the current one checked.
    fn position_menu(&self) -> Vec<crate::context_menu::MenuEntry> {
        let item = |label: &str, command: &'static str, position| MenuItem {
            label: label.to_owned().into(),
            command,
            keys: None,
            enabled: true,
            checked: self.position == position,
        };
        entries(vec![vec![
            item(
                "Bottom Right",
                "workbench.action.setNotificationsPosition.bottomRight",
                NotificationsPosition::BottomRight,
            ),
            item(
                "Bottom Left",
                "workbench.action.setNotificationsPosition.bottomLeft",
                NotificationsPosition::BottomLeft,
            ),
            item(
                "Top Right",
                "workbench.action.setNotificationsPosition.topRight",
                NotificationsPosition::TopRight,
            ),
        ]])
    }
}

/// An action of the header.
fn header_action(
    name: &'static str,
    icon: &'static str,
    enabled: bool,
    colors: &Colors,
) -> gpui::Stateful<gpui::Div> {
    let hover = colors.toolbar_hover;
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .size(px(ACTION_SIZE))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .when(!enabled, |action| action.opacity(0.4))
        .when(enabled, |action| {
            action.hover(move |style| style.bg(rgba(hover)))
        })
        .child(
            svg()
                .data(icon.as_bytes())
                .size(px(ACTION_ICON))
                .text_color(rgba(colors.icon)),
        )
}

/// The center, where `workbench.notifications.position` puts it, while it shows.
pub fn render(
    notifications: &mut Notifications,
    window: &mut Window,
    cx: &mut Context<Notifications>,
) -> Option<AnyElement> {
    if !notifications.center_visible {
        return None;
    }
    let colors = active_theme::colors(cx);
    let viewport = window.viewport_size();
    // `layout`: 8 px from each side at most, and the height less the header, the status bar,
    // the title bar and 12 px above and below, up to 400 px.
    let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
    let mut available = viewport.height.as_f32() - HEADER_HEIGHT - 2.0 * 12.0;
    if notifications.status_bar {
        available -= STATUS_BAR_HEIGHT;
    }
    if notifications.title_bar {
        available -= 22.0;
    }
    let max_height = MAX_HEIGHT.min(available).max(0.0);

    let ids: Vec<_> = notifications
        .model
        .notifications()
        .iter()
        .map(|item| item.id)
        .collect();
    let count = ids.len();
    let mut rows = Vec::new();
    for (index, id) in ids.into_iter().enumerate() {
        let Some(item) = notifications.model.get(id) else {
            continue;
        };
        let layout = row::measure(item, window);
        if item.expanded() && row::height(item, layout) == row::ROW_HEIGHT {
            notifications.model.collapse_quietly(id);
        }
        notifications.layouts.insert(id, layout);
        let Some(item) = notifications.model.get(id) else {
            continue;
        };
        let height = row::height(item, layout);
        let hovered = notifications.hovered == Some(id);
        let focused = notifications.row_focused(id, window);
        let content = row::row(
            item,
            layout,
            hovered || focused,
            focused,
            notifications.position,
            &colors,
            cx,
        );
        let last = index + 1 == count;
        let border = colors.notifications_border;
        rows.push(
            div()
                .id(("notification-row", id.0))
                .debug_selector(move || format!("notification-row-{}", id.0))
                .relative()
                .flex_none()
                .w(px(width))
                .h(px(height))
                .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
                    notifications.set_hovered(id, *hovered, cx)
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |notifications, _, window, cx| {
                        notifications.focus_on(id, window, cx)
                    }),
                )
                .child(content)
                // `border-bottom: 1px solid notifications.border`, but under the last.
                .when(!last && border & 0xff != 0, |row| {
                    row.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .w_full()
                            .h(px(1.0))
                            .bg(rgba(border)),
                    )
                })
                .into_any_element(),
        );
    }

    let top_right = notifications.position == NotificationsPosition::TopRight;
    let clear_enabled = notifications.can_clear_all();
    let header_fg = colors.notification_center_header_fg;
    let header = div()
        .debug_selector(|| "notification-center-header".into())
        .flex_none()
        .w(px(width))
        .h(px(HEADER_HEIGHT))
        .pl(px(HEADER_PADDING_LEFT))
        .pr(px(HEADER_PADDING_RIGHT))
        .flex()
        .flex_row()
        .items_center()
        .bg(rgba(colors.notification_center_header_bg))
        .when(header_fg & 0xff != 0, |header| {
            header.text_color(rgba(header_fg))
        })
        .child(
            div()
                .flex_none()
                .text_size(px(TITLE_FONT_SIZE))
                .child(SharedString::from(
                    notifications.center_title().to_uppercase(),
                )),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .justify_end()
                .child(
                    header_action(
                        "notification-center-clear-all",
                        icons::LIST_X,
                        clear_enabled,
                        &colors,
                    )
                    .when(clear_enabled, |action| {
                        action.on_click(
                            cx.listener(|notifications, _, _, cx| notifications.clear_all(cx)),
                        )
                    }),
                )
                .child(
                    header_action(
                        "notification-center-do-not-disturb",
                        icons::BELL_OFF,
                        true,
                        &colors,
                    )
                    .on_click(cx.listener(
                        |notifications, event: &gpui::ClickEvent, _, cx| {
                            let menu = notifications.do_not_disturb_menu();
                            cx.emit(NotificationsEvent::Menu(menu, event.position()));
                        },
                    )),
                )
                .child(
                    header_action(
                        "notification-center-position",
                        icons::ARROW_LEFT_RIGHT,
                        true,
                        &colors,
                    )
                    .on_click(cx.listener(
                        |notifications, event: &gpui::ClickEvent, _, cx| {
                            let menu = notifications.position_menu();
                            cx.emit(NotificationsEvent::Menu(menu, event.position()));
                        },
                    )),
                )
                .child(
                    header_action(
                        "notification-center-hide",
                        if top_right {
                            icons::CHEVRON_UP
                        } else {
                            icons::CHEVRON_DOWN
                        },
                        true,
                        &colors,
                    )
                    .on_click(cx.listener(|notifications, _, _, cx| notifications.hide_center(cx))),
                ),
        );

    let border = colors.notification_center_border;
    let bordered = border & 0xff != 0;
    let bottom = if notifications.status_bar {
        STATUS_BAR_HEIGHT + INSET
    } else {
        INSET + 4.0
    };
    let top = if notifications.title_bar {
        INSET + TITLE_BAR_HEIGHT
    } else {
        INSET
    };
    let center = div()
        .id("notification-center")
        .debug_selector(|| "notification-center".into())
        .absolute()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(RADIUS))
        .when(bordered, |center| {
            center.border_1().border_color(rgba(border))
        })
        .bg(rgba(colors.notifications_bg))
        .text_color(rgba(colors.notifications_fg))
        .text_size(px(13.0))
        .shadow(vec![BoxShadow {
            color: rgba(SHADOW).into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(SHADOW_BLUR),
            spread_radius: px(0.0),
            inset: false,
        }])
        .occlude()
        // The list of the center: `notificationFocus` and `listFocus`.
        .track_focus(&notifications.focus)
        .key_context("notificationFocus listFocus")
        .on_action(cx.listener(super::keyboard::on_list_command))
        .child(header)
        .child(
            div()
                .id("notification-center-list")
                .flex_none()
                .max_h(px(max_height))
                .overflow_y_scroll()
                .track_scroll(&notifications.list_scroll)
                .flex()
                .flex_col()
                .children(rows),
        );
    let center = match notifications.position {
        NotificationsPosition::BottomRight => center.right(px(INSET)).bottom(px(bottom)),
        NotificationsPosition::BottomLeft => center.left(px(INSET)).bottom(px(bottom)),
        NotificationsPosition::TopRight => center.right(px(INSET)).top(px(top)),
    };
    Some(center.into_any_element())
}

impl Shell {
    /// `notifications.showList`: the center, with the keyboard on its first notification.
    pub fn show_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notifications.update(cx, |notifications, cx| {
            notifications.show_center(cx);
            window.focus(&notifications.focus, cx);
        });
    }

    /// `notifications.hideList`
    pub fn hide_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.notifications
            .update(cx, |notifications, cx| notifications.hide_center(cx));
    }

    /// `notifications.toggleList`
    pub fn toggle_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notifications.read(cx).center_visible {
            self.hide_notifications(window, cx);
        } else {
            self.show_notifications(window, cx);
        }
    }

    /// `notifications.clearAll`
    pub fn clear_all_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.notifications
            .update(cx, |notifications, cx| notifications.clear_all(cx));
    }

    fn set_notifications_position(
        &mut self,
        position: NotificationsPosition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = Value::String(position.as_str().into());
        self.set_user_setting("workbench.notifications.position", value, window, cx);
    }

    /// `workbench.action.setNotificationsPosition.bottomRight`
    pub fn notifications_bottom_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_notifications_position(NotificationsPosition::BottomRight, window, cx);
    }

    /// `workbench.action.setNotificationsPosition.bottomLeft`
    pub fn notifications_bottom_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_notifications_position(NotificationsPosition::BottomLeft, window, cx);
    }

    /// `workbench.action.setNotificationsPosition.topRight`
    pub fn notifications_top_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_notifications_position(NotificationsPosition::TopRight, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{
        Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
    };
    use settings::NotificationsPosition;

    use crate::icons;
    use crate::keymap;
    use crate::notifications::model::{ItemId, Notification, ProgressStart, Severity};
    use crate::notifications::toasts::FADE_IN;
    use crate::shell::Shell;
    use crate::status_bar::{Side, StatusItem};

    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (shell, cx)
    }

    fn notify(
        shell: &Entity<Shell>,
        notification: Notification,
        cx: &mut VisualTestContext,
    ) -> ItemId {
        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
        cx.executor().advance_clock(FADE_IN);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        id
    }

    fn run(shell: &Entity<Shell>, command: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(command, window, cx)));
        cx.run_until_parked();
    }

    fn bounds(cx: &mut VisualTestContext, name: String) -> Bounds<Pixels> {
        cx.debug_bounds(Box::leak(name.clone().into_boxed_str()))
            .unwrap_or_else(|| panic!("no element {name}"))
    }

    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
    }

    fn row(id: ItemId) -> String {
        format!("notification-row-{}", id.0)
    }

    fn toast(id: ItemId) -> String {
        format!("notification-toast-{}", id.0)
    }

    fn bell(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<StatusItem> {
        shell.read_with(cx, |shell, cx| {
            shell
                .status_items(cx)
                .into_iter()
                .find(|item| item.name == "status-notifications")
        })
    }

    fn title(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
        shell.read_with(cx, |shell, cx| shell.notifications.read(cx).center_title())
    }

    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
        shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).model.notifications().len()
        })
    }

    #[gpui::test]
    fn at_the_top_right_the_bell_is_in_the_title_bar(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let bell = || "title-bar-notifications".to_owned();
        assert!(!shown(cx, bell()));
        let set = |cx: &mut VisualTestContext, position, show| {
            shell.update(cx, |shell, cx| {
                shell.settings.workbench.notifications_position = position;
                shell.settings.workbench.notifications_show_in_title_bar = show;
                cx.notify();
            });
            cx.run_until_parked();
        };
        set(cx, NotificationsPosition::TopRight, true);
        // After the layout controls.
        let at = bounds(cx, bell());
        let panel = bounds(cx, "layout-toggle-panel".into());
        assert!(at.origin.x > panel.origin.x);
        // `notifications.toggleList`.
        cx.simulate_click(at.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(shown(cx, "notification-center".into()));
        let at = bounds(cx, bell());
        cx.simulate_click(at.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, "notification-center".into()));

        set(cx, NotificationsPosition::TopRight, false);
        assert!(!shown(cx, bell()));
        set(cx, NotificationsPosition::BottomRight, true);
        assert!(!shown(cx, bell()));
    }

    #[gpui::test]
    fn the_bell_is_the_last_item_and_shows_the_center(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let items = shell.read_with(cx, |shell, cx| shell.status_items(cx));
        let last = items.last().unwrap();
        assert_eq!(last.name, "status-notifications");
        assert_eq!(last.side, Side::Right);
        assert_eq!(last.icon, Some(icons::BELL));
        assert_eq!(last.tooltip.as_deref(), Some("No Notifications"));

        let bell_bounds = bounds(cx, "status-notifications".into());
        cx.simulate_click(bell_bounds.center(), Modifiers::none());
        cx.run_until_parked();
        // 7 px from the right, 29 px from the bottom, 450 px inside its 1 px border; with
        // nothing to show, only its 35 px header.
        let center = bounds(cx, "notification-center".into());
        assert_eq!(
            center,
            Bounds::new(point(px(741.0), px(734.0)), size(px(452.0), px(37.0)))
        );
        let header = bounds(cx, "notification-center-header".into());
        assert_eq!(header.size.height, px(35.0));
        assert_eq!(title(&shell, cx), "No new notifications");
        assert_eq!(
            bell(&shell, cx).unwrap().tooltip.as_deref(),
            Some("Hide Notifications")
        );

        // The bell hides it again.
        cx.simulate_click(bell_bounds.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, "notification-center".into()));
    }

    #[gpui::test]
    fn the_center_shows_every_notification_newest_first_in_place_of_the_toasts(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = start(cx);
        let first = notify(&shell, Notification::new(Severity::Info, "First"), cx);
        let second = notify(&shell, Notification::new(Severity::Warning, "Second"), cx);
        assert!(shown(cx, toast(second)));
        run(&shell, "notifications.showList", cx);
        assert!(!shown(cx, toast(first)));
        assert!(!shown(cx, toast(second)));
        assert_eq!(title(&shell, cx), "Notifications");

        let header = bounds(cx, "notification-center-header".into());
        let top = bounds(cx, row(second));
        let below = bounds(cx, row(first));
        assert_eq!(top.origin.y, header.origin.y + px(35.0));
        assert_eq!(top.size, size(px(450.0), px(42.0)));
        assert_eq!(below.origin.y, top.origin.y + px(42.0));
        let center = bounds(cx, "notification-center".into());
        assert_eq!(center.size.height, px(2.0 + 35.0 + 2.0 * 42.0));
        assert_eq!(center.origin.y + center.size.height, px(800.0 - 29.0));

        // A notification that comes while it shows goes in it, not in a toast.
        let third = notify(&shell, Notification::new(Severity::Error, "Third"), cx);
        assert!(!shown(cx, toast(third)));
        // The center grows upwards.
        let header = bounds(cx, "notification-center-header".into());
        assert_eq!(bounds(cx, row(third)).origin.y, header.origin.y + px(35.0));
        let visible = shell.read_with(cx, |shell, cx| {
            shell
                .notifications
                .read(cx)
                .model
                .notifications()
                .iter()
                .all(|item| item.visible)
        });
        assert!(visible);
    }

    #[gpui::test]
    fn the_center_is_as_high_as_the_window_lets_it_up_to_400_px(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        for index in 0..20 {
            let message = format!("Message {index}");
            shell.update(cx, |shell, cx| {
                shell.notify(Notification::new(Severity::Info, message.as_str()), cx)
            });
        }
        run(&shell, "notifications.showList", cx);
        let center = bounds(cx, "notification-center".into());
        assert_eq!(center.size.height, px(2.0 + 35.0 + 400.0));
        // 300 px less the header, the status bar, the title bar and 24 px leaves 197 px.
        cx.simulate_resize(size(px(1200.0), px(300.0)));
        cx.run_until_parked();
        let center = bounds(cx, "notification-center".into());
        assert_eq!(center.size.height, px(2.0 + 35.0 + 197.0));
    }

    #[gpui::test]
    fn clear_all_closes_what_has_no_progress_running_and_hides_the_center(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        notify(&shell, Notification::new(Severity::Info, "Done"), cx);
        let working = notify(
            &shell,
            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Infinite),
            cx,
        );
        run(&shell, "notifications.showList", cx);
        let clear = bounds(cx, "notification-center-clear-all".into());
        cx.simulate_click(clear.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, "notification-center".into()));
        assert_eq!(count(&shell, cx), 1);
        // With only progress left, Clear All does nothing.
        run(&shell, "notifications.showList", cx);
        let enabled = shell.read_with(cx, |shell, cx| shell.notifications.read(cx).can_clear_all());
        assert!(!enabled);
        assert!(shown(cx, row(working)));
    }

    #[gpui::test]
    fn the_center_hides_when_its_last_notification_closes(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Only"), cx);
        run(&shell, "notifications.showList", cx);
        let close = {
            let row = bounds(cx, row(id));
            cx.simulate_mouse_move(row.center(), None, Modifiers::none());
            cx.run_until_parked();
            bounds(cx, format!("notification-close-{}", id.0))
        };
        cx.simulate_click(close.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(count(&shell, cx), 0);
        assert!(!shown(cx, "notification-center".into()));
    }

    #[gpui::test]
    fn the_hide_button_hides_the_center(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        notify(&shell, Notification::new(Severity::Info, "One"), cx);
        run(&shell, "notifications.showList", cx);
        let hide = bounds(cx, "notification-center-hide".into());
        // The last of the header's actions, 5 px from its end.
        let header = bounds(cx, "notification-center-header".into());
        assert_eq!(
            hide.origin.x + hide.size.width,
            header.origin.x + header.size.width - px(5.0)
        );
        cx.simulate_click(hide.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, "notification-center".into()));
        run(&shell, "notifications.toggleList", cx);
        assert!(shown(cx, "notification-center".into()));
        run(&shell, "notifications.hideList", cx);
        assert!(!shown(cx, "notification-center".into()));
    }

    #[gpui::test]
    fn the_bell_has_a_dot_for_new_notifications_until_the_center_shows(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let first = notify(&shell, Notification::new(Severity::Info, "First"), cx);
        let bell_item = bell(&shell, cx).unwrap();
        assert_eq!(bell_item.icon, Some(icons::BELL_DOT));
        assert_eq!(bell_item.tooltip.as_deref(), Some("1 New Notification"));
        notify(&shell, Notification::new(Severity::Info, "Second"), cx);
        assert_eq!(
            bell(&shell, cx).unwrap().tooltip.as_deref(),
            Some("2 New Notifications")
        );
        // Closing one counts it off.
        shell.update(cx, |shell, cx| {
            shell
                .notifications
                .update(cx, |notifications, cx| notifications.close(first, cx))
        });
        cx.run_until_parked();
        assert_eq!(
            bell(&shell, cx).unwrap().tooltip.as_deref(),
            Some("1 New Notification")
        );
        run(&shell, "notifications.showList", cx);
        run(&shell, "notifications.hideList", cx);
        let bell_item = bell(&shell, cx).unwrap();
        assert_eq!(bell_item.icon, Some(icons::BELL));
        assert_eq!(bell_item.tooltip.as_deref(), Some("No New Notifications"));
    }

    #[gpui::test]
    fn the_bell_counts_progress_while_nothing_shows_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        notify(
            &shell,
            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Infinite),
            cx,
        );
        run(&shell, "notifications.showList", cx);
        run(&shell, "notifications.hideList", cx);
        let bell_item = bell(&shell, cx).unwrap();
        assert_eq!(bell_item.icon, Some(icons::BELL_DOT));
        assert_eq!(
            bell_item.tooltip.as_deref(),
            Some("No New Notifications (1 in progress)")
        );
    }

    fn set_position(
        shell: &Entity<Shell>,
        position: NotificationsPosition,
        cx: &mut VisualTestContext,
    ) {
        shell.update(cx, |shell, cx| {
            shell.settings.workbench.notifications_position = position;
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_bell_and_the_center_follow_the_position_setting(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        set_position(&shell, NotificationsPosition::BottomLeft, cx);
        let items = shell.read_with(cx, |shell, cx| shell.status_items(cx));
        let first = items.first().unwrap();
        assert_eq!(first.name, "status-notifications");
        assert_eq!(first.side, Side::Left);
        run(&shell, "notifications.showList", cx);
        let center = bounds(cx, "notification-center".into());
        assert_eq!(center.origin.x, px(7.0));

        // At the top right there is no bell; the center is 7 px below the title bar.
        set_position(&shell, NotificationsPosition::TopRight, cx);
        assert!(bell(&shell, cx).is_none());
        let center = bounds(cx, "notification-center".into());
        assert_eq!(center.origin, point(px(741.0), px(42.0)));
    }

    #[gpui::test]
    fn the_position_button_lists_the_positions_with_the_current_one_checked(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = start(cx);
        run(&shell, "notifications.showList", cx);
        let button = bounds(cx, "notification-center-position".into());
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        let items = shell.read_with(cx, |shell, cx| {
            let (menu, _) = shell.context_menu.as_ref().unwrap();
            menu.read(cx).items()
        });
        let shown: Vec<(String, &str, bool)> = items
            .iter()
            .map(|item| (item.label.to_string(), item.command, item.checked))
            .collect();
        assert_eq!(
            shown,
            [
                (
                    "Bottom Right".to_owned(),
                    "workbench.action.setNotificationsPosition.bottomRight",
                    true
                ),
                (
                    "Bottom Left".to_owned(),
                    "workbench.action.setNotificationsPosition.bottomLeft",
                    false
                ),
                (
                    "Top Right".to_owned(),
                    "workbench.action.setNotificationsPosition.topRight",
                    false
                ),
            ]
        );
    }

    #[gpui::test]
    fn setting_the_position_writes_the_setting(cx: &mut TestAppContext) {
        let setup = crate::editors::tests::setup();
        let (shell, cx) = crate::editors::tests::start(cx, &setup, &[]);
        run(
            &shell,
            "workbench.action.setNotificationsPosition.topRight",
            cx,
        );
        let position = shell.read_with(cx, |shell, _| {
            shell.settings.workbench.notifications_position
        });
        assert_eq!(position, NotificationsPosition::TopRight);
        let written =
            std::fs::read_to_string(setup.user.path().join("User/settings.json")).unwrap();
        assert!(
            written.contains("\"workbench.notifications.position\": \"top-right\""),
            "{written}"
        );
    }
}
