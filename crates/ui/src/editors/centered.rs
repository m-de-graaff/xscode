//! The centered layout: VS Code 1.150.0's `centeredViewLayout.ts` (MIT, Copyright (c) Microsoft
//! Corporation) around the editor groups, as `layout.ts` `centerMainEditorLayout` turns it on and
//! off. Margins on both sides, at least 60 px, take a share of the width each, or with
//! `workbench.editor.centeredLayoutFixedWidth` leave the editors 900 px; a sash beside each moves
//! both margins, or with Alt only its own.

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
