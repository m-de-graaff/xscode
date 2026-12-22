//! A context menu, as VS Code 1.150.0 draws one in `base/browser/ui/menu/menu.ts`
//! (`getMenuWidgetCSS`) and moves through it (`focusNext`, `focusPrevious`, with
//! `focusOnlyEnabledItems`). Items are 24 px high, 4 px in from the sides, with 2em on each side
//! of the label and of the keys; the keys are at 40% opacity until the item is active. Groups are
//! split by a line with 5 px above and below it. (MIT, Copyright (c) Microsoft Corporation.)

use gpui::{
    App, BoxShadow, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Pixels, Point, Render, SharedString, Window, anchored, deferred, div, point, prelude::*, px,
    rgba, svg,
};

use crate::active_theme;
use crate::icons;

const MIN_WIDTH: f32 = 160.0;
const PADDING_Y: f32 = 4.0;
const ITEM_HEIGHT: f32 = 24.0;
const ITEM_MARGIN: f32 = 4.0;
/// `padding: 0 2em` at 13 px.
const LABEL_PADDING: f32 = 26.0;
const SEPARATOR_MARGIN: f32 = 5.0;
/// The check of an item that is on.
const CHECK_SIZE: f32 = 14.0;
/// `--vscode-cornerRadius-large` and `-medium`.
const RADIUS: f32 = 8.0;
const ITEM_RADIUS: f32 = 6.0;
const FONT_SIZE: f32 = 13.0;
/// `--vscode-shadow-lg: 0 0 12px rgba(0, 0, 0, 0.14)`.
const SHADOW: u32 = 0x00000024;

/// A command in the menu.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub label: SharedString,
    pub command: &'static str,
    /// The keys that run it, as `Ctrl+C`.
    pub keys: Option<SharedString>,
    pub enabled: bool,
    /// A setting that is on, with a check before the label (`.menu-item-check`).
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
}

/// Groups of items with lines between them; empty groups leave no line.
pub fn entries(groups: Vec<Vec<MenuItem>>) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        entries.extend(group.into_iter().map(MenuEntry::Item));
    }
    entries
}

pub enum MenuEvent {
    /// An item was clicked, or chosen with Enter or Space.
    Picked(&'static str),
    /// Escape was pressed (`refocus`), or the mouse went down elsewhere.
    Dismissed { refocus: bool },
}

pub struct ContextMenu {
    entries: Vec<MenuEntry>,
    position: Point<Pixels>,
    /// The item under the mouse or the keyboard.
    active: Option<usize>,
    focus: FocusHandle,
}

impl EventEmitter<MenuEvent> for ContextMenu {}

impl Focusable for ContextMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ContextMenu {
    /// A menu at `position` with the keyboard in it, and no item active until a key or the mouse
    /// picks one.
    pub fn new(
        entries: Vec<MenuEntry>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            entries,
            position,
            active: None,
            focus,
        }
    }

    /// The items, without the lines between them.
    #[cfg(test)]
    pub fn items(&self) -> Vec<MenuItem> {
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item(item) => Some(item.clone()),
                MenuEntry::Separator => None,
            })
            .collect()
    }

    /// The items, as `label (keys)`, `-` for a line, and `(disabled)` after those that are.
    #[cfg(test)]
    pub fn labels(&self) -> Vec<String> {
        let label = |entry: &MenuEntry| match entry {
            MenuEntry::Separator => "-".to_owned(),
            MenuEntry::Item(item) => {
                let mut label = item.label.to_string();
                if let Some(keys) = &item.keys {
                    label.push_str(&format!(" ({keys})"));
                }
                if !item.enabled {
                    label.push_str(" (disabled)");
                }
                label
            }
        };
        self.entries.iter().map(label).collect()
    }

    /// The commands of the items with a check.
    #[cfg(test)]
    pub fn checked(&self) -> Vec<&'static str> {
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item(item) if item.checked => Some(item.command),
                _ => None,
            })
            .collect()
    }

    fn enabled(&self, index: usize) -> bool {
        matches!(&self.entries[index], MenuEntry::Item(item) if item.enabled)
    }

    /// `focusNext` and `focusPrevious`: the next enabled item, round the end.
    fn step(&mut self, forward: bool) {
        let count = self.entries.len();
        if count == 0 {
            return;
        }
        let mut index = self.active.unwrap_or(if forward { count - 1 } else { 0 });
        for _ in 0..count {
            index = if forward {
                (index + 1) % count
            } else {
                (index + count - 1) % count
            };
            if self.enabled(index) {
                self.active = Some(index);
                return;
            }
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        if let MenuEntry::Item(item) = &self.entries[index]
            && item.enabled
        {
            cx.emit(MenuEvent::Picked(item.command));
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        match keystroke.key.as_str() {
            "down" => self.step(true),
            "up" => self.step(false),
            "home" => {
                self.active = None;
                self.step(true);
            }
            "end" => {
                self.active = None;
                self.step(false);
            }
            "enter" | "space" => {
                if let Some(index) = self.active {
                    self.pick(index, cx);
                }
            }
            "escape" => cx.emit(MenuEvent::Dismissed { refocus: true }),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for ContextMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let rows = self.entries.iter().enumerate().map(|(index, entry)| {
            let MenuEntry::Item(item) = entry else {
                return div()
                    .my(px(SEPARATOR_MARGIN))
                    .h(px(1.0))
                    .bg(rgba(colors.menu_separator))
                    .into_any_element();
            };
            let active = self.active == Some(index);
            let fg = if active {
                colors.menu_selection_fg
            } else {
                colors.menu_fg
            };
            let name: SharedString = format!("menu-item-{}", item.command).into();
            let keys = item.keys.clone().map(|keys| {
                div()
                    .flex_none()
                    .px(px(LABEL_PADDING))
                    .when(!active, |keys| keys.opacity(0.4))
                    .child(keys)
            });
            div()
                .id(index)
                .debug_selector(move || name.to_string())
                .flex()
                .items_center()
                .h(px(ITEM_HEIGHT))
                .mx(px(ITEM_MARGIN))
                .rounded(px(ITEM_RADIUS))
                .when(!item.enabled, |row| row.opacity(0.4))
                .when(active, |row| {
                    row.bg(rgba(colors.menu_selection_bg))
                        .text_color(rgba(colors.menu_selection_fg))
                        .when(colors.menu_selection_border & 0xff != 0, |row| {
                            row.border_1()
                                .border_color(rgba(colors.menu_selection_border))
                        })
                })
                .on_mouse_move(cx.listener(move |menu, _, _, cx| {
                    let active = menu.enabled(index).then_some(index);
                    if menu.active != active {
                        menu.active = active;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |menu, _, _, cx| menu.pick(index, cx)))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .px(px(LABEL_PADDING))
                        .whitespace_nowrap()
                        .when(item.checked, |label| {
                            label.child(
                                svg()
                                    .absolute()
                                    .left(px((LABEL_PADDING - CHECK_SIZE) / 2.0))
                                    .top(px((ITEM_HEIGHT - CHECK_SIZE) / 2.0 - 1.0))
                                    .size(px(CHECK_SIZE))
                                    .data(icons::CHECK.as_bytes())
                                    .text_color(rgba(fg)),
                            )
                        })
                        .child(item.label.clone()),
                )
                .children(keys)
                .into_any_element()
        });
        let shadow = BoxShadow {
            color: rgba(SHADOW).into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(12.0),
            spread_radius: px(0.0),
            inset: false,
        };
        let border = colors.menu_border;
        deferred(
            anchored().position(self.position).snap_to_window().child(
                div()
                    .id("context-menu")
                    .debug_selector(|| "context-menu".into())
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|menu, event, _, cx| menu.key_down(event, cx)))
                    .on_mouse_down_out(cx.listener(|_, _, _, cx| {
                        cx.emit(MenuEvent::Dismissed { refocus: false });
                    }))
                    // Clicks in the menu stay in it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .min_w(px(MIN_WIDTH))
                    .py(px(PADDING_Y))
                    .flex()
                    .flex_col()
                    .rounded(px(RADIUS))
                    .bg(rgba(colors.menu_bg))
                    .text_color(rgba(colors.menu_fg))
                    .text_size(px(FONT_SIZE))
                    .shadow(vec![shadow])
                    .when(border & 0xff != 0, |menu| {
                        menu.border_1().border_color(rgba(border))
                    })
                    .children(rows),
            ),
        )
        .with_priority(1)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    fn item(command: &'static str, enabled: bool) -> MenuItem {
        MenuItem {
            label: command.into(),
            command,
            keys: None,
            enabled,
            checked: false,
        }
    }

    fn menu(cx: &mut TestAppContext) -> (Entity<ContextMenu>, &mut VisualTestContext) {
        let groups = vec![
            vec![item("a", true), item("b", false)],
            vec![],
            vec![item("c", true)],
        ];
        cx.add_window_view(|window, cx| {
            ContextMenu::new(entries(groups), point(px(10.0), px(10.0)), window, cx)
        })
    }

    #[gpui::test]
    fn groups_are_split_by_one_line_and_empty_ones_leave_none(cx: &mut TestAppContext) {
        let (menu, cx) = menu(cx);
        menu.read_with(cx, |menu, _| {
            assert_eq!(menu.entries.len(), 4);
            assert_eq!(menu.entries[2], MenuEntry::Separator);
        });
        cx.run_until_parked();
        let a = cx.debug_bounds("menu-item-a").unwrap();
        let c = cx.debug_bounds("menu-item-c").unwrap();
        assert_eq!(a.size.height, px(ITEM_HEIGHT));
        // b, then 5 + 1 + 5 px of line.
        assert_eq!(c.origin.y - a.origin.y, px(2.0 * ITEM_HEIGHT + 11.0));
    }

    #[gpui::test]
    fn arrows_skip_lines_and_disabled_items_and_go_round(cx: &mut TestAppContext) {
        let (menu, cx) = menu(cx);
        let picked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = picked.clone();
        cx.update(|_, cx| {
            cx.subscribe(&menu, move |_, event: &MenuEvent, _| match event {
                MenuEvent::Picked(command) => seen.borrow_mut().push(*command),
                MenuEvent::Dismissed { refocus } => {
                    seen.borrow_mut()
                        .push(if *refocus { "escape" } else { "out" })
                }
            })
            .detach();
        });
        let active = |cx: &VisualTestContext| menu.read_with(cx, |menu, _| menu.active);
        cx.simulate_keystrokes("down");
        assert_eq!(active(cx), Some(0));
        cx.simulate_keystrokes("down");
        assert_eq!(active(cx), Some(3));
        cx.simulate_keystrokes("down");
        assert_eq!(active(cx), Some(0));
        cx.simulate_keystrokes("up enter");
        cx.simulate_keystrokes("escape");
        assert_eq!(*picked.borrow(), ["c", "escape"]);
        // A disabled item does nothing when clicked.
        let b = cx.debug_bounds("menu-item-b").unwrap();
        cx.simulate_click(b.center(), Modifiers::none());
        assert_eq!(picked.borrow().len(), 2);
        let a = cx.debug_bounds("menu-item-a").unwrap();
        cx.simulate_click(a.center(), Modifiers::none());
        assert_eq!(*picked.borrow(), ["c", "escape", "a"]);
    }
}
