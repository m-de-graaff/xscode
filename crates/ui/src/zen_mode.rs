//! Zen mode: VS Code 1.150.0's `toggleZenMode` (`workbench/browser/layout.ts`) and
//! `workbench.zenMode.contribution.ts` (MIT, Copyright (c) Microsoft Corporation). It hides the
//! side bar and the panel, and as the `zenMode.*` settings say the activity bar, the status bar
//! and the line numbers; it can go full screen, center the editors and keep notifications quiet.
//! What it turned on it turns off again, from what it kept when it began.

#[cfg(test)]
mod tests {
    use editor::LineNumbers;
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use settings::ShowTabs;

    use crate::editors::tests::{Setup, close_window, setup, start, start_again};
    use crate::shell::Shell;

    fn shown(cx: &mut VisualTestContext, part: &'static str) -> bool {
        cx.debug_bounds(part).is_some()
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn line_numbers(shell: &Entity<Shell>, cx: &VisualTestContext) -> LineNumbers {
        shell.read_with(cx, |shell, cx| {
            let doc = shell.active_doc().unwrap();
            doc.view.read(cx).editor.options().line_numbers
        })
    }

    fn full_screen(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.is_fullscreen())
    }

    fn quiet(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
        shell.read_with(cx, |shell, cx| {
            shell.notifications.read(cx).do_not_disturb()
        })
    }

    fn centered(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
        shell.read_with(cx, |shell, _| shell.editors_centered())
    }

    fn in_zen_mode(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
        shell.read_with(cx, |shell, cx| shell.key_context(cx).contains("inZenMode"))
    }

    /// The project with `a.txt` open and the panel showing.
    fn window<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        let (shell, cx) = start(cx, setup, &["a.txt"]);
        run(&shell, "workbench.action.togglePanel", cx);
        (shell, cx)
    }

    #[gpui::test]
    fn ctrl_k_z_hides_everything_but_the_editors_and_puts_it_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
            assert!(shown(cx, part), "{part}");
        }
        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);

        cx.simulate_keystrokes("ctrl-k z");
        cx.run_until_parked();
        assert!(in_zen_mode(&shell, cx));
        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
            assert!(!shown(cx, part), "{part}");
        }
        assert!(shown(cx, "tab-bar"));
        assert_eq!(line_numbers(&shell, cx), LineNumbers::Off);
        assert!(full_screen(cx));
        assert!(centered(&shell, cx));
        assert!(quiet(&shell, cx));

        cx.simulate_keystrokes("ctrl-k z");
        cx.run_until_parked();
        assert!(!in_zen_mode(&shell, cx));
        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
            assert!(shown(cx, part), "{part}");
        }
        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
        assert!(!full_screen(cx));
        assert!(!centered(&shell, cx));
        assert!(!quiet(&shell, cx));
    }

    #[gpui::test]
    fn the_settings_say_what_it_does(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        shell.update(cx, |shell, cx| {
            let zen = &mut shell.settings.zen_mode;
            zen.full_screen = false;
            zen.center_layout = false;
            zen.hide_status_bar = false;
            zen.hide_activity_bar = false;
            zen.hide_line_numbers = false;
            zen.silent_notifications = false;
            zen.show_tabs = ShowTabs::None;
            cx.notify();
        });
        run(&shell, "workbench.action.toggleZenMode", cx);
        assert!(!shown(cx, "side-bar") && !shown(cx, "panel"));
        assert!(shown(cx, "activity-bar") && shown(cx, "status-bar"));
        assert!(!shown(cx, "tab-bar"));
        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
        assert!(!full_screen(cx) && !centered(&shell, cx) && !quiet(&shell, cx));
        run(&shell, "workbench.action.toggleZenMode", cx);
        assert!(shown(cx, "tab-bar"));
    }

    #[gpui::test]
    fn what_was_on_before_stays_on(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        run(&shell, "workbench.action.toggleCenteredLayout", cx);
        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
        cx.simulate_keystrokes("f11");
        cx.run_until_parked();
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        run(&shell, "workbench.action.toggleZenMode", cx);
        run(&shell, "workbench.action.toggleZenMode", cx);
        assert!(centered(&shell, cx) && quiet(&shell, cx) && full_screen(cx));
        // The side bar was hidden, the panel was not.
        assert!(!shown(cx, "side-bar"));
        assert!(shown(cx, "panel"));
    }

    #[gpui::test]
    fn escape_twice_leaves_it(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        run(&shell, "workbench.action.toggleZenMode", cx);
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
        assert!(!in_zen_mode(&shell, cx));
        assert!(shown(cx, "side-bar"));
        // Outside it, escape twice does nothing of the kind.
        run(&shell, "workbench.action.exitZenMode", cx);
        assert!(!in_zen_mode(&shell, cx));
    }

    #[gpui::test]
    fn settings_changed_in_it_apply_at_once(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        run(&shell, "workbench.action.toggleZenMode", cx);
        shell.update_in(cx, |shell, window, cx| {
            let mut settings = shell.settings.clone();
            settings.zen_mode.hide_status_bar = false;
            settings.zen_mode.hide_line_numbers = false;
            settings.zen_mode.center_layout = false;
            settings.zen_mode.silent_notifications = false;
            settings.zen_mode.show_tabs = ShowTabs::None;
            shell.set_settings(settings, window, cx);
        });
        cx.run_until_parked();
        assert!(shown(cx, "status-bar"));
        assert!(!shown(cx, "activity-bar"));
        assert!(!shown(cx, "tab-bar"));
        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
        assert!(!centered(&shell, cx));
        assert!(!quiet(&shell, cx));
    }

    #[gpui::test]
    fn leaving_full_screen_leaves_it(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = window(cx, &setup);
        run(&shell, "workbench.action.toggleZenMode", cx);
        cx.simulate_keystrokes("f11");
        cx.run_until_parked();
        assert!(!full_screen(cx));
        assert!(!in_zen_mode(&shell, cx));
        assert!(shown(cx, "side-bar"));
    }

    #[gpui::test]
    fn the_next_window_comes_back_in_it(cx: &mut TestAppContext) {
        let setup = setup();
        {
            let (shell, cx) = window(cx, &setup);
            run(&shell, "workbench.action.toggleZenMode", cx);
            close_window(&shell, cx);
        }
        let (next, cx) = start_again(cx, &setup);
        assert!(in_zen_mode(&next, cx));
        assert!(!shown(cx, "side-bar") && !shown(cx, "status-bar"));
        // Leaving it brings back what it hid.
        run(&next, "workbench.action.toggleZenMode", cx);
        assert!(shown(cx, "side-bar") && shown(cx, "panel"));
    }

    #[gpui::test]
    fn without_restore_the_next_window_is_not_in_it(cx: &mut TestAppContext) {
        let setup = setup();
        std::fs::create_dir_all(setup.user.path().join("User")).unwrap();
        std::fs::write(
            setup.user.path().join("User").join("settings.json"),
            r#"{ "zenMode.restore": false }"#,
        )
        .unwrap();
        {
            let (shell, cx) = window(cx, &setup);
            run(&shell, "workbench.action.toggleZenMode", cx);
            close_window(&shell, cx);
        }
        let (next, cx) = start_again(cx, &setup);
        assert!(!in_zen_mode(&next, cx));
        assert!(shown(cx, "side-bar") && shown(cx, "panel") && shown(cx, "status-bar"));
    }

    #[test]
    fn the_command_palette_has_it_under_view() {
        let entry = crate::command_palette::PALETTE
            .iter()
            .find(|entry| entry.id == "workbench.action.toggleZenMode")
            .unwrap();
        assert_eq!(entry.label(), "View: Toggle Zen Mode");
    }
}
