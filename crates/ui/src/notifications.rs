//! Notifications: VS Code 1.150.0's `workbench/browser/parts/notifications/` (MIT, Copyright (c)
//! Microsoft Corporation). [`model::Model`] keeps them, newest first, as `NotificationsModel`
//! does; [`Notifications`] shows them as toasts (`toasts.rs`) or in the center (`center.rs`),
//! each drawn as a row of `notificationsViewer.ts` (`row.rs`). A button, a link or a menu goes
//! to the shell as a [`NotificationsEvent`].

pub mod center;
pub mod do_not_disturb;
pub mod keyboard;
// Not every priority is used yet: those of VS Code's extensions.
#[allow(dead_code)]
pub mod model;
pub mod row;
#[cfg(test)]
pub mod testing;
pub mod toasts;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{
    App, AsyncWindowContext, Context, EventEmitter, FocusHandle, IntoElement, Pixels, Point,
    Render, ScrollHandle, Task, Window, div, prelude::*,
};
use settings::NotificationsPosition;

use crate::context_menu::MenuEntry;
use crate::notifications::model::{
    ChangeKind, ItemId, Model, Node, Notification, Priority, Run, Severity,
};
use crate::notifications::row::RowLayout;
use crate::shell::Shell;

/// What a notification asks the window to do.
#[derive(Clone)]
pub enum NotificationsEvent {
    /// A button of a notification.
    Run(Run),
    /// A link to `command:<id>`.
    Command(String),
    /// Any other link.
    OpenUrl(String),
    /// A dropdown of the center, at the mouse.
    Menu(Vec<MenuEntry>, Point<Pixels>),
    /// The focused notification went: the editor gets the keyboard if they had it.
    FocusEditor,
}

pub struct Notifications {
    pub model: Model,
    /// `workbench.notifications.position`.
    pub position: NotificationsPosition,
    /// The status bar shows: the toasts are above it.
    pub status_bar: bool,
    /// The title bar shows: toasts at the top right are below it.
    pub title_bar: bool,
    /// The notifications that have a toast, newest first; those that do not fit are not drawn.
    toasts: Vec<ItemId>,
    /// The toast under the mouse.
    hovered: Option<ItemId>,
    /// How each shown notification was laid out at the last draw.
    layouts: HashMap<ItemId, RowLayout>,
    /// The window is the active one: toasts wait for it before they start to hide.
    window_active: bool,
    /// The timer that hides each toast.
    purges: HashMap<ItemId, Task<()>>,
    /// Toasts whose time ran out while the window was not active.
    waiting: Vec<ItemId>,
    /// `IntervalCounter`: when the toasts being counted started, and how many there were.
    added: Option<(Instant, usize)>,
    /// The center shows, in place of the toasts.
    pub center_visible: bool,
    /// The keyboard in the center or in a toast: `notificationFocus`.
    pub focus: FocusHandle,
    /// The focused notification of the center or of the toasts, while they have the keyboard.
    focused_id: Option<ItemId>,
    /// The one that was focused when the keyboard went elsewhere, for when it comes back.
    last_focused: Option<ItemId>,
    /// How far the center's list is scrolled.
    list_scroll: ScrollHandle,
    /// The toasts drawn at the last draw, newest first.
    shown_toasts: Vec<ItemId>,
    /// The notifications added while the center did not show, less those closed meanwhile: the
    /// bell's dot (`newNotificationsCount`).
    new_count: usize,
}

/// `NotificationsToasts.PURGE_TIMEOUT`.
fn purge_timeout(severity: Severity) -> Duration {
    match severity {
        Severity::Info => Duration::from_secs(10),
        Severity::Warning => Duration::from_secs(12),
        Severity::Error => Duration::from_secs(15),
    }
}

/// `SPAM_PROTECTION`: no more than 3 toasts in 800 ms.
const SPAM_INTERVAL: Duration = Duration::from_millis(800);
const SPAM_LIMIT: usize = 3;

/// Shows a notification in the window's shell, from work that has no handle on it.
pub fn show(notification: Notification, cx: &mut AsyncWindowContext) {
    let _ = cx.update(|window, cx| show_in(notification, window, cx));
}

/// Shows a notification in the window's shell once the current update is done, from a view that
/// has no handle on it.
pub fn show_in(notification: Notification, window: &mut Window, cx: &mut App) {
    if let Some(Some(shell)) = window.root::<Shell>() {
        window.defer(cx, move |_, cx| {
            shell.update(cx, |shell, cx| shell.notify(notification, cx));
        });
    }
}

/// An error notification without buttons: `INotificationService.error`.
pub fn error(message: impl Into<model::Text>) -> Notification {
    Notification::new(Severity::Error, message)
}

impl EventEmitter<NotificationsEvent> for Notifications {}

impl Notifications {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            focused_id: None,
            last_focused: None,
            list_scroll: ScrollHandle::new(),
            shown_toasts: Vec::new(),
            model: Model::default(),
            position: NotificationsPosition::BottomRight,
            status_bar: true,
            title_bar: true,
            toasts: Vec::new(),
            hovered: None,
            layouts: HashMap::new(),
            window_active: true,
            purges: HashMap::new(),
            waiting: Vec::new(),
            added: None,
            center_visible: false,
            new_count: 0,
        }
    }

    /// Shows a notification: `INotificationService.notify`. `None` when it has nothing to show.
    pub fn add(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
        let id = self.model.add(notification);
        self.changed(cx);
        id
    }

    pub fn close(&mut self, id: ItemId, cx: &mut Context<Self>) {
        self.model.close(id);
        self.changed(cx);
    }

    pub fn expand(&mut self, id: ItemId, cx: &mut Context<Self>) {
        self.model.expand(id);
        self.changed(cx);
    }

    pub fn collapse(&mut self, id: ItemId, cx: &mut Context<Self>) {
        self.model.collapse(id);
        self.changed(cx);
    }

    /// Changes the progress of a notification, or anything else of the model.
    #[cfg(test)]
    pub fn update_progress(
        &mut self,
        _id: ItemId,
        change: impl FnOnce(&mut Model),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.model);
        self.changed(cx);
    }

    /// Runs a button of the notification, and closes it unless the button keeps it open.
    pub fn run_button(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
        let Some(action) = self
            .model
            .get(id)
            .and_then(|item| item.actions.primary.get(index))
            .filter(|action| action.enabled)
            .cloned()
        else {
            return;
        };
        cx.emit(NotificationsEvent::Run(action.run.clone()));
        if !action.keep_open {
            self.close(id, cx);
        }
    }

    /// Opens the message's link with this index: `command:` runs a command.
    pub fn open_link(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.model.get(id) else {
            return;
        };
        let href = item
            .message
            .nodes
            .iter()
            .filter_map(|node| match node {
                Node::Link(link) => Some(link.href.clone()),
                Node::Text(_) => None,
            })
            .nth(index);
        if let Some(href) = href {
            match href.strip_prefix("command:") {
                Some(command) => cx.emit(NotificationsEvent::Command(command.to_owned())),
                None => cx.emit(NotificationsEvent::OpenUrl(href)),
            }
        }
    }

    /// How many lines the notification's message took at the last draw, expanded.
    #[cfg(test)]
    pub fn message_lines(&self, id: ItemId) -> Option<usize> {
        self.layouts.get(&id).map(|layout| layout.lines)
    }

    /// What the second row says of the source: `Source: {0}`, while it is expanded.
    #[cfg(test)]
    pub fn source_text(&self, id: ItemId) -> Option<String> {
        let item = self.model.get(id)?;
        let source = item.source_label()?;
        item.expanded().then(|| format!("Source: {source}"))
    }

    /// The window became active or stopped being: toasts whose time ran out meanwhile start it
    /// again.
    pub fn set_window_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.window_active = active;
        if active {
            for id in std::mem::take(&mut self.waiting) {
                self.arm(id, cx);
            }
        }
    }

    /// `addToast`: a toast for the notification, unless too many came at once.
    fn add_toast(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let Some(item) = self.model.get(id) else {
            return;
        };
        if item.priority == Priority::Silent {
            return;
        }
        let now = cx.background_executor().now();
        let count = match self.added {
            Some((start, count)) if now.duration_since(start) <= SPAM_INTERVAL => count + 1,
            _ => {
                self.added = Some((now, 0));
                1
            }
        };
        if let Some(added) = &mut self.added {
            added.1 = count;
        }
        if count > SPAM_LIMIT {
            return;
        }
        self.toasts.insert(0, id);
        self.arm(id, cx);
    }

    /// `purgeNotification`: hides the toast after its severity's time, unless then it is sticky,
    /// under the mouse or the window is not active.
    fn arm(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let Some(item) = self.model.get(id) else {
            return;
        };
        let timeout = purge_timeout(item.severity);
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(timeout).await;
            let _ = this.update(cx, |this, cx| this.purge(id, cx));
        });
        self.purges.insert(id, task);
    }

    fn purge(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let Some(item) = self.model.get(id) else {
            return;
        };
        if !self.window_active {
            if !self.waiting.contains(&id) {
                self.waiting.push(id);
            }
        } else if item.sticky() || self.hovered == Some(id) || self.focused_id == Some(id) {
            self.arm(id, cx);
        } else {
            self.remove_toast(id, cx);
        }
    }

    /// `removeToast`: the notification stays, without its toast.
    fn remove_toast(&mut self, id: ItemId, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| *toast != id);
        self.purges.remove(&id);
        self.waiting.retain(|waiting| *waiting != id);
        self.layouts.remove(&id);
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        self.model.update_visibility(id, false);
        cx.notify();
    }

    fn set_hovered(&mut self, id: ItemId, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hovered = Some(id);
        } else if self.hovered == Some(id) {
            self.hovered = None;
        }
        cx.notify();
    }

    /// Takes what changed in the model into the toasts.
    fn changed(&mut self, cx: &mut Context<Self>) {
        for change in self.model.take_changes() {
            match change.kind {
                ChangeKind::Add => {
                    if self.center_visible {
                        self.model.update_visibility(change.item, true);
                    } else {
                        self.new_count += 1;
                        self.add_toast(change.item, cx);
                    }
                }
                ChangeKind::Remove => {
                    if !self.center_visible {
                        self.new_count = self.new_count.saturating_sub(1);
                    }
                    if self.focused_id == Some(change.item) {
                        self.focus_after_removal(change.item, change.index, cx);
                    }
                    self.remove_toast(change.item, cx);
                }
                ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
            }
        }
        if self.center_visible && self.model.notifications().is_empty() {
            self.hide_center(cx);
        }
        cx.notify();
    }
}

impl Render for Notifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let center = center::render(self, window, cx);
        let toasts = toasts::render(self, window, cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(toasts)
            .children(center)
    }
}
