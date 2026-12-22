//! The notification center: VS Code 1.150.0's `notificationsCenter.ts` and
//! `media/notificationsCenter.css`, and the status bar's bell, `notificationsStatus.ts` (MIT,
//! Copyright (c) Microsoft Corporation). The center shows every notification, newest first, below
//! a 35 px header with its title and its actions, 7 px from the window's side and above the status
//! bar; the bell at the end of the status bar shows and hides it, with a dot while there are new
//! ones.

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
