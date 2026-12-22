//! The notifications of a window and what can happen to them, as VS Code 1.150.0's
//! `workbench/common/notifications.ts` keeps them (`NotificationsModel`, `NotificationViewItem`,
//! `NotificationViewItemProgress`; MIT, Copyright (c) Microsoft Corporation). The newest is
//! first. A notification equal to one that is shown takes its place. What changed is kept as
//! [`Change`]s, which the toasts, the center and the status bar take, in place of VS Code's
//! events. A message is plain text with links only where the caller made them: VS Code no longer
//! reads Markdown links in a message, except from extensions, which this app does not have yet.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use gpui::{Context, Window};

use crate::shell::Shell;

/// `NotificationViewItem.MAX_MESSAGE_LENGTH`, counted in characters (VS Code counts UTF-16 units).
const MAX_MESSAGE_LENGTH: usize = 1000;

/// How bad it is: VS Code's `Severity` without `Ignore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// `NotificationPriority`: whether a toast shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Priority {
    /// A toast shows.
    #[default]
    Default,
    /// A toast shows unless it would cover the text being typed in.
    Optional,
    /// In the center only.
    Silent,
    /// A toast shows even in Do Not Disturb mode.
    Urgent,
}

/// `NotificationsFilter`: `Error` lets only errors through, as Do Not Disturb mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Off,
    Error,
}

/// `INotificationsFilter`: for all notifications, and by the id of their source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filters {
    pub global: Filter,
    pub sources: HashMap<String, Filter>,
}

/// A part of a message: `LinkedTextNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Text(String),
    Link(Link),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    /// `command:<id>` runs a command; anything else opens in the browser.
    pub href: String,
    pub title: Option<String>,
}

impl Node {
    fn label(&self) -> &str {
        match self {
            Node::Text(text) => text,
            Node::Link(link) => &link.label,
        }
    }
}

/// What a notification says, as given: `NotificationText`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text(pub Vec<Node>);

impl Text {
    pub fn link(label: &str, href: &str) -> Self {
        Self(vec![Node::Link(Link {
            label: label.to_owned(),
            href: href.to_owned(),
            title: None,
        })])
    }

    pub fn concat(parts: impl IntoIterator<Item = Text>) -> Self {
        Self(parts.into_iter().flat_map(|part| part.0).collect())
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self(vec![Node::Text(text.to_owned())])
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self(vec![Node::Text(text)])
    }
}

/// What a notification says, as shown: `INotificationMessage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// All of it, as given.
    pub raw: String,
    /// On one line and at most 1000 characters, with "..." when cut.
    pub nodes: Vec<Node>,
}

impl Message {
    /// `parseNotificationMessage`. `None` for an empty message.
    fn parse(text: Text) -> Option<Self> {
        let raw: String = text.0.iter().map(Node::label).collect();
        if raw.is_empty() {
            return None;
        }
        Some(Self {
            raw,
            nodes: normalize(&text.0),
        })
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for node in &self.nodes {
            f.write_str(node.label())?;
        }
        Ok(())
    }
}

/// `normalizeLinkedText`: line breaks become spaces, the text is cut after 1000 characters, and
/// the ends are trimmed. Text next to text becomes one node.
fn normalize(input: &[Node]) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut length = 0;
    for node in input {
        let label = node.label();
        let value: String = label
            .chars()
            .take(MAX_MESSAGE_LENGTH.saturating_sub(length))
            .collect();
        let value = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
        if !value.is_empty() {
            match (node, nodes.last_mut()) {
                (Node::Text(_), Some(Node::Text(last))) => last.push_str(&value),
                (Node::Text(_), _) => nodes.push(Node::Text(value)),
                (Node::Link(link), _) => nodes.push(Node::Link(Link {
                    label: value,
                    ..link.clone()
                })),
            }
        }
        length += label.chars().count();
        if length > MAX_MESSAGE_LENGTH {
            nodes.push(Node::Text("...".to_owned()));
            break;
        }
    }
    if let Some(Node::Text(first)) = nodes.first_mut() {
        *first = first.trim_start().to_owned();
    }
    if let Some(Node::Text(last)) = nodes.last_mut() {
        *last = last.trim_end().to_owned();
    }
    nodes.retain(|node| node != &Node::Text(String::new()));
    nodes
}

/// Where a notification comes from: a label, or `INotificationSource`, which can be filtered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Label(String),
    Named { id: String, label: String },
}

impl Source {
    pub fn label(label: &str) -> Self {
        Source::Label(label.to_owned())
    }

    pub fn named(id: &str, label: &str) -> Self {
        Source::Named {
            id: id.to_owned(),
            label: label.to_owned(),
        }
    }
}

/// What a button or a menu item of a notification does, in the window.
pub type Run = Rc<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>;

/// A button, or an item of the notification's gear menu: VS Code's `IAction`, and
/// `ChoiceAction`'s `keepOpen`.
#[derive(Clone)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    /// The notification stays after it runs.
    pub keep_open: bool,
    pub run: Run,
}

impl Action {
    pub fn new(
        id: &str,
        label: &str,
        run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    ) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            enabled: true,
            keep_open: false,
            run: Rc::new(run),
        }
    }

    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Action")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("enabled", &self.enabled)
            .field("keep_open", &self.keep_open)
            .finish()
    }
}

/// `INotificationActions`: buttons, and the items of the gear menu.
#[derive(Debug, Clone, Default)]
pub struct Actions {
    pub primary: Vec<Action>,
    pub secondary: Vec<Action>,
}

impl Actions {
    pub fn primary(primary: Vec<Action>) -> Self {
        Self {
            primary,
            secondary: Vec::new(),
        }
    }
}

/// The progress a notification starts with: `INotificationProgressProperties`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressStart {
    /// Progress that says nothing yet.
    None,
    Infinite,
    Total {
        total: u64,
        worked: u64,
    },
}

/// `INotificationViewItemProgressState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProgressState {
    pub infinite: bool,
    pub total: Option<u64>,
    pub worked: Option<u64>,
    pub done: bool,
}

/// What to show: VS Code's `INotification`.
#[derive(Debug, Clone)]
pub struct Notification {
    /// Notifications with the same id are the same.
    pub id: Option<String>,
    pub severity: Severity,
    pub message: Text,
    pub source: Option<Source>,
    pub actions: Option<Actions>,
    pub progress: Option<ProgressStart>,
    /// Stays until closed.
    pub sticky: bool,
    pub priority: Priority,
}

impl Notification {
    pub fn new(severity: Severity, message: impl Into<Text>) -> Self {
        Self {
            id: None,
            severity,
            message: message.into(),
            source: None,
            actions: None,
            progress: None,
            sticky: false,
            priority: Priority::Default,
        }
    }

    pub fn with_id(mut self, id: &str) -> Self {
        self.id = Some(id.to_owned());
        self
    }

    pub fn with_source(mut self, source: Source) -> Self {
        self.source = Some(source);
        self
    }

    pub fn with_actions(mut self, actions: Actions) -> Self {
        self.actions = Some(actions);
        self
    }

    pub fn with_progress(mut self, progress: ProgressStart) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }

    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }
}

/// Which notification: stays the same while it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u64);

/// A notification as it is shown: `NotificationViewItem`.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: ItemId,
    /// The caller's id, which makes notifications the same.
    pub key: Option<String>,
    pub severity: Severity,
    sticky: bool,
    pub priority: Priority,
    pub message: Message,
    pub source: Option<Source>,
    pub actions: Actions,
    progress: Option<ProgressState>,
    /// Whether the progress was active at the last change, for `activeProgressChanged`.
    was_active: bool,
    expanded: bool,
    /// Shown in a toast or in the center.
    pub visible: bool,
}

impl Item {
    /// `NotificationViewItem.create`: `None` without a message. The filters make what is not an
    /// error silent.
    pub fn create(notification: Notification, filters: &Filters) -> Option<Self> {
        let message = Message::parse(notification.message)?;
        let severity = notification.severity;
        let mut priority = notification.priority;
        if matches!(priority, Priority::Default | Priority::Optional) && severity != Severity::Error
        {
            let source_filter = match &notification.source {
                Some(Source::Named { id, .. }) => filters.sources.get(id).copied(),
                _ => None,
            };
            if filters.global == Filter::Error || source_filter == Some(Filter::Error) {
                priority = Priority::Silent;
            }
        }
        let mut item = Self {
            id: ItemId(0),
            key: notification.id,
            severity,
            sticky: notification.sticky,
            priority,
            message,
            source: notification.source,
            actions: Actions::default(),
            progress: None,
            was_active: false,
            expanded: false,
            visible: false,
        };
        if let Some(progress) = notification.progress {
            item.start(progress);
        }
        item.set_actions(notification.actions.unwrap_or_default());
        Some(item)
    }

    fn set_actions(&mut self, actions: Actions) {
        self.expanded = !actions.primary.is_empty();
        self.actions = actions;
    }

    fn start(&mut self, progress: ProgressStart) {
        self.progress.get_or_insert_with(ProgressState::default);
        match progress {
            ProgressStart::None => {}
            ProgressStart::Infinite => {
                self.change_progress(|state| {
                    if state.infinite {
                        return false;
                    }
                    *state = ProgressState {
                        infinite: true,
                        ..ProgressState::default()
                    };
                    true
                });
            }
            ProgressStart::Total { total, worked } => {
                self.change_progress(|state| set_total(state, total));
                if worked > 0 {
                    self.change_progress(|state| add_worked(state, worked));
                }
            }
        }
    }

    /// Changes the progress; `Some(whether it became active or stopped)` when it changed.
    fn change_progress(&mut self, change: impl FnOnce(&mut ProgressState) -> bool) -> Option<bool> {
        let state = self.progress.get_or_insert_with(ProgressState::default);
        if !change(state) {
            return None;
        }
        let active = self.has_active_progress();
        let changed = active != self.was_active;
        self.was_active = active;
        Some(changed)
    }

    fn has_actions(&self) -> bool {
        !self.actions.primary.is_empty()
    }

    /// Without buttons the message can be expanded to show its source, or all of it.
    pub fn can_collapse(&self) -> bool {
        !self.has_actions()
    }

    pub fn expanded(&self) -> bool {
        self.expanded
    }

    /// Stays until closed: when asked to, an error with buttons, an expanded notification
    /// without them, and while its progress runs.
    pub fn sticky(&self) -> bool {
        self.sticky
            || (self.has_actions() && self.severity == Severity::Error)
            || (!self.has_actions() && self.expanded)
            || self.has_active_progress()
    }

    pub fn has_progress(&self) -> bool {
        self.progress.is_some()
    }

    pub fn has_active_progress(&self) -> bool {
        self.progress.is_some_and(|state| {
            !state.done && (state.infinite || state.total.is_some() || state.worked.is_some())
        })
    }

    pub fn progress(&self) -> Option<ProgressState> {
        self.progress
    }

    pub fn source_label(&self) -> Option<&str> {
        match &self.source {
            Some(Source::Label(label)) | Some(Source::Named { label, .. }) => Some(label),
            None => None,
        }
    }

    pub fn source_id(&self) -> Option<&str> {
        match &self.source {
            Some(Source::Named { id, .. }) => Some(id),
            _ => None,
        }
    }

    /// `NotificationViewItem.equals`: never with progress; by the caller's id when there is one;
    /// otherwise by source, message and buttons.
    pub fn equals(&self, other: &Item) -> bool {
        if self.has_progress() || other.has_progress() {
            return false;
        }
        if self.key.is_some() || other.key.is_some() {
            return self.key == other.key;
        }
        match &self.source {
            Some(Source::Named { id, label }) => {
                if other.source_label() != Some(label) || other.source_id() != Some(id) {
                    return false;
                }
            }
            _ => {
                if self.source_label() != other.source_label() {
                    return false;
                }
            }
        }
        if self.message != other.message {
            return false;
        }
        let key = |action: &Action| format!("{}{}", action.id, action.label);
        self.actions
            .primary
            .iter()
            .map(key)
            .eq(other.actions.primary.iter().map(key))
    }
}

fn set_total(state: &mut ProgressState, total: u64) -> bool {
    if state.total == Some(total) {
        return false;
    }
    state.total = Some(total);
    state.infinite = false;
    state.done = false;
    true
}

fn add_worked(state: &mut ProgressState, worked: u64) -> bool {
    state.worked = Some(state.worked.unwrap_or(0) + worked);
    state.infinite = false;
    state.done = false;
    true
}

/// What changed in a notification's content: `NotificationViewItemContentChangeKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentChange {
    Severity,
    Message,
    Actions,
    /// With whether the progress started or stopped.
    Progress {
        active_changed: bool,
    },
}

/// `NotificationChangeType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Add,
    Content(ContentChange),
    ExpandCollapse,
    Remove,
}

/// `INotificationChangeEvent`: the notification at `index` of the list as it was then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub index: usize,
    pub item: ItemId,
    pub kind: ChangeKind,
}

/// `NotificationsModel`.
#[derive(Default)]
pub struct Model {
    notifications: Vec<Item>,
    next: u64,
    filters: Filters,
    changes: Vec<Change>,
    /// The notifications that were replaced by one equal to them, and by which.
    replaced: HashMap<ItemId, ItemId>,
}

impl Model {
    /// Newest first.
    pub fn notifications(&self) -> &[Item] {
        &self.notifications
    }

    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.notifications.iter().find(|item| item.id == id)
    }

    fn index(&self, id: ItemId) -> Option<usize> {
        self.notifications.iter().position(|item| item.id == id)
    }

    /// What changed since the last call.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    pub fn filters(&self) -> &Filters {
        &self.filters
    }

    /// `setFilter`: applies to the notifications added from now on.
    pub fn set_filters(&mut self, filters: Filters) {
        self.filters = filters;
    }

    /// `addNotification`: first in the list, in the place of one equal to it. `None` when there is
    /// nothing to show.
    pub fn add(&mut self, notification: Notification) -> Option<ItemId> {
        let mut item = Item::create(notification, &self.filters)?;
        self.next += 1;
        item.id = ItemId(self.next);
        let id = item.id;
        if let Some(duplicate) = self
            .notifications
            .iter()
            .find(|other| other.equals(&item))
            .map(|other| other.id)
        {
            self.remove(duplicate);
            self.replaced.insert(duplicate, id);
        }
        self.notifications.insert(0, item);
        self.changes.push(Change {
            index: 0,
            item: id,
            kind: ChangeKind::Add,
        });
        Some(id)
    }

    /// The notification shown in the place of `id`, which may be `id` itself.
    fn live(&self, mut id: ItemId) -> ItemId {
        while let Some(next) = self.replaced.get(&id) {
            id = *next;
        }
        id
    }

    /// Closes the notification, or the one that took its place.
    pub fn close(&mut self, id: ItemId) {
        let id = self.live(id);
        self.remove(id);
    }

    fn remove(&mut self, id: ItemId) {
        if let Some(index) = self.index(id) {
            self.notifications.remove(index);
            self.changes.push(Change {
                index,
                item: id,
                kind: ChangeKind::Remove,
            });
        }
    }

    fn change(&mut self, id: ItemId, change: impl FnOnce(&mut Item) -> Option<ChangeKind>) {
        let id = self.live(id);
        let Some(index) = self.index(id) else {
            return;
        };
        if let Some(kind) = change(&mut self.notifications[index]) {
            self.changes.push(Change {
                index,
                item: id,
                kind,
            });
        }
    }

    pub fn update_severity(&mut self, id: ItemId, severity: Severity) {
        self.change(id, |item| {
            if item.severity == severity {
                return None;
            }
            item.severity = severity;
            Some(ChangeKind::Content(ContentChange::Severity))
        });
    }

    pub fn update_message(&mut self, id: ItemId, text: impl Into<Text>) {
        let message = Message::parse(text.into());
        self.change(id, |item| {
            let message = message.filter(|message| message != &item.message)?;
            item.message = message;
            Some(ChangeKind::Content(ContentChange::Message))
        });
    }

    pub fn update_actions(&mut self, id: ItemId, actions: Actions) {
        self.change(id, |item| {
            item.set_actions(actions);
            Some(ChangeKind::Content(ContentChange::Actions))
        });
    }

    /// Whether it is shown now; says whether that changed.
    pub fn update_visibility(&mut self, id: ItemId, visible: bool) -> bool {
        let id = self.live(id);
        match self.notifications.iter_mut().find(|item| item.id == id) {
            Some(item) if item.visible != visible => {
                item.visible = visible;
                true
            }
            _ => false,
        }
    }

    pub fn expand(&mut self, id: ItemId) {
        self.change(id, |item| {
            if item.expanded || !item.can_collapse() {
                return None;
            }
            item.expanded = true;
            Some(ChangeKind::ExpandCollapse)
        });
    }

    pub fn collapse(&mut self, id: ItemId) {
        self.change(id, |item| {
            if !item.expanded || !item.can_collapse() {
                return None;
            }
            item.expanded = false;
            Some(ChangeKind::ExpandCollapse)
        });
    }

    /// `collapse(true)`: when expanding shows nothing more, without a change.
    pub fn collapse_quietly(&mut self, id: ItemId) {
        let id = self.live(id);
        if let Some(item) = self.notifications.iter_mut().find(|item| item.id == id)
            && item.can_collapse()
        {
            item.expanded = false;
        }
    }

    pub fn toggle(&mut self, id: ItemId) {
        match self.get(self.live(id)) {
            Some(item) if item.expanded => self.collapse(id),
            Some(_) => self.expand(id),
            None => {}
        }
    }

    fn progress(&mut self, id: ItemId, change: impl FnOnce(&mut ProgressState) -> bool) {
        self.change(id, |item| {
            let active_changed = item.change_progress(change)?;
            Some(ChangeKind::Content(ContentChange::Progress {
                active_changed,
            }))
        });
    }

    /// Gives the notification progress, as VS Code's `progress` does when first asked for.
    pub fn start_progress(&mut self, id: ItemId, start: ProgressStart) {
        match start {
            ProgressStart::None => self.change(id, |item| {
                item.progress.get_or_insert_with(ProgressState::default);
                None
            }),
            ProgressStart::Infinite => self.progress_infinite(id),
            ProgressStart::Total { total, worked } => {
                self.progress_total(id, total);
                if worked > 0 {
                    self.progress_worked(id, worked);
                }
            }
        }
    }

    pub fn progress_infinite(&mut self, id: ItemId) {
        self.progress(id, |state| {
            if state.infinite {
                return false;
            }
            *state = ProgressState {
                infinite: true,
                ..ProgressState::default()
            };
            true
        });
    }

    pub fn progress_total(&mut self, id: ItemId, total: u64) {
        self.progress(id, |state| set_total(state, total));
    }

    pub fn progress_worked(&mut self, id: ItemId, worked: u64) {
        self.progress(id, |state| add_worked(state, worked));
    }

    pub fn progress_done(&mut self, id: ItemId) {
        self.progress(id, |state| {
            if state.done {
                return false;
            }
            *state = ProgressState {
                done: true,
                ..ProgressState::default()
            };
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noop() -> Action {
        Action::new("id", "label", |_, _, _| {})
    }

    fn info(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Info, message)
    }

    fn error(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Error, message)
    }

    fn warning(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Warning, message)
    }

    fn add(model: &mut Model, notification: Notification) -> ItemId {
        model
            .add(notification)
            .expect("a notification with a message")
    }

    fn text(value: &str) -> Node {
        Node::Text(value.to_owned())
    }

    fn link(label: &str, href: &str) -> Node {
        Node::Link(Link {
            label: label.to_owned(),
            href: href.to_owned(),
            title: None,
        })
    }

    fn kinds(model: &mut Model) -> Vec<ChangeKind> {
        model
            .take_changes()
            .into_iter()
            .map(|change| change.kind)
            .collect()
    }

    #[test]
    fn strings_are_shown_as_they_are() {
        let message = "README.md [Open](command:workbench.action.files.newUntitledFile \"Open README\") [Help](https://example.com) <b>text</b>";
        for severity in [Severity::Info, Severity::Error, Severity::Warning] {
            let item =
                Item::create(Notification::new(severity, message), &Filters::default()).unwrap();
            assert_eq!(item.message.raw, message);
            assert_eq!(item.message.nodes, [text(message)]);
        }
    }

    #[test]
    fn links_made_by_the_caller_are_kept_and_text_like_a_link_is_not_read() {
        let filename = "[Open](command:unexpected)";
        let details = Link {
            label: filename.to_owned(),
            href: "command:showLogs?%5B%22file%22%5D".to_owned(),
            title: Some("Show Logs".to_owned()),
        };
        let message = Text::concat([
            Text::from("Cannot open "),
            Text::from(filename),
            Text::from(". "),
            Text(vec![Node::Link(details.clone())]),
        ]);
        let mut model = Model::default();
        let id = add(&mut model, error(message));
        let item = model.get(id).unwrap();
        assert_eq!(
            item.message.raw,
            format!("Cannot open {filename}. {filename}")
        );
        assert_eq!(
            item.message.nodes,
            [
                text(&format!("Cannot open {filename}. ")),
                Node::Link(details)
            ]
        );
    }

    #[test]
    fn plain_text_in_place_of_a_link_with_the_same_label_changes_the_message() {
        let mut model = Model::default();
        let id = add(
            &mut model,
            info(Text::link("Details", "command:showDetails")),
        );
        model.take_changes();
        model.update_message(id, "Details");
        model.update_message(id, "Details");
        assert_eq!(model.get(id).unwrap().message.nodes, [text("Details")]);
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::Content(ContentChange::Message)]
        );
    }

    #[test]
    fn a_link_to_somewhere_else_changes_the_message() {
        let mut model = Model::default();
        let id = add(&mut model, info(Text::link("Details", "command:first")));
        model.take_changes();
        model.update_message(id, Text::link("Details", "command:second"));
        model.update_message(id, Text::link("Details", "command:second"));
        assert_eq!(
            model.get(id).unwrap().message.nodes,
            [link("Details", "command:second")]
        );
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::Content(ContentChange::Message)]
        );
    }

    #[test]
    fn text_and_links_with_the_same_label_are_not_the_same() {
        let literal = Item::create(info("Details"), &Filters::default()).unwrap();
        let first = Item::create(
            info(Text::link("Details", "command:first")),
            &Filters::default(),
        )
        .unwrap();
        let duplicate = Item::create(
            info(Text::link("Details", "command:first")),
            &Filters::default(),
        )
        .unwrap();
        let second = Item::create(
            info(Text::link("Details", "command:second")),
            &Filters::default(),
        )
        .unwrap();
        assert!(!literal.equals(&first));
        assert!(!first.equals(&second));
        assert!(first.equals(&duplicate));
    }

    #[test]
    fn a_message_is_one_line_of_at_most_1000_characters_and_keeps_its_text() {
        let message = format!("  line one\r\nline two\rline three\n{}", "x".repeat(1000));
        let item = Item::create(info(message.as_str()), &Filters::default()).unwrap();
        let shown: String = message.chars().take(1000).collect();
        let shown = shown.replace("\r\n", " ").replace(['\r', '\n'], " ");
        assert_eq!(item.message.raw, message);
        assert_eq!(
            item.message.to_string(),
            format!("{}...", shown.trim_start())
        );
    }

    #[test]
    fn a_long_message_cuts_a_links_label_and_keeps_where_it_goes() {
        let href = format!("command:showLogs?{}", "x".repeat(1100));
        let message = Text::concat([Text::from("x".repeat(999)), Text::link("Details", &href)]);
        let item = Item::create(info(message), &Filters::default()).unwrap();
        assert_eq!(
            item.message.nodes,
            [text(&"x".repeat(999)), link("D", &href), text("...")]
        );
    }

    #[test]
    fn items() {
        let filters = Filters::default();
        let create = |notification| Item::create(notification, &filters).unwrap();
        // Without a message there is nothing to show.
        assert!(Item::create(error(""), &filters).is_none());

        // The same.
        let item1 = create(error("Error Message"));
        let item2 = create(error("Error Message"));
        let item3 = create(info("Info Message"));
        let item4 = create(error("Error Message").with_source(Source::label("Source")));
        let item5 = create(error("Error Message").with_actions(Actions::primary(vec![noop()])));
        let item6 = create(
            error("Error Message")
                .with_actions(Actions::primary(vec![noop()]))
                .with_progress(ProgressStart::Infinite),
        );
        for item in [&item1, &item2, &item3, &item4, &item5] {
            assert!(item.equals(item));
        }
        assert!(item1.equals(&item2));
        assert!(!item1.equals(&item3));
        assert!(!item1.equals(&item4));
        assert!(!item1.equals(&item5));
        let same1 = create(info("Info Message").with_id("same"));
        let same2 = create(error("Error Message").with_id("same"));
        assert!(same1.equals(&same2));
        assert!(!same1.equals(&item3));

        // Progress.
        assert!(!item1.has_progress());
        assert!(!item1.has_active_progress());
        assert!(item6.has_progress());
        assert!(item6.has_active_progress());

        // With buttons it shows them, and does not collapse.
        assert!(!item5.can_collapse());
        assert!(item5.expanded());
    }

    #[test]
    fn what_changes_in_an_item() {
        let mut model = Model::default();
        let id = add(&mut model, error("Error Message"));
        model.take_changes();

        // Expanded and collapsed once each.
        model.expand(id);
        model.expand(id);
        model.collapse(id);
        model.collapse(id);
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::ExpandCollapse, ChangeKind::ExpandCollapse]
        );

        model.start_progress(id, ProgressStart::Infinite);
        model.progress_done(id);
        assert_eq!(
            kinds(&mut model),
            [
                ChangeKind::Content(ContentChange::Progress {
                    active_changed: true
                }),
                ChangeKind::Content(ContentChange::Progress {
                    active_changed: true
                })
            ]
        );

        model.update_message(id, "message update");
        model.update_severity(id, Severity::Warning);
        model.update_actions(
            id,
            Actions::primary(vec![Action::new("id2", "label", |_, _, _| {})]),
        );
        assert_eq!(
            kinds(&mut model),
            [
                ChangeKind::Content(ContentChange::Message),
                ChangeKind::Content(ContentChange::Severity),
                ChangeKind::Content(ContentChange::Actions)
            ]
        );

        // Visibility is not a change of the list: it says whether it changed.
        assert!(model.update_visibility(id, true));
        assert!(model.update_visibility(id, false));
        assert!(!model.update_visibility(id, false));

        model.close(id);
        assert_eq!(kinds(&mut model), [ChangeKind::Remove]);
        assert!(model.get(id).is_none());
    }

    #[test]
    fn do_not_disturb_silences_what_is_not_an_error() {
        let off = Filters::default();
        let global = Filters {
            global: Filter::Error,
            sources: Default::default(),
        };
        let priority =
            |notification, filters: &Filters| Item::create(notification, filters).unwrap().priority;
        assert_eq!(priority(error("Error Message"), &off), Priority::Default);
        assert_eq!(priority(error("Error Message"), &global), Priority::Default);
        assert_eq!(
            priority(warning("Error Message"), &global),
            Priority::Silent
        );

        let mut by_source = Filters::default();
        by_source
            .sources
            .insert("test.source".to_owned(), Filter::Error);
        // A source by its label alone has no id to be filtered by.
        let labeled = warning("Error Message").with_source(Source::label("test.source"));
        assert_eq!(priority(labeled, &by_source), Priority::Default);
        let named = warning("Error Message").with_source(Source::named("test.source", "foo"));
        assert_eq!(priority(named, &by_source), Priority::Silent);
        let other = warning("Error Message").with_source(Source::named("test.source2", "foo"));
        assert_eq!(priority(other, &by_source), Priority::Default);
    }

    #[test]
    fn progress_is_active_from_its_start_until_it_is_done() {
        let mut model = Model::default();
        let id = add(&mut model, info("Progress"));
        model.take_changes();
        let state = |model: &mut Model| {
            let active_changed =
                model
                    .take_changes()
                    .into_iter()
                    .find_map(|change| match change.kind {
                        ChangeKind::Content(ContentChange::Progress { active_changed }) => {
                            Some(active_changed)
                        }
                        _ => None,
                    });
            let item = model.get(id).unwrap();
            (
                item.has_progress(),
                item.has_active_progress(),
                item.sticky(),
                active_changed,
            )
        };
        assert_eq!(state(&mut model), (false, false, false, None));
        model.start_progress(id, ProgressStart::None);
        assert_eq!(state(&mut model), (true, false, false, None));
        model.progress_infinite(id);
        assert_eq!(state(&mut model), (true, true, true, Some(true)));
        model.progress_total(id, 100);
        assert_eq!(state(&mut model), (true, true, true, Some(false)));
        model.progress_worked(id, 10);
        assert_eq!(state(&mut model), (true, true, true, Some(false)));
        model.progress_done(id);
        assert_eq!(state(&mut model), (true, false, false, Some(true)));
        model.progress_infinite(id);
        assert_eq!(state(&mut model), (true, true, true, Some(true)));
    }

    #[test]
    fn a_notification_with_progress_is_never_replaced() {
        let mut model = Model::default();
        let first = add(&mut model, info("Same message"));
        model.start_progress(first, ProgressStart::Infinite);
        model.progress_done(first);
        let second = add(&mut model, info("Same message"));
        assert_eq!(model.notifications().len(), 2);
        assert!(model.get(first).is_some());
        assert!(model.get(second).is_some());
    }

    #[test]
    fn the_same_message_or_severity_again_is_no_change() {
        let mut model = Model::default();
        let id = add(&mut model, error("Error Message"));
        model.take_changes();
        model.update_message(id, "Error Message");
        model.update_severity(id, Severity::Error);
        assert!(model.take_changes().is_empty());
    }

    #[test]
    fn the_model_adds_replaces_and_removes() {
        let mut model = Model::default();
        let last = |model: &mut Model| model.take_changes().pop().unwrap();

        let item1 = add(
            &mut model,
            error("Error Message").with_actions(Actions::primary(vec![noop()])),
        );
        let change = last(&mut model);
        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
        assert_eq!(model.get(change.item).unwrap().severity, Severity::Error);
        assert_eq!(
            model.get(change.item).unwrap().message.to_string(),
            "Error Message"
        );

        model.update_message(item1, "Different Error Message");
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Message)
        );
        model.update_severity(item1, Severity::Warning);
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Severity)
        );
        model.update_actions(item1, Actions::default());
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Actions)
        );
        model.start_progress(item1, ProgressStart::Infinite);
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Progress {
                active_changed: true
            })
        );

        let source = Source::label("Some Source");
        let item2 = add(
            &mut model,
            warning("Warning Message").with_source(source.clone()),
        );
        let change = last(&mut model);
        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
        assert_eq!(change.item, item2);
        let item3 = add(&mut model, info("Info Message"));
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::Add, item3)
        );
        assert_eq!(model.notifications().len(), 3);

        // The oldest is last.
        model.close(item1);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (2, ChangeKind::Remove, item1)
        );
        assert_eq!(model.notifications().len(), 2);

        // The same again takes the place of the first: the first goes, the new one comes first.
        let duplicate = add(&mut model, warning("Warning Message").with_source(source));
        let changes = model.take_changes();
        assert_eq!(model.notifications().len(), 2);
        assert_eq!(
            changes
                .iter()
                .map(|change| (change.index, change.kind, change.item))
                .collect::<Vec<_>>(),
            [
                (1, ChangeKind::Remove, item2),
                (0, ChangeKind::Add, duplicate)
            ]
        );

        // Closing the one it replaced closes it.
        model.close(item2);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::Remove, duplicate)
        );
        assert_eq!(model.notifications().len(), 1);

        model.expand(model.notifications()[0].id);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::ExpandCollapse, item3)
        );
    }
}
