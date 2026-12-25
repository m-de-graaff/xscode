//! What is open in the editor area, kept when the window closes and restored when it opens, as
//! VS Code 1.150.0's `EditorPart.saveState` and `doRestoreState` and `EditorGroupModel.serialize`:
//! the grid with the size of each group, each group's tabs with their order, the pinned and the
//! preview tab and the order of use, the active group, and each tab's cursor and scroll. Text that
//! is in no file is kept only with hot exit, as its backup is. Each tab shows its backup when it
//! has one, and its file otherwise; a file that is gone is left out. Then every backup that no
//! tab showed opens too, as `BackupRestorer` does. (MIT, Copyright (c) Microsoft Corporation.)

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use backend::FileError;
use buffer::{Position, Selection};
use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
use state::{Backup, EditorState, EditorsState, PaneState, Resource, ViewState as KeptView};

use super::grid::Grid;
use super::part::{DocId, EditorGroup, GroupId};
use crate::files::{Loaded, load};
use crate::goto_line::ViewState;
use crate::image_previews::{is_image_file, load_for_tab};
use crate::previews::PreviewTab;
use crate::shell::Shell;

/// A view's cursor and scroll as they are kept.
fn kept_view(state: &ViewState) -> KeptView {
    let point = |position: Position| [position.line as u32, position.column as u32];
    KeptView {
        selections: state
            .selections
            .iter()
            .map(|selection| {
                let [al, ac] = point(selection.anchor);
                let [hl, hc] = point(selection.head);
                [al, ac, hl, hc]
            })
            .collect(),
        scroll_top: state.top as f32,
        scroll_left: state.left as f32,
        folded: Vec::new(),
    }
}

/// A kept cursor and scroll for a view.
fn view_of(kept: &KeptView) -> ViewState {
    let position = |line: u32, column: u32| Position {
        line: line as usize,
        column: column as usize,
    };
    ViewState {
        selections: kept
            .selections
            .iter()
            .map(|[al, ac, hl, hc]| Selection::new(position(*al, *ac), position(*hl, *hc)))
            .collect(),
        left: f64::from(kept.scroll_left),
        top: f64::from(kept.scroll_top),
    }
}

/// The files and texts of the tabs.
fn resources(state: &EditorsState) -> impl Iterator<Item = &Resource> {
    let groups = state.grid.root.groups().into_iter();
    groups.flat_map(|group| group.editors.iter().map(|kept| &kept.resource))
}

impl Shell {
    /// The editors to keep for the next time: those from before, while they could not be opened for
    /// want of a connection and nothing else was.
    pub(crate) fn editors_to_keep(&self, cx: &Context<Self>) -> Option<EditorsState> {
        let now = self.editors_state(cx);
        let Some(before) = &self.unrestored else {
            return now;
        };
        let has_other = now.as_ref().is_some_and(|now| {
            resources(now).any(|resource| !resources(before).any(|kept| kept == resource))
        });
        if has_other { now } else { Some(before.clone()) }
    }

    /// The editor area as it is kept: `None` when no tab is open.
    pub(crate) fn editors_state(&self, cx: &Context<Self>) -> Option<EditorsState> {
        let hot_exit = self.hot_exit();
        let any = self
            .editors
            .groups
            .iter()
            .any(|group| !group.model.is_empty());
        if !any {
            return None;
        }
        let grid = self.editors.grid.to_state(|group| {
            let Some(state) = self.editors.group(group) else {
                return state::GroupState {
                    id: group,
                    editors: Vec::new(),
                    mru: Vec::new(),
                    preview: None,
                    sticky: 0,
                };
            };
            state.model.to_state(group, |doc| {
                let document = self.doc(*doc)?;
                let pane = self.pane_state(*doc, group, cx);
                if let Some(tab) = &document.preview {
                    let source = self.doc_of(&tab.source);
                    let kept = matches!(tab.source, Resource::File(_))
                        || hot_exit && source.is_some_and(|source| source.is_dirty(cx));
                    return kept.then(|| EditorState {
                        resource: tab.source.clone(),
                        view: None,
                        pane,
                    });
                }
                if document.path.is_none() && !(hot_exit && document.is_dirty(cx)) {
                    return None;
                }
                let view = document
                    .view_in(group)
                    .map(|view| kept_view(&view.read(cx).view_state()));
                Some(EditorState {
                    resource: document.resource(),
                    view,
                    pane,
                })
            })
        });
        Some(EditorsState {
            grid,
            active_group: self.editors.active_group,
            mru_groups: self.editors.mru.clone(),
        })
    }

    /// Rebuilds the editor area from what was kept, with the backups and the files read for it.
    pub(crate) fn restore_editors(
        &mut self,
        state: Option<EditorsState>,
        mut backups: Vec<Backup>,
        mut files: HashMap<PathBuf, Loaded>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut ids: HashMap<Resource, DocId> = HashMap::new();
        // The previews with a tab of their own, by group; a group has one that follows, and one
        // that is locked for each file.
        let mut previews: Vec<(GroupId, &EditorState, DocId)> = Vec::new();
        let mut views: Vec<(GroupId, &EditorState)> = Vec::new();
        if let Some(state) = &state
            && let Some(grid) = Grid::from_state(&state.grid)
        {
            let groups = state.grid.root.groups();
            // Each file once, made from its backup or from the file.
            for kept in groups.iter().flat_map(|group| &group.editors) {
                if kept.preview_tab().is_some() || ids.contains_key(&kept.resource) {
                    continue;
                }
                let backup = backups
                    .iter()
                    .position(|backup| backup.resource == kept.resource)
                    .map(|at| backups.remove(at));
                let id = match (backup, &kept.resource) {
                    (Some(backup), _) => Some(self.backup_document(backup, window, cx)),
                    (None, Resource::File(path)) => files
                        .remove(path)
                        .map(|loaded| self.new_document(Some(path.clone()), loaded, window, cx)),
                    (None, Resource::Untitled(_)) => None,
                };
                if let Some(id) = id {
                    ids.insert(kept.resource.clone(), id);
                }
            }
            for group in &groups {
                for kept in &group.editors {
                    if let Some(tab) = kept.preview_tab() {
                        let tab = PreviewTab {
                            source: kept.resource.clone(),
                            locked: tab.locked,
                            source_group: tab.source_group,
                        };
                        let id = self.preview_document(group.id, tab, window, cx);
                        previews.push((group.id, kept, id));
                    }
                }
            }
            let options = self.editors.model_options();
            let models: Vec<EditorGroup> = groups
                .iter()
                .map(|group| {
                    let mut restored = EditorGroup::new(group.id, options);
                    restored.model =
                        super::group_model::GroupModel::from_state(group, options, |kept| {
                            if kept.preview_tab().is_some() {
                                let mut previews = previews.iter();
                                previews
                                    .find(|(of, other, _)| *of == group.id && *other == kept)
                                    .map(|(_, _, id)| *id)
                            } else {
                                ids.get(&kept.resource).copied()
                            }
                        });
                    views.extend(group.editors.iter().map(|kept| (group.id, kept)));
                    restored
                })
                .collect();
            self.editors
                .set_groups(grid, models, state.active_group, &state.mru_groups);
            // Each file's first group has its view; the other groups have one of their own.
            let mut placed = HashSet::new();
            for group in self.editors.ids() {
                let docs = self
                    .editors
                    .group(group)
                    .map_or_else(Vec::new, |state| state.model.editors().to_vec());
                for doc in docs {
                    if !placed.insert(doc) {
                        self.add_twin(group, doc, window, cx);
                    } else if let Some(document) = self.doc_mut(doc) {
                        document.group = group;
                        // An image is there already.
                        for pane in &mut document.panes {
                            pane.group = group;
                        }
                    }
                }
            }
        }
        // The backups no tab showed: in tabs of the active group.
        for backup in backups {
            // Made after the groups: its view is in the active one.
            let id = self.backup_document(backup, window, cx);
            self.editors.active_mut().model.open(
                id,
                super::group_model::OpenOptions {
                    pinned: true,
                    active: true,
                    ..Default::default()
                },
            );
        }
        for (group, kept) in views {
            let Some(id) = ids.get(&kept.resource).copied() else {
                continue;
            };
            if kept.preview_tab().is_some() {
                continue;
            }
            let view = self.doc(id).and_then(|document| document.view_in(group));
            if let (Some(view), Some(kept)) = (view.cloned(), &kept.view) {
                view.update(cx, |view, cx| view.restore_view_state(&view_of(kept), cx));
            }
            if let Some(pane) = &kept.pane {
                self.restore_pane(group, id, pane, window, cx);
            }
        }
        // Their files are open now, with their unsaved text.
        for (_, kept, id) in previews {
            self.read_previewed(id, window, cx);
            if let Some(PaneState::Markdown {
                line: Some(line), ..
            }) = kept.pane
            {
                self.update_preview(id, kept.resource.clone(), Some(line), window, cx);
            }
        }
        self.editor_changed(window, cx);
        if std::mem::replace(&mut self.editor_takes_focus, true) {
            self.focus_active_editor(window, cx);
        }
    }
}

/// Reads what the kept editors need: every backup, and the files of tabs without one.
pub(crate) async fn restore(
    shell: &WeakEntity<Shell>,
    state: Option<EditorsState>,
    cx: &mut AsyncWindowContext,
) {
    let Ok(backups) = shell.read_with(cx, |shell, _| shell.backups.clone()) else {
        return;
    };
    let backups = match backups {
        Some(backups) => cx.background_spawn(async move { backups.list() }).await,
        None => Vec::new(),
    };
    let mut files = HashMap::new();
    let wanted: Vec<(PathBuf, bool)> = state
        .iter()
        .flat_map(|state| state.grid.root.groups())
        .flat_map(|group| &group.editors)
        .filter(|kept| kept.preview_tab().is_none())
        .filter_map(|kept| match &kept.resource {
            Resource::File(path) => Some((path.clone(), kept.pane.is_some())),
            Resource::Untitled(_) => None,
        })
        .filter(|(path, _)| {
            !backups
                .iter()
                .any(|b| b.resource == Resource::File(path.clone()))
        })
        .collect();
    for (path, has_pane) in wanted {
        if files.contains_key(&path) {
            continue;
        }
        let Ok(asked) = shell.read_with(cx, |shell, _| shell.backend.stat(&path)) else {
            return;
        };
        if let Err(FileError::NoConnection(_)) = cx.background_spawn(asked).await {
            // Each file after this one would wait for a connection too.
            let _ = shell.update(cx, |shell, _| shell.unrestored = state.clone());
            break;
        }
        // An image whose text showed shows it again.
        let mut loaded = Err(String::new());
        if !(has_pane && is_image_file(&path)) {
            loaded = load(shell, &path, false, cx).await;
        }
        if loaded.is_err() && is_image_file(&path) {
            loaded = load_for_tab(shell, &path, false, cx).await;
        }
        // A file that is gone, or cannot be read, is left out.
        if let Ok(loaded) = loaded {
            files.insert(path, loaded);
        }
    }
    let _ = shell.update_in(cx, |shell, window, cx| {
        shell.restore_editors(state, backups, files, window, cx);
    });
}
