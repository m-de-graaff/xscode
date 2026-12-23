//! Dragging tabs, as VS Code 1.150.0's `multiEditorTabsControl.ts` (a tab dropped on the left
//! half of another goes before it, on the right half after it, past the last tab at the end; a
//! line in `tab.dragAndDropBorder` shows where) and `editorDropTarget.ts` (over an editor, an
//! overlay in `editorGroup.dropBackground` shows where the tab goes: into the group from its
//! middle, into a new group beside it from 10% of its edges, with `getSplitDirection`'s larger
//! zones in the direction of `openSideBySideDirection`; `workbench.editor.splitOnDragAndDrop`
//! and Alt turn splitting on and off). Ctrl copies the tab instead of moving it. Files dragged
//! from the explorer open where they are dropped. (MIT, Copyright (c) Microsoft Corporation.)

use gpui::{
    Bounds, Context, Modifiers, Pixels, Point, Render, SharedString, Window, div, prelude::*, px,
    rgba,
};

use super::grid::{Direction, Rect};
use super::part::{DocId, GroupId};
use crate::active_theme;
use crate::explorer::dnd::DraggedItems;
use crate::files::Document;
use crate::shell::Shell;

/// The share of a group's width or height at its edges where a drop splits it.
const EDGE: f32 = 0.1;

/// A tab being dragged.
#[derive(Debug, Clone)]
pub struct DraggedTab {
    pub group: GroupId,
    pub id: DocId,
    pub label: SharedString,
}

/// `.monaco-drag-image`, with the tab's name.
impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        div()
            .debug_selector(|| "tab-drag-image".into())
            .px(px(7.0))
            .py(px(1.0))
            .rounded(px(10.0))
            .text_size(px(12.0))
            .bg(rgba(colors.list_active_selection_bg))
            .text_color(rgba(colors.list_active_selection_fg))
            .border_1()
            .border_color(rgba(colors.list_focus_outline))
            .child(self.label.clone())
    }
}

/// Where a drag over the tabs would put the tab: the group, and the place among its tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabDrop {
    pub group: GroupId,
    pub index: usize,
}

/// Where a drag over an editor would put it: into the group, or into a new group beside it, with
/// the part of the editor the overlay covers, from its top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorDrop {
    pub group: GroupId,
    pub split: Option<Direction>,
    pub overlay: Rect,
}

/// `getSplitDirection` for editors: `None` in the middle, a side near the edges. `prefer_vertical`
/// is `openSideBySideDirection` `right`, which makes the left and right zones a third wide.
pub fn split_direction(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    prefer_vertical: bool,
) -> Option<Direction> {
    let (edge_x, edge_y) = (width * EDGE, height * EDGE);
    if x > edge_x && x < width - edge_x && y > edge_y && y < height - edge_y {
        return None;
    }
    let (third_x, third_y) = (width / 3.0, height / 3.0);
    Some(if prefer_vertical {
        if x < third_x {
            Direction::Left
        } else if x > third_x * 2.0 {
            Direction::Right
        } else if y < height / 2.0 {
            Direction::Up
        } else {
            Direction::Down
        }
    } else if y < third_y {
        Direction::Up
    } else if y > third_y * 2.0 {
        Direction::Down
    } else if x < width / 2.0 {
        Direction::Left
    } else {
        Direction::Right
    })
}

/// The part of the editor that the overlay covers for a drop: the half the new group takes, or
/// all of it.
pub fn overlay(split: Option<Direction>, width: f32, height: f32) -> Rect {
    let (half_w, half_h) = (width / 2.0, height / 2.0);
    let (x, y, width, height) = match split {
        Some(Direction::Up) => (0.0, 0.0, width, half_h),
        Some(Direction::Down) => (0.0, half_h, width, height - half_h),
        Some(Direction::Left) => (0.0, 0.0, half_w, height),
        Some(Direction::Right) => (half_w, 0.0, width - half_w, height),
        None => (0.0, 0.0, width, height),
    };
    Rect {
        x,
        y,
        width,
        height,
    }
}

impl Shell {
    /// A drag moved: what it was over is forgotten, before the parts under it say what they are.
    pub(crate) fn drag_left(&mut self, cx: &mut Context<Self>) {
        if self.editors.tab_drop.take().is_some() | self.editors.editor_drop.take().is_some() {
            cx.notify();
        }
    }

    /// A tab is dragged over the tabs of a group, to go at `index`.
    pub(crate) fn drag_over_tabs(&mut self, group: GroupId, index: usize, cx: &mut Context<Self>) {
        let drop = Some(TabDrop { group, index });
        if self.editors.tab_drop != drop {
            self.editors.tab_drop = drop;
            cx.notify();
        }
    }

    /// Something is dragged over the editor of a group, which is `bounds` on screen. `source` is
    /// the tab dragged, `None` for files.
    pub(crate) fn drag_over_editor(
        &mut self,
        group: GroupId,
        bounds: Bounds<Pixels>,
        position: Point<Pixels>,
        modifiers: Modifiers,
        source: Option<(GroupId, DocId)>,
        cx: &mut Context<Self>,
    ) {
        if !bounds.contains(&position) {
            return;
        }
        // An editor's only tab on its own group: nothing to do unless it is copied.
        if let Some((from, _)) = source
            && from == group
            && !modifiers.control
            && self
                .editors
                .group(group)
                .is_some_and(|group| group.model.count() < 2)
        {
            return;
        }
        let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
        let splits = self.settings.editors.split_on_drag_and_drop != modifiers.alt;
        let split = splits
            .then(|| {
                let x = (position.x - bounds.origin.x).as_f32();
                let y = (position.y - bounds.origin.y).as_f32();
                let prefer_vertical = matches!(
                    self.settings.editors.open_side_by_side_direction,
                    settings::SideBySide::Right
                );
                split_direction(x, y, width, height, prefer_vertical)
            })
            .flatten();
        let drop = Some(EditorDrop {
            group,
            split,
            overlay: overlay(split, width, height),
        });
        if self.editors.editor_drop != drop {
            self.editors.editor_drop = drop;
            cx.notify();
        }
    }

    /// A tab was dropped where the drag last showed.
    pub(crate) fn tab_dropped(
        &mut self,
        dragged: &DraggedTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let copy = window.modifiers().control;
        let (tab_drop, editor_drop) = (
            self.editors.tab_drop.take(),
            self.editors.editor_drop.take(),
        );
        let (from, id) = (dragged.group, dragged.id);
        if let Some(TabDrop { group, index }) = tab_drop {
            self.drop_on_tabs(from, id, group, index, copy, window, cx);
        } else if let Some(EditorDrop { group, split, .. }) = editor_drop {
            self.drop_on_editor(from, id, group, split, copy, window, cx);
        }
        cx.notify();
    }

    /// `onDrop` of the tabs: the tab goes before the one at `index`, in the same group or another.
    #[allow(clippy::too_many_arguments)]
    fn drop_on_tabs(
        &mut self,
        from: GroupId,
        id: DocId,
        to: GroupId,
        index: usize,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A preview always moves: it can be open only once.
        let copy = copy && !self.doc(id).is_some_and(Document::is_singleton);
        if from == to {
            let Some(group) = self.editors.group_mut(to) else {
                return;
            };
            // The same order: a tab moved to the right takes the place of the one before.
            let current = group.model.index_of(&id).unwrap_or(index);
            let index = if current < index { index - 1 } else { index };
            group.model.move_editor(&id, index);
            self.activate_editor_in(to, id, true, window, cx);
            return;
        }
        if copy {
            self.open_in_group(to, id, true, window, cx);
            self.copy_pane(id, from, to, window, cx);
            if let Some(group) = self.editors.group_mut(to) {
                group.model.move_editor(&id, index);
            }
        } else {
            self.move_editor_at(id, from, to, Some(index), window, cx);
        }
        self.focus_group(to, window, cx);
    }

    /// `onDrop` of the editor: into the group, or into a new group beside it.
    #[allow(clippy::too_many_arguments)]
    fn drop_on_editor(
        &mut self,
        from: GroupId,
        id: DocId,
        group: GroupId,
        split: Option<Direction>,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let copy = copy && !self.doc(id).is_some_and(Document::is_singleton);
        let sizing = self.settings.editors.split_sizing;
        let alone = self
            .editors
            .group(from)
            .is_some_and(|group| group.model.count() == 1);
        let target = match split {
            // The last tab of a group that would close: the whole group moves instead.
            Some(direction) if alone && !copy && self.settings.editors.close_empty_groups => {
                if from != group {
                    self.editors.grid.move_group(from, group, direction);
                }
                self.focus_group(from, window, cx);
                return;
            }
            Some(direction) => self.editors.add_group(group, direction, sizing),
            None if from == group => return,
            None => group,
        };
        if copy {
            self.open_in_group(target, id, true, window, cx);
            self.copy_pane(id, from, target, window, cx);
        } else {
            self.move_editor_at(id, from, target, None, window, cx);
        }
        self.focus_group(target, window, cx);
    }

    /// Files from the explorer were dropped: they open where the drag showed.
    pub(crate) fn items_dropped(
        &mut self,
        dragged: &DraggedItems,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editors.tab_drop = None;
        let Some(drop) = self.editors.editor_drop.take() else {
            return;
        };
        let group = match drop.split {
            Some(direction) => {
                let sizing = self.settings.editors.split_sizing;
                self.editors.add_group(drop.group, direction, sizing)
            }
            None => drop.group,
        };
        self.editors.activate_group(group);
        for item in dragged.items.iter().filter(|item| !item.is_folder) {
            self.open(item.path.clone(), window, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_an_editor_splits_nothing() {
        assert_eq!(split_direction(500.0, 400.0, 1000.0, 800.0, true), None);
        assert_eq!(split_direction(101.0, 81.0, 1000.0, 800.0, true), None);
    }

    #[test]
    fn near_an_edge_the_preferred_direction_has_the_larger_zone() {
        // Side by side preferred: the left and right thirds split left and right.
        assert_eq!(
            split_direction(50.0, 400.0, 1000.0, 800.0, true),
            Some(Direction::Left)
        );
        assert_eq!(
            split_direction(330.0, 10.0, 1000.0, 800.0, true),
            Some(Direction::Left)
        );
        assert_eq!(
            split_direction(500.0, 10.0, 1000.0, 800.0, true),
            Some(Direction::Up)
        );
        assert_eq!(
            split_direction(990.0, 790.0, 1000.0, 800.0, true),
            Some(Direction::Right)
        );
        // One above the other preferred: the top and bottom thirds split up and down.
        assert_eq!(
            split_direction(10.0, 200.0, 1000.0, 800.0, false),
            Some(Direction::Up)
        );
        assert_eq!(
            split_direction(10.0, 400.0, 1000.0, 800.0, false),
            Some(Direction::Left)
        );
        assert_eq!(
            split_direction(500.0, 790.0, 1000.0, 800.0, false),
            Some(Direction::Down)
        );
    }

    #[test]
    fn the_overlay_covers_the_half_a_new_group_takes() {
        let half = overlay(Some(Direction::Right), 801.0, 600.0);
        assert_eq!((half.x, half.width, half.height), (400.5, 400.5, 600.0));
        let all = overlay(None, 801.0, 600.0);
        assert_eq!(
            (all.x, all.y, all.width, all.height),
            (0.0, 0.0, 801.0, 600.0)
        );
    }
}
