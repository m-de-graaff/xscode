//! What the Open Editors view shows of the editor area, and what its rows do: VS Code 1.150.0's
//! `openEditorsView.ts` `getElements` (MIT, Copyright (c) Microsoft Corporation). The groups in
//! the grid's order, each under its label when there are several, and each group's tabs in the
//! order of `explorer.openEditors.sortOrder`.

use std::cmp::Ordering;

use gpui::{Context, Window};
use settings::{Lexicographic, OpenEditorsSortOrder};

use super::part::{DocId, GroupId, label_input};
use crate::explorer::open_editors::OpenEditorRow;
use crate::explorer::sort::compare_names;
use crate::shell::Shell;

impl Shell {
    /// The rows of the Open Editors view, and the count of files with unsaved changes.
    pub(crate) fn open_editor_rows(&self, cx: &Context<Self>) -> (Vec<OpenEditorRow>, usize) {
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let ids = self.editors.ids();
        let several = ids.len() > 1;
        let active = (self.editors.active_group, self.editors.active_editor());
        let mut rows = Vec::new();
        for (number, group) in ids.into_iter().enumerate() {
            let Some(state) = self.editors.group(group) else {
                continue;
            };
            if several {
                rows.push(OpenEditorRow::Group {
                    id: group,
                    label: format!("Group {}", number + 1),
                });
            }
            let mut editors: Vec<OpenEditorRow> = state
                .model
                .editors()
                .iter()
                .filter_map(|id| self.doc(*id))
                .map(|doc| OpenEditorRow::Editor {
                    group,
                    doc: doc.id,
                    name: doc.name(),
                    description: label_input(doc, folder).medium.unwrap_or_default(),
                    path: doc.path.clone(),
                    dirty: doc.is_dirty(cx),
                    preview: state.model.preview() == Some(&doc.id),
                    sticky: state.model.is_sticky(&doc.id),
                    active: active == (group, Some(doc.id)),
                })
                .collect();
            match self.settings.explorer.open_editors_sort_order {
                OpenEditorsSortOrder::EditorOrder => {}
                OpenEditorsSortOrder::Alphabetical => editors.sort_by(by_name),
                OpenEditorsSortOrder::FullPath => editors.sort_by(by_path),
            }
            rows.extend(editors);
        }
        let dirty = self.documents.iter().filter(|doc| doc.is_dirty(cx)).count();
        (rows, dirty)
    }

    /// Gives the Open Editors view what the editor area shows now. Done on every change of the
    /// editors, as the window's title is.
    pub(crate) fn sync_open_editors(&mut self, cx: &mut Context<Self>) {
        let (rows, dirty) = self.open_editor_rows(cx);
        self.explorer.update(cx, |explorer, cx| {
            explorer.set_open_editors(rows, dirty, cx)
        });
    }

    /// `workbench.files.action.focusOpenEditorsView`: shows the side bar and the view in it, with
    /// the keyboard in the view.
    pub fn focus_open_editors_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layout.side_bar_hidden = false;
        self.save_layout();
        self.sync_open_editors(cx);
        self.explorer
            .update(cx, |explorer, cx| explorer.show_open_editors(window, cx));
        cx.notify();
    }

    /// A row of the Open Editors view: its editor, in its group.
    pub(crate) fn open_editor_row(
        &mut self,
        group: GroupId,
        doc: DocId,
        focus_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor_in(group, doc, focus_editor, window, cx);
    }

    /// The close action of a group's row.
    pub(crate) fn close_group_row(
        &mut self,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_group(group, window, cx);
        self.close_group(window, cx);
    }
}

fn name_of(row: &OpenEditorRow) -> &str {
    match row {
        OpenEditorRow::Editor { name, .. } => name,
        OpenEditorRow::Group { label, .. } => label,
    }
}

/// `compareFileNamesDefault` of the names.
fn by_name(a: &OpenEditorRow, b: &OpenEditorRow) -> Ordering {
    compare_names(name_of(a), name_of(b), Lexicographic::Default)
}

/// Text in no file first, by name, then the files by their path, case ignored, as
/// `extUriIgnorePathCase.compare`.
fn by_path(a: &OpenEditorRow, b: &OpenEditorRow) -> Ordering {
    let path = |row: &OpenEditorRow| match row {
        OpenEditorRow::Editor { path, .. } => path
            .as_ref()
            .map(|path| path.to_string_lossy().to_lowercase()),
        OpenEditorRow::Group { .. } => None,
    };
    match (path(a), path(b)) {
        (None, None) => by_name(a, b),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) => a.cmp(&b),
    }
}
