//! The Open Editors view above the folder, as VS Code 1.150.0's
//! `src/vs/workbench/contrib/files/browser/views/openEditorsView.ts` and `openeditors.css`
//! (MIT, Copyright (c) Microsoft Corporation): hidden until Focus on Open Editors View
//! (Ctrl+K E) shows it, a row for each tab, under the label of its group when there are several
//! groups, the count of unsaved files in the header, and as many rows as
//! `explorer.openEditors.visible` lets show before it scrolls.

use std::path::{Path, PathBuf};

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
    rgba, svg,
};
use theme::ItemKind;

use super::{
    ACTION_GAP, ACTION_PADDING, ACTION_RADIUS, ACTIONS_RIGHT, CHEVRON_DOWN, CHEVRON_RIGHT,
    EXPLORER_GROUP, Explorer, ExplorerEvent, FONT_SIZE, HEADER_HEIGHT, ROW_HEIGHT, SMALL_FONT,
};
use crate::active_theme;
use crate::editors::part::{DocId, GroupId};
use crate::file_icons::{self, ICON_SIZE};
use crate::icons;
use crate::keymap::RunCommand;

/// `.open-editors .monaco-list .monaco-list-row { padding-left: 8px }`.
const ROW_PADDING: f32 = 8.0;
/// The close or unpin action at the start of a row.
const ROW_ACTION_WIDTH: f32 = 22.0;
/// `.monaco-icon-label > .monaco-icon-label-container > .monaco-icon-description-container`.
const DESCRIPTION_GAP: f32 = 6.0;
/// `.monaco-count-badge`: `padding: 2px 4px; margin-left: 6px`, 11px text, round.
const BADGE_GAP: f32 = 6.0;
const BADGE_PADDING: f32 = 4.0;
const BADGE_RADIUS: f32 = 11.0;

/// A row of the view.
#[derive(Debug, Clone, PartialEq)]
pub enum OpenEditorRow {
    /// A group's label, shown when there are several groups.
    Group { id: GroupId, label: String },
    /// A tab of a group.
    Editor {
        group: GroupId,
        doc: DocId,
        name: String,
        /// Its folder, relative to the open one.
        description: String,
        path: Option<PathBuf>,
        dirty: bool,
        preview: bool,
        sticky: bool,
        /// The active tab of the active group.
        active: bool,
    },
}

/// What the view shows, and how.
pub struct OpenEditors {
    /// Whether the view is shown: VS Code hides it until it is asked for.
    pub shown: bool,
    pub expanded: bool,
    pub rows: Vec<OpenEditorRow>,
    /// The files with unsaved changes.
    pub dirty: usize,
    /// `explorer.openEditors.visible` and `explorer.openEditors.minVisible`.
    pub visible: usize,
    pub min_visible: usize,
    /// The first row shown, when they do not all fit.
    pub first: usize,
    /// The row the keyboard is on.
    pub focused: Option<usize>,
    pub focus: FocusHandle,
}

impl OpenEditors {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            shown: false,
            expanded: true,
            rows: Vec::new(),
            dirty: 0,
            visible: 9,
            min_visible: 0,
            first: 0,
            focused: None,
            focus,
        }
    }

    /// `getMinExpandedBodySize` and `getMaxExpandedBodySize`: the rows that show at once, at
    /// least `minVisible` and at most `visible`, which 0 makes one.
    pub fn rows_shown(&self) -> usize {
        let count = self.rows.len();
        count.min(self.visible.max(1)).max(self.min_visible)
    }

    fn scroll_to(&mut self, index: usize) {
        let shown = self.rows_shown().max(1);
        if index < self.first {
            self.first = index;
        } else if index >= self.first + shown {
            self.first = index + 1 - shown;
        }
    }

    fn clamp_scroll(&mut self) {
        let most = self.rows.len().saturating_sub(self.rows_shown());
        self.first = self.first.min(most);
    }
}

/// Text that is in no file is shown with the icon of its name.
fn icon_path(name: &str, path: Option<&Path>) -> PathBuf {
    path.map_or_else(|| PathBuf::from(name), Path::to_owned)
}

impl Explorer {
    /// The rows the editor area gives, with the count of unsaved files.
    pub fn set_open_editors(
        &mut self,
        rows: Vec<OpenEditorRow>,
        dirty: usize,
        cx: &mut Context<Self>,
    ) {
        let editors = &mut self.open_editors;
        if editors.rows == rows && editors.dirty == dirty {
            return;
        }
        editors.rows = rows;
        editors.dirty = dirty;
        if editors
            .focused
            .is_some_and(|index| index >= editors.rows.len())
        {
            editors.focused = editors.rows.len().checked_sub(1);
        }
        editors.clamp_scroll();
        cx.notify();
    }

    /// `workbench.files.action.focusOpenEditorsView`: shows the view, open, with the keyboard
    /// on the active editor's row.
    /// Whether the Open Editors view has the keyboard.
    #[cfg(test)]
    pub(crate) fn open_editors_focused(&self, window: &Window) -> bool {
        self.open_editors.focus.is_focused(window)
    }

    pub fn show_open_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editors = &mut self.open_editors;
        editors.shown = true;
        editors.expanded = true;
        editors.focused = editors
            .rows
            .iter()
            .position(|row| matches!(row, OpenEditorRow::Editor { active: true, .. }))
            .or(editors.focused);
        if let Some(index) = editors.focused {
            editors.scroll_to(index);
        }
        window.focus(&editors.focus.clone(), cx);
        cx.notify();
    }

    /// The rows as they read: a group's label in capitals, or a file's name.
    #[cfg(test)]
    pub fn open_editor_rows(&self) -> Vec<String> {
        self.open_editors
            .rows
            .iter()
            .map(|row| match row {
                OpenEditorRow::Group { label, .. } => label.to_uppercase(),
                OpenEditorRow::Editor { name, .. } => name.clone(),
            })
            .collect()
    }

    /// The count of unsaved files in the header.
    #[cfg(test)]
    pub fn dirty_count(&self) -> usize {
        self.open_editors.dirty
    }

    /// The list commands on the view's rows. False for the others.
    fn run_in_open_editors(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let editors = &mut self.open_editors;
        let count = editors.rows.len();
        if count == 0 {
            return false;
        }
        let at = editors.focused;
        let next = match id {
            "list.focusDown" => at.map_or(0, |at| (at + 1).min(count - 1)),
            "list.focusUp" => at.map_or(0, |at| at.saturating_sub(1)),
            "list.focusFirst" => 0,
            "list.focusLast" => count - 1,
            "list.select" => {
                if let Some(OpenEditorRow::Editor { group, doc, .. }) =
                    at.and_then(|at| editors.rows.get(at))
                {
                    cx.emit(ExplorerEvent::OpenEditor {
                        group: *group,
                        doc: *doc,
                        focus_editor: true,
                    });
                }
                return true;
            }
            _ => return false,
        };
        editors.focused = Some(next);
        editors.scroll_to(next);
        cx.notify();
        true
    }

    pub(super) fn render_open_editors(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if !self.open_editors.shown || self.open_editors.visible == 0 {
            return None;
        }
        let colors = active_theme::colors(cx);
        let editors = &self.open_editors;
        let focused = editors.focus.contains_focused(window, cx);
        let expanded = editors.expanded;
        let action = |name: SharedString, shape: &'static str| {
            div()
                .id(name.clone())
                .debug_selector(move || name.to_string())
                .flex_none()
                .ml(px(ACTION_GAP))
                .p(px(ACTION_PADDING))
                .rounded(px(ACTION_RADIUS))
                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                .child(
                    svg()
                        .data(shape.as_bytes())
                        .size(px(ICON_SIZE))
                        .text_color(rgba(colors.side_bar_section_fg)),
                )
        };
        let run = |id: &'static str| {
            cx.listener(move |_: &mut Explorer, _: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ExplorerEvent::Run(id));
            })
        };
        let several_groups = editors
            .rows
            .iter()
            .any(|row| matches!(row, OpenEditorRow::Group { .. }));
        let layout_icon = if several_groups {
            icons::ROWS_2
        } else {
            icons::COLUMNS_2
        };
        let actions = div()
            .ml_auto()
            .mr(px(ACTIONS_RIGHT))
            .flex()
            .items_center()
            .invisible()
            .group_hover(EXPLORER_GROUP, |style| style.visible())
            .when(focused, |actions| actions.visible())
            .child(
                action("open-editors-new-file".into(), icons::FILE_PLUS)
                    .on_click(run("workbench.action.files.newUntitledFile")),
            )
            .child(
                action("open-editors-toggle-layout".into(), layout_icon)
                    .on_click(run("workbench.action.toggleEditorGroupLayout")),
            )
            .child(
                action("open-editors-close-all".into(), icons::CLOSE)
                    .on_click(run("workbench.action.closeAllGroups")),
            );
        let badge = (editors.dirty > 0).then(|| {
            div()
                .debug_selector(|| "open-editors-dirty-count".into())
                .flex_none()
                .ml(px(BADGE_GAP))
                .px(px(BADGE_PADDING))
                .rounded(px(BADGE_RADIUS))
                .bg(rgba(colors.badge_bg))
                .text_color(rgba(colors.badge_fg))
                .font_weight(gpui::FontWeight::NORMAL)
                .child(SharedString::from(format!("{} unsaved", editors.dirty)))
        });
        let chevron = if expanded {
            CHEVRON_DOWN
        } else {
            CHEVRON_RIGHT
        };
        let header = div()
            .id("open-editors-header")
            .debug_selector(|| "open-editors-header".into())
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .flex()
            .items_center()
            .bg(rgba(colors.side_bar_section_bg))
            .when(colors.side_bar_section_border & 0xff != 0, |header| {
                header
                    .border_t_1()
                    .border_color(rgba(colors.side_bar_section_border))
            })
            .text_size(px(SMALL_FONT))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgba(colors.side_bar_section_fg))
            .child(
                svg()
                    .data(chevron.as_bytes())
                    .flex_none()
                    .mx(px(2.0))
                    .size(px(ICON_SIZE))
                    .text_color(rgba(colors.side_bar_section_fg)),
            )
            .child("OPEN EDITORS")
            .children(badge)
            .child(actions)
            .on_click(cx.listener(|explorer, _, _, cx| {
                explorer.open_editors.expanded = !explorer.open_editors.expanded;
                cx.notify();
            }));
        let list = expanded.then(|| self.render_open_editor_rows(focused, window, cx));
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(header)
                .children(list)
                .into_any_element(),
        )
    }

    fn render_open_editor_rows(
        &self,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let colors = active_theme::colors(cx);
        let editors = &self.open_editors;
        let shown = editors.rows_shown();
        let (selected_bg, selected_fg) = if focused {
            (
                colors.list_active_selection_bg,
                colors.list_active_selection_fg,
            )
        } else {
            (
                colors.list_inactive_selection_bg,
                colors.list_inactive_selection_fg,
            )
        };
        let rows = editors
            .rows
            .iter()
            .enumerate()
            .skip(editors.first)
            .take(shown)
            .map(|(index, row)| {
                let hover_group: SharedString = format!("open-editor-row-{index}").into();
                let outlined = focused && editors.focused == Some(index);
                let base = div()
                    .id(("open-editor-row", index))
                    .group(hover_group.clone())
                    .flex_none()
                    .h(px(ROW_HEIGHT))
                    .pl(px(ROW_PADDING))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .when(outlined, |row| {
                        row.border_1().border_color(rgba(colors.list_focus_outline))
                    });
                match row {
                    OpenEditorRow::Group { id, label } => {
                        let group = *id;
                        let name = format!("open-editors-group-{group}");
                        let close = div()
                            .id(("open-editors-close-group", group as usize))
                            .flex_none()
                            .ml_auto()
                            .mr(px(ACTIONS_RIGHT))
                            .p(px(ACTION_PADDING))
                            .rounded(px(ACTION_RADIUS))
                            .invisible()
                            .group_hover(hover_group, |style| style.visible())
                            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                            .child(
                                svg()
                                    .data(icons::CLOSE.as_bytes())
                                    .size(px(ICON_SIZE))
                                    .text_color(rgba(colors.side_bar_fg)),
                            )
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(ExplorerEvent::CloseGroup(group));
                            }));
                        base.debug_selector(move || name)
                            .hover(move |style| style.bg(rgba(colors.list_hover_bg)))
                            .child(
                                div()
                                    .text_size(px(SMALL_FONT))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(SharedString::from(label.to_uppercase())),
                            )
                            .child(close)
                            .into_any_element()
                    }
                    OpenEditorRow::Editor {
                        group,
                        doc,
                        name,
                        description,
                        path,
                        dirty,
                        preview,
                        sticky,
                        active,
                    } => {
                        let (group, doc, dirty, sticky) = (*group, *doc, *dirty, *sticky);
                        let selector = format!("open-editor-{group}-{name}");
                        let close_selector = format!("open-editor-close-{group}-{name}");
                        let icon_of = icon_path(name, path.as_deref());
                        let language = file_icons::language_id(&icon_of, None);
                        let item =
                            file_icons::describe(&icon_of, ItemKind::File, false, Some(language));
                        let icon = file_icons::icon(&item, window, cx);
                        // `.dirty:not(:hover) .codicon-close` is a filled circle.
                        let (shape, dot) = match (sticky, dirty) {
                            (true, _) => (icons::PIN, None),
                            (false, true) => (icons::CLOSE, Some(())),
                            (false, false) => (icons::CLOSE, None),
                        };
                        let always = dirty || sticky || (focused && editors.focused == Some(index));
                        let action_icon = svg()
                            .data(shape.as_bytes())
                            .size(px(ICON_SIZE))
                            .text_color(rgba(colors.side_bar_fg));
                        let row_action = div()
                            .id(("open-editor-action", index))
                            .debug_selector(move || close_selector)
                            .flex_none()
                            .w(px(ROW_ACTION_WIDTH))
                            .h(px(ROW_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!always, |action| {
                                action
                                    .invisible()
                                    .group_hover(hover_group.clone(), |style| style.visible())
                            })
                            .map(|action| match dot {
                                Some(()) => action
                                    .child(
                                        div()
                                            .size(px(8.0))
                                            .rounded(px(4.0))
                                            .bg(rgba(colors.side_bar_fg))
                                            .group_hover(hover_group.clone(), |style| {
                                                style.invisible()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .invisible()
                                            .group_hover(hover_group.clone(), |style| {
                                                style.visible()
                                            })
                                            .child(action_icon),
                                    ),
                                None => action.child(action_icon),
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(if sticky {
                                    ExplorerEvent::UnpinEditor { group, doc }
                                } else {
                                    ExplorerEvent::CloseEditor { group, doc }
                                });
                            }));
                        let label = div()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .child(div().flex_none().mr(px(super::ICON_GAP)).children(icon))
                            .child(
                                div()
                                    .flex_none()
                                    .when(*preview, |name| name.italic())
                                    .child(SharedString::from(name.clone())),
                            )
                            .when(!description.is_empty(), |label| {
                                label.child(
                                    div()
                                        .ml(px(DESCRIPTION_GAP))
                                        .text_size(px(FONT_SIZE * 0.9))
                                        .text_color(rgba(colors.description_fg))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(SharedString::from(description.clone())),
                                )
                            });
                        base.debug_selector(move || selector)
                            .when(*active, |row| {
                                row.bg(rgba(selected_bg)).text_color(rgba(selected_fg))
                            })
                            .when(!*active, |row| {
                                row.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
                            })
                            .child(row_action)
                            .child(label)
                            .on_click(cx.listener(move |explorer, _, _, cx| {
                                explorer.open_editors.focused = Some(index);
                                cx.emit(ExplorerEvent::OpenEditor {
                                    group,
                                    doc,
                                    focus_editor: false,
                                });
                            }))
                            .on_mouse_down(
                                MouseButton::Middle,
                                cx.listener(move |_, _, _, cx| {
                                    cx.emit(ExplorerEvent::CloseEditor { group, doc });
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |_, event: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(ExplorerEvent::EditorMenu {
                                        group,
                                        doc,
                                        position: event.position,
                                    });
                                }),
                            )
                            .into_any_element()
                    }
                }
            })
            .collect::<Vec<_>>();
        let count = editors.rows.len();
        div()
            .id("open-editors-list")
            .debug_selector(|| "open-editors-list".into())
            .track_focus(&editors.focus)
            .key_context({
                let mut context = gpui::KeyContext::default();
                context.add("listFocus");
                context.add("openEditorsFocus");
                context
            })
            .on_action(cx.listener(|explorer, command: &RunCommand, _, cx| {
                if !explorer.run_in_open_editors(&command.id, cx) {
                    cx.propagate();
                }
            }))
            .flex_none()
            .h(px(shown as f32 * ROW_HEIGHT))
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_size(px(FONT_SIZE))
            .children(rows)
            .on_scroll(
                cx.listener(move |explorer, event: &gpui::ScrollEvent, _, cx| {
                    let delta = event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
                    let editors = &mut explorer.open_editors;
                    let most = count.saturating_sub(editors.rows_shown());
                    let rows = (-delta / ROW_HEIGHT).round() as isize;
                    editors.first =
                        (editors.first as isize + rows).clamp(0, most as isize) as usize;
                    cx.notify();
                }),
            )
            .into_any_element()
    }
}
