//! The commands on editor groups: split, focus, move editors between groups, join, close, and
//! the sizes of the grid. Follows VS Code 1.150.0's
//! `src/vs/workbench/browser/parts/editor/editorCommands.ts`, `editorActions.ts` and
//! `editorPart.ts` (MIT, Copyright (c) Microsoft Corporation).

use gpui::{Context, Window};
use settings::SideBySide;

use super::grid::Direction;
use super::part::{DocId, GroupId};
use crate::files::may_discard;
use crate::shell::Shell;

/// Where `moveEditorTo…Group` takes the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Next,
    Previous,
    First,
    Last,
    Side(Direction),
}

impl Shell {
    /// `workbench.editor.openSideBySideDirection`
    pub(crate) fn side_by_side(&self) -> Direction {
        match self.settings.editors.open_side_by_side_direction {
            SideBySide::Right => Direction::Right,
            SideBySide::Down => Direction::Down,
        }
    }

    /// `workbench.action.splitEditor`
    pub fn split_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let direction = self.side_by_side();
        self.split(direction, window, cx);
    }

    /// `workbench.action.splitEditorOrthogonal`
    pub fn split_editor_orthogonal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let direction = match self.side_by_side() {
            Direction::Right => Direction::Down,
            _ => Direction::Right,
        };
        self.split(direction, window, cx);
    }

    /// A new group beside the active one, with the active editor in it too.
    /// From a tab's menu, that tab's editor goes into the new group.
    pub fn split(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let (source, editor) = self.command_target();
        let sizing = self.settings.editors.split_sizing;
        let new = self.editors.add_group(source, direction, sizing);
        if let Some(id) = editor {
            self.open_in_group(new, id, true, window, cx);
            self.copy_pane(id, source, new, window, cx);
        }
        self.focus_group(new, window, cx);
    }

    /// The active editor of a group opens in another one too.
    fn copy_active_editor(
        &mut self,
        from: GroupId,
        to: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self
            .editors
            .group(from)
            .and_then(|group| group.model.active().copied());
        if let Some(id) = active {
            self.open_in_group(to, id, true, window, cx);
            self.copy_pane(id, from, to, window, cx);
        }
    }

    /// The group becomes the active one and takes the keyboard.
    pub fn focus_group(&mut self, group: GroupId, window: &mut Window, cx: &mut Context<Self>) {
        if self.editors.active_group != group {
            self.keep_find_options(cx);
            self.editors.activate_group(group);
        }
        self.editor_changed(window, cx);
        self.focus_active_editor(window, cx);
    }

    /// `workbench.action.focusFirstEditorGroup` to `focusEighthEditorGroup`: the group at this
    /// place in the grid. One more than there are splits the last group, with its active editor.
    pub fn focus_group_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.editors.ids();
        if let Some(group) = ids.get(index) {
            self.focus_group(*group, window, cx);
        } else if index == ids.len()
            && let Some(last) = ids.last().copied()
        {
            let direction = self.side_by_side();
            let sizing = self.settings.editors.split_sizing;
            let new = self.editors.add_group(last, direction, sizing);
            self.copy_active_editor(last, new, window, cx);
            self.focus_group(new, window, cx);
        }
    }

    /// `SIDE_GROUP`: the group beside the active one in `workbench.editor.openSideBySideDirection`,
    /// made when there is none.
    pub(crate) fn side_group(&mut self) -> GroupId {
        let direction = self.side_by_side();
        self.group_beside(direction).unwrap_or_else(|| {
            let active = self.editors.active_group;
            let sizing = self.settings.editors.split_sizing;
            self.editors.add_group(active, direction, sizing)
        })
    }

    /// The group beside the active one, the one used last when several are.
    fn group_beside(&self, direction: Direction) -> Option<GroupId> {
        let active = self.editors.active_group;
        let neighbors = self.editors.grid.neighbors(active, direction);
        self.editors
            .mru
            .iter()
            .copied()
            .find(|group| neighbors.contains(group))
            .or_else(|| neighbors.first().copied())
    }

    /// `workbench.action.focusLeftGroup`, `focusRightGroup`, `focusAboveGroup`, `focusBelowGroup`
    pub fn focus_group_beside(
        &mut self,
        direction: Direction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(group) = self.group_beside(direction) {
            self.focus_group(group, window, cx);
        }
    }

    /// `workbench.action.moveEditorToNextGroup` and the others: the active editor goes to another
    /// group, which is made when there is none.
    pub fn move_editor_to(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.editors.active_group;
        let Some(id) = self.active_doc_id() else {
            return;
        };
        let ids = self.editors.ids();
        let at = ids.iter().position(|group| *group == source).unwrap_or(0);
        let found = match target {
            Target::Next => ids.get(at + 1).copied(),
            Target::Previous => at.checked_sub(1).map(|at| ids[at]),
            Target::First => ids.first().copied(),
            Target::Last => ids.last().copied(),
            Target::Side(direction) => self.group_beside(direction),
        };
        let sizing = self.settings.editors.split_sizing;
        let to = match found {
            Some(group) if group != source => group,
            Some(_) => return,
            None => {
                let direction = match target {
                    Target::Side(direction) => direction,
                    Target::Previous | Target::First => match self.side_by_side() {
                        Direction::Right => Direction::Left,
                        _ => Direction::Up,
                    },
                    Target::Next | Target::Last => self.side_by_side(),
                };
                self.editors.add_group(source, direction, sizing)
            }
        };
        self.move_editor_at(id, source, to, None, window, cx);
        self.focus_group(to, window, cx);
    }

    /// A file's tab goes from one group to another, with its view, at `index` among the tabs
    /// there or where `workbench.editor.openPositioning` puts it.
    pub(crate) fn move_editor_at(
        &mut self,
        id: DocId,
        from: GroupId,
        to: GroupId,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (pinned, sticky) = self.editors.group(from).map_or((true, false), |group| {
            (group.model.is_pinned(&id), group.model.is_sticky(&id))
        });
        let shown_there = self.doc(id).is_some_and(|doc| doc.view_in(to).is_some());
        if shown_there {
            // The view there stays; this one goes.
            self.remove_from_group(from, id, window, cx);
        } else {
            if let Some(doc) = self.doc_mut(id) {
                for pane in &mut doc.panes {
                    if pane.group == from {
                        pane.group = to;
                    }
                }
                if doc.group == from {
                    doc.group = to;
                } else if let Some(twin) = doc.twins.iter_mut().find(|twin| twin.group == from) {
                    twin.group = to;
                }
            }
            if let Some(group) = self.editors.group_mut(from) {
                group.model.close(&id);
            }
            self.close_if_empty(from);
        }
        if let Some(group) = self.editors.group_mut(to) {
            let options = super::group_model::OpenOptions {
                pinned,
                sticky,
                active: true,
                index,
            };
            group.model.open(id, options);
        }
        self.close_redundant_previews(id, window, cx);
    }

    /// A group with no tab left closes, with `workbench.editor.closeEmptyGroups`.
    fn close_if_empty(&mut self, group: GroupId) {
        let empty = self
            .editors
            .group(group)
            .is_some_and(|group| group.model.is_empty());
        if empty && self.settings.editors.close_empty_groups {
            let sizing = self.settings.editors.split_sizing;
            self.editors.remove_group(group, sizing);
        }
    }

    /// `workbench.action.closeGroup`: the active group's tabs close, then the group.
    pub fn close_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.editors.active_group;
        if self.editors.groups.len() < 2 {
            self.close_editors_in_group(window, cx);
            return;
        }
        let ids: Vec<DocId> = self
            .editors
            .group(group)
            .map_or_else(Vec::new, |group| group.model.editors().to_vec());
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
                let sizing = shell.settings.editors.split_sizing;
                shell.editors.remove_group(group, sizing);
                let active = shell.editors.active_group;
                shell.focus_group(active, window, cx);
            });
        });
    }

    /// `workbench.action.closeAllGroups`: every tab, pinned or not, and every group but one.
    pub fn close_all_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
        self.start(window, cx, async move |shell, cx| {
            if !may_discard(&shell, &ids, cx).await {
                return;
            }
            let _ = shell.update_in(cx, |shell, window, cx| {
                for id in ids {
                    shell.remove_document(id, window, cx);
                }
                let sizing = shell.settings.editors.split_sizing;
                let active = shell.editors.active_group;
                for group in shell.editors.ids() {
                    if group != active {
                        shell.editors.remove_group(group, sizing);
                    }
                }
                shell.focus_group(active, window, cx);
            });
        });
    }

    /// The editors of one group go into another, after its own tabs, and the first group closes.
    fn merge_group(
        &mut self,
        from: GroupId,
        to: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids: Vec<DocId> = self
            .editors
            .group(from)
            .map_or_else(Vec::new, |group| group.model.editors().to_vec());
        let active = self
            .editors
            .group(to)
            .and_then(|group| group.model.active().copied());
        for id in ids {
            self.move_editor_at(id, from, to, None, window, cx);
        }
        // The target keeps its active editor.
        if let (Some(active), Some(group)) = (active, self.editors.group_mut(to)) {
            group.model.set_active(&active);
        }
        if self.editors.group(from).is_some() {
            let sizing = self.settings.editors.split_sizing;
            self.editors.remove_group(from, sizing);
        }
    }

    /// `workbench.action.joinTwoGroups`: the active group into the next one, or the one before.
    pub fn join_two_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.editors.active_group;
        let ids = self.editors.ids();
        let at = ids.iter().position(|group| *group == source).unwrap_or(0);
        let target = ids
            .get(at + 1)
            .copied()
            .or_else(|| at.checked_sub(1).map(|at| ids[at]));
        if let Some(target) = target {
            self.merge_group(source, target, window, cx);
            self.focus_group(target, window, cx);
        }
    }

    /// `workbench.action.joinAllGroups`: every group into the active one.
    pub fn join_all_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.editors.active_group;
        let others: Vec<GroupId> = self
            .editors
            .mru
            .iter()
            .copied()
            .filter(|group| *group != target)
            .collect();
        for group in others {
            self.merge_group(group, target, window, cx);
        }
        self.focus_group(target, window, cx);
    }

    /// `workbench.action.moveActiveEditorGroupLeft` and the others: the group changes places with
    /// the one beside it.
    pub fn move_active_group(
        &mut self,
        direction: Direction,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.editors.active_group;
        if let Some(beside) = self.group_beside(direction) {
            self.editors.grid.move_group(active, beside, direction);
            cx.notify();
        }
    }

    /// `workbench.action.evenEditorWidths`
    pub fn even_editor_widths(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.editors.grid.arrange_even();
        cx.notify();
    }

    /// `workbench.action.toggleEditorGroupLayout`: side by side, or one above the other.
    pub fn toggle_editor_group_layout(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let orientation = self.editors.grid.orientation().flip();
        self.editors.grid.set_orientation(orientation);
        cx.notify();
    }

    /// `workbench.action.toggleMaximizeEditorGroup`
    pub fn toggle_maximize_editor_group(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.editors.grid.maximized().is_some() {
            self.editors.grid.unmaximize();
        } else if self.editors.groups.len() > 1 {
            let active = self.editors.active_group;
            self.editors.grid.maximize(active);
        }
        cx.notify();
    }

    /// `multipleEditorGroups` and `activeEditorGroupEmpty`, for the keys of `closeGroup`.
    pub fn add_group_context(&self, context: &mut gpui::KeyContext) {
        if self.editors.groups.len() > 1 {
            context.add("multipleEditorGroups");
        }
        if self.editors.active().model.is_empty() {
            context.add("activeEditorGroupEmpty");
        }
    }
}
