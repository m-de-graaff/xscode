//! The toasts: VS Code 1.150.0's `notificationsToasts.ts` and `media/notificationsToasts.css`
//! (MIT, Copyright (c) Microsoft Corporation). New notifications show at the bottom right, 3 px
//! from the window's side and above the status bar, the newest at the top, each with 4 px
//! around it and at most 450 px wide, with 4 px corners and VS Code's large shadow.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, IntoElement, Window, div, point,
    prelude::*, px, rgba,
};
use settings::NotificationsPosition;

use crate::active_theme;
use crate::layout::TITLE_BAR_HEIGHT;
use crate::notifications::Notifications;
use crate::notifications::row;

/// `NotificationsToasts.MAX_WIDTH` and `MAX_NOTIFICATIONS`.
const MAX_WIDTH: f32 = 450.0;
const MAX_TOASTS: usize = 3;
/// From the window's side, and from the bottom: `notificationsToasts.css`.
const INSET: f32 = 3.0;
const STATUS_BAR_HEIGHT: f32 = 22.0;
/// Around each toast.
const TOAST_MARGIN: f32 = 4.0;
const RADIUS: f32 = 4.0;
/// `--vscode-shadow-lg`.
const SHADOW_BLUR: f32 = 12.0;
const SHADOW: u32 = 0x00000024;
/// `transition: transform 300ms ease-out, opacity 300ms ease-out`.
pub const FADE_IN: Duration = Duration::from_millis(300);

/// CSS's `ease-out`, `cubic-bezier(0, 0, 0.58, 1)`.
fn ease_out(t: f32) -> f32 {
    crate::quick_pick::cubic_bezier(0.0, 0.0, 0.58, 1.0)(t)
}

/// The toasts, where `workbench.notifications.position` puts them.
pub fn render(
    notifications: &mut Notifications,
    window: &mut Window,
    cx: &mut Context<Notifications>,
) -> AnyElement {
    let colors = active_theme::colors(cx);
    let viewport = window.viewport_size();
    // `computeMaxDimensions`: 8 px from each side at most, and the height less the status bar,
    // the title bar and 12 px above and below.
    let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
    let mut available = viewport.height.as_f32() - 2.0 * 12.0;
    if notifications.status_bar {
        available -= STATUS_BAR_HEIGHT;
    }
    if notifications.title_bar {
        available -= 22.0;
    }
    // `layoutContainer`: the first toast may take all of it, the others together 0.618 of it.
    let mut single = available;
    let mut multiple = (available * 0.618).round();
    let border = colors.notification_toast_border;
    let bordered = border & 0xff != 0;
    let top_right = notifications.position == NotificationsPosition::TopRight;
    let mut shown = 0;
    let mut elements = Vec::new();
    notifications.shown_toasts.clear();
    for id in notifications.toasts.clone() {
        let Some(item) = notifications.model.get(id) else {
            continue;
        };
        let layout = row::measure(item, window);
        // A notification that shows nothing more expanded is not expanded
        // (`collapse(true)` in `getHeight`).
        if item.expanded() && row::height(item, layout) == row::ROW_HEIGHT {
            notifications.model.collapse_quietly(id);
        }
        notifications.layouts.insert(id, layout);
        let Some(height) = notifications
            .model
            .get(id)
            .map(|item| row::height(item, layout))
        else {
            continue;
        };
        let toast_height = height + if bordered { 2.0 } else { 0.0 };
        let outer = toast_height + 2.0 * TOAST_MARGIN;
        single -= outer;
        multiple -= outer;
        let fits =
            shown < MAX_TOASTS && ((shown == 0 && single >= 0.0) || (shown > 0 && multiple >= 0.0));
        notifications.model.update_visibility(id, fits);
        if !fits {
            continue;
        }
        shown += 1;
        notifications.shown_toasts.push(id);
        let Some(item) = notifications.model.get(id) else {
            continue;
        };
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
        let toast_width = width + if bordered { 2.0 } else { 0.0 };
        let toast = div()
            .id(("notification-toast", id.0))
            .relative()
            .m(px(TOAST_MARGIN))
            .rounded(px(RADIUS))
            .when(bordered, |toast| {
                toast.border_1().border_color(rgba(border))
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
            .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
                notifications.set_hovered(id, *hovered, cx)
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |notifications, _, window, cx| {
                    notifications.focus_on(id, window, cx)
                }),
            )
            .child(
                div()
                    .debug_selector(move || format!("notification-toast-{}", id.0))
                    .w(px(width))
                    .h(px(height))
                    .overflow_hidden()
                    .rounded(px(RADIUS))
                    .child(content),
            )
            // `notification-fade-in`: from its own height below (at the top right, its width to
            // the right), and transparent.
            .with_animation(
                ("notification-fade-in", id.0),
                Animation::new(FADE_IN).with_easing(ease_out),
                move |toast, delta| {
                    let toast = toast.opacity(delta);
                    if top_right {
                        toast.left(px(toast_width * (1.0 - delta)))
                    } else {
                        toast.top(px(toast_height * (1.0 - delta)))
                    }
                },
            );
        elements.push(toast.into_any_element());
    }
    let bottom = if notifications.status_bar {
        STATUS_BAR_HEIGHT + INSET
    } else {
        INSET
    };
    let top = if notifications.title_bar {
        INSET + TITLE_BAR_HEIGHT
    } else {
        INSET
    };
    let container = div()
        .debug_selector(|| "notification-toasts".into())
        .absolute()
        .flex()
        .flex_col()
        // While the center shows, it has the keyboard.
        .when(!notifications.center_visible, |container| {
            container
                .track_focus(&notifications.focus)
                .key_context("notificationFocus")
        });
    let container = match notifications.position {
        NotificationsPosition::BottomRight => container.right(px(INSET)).bottom(px(bottom)),
        NotificationsPosition::BottomLeft => container.left(px(INSET)).bottom(px(bottom)),
        NotificationsPosition::TopRight => container.right(px(INSET)).top(px(top)),
    };
    container.children(elements).into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use gpui::{
        Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
    };

    use super::FADE_IN;
    use crate::keymap;
    use crate::notifications::model::{
        Action, Actions, ItemId, Notification, ProgressStart, Severity, Source, Text,
    };
    use crate::shell::Shell;
    use settings::NotificationsPosition;

    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        // A test's window starts inactive; the app's is active when it opens.
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (shell, cx)
    }

    /// Adds a notification and waits for its toast to fade in.
    fn notify(
        shell: &Entity<Shell>,
        notification: Notification,
        cx: &mut VisualTestContext,
    ) -> ItemId {
        let id = notify_now(shell, notification, cx);
        cx.executor().advance_clock(FADE_IN);
        next_frame(cx);
        id
    }

    /// Tests have no frames of their own: this delivers the one an animation asked for.
    fn next_frame(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }

    /// Adds a notification, and draws its toast as it starts to fade in.
    fn notify_now(
        shell: &Entity<Shell>,
        notification: Notification,
        cx: &mut VisualTestContext,
    ) -> ItemId {
        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
        cx.run_until_parked();
        id
    }

    fn bounds(cx: &mut VisualTestContext, name: String) -> Bounds<Pixels> {
        cx.debug_bounds(Box::leak(name.clone().into_boxed_str()))
            .unwrap_or_else(|| panic!("no element {name}"))
    }

    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
    }

    fn part(part: &str, id: ItemId) -> String {
        format!("notification-{part}-{}", id.0)
    }

    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
        shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).model.notifications().len()
        })
    }

    #[gpui::test]
    fn a_toast_shows_at_the_bottom_right_above_the_status_bar(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);

        // 3 px from the right, 25 px from the bottom (the 22 px status bar and 3), the toast 4 px
        // inside that, in the palette's 1 px border; 450 wide and one 42 px row: 10 px above and
        // below a 22 px line.
        let toast = bounds(cx, part("toast", id));
        assert_eq!(
            toast,
            Bounds::new(point(px(742.0), px(728.0)), size(px(450.0), px(42.0)))
        );
        // The icon 5 px and 4 px in, 16 px wide and as high as the line; the message 4 px after
        // it.
        let icon = bounds(cx, part("icon", id));
        assert_eq!(
            icon,
            Bounds::new(point(px(751.0), px(738.0)), size(px(16.0), px(22.0)))
        );
        let message = bounds(cx, part("message", id));
        assert_eq!(message.origin, point(px(771.0), px(738.0)));
        assert_eq!(message.size.height, px(22.0));
    }

    #[gpui::test]
    fn a_narrow_window_makes_the_toast_narrower(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        cx.simulate_resize(size(px(400.0), px(600.0)));
        let id = notify(&shell, Notification::new(Severity::Warning, "Hello"), cx);
        // The window less 8 px on each side.
        assert_eq!(bounds(cx, part("toast", id)).size.width, px(384.0));
    }

    #[gpui::test]
    fn the_close_button_shows_under_the_mouse_and_closes_the_notification(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
        assert!(!shown(cx, part("close", id)));

        let toast = bounds(cx, part("toast", id));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        cx.run_until_parked();
        // 22 px, 4 px from the toolbar's end, which is 5 px inside the toast.
        let close = bounds(cx, part("close", id));
        assert_eq!(close.size, size(px(22.0), px(22.0)));
        assert_eq!(
            close.origin.x + close.size.width,
            toast.origin.x + toast.size.width - px(9.0)
        );
        assert_eq!(close.origin.y, toast.origin.y + px(10.0));

        cx.simulate_click(close.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, part("toast", id)));
        assert_eq!(count(&shell, cx), 0);
    }

    #[gpui::test]
    fn buttons_show_below_the_message_and_close_the_notification(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let ran = Rc::new(Cell::new(0));
        let retry = {
            let ran = ran.clone();
            Action::new("retry", "Retry", move |_, _, _| ran.set(ran.get() + 1))
        };
        let details = {
            let ran = ran.clone();
            Action::new("details", "Details", move |_, _, _| ran.set(ran.get() + 10)).keep_open()
        };
        let notification = Notification::new(Severity::Error, "Failed")
            .with_actions(Actions::primary(vec![retry, details]));
        let id = notify(&shell, notification, cx);

        // Expanded: a second row of 42 px. The buttons are 26 px high with 4 px above and below
        // and 5 px beside them, at the end of the row.
        let toast = bounds(cx, part("toast", id));
        assert_eq!(toast.size.height, px(84.0));
        let first = bounds(cx, format!("notification-button-{}-0", id.0));
        let second = bounds(cx, format!("notification-button-{}-1", id.0));
        assert_eq!(first.size.height, px(26.0));
        assert_eq!(
            second.origin.x + second.size.width,
            toast.origin.x + toast.size.width - px(10.0)
        );
        assert_eq!(
            second.origin.x - (first.origin.x + first.size.width),
            px(10.0)
        );
        assert_eq!(
            first.origin.y + first.size.height,
            toast.origin.y + toast.size.height - px(14.0)
        );
        // Shown expanded, the toolbar shows without the mouse.
        assert!(shown(cx, part("close", id)));

        // A button that keeps the notification open runs and leaves it.
        cx.simulate_click(second.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(ran.get(), 10);
        assert_eq!(count(&shell, cx), 1);
        // Any other closes it.
        cx.simulate_click(first.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(ran.get(), 11);
        assert_eq!(count(&shell, cx), 0);
    }

    #[gpui::test]
    fn a_long_message_is_cut_and_expands_to_all_its_lines(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let message = "word ".repeat(60);
        let id = notify(
            &shell,
            Notification::new(Severity::Info, message.as_str()),
            cx,
        );
        let toast = bounds(cx, part("toast", id));
        assert_eq!(toast.size.height, px(42.0));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        cx.run_until_parked();
        // The expand button is before the close button, 4 px apart.
        let expand = bounds(cx, part("expand", id));
        let close = bounds(cx, part("close", id));
        assert_eq!(
            close.origin.x - (expand.origin.x + expand.size.width),
            px(4.0)
        );

        cx.simulate_click(expand.center(), Modifiers::none());
        cx.run_until_parked();
        let lines = shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).message_lines(id).unwrap()
        });
        assert!(lines > 1, "{lines}");
        // Each line more is 22 px more; there is no source and no button to show.
        let expanded = bounds(cx, part("toast", id));
        assert_eq!(expanded.size.height, px(42.0 + 22.0 * (lines - 1) as f32));
        assert_eq!(
            expanded.origin.y + expanded.size.height,
            toast.origin.y + toast.size.height
        );
        assert!(!shown(cx, part("expand", id)));
        let collapse = bounds(cx, part("collapse", id));
        cx.simulate_click(collapse.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(bounds(cx, part("toast", id)).size.height, px(42.0));
    }

    #[gpui::test]
    fn a_short_message_without_a_source_has_nothing_to_expand(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Short"), cx);
        let toast = bounds(cx, part("toast", id));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(shown(cx, part("close", id)));
        assert!(!shown(cx, part("expand", id)));
    }

    #[gpui::test]
    fn the_source_shows_in_the_second_row_when_expanded(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let notification =
            Notification::new(Severity::Info, "Short").with_source(Source::label("Git"));
        let id = notify(&shell, notification, cx);
        let toast = bounds(cx, part("toast", id));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, part("source", id)));
        let expand = bounds(cx, part("expand", id));
        cx.simulate_click(expand.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(bounds(cx, part("toast", id)).size.height, px(84.0));
        let source = bounds(cx, part("source", id));
        // 5 px further in than the message's row.
        assert_eq!(source.origin.x, toast.origin.x + px(10.0));
        let text = shell.read_with(cx, |shell, cx| shell.notifications.read(cx).source_text(id));
        assert_eq!(text.as_deref(), Some("Source: Git"));
    }

    #[gpui::test]
    fn progress_shows_a_bar_along_the_bottom_and_no_close_button(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let notification =
            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Total {
                total: 100,
                worked: 25,
            });
        let id = notify(&shell, notification, cx);
        let toast = bounds(cx, part("toast", id));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(!shown(cx, part("close", id)));
        // 2 px high, a quarter of the width.
        let bar = bounds(cx, part("progress", id));
        assert_eq!(bar.size.height, px(2.0));
        assert_eq!(
            bar.origin.y + bar.size.height,
            toast.origin.y + toast.size.height
        );
        assert_eq!(bar.size.width, px(450.0 * 0.25));

        shell.update(cx, |shell, cx| {
            shell.notifications.update(cx, |notifications, cx| {
                notifications.update_progress(id, |model| model.progress_done(id), cx)
            })
        });
        cx.run_until_parked();
        assert!(!shown(cx, part("progress", id)));
        assert!(shown(cx, part("close", id)));
    }

    #[gpui::test]
    fn a_link_runs_its_command(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let message = Text::concat([
            Text::link("Toggle", "command:workbench.action.toggleSidebarVisibility"),
            Text::from(" the side bar"),
        ]);
        let id = notify(&shell, Notification::new(Severity::Info, message), cx);
        assert!(cx.debug_bounds("side-bar").is_some());
        // The link is the start of the message.
        let message = bounds(cx, part("message", id));
        cx.simulate_click(message.origin + point(px(2.0), px(11.0)), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("side-bar").is_none());
    }

    fn wait(cx: &mut VisualTestContext, seconds: f32) {
        cx.executor()
            .advance_clock(Duration::from_secs_f32(seconds));
        next_frame(cx);
    }

    fn shown_toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<ItemId> {
        let ids: Vec<ItemId> = shell.read_with(cx, |shell, cx| {
            shell
                .notifications
                .read(cx)
                .model
                .notifications()
                .iter()
                .map(|item| item.id)
                .collect()
        });
        ids.into_iter()
            .filter(|id| shown(cx, part("toast", *id)))
            .collect()
    }

    #[gpui::test]
    fn a_toast_slides_up_and_fades_in(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        // It starts its own height lower, 44 px with its borders, and comes up in 300 ms.
        let id = notify_now(&shell, Notification::new(Severity::Info, "Hello"), cx);
        assert_eq!(bounds(cx, part("toast", id)).origin.y, px(728.0 + 44.0));
        wait(cx, 0.3);
        assert_eq!(bounds(cx, part("toast", id)).origin.y, px(728.0));
    }

    #[gpui::test]
    fn a_toast_hides_after_its_severitys_time_and_the_notification_stays(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let info = notify_now(&shell, Notification::new(Severity::Info, "Info"), cx);
        let warning = notify_now(&shell, Notification::new(Severity::Warning, "Warning"), cx);
        let error = notify_now(&shell, Notification::new(Severity::Error, "Error"), cx);
        wait(cx, 9.9);
        assert_eq!(shown_toasts(&shell, cx), [error, warning, info]);
        // Info after 10 s, warnings after 12 s, errors after 15 s.
        wait(cx, 0.2);
        assert_eq!(shown_toasts(&shell, cx), [error, warning]);
        wait(cx, 2.0);
        assert_eq!(shown_toasts(&shell, cx), [error]);
        wait(cx, 3.0);
        assert!(shown_toasts(&shell, cx).is_empty());
        // The center still has them.
        assert_eq!(count(&shell, cx), 3);
        let visible = shell.read_with(cx, |shell, cx| {
            shell
                .notifications
                .read(cx)
                .model
                .notifications()
                .iter()
                .any(|item| item.visible)
        });
        assert!(!visible);
    }

    #[gpui::test]
    fn a_toast_under_the_mouse_stays(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
        let toast = bounds(cx, part("toast", id));
        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
        // 25 s after it showed.
        wait(cx, 24.7);
        assert!(shown(cx, part("toast", id)));
        cx.simulate_mouse_move(point(px(10.0), px(300.0)), None, Modifiers::none());
        // The time starts again from the last time it looked: at 30 s.
        wait(cx, 4.9);
        assert!(shown(cx, part("toast", id)));
        wait(cx, 0.2);
        assert!(!shown(cx, part("toast", id)));
    }

    #[gpui::test]
    fn a_sticky_toast_stays(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(
            &shell,
            Notification::new(Severity::Info, "Hello").sticky(),
            cx,
        );
        wait(cx, 60.0);
        assert!(shown(cx, part("toast", id)));
    }

    #[gpui::test]
    fn a_toast_waits_for_the_window_to_be_active(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
        cx.deactivate_window();
        wait(cx, 30.0);
        assert!(shown(cx, part("toast", id)));
        // Back in the window, it shows its whole time again.
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        wait(cx, 9.9);
        assert!(shown(cx, part("toast", id)));
        wait(cx, 0.2);
        assert!(!shown(cx, part("toast", id)));
    }

    #[gpui::test]
    fn at_most_three_toasts_show_and_the_next_shows_when_one_closes(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let mut ids = Vec::new();
        for index in 0..4 {
            let message = format!("Message {index}");
            ids.push(notify(
                &shell,
                Notification::new(Severity::Error, message.as_str()),
                cx,
            ));
            wait(cx, 1.0);
        }
        // Newest at the top, each 52 px below the one before: 42 px, 1 px borders and 4 px
        // around each.
        assert_eq!(shown_toasts(&shell, cx), [ids[3], ids[2], ids[1]]);
        let top = bounds(cx, part("toast", ids[3]));
        let next = bounds(cx, part("toast", ids[2]));
        assert_eq!(next.origin.y - top.origin.y, px(52.0));

        shell.update(cx, |shell, cx| {
            shell
                .notifications
                .update(cx, |notifications, cx| notifications.close(ids[3], cx))
        });
        cx.run_until_parked();
        assert_eq!(shown_toasts(&shell, cx), [ids[2], ids[1], ids[0]]);
    }

    #[gpui::test]
    fn many_notifications_at_once_show_three_toasts(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let ids: Vec<ItemId> = (0..5)
            .map(|index| {
                let message = format!("Message {index}");
                notify_now(
                    &shell,
                    Notification::new(Severity::Error, message.as_str()),
                    cx,
                )
            })
            .collect();
        assert_eq!(shown_toasts(&shell, cx), [ids[2], ids[1], ids[0]]);
        // The two after them never show as toasts, even when one closes.
        shell.update(cx, |shell, cx| {
            shell
                .notifications
                .update(cx, |notifications, cx| notifications.close(ids[2], cx))
        });
        cx.run_until_parked();
        assert_eq!(shown_toasts(&shell, cx), [ids[1], ids[0]]);
        assert_eq!(count(&shell, cx), 4);
        // 800 ms on, they show again.
        wait(cx, 0.9);
        let later = notify_now(&shell, Notification::new(Severity::Error, "Later"), cx);
        assert_eq!(shown_toasts(&shell, cx), [later, ids[1], ids[0]]);
    }

    #[gpui::test]
    fn a_low_window_shows_fewer_toasts(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        cx.simulate_resize(size(px(800.0), px(200.0)));
        let first = notify(&shell, Notification::new(Severity::Error, "First"), cx);
        // 200 less the status bar, the title bar and 24 px leaves 132 px: the first toast gets
        // all of it, the others 0.618 of it, 82 px, which two toasts of 52 px do not fit in.
        let second = notify(&shell, Notification::new(Severity::Error, "Second"), cx);
        assert_eq!(shown_toasts(&shell, cx), [second]);
        cx.simulate_resize(size(px(800.0), px(300.0)));
        cx.run_until_parked();
        assert_eq!(shown_toasts(&shell, cx), [second, first]);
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
    fn toasts_show_where_the_position_setting_says(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);

        set_position(&shell, NotificationsPosition::BottomLeft, cx);
        let toast = bounds(cx, part("toast", id));
        assert_eq!(toast.origin, point(px(8.0), px(728.0)));

        // At the top right, 3 px below the 35 px title bar.
        set_position(&shell, NotificationsPosition::TopRight, cx);
        let toast = bounds(cx, part("toast", id));
        assert_eq!(toast.origin, point(px(742.0), px(43.0)));
    }

    #[gpui::test]
    fn without_the_status_bar_toasts_show_3_px_from_the_bottom(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
        shell.update(cx, |shell, cx| {
            shell.settings.workbench.status_bar_visible = false;
            cx.notify();
        });
        cx.run_until_parked();
        let toast = bounds(cx, part("toast", id));
        assert_eq!(
            toast.origin.y + toast.size.height,
            px(800.0 - 3.0 - 4.0 - 1.0)
        );
    }
}
