//! The editor area as it is drawn: each group where the grid puts it, with its tabs above its
//! active editor, and the sashes between the groups. A sash is 4 px across, centered on the line
//! between two groups, as VS Code 1.150.0's `sash.css`; a drag resizes the groups on both sides.

use gpui::{
    AnyElement, Context, CursorStyle, DragMoveEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Window, div, prelude::*, px, rgba,
};

use super::dnd::DraggedTab;
use super::grid::{Grid, SashId};
use super::panes::PaneContent;
use super::part::GroupId;
use crate::colors::Colors;
use crate::explorer::dnd::DraggedItems;
use crate::files::Document;
use crate::icons;
use crate::shell::Shell;
use crate::tab_bar::{self, TabInfo};

/// How wide a sash is to the mouse.
const SASH_SIZE: f32 = 4.0;

/// A sash between groups being dragged: the grid as it was when the drag began, and where the
/// mouse was then, along the sash's axis.
#[derive(Debug, Clone)]
pub struct GroupSashDrag {
    pub sash: SashId,
    pub vertical: bool,
    pub start: f32,
    pub grid: Grid,
}

impl Shell {
    /// The groups and their sashes, in an area of this size.
    pub(crate) fn render_editor_area(
        &mut self,
        width: f32,
        height: f32,
        colors: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // Centered, the groups have the middle of the area.
        let split = self.editors_centered().then(|| self.centered_split(width));
        let (left, grid_width) = split.map_or((0.0, width), |split| (split.left, split.center));
        if self.editors.grid.size() != (grid_width, height) {
            self.editors.grid.layout(grid_width, height);
        }
        let visible: Vec<GroupId> = self
            .editors
            .ids()
            .into_iter()
            .filter(|group| self.editors.grid.is_visible(*group))
            .collect();
        let groups: Vec<AnyElement> = visible
            .into_iter()
            .filter_map(|group| {
                let rect = self.editors.grid.bounds(group)?;
                let content = self.render_group(group, colors, window, cx);
                Some(
                    div()
                        .id(("editor-group", group as usize))
                        .debug_selector(move || format!("editor-group-{group}"))
                        .absolute()
                        .left(px(rect.x))
                        .top(px(rect.y))
                        .w(px(rect.width))
                        .h(px(rect.height))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        // A press anywhere in a group makes it the active one.
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |shell, _, window, cx| {
                                if shell.editors.active_group != group {
                                    shell.focus_group(group, window, cx);
                                }
                            }),
                        )
                        .child(content)
                        .into_any_element(),
                )
            })
            .collect();
        let centered = match split {
            Some(split) => self.render_centered(split, colors, cx),
            None => Vec::new(),
        };
        let hover = colors.sash_hover;
        let sashes: Vec<AnyElement> = self
            .editors
            .grid
            .sashes()
            .into_iter()
            .enumerate()
            .map(|(index, sash)| {
                let rect = sash.rect;
                let (x, y, w, h) = if sash.vertical {
                    (rect.x - SASH_SIZE / 2.0, rect.y, SASH_SIZE, rect.height)
                } else {
                    (rect.x, rect.y - SASH_SIZE / 2.0, rect.width, SASH_SIZE)
                };
                let vertical = sash.vertical;
                let id = sash.id.clone();
                div()
                    .id(("editor-sash", index))
                    .debug_selector(move || format!("editor-sash-{index}"))
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(w))
                    .h(px(h))
                    .cursor(if vertical {
                        CursorStyle::ResizeLeftRight
                    } else {
                        CursorStyle::ResizeUpDown
                    })
                    .hover(move |style| style.bg(rgba(hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                            let at = event.position;
                            shell.editors.sash_drag = Some(GroupSashDrag {
                                sash: id.clone(),
                                vertical,
                                start: if vertical { at.x.into() } else { at.y.into() },
                                grid: shell.editors.grid.clone(),
                            });
                            cx.stop_propagation();
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .relative()
            .size_full()
            // Parents see a drag first: what it was over is forgotten, and the tabs and editors
            // under it then say where it would go.
            .on_drag_move(cx.listener(|shell, _: &DragMoveEvent<DraggedTab>, _, cx| {
                shell.drag_left(cx);
            }))
            .on_drag_move(
                cx.listener(|shell, _: &DragMoveEvent<DraggedItems>, _, cx| {
                    shell.drag_left(cx);
                }),
            )
            .on_drop(cx.listener(|shell, dragged: &DraggedTab, window, cx| {
                shell.tab_dropped(dragged, window, cx);
            }))
            .on_drop(cx.listener(|shell, dragged: &DraggedItems, window, cx| {
                shell.items_dropped(dragged, window, cx);
            }))
            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                shell.centered_drag_moved(event, cx);
                let Some(drag) = &shell.editors.sash_drag else {
                    return;
                };
                let at: f32 = if drag.vertical {
                    event.position.x.into()
                } else {
                    event.position.y.into()
                };
                // From the grid as it was, as VS Code measures a drag from where it began.
                let mut grid = drag.grid.clone();
                grid.drag_sash(&drag.sash, at - drag.start);
                shell.editors.grid = grid;
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|shell, _, _, _| {
                    shell.editors.sash_drag = None;
                    shell.centered_drag_ended();
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top_0()
                    .w(px(grid_width))
                    .h_full()
                    .children(groups)
                    .children(sashes),
            )
            .children(centered)
    }

    /// A group: its tabs above its active editor.
    fn render_group(
        &mut self,
        group: GroupId,
        colors: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let labels = self.group_labels_of(group);
        let active = self
            .editors
            .group(group)
            .and_then(|group| group.model.active().copied());
        if let Some(state) = self.editors.group_mut(group)
            && active != state.scrolled_to
        {
            // The active tab comes into view.
            if let Some(index) = labels.iter().position(|(id, _)| Some(*id) == active) {
                state.scroll.scroll_to_item(index);
            }
            state.scrolled_to = active;
        }
        let paths: Vec<std::path::PathBuf> = labels
            .iter()
            .map(|(id, _)| {
                self.doc(*id)
                    .map(Document::path_or_name)
                    .unwrap_or_default()
            })
            .collect();
        let Some(state) = self.editors.group(group) else {
            return div();
        };
        let model = &state.model;
        let tabs: Vec<TabInfo> = labels
            .into_iter()
            .zip(&paths)
            .enumerate()
            .filter_map(|(index, ((id, label), path))| {
                let doc = self.doc(id)?;
                Some(TabInfo {
                    id,
                    index,
                    path,
                    label,
                    preview: !model.is_pinned(&id),
                    sticky: model.is_sticky(&id),
                    active: active == Some(id),
                    dirty: doc.is_dirty(cx),
                    language_id: doc.language_id,
                    deleted: doc.deleted,
                    icon: doc.preview.is_some().then_some(icons::BOOK_OPEN),
                })
            })
            .collect();
        let tab_options = self.tab_options();
        let bar = tab_bar::TabBar {
            group,
            tabs,
            options: &tab_options,
            hover: self.tab_hover,
            actions: self.title_actions(group),
            scroll: &state.scroll,
            drop: self
                .editors
                .tab_drop
                .filter(|drop| drop.group == group && cx.has_active_drag())
                .map(|drop| drop.index),
        };
        let tab_bar = tab_bar::tab_bar(bar, colors, window, cx);
        let doc = active.and_then(|id| self.doc(id));
        let pane = doc
            .and_then(|doc| doc.pane_in(group))
            .map(PaneContent::element);
        let view = doc
            .filter(|_| pane.is_none())
            .and_then(|doc| doc.view_in(group))
            .cloned();
        // A Search editor's inputs, in the group of its first view.
        let inputs = doc
            .filter(|doc| doc.group == group)
            .and_then(|doc| doc.search.as_ref())
            .map(|search| search.view.clone());
        let view = view.map(|view| match &inputs {
            None => view.into_any_element(),
            Some(inputs) => div()
                .key_context("inSearchEditor")
                .size_full()
                .flex()
                .flex_col()
                .child(inputs.clone())
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h(px(0.0))
                        // `doubleClickBehaviour` `goToLocation`.
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|shell, event: &MouseUpEvent, window, cx| {
                                if event.click_count == 2 {
                                    shell.search_result_double_clicked(event.position, window, cx);
                                }
                            }),
                        )
                        .child(view),
                )
                .into_any_element(),
        });
        let overlay = self
            .editors
            .editor_drop
            .filter(|drop| drop.group == group && cx.has_active_drag())
            .map(|drop| {
                let rect = drop.overlay;
                div()
                    .debug_selector(|| "editor-drop-overlay".into())
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.width))
                    .h(px(rect.height))
                    .bg(rgba(colors.editor_drop_bg))
            });
        // Below the tabs, the editor and where something dragged over it would go.
        let content = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .on_drag_move(
                cx.listener(move |shell, event: &DragMoveEvent<DraggedTab>, _, cx| {
                    let dragged = event.drag(cx);
                    let source = Some((dragged.group, dragged.id));
                    let (bounds, mouse) = (event.bounds, &event.event);
                    let (position, modifiers) = (mouse.position, mouse.modifiers);
                    shell.drag_over_editor(group, bounds, position, modifiers, source, cx);
                }),
            )
            .on_drag_move(
                cx.listener(move |shell, event: &DragMoveEvent<DraggedItems>, _, cx| {
                    let (bounds, mouse) = (event.bounds, &event.event);
                    let (position, modifiers) = (mouse.position, mouse.modifiers);
                    shell.drag_over_editor(group, bounds, position, modifiers, None, cx);
                }),
            )
            .children(view)
            .children(pane)
            .children(overlay);
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(tab_bar)
            .child(content)
    }
}
