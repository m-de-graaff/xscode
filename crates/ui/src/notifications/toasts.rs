//! The toasts: VS Code 1.150.0's `notificationsToasts.ts` and `media/notificationsToasts.css`
//! (MIT, Copyright (c) Microsoft Corporation). New notifications show at the bottom right, 3 px
//! from the window's side and above the status bar, the newest at the top, each with 4 px
//! around it and at most 450 px wide, with 4 px corners and VS Code's large shadow.

use gpui::{AnyElement, BoxShadow, Context, IntoElement, Window, div, point, prelude::*, px, rgba};

use crate::active_theme;
use crate::notifications::Notifications;
use crate::notifications::row;

/// `NotificationsToasts.MAX_WIDTH`.
const MAX_WIDTH: f32 = 450.0;
/// From the window's side, and from the bottom: `notificationsToasts.css`.
const INSET: f32 = 3.0;
const STATUS_BAR_HEIGHT: f32 = 22.0;
/// Around each toast.
const TOAST_MARGIN: f32 = 4.0;
const RADIUS: f32 = 4.0;
/// `--vscode-shadow-lg`.
const SHADOW_BLUR: f32 = 12.0;
const SHADOW: u32 = 0x00000024;

/// The toasts, at the bottom right of the window.
pub fn render(
    notifications: &mut Notifications,
    window: &mut Window,
    cx: &mut Context<Notifications>,
) -> AnyElement {
    let colors = active_theme::colors(cx);
    let viewport = window.viewport_size();
    // `computeMaxDimensions`: 8 px from each side at most.
    let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
    let mut elements = Vec::new();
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
        let Some(item) = notifications.model.get(id) else {
            continue;
        };
        let height = row::height(item, layout);
        let hovered = notifications.hovered == Some(id);
        let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
        let border = colors.notification_toast_border;
        let toast = div()
            .id(("notification-toast", id.0))
            .m(px(TOAST_MARGIN))
            .rounded(px(RADIUS))
            .when(border & 0xff != 0, |toast| {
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
            .child(
                div()
                    .debug_selector(move || format!("notification-toast-{}", id.0))
                    .w(px(width))
                    .h(px(height))
                    .overflow_hidden()
                    .rounded(px(RADIUS))
                    .child(content),
            );
        elements.push(toast.into_any_element());
    }
    let bottom = if notifications.status_bar {
        STATUS_BAR_HEIGHT + INSET
    } else {
        INSET
    };
    div()
        .debug_selector(|| "notification-toasts".into())
        .absolute()
        .right(px(INSET))
        .bottom(px(bottom))
        .flex()
        .flex_col()
        .children(elements)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{
        Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
    };

    use crate::keymap;
    use crate::notifications::model::{
        Action, Actions, ItemId, Notification, ProgressStart, Severity, Source, Text,
    };
    use crate::shell::Shell;

    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn notify(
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
}
