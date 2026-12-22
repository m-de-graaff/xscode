//! Full screen: VS Code 1.150.0's `workbench.action.toggleFullScreen` (`windowActions.ts`, MIT,
//! Copyright (c) Microsoft Corporation). The title bar stays, as it has the layout controls, but
//! without the window's buttons, as `titlebarpart.css` hides them in `.fullscreen`.

use gpui::{Context, Window};

use crate::shell::Shell;

impl Shell {
    /// `workbench.action.toggleFullScreen`.
    pub fn toggle_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.toggle_fullscreen();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use crate::keymap;
    use crate::shell::Shell;

    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
            shell.show_text("", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn full_screen(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.is_fullscreen())
    }

    #[gpui::test]
    fn f11_turns_full_screen_on_and_off(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx);
        assert!(!full_screen(cx));
        assert!(cx.debug_bounds("caption-close").is_some());
        cx.simulate_keystrokes("f11");
        cx.run_until_parked();
        assert!(full_screen(cx));
        // The title bar stays, without the window's buttons.
        assert!(cx.debug_bounds("title-bar").is_some());
        for button in ["caption-min", "caption-max", "caption-close"] {
            assert!(cx.debug_bounds(button).is_none(), "{button}");
        }
        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
        assert!(context.contains("isFullscreen"), "{context:?}");

        cx.simulate_keystrokes("f11");
        cx.run_until_parked();
        assert!(!full_screen(cx));
        assert!(cx.debug_bounds("caption-close").is_some());
        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
        assert!(!context.contains("isFullscreen"), "{context:?}");
    }

    #[test]
    fn the_command_palette_has_it_under_view() {
        let entry = crate::command_palette::PALETTE
            .iter()
            .find(|entry| entry.id == "workbench.action.toggleFullScreen")
            .unwrap();
        assert_eq!(entry.label(), "View: Toggle Full Screen");
    }
}
