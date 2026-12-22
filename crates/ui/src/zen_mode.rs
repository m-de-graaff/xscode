//! Zen mode: VS Code 1.150.0's `toggleZenMode` (`workbench/browser/layout.ts`) and
//! `workbench.zenMode.contribution.ts` (MIT, Copyright (c) Microsoft Corporation). It hides the
//! side bar and the panel, and as the `zenMode.*` settings say the activity bar, the status bar
//! and the line numbers; it can go full screen, center the editors and keep notifications quiet.
//! What it turned on it turns off again, from what it kept when it began.

use editor::{EditorOptions, LineNumbers};
use gpui::{Context, Focusable, Window};
use settings::{EditorPartOptions, Settings, ZenModeOptions};

use crate::files::Document;
use crate::shell::Shell;

/// The editor's options as the settings give them, without line numbers in zen mode with
/// `zenMode.hideLineNumbers`.
pub fn editor_options(settings: &Settings, zen_mode: bool) -> EditorOptions {
    let mut options = settings.editor.clone();
    if zen_mode && settings.zen_mode.hide_line_numbers {
        options.line_numbers = LineNumbers::Off;
    }
    options
}

impl Shell {
    pub(crate) fn in_zen_mode(&self) -> bool {
        self.layout.zen_mode_active
    }

    /// `workbench.action.toggleZenMode`.
    pub fn toggle_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_zen(false, window, cx);
    }

    /// `workbench.action.exitZenMode`: Escape twice.
    pub fn exit_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_zen_mode() {
            self.toggle_zen(false, window, cx);
        }
    }

    /// `restoreParts`: a window that was closed in zen mode comes back in it with
    /// `zenMode.restore`, and otherwise leaves it as it starts.
    pub(crate) fn restore_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_zen_mode() {
            self.layout.zen_mode_active = !self.settings.zen_mode.restore;
            self.toggle_zen(true, window, cx);
        }
        self.opens_full_screen = false;
        self.zen_mode_restored = true;
    }

    /// `toggleZenMode`. `restoring` keeps what was kept when it began.
    fn toggle_zen(&mut self, restoring: bool, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.settings.zen_mode;
        self.layout.zen_mode_active = !self.layout.zen_mode_active;
        let side_bar_focused = {
            let explorer = self.explorer.focus_handle(cx);
            let search = self.search_view.focus_handle(cx);
            explorer.contains_focused(window, cx) || search.contains_focused(window, cx)
        };
        let full_screen = window.is_fullscreen() || self.opens_full_screen;
        let toggle_full_screen;
        if self.layout.zen_mode_active {
            toggle_full_screen = !full_screen && config.full_screen;
            if !restoring {
                let quiet = self.notifications.read(cx).do_not_disturb();
                let info = &mut self.layout.zen_mode_exit_info;
                info.transitioned_to_full_screen = toggle_full_screen;
                info.transitioned_to_centered_editor_layout =
                    !self.layout.editor_centered && config.center_layout;
                info.handle_notifications_do_not_disturb_mode = !quiet;
                info.was_visible.side_bar = !self.layout.side_bar_hidden;
                info.was_visible.panel = !self.layout.panel_hidden;
            }
            self.hide_panel(cx);
            self.layout.side_bar_hidden = true;
            let info = self.layout.zen_mode_exit_info;
            if config.silent_notifications && info.handle_notifications_do_not_disturb_mode {
                self.set_do_not_disturb(true, cx);
            }
            if config.center_layout {
                self.layout.editor_centered = true;
            }
        } else {
            let info = self.layout.zen_mode_exit_info;
            if info.was_visible.panel {
                self.show_panel(cx);
            }
            if info.was_visible.side_bar {
                self.layout.side_bar_hidden = false;
            }
            if info.transitioned_to_centered_editor_layout {
                self.layout.editor_centered = false;
            }
            if info.handle_notifications_do_not_disturb_mode {
                self.set_do_not_disturb(false, cx);
            }
            toggle_full_screen = info.transitioned_to_full_screen && full_screen;
        }
        self.apply_editor_options(cx);
        self.save_layout();
        if toggle_full_screen {
            window.toggle_fullscreen();
        }
        // The keyboard stays where it was if that still shows, and otherwise goes to the editor.
        if side_bar_focused && self.layout.side_bar_hidden {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// The editors take the options again, as zen mode or its settings changed.
    fn apply_editor_options(&mut self, cx: &mut Context<Self>) {
        let options = editor_options(&self.settings, self.in_zen_mode());
        for view in self.documents.iter().flat_map(Document::views) {
            let options = options.clone();
            view.update(cx, |view, cx| view.set_options(options, cx));
        }
    }

    /// The tab bar's options: `zenMode.showTabs` in zen mode.
    pub(crate) fn tab_options(&self) -> EditorPartOptions {
        let mut options = self.settings.editors;
        if self.in_zen_mode() {
            options.show_tabs = self.settings.zen_mode.show_tabs;
        }
        options
    }

    /// The activity bar shows, unless zen mode hides it.
    pub(crate) fn zen_hides_activity_bar(&self) -> bool {
        self.in_zen_mode() && self.settings.zen_mode.hide_activity_bar
    }

    /// The status bar shows, unless zen mode hides it.
    pub(crate) fn zen_hides_status_bar(&self) -> bool {
        self.in_zen_mode() && self.settings.zen_mode.hide_status_bar
    }

    /// Zen mode's settings changed while in it: what is not drawn from them afresh follows them.
    pub(crate) fn zen_settings_changed(&mut self, before: ZenModeOptions, cx: &mut Context<Self>) {
        if !self.in_zen_mode() || !self.zen_mode_restored {
            return;
        }
        let config = self.settings.zen_mode;
        if config.center_layout != before.center_layout {
            self.layout.editor_centered = config.center_layout;
            self.save_layout();
        }
        let info = self.layout.zen_mode_exit_info;
        if config.silent_notifications != before.silent_notifications
            && info.handle_notifications_do_not_disturb_mode
        {
            self.set_do_not_disturb(config.silent_notifications, cx);
        }
    }

    /// The window left full screen: zen mode, which went full screen, ends with it.
    pub(crate) fn full_screen_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_zen_mode() && self.layout.zen_mode_exit_info.transitioned_to_full_screen {
            cx.defer_in(window, |shell, window, cx| {
                shell.toggle_zen_mode(window, cx)
            });
        }
    }
}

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

    /// The next window as Windows opens it: full screen, but not yet when it is built.
    fn start_full_screen<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(|_| {});
        let user = setup.user.path().to_owned();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let store = std::rc::Rc::new(state::StateStore::open(&user).unwrap());
            let backend = std::sync::Arc::new(backend::LocalBackend);
            let mut shell = Shell::new(backend, Some(store), window, cx);
            shell.opens_full_screen = true;
            shell.use_files_in(&user, window, cx);
            shell.start_up(None, None, window, cx);
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn user_settings(setup: &Setup, text: &str) {
        let user = setup.user.path().join("User");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("settings.json"), text).unwrap();
    }

    #[gpui::test]
    fn a_window_that_opens_full_screen_is_not_toggled_out_of_it(cx: &mut TestAppContext) {
        let setup = setup();
        {
            let (shell, cx) = window(cx, &setup);
            run(&shell, "workbench.action.toggleZenMode", cx);
            close_window(&shell, cx);
        }
        let (next, cx) = start_full_screen(cx, &setup);
        assert!(in_zen_mode(&next, cx));
        // No toggle: the one that opens the window full screen is the only one.
        assert!(!full_screen(cx));
    }

    #[gpui::test]
    fn without_restore_a_window_that_opens_full_screen_leaves_it(cx: &mut TestAppContext) {
        let setup = setup();
        user_settings(&setup, r#"{ "zenMode.restore": false }"#);
        {
            let (shell, cx) = window(cx, &setup);
            run(&shell, "workbench.action.toggleZenMode", cx);
            close_window(&shell, cx);
        }
        let (next, cx) = start_full_screen(cx, &setup);
        assert!(!in_zen_mode(&next, cx));
        // One toggle, which undoes the one that opens the window full screen.
        assert!(full_screen(cx));
    }

    #[gpui::test]
    fn the_next_window_keeps_what_the_user_turned_on(cx: &mut TestAppContext) {
        let setup = setup();
        user_settings(
            &setup,
            r#"{ "zenMode.centerLayout": false, "zenMode.silentNotifications": false }"#,
        );
        {
            let (shell, cx) = window(cx, &setup);
            run(&shell, "workbench.action.toggleCenteredLayout", cx);
            run(&shell, "workbench.action.toggleZenMode", cx);
            run(&shell, "notifications.toggleDoNotDisturbMode", cx);
            assert!(centered(&shell, cx) && quiet(&shell, cx));
            close_window(&shell, cx);
        }
        let (next, cx) = start_again(cx, &setup);
        assert!(in_zen_mode(&next, cx));
        assert!(centered(&next, cx), "centered");
        assert!(quiet(&next, cx), "quiet");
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
