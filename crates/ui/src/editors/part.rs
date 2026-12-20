//! The editor area: the files open in it, and the groups of tabs that show them. Follows VS Code
//! 1.150.0's `src/vs/workbench/browser/parts/editor/editorPart.ts` and the close commands of
//! `editorCommands.ts` (MIT, Copyright (c) Microsoft Corporation). One group for now.

use std::path::Path;

use gpui::{Context, Focusable, Window};
use settings::Settings;

use super::group_model::{GroupModel, ModelOptions, OpenOptions};
use crate::files::{Document, may_discard};
use crate::shell::Shell;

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

    /// Opens a new file in the active group, as its active tab.
    pub(crate) fn add_editor(
        &mut self,
        id: DocId,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = OpenOptions {
            pinned: true,
            active: true,
            ..OpenOptions::default()
        };
        self.editors.active_mut().model.open(id, options);
        self.editor_changed(window, cx);
        if focus {
            self.focus_active_editor(window, cx);
        }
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

    /// `workbench.action.closeActiveEditor`
    pub fn close_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active_doc_id() {
            self.close_documents(vec![id], window, cx);
        }
    }

    /// `workbench.action.closeEditorsInGroup` and `workbench.action.closeAllEditors`, which are the
    /// same with one group.
    pub fn close_all_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.editors.active().model.editors().to_vec();
        self.close_documents(ids, window, cx);
    }

    /// `workbench.action.closeUnmodifiedEditors`
    pub fn close_saved_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<DocId> = self
            .editors
            .active()
            .model
            .editors()
            .iter()
            .copied()
            .filter(|id| self.doc(*id).is_some_and(|doc| !doc.is_dirty(cx)))
            .collect();
        for id in ids {
            self.remove_document(id, window, cx);
        }
    }
}
