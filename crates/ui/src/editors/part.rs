//! The editor area: the files open in it, and the groups of tabs that show them, laid out in a
//! grid. Follows VS Code 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the
//! close commands of `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation).

use std::path::Path;

use gpui::{App, Context, Focusable, ScrollHandle, Window};
use settings::{PreventPinnedClose, Settings, SplitSizing, UntitledLabelFormat};

use super::grid::{Direction, Grid};
use super::group_model::{GroupModel, ModelOptions, OpenOptions};
use super::labels::{LabelInput, TabLabel, first_line_name, tab_labels};
use crate::editor_view::EditorView;
use crate::files::{Document, Twin, may_discard};
use crate::shell::Shell;
use crate::tab_bar::TabHover;

/// The id of a file open in the window. A file is open once, whatever shows it.
pub type DocId = u64;

/// The id of a group of tabs.
pub type GroupId = u32;

/// A group of tabs: the files it shows, in tab order, and which is active.
pub struct EditorGroup {
    pub id: GroupId,
    pub model: GroupModel<DocId>,
    /// Its tabs that do not fit, scrolled.
    pub scroll: ScrollHandle,
    /// The tab they were last scrolled to.
    pub scrolled_to: Option<DocId>,
}

impl EditorGroup {
    pub(crate) fn new(id: GroupId, options: ModelOptions) -> Self {
        Self {
            id,
            model: GroupModel::new(options),
            scroll: ScrollHandle::new(),
            scrolled_to: None,
        }
    }
}

/// The groups of the editor area, where they are, and which has the keyboard.
pub struct EditorPart {
    pub groups: Vec<EditorGroup>,
    pub active_group: GroupId,
    pub grid: Grid,
    /// The groups, the one used last first.
    pub mru: Vec<GroupId>,
    next_group: GroupId,
    options: ModelOptions,
    /// A sash between groups being dragged.
    pub sash_drag: Option<super::area::GroupSashDrag>,
    /// A sash of the centered layout being dragged.
    pub centered_drag: Option<super::centered::CenteredDrag>,
    /// Where a tab dragged over tabs would go.
    pub tab_drop: Option<super::dnd::TabDrop>,
    /// Where something dragged over an editor would go.
    pub editor_drop: Option<super::dnd::EditorDrop>,
    /// The group and the editor of the open tab menu, which its items work on.
    pub menu_editor: Option<(GroupId, Option<DocId>)>,
    /// The places Alt+Left and Alt+Right go through, and the closed editors.
    pub history: super::navigation::History,
}

impl EditorPart {
    pub fn new(options: ModelOptions) -> Self {
        Self {
            groups: vec![EditorGroup::new(0, options)],
            active_group: 0,
            grid: Grid::new(0),
            mru: vec![0],
            next_group: 1,
            options,
            sash_drag: None,
            centered_drag: None,
            tab_drop: None,
            editor_drop: None,
            menu_editor: None,
            history: super::navigation::History::default(),
        }
    }

    /// The options every group's tabs follow.
    pub(crate) fn model_options(&self) -> ModelOptions {
        self.options
    }

    /// The groups as they were kept: the grid, the groups in it, the active one and the order
    /// of use. A group the grid lacks is left out.
    pub(crate) fn set_groups(
        &mut self,
        grid: Grid,
        groups: Vec<EditorGroup>,
        active: GroupId,
        mru: &[GroupId],
    ) {
        let ids = grid.groups();
        self.groups = groups
            .into_iter()
            .filter(|group| ids.contains(&group.id))
            .collect();
        self.grid = grid;
        self.next_group = ids.iter().max().map_or(0, |max| max + 1);
        self.mru = mru.iter().copied().filter(|id| ids.contains(id)).collect();
        for id in &ids {
            if !self.mru.contains(id) {
                self.mru.push(*id);
            }
        }
        self.active_group = if ids.contains(&active) {
            active
        } else {
            self.mru[0]
        };
    }

    pub fn active(&self) -> &EditorGroup {
        self.group(self.active_group)
            .unwrap_or_else(|| &self.groups[0])
    }

    pub fn active_mut(&mut self) -> &mut EditorGroup {
        let active = self.active_group;
        let at = self
            .groups
            .iter()
            .position(|group| group.id == active)
            .unwrap_or(0);
        &mut self.groups[at]
    }

    pub fn group(&self, id: GroupId) -> Option<&EditorGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn group_mut(&mut self, id: GroupId) -> Option<&mut EditorGroup> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// The groups in the grid's order: left to right, top to bottom.
    pub fn ids(&self) -> Vec<GroupId> {
        self.grid.groups()
    }

    /// The file of the active group's active tab.
    pub fn active_editor(&self) -> Option<DocId> {
        self.active().model.active().copied()
    }

    /// Whether some group shows the file.
    pub fn shows(&self, doc: DocId) -> bool {
        self.groups.iter().any(|group| group.model.contains(&doc))
    }

    /// Whether a group other than this one shows the file.
    pub fn shows_elsewhere(&self, doc: DocId, group: GroupId) -> bool {
        self.groups
            .iter()
            .any(|other| other.id != group && other.model.contains(&doc))
    }

    pub fn set_options(&mut self, options: ModelOptions) {
        self.options = options;
        for group in &mut self.groups {
            group.model.set_options(options);
        }
    }

    /// A new empty group beside `reference`.
    pub fn add_group(
        &mut self,
        reference: GroupId,
        direction: Direction,
        sizing: SplitSizing,
    ) -> GroupId {
        let id = self.next_group;
        self.next_group += 1;
        let expanded = self.groups.len() > 1 && self.grid.is_expanded(reference);
        // A single group turns the grid the way of the split first, laid out again, so that the
        // split halves the whole area.
        if self.grid.count() == 1 && self.grid.orientation() != direction.orientation() {
            let (width, height) = self.grid.size();
            self.grid.set_orientation(direction.orientation());
            self.grid.layout(width, height);
        }
        self.grid.add(id, reference, direction, sizing);
        if expanded {
            self.grid.expand(id);
        }
        self.groups.push(EditorGroup::new(id, self.options));
        self.mru.push(id);
        id
    }

    /// Takes a group out; the one used before it becomes the active one.
    pub fn remove_group(&mut self, id: GroupId, sizing: SplitSizing) {
        if self.groups.len() < 2 {
            return;
        }
        self.grid.remove_with(id, sizing);
        self.groups.retain(|group| group.id != id);
        self.mru.retain(|group| *group != id);
        if self.active_group == id {
            self.active_group = self.mru[0];
        }
    }

    /// The group becomes the active one, and the first used.
    pub fn activate_group(&mut self, id: GroupId) {
        self.active_group = id;
        self.mru.retain(|group| *group != id);
        self.mru.insert(0, id);
    }
}

/// A tab's file, for its label: the folder it is in, relative to the open folder when it is in it.
pub(crate) fn label_input(doc: &Document, folder: Option<&Path>) -> LabelInput {
    let Some(path) = &doc.path else {
        return LabelInput {
            name: doc.name(),
            short: None,
            medium: None,
            long: None,
        };
    };
    let parent = path.parent().unwrap_or(path);
    let long = display(parent);
    let medium = folder
        .and_then(|folder| backend::relative(folder, parent))
        .map_or_else(|| long.clone(), |relative| display(&relative));
    LabelInput {
        name: doc.name(),
        short: Some(
            parent
                .file_name()
                .map_or_else(|| long.clone(), |name| name.to_string_lossy().into_owned()),
        ),
        medium: Some(medium),
        long: Some(long),
    }
}

/// A path with the separators of this system, as VS Code's label service shows it.
fn display(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\")
    } else {
        text.into_owned()
    }
}

/// What the group models take from the settings.
pub fn model_options(settings: &Settings) -> ModelOptions {
    ModelOptions {
        open_positioning: settings.editors.open_positioning,
        focus_recent_editor_after_close: settings.editors.focus_recent_editor_after_close,
    }
}

impl Shell {
    /// The file in the active tab.
    pub fn active_doc_id(&self) -> Option<DocId> {
        self.editors.active_editor()
    }

    pub fn active_doc(&self) -> Option<&Document> {
        self.doc(self.active_doc_id()?)
    }

    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        let id = self.active_doc_id()?;
        self.doc_mut(id)
    }

    pub fn doc(&self, id: DocId) -> Option<&Document> {
        self.documents.iter().find(|doc| doc.id == id)
    }

    pub fn doc_mut(&mut self, id: DocId) -> Option<&mut Document> {
        self.documents.iter_mut().find(|doc| doc.id == id)
    }

    /// The open file with this path.
    pub fn doc_by_path(&self, path: &Path) -> Option<DocId> {
        self.documents
            .iter()
            .find(|doc| doc.path.as_deref() == Some(path))
            .map(|doc| doc.id)
    }

    /// What the active group's tabs read, in order.
    #[cfg(test)]
    pub fn group_labels(&self) -> Vec<(DocId, TabLabel)> {
        self.group_labels_of(self.editors.active_group)
    }

    /// What a group's tabs read, in order.
    pub fn group_labels_of(&self, group: GroupId) -> Vec<(DocId, TabLabel)> {
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let Some(group) = self.editors.group(group) else {
            return Vec::new();
        };
        let docs: Vec<&Document> = group
            .model
            .editors()
            .iter()
            .filter_map(|id| self.doc(*id))
            .collect();
        let inputs: Vec<LabelInput> = docs.iter().map(|doc| label_input(doc, folder)).collect();
        let labels = tab_labels(&inputs, self.settings.editors.label_format);
        docs.iter().map(|doc| doc.id).zip(labels).collect()
    }

    /// The groups in the grid's order.
    #[cfg(test)]
    pub fn group_ids(&self) -> Vec<GroupId> {
        self.editors.ids()
    }

    /// The names on a group's tabs, in order.
    #[cfg(test)]
    pub fn group_tab_labels(&self, group: GroupId) -> Vec<String> {
        self.editors.group(group).map_or_else(Vec::new, |group| {
            group
                .model
                .editors()
                .iter()
                .filter_map(|id| self.doc(*id))
                .map(Document::name)
                .collect()
        })
    }

    /// The view of a group's active editor, when it shows text.
    pub fn group_view(&self, group: GroupId) -> Option<gpui::Entity<EditorView>> {
        let id = *self.editors.group(group)?.model.active()?;
        let doc = self.doc(id)?;
        if doc.pane_in(group).is_some() {
            return None;
        }
        doc.view_in(group).cloned()
    }

    /// The view of the active editor, in the active group.
    pub fn active_view(&self) -> Option<gpui::Entity<EditorView>> {
        self.group_view(self.editors.active_group)
    }

    /// The names and descriptions on the active group's tabs.
    #[cfg(test)]
    pub fn tab_descriptions(&self) -> Vec<(String, String)> {
        self.group_labels()
            .into_iter()
            .map(|(_, label)| (label.name, label.description))
            .collect()
    }

    /// The mouse came over a tab or left it.
    pub(crate) fn hover_tab(&mut self, id: DocId, hovered: bool, cx: &mut Context<Self>) {
        let hover = &mut self.tab_hover;
        let before = *hover;
        if hovered {
            hover.tab = Some(id);
        } else if hover.tab == Some(id) {
            *hover = TabHover::default();
        }
        if *hover != before {
            cx.notify();
        }
    }

    /// The mouse came over a tab's close button or left it.
    pub(crate) fn hover_tab_action(&mut self, id: DocId, hovered: bool, cx: &mut Context<Self>) {
        let hover = &mut self.tab_hover;
        let before = *hover;
        if hovered {
            hover.tab = Some(id);
            hover.action = Some(id);
        } else if hover.action == Some(id) {
            hover.action = None;
        }
        if *hover != before {
            cx.notify();
        }
    }

    /// An untitled file is named after the first words of its text, with
    /// `workbench.editor.untitled.labelFormat` `content`.
    pub(crate) fn refresh_untitled_name(&mut self, id: DocId, cx: &App) {
        let by_content =
            self.settings.editors.untitled_label_format == UntitledLabelFormat::Content;
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        doc.content_name = if by_content && doc.path.is_none() {
            first_line_name(&doc.view.read(cx).editor.buffer().line(1))
        } else {
            None
        };
    }

    /// The names of all untitled files again, after the settings changed.
    pub(crate) fn refresh_untitled_names(&mut self, cx: &App) {
        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
        for id in ids {
            self.refresh_untitled_name(id, cx);
        }
    }

    /// The names on the active group's tabs, in order.
    #[cfg(test)]
    pub fn tab_labels(&self) -> Vec<String> {
        self.editors
            .active()
            .model
            .editors()
            .iter()
            .filter_map(|id| self.doc(*id))
            .map(Document::name)
            .collect()
    }

    /// Opens a new file in the active group, as its active tab. A file that takes the keyboard
    /// keeps its tab; one clicked in the explorer is a preview, which the next preview replaces,
    /// with `workbench.editor.enablePreview`.
    pub(crate) fn add_editor(
        &mut self,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pinned = self.open_pinned.take();
        let options = OpenOptions {
            pinned: pinned.unwrap_or(focus || !self.settings.editors.enable_preview),
            active: true,
            ..OpenOptions::default()
        };
        let opened = self.editors.active_mut().model.open(id, options);
        if let Some(replaced) = opened.replaced {
            if self.editors.shows(replaced) {
                let group = self.editors.active_group;
                self.drop_view(replaced, group);
            } else {
                // A preview is never unsaved: typing keeps it.
                self.throw_away_backup(replaced, cx);
                self.close_save_error(replaced, cx);
                self.documents.retain(|doc| doc.id != replaced);
            }
        }
        self.editor_changed(window, cx);
        if focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// The file's preview tab stays, in every group that shows it.
    pub(crate) fn keep_editor_of(&mut self, id: DocId, cx: &mut Context<Self>) {
        for group in &mut self.editors.groups {
            if group.model.contains(&id) && !group.model.is_pinned(&id) {
                group.model.pin(&id);
                cx.notify();
            }
        }
    }

    /// Typing in a preview keeps it.
    pub(crate) fn keep_if_dirty(&mut self, id: DocId, cx: &mut Context<Self>) {
        if self.doc(id).is_some_and(|doc| doc.is_dirty(cx)) {
            self.keep_editor_of(id, cx);
        }
    }

    /// `workbench.action.keepEditor`
    pub fn keep_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let (group, Some(id)) = self.command_target()
            && let Some(group) = self.editors.group_mut(group)
        {
            group.model.pin(&id);
            cx.notify();
        }
    }

    /// `workbench.action.pinEditor`: the tab goes after the other pinned ones.
    pub fn pin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let (group, Some(id)) = self.command_target()
            && let Some(group) = self.editors.group_mut(group)
        {
            group.model.stick(&id);
            cx.notify();
        }
    }

    /// `workbench.action.unpinEditor`
    pub fn unpin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let (group, Some(id)) = self.command_target() {
            self.unpin(group, id, cx);
        }
    }

    /// The pin of a tab was clicked.
    pub(crate) fn unpin(&mut self, group: GroupId, id: DocId, cx: &mut Context<Self>) {
        if let Some(group) = self.editors.group_mut(group) {
            group.model.unstick(&id);
        }
        cx.notify();
    }

    /// Whether the active editor is pinned: `activeEditorIsPinned`.
    pub fn active_editor_is_pinned(&self) -> bool {
        self.active_doc_id()
            .is_some_and(|id| self.editors.active().model.is_sticky(&id))
    }

    /// A middle click on a tab closes it, unless it is pinned and
    /// `workbench.editor.preventPinnedEditorClose` keeps it from the mouse.
    pub(crate) fn close_by_mouse(
        &mut self,
        group: GroupId,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prevent = matches!(
            self.settings.editors.prevent_pinned_editor_close,
            PreventPinnedClose::Mouse | PreventPinnedClose::KeyboardAndMouse
        );
        let sticky = self
            .editors
            .group(group)
            .is_some_and(|group| group.model.is_sticky(&id));
        if prevent && sticky {
            return;
        }
        self.close_editors(group, vec![id], window, cx);
    }

    /// A double click beside a group's tabs: a new file at the end, as `tabBarDoubleClick`.
    pub(crate) fn new_file_from_tab_bar(
        &mut self,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editors.activate_group(group);
        self.new_file(window, cx);
    }

    /// Shows a file's tab in the active group, and gives its editor the keyboard with `focus`.
    pub fn activate_editor(
        &mut self,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group = self.editors.active_group;
        self.activate_editor_in(group, id, focus, window, cx);
    }

    /// Shows a file's tab in a group, which becomes the active one.
    pub fn activate_editor_in(
        &mut self,
        group: GroupId,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .editors
            .group(group)
            .is_some_and(|group| group.model.contains(&id));
        // A preview is open in one group: that is where it shows.
        let group = match self.doc(id) {
            Some(doc) if !shown && doc.is_singleton() => doc.group,
            _ => group,
        };
        if !shown && !self.doc(id).is_some_and(Document::is_singleton) {
            // Open in another group: a view of its own here, as VS Code without `revealIfOpen`.
            let pinned = focus || !self.settings.editors.enable_preview;
            self.keep_find_options(cx);
            self.open_in_group(group, id, pinned, window, cx);
        }
        if self.editors.active_group != group || self.editors.active_editor() != Some(id) {
            self.keep_find_options(cx);
            self.editors.activate_group(group);
            if let Some(group) = self.editors.group_mut(group) {
                group.model.set_active(&id);
            }
            self.editor_changed(window, cx);
        }
        if focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// A view took the keyboard: its group becomes the active one.
    pub(crate) fn view_focused(
        &mut self,
        id: DocId,
        view: gpui::EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(group) = self.doc(id).and_then(|doc| doc.group_of(view)) else {
            return;
        };
        self.group_focused(group, window, cx);
    }

    /// A file is opened, and not only its tab chosen: its text shows, not a preview in its place.
    pub(crate) fn activate_as_text(
        &mut self,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor(id, false, window, cx);
        if self.show_as_text(self.editors.active_group, id, cx) {
            self.editor_changed(window, cx);
        }
        if focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// Something in a group took the keyboard.
    pub(crate) fn group_focused(
        &mut self,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editors.active_group != group {
            self.keep_find_options(cx);
            self.editors.activate_group(group);
            self.editor_changed(window, cx);
        }
    }

    /// Opens an open file in a group too, in a view of its own of the same text. A preview with a
    /// tab of its own stays where it is.
    pub(crate) fn open_in_group(
        &mut self,
        group: GroupId,
        id: DocId,
        pinned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.doc(id).is_none_or(Document::is_singleton) {
            return;
        }
        self.add_twin(group, id, window, cx);
        if let Some(group) = self.editors.group_mut(group) {
            let options = OpenOptions {
                pinned,
                active: true,
                ..OpenOptions::default()
            };
            group.model.open(id, options);
        }
    }

    /// A view of its own of a file's text in a group, unless the group has one.
    pub(crate) fn add_twin(
        &mut self,
        group: GroupId,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        if doc.view_in(group).is_some() {
            return;
        }
        let (editor, language) = doc
            .view
            .update(cx, |view, _| (view.editor.twin(), view.editor.language()));
        let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
        if let Some(doc) = self.doc_mut(id) {
            doc.twins.push(Twin {
                group,
                view,
                subscriptions,
            });
        }
        if self.doc(id).is_some_and(|doc| doc.image_only) {
            self.add_image_pane(id, group, window, cx);
        }
    }

    /// A file's view in a group goes. When it was the file's first view, a view in another group
    /// takes its place.
    fn drop_view(&mut self, id: DocId, group: GroupId) {
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        doc.panes.retain(|pane| pane.group != group);
        if let Some(at) = doc.twins.iter().position(|twin| twin.group == group) {
            doc.twins.remove(at);
        } else if doc.group == group && !doc.twins.is_empty() {
            let mut twin = doc.twins.remove(0);
            std::mem::swap(&mut doc.view, &mut twin.view);
            std::mem::swap(&mut doc.group, &mut twin.group);
            std::mem::swap(&mut doc.subscriptions, &mut twin.subscriptions);
        }
    }

    /// The active editor changed, or its file's name: the title, the explorer and the window
    /// follow.
    pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.previews_follow(window, cx);
        self.record_navigation(cx);
        if let Some(doc) = self.editors.active_editor() {
            let active = (self.editors.active_group, doc);
            self.editor_mru.retain(|editor| *editor != active);
            self.editor_mru.insert(0, active);
        }
        if let Some(path) = self.active_doc().and_then(|doc| doc.path.clone()) {
            self.remember_file(&path);
        }
        self.update_title(window, cx);
        let shown = self.active_doc().and_then(|doc| doc.path.clone());
        self.explorer
            .update(cx, |explorer, cx| explorer.show_file(shown.as_deref(), cx));
        cx.notify();
    }

    /// Gives the keyboard to the active editor, or to the window when there is none.
    pub(crate) fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.active_pane().map(|pane| pane.focus(cx)) {
            window.focus(&focus, cx);
            return;
        }
        match self.active_view() {
            Some(view) => {
                let focus = view.focus_handle(cx);
                window.focus(&focus, cx);
            }
            None => window.focus(&self.focus, cx),
        }
    }

    /// Closes every file at once, keeping their backups: the window changes folder.
    pub(crate) fn forget_editors(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
        for id in ids {
            self.close_save_error(id, cx);
        }
        self.documents.clear();
        self.editors = EditorPart::new(model_options(&self.settings));
    }

    /// Closes a file in every group, with its unsaved text. Its backup goes.
    pub(crate) fn remove_document(
        &mut self,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let groups: Vec<GroupId> = self
            .editors
            .groups
            .iter()
            .filter(|group| group.model.contains(&id))
            .map(|group| group.id)
            .collect();
        for group in groups {
            self.remove_from_group(group, id, window, cx);
        }
        if self.doc(id).is_some() {
            self.throw_away_backup(id, cx);
            self.close_save_error(id, cx);
            self.documents.retain(|doc| doc.id != id);
        }
    }

    /// Closes a file's tab in a group. The file closes with its last tab; a group with no tab
    /// left closes with `workbench.editor.closeEmptyGroups`.
    pub(crate) fn remove_from_group(
        &mut self,
        group: GroupId,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_active = self.editors.active_group == group && self.active_doc_id() == Some(id);
        if was_active {
            self.keep_find_options(cx);
        }
        let had_focus = self.editor_has_focus(id, group, window, cx);
        self.remember_closed(group, id, cx);
        if let Some(model) = self.editors.group_mut(group).map(|group| &mut group.model) {
            model.close(&id);
        }
        if self.editors.shows(id) {
            self.drop_view(id, group);
        } else if self.doc(id).is_some() {
            self.throw_away_backup(id, cx);
            self.close_save_error(id, cx);
            self.documents.retain(|doc| doc.id != id);
        }
        let empty = self
            .editors
            .group(group)
            .is_some_and(|group| group.model.is_empty());
        if empty && self.settings.editors.close_empty_groups && self.editors.groups.len() > 1 {
            self.editors
                .remove_group(group, self.settings.editors.split_sizing);
        }
        self.editor_changed(window, cx);
        if had_focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// Closes these tabs of a group, once the unsaved changes of files that no other group shows
    /// are saved or given up.
    pub(crate) fn close_editors(
        &mut self,
        group: GroupId,
        ids: Vec<DocId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let ask: Vec<DocId> = ids
            .iter()
            .copied()
            .filter(|id| !self.editors.shows_elsewhere(*id, group))
            .collect();
        self.start(window, cx, async move |shell, cx| {
            if !may_discard(&shell, &ask, cx).await {
                return;
            }
            let _ = shell.update_in(cx, |shell, window, cx| {
                for id in ids {
                    shell.remove_from_group(group, id, window, cx);
                }
                shell.refresh_editor_picker(cx);
            });
        });
    }

    /// `workbench.action.closeActiveEditor`. A pinned tab stays when
    /// `workbench.editor.preventPinnedEditorClose` keeps it from the keyboard: the file used last
    /// that is not pinned shows instead.
    pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let prevent = matches!(
            self.settings.editors.prevent_pinned_editor_close,
            PreventPinnedClose::Keyboard | PreventPinnedClose::KeyboardAndMouse
        );
        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
            return;
        };
        if prevent && model.is_sticky(&id) {
            let next = model
                .editors_by_mru()
                .into_iter()
                .find(|other| !model.is_sticky(other))
                .copied();
            if let Some(next) = next {
                self.activate_editor_in(group, next, true, window, cx);
            }
            return;
        }
        self.close_editors(group, vec![id], window, cx);
    }

    /// The tabs of a group that are not pinned.
    pub(crate) fn unpinned_editors(&self, group: GroupId) -> Vec<DocId> {
        let Some(group) = self.editors.group(group) else {
            return Vec::new();
        };
        let model = &group.model;
        model
            .editors()
            .iter()
            .copied()
            .filter(|id| !model.is_sticky(id))
            .collect()
    }

    /// `workbench.action.closeEditorsInGroup`. Pinned tabs stay.
    pub fn close_editors_in_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.command_target().0;
        let ids = self.unpinned_editors(group);
        self.close_editors(group, ids, window, cx);
    }

    /// `workbench.action.closeAllEditors`: the tabs of every group, asking once about the unsaved
    /// files. Pinned tabs stay.
    pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs: Vec<(GroupId, DocId)> = self
            .editors
            .ids()
            .into_iter()
            .flat_map(|group| {
                self.unpinned_editors(group)
                    .into_iter()
                    .map(move |id| (group, id))
            })
            .collect();
        // A file pinned in another group stays open: no question about it.
        let ask: Vec<DocId> =
            self.documents
                .iter()
                .map(|doc| doc.id)
                .filter(|id| {
                    tabs.iter().any(|(_, tab)| tab == id)
                        && self.editors.groups.iter().all(|group| {
                            !group.model.contains(id) || tabs.contains(&(group.id, *id))
                        })
                })
                .collect();
        self.start(window, cx, async move |shell, cx| {
            if !may_discard(&shell, &ask, cx).await {
                return;
            }
            let _ = shell.update_in(cx, |shell, window, cx| {
                for (group, id) in tabs {
                    shell.remove_from_group(group, id, window, cx);
                }
            });
        });
    }

    /// `workbench.action.closeUnmodifiedEditors`. Pinned tabs stay.
    pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.command_target().0;
        let ids: Vec<DocId> = self
            .unpinned_editors(group)
            .into_iter()
            .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
            .collect();
        for id in ids {
            self.remove_from_group(group, id, window, cx);
        }
    }
}
