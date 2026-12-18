//! The sashes between the side bar, the editor and the panel, as VS Code 1.150.0's `sash.ts` and
//! `sash.css` with Modern UI's `sashHandles.css`: 4 px in the gap between the cards, the resize
//! cursor over them; 300 ms under the mouse, or while dragged, they take `sash.hoverBorder`; at
//! rest they show three 2 px dots 5 px apart. A drag resizes the part, and hides it when it is
//! dragged below half its least size (`layout.ts`' snapping); a double click gives it its default
//! size back.

use std::time::Duration;

use gpui::{
    AnyElement, Context, CursorStyle, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Window, div, prelude::*, px, rgba,
};

use crate::colors::Colors;
use crate::layout::{
    GrowDirection, PANEL_MIN_HEIGHT, PANEL_MIN_WIDTH, SIDE_BAR_MIN_WIDTH, Sash, SashTarget,
    panel_reset_size,
};
use crate::shell::{Shell, panel_location};

/// How long the mouse stays on a sash before it shows (`sash.ts`' `hoverDelay`).
const HOVER_DELAY: Duration = Duration::from_millis(300);
const GRIP_SIZE: f32 = 2.0;
const GRIP_SPACING: f32 = 5.0;
/// What a double click on the side bar's sash makes it: the explorer's optimal width is 0, and
/// `sidebarPart.ts` makes it at least 300.
pub const SIDE_BAR_RESET_WIDTH: f32 = 300.0;

/// A drag that is going on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SashDrag {
    sash: Sash,
    /// Where the mouse went down, along the drag.
    start: f32,
    /// The part's size then, 0 when it was hidden.
    start_size: f32,
}

/// The size of a part dragged to `size`: `None` hides it, below half its least size; otherwise
/// at least `min`.
pub fn snapped(size: f32, min: f32) -> Option<f32> {
    (size >= min / 2.0).then_some(size.max(min))
}

fn along(position: Point<Pixels>, vertical: bool) -> f32 {
    if vertical {
        position.x.as_f32()
    } else {
        position.y.as_f32()
    }
}

impl Shell {
    /// The size the part of this sash has now, 0 while hidden.
    fn sash_part_size(&self, target: SashTarget, window: &Window) -> f32 {
        let viewport = window.viewport_size();
        let parts = self
            .layout_input(viewport.width.as_f32(), viewport.height.as_f32())
            .layout();
        match target {
            SashTarget::SideBar => parts.side_bar_width.unwrap_or(0.0),
            SashTarget::Panel => parts.panel_size.unwrap_or(0.0),
        }
    }

    fn start_sash_drag(&mut self, sash: Sash, event: &MouseDownEvent, window: &mut Window) {
        if event.click_count >= 2 {
            self.reset_sash(sash.target, window);
            return;
        }
        self.sash_drag = Some(SashDrag {
            sash,
            start: along(event.position, sash.vertical),
            start_size: self.sash_part_size(sash.target, window),
        });
    }

    fn drag_sash(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.sash_drag else {
            return;
        };
        // The button went up where the window did not see it.
        if !event.dragging() {
            self.end_sash_drag(cx);
            return;
        }
        let moved = along(event.position, drag.sash.vertical) - drag.start;
        let grown = match drag.sash.grows_toward {
            GrowDirection::Forward => moved,
            GrowDirection::Back => -moved,
        };
        let size = drag.start_size + grown;
        match drag.sash.target {
            SashTarget::SideBar => match snapped(size, SIDE_BAR_MIN_WIDTH) {
                None => {
                    // The keyboard leaves it for the editor, as with Ctrl+B.
                    if self.explorer.focus_handle(cx).contains_focused(window, cx) {
                        self.focus_editor(window, cx);
                    }
                    self.layout.side_bar_hidden = true;
                }
                Some(width) => {
                    self.layout.side_bar_hidden = false;
                    self.layout.side_bar_width = Some(width);
                    // What the window has room for.
                    let width = self.sash_part_size(SashTarget::SideBar, window);
                    self.layout.side_bar_width = Some(width);
                }
            },
            SashTarget::Panel => {
                let min = if drag.sash.vertical {
                    PANEL_MIN_WIDTH
                } else {
                    PANEL_MIN_HEIGHT
                };
                match snapped(size, min) {
                    None => {
                        self.layout.panel_hidden = true;
                        self.panel_maximized = false;
                    }
                    Some(size) => {
                        self.layout.panel_hidden = false;
                        self.set_panel_size(size, drag.sash.vertical);
                        let size = self.sash_part_size(SashTarget::Panel, window);
                        self.set_panel_size(size, drag.sash.vertical);
                    }
                }
            }
        }
        cx.notify();
    }

    /// The button is up: the size the part was dragged to is kept.
    fn end_sash_drag(&mut self, cx: &mut Context<Self>) {
        if self.sash_drag.take().is_some() {
            self.save_layout();
        }
        cx.notify();
    }

    fn set_panel_size(&mut self, size: f32, beside: bool) {
        if beside {
            self.layout.panel_width = Some(size);
        } else {
            self.layout.panel_height = Some(size);
        }
    }

    /// A double click: the part's default size.
    fn reset_sash(&mut self, target: SashTarget, window: &Window) {
        match target {
            SashTarget::SideBar => {
                self.layout.side_bar_hidden = false;
                self.layout.side_bar_width = Some(SIDE_BAR_RESET_WIDTH);
            }
            SashTarget::Panel => {
                let position = self.layout.panel_position.map_or(
                    self.settings.workbench.panel_default_location,
                    panel_location,
                );
                let height = window.viewport_size().height.as_f32();
                self.set_panel_size(
                    panel_reset_size(position, height),
                    !position.is_horizontal(),
                );
            }
        }
        self.save_layout();
    }

    /// The mouse came onto a sash or left it: after a while on it, it shows.
    fn hover_sash(&mut self, target: SashTarget, hovered: bool, cx: &mut Context<Self>) {
        if !hovered {
            if self.sash_hover == Some(target) {
                self.sash_hover = None;
                cx.notify();
            }
            self.sash_hover_task = None;
            return;
        }
        self.sash_hover_task = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            shell
                .update(cx, |shell, cx| {
                    shell.sash_hover = Some(target);
                    cx.notify();
                })
                .ok();
        }));
    }

    /// The sashes, and while one is dragged a layer over everything that follows the mouse.
    pub fn render_sashes(
        &self,
        sashes: &[Sash],
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements: Vec<AnyElement> = sashes
            .iter()
            .map(|&sash| {
                let dragged = self
                    .sash_drag
                    .is_some_and(|drag| drag.sash.target == sash.target);
                let shown = dragged || self.sash_hover == Some(sash.target);
                self.sash(sash, shown, !shown, colors, cx)
            })
            .collect();
        if let Some(drag) = self.sash_drag {
            elements.push(
                div()
                    .id("sash-drag")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .cursor(cursor(drag.sash.vertical))
                    .on_mouse_move(cx.listener(|shell, event, window, cx| {
                        shell.drag_sash(event, window, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|shell, _, _, cx| shell.end_sash_drag(cx)),
                    )
                    .into_any_element(),
            );
        }
        elements
    }

    fn sash(
        &self,
        sash: Sash,
        shown: bool,
        grip: bool,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = match sash.target {
            SashTarget::SideBar => "sash-side-bar",
            SashTarget::Panel => "sash-panel",
        };
        let bounds = sash.bounds;
        let grips = grip.then(|| {
            let dot = |offset: f32| {
                let (x, y) = if sash.vertical {
                    (
                        (bounds.width - GRIP_SIZE) / 2.0,
                        (bounds.height - GRIP_SIZE) / 2.0 + offset,
                    )
                } else {
                    (
                        (bounds.width - GRIP_SIZE) / 2.0 + offset,
                        (bounds.height - GRIP_SIZE) / 2.0,
                    )
                };
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .size(px(GRIP_SIZE))
                    .rounded_full()
                    .bg(rgba(colors.sash_grip))
            };
            let grip_name: &'static str = match sash.target {
                SashTarget::SideBar => "sash-side-bar-grip",
                SashTarget::Panel => "sash-panel-grip",
            };
            div()
                .debug_selector(move || grip_name.into())
                .absolute()
                .size_full()
                .child(dot(-GRIP_SPACING))
                .child(dot(0.0))
                .child(dot(GRIP_SPACING))
        });
        let target = sash.target;
        div()
            .id(name)
            .debug_selector(move || name.into())
            .absolute()
            .left(px(bounds.x))
            .top(px(bounds.y))
            .w(px(bounds.width))
            .h(px(bounds.height))
            .cursor(cursor(sash.vertical))
            .when(shown, |element| element.bg(rgba(colors.sash_hover)))
            .children(grips)
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover_sash(target, *hovered, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, window, cx| {
                    shell.start_sash_drag(sash, event, window);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }
}

fn cursor(vertical: bool) -> CursorStyle {
    if vertical {
        CursorStyle::ResizeLeftRight
    } else {
        CursorStyle::ResizeUpDown
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, size};
    use state::StateStore;

    use super::*;

    #[test]
    fn below_half_the_least_size_the_part_hides() {
        assert_eq!(snapped(400.0, 170.0), Some(400.0));
        assert_eq!(snapped(100.0, 170.0), Some(170.0));
        assert_eq!(snapped(85.0, 170.0), Some(170.0));
        assert_eq!(snapped(84.0, 170.0), None);
    }

    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    fn width(cx: &mut VisualTestContext, name: &'static str) -> Option<f32> {
        cx.debug_bounds(name)
            .map(|bounds| bounds.size.width.as_f32())
    }

    #[gpui::test]
    fn dragging_the_side_bars_sash_resizes_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        assert_eq!(sash.origin, point(px(348.0), px(35.0)));
        assert_eq!(sash.size.width, px(4.0));
        drag(cx, sash.center(), sash.center() + point(px(100.0), px(0.0)));
        assert_eq!(width(cx, "side-bar"), Some(400.0));
        assert_eq!(cx.debug_bounds("editor-area").unwrap().origin.x, px(452.0));
        let kept = shell.read_with(cx, |shell, _| shell.layout.side_bar_width);
        assert_eq!(kept, Some(400.0));
        // No more than the editor leaves it.
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        drag(cx, sash.center(), point(px(1190.0), px(300.0)));
        assert_eq!(width(cx, "side-bar"), Some(1200.0 - 48.0 - 230.0));
    }

    #[gpui::test]
    fn dragging_the_side_bar_below_half_its_least_width_hides_it(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx);
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        drag(cx, sash.center(), sash.center() - point(px(200.0), px(0.0)));
        assert_eq!(width(cx, "side-bar"), Some(170.0));
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        drag(cx, sash.center(), sash.center() - point(px(100.0), px(0.0)));
        assert_eq!(width(cx, "side-bar"), None);
        // And out again from where it was.
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        assert_eq!(sash.origin.x, px(48.0));
        drag(cx, sash.center(), sash.center() + point(px(250.0), px(0.0)));
        assert_eq!(width(cx, "side-bar"), Some(250.0));
    }

    #[gpui::test]
    fn the_panels_sash_resizes_it_and_a_double_click_resets_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.toggle_panel(window, cx));
        });
        cx.run_until_parked();
        let sash = cx.debug_bounds("sash-panel").unwrap();
        assert_eq!(sash.size.height, px(4.0));
        drag(cx, sash.center(), sash.center() - point(px(0.0), px(100.0)));
        let kept = shell.read_with(cx, |shell, _| shell.layout.panel_height);
        assert_eq!(kept, Some(366.0));
        let sash = cx.debug_bounds("sash-panel").unwrap();
        cx.simulate_event(MouseDownEvent {
            position: sash.center(),
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.run_until_parked();
        let kept = shell.read_with(cx, |shell, _| shell.layout.panel_height);
        assert_eq!(kept, Some(320.0));
    }

    #[gpui::test]
    fn a_drag_ends_when_the_button_is_up_elsewhere(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        cx.simulate_mouse_down(sash.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            sash.center() + point(px(50.0), px(0.0)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();
        assert_eq!(width(cx, "side-bar"), Some(350.0));
        // The button went up outside the window; the mouse comes back with no button down.
        cx.simulate_mouse_move(
            sash.center() + point(px(150.0), px(0.0)),
            None,
            Modifiers::none(),
        );
        cx.run_until_parked();
        assert_eq!(width(cx, "side-bar"), Some(350.0));
        assert!(shell.read_with(cx, |shell, _| shell.sash_drag.is_none()));
        assert!(cx.debug_bounds("sash-drag").is_none());
    }

    #[gpui::test]
    fn a_side_bar_dragged_shut_gives_the_keyboard_to_the_editor(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_explorer(window, cx)));
        cx.run_until_parked();
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        drag(cx, sash.center(), sash.center() - point(px(300.0), px(0.0)));
        assert_eq!(width(cx, "side-bar"), None);
        let in_explorer = cx.update(|window, cx| {
            let explorer = shell.read(cx).explorer.focus_handle(cx);
            explorer.contains_focused(window, cx)
        });
        assert!(!in_explorer);
        let in_shell = cx.update(|window, cx| shell.read(cx).focus.is_focused(window));
        assert!(in_shell);
    }

    #[gpui::test]
    fn a_drag_and_a_reset_are_kept_at_once(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (_shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(
                Arc::new(backend::LocalBackend),
                Some(store.clone()),
                window,
                cx,
            )
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        drag(cx, sash.center(), sash.center() + point(px(100.0), px(0.0)));
        assert_eq!(store.load_layout().unwrap().side_bar_width, Some(400.0));
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        cx.simulate_event(MouseDownEvent {
            position: sash.center(),
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.run_until_parked();
        assert_eq!(
            store.load_layout().unwrap().side_bar_width,
            Some(SIDE_BAR_RESET_WIDTH)
        );
    }

    #[gpui::test]
    fn a_sash_shows_its_grip_until_the_mouse_stays_on_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        let sash = cx.debug_bounds("sash-side-bar").unwrap();
        let grip = cx.debug_bounds("sash-side-bar-grip").unwrap();
        assert_eq!(grip, sash);
        cx.simulate_mouse_move(sash.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("sash-side-bar-grip").is_some());
        cx.executor().advance_clock(HOVER_DELAY);
        cx.run_until_parked();
        let hover = shell.read_with(cx, |shell, _| shell.sash_hover);
        assert_eq!(hover, Some(SashTarget::SideBar));
        assert!(cx.debug_bounds("sash-side-bar-grip").is_none());
    }
}
