//! The notifications from the keyboard: VS Code 1.150.0's `notificationsCommands.ts` (MIT,
//! Copyright (c) Microsoft Corporation). Ctrl+K Ctrl+Shift+N shows the center with its first
//! notification focused; Escape hides the center, or the toasts; with a notification focused,
//! Up and Down move between toasts (in the center, between its rows), Right and Left expand and
//! collapse it, Space and Enter toggle it, and Delete closes it. The window's keys know
//! `notificationCenterVisible` and `notificationToastsVisible`, and a focused notification
//! `notificationFocus`.

use gpui::{App, Context, Window};

use crate::keymap::RunCommand;
use crate::notifications::model::ItemId;
use crate::notifications::{Notifications, NotificationsEvent};
use crate::shell::Shell;

impl Notifications {
    /// The focused notification, while the center or a toast has the keyboard.
    pub fn focused(&self, window: &Window) -> Option<ItemId> {
        self.focused_id.filter(|_| self.focus.is_focused(window))
    }

    /// Whether the row of this notification is the focused one, as `.monaco-list:focus
    /// .monaco-list-row.focused`.
    pub(super) fn row_focused(&self, id: ItemId, window: &Window) -> bool {
        self.focused(window) == Some(id)
    }

    /// The keyboard went elsewhere.
    pub fn forget_focus(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.focused_id.take() {
            self.last_focused = Some(id);
        }
        cx.notify();
    }

    /// The keyboard came back, as from a menu or the command palette: to the notification that
    /// had it, or else to the first.
    pub fn regain_focus(&mut self, cx: &mut Context<Self>) {
        if self.focused_id.is_some() {
            return;
        }
        let ids = self.focusable();
        self.focused_id = self
            .last_focused
            .take()
            .filter(|id| ids.contains(id))
            .or_else(|| ids.first().copied());
        cx.notify();
    }

    /// What the keyboard moves among: the rows of the center, or the toasts that show.
    fn focusable(&self) -> Vec<ItemId> {
        if self.center_visible {
            self.model
                .notifications()
                .iter()
                .map(|item| item.id)
                .collect()
        } else {
            self.shown_toasts.clone()
        }
    }

    /// `notificationToastsVisible`.
    pub fn toasts_visible(&self) -> bool {
        !self.toasts.is_empty()
    }

    /// Takes the keyboard to this notification, in the center or in its toast.
    pub(super) fn focus_on(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
        self.focused_id = Some(id);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The focused notification went: in the center the row now at its place, or the one above
    /// it; among the toasts the next, or the one before (`removeToast`); otherwise the editor.
    pub(super) fn focus_after_removal(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
        let next = if self.center_visible {
            let notifications = self.model.notifications();
            notifications
                .get(index)
                .or_else(|| {
                    index
                        .checked_sub(1)
                        .and_then(|index| notifications.get(index))
                })
                .map(|item| item.id)
        } else {
            self.shown_toasts
                .iter()
                .position(|toast| *toast == id)
                .and_then(|at| {
                    self.shown_toasts
                        .get(at + 1)
                        .or_else(|| at.checked_sub(1).and_then(|at| self.shown_toasts.get(at)))
                        .copied()
                })
        };
        self.focused_id = next;
        self.show_focused_row();
        if next.is_none() {
            cx.emit(NotificationsEvent::FocusEditor);
        }
    }

    /// Scrolls the center to its focused row, as VS Code's list does (`reveal`).
    fn show_focused_row(&self) {
        let rows = self.model.notifications();
        if self.center_visible
            && let Some(at) = rows
                .iter()
                .position(|item| Some(item.id) == self.focused_id)
        {
            self.list_scroll.scroll_to_item(at);
        }
    }

    /// `notifications.hideToasts`: the notifications stay, in the center.
    pub fn hide_toasts(&mut self, cx: &mut Context<Self>) {
        for id in self.toasts.clone() {
            self.remove_toast(id, cx);
        }
        if !self.center_visible {
            self.focused_id = None;
            self.last_focused = None;
            cx.emit(NotificationsEvent::FocusEditor);
        }
    }

    /// The notification the keyboard is on (`getNotificationFromContext`).
    fn current(&self) -> Option<ItemId> {
        self.focused_id.filter(|id| self.model.get(*id).is_some())
    }

    /// Moves the focus among the shown toasts, or in the center among its rows: `by` rows, or to
    /// the first or the last.
    fn move_focus(&mut self, to: Move, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ids = self.focusable();
        let Some(last) = ids.len().checked_sub(1) else {
            return false;
        };
        let at = self
            .focused_id
            .and_then(|id| ids.iter().position(|other| *other == id));
        let target = match (to, at) {
            (Move::First, _) => 0,
            (Move::Last, _) => last,
            (Move::Next, Some(at)) => (at + 1).min(last),
            (Move::Previous, Some(at)) => at.saturating_sub(1),
            (Move::Next | Move::Previous, None) => 0,
        };
        self.focus_on(ids[target], window, cx);
        self.show_focused_row();
        true
    }

    /// The commands of a focused notification, and those of the list of the center; `false` for
    /// any other.
    pub(super) fn run_key(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let center = self.center_visible;
        match id {
            "list.focusDown" if center => self.move_focus(Move::Next, window, cx),
            "list.focusUp" if center => self.move_focus(Move::Previous, window, cx),
            "list.focusFirst" | "list.focusPageUp" if center => {
                self.move_focus(Move::First, window, cx)
            }
            "list.focusLast" | "list.focusPageDown" if center => {
                self.move_focus(Move::Last, window, cx)
            }
            _ => false,
        }
    }

    /// `notifications.focusNextToast` and the others, while a toast has the keyboard.
    fn focus_toast(&mut self, to: Move, window: &mut Window, cx: &mut Context<Self>) {
        if self.center_visible || !self.focus.is_focused(window) {
            return;
        }
        self.move_focus(to, window, cx);
    }
}

#[derive(Debug, Clone, Copy)]
enum Move {
    First,
    Last,
    Next,
    Previous,
}

impl Shell {
    fn with_notifications<R>(
        &mut self,
        cx: &mut App,
        update: impl FnOnce(&mut Notifications, &mut Context<Notifications>) -> R,
    ) -> R {
        self.notifications.update(cx, update)
    }

    /// The keyboard goes back to the center after one of its dropdowns, or to the editor when the
    /// center is gone.
    pub(crate) fn focus_notification_center(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notifications = self.notifications.read(cx);
        if notifications.center_visible {
            let focus = notifications.focus.clone();
            window.focus(&focus, cx);
        } else {
            self.focus_active_editor(window, cx);
        }
    }

    /// `notifications.focusToasts`: the newest toast.
    pub fn focus_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |notifications, cx| {
            if notifications.center_visible {
                return;
            }
            if let Some(first) = notifications.shown_toasts.first().copied() {
                notifications.focus_on(first, window, cx);
            }
        });
    }

    /// `notifications.hideToasts`
    pub fn hide_toasts(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |notifications, cx| notifications.hide_toasts(cx));
    }

    /// `notifications.focusNextToast`
    pub fn focus_next_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Next, window, cx));
    }

    /// `notifications.focusPreviousToast`
    pub fn focus_previous_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Previous, window, cx));
    }

    /// `notifications.focusFirstToast`
    pub fn focus_first_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| n.focus_toast(Move::First, window, cx));
    }

    /// `notifications.focusLastToast`
    pub fn focus_last_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Last, window, cx));
    }

    /// `notification.expand`
    pub fn expand_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| {
            if let Some(id) = n.current() {
                n.expand(id, cx);
            }
        });
    }

    /// `notification.collapse`
    pub fn collapse_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| {
            if let Some(id) = n.current() {
                n.collapse(id, cx);
            }
        });
    }

    /// `notification.toggle`
    pub fn toggle_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| {
            if let Some(id) = n.current() {
                n.model.toggle(id);
                n.changed(cx);
            }
        });
    }

    /// `notification.clear`: closes it, unless its progress runs.
    pub fn clear_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| {
            let Some(id) = n.current() else {
                return;
            };
            if n.model
                .get(id)
                .is_some_and(|item| !item.has_active_progress())
            {
                n.close(id, cx);
            }
        });
    }

    /// `notification.acceptPrimaryAction`: the first button of the focused notification, or of
    /// the newest.
    pub fn accept_notification_primary_action(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.with_notifications(cx, |n, cx| {
            let id = n
                .current()
                .or_else(|| n.model.notifications().first().map(|item| item.id));
            if let Some(id) = id {
                n.run_button(id, 0, cx);
            }
        });
    }
}

/// The list commands of the center, which the window would not know.
pub(super) fn on_list_command(
    notifications: &mut Notifications,
    command: &RunCommand,
    window: &mut Window,
    cx: &mut Context<Notifications>,
) {
    if !notifications.run_key(&command.id, window, cx) {
        cx.propagate();
    }
}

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
        shell.read_with(cx, |shell, cx| {
            let context = shell.key_context(cx);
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
    fn the_focused_notification_is_the_same_after_another_app(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let older = notify(&shell, "Older", cx);
        notify(&shell, "Newer", cx);
        keys(cx, "ctrl-k ctrl-shift-n");
        keys(cx, "down");
        cx.deactivate_window();
        cx.run_until_parked();
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        assert_eq!(focused(&shell, cx), Some(older));
        keys(cx, "delete");
        assert_eq!(count(&shell, cx), 1);
    }

    #[gpui::test]
    fn a_dropdown_of_the_center_gives_the_keyboard_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_text("", window, cx)));
        cx.run_until_parked();
        let older = notify(&shell, "Older", cx);
        notify(&shell, "Newer", cx);
        keys(cx, "ctrl-k ctrl-shift-n");
        keys(cx, "down");
        let open_menu = |cx: &mut VisualTestContext| {
            let at = cx
                .debug_bounds("notification-center-do-not-disturb")
                .unwrap()
                .center();
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
            assert!(shell.read_with(cx, |shell, _| shell.context_menu.is_some()));
        };
        open_menu(cx);
        keys(cx, "escape");
        assert!(center_visible(&shell, cx));
        assert_eq!(focused(&shell, cx), Some(older));
        // Do Not Disturb hides the center: the editor has the keyboard.
        open_menu(cx);
        keys(cx, "down enter");
        assert!(!center_visible(&shell, cx));
        cx.simulate_input("typed");
        let text = shell.read_with(cx, |shell, cx| {
            let doc = shell.active_doc().unwrap();
            doc.view.read(cx).editor.buffer().text()
        });
        assert_eq!(text, "typed");
    }

    #[gpui::test]
    fn escape_closes_a_menu_before_the_toasts(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        notify(&shell, "Error", cx);
        let entries = shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb_menu()
        });
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                let at = gpui::point(px(300.0), px(300.0));
                let owner = crate::workspace::MenuOwner::Editors;
                shell.show_context_menu(entries, at, owner, window, cx)
            })
        });
        cx.run_until_parked();
        keys(cx, "escape");
        assert!(shell.read_with(cx, |shell, _| shell.context_menu.is_none()));
        assert_eq!(contexts(&shell, cx), (false, true));
        keys(cx, "escape");
        assert_eq!(contexts(&shell, cx), (false, false));
    }

    #[gpui::test]
    fn the_center_scrolls_to_the_focused_notification(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let oldest = notify(&shell, "0", cx);
        for n in 1..15 {
            notify(&shell, &n.to_string(), cx);
        }
        keys(cx, "ctrl-k ctrl-shift-n");
        let inside = |id: ItemId, cx: &mut VisualTestContext| {
            let name = format!("notification-row-{}", id.0);
            let row = cx.debug_bounds(Box::leak(name.into_boxed_str())).unwrap();
            let center = cx.debug_bounds("notification-center").unwrap();
            row.origin.y >= center.origin.y && row.bottom() <= center.bottom()
        };
        assert!(!inside(oldest, cx));
        keys(cx, "end");
        assert_eq!(focused(&shell, cx), Some(oldest));
        assert!(inside(oldest, cx));
    }

    #[gpui::test]
    fn accept_primary_action_takes_the_newest_notification_without_a_toast(
        cx: &mut TestAppContext,
    ) {
        use crate::notifications::model::{Action, Actions};
        let (shell, cx) = start(cx);
        let action = Action::new("quiet", "Quiet", |shell, _, cx| {
            shell.set_do_not_disturb(true, cx)
        });
        let notification = Notification::new(Severity::Error, "Failed")
            .with_actions(Actions::primary(vec![action]));
        shell.update(cx, |shell, cx| shell.notify(notification, cx));
        cx.run_until_parked();
        run(&shell, "notifications.hideToasts", cx);
        run(&shell, "notification.acceptPrimaryAction", cx);
        assert!(shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb()
        }));
        assert_eq!(count(&shell, cx), 0);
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
