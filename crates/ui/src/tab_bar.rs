//! The tab bar above the editor: a tab per file of the group, each with its icon, its name, where
//! the file is when another tab has the same name, and a close button that is a dot while the
//! file has unsaved changes. A press shows the file, a middle click closes it. Tabs that do not fit
//! scroll, or wrap with `workbench.editor.wrapTabs`. Sizes from VS Code 1.150.0's
//! `src/vs/workbench/browser/parts/editor/media/multieditortabscontrol.css` (`.tab` 35 px high,
//! 10 px before the icon, 120 px wide at least when it fits its label, 80 px when it shrinks,
//! `tabSizingFixedMinWidth` to `tabSizingFixedMaxWidth` when fixed; `.tab-actions` 28 px with a
//! 16 px icon) and `src/vs/base/browser/ui/iconLabel/iconlabel.css` (16 px icons, 6 px after
//! them; the description 0.7 opaque, 0.9 em, 6 px after the name).

use std::path::Path;

use gpui::{
    Context, IntoElement, MouseButton, ScrollHandle, Window, div, prelude::*, px, rgba, svg,
};
use settings::{EditorPartOptions, PinnedTabSizing, ShowTabs, TabActionLocation, TabSizing};
use theme::ItemKind;

use crate::colors::Colors;
use crate::editors::dnd::DraggedTab;
use crate::editors::labels::TabLabel;
use crate::editors::part::{DocId, GroupId};
use crate::file_icons;
use crate::icons;
use crate::shell::Shell;

pub const TAB_BAR_HEIGHT: f32 = 35.0;
const TAB_PADDING_LEFT: f32 = 10.0;
/// With the close button on the left, or with tabs that shrink or are fixed.
const TAB_PADDING_SMALL: f32 = 5.0;
const TAB_FIT_MIN_WIDTH: f32 = 120.0;
const TAB_SHRINK_MIN_WIDTH: f32 = 80.0;
/// A pinned tab with `pinnedTabSizing` `compact`: its icon only.
const STICKY_COMPACT_WIDTH: f32 = 38.0;
/// A pinned tab with `pinnedTabSizing` `shrink`.
const STICKY_SHRINK_WIDTH: f32 = 80.0;
const ICON_GAP: f32 = 6.0;
const ACTIONS_WIDTH: f32 = 28.0;
const ACTION_ICON: f32 = 16.0;
const ACTION_PADDING: f32 = 2.0;
/// The dot of codicon `close-dirty`.
const DIRTY_DOT: f32 = 8.0;
const FONT_SIZE: f32 = 13.0;
const DESCRIPTION_FONT_SIZE: f32 = FONT_SIZE * 0.9;
const DESCRIPTION_GAP: f32 = 6.0;
const DESCRIPTION_OPACITY: f32 = 0.7;
/// The border over an unsaved tab with `highlightModifiedTabs`.
const MODIFIED_BORDER: f32 = 2.0;
/// `.editor-actions`: 8 px to the sides, actions of 16 px icons with 3 px around them.
const EDITOR_ACTIONS_PADDING: f32 = 8.0;
const EDITOR_ACTIONS_GAP: f32 = 4.0;
const EDITOR_ACTION_PADDING: f32 = 3.0;
/// The line where a dragged tab would go (`.drop-target-left::after`).
const DROP_LINE: f32 = 2.0;

/// The side of a tab where a dragged tab would go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropLine {
    Before,
    After,
}

/// What a tab shows of its file.
pub struct TabInfo<'a> {
    pub id: DocId,
    /// Its place among the group's tabs.
    pub index: usize,
    /// The path, or only the name of a file that was never saved.
    pub path: &'a Path,
    pub label: TabLabel,
    pub active: bool,
    /// A preview, which the next one replaces: its name is in italics.
    pub preview: bool,
    /// Pinned: before the other tabs, with a pin.
    pub sticky: bool,
    pub dirty: bool,
    /// VS Code's language id of the file.
    pub language_id: &'a str,
    /// Another program deleted the file: the name is struck through in `list.errorForeground`,
    /// VS Code's decoration of an orphaned file (`textFileService.ts`).
    pub deleted: bool,
    /// The icon of a preview, in place of the file's.
    pub icon: Option<&'static str>,
}

/// An action of the group's active editor, before Split Editor: `navigation` of
/// `MenuId.EditorTitle`.
pub struct TitleAction {
    pub command: &'static str,
    /// What a click with Alt runs.
    pub alt: Option<&'static str>,
    pub icon: &'static str,
}

impl TabInfo<'_> {
    /// What tests find the tab by: its name, and its description when it has one.
    fn key(&self) -> String {
        if self.label.description.is_empty() {
            self.label.name.clone()
        } else {
            format!("{}-{}", self.label.name, self.label.description)
        }
    }
}

/// Where the mouse is over the tabs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TabHover {
    pub tab: Option<DocId>,
    /// Over the tab's close button.
    pub action: Option<DocId>,
}

pub struct TabBar<'a> {
    pub group: GroupId,
    pub tabs: Vec<TabInfo<'a>>,
    pub options: &'a EditorPartOptions,
    pub hover: TabHover,
    pub actions: Vec<TitleAction>,
    pub scroll: &'a ScrollHandle,
    /// Where a dragged tab would go among these tabs.
    pub drop: Option<usize>,
}

pub fn tab_bar(
    bar: TabBar,
    colors: &Colors,
    window: &Window,
    cx: &mut Context<Shell>,
) -> Option<impl IntoElement + use<>> {
    let options = bar.options;
    // All the group's tabs, also those `showTabs` `single` hides.
    let count = bar.tabs.len();
    let tabs: Vec<TabInfo> = match options.show_tabs {
        ShowTabs::None => return None,
        ShowTabs::Single => bar.tabs.into_iter().filter(|tab| tab.active).collect(),
        ShowTabs::Multiple => bar.tabs,
    };
    if tabs.is_empty() {
        return None;
    }
    let wrap = options.wrap_tabs && options.show_tabs == ShowTabs::Multiple;
    // `pinnedTabsOnSeparateRow`: the pinned tabs above the others.
    let separate = options.pinned_tabs_on_separate_row
        && options.show_tabs == ShowTabs::Multiple
        && tabs.iter().any(|tab| tab.sticky)
        && tabs.iter().any(|tab| !tab.sticky);
    let (pinned, others): (Vec<TabInfo>, Vec<TabInfo>) = if separate {
        tabs.into_iter().partition(|tab| tab.sticky)
    } else {
        (Vec::new(), tabs)
    };
    let group = bar.group;
    // The line before the tab at the drop's place, or after the last tab.
    let line_at = |index: usize| match bar.drop {
        Some(drop) if drop == index => Some(DropLine::Before),
        Some(drop) if drop == count && index + 1 == count => Some(DropLine::After),
        _ => None,
    };
    let mut render = |tabs: Vec<TabInfo>| -> Vec<_> {
        tabs.into_iter()
            .map(|info| {
                let line = line_at(info.index);
                tab(group, info, options, bar.hover, line, colors, window, cx)
            })
            .collect()
    };
    let pinned_row = (!pinned.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(TAB_BAR_HEIGHT))
            .children(render(pinned))
    });
    let others = render(others);
    let row = div()
        .id("tabs")
        .flex()
        .flex_row()
        .when(wrap, |row| row.flex_wrap())
        .when(!wrap, |row| {
            row.h(px(TAB_BAR_HEIGHT))
                .overflow_x_scroll()
                .track_scroll(bar.scroll)
        })
        // A tab dragged over the bar past the tabs goes at the end; the tabs say where else.
        .on_drag_move(cx.listener(
            move |shell, event: &gpui::DragMoveEvent<DraggedTab>, _, cx| {
                if event.bounds.contains(&event.event.position) {
                    shell.drag_over_tabs(group, count, cx);
                }
            },
        ))
        // A double click beside the tabs opens a new file.
        .on_click(
            cx.listener(move |shell, event: &gpui::ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    shell.new_file_from_tab_bar(group, window, cx);
                }
            }),
        )
        .children(others);
    // `.editor-actions`: Split Editor and More Actions, at the right of the last row.
    let split_icon = match options.open_side_by_side_direction {
        settings::SideBySide::Down => icons::ROWS_2,
        settings::SideBySide::Right => icons::COLUMNS_2,
    };
    let hover_bg = colors.toolbar_hover;
    let fg = colors.tab_active_fg;
    let action = |id: &'static str, selector: String, icon: &'static str| {
        div()
            .id(id)
            .debug_selector(move || selector)
            .flex_none()
            .p(px(EDITOR_ACTION_PADDING))
            .rounded(px(5.0))
            .hover(move |style| style.bg(rgba(hover_bg)))
            // Not a press on the bar.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                svg()
                    .data(icon.as_bytes())
                    .size(px(ACTION_ICON))
                    .text_color(rgba(fg)),
            )
    };
    let editor_actions = div()
        .flex_none()
        .h(px(TAB_BAR_HEIGHT))
        .px(px(EDITOR_ACTIONS_PADDING))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(EDITOR_ACTIONS_GAP))
        .children(bar.actions.into_iter().map(|title| {
            let selector = format!("editor-action-{}-{group}", title.command);
            action(title.command, selector, title.icon).on_click(cx.listener(
                move |shell, event: &gpui::ClickEvent, window, cx| {
                    let alt = title.alt.filter(|_| event.modifiers().alt);
                    shell.focus_group(group, window, cx);
                    shell.run(alt.unwrap_or(title.command), window, cx);
                },
            ))
        }))
        .child(
            action(
                "editor-actions-split",
                "editor-actions-split".into(),
                split_icon,
            )
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.editors.activate_group(group);
                shell.split_editor(window, cx);
            })),
        )
        .child(
            action(
                "editor-actions-more",
                format!("editor-actions-more-{group}"),
                icons::ELLIPSIS,
            )
            .on_click(cx.listener(
                move |shell, event: &gpui::ClickEvent, window, cx| {
                    let position = event.position();
                    shell.open_title_menu(group, position, window, cx);
                },
            )),
        );
    let row = div()
        .flex()
        .flex_row()
        .items_start()
        .w_full()
        .child(row.flex_1().min_w(px(0.0)))
        .child(editor_actions);
    let fixed_height = !wrap;
    Some(
        div()
            .debug_selector(|| "tab-bar".into())
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .w_full()
            .when(fixed_height, |bar| {
                let rows = if pinned_row.is_some() { 2.0 } else { 1.0 };
                bar.h(px(TAB_BAR_HEIGHT * rows))
            })
            .bg(rgba(colors.tabs_bg))
            // Under the tabs: the active tab joins the editor.
            .child(line(colors.tabs_border).bottom_0())
            .children(pinned_row)
            .child(row),
    )
}

#[allow(clippy::too_many_arguments)]
fn tab(
    group: GroupId,
    tab: TabInfo,
    options: &EditorPartOptions,
    hover: TabHover,
    drop_line: Option<DropLine>,
    colors: &Colors,
    window: &Window,
    cx: &mut Context<Shell>,
) -> gpui::AnyElement {
    let key = tab.key();
    let id = tab.id;
    let hovered = hover.tab == Some(id);
    let (bg, fg) = if tab.active {
        (colors.tab_active_bg, colors.tab_active_fg)
    } else if hovered && colors.tab_hover_bg & 0xff != 0 {
        (colors.tab_hover_bg, colors.tab_inactive_fg)
    } else {
        (colors.tab_inactive_bg, colors.tab_inactive_fg)
    };
    let icon = options
        .show_icons
        .then(|| {
            if let Some(icon) = tab.icon {
                let icon = svg()
                    .data(icon.as_bytes())
                    .size(px(ACTION_ICON))
                    .text_color(rgba(fg));
                return Some(icon.into_any_element());
            }
            let item = file_icons::describe(tab.path, ItemKind::File, false, Some(tab.language_id));
            file_icons::icon(&item, window, cx).map(IntoElement::into_any_element)
        })
        .flatten()
        .map(|icon| {
            let name = format!("tab-icon-{key}");
            div()
                .debug_selector(move || name)
                .flex_none()
                .mr(px(ICON_GAP))
                .child(icon)
        });
    let close_left = options.tab_action_location == TabActionLocation::Left;
    let actions = actions(group, &tab, &key, options, hover, fg, colors, cx);
    let description = (!tab.label.description.is_empty()).then(|| {
        let name = format!("tab-description-{key}");
        div()
            .debug_selector(move || name)
            .flex_none()
            .ml(px(DESCRIPTION_GAP))
            .text_size(px(DESCRIPTION_FONT_SIZE))
            .opacity(DESCRIPTION_OPACITY)
            .child(tab.label.description.clone())
    });
    let name_name = format!("tab-name-{key}");
    let name = div()
        .debug_selector(move || name_name)
        .flex_none()
        .when(tab.deleted, |name| {
            name.line_through()
                .when(colors.list_error_fg & 0xff != 0, |name| {
                    name.text_color(rgba(colors.list_error_fg))
                })
        })
        .child(tab.label.name.clone());
    let preview_name = format!("tab-preview-{key}");
    let label = div()
        .when(tab.preview, |label| {
            label.italic().debug_selector(move || preview_name)
        })
        .flex()
        .flex_row()
        .items_baseline()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(name)
        .children(description);
    let padding_left = if close_left || options.tab_sizing != TabSizing::Fit {
        TAB_PADDING_SMALL
    } else {
        TAB_PADDING_LEFT
    };
    let modified = (tab.dirty && options.highlight_modified_tabs).then(|| {
        let name = format!("tab-modified-{key}");
        let color = if tab.active {
            colors.tab_active_modified_border
        } else {
            colors.tab_inactive_modified_border
        };
        div()
            .debug_selector(move || name)
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(MODIFIED_BORDER))
            .when(color & 0xff != 0, |line| line.bg(rgba(color)))
    });
    let tab_name = format!("tab-{key}");
    let index = tab.index;
    let dragged = DraggedTab {
        group,
        id,
        label: tab.label.name.clone().into(),
    };
    let drop_color = colors.tab_drag_and_drop_border;
    let drop_line = drop_line.map(|side| {
        div()
            .debug_selector(|| "tab-drop-indicator".into())
            .absolute()
            .top_0()
            .h_full()
            .w(px(DROP_LINE))
            .when(side == DropLine::Before, |line| line.left_0())
            .when(side == DropLine::After, |line| line.right_0())
            .when(drop_color & 0xff != 0, |line| line.bg(rgba(drop_color)))
    });
    let element = div()
        .id(gpui::ElementId::Integer(id << 1))
        .debug_selector(move || tab_name)
        .relative()
        .h(px(TAB_BAR_HEIGHT))
        .pl(px(padding_left))
        .flex()
        .flex_row()
        .items_center()
        .bg(rgba(bg))
        .text_color(rgba(fg))
        .text_size(px(FONT_SIZE))
        .border_r_1()
        .border_color(rgba(colors.tab_border))
        .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
            shell.hover_tab(id, *hovered, cx);
        }))
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        // Over the left half the tab goes before this one, over the right half after it.
        .on_drag_move(cx.listener(
            move |shell, event: &gpui::DragMoveEvent<DraggedTab>, _, cx| {
                let bounds = event.bounds;
                let position = event.event.position;
                if bounds.contains(&position) {
                    let right = position.x > bounds.center().x;
                    shell.drag_over_tabs(group, index + usize::from(right), cx);
                }
            },
        ))
        // VS Code shows the file when the button goes down, and closes it on a middle click.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |shell, _, window, cx| {
                shell.activate_editor_in(group, id, true, window, cx);
                // The window would take the keyboard back.
                cx.stop_propagation();
            }),
        )
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |shell, _, window, cx| {
                shell.close_by_mouse(group, id, window, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |shell, event: &gpui::MouseDownEvent, window, cx| {
                shell.open_tab_menu(group, id, event.position, window, cx);
                cx.stop_propagation();
            }),
        )
        // A double click keeps a preview.
        .on_click(cx.listener(move |shell, event: &gpui::ClickEvent, _, cx| {
            if event.click_count() == 2 {
                shell.keep_editor_of(id, cx);
            }
            cx.stop_propagation();
        }));
    let sticky_sizing = tab.sticky.then_some(options.pinned_tab_sizing);
    if sticky_sizing == Some(PinnedTabSizing::Compact) {
        return element
            .flex_none()
            .w(px(STICKY_COMPACT_WIDTH))
            .pl_0()
            .justify_center()
            .children(icon)
            .children(modified)
            .children(drop_line)
            .when(tab.active, |tab| {
                tab.child(line(colors.tab_active_border_top).top_0())
                    .child(line(colors.tab_active_border).bottom_0())
            })
            .into_any_element();
    }
    let element = match (sticky_sizing, options.tab_sizing) {
        (Some(PinnedTabSizing::Shrink), _) => element.flex_none().w(px(STICKY_SHRINK_WIDTH)),
        (_, TabSizing::Fit) => element.flex_none().min_w(px(TAB_FIT_MIN_WIDTH)),
        (_, TabSizing::Shrink) => element
            .flex_shrink(1.0)
            .flex_basis(gpui::Length::Auto)
            .min_w(px(TAB_SHRINK_MIN_WIDTH)),
        (_, TabSizing::Fixed) => element
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(px(0.0))
            .min_w(px(options.tab_sizing_fixed_min_width))
            .max_w(px(options.tab_sizing_fixed_max_width)),
    };
    let element = if close_left {
        element
            .children(actions)
            .children(icon)
            .child(label)
            .pr(px(TAB_PADDING_LEFT))
    } else {
        element.children(icon).child(label).children(actions)
    };
    element
        .children(modified)
        .children(drop_line)
        // Over the active tab, as VS Code draws them: a line at the top and at the bottom.
        .when(tab.active, |tab| {
            tab.child(line(colors.tab_active_border_top).top_0())
                .child(line(colors.tab_active_border).bottom_0())
        })
        .into_any_element()
}

/// The close button, or the dot of unsaved changes, in its 28 px. `None` when the tab has none.
#[allow(clippy::too_many_arguments)]
fn actions(
    group: GroupId,
    tab: &TabInfo,
    key: &str,
    options: &EditorPartOptions,
    hover: TabHover,
    fg: u32,
    colors: &Colors,
    cx: &mut Context<Shell>,
) -> Option<impl IntoElement + use<>> {
    let close_visible = options.tab_action_close_visibility;
    let pin_visible = tab.sticky && options.tab_action_unpin_visibility;
    if !close_visible && !pin_visible && !tab.dirty {
        return None;
    }
    let id = tab.id;
    let over_action = hover.action == Some(id);
    let shown = tab.active || hover.tab == Some(id) || tab.dirty;
    let hover_bg = colors.toolbar_hover;
    let content = if tab.dirty && !(over_action && (close_visible || pin_visible)) {
        let name = format!("tab-dirty-{key}");
        Some(
            div()
                .debug_selector(move || name)
                .size(px(DIRTY_DOT))
                .rounded_full()
                .bg(rgba(fg))
                .into_any_element(),
        )
    } else if pin_visible {
        let name = format!("tab-pinned-{key}");
        Some(
            div()
                .id("tab-pinned")
                .debug_selector(move || name)
                .p(px(ACTION_PADDING))
                .rounded(px(3.0))
                .hover(move |style| style.bg(rgba(hover_bg)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.unpin(group, id, cx);
                    cx.stop_propagation();
                }))
                .child(
                    svg()
                        .data(icons::PIN.as_bytes())
                        .size(px(ACTION_ICON))
                        .text_color(rgba(fg)),
                )
                .into_any_element(),
        )
    } else if shown && close_visible && !tab.sticky {
        let name = format!("tab-close-{key}");
        Some(
            div()
                .id("tab-close")
                .debug_selector(move || name)
                .p(px(ACTION_PADDING))
                .rounded(px(3.0))
                .hover(move |style| style.bg(rgba(hover_bg)))
                // Not a press on the tab.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |shell, _, window, cx| {
                    shell.close_editors(group, vec![id], window, cx);
                    cx.stop_propagation();
                }))
                .child(
                    svg()
                        .data(icons::CLOSE.as_bytes())
                        .size(px(ACTION_ICON))
                        .text_color(rgba(fg)),
                )
                .into_any_element(),
        )
    } else {
        None
    };
    Some(
        div()
            .id(gpui::ElementId::Integer(id << 1 | 1))
            .flex_none()
            .w(px(ACTIONS_WIDTH))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover_tab_action(id, *hovered, cx);
            }))
            .children(content),
    )
}

/// A line of 1 px across an element, or nothing for a color of 0.
fn line(color: u32) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .w_full()
        .h(px(1.0))
        .when(color & 0xff != 0, |line| line.bg(rgba(color)))
}
