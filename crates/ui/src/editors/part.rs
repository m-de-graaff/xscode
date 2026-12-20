//! The editor area: the files open in it, and the groups of tabs that show them. Follows VS Code
//! 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the close commands of
//! `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation). One group for now.

use std::path::Path;

use gpui::{App, Context, Focusable, Window};
use settings::{PreventPinnedClose, Settings, UntitledLabelFormat};

use super::group_model::{GroupModel, ModelOptions, OpenOptions};
use super::labels::{LabelInput, TabLabel, first_line_name, tab_labels};
use crate::files::{Document, may_discard};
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
}

/// The groups of the editor area, and which has the keyboard.
pub struct EditorPart {
    pub groups: Vec<EditorGroup>,
    pub active_group: GroupId,
}

impl EditorPart {
    pub fn new(options: ModelOptions) -> Self {
        Self {
            groups: vec![EditorGroup {
                id: 0,
                model: GroupModel::new(options),
            }],
            active_group: 0,
        }
    }

    pub fn active(&self) -> &EditorGroup {
        self.group(self.active_group)
            .unwrap_or_else(|| &self.groups[0])
    }

    pub fn active_mut(&mut self) -> &mut EditorGroup {
        let at = self
            .groups
            .iter()
            .position(|group| group.id == self.active_group)
            .unwrap_or(0);
        &mut self.groups[at]
    }

    pub fn group(&self, id: GroupId) -> Option<&EditorGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// The file of the active group's active tab.
    pub fn active_editor(&self) -> Option<DocId> {
        self.active().model.active().copied()
    }

    /// Whether some group shows the file.
    pub fn shows(&self, doc: DocId) -> bool {
        self.groups.iter().any(|group| group.model.contains(&doc))
    }

    pub fn set_options(&mut self, options: ModelOptions) {
        for group in &mut self.groups {
            group.model.set_options(options);
        }
    }
}

/// A tab's file, for its label: the folder it is in, relative to the open folder when it is in it.
fn label_input(doc: &Document, folder: Option<&Path>) -> LabelInput {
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
    pub fn group_labels(&self) -> Vec<(DocId, TabLabel)> {
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let docs: Vec<&Document> = self
            .editors
            .active()
            .model
            .editors()
            .iter()
            .filter_map(|id| self.doc(*id))
            .collect();
        let inputs: Vec<LabelInput> = docs.iter().map(|doc| label_input(doc, folder)).collect();
        let labels = tab_labels(&inputs, self.settings.editors.label_format);
        docs.iter().map(|doc| doc.id).zip(labels).collect()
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
        let options = OpenOptions {
            pinned: focus || !self.settings.editors.enable_preview,
            active: true,
            ..OpenOptions::default()
        };
        let opened = self.editors.active_mut().model.open(id, options);
        if let Some(replaced) = opened.replaced
            && !self.editors.shows(replaced)
        {
            // A preview is never unsaved: typing keeps it.
            self.throw_away_backup(replaced, cx);
            self.documents.retain(|doc| doc.id != replaced);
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
        if let Some(id) = self.active_doc_id() {
            self.keep_editor_of(id, cx);
        }
    }

    /// `workbench.action.pinEditor`: the tab goes after the other pinned ones.
    pub fn pin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active_doc_id() {
            self.editors.active_mut().model.stick(&id);
            cx.notify();
        }
    }

    /// `workbench.action.unpinEditor`
    pub fn unpin_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active_doc_id() {
            self.unpin(id, cx);
        }
    }

    /// The pin of a tab was clicked.
    pub(crate) fn unpin(&mut self, id: DocId, cx: &mut Context<Self>) {
        self.editors.active_mut().model.unstick(&id);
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
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prevent = matches!(
            self.settings.editors.prevent_pinned_editor_close,
            PreventPinnedClose::Mouse | PreventPinnedClose::KeyboardAndMouse
        );
        if prevent && self.editors.active().model.is_sticky(&id) {
            return;
        }
        self.close_documents(vec![id], window, cx);
    }

    /// A double click beside the tabs: a new file at the end, as `tabBarDoubleClick`.
    pub(crate) fn new_file_from_tab_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_file(window, cx);
    }

    /// Shows a file's tab, and gives its editor the keyboard with `focus`.
    pub fn activate_editor(
        &mut self,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editors.active_editor() != Some(id) {
            self.keep_find_options(cx);
            self.editors.active_mut().model.set_active(&id);
            self.editor_changed(window, cx);
        }
        if focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// The active editor changed, or its file's name: the title, the explorer and the window
    /// follow.
    pub(crate) fn editor_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update_title(window, cx);
        let shown = self.active_doc().and_then(|doc| doc.path.clone());
        self.explorer
            .update(cx, |explorer, cx| explorer.show_file(shown.as_deref(), cx));
        cx.notify();
    }

    /// Gives the keyboard to the active editor, or to the window when there is none.
    pub(crate) fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_doc() {
            Some(doc) => {
                let focus = doc.view.focus_handle(cx);
                window.focus(&focus, cx);
            }
            None => window.focus(&self.focus, cx),
        }
    }

    /// Closes every file at once, keeping their backups: the window changes folder.
    pub(crate) fn forget_editors(&mut self) {
        self.documents.clear();
        self.editors = EditorPart::new(model_options(&self.settings));
    }

    /// Closes a file's tab and the file, with its unsaved text. Its backup goes.
    pub(crate) fn remove_document(
        &mut self,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_doc_id() == Some(id) {
            self.keep_find_options(cx);
        }
        let had_focus = self
            .doc(id)
            .is_some_and(|doc| doc.view.focus_handle(cx).contains_focused(window, cx));
        self.throw_away_backup(id, cx);
        for group in &mut self.editors.groups {
            group.model.close(&id);
        }
        self.documents.retain(|doc| doc.id != id);
        self.editor_changed(window, cx);
        if had_focus {
            self.focus_active_editor(window, cx);
        }
    }

    /// Closes these files, once their unsaved changes are saved or given up.
    pub(crate) fn close_documents(
        &mut self,
        ids: Vec<DocId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        self.start(window, cx, async move |shell, cx| {
            if !may_discard(&shell, &ids, cx).await {
                return;
            }
            let _ = shell.update_in(cx, |shell, window, cx| {
                for id in ids {
                    shell.remove_document(id, window, cx);
                }
            });
        });
    }

    /// `workbench.action.closeActiveEditor`. A pinned tab stays when
    /// `workbench.editor.preventPinnedEditorClose` keeps it from the keyboard: the file used last
    /// that is not pinned shows instead.
    pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_doc_id() else {
            return;
        };
        let prevent = matches!(
            self.settings.editors.prevent_pinned_editor_close,
            PreventPinnedClose::Keyboard | PreventPinnedClose::KeyboardAndMouse
        );
        let model = &self.editors.active().model;
        if prevent && model.is_sticky(&id) {
            let next = model
                .editors_by_mru()
                .into_iter()
                .find(|other| !model.is_sticky(other))
                .copied();
            if let Some(next) = next {
                self.activate_editor(next, true, window, cx);
            }
            return;
        }
        self.close_documents(vec![id], window, cx);
    }

    /// The tabs of the active group that are not pinned.
    fn unpinned_editors(&self) -> Vec<DocId> {
        let model = &self.editors.active().model;
        model
            .editors()
            .iter()
            .copied()
            .filter(|id| !model.is_sticky(id))
            .collect()
    }

    /// `workbench.action.closeEditorsInGroup` and `workbench.action.closeAllEditors`, which are the
    /// same with one group. Pinned tabs stay.
    pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.unpinned_editors();
        self.close_documents(ids, window, cx);
    }

    /// `workbench.action.closeUnmodifiedEditors`. Pinned tabs stay.
    pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<DocId> = self
            .unpinned_editors()
            .into_iter()
            .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
            .collect();
        for id in ids {
            self.remove_document(id, window, cx);
        }
    }
}
