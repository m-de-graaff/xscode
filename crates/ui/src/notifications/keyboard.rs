//! The notifications from the keyboard: VS Code 1.150.0's `notificationsCommands.ts` (MIT,
//! Copyright (c) Microsoft Corporation). Ctrl+K Ctrl+Shift+N shows the center with its first
//! notification focused; Escape hides the center, or the toasts; with a notification focused,
//! Up and Down move between toasts (in the center, between its rows), Right and Left expand and
//! collapse it, Space and Enter toggle it, and Delete closes it. The window's keys know
//! `notificationCenterVisible` and `notificationToastsVisible`, and a focused notification
//! `notificationFocus`.

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

    use crate::keymap;
    use crate::notifications::model::{ItemId, Notification, Severity, Source};
    use crate::notifications::toasts::FADE_IN;
    use crate::shell::Shell;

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

    fn notify(shell: &Entity<Shell>, message: &str, cx: &mut VisualTestContext) -> ItemId {
        let notification = Notification::new(Severity::Error, message);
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

    fn keys(cx: &mut VisualTestContext, keys: &str) {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
    }

    fn focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<ItemId> {
        cx.update(|window, cx| {
            let notifications = shell.read(cx).notifications.read(cx);
            notifications.focused(window)
        })
    }

    fn center_visible(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
        shell.read_with(cx, |shell, cx| shell.notifications.read(cx).center_visible)
    }

    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
        shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).model.notifications().len()
        })
    }

    fn expanded(shell: &Entity<Shell>, id: ItemId, cx: &mut VisualTestContext) -> bool {
        shell.read_with(cx, |shell, cx| {
            shell
                .notifications
                .read(cx)
                .model
                .get(id)
                .unwrap()
                .expanded()
        })
    }

    fn contexts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
        shell.read_with(cx, |shell, _| {
            let context = shell.key_context();
            (
                context.contains("notificationCenterVisible"),
                context.contains("notificationToastsVisible"),
            )
        })
    }

    #[gpui::test]
    fn ctrl_k_ctrl_shift_n_shows_the_center_with_its_first_notification_focused(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = start(cx);
        let older = notify(&shell, "Older", cx);
        let newer = notify(&shell, "Newer", cx);
        assert_eq!(contexts(&shell, cx), (false, true));
        keys(cx, "ctrl-k ctrl-shift-n");
        assert!(center_visible(&shell, cx));
        assert_eq!(contexts(&shell, cx), (true, false));
        assert_eq!(focused(&shell, cx), Some(newer));
        // The focused row shows its actions without the mouse.
        assert!(shown(cx, format!("notification-close-{}", newer.0)));
        assert!(!shown(cx, format!("notification-close-{}", older.0)));

        keys(cx, "down");
        assert_eq!(focused(&shell, cx), Some(older));
        assert!(shown(cx, format!("notification-close-{}", older.0)));
        keys(cx, "up");
        assert_eq!(focused(&shell, cx), Some(newer));
        keys(cx, "end");
        assert_eq!(focused(&shell, cx), Some(older));
        keys(cx, "home");
        assert_eq!(focused(&shell, cx), Some(newer));

        keys(cx, "escape");
        assert!(!center_visible(&shell, cx));
        assert_eq!(focused(&shell, cx), None);
        assert_eq!(count(&shell, cx), 2);
    }

    #[gpui::test]
    fn a_focused_notification_expands_collapses_toggles_and_closes(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let older = shell.update(cx, |shell, cx| {
            let notification =
                Notification::new(Severity::Info, "Older").with_source(Source::label("Git"));
            shell.notify(notification, cx).unwrap()
        });
        let newer = shell.update(cx, |shell, cx| {
            let notification =
                Notification::new(Severity::Info, "Newer").with_source(Source::label("Git"));
            shell.notify(notification, cx).unwrap()
        });
        keys(cx, "ctrl-k ctrl-shift-n");
        keys(cx, "right");
        assert!(expanded(&shell, newer, cx));
        keys(cx, "left");
        assert!(!expanded(&shell, newer, cx));
        keys(cx, "space");
        assert!(expanded(&shell, newer, cx));
        keys(cx, "enter");
        assert!(!expanded(&shell, newer, cx));
        // Delete closes it; the next takes the focus.
        keys(cx, "delete");
        assert_eq!(count(&shell, cx), 1);
        assert_eq!(focused(&shell, cx), Some(older));
        keys(cx, "delete");
        assert_eq!(count(&shell, cx), 0);
        assert!(!center_visible(&shell, cx));
    }

    #[gpui::test]
    fn the_toasts_can_be_focused_and_gone_through(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let first = notify(&shell, "First", cx);
        let second = notify(&shell, "Second", cx);
        let third = notify(&shell, "Third", cx);
        run(&shell, "notifications.focusToasts", cx);
        // The newest, at the top.
        assert_eq!(focused(&shell, cx), Some(third));
        assert!(shown(cx, format!("notification-close-{}", third.0)));
        keys(cx, "down");
        assert_eq!(focused(&shell, cx), Some(second));
        keys(cx, "down");
        assert_eq!(focused(&shell, cx), Some(first));
        // There is none below the last.
        keys(cx, "down");
        assert_eq!(focused(&shell, cx), Some(first));
        keys(cx, "pageup");
        assert_eq!(focused(&shell, cx), Some(third));
        keys(cx, "pagedown");
        assert_eq!(focused(&shell, cx), Some(first));
        keys(cx, "up");
        assert_eq!(focused(&shell, cx), Some(second));

        // Closing the focused toast moves the focus to the next.
        keys(cx, "delete");
        assert_eq!(focused(&shell, cx), Some(first));

        // Escape hides the toasts, and the notifications stay.
        keys(cx, "escape");
        assert!(!shown(cx, format!("notification-toast-{}", first.0)));
        assert!(!shown(cx, format!("notification-toast-{}", third.0)));
        assert_eq!(count(&shell, cx), 2);
        assert_eq!(focused(&shell, cx), None);
        assert_eq!(contexts(&shell, cx), (false, false));
    }

    #[gpui::test]
    fn escape_hides_the_toasts_without_their_focus(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, "Hello", cx);
        keys(cx, "escape");
        assert!(!shown(cx, format!("notification-toast-{}", id.0)));
        assert_eq!(count(&shell, cx), 1);
    }

    #[gpui::test]
    fn a_focused_toast_stays(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let id = notify(&shell, "Hello", cx);
        run(&shell, "notifications.focusToasts", cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(60));
        cx.run_until_parked();
        assert!(shown(cx, format!("notification-toast-{}", id.0)));
    }

    #[gpui::test]
    fn a_click_on_a_row_focuses_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let older = notify(&shell, "Older", cx);
        notify(&shell, "Newer", cx);
        run(&shell, "notifications.showList", cx);
        let row = cx
            .debug_bounds(Box::leak(
                format!("notification-row-{}", older.0).into_boxed_str(),
            ))
            .unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(focused(&shell, cx), Some(older));
    }
}
