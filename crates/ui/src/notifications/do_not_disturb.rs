//! Do Not Disturb: VS Code 1.150.0's `notifications.toggleDoNotDisturbMode` and the filter of
//! `notificationService.ts` (MIT, Copyright (c) Microsoft Corporation). While it is on, only
//! errors show as toasts: the others go to the center without one; turning it on hides the
//! toasts and the center, the bell is crossed out, and the app keeps it for every window
//! (`notifications.doNotDisturbMode`).

use gpui::{Context, Window};

use crate::context_menu::{MenuEntry, MenuItem, entries};
use crate::notifications::Notifications;
use crate::notifications::model::{Filter, Filters};
use crate::shell::Shell;

impl Notifications {
    /// The global filter is `ERROR`.
    pub fn do_not_disturb(&self) -> bool {
        self.model.filters().global == Filter::Error
    }

    /// `setFilter`: on, the toasts and the center hide (`onDidChangeFilter`), and new
    /// notifications that are no errors come without a toast.
    pub fn set_do_not_disturb(&mut self, on: bool, cx: &mut Context<Self>) {
        let filters = Filters {
            global: if on { Filter::Error } else { Filter::Off },
            ..self.model.filters().clone()
        };
        self.model.set_filters(filters);
        if on {
            self.hide_toasts(cx);
            self.hide_center(cx);
        }
        cx.notify();
    }

    /// The center's Configure Do Not Disturb dropdown, without sources: they have none here.
    pub fn do_not_disturb_menu(&self) -> Vec<MenuEntry> {
        let label = if self.do_not_disturb() {
            "Disable Do Not Disturb Mode"
        } else {
            "Enable Do Not Disturb Mode"
        };
        entries(vec![vec![MenuItem {
            label: label.into(),
            command: "notifications.toggleDoNotDisturbMode",
            keys: None,
            enabled: true,
            checked: false,
        }]])
    }
}

impl Shell {
    /// `notifications.toggleDoNotDisturbMode`, kept for every window.
    pub fn toggle_do_not_disturb(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let on = !self.notifications.read(cx).do_not_disturb();
        self.set_do_not_disturb(on, cx);
    }

    /// `setFilter`, kept for every window.
    pub(crate) fn set_do_not_disturb(&mut self, on: bool, cx: &mut Context<Self>) {
        self.notifications.update(cx, |notifications, cx| {
            notifications.set_do_not_disturb(on, cx)
        });
        if let Some(store) = &self.store
            && let Err(error) = store.save_do_not_disturb(on)
        {
            eprintln!("could not keep Do Not Disturb: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
    use state::StateStore;

    use crate::icons;
    use crate::keymap;
    use crate::notifications::model::{ItemId, Notification, Severity};
    use crate::notifications::toasts::FADE_IN;
    use crate::shell::Shell;
    use crate::status_bar::StatusItem;

    fn start(
        store: Option<Rc<StateStore>>,
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (shell, cx)
    }

    fn notify(
        shell: &Entity<Shell>,
        severity: Severity,
        message: &str,
        cx: &mut VisualTestContext,
    ) -> ItemId {
        let notification = Notification::new(severity, message);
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

    fn toast(cx: &mut VisualTestContext, id: ItemId) -> bool {
        let name = format!("notification-toast-{}", id.0);
        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
    }

    fn bell(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> StatusItem {
        shell.read_with(cx, |shell, cx| {
            shell
                .status_items(cx)
                .into_iter()
                .find(|item| item.name == "status-notifications")
                .unwrap()
        })
    }

    #[gpui::test]
    fn do_not_disturb_shows_only_errors_as_toasts(cx: &mut TestAppContext) {
        let (shell, cx) = start(None, cx);
        let before = notify(&shell, Severity::Info, "Before", cx);
        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        // The toasts go; the notification stays.
        assert!(!toast(cx, before));
        let bell_item = bell(&shell, cx);
        assert_eq!(bell_item.icon, Some(icons::BELL_OFF));
        assert_eq!(
            bell_item.tooltip.as_deref(),
            Some("Do Not Disturb Mode is Enabled")
        );

        let info = notify(&shell, Severity::Info, "Info", cx);
        let warning = notify(&shell, Severity::Warning, "Warning", cx);
        let error = notify(&shell, Severity::Error, "Error", cx);
        assert!(!toast(cx, info));
        assert!(!toast(cx, warning));
        assert!(toast(cx, error));
        // The center has them all.
        let count = shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).model.notifications().len()
        });
        assert_eq!(count, 4);

        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        assert_eq!(bell(&shell, cx).icon, Some(icons::BELL_DOT));
        let later = notify(&shell, Severity::Info, "Later", cx);
        assert!(toast(cx, later));
    }

    #[gpui::test]
    fn turning_do_not_disturb_on_hides_the_center(cx: &mut TestAppContext) {
        let (shell, cx) = start(None, cx);
        notify(&shell, Severity::Info, "One", cx);
        run(&shell, "notifications.showList", cx);
        assert!(cx.debug_bounds("notification-center").is_some());
        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        assert!(cx.debug_bounds("notification-center").is_none());
    }

    #[gpui::test]
    fn the_center_turns_do_not_disturb_on_and_off(cx: &mut TestAppContext) {
        let (shell, cx) = start(None, cx);
        run(&shell, "notifications.showList", cx);
        let button = cx
            .debug_bounds("notification-center-do-not-disturb")
            .unwrap();
        // Between Clear All and the position.
        let clear = cx.debug_bounds("notification-center-clear-all").unwrap();
        let position = cx.debug_bounds("notification-center-position").unwrap();
        assert_eq!(button.origin.x, clear.origin.x + clear.size.width);
        assert_eq!(position.origin.x, button.origin.x + button.size.width);
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        let items = shell.read_with(cx, |shell, cx| {
            let (menu, _) = shell.context_menu.as_ref().unwrap();
            menu.read(cx).items()
        });
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label.as_ref(), "Enable Do Not Disturb Mode");
        assert_eq!(items[0].command, "notifications.toggleDoNotDisturbMode");
        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        let on = shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb()
        });
        assert!(on);
        let label = shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb_menu()[0].clone()
        });
        let crate::context_menu::MenuEntry::Item(item) = label else {
            panic!("a line");
        };
        assert_eq!(item.label.as_ref(), "Disable Do Not Disturb Mode");
    }

    #[gpui::test]
    fn do_not_disturb_is_kept_for_the_next_window(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, cx) = start(Some(store.clone()), cx);
        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        assert!(store.load_do_not_disturb().unwrap());
        let (next, cx) = cx.add_window_view(|window, cx| {
            Shell::new(
                Arc::new(backend::LocalBackend),
                Some(store.clone()),
                window,
                cx,
            )
        });
        let on = next.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb()
        });
        assert!(on);
    }
}
