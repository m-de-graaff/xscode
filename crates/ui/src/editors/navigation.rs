//! Moving between editors, as VS Code 1.150.0: the editor pickers (`editorQuickAccess.ts`: the
//! editors of the active group by most recent use, with Ctrl+Tab choosing the one used before
//! and letting go of Ctrl opening it, and those of every group in their order), the next and
//! previous editor in the group or across the groups (`editorActions.ts`, round the ends),
//! `openEditorAtIndex`, moving the tab in its group, the history of editors that Alt+Left and
//! Alt+Right go through (`historyService.ts`, `workbench.editor.navigationScope` `default`), and
//! reopening closed editors where they were (`ReopenClosedEditorAction`, the last 20).
//! (MIT, Copyright (c) Microsoft Corporation.)

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{App, Context, Window};
use state::PaneState;

use super::part::{DocId, GroupId};
use crate::files::open;
use crate::goto_line::ViewState;
use crate::icons;
use crate::quick_access::Purpose;
use crate::quick_access::providers::Provider;
use crate::quick_pick::{QuickButton, QuickItem, RowIcon};
use crate::shell::Shell;

/// How many places the history keeps (`HistoryService.MAX_STACK_ITEMS`).
const MAX_HISTORY: usize = 50;
/// How many closed editors can be opened again (`MAX_RECENTLY_CLOSED_EDITORS`).
const MAX_CLOSED: usize = 20;

/// A place in the history: an editor in a group, with its cursor and scroll.
#[derive(Debug, Clone)]
pub struct Location {
    pub group: GroupId,
    pub doc: DocId,
    pub path: Option<PathBuf>,
    pub state: Option<ViewState>,
}

/// An editor that was closed, to open again where it was.
#[derive(Debug, Clone)]
pub struct ClosedEditor {
    pub group: GroupId,
    pub index: usize,
    pub sticky: bool,
    pub path: PathBuf,
    pub state: Option<ViewState>,
    /// What showed in place of its text.
    pub pane: Option<PaneState>,
}

#[derive(Debug, Default)]
pub struct History {
    back: Vec<Location>,
    forward: Vec<Location>,
    /// The editor shown last, which goes in the history when another is shown.
    current: Option<(GroupId, DocId)>,
    /// Going back or forward: the editor shown is not a new place.
    navigating: bool,
    /// A file that going back or forward opens again; it is not a new place either.
    reopening: Option<PathBuf>,
    pub closed: Vec<ClosedEditor>,
    /// The paths of closed files, for the places in the history that show them.
    closed_docs: HashMap<DocId, PathBuf>,
}

impl History {
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

fn push_limited<T>(stack: &mut Vec<T>, item: T, max: usize) {
    stack.push(item);
    if stack.len() > max {
        stack.remove(0);
    }
}

/// Which row has the keyboard when an editor provider opens: `ItemActivation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Activation {
    First,
    Second,
    Last,
}

impl Shell {
    /// The place of an editor now.
    fn location(&self, group: GroupId, doc: DocId, cx: &Context<Self>) -> Option<Location> {
        let document = self.doc(doc);
        let state = document
            .and_then(|document| document.view_in(group))
            .map(|view| view.read(cx).view_state());
        let path = match document {
            Some(document) => document.path.clone(),
            None => self.closed_path(doc),
        };
        if document.is_none() && path.is_none() {
            return None;
        }
        Some(Location {
            group,
            doc,
            path,
            state,
        })
    }

    /// The path of a closed file, from the editors closed last.
    fn closed_path(&self, doc: DocId) -> Option<PathBuf> {
        let closed = self.editors.history.closed_docs.get(&doc)?;
        Some(closed.clone())
    }

    /// The editor shown changed: the one before is a place to go back to.
    pub(crate) fn record_navigation(&mut self, cx: &Context<Self>) {
        let now = self
            .active_doc_id()
            .map(|doc| (self.editors.active_group, doc));
        let history = &self.editors.history;
        if now == history.current || now.is_none() {
            return;
        }
        let reopened = match (&history.reopening, now) {
            (Some(path), Some((_, doc))) => {
                self.doc(doc).and_then(|d| d.path.as_ref()) == Some(path)
            }
            _ => false,
        };
        let previous = history.current;
        let new_place = !history.navigating && !reopened;
        if new_place
            && let Some((group, doc)) = previous
            && let Some(location) = self.location(group, doc, cx)
        {
            let history = &mut self.editors.history;
            push_limited(&mut history.back, location, MAX_HISTORY);
            history.forward.clear();
        }
        let history = &mut self.editors.history;
        if reopened {
            history.reopening = None;
        }
        history.current = now;
    }

    /// `workbench.action.navigateBack`
    pub fn navigate_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(true, window, cx);
    }

    /// `workbench.action.navigateForward`
    pub fn navigate_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(false, window, cx);
    }

    fn navigate(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let history = &mut self.editors.history;
        let target = if back {
            history.back.pop()
        } else {
            history.forward.pop()
        };
        let Some(target) = target else {
            return;
        };
        let here = history
            .current
            .and_then(|(group, doc)| self.location(group, doc, cx));
        let history = &mut self.editors.history;
        if let Some(here) = here {
            let other = if back {
                &mut history.forward
            } else {
                &mut history.back
            };
            push_limited(other, here, MAX_HISTORY);
        }
        history.navigating = true;
        self.go_to(target, window, cx);
        self.editors.history.navigating = false;
    }

    /// Shows a place: its editor, in its group while there is one, with its cursor and scroll.
    /// A closed file opens again.
    fn go_to(&mut self, location: Location, window: &mut Window, cx: &mut Context<Self>) {
        let group = if self.editors.group(location.group).is_some() {
            location.group
        } else {
            self.editors.active_group
        };
        if self.doc(location.doc).is_some() {
            self.activate_editor_in(group, location.doc, true, window, cx);
            self.restore(group, location.doc, location.state.as_ref(), cx);
            return;
        }
        let Some(path) = location.path else {
            return;
        };
        self.editors.activate_group(group);
        self.editors.history.reopening = Some(path.clone());
        let state = location.state;
        self.start(window, cx, async move |shell, cx| {
            open(&shell, path.clone(), false, cx).await;
            let _ = shell.update(cx, |shell, cx| {
                if let Some(doc) = shell.doc_by_path(&path) {
                    let group = shell.editors.active_group;
                    shell.restore(group, doc, state.as_ref(), cx);
                }
            });
        });
    }

    /// An editor's cursor and scroll go back to what they were.
    fn restore(
        &mut self,
        group: GroupId,
        doc: DocId,
        state: Option<&ViewState>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(view), Some(state)) = (self.doc(doc).and_then(|d| d.view_in(group)), state) {
            view.update(cx, |view, cx| view.restore_view_state(state, cx));
        }
    }

    /// A file's tab in a group is about to close: it can be opened again where it is.
    pub(crate) fn remember_closed(&mut self, group: GroupId, doc: DocId, cx: &Context<Self>) {
        let Some(document) = self.doc(doc) else {
            return;
        };
        let Some(path) = document.path.clone() else {
            return;
        };
        let state = document
            .view_in(group)
            .map(|view| view.read(cx).view_state());
        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
            return;
        };
        let closed = ClosedEditor {
            group,
            index: model.index_of(&doc).unwrap_or(0),
            sticky: model.is_sticky(&doc),
            path: path.clone(),
            state,
            pane: self.pane_state(doc, group, cx),
        };
        let history = &mut self.editors.history;
        push_limited(&mut history.closed, closed, MAX_CLOSED);
        history.closed_docs.insert(doc, path);
    }

    /// `workbench.action.reopenClosedEditor`
    pub fn reopen_closed_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(closed) = self.editors.history.closed.pop() else {
            return;
        };
        let group = if self.editors.group(closed.group).is_some() {
            closed.group
        } else {
            self.editors.active_group
        };
        self.editors.activate_group(group);
        self.start(window, cx, async move |shell, cx| {
            open(&shell, closed.path.clone(), false, cx).await;
            let _ = shell.update_in(cx, |shell, window, cx| {
                let Some(doc) = shell.doc_by_path(&closed.path) else {
                    return;
                };
                if let Some(model) = shell.editors.group_mut(group).map(|group| &mut group.model) {
                    model.move_editor(&doc, closed.index);
                    if closed.sticky {
                        model.stick(&doc);
                    }
                }
                shell.restore(group, doc, closed.state.as_ref(), cx);
                if let Some(pane) = &closed.pane {
                    shell.restore_pane(group, doc, pane, window, cx);
                    shell.focus_active_editor(window, cx);
                }
                cx.notify();
            });
        });
    }

    /// The editors of a group, by most recent use.
    fn editors_by_use(&self, group: GroupId) -> Vec<(GroupId, DocId)> {
        self.editors.group(group).map_or_else(Vec::new, |state| {
            state
                .model
                .editors_by_mru()
                .into_iter()
                .map(|doc| (group, *doc))
                .collect()
        })
    }

    /// A row of an editor picker: the file's icon, its name, the folder it is in, and a button
    /// to close it, always shown while it has unsaved changes.
    fn editor_item(&self, doc: DocId, cx: &App) -> QuickItem {
        let Some(document) = self.doc(doc) else {
            return QuickItem::new("");
        };
        let icon_path = document
            .path
            .clone()
            .unwrap_or_else(|| PathBuf::from(document.name()));
        let item = QuickItem::new(document.name())
            .with_icon(RowIcon::File(icon_path))
            .with_button(QuickButton {
                icon: icons::CLOSE,
                tooltip: "Close Editor",
                always_visible: document.is_dirty(cx),
            });
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let description = document
            .path
            .as_deref()
            .and_then(|path| path.parent())
            .map(
                |parent| match folder.and_then(|root| backend::relative(root, parent)) {
                    Some(inside) => inside.to_string_lossy().into_owned(),
                    None => parent.to_string_lossy().into_owned(),
                },
            )
            .unwrap_or_default();
        if description.is_empty() {
            item
        } else {
            item.with_description(description)
        }
    }

    /// Quick access with an editor provider. `quick_navigate`: Ctrl+Tab's, which opens the
    /// chosen editor when Ctrl is let go. `second`: `ItemActivation.SECOND`, the keyboard on the
    /// second row when there is one; else on the last with `last`.
    fn open_editors_access(
        &mut self,
        prefix: &str,
        quick_navigate: bool,
        activate: Activation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.quick_access(prefix, window, cx);
        let Some(input) = &self.quick_input else {
            return;
        };
        let count = match &input.purpose {
            Purpose::QuickAccess(access) => access.editors.len(),
            _ => 0,
        };
        let active = match activate {
            Activation::First => 0,
            Activation::Second => usize::from(count > 1),
            Activation::Last => count.saturating_sub(1),
        };
        input.pick.update(cx, |pick, cx| {
            pick.set_active_item(active);
            pick.set_quick_navigate(quick_navigate, cx);
            if quick_navigate {
                pick.set_context_keys(&["inQuickOpen", "inEditorsPicker"], cx);
            }
        });
    }

    /// The rows of an editor provider: each editor's group and document.
    pub(crate) fn editors_of(&self, provider: Provider) -> Vec<(GroupId, DocId)> {
        match provider {
            Provider::ActiveGroupEditors => self.editors_by_use(self.editors.active_group),
            Provider::AllEditorsByUse => self.all_editors_by_use(),
            _ => self.all_editors(),
        }
    }

    /// Fills the pick with the rows of an editor provider, with "Group N" before each group's
    /// when there is more than one.
    pub(crate) fn fill_editor_rows(&mut self, provider: Provider, cx: &mut Context<Self>) {
        let editors = self.editors_of(provider);
        let separators = self.editors.groups.len() > 1;
        let mut last_group = None;
        let items: Vec<QuickItem> = editors
            .iter()
            .map(|(group, doc)| {
                let item = self.editor_item(*doc, cx);
                if separators && last_group != Some(*group) {
                    last_group = Some(*group);
                    let place = self.editors.ids().iter().position(|id| id == group);
                    item.with_separator(format!("Group {}", place.unwrap_or(0) + 1))
                } else {
                    item
                }
            })
            .collect();
        let Some(input) = &mut self.quick_input else {
            return;
        };
        if let Purpose::QuickAccess(access) = &mut input.purpose {
            access.editors = editors;
        }
        input.pick.update(cx, |pick, cx| {
            pick.set_match_description(true, cx);
            pick.set_items(items, cx);
        });
    }

    /// `workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup`: Ctrl+Tab.
    pub fn quick_open_previous_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_editors_access("edt active ", true, Activation::Second, window, cx);
    }

    /// `workbench.action.quickOpenLeastRecentlyUsedEditorInGroup`: Ctrl+Shift+Tab.
    pub fn quick_open_least_recent_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_editors_access("edt active ", true, Activation::Last, window, cx);
    }

    /// `workbench.action.quickOpenPreviousRecentlyUsedEditor`.
    pub fn quick_open_previous_editor_anywhere(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_editors_access("edt mru ", true, Activation::First, window, cx);
    }

    /// `workbench.action.showAllEditors`: the editors of every group, in their order.
    pub fn show_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access("edt ", window, cx);
    }

    /// `workbench.action.showEditorsInActiveGroup`.
    pub fn show_editors_in_active_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access("edt active ", window, cx);
    }

    /// `workbench.action.showAllEditorsByMostRecentlyUsed`.
    pub fn show_all_editors_by_use(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access("edt mru ", window, cx);
    }

    /// `EditorsObserver`'s order: every editor, the last active first. Editors never active
    /// since they opened follow, group by group by recent use.
    fn all_editors_by_use(&self) -> Vec<(GroupId, DocId)> {
        let open = |(group, doc): &(GroupId, DocId)| {
            self.editors
                .group(*group)
                .is_some_and(|state| state.model.contains(doc))
        };
        let mut editors: Vec<(GroupId, DocId)> =
            self.editor_mru.iter().copied().filter(open).collect();
        for group in self.editors.mru.clone() {
            for editor in self.editors_by_use(group) {
                if !editors.contains(&editor) {
                    editors.push(editor);
                }
            }
        }
        editors
    }

    /// Every tab, group by group in the grid's order.
    fn all_editors(&self) -> Vec<(GroupId, DocId)> {
        self.editors
            .ids()
            .into_iter()
            .flat_map(|group| {
                let editors = self
                    .editors
                    .group(group)
                    .map_or_else(Vec::new, |state| state.model.editors().to_vec());
                editors.into_iter().map(move |doc| (group, doc))
            })
            .collect()
    }

    /// A row of an editor picker was chosen.
    pub(crate) fn editor_picked(
        &mut self,
        (group, doc): (GroupId, DocId),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_quick_pick(false, window, cx);
        self.activate_editor_in(group, doc, true, window, cx);
    }

    /// Right at the end of the box: the editor shows and the picker stays, with the keyboard
    /// (`preserveFocus: event.inBackground`).
    pub(crate) fn editor_picked_in_background(
        &mut self,
        (group, doc): (GroupId, DocId),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor_in(group, doc, false, window, cx);
    }

    /// The close button of a row: the editor closes, as its tab's would, and its row goes once
    /// it has.
    pub(crate) fn editor_row_closed(
        &mut self,
        (group, doc): (GroupId, DocId),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_editors(group, vec![doc], window, cx);
    }

    /// The rows of editors no longer open go from an editor picker.
    pub(crate) fn refresh_editor_picker(&mut self, cx: &mut Context<Self>) {
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let Purpose::QuickAccess(access) = &input.purpose else {
            return;
        };
        let open: Vec<bool> = access
            .editors
            .iter()
            .map(|(group, doc)| {
                self.editors
                    .group(*group)
                    .is_some_and(|state| state.model.contains(doc))
            })
            .collect();
        if open.iter().all(|open| *open) {
            return;
        }
        let pick = input.pick.clone();
        let kept: Vec<(GroupId, DocId)> = access
            .editors
            .iter()
            .zip(&open)
            .filter(|(_, open)| **open)
            .map(|(editor, _)| *editor)
            .collect();
        pick.update(cx, |pick, cx| pick.keep_items(&open, cx));
        if let Purpose::QuickAccess(access) = &mut input.purpose {
            access.editors = kept;
        }
    }

    /// `workbench.action.nextEditor` and `previousEditor`: across the groups, round the ends.
    pub fn next_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step_editor(self.all_editors(), true, window, cx);
    }

    pub fn previous_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step_editor(self.all_editors(), false, window, cx);
    }

    /// `workbench.action.nextEditorInGroup` and `previousEditorInGroup`
    pub fn next_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editors = self.group_editors(self.editors.active_group);
        self.step_editor(editors, true, window, cx);
    }

    pub fn previous_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editors = self.group_editors(self.editors.active_group);
        self.step_editor(editors, false, window, cx);
    }

    fn group_editors(&self, group: GroupId) -> Vec<(GroupId, DocId)> {
        self.editors.group(group).map_or_else(Vec::new, |state| {
            state
                .model
                .editors()
                .iter()
                .map(|doc| (group, *doc))
                .collect()
        })
    }

    fn step_editor(
        &mut self,
        editors: Vec<(GroupId, DocId)>,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = editors.len();
        if count == 0 {
            return;
        }
        let here = self
            .active_doc_id()
            .map(|doc| (self.editors.active_group, doc));
        let at = editors.iter().position(|editor| Some(*editor) == here);
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, _) => 0,
        };
        let (group, doc) = editors[next];
        self.activate_editor_in(group, doc, true, window, cx);
    }

    /// `workbench.action.openEditorAtIndex1` to `9`: the tab at that place, if there is one.
    pub fn open_editor_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.editors.active_group;
        let doc = self
            .editors
            .group(group)
            .and_then(|state| state.model.editors().get(index).copied());
        if let Some(doc) = doc {
            self.activate_editor_in(group, doc, true, window, cx);
        }
    }

    /// `workbench.action.lastEditorInGroup`
    pub fn last_editor_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.editors.active_group;
        let doc = self
            .editors
            .group(group)
            .and_then(|state| state.model.editors().last().copied());
        if let Some(doc) = doc {
            self.activate_editor_in(group, doc, true, window, cx);
        }
    }

    /// `workbench.action.moveEditorLeftInGroup` and `moveEditorRightInGroup`
    pub fn move_editor_in_group(&mut self, right: bool, _: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.active_doc_id() else {
            return;
        };
        let model = &mut self.editors.active_mut().model;
        let Some(at) = model.index_of(&doc) else {
            return;
        };
        let to = if right {
            (at + 1).min(model.count() - 1)
        } else {
            at.saturating_sub(1)
        };
        model.move_editor(&doc, to);
        cx.notify();
    }
}
