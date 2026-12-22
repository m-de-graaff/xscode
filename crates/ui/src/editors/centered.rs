//! The centered layout: VS Code 1.150.0's `centeredViewLayout.ts` (MIT, Copyright (c) Microsoft
//! Corporation) around the editor groups, as `layout.ts` `centerMainEditorLayout` turns it on and
//! off. Margins on both sides, at least 60 px, take a share of the width each, or with
//! `workbench.editor.centeredLayoutFixedWidth` leave the editors 900 px; a sash beside each moves
//! both margins, or with Alt only its own.

use gpui::{
    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div,
    prelude::*, px, rgba,
};
use state::CenteredViewState;

use crate::colors::Colors;
use crate::shell::Shell;

/// `createEmptyView`'s `minimumSize`.
pub const MARGIN_MIN: f32 = 60.0;
/// How wide a sash is to the mouse.
const SASH_SIZE: f32 = 4.0;

/// The widths of the left margin, the editors and the right margin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    pub left: f32,
    pub center: f32,
    pub right: f32,
}

impl Split {
    /// `resizeSplitViews`, with the least sizes `SplitView` keeps: 60 px for a margin, the
    /// groups' least width for the editors, which the margins give up first.
    pub fn new(width: f32, state: &CenteredViewState, fixed: bool, center_min: f32) -> Self {
        let (left, right) = if fixed {
            let center = width.min(state.target_width);
            let margin = (width - center) / 2.0;
            (margin.floor(), margin.ceil())
        } else {
            (
                state.left_margin_ratio * width,
                state.right_margin_ratio * width,
            )
        };
        let (mut left, mut right) = (left.max(MARGIN_MIN), right.max(MARGIN_MIN));
        let short = center_min - (width - left - right);
        if short > 0.0 {
            let from_left = (short / 2.0).min(left - MARGIN_MIN);
            let from_right = (short - from_left).min(right - MARGIN_MIN);
            let from_left = (short - from_right).min(left - MARGIN_MIN);
            left -= from_left;
            right -= from_right;
        }
        Split {
            left,
            center: (width - left - right).max(0.0),
            right,
        }
    }

    /// `onSashChange` with `inverseAltBehavior`: without Alt a sash moves both margins, the
    /// editors staying in the middle; with Alt only its own.
    pub fn dragged(self, sash: usize, delta: f32, alt: bool, center_min: f32) -> Self {
        let Split {
            left,
            center,
            right,
        } = self;
        let clamp = |delta: f32, low: f32, high: f32| {
            if low > high {
                0.0
            } else {
                delta.clamp(low, high)
            }
        };
        match (sash, alt) {
            (0, false) => {
                let low = (MARGIN_MIN - left).max(MARGIN_MIN - right);
                let d = clamp(delta, low, (center - center_min) / 2.0);
                Split {
                    left: left + d,
                    center: center - 2.0 * d,
                    right: right + d,
                }
            }
            (_, false) => {
                let high = (left - MARGIN_MIN).min(right - MARGIN_MIN);
                let d = clamp(delta, -(center - center_min) / 2.0, high);
                Split {
                    left: left - d,
                    center: center + 2.0 * d,
                    right: right - d,
                }
            }
            (0, true) => {
                let d = clamp(delta, MARGIN_MIN - left, center - center_min);
                Split {
                    left: left + d,
                    center: center - d,
                    right,
                }
            }
            (_, true) => {
                let d = clamp(delta, center_min - center, right - MARGIN_MIN);
                Split {
                    left,
                    center: center + d,
                    right: right - d,
                }
            }
        }
    }

    /// `updateState`.
    fn state(self) -> CenteredViewState {
        let width = self.left + self.center + self.right;
        CenteredViewState {
            target_width: self.center,
            left_margin_ratio: self.left / width,
            right_margin_ratio: self.right / width,
        }
    }
}

/// A sash of the centered layout being dragged: the split when the drag began, and where the
/// mouse was then.
#[derive(Debug, Clone, Copy)]
pub struct CenteredDrag {
    sash: usize,
    start: f32,
    split: Split,
}

impl Shell {
    /// `workbench.action.toggleCenteredLayout`: kept, and the keyboard goes to the editors.
    pub fn toggle_centered_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layout.editor_centered = !self.layout.editor_centered;
        self.save_layout();
        self.focus_editor(window, cx);
        cx.notify();
    }

    /// The editors are centered: wanted, unless `workbench.editor.centeredLayoutAutoResize`
    /// turns it off for groups side by side that are not maximized.
    pub(crate) fn editors_centered(&self) -> bool {
        let grid = &self.editors.grid;
        let columns = grid.has_more_than_one_column() && grid.maximized().is_none();
        self.layout.editor_centered
            && !(self.settings.editors.centered_layout_auto_resize && columns)
    }

    fn centered_state(&self) -> CenteredViewState {
        self.layout.centered_view.unwrap_or_default()
    }

    /// The margins and the editors across an editor area this wide.
    pub(crate) fn centered_split(&self, width: f32) -> Split {
        let fixed = self.settings.editors.centered_layout_fixed_width;
        let center_min = self.editors.grid.minimum_width();
        Split::new(width, &self.centered_state(), fixed, center_min)
    }

    /// Keeps the sizes, none while they are VS Code's (`isDefault`).
    fn set_centered_state(&mut self, state: CenteredViewState) {
        let default = CenteredViewState::default();
        let is_default = if self.settings.editors.centered_layout_fixed_width {
            state.target_width == default.target_width
        } else {
            state.left_margin_ratio == default.left_margin_ratio
                && state.right_margin_ratio == default.right_margin_ratio
        };
        self.layout.centered_view = (!is_default).then_some(state);
        self.save_layout();
    }

    /// A move of the mouse while a sash of the centered layout is dragged.
    pub(crate) fn centered_drag_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.editors.centered_drag else {
            return;
        };
        // The button went up where the editor area did not see it.
        if !event.dragging() {
            self.centered_drag_ended();
            return;
        }
        let center_min = self.editors.grid.minimum_width();
        let delta = f32::from(event.position.x) - drag.start;
        let split = drag
            .split
            .dragged(drag.sash, delta, event.modifiers.alt, center_min);
        // `onDidSashChange` keeps the state as the sash moves.
        self.layout.centered_view = Some(split.state());
        cx.notify();
    }

    /// The drag ended: the sizes are kept.
    pub(crate) fn centered_drag_ended(&mut self) {
        if self.editors.centered_drag.take().is_some()
            && let Some(state) = self.layout.centered_view
        {
            self.set_centered_state(state);
        }
    }

    /// The margins, the lines beside the editors, and the sashes on them.
    pub(crate) fn render_centered(
        &mut self,
        split: Split,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let margin = |name: &'static str, left: f32, width: f32| {
            div()
                .debug_selector(move || name.to_owned())
                .absolute()
                .left(px(left))
                .top_0()
                .w(px(width))
                .h_full()
                .bg(rgba(colors.editor_pane_bg))
                .into_any_element()
        };
        // `separator-border`: a line on the left of each view but the first.
        let line = |left: f32| {
            div()
                .absolute()
                .left(px(left))
                .top_0()
                .w(px(1.0))
                .h_full()
                .bg(rgba(colors.editor_group_border))
                .into_any_element()
        };
        let right_edge = split.left + split.center;
        let mut elements = vec![
            margin("editor-centered-margin-left", 0.0, split.left),
            margin("editor-centered-margin-right", right_edge, split.right),
            line(split.left),
            line(right_edge),
        ];
        let hover = colors.sash_hover;
        for (sash, at) in [(0, split.left), (1, right_edge)] {
            let sash_div = div()
                .id(("editor-centered-sash", sash))
                .debug_selector(move || format!("editor-centered-sash-{sash}"))
                .absolute()
                .left(px(at - SASH_SIZE / 2.0))
                .top_0()
                .w(px(SASH_SIZE))
                .h_full()
                .cursor(CursorStyle::ResizeLeftRight)
                .hover(move |style| style.bg(rgba(hover)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        // `onDidSashReset`: VS Code's sizes again.
                        if event.click_count == 2 {
                            shell.editors.centered_drag = None;
                            shell.set_centered_state(CenteredViewState::default());
                            cx.notify();
                            return;
                        }
                        shell.editors.centered_drag = Some(CenteredDrag {
                            sash,
                            start: event.position.x.into(),
                            split,
                        });
                    }),
                );
            elements.push(sash_div.into_any_element());
        }
        elements
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{
        Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point,
        px, size,
    };

    use crate::editors::tests::{setup, start};
    use crate::keymap;
    use crate::shell::Shell;

    fn bounds(cx: &mut VisualTestContext, name: &str) -> Bounds<Pixels> {
        let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} is not drawn"))
    }

    fn group(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
        let id = shell.read_with(cx, |shell, _| shell.editors.active_group);
        bounds(cx, &format!("editor-group-{id}"))
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    #[track_caller]
    fn near(a: Pixels, b: f32) {
        let a: f32 = a.into();
        assert!((a - b).abs() < 1.0, "{a} is not {b}");
    }

    fn drag(cx: &mut VisualTestContext, sash: &str, by: f32, modifiers: Modifiers) {
        let at = bounds(cx, sash).center();
        cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
        let to = point(at.x + px(by), at.y);
        cx.simulate_mouse_move(to, Some(MouseButton::Left), modifiers);
        cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn toggle_centered_layout_puts_margins_beside_the_editors(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        let area = bounds(cx, "editor-area");
        assert_eq!(group(&shell, cx), area);
        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());

        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        let width: f32 = area.size.width.into();
        let margin = 0.1909 * width;
        let left = bounds(cx, "editor-centered-margin-left");
        let right = bounds(cx, "editor-centered-margin-right");
        near(left.size.width, margin);
        near(right.size.width, margin);
        let editors = group(&shell, cx);
        near(editors.origin.x - area.origin.x, margin);
        near(editors.size.width, width - 2.0 * margin);
        assert_eq!(editors.size.height, area.size.height);
        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
        assert!(context.contains("isCenteredLayout"), "{context:?}");

        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        assert_eq!(group(&shell, cx), area);
        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());
    }

    #[gpui::test]
    fn two_columns_are_not_centered_while_it_resizes_itself(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        let area = bounds(cx, "editor-area");
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        run(&shell, "workbench.action.splitEditor", cx);
        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());
        // Still wanted: one group again is centered again.
        run(&shell, "workbench.action.joinAllGroups", cx);
        assert!(cx.debug_bounds("editor-centered-margin-left").is_some());
        // Without auto resize, two columns are centered too.
        shell.update(cx, |shell, cx| {
            shell.settings.editors.centered_layout_auto_resize = false;
            cx.notify();
        });
        run(&shell, "workbench.action.splitEditor", cx);
        let left = bounds(cx, "editor-centered-margin-left");
        near(left.size.width, 0.1909 * f32::from(area.size.width));
    }

    #[gpui::test]
    fn a_fixed_width_leaves_the_editors_900_wide(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        // Room for 900 px and both margins.
        cx.simulate_resize(size(px(1600.0), px(800.0)));
        shell.update(cx, |shell, cx| {
            shell.settings.editors.centered_layout_fixed_width = true;
            cx.notify();
        });
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        let area = bounds(cx, "editor-area");
        let editors = group(&shell, cx);
        assert_eq!(editors.size.width, px(900.0));
        let margin = (f32::from(area.size.width) - 900.0) / 2.0;
        near(editors.origin.x - area.origin.x, margin.floor());
    }

    #[gpui::test]
    fn a_sash_moves_both_margins_and_with_alt_only_its_own(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        let before = group(&shell, cx);
        let right_before = bounds(cx, "editor-centered-margin-right");
        drag(cx, "editor-centered-sash-0", 50.0, Modifiers::none());
        let after = group(&shell, cx);
        near(after.origin.x - before.origin.x, 50.0);
        near(after.size.width, f32::from(before.size.width) - 100.0);
        let right = bounds(cx, "editor-centered-margin-right");
        near(right.size.width, f32::from(right_before.size.width) + 50.0);

        // With Alt, the right sash moves only the right margin.
        drag(cx, "editor-centered-sash-1", 30.0, Modifiers::alt());
        let alt = group(&shell, cx);
        assert_eq!(alt.origin.x, after.origin.x);
        near(alt.size.width, f32::from(after.size.width) + 30.0);

        // A margin is at least 60 px.
        drag(cx, "editor-centered-sash-0", -200.0, Modifiers::alt());
        near(bounds(cx, "editor-centered-margin-left").size.width, 60.0);
    }

    #[gpui::test]
    fn a_drag_ends_when_the_button_goes_up_outside_the_editors(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        let at = bounds(cx, "editor-centered-sash-0").center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        let to = point(at.x + px(50.0), at.y);
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        let dragged = group(&shell, cx);
        // The editor area did not see the button go up: the mouse comes back without it.
        let back = point(at.x + px(100.0), at.y);
        cx.simulate_mouse_move(back, None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(group(&shell, cx), dragged);
        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
        assert_eq!(group(&shell, cx), dragged);
    }

    #[gpui::test]
    fn a_double_click_on_a_sash_puts_the_margins_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, &["a.txt"]);
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        let before = group(&shell, cx);
        drag(cx, "editor-centered-sash-0", 50.0, Modifiers::none());
        let at = bounds(cx, "editor-centered-sash-0").center();
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(group(&shell, cx), before);
        let kept = shell.read_with(cx, |shell, _| shell.layout.centered_view);
        assert_eq!(kept, None);
    }

    #[gpui::test]
    fn the_layout_and_its_margins_are_kept_for_the_next_window(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, window_cx) = start(cx, &setup, &["a.txt"]);
        run(&shell, "workbench.action.toggleCenteredLayout", window_cx);
        drag(window_cx, "editor-centered-sash-0", 50.0, Modifiers::none());
        let before = group(&shell, window_cx);
        let store = shell.read_with(window_cx, |shell, _| shell.store.clone());

        cx.update(keymap::install);
        let (next, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), store, window, cx);
            shell.show_text("", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        let editors = group(&next, cx);
        assert_eq!(editors.size.width, before.size.width);
    }

    #[test]
    fn the_command_palette_has_it_under_view() {
        let entry = crate::command_palette::PALETTE
            .iter()
            .find(|entry| entry.id == "workbench.action.toggleCenteredLayout")
            .unwrap();
        assert_eq!(entry.label(), "View: Toggle Centered Layout");
    }
}
