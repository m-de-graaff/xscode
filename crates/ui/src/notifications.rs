//! Notifications: VS Code 1.150.0's `workbench/browser/parts/notifications/` (MIT, Copyright (c)
//! Microsoft Corporation). [`model::Model`] keeps them, newest first, as `NotificationsModel`
//! does; [`Notifications`] shows them as toasts (`toasts.rs`), each drawn as a row of
//! `notificationsViewer.ts` (`row.rs`). A button, a link or a command it runs goes to the shell
//! as a [`NotificationsEvent`].

// Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
#[allow(dead_code)]
pub mod model;
pub mod row;
pub mod toasts;

use std::collections::HashMap;

use gpui::{Context, EventEmitter, IntoElement, Render, Window};
use settings::NotificationsPosition;

use crate::notifications::model::{ChangeKind, ItemId, Model, Node, Notification, Priority, Run};
use crate::notifications::row::RowLayout;

/// What a notification asks the window to do.
#[derive(Clone)]
pub enum NotificationsEvent {
    /// A button of a notification.
    Run(Run),
    /// A link to `command:<id>`.
    Command(String),
    /// Any other link.
    OpenUrl(String),
}

pub struct Notifications {
    pub model: Model,
    /// `workbench.notifications.position`.
    pub position: NotificationsPosition,
    /// The status bar shows: the toasts are above it.
    pub status_bar: bool,
    /// The notifications shown as toasts, newest first.
    toasts: Vec<ItemId>,
    /// The toast under the mouse.
    hovered: Option<ItemId>,
    /// How each shown notification was laid out at the last draw.
    layouts: HashMap<ItemId, RowLayout>,
}

impl EventEmitter<NotificationsEvent> for Notifications {}

impl Default for Notifications {
    fn default() -> Self {
        Self::new()
    }
}

impl Notifications {
    pub fn new() -> Self {
        Self {
            model: Model::default(),
            position: NotificationsPosition::BottomRight,
            status_bar: true,
            toasts: Vec::new(),
            hovered: None,
            layouts: HashMap::new(),
        }
    }

    /// Shows a notification: `INotificationService.notify`. `None` when it has nothing to show.
    // The app shows its first notifications from Task 8 of P25 on.
    #[cfg_attr(not(test), allow(dead_code))]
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
                    let silent = self
                        .model
                        .get(change.item)
                        .is_none_or(|item| item.priority == Priority::Silent);
                    if !silent {
                        self.toasts.insert(0, change.item);
                        self.model.update_visibility(change.item, true);
                    }
                }
                ChangeKind::Remove => {
                    self.toasts.retain(|id| *id != change.item);
                    self.layouts.remove(&change.item);
                    if self.hovered == Some(change.item) {
                        self.hovered = None;
                    }
                }
                ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
            }
        }
        cx.notify();
    }
}

impl Render for Notifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        toasts::render(self, window, cx)
    }
}
