//! Showing, hiding and moving the parts of the window, as VS Code 1.150.0's
//! `workbench/browser/actions/layoutActions.ts` and `parts/panel/panelActions.ts` do. What is
//! shown and how big is kept in the state store; where the side bar is, and whether the activity
//! bar and status bar are shown, are settings, as in VS Code.

use gpui::{Context, Focusable, Window};
use settings::{ActivityBarLocation, OpensMaximized, SideBarLocation, Value};
use state::{PanelPosition, SideBarView};

use crate::shell::Shell;

impl Shell {
    /// `workbench.action.toggleSidebarVisibility`.
    pub fn toggle_side_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layout.side_bar_hidden {
            self.focus_side_bar(window, cx);
        } else {
            // The keyboard leaves it for the editor, as in VS Code.
            let explorer = self.explorer.focus_handle(cx);
            let search = self.search_view.focus_handle(cx);
            if explorer.contains_focused(window, cx) || search.contains_focused(window, cx) {
                self.focus_editor(window, cx);
            }
            self.layout.side_bar_hidden = true;
            self.save_layout();
            cx.notify();
        }
    }

    /// Puts the keyboard in the open editor, or in the window when there is none.
    pub(crate) fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.active_view() {
            Some(view) => view.read(cx).focus.clone(),
            None => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    /// `workbench.view.explorer`: shows the explorer in the side bar and puts the keyboard in it.
    pub fn show_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_side_bar_view(SideBarView::Explorer, cx);
        let focus = self.explorer.focus_handle(cx);
        window.focus(&focus, cx);
    }

    /// `workbench.action.focusSideBar`: shows the side bar with the view it had, and puts the
    /// keyboard in it.
    pub fn focus_side_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.layout.side_bar_view {
            SideBarView::Explorer => self.show_explorer(window, cx),
            SideBarView::Search => self.show_search(window, cx),
        }
    }

    /// Shows the side bar with `view` in it.
    pub(crate) fn show_side_bar_view(&mut self, view: SideBarView, cx: &mut Context<Self>) {
        self.layout.side_bar_hidden = false;
        self.layout.side_bar_view = view;
        self.save_layout();
        cx.notify();
    }

    /// A click on the Explorer item: hides the side bar while it shows the explorer.
    pub fn click_explorer_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Explorer {
            self.toggle_side_bar(window, cx);
        } else {
            self.show_explorer(window, cx);
        }
    }

    /// `workbench.action.togglePanel`.
    pub fn toggle_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.layout.panel_hidden {
            self.show_panel(cx);
        } else {
            self.hide_panel(cx);
        }
    }

    /// `workbench.action.closePanel`.
    pub fn close_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.hide_panel(cx);
    }

    /// `workbench.action.toggleMaximizedPanel`: shows the panel maximized when it is hidden.
    pub fn toggle_maximized_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let maximized = self.layout.panel_hidden || !self.panel_maximized;
        self.layout.panel_hidden = false;
        self.panel_maximized = maximized;
        self.layout.panel_was_last_maximized = maximized;
        self.save_layout();
        cx.notify();
    }

    /// Shows the panel, maximized as `workbench.panel.opensMaximized` says.
    pub(crate) fn show_panel(&mut self, cx: &mut Context<Self>) {
        self.layout.panel_hidden = false;
        self.panel_maximized = match self.settings.workbench.panel_opens_maximized {
            OpensMaximized::Always => true,
            OpensMaximized::Never => false,
            OpensMaximized::Preserve => self.layout.panel_was_last_maximized,
        };
        self.save_layout();
        cx.notify();
    }

    pub(crate) fn hide_panel(&mut self, cx: &mut Context<Self>) {
        if !self.layout.panel_hidden {
            self.layout.panel_was_last_maximized = self.panel_maximized;
        }
        self.layout.panel_hidden = true;
        self.panel_maximized = false;
        self.save_layout();
        cx.notify();
    }

    /// `workbench.action.positionPanelLeft` and the others: moves the panel and shows it.
    fn position_panel(&mut self, position: PanelPosition, cx: &mut Context<Self>) {
        self.layout.panel_position = Some(position);
        if self.layout.panel_hidden {
            self.show_panel(cx);
        }
        self.save_layout();
        cx.notify();
    }

    pub fn position_panel_left(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.position_panel(PanelPosition::Left, cx);
    }

    pub fn position_panel_right(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.position_panel(PanelPosition::Right, cx);
    }

    pub fn position_panel_bottom(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.position_panel(PanelPosition::Bottom, cx);
    }

    pub fn position_panel_top(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.position_panel(PanelPosition::Top, cx);
    }

    /// `workbench.action.toggleSidebarPosition`: writes `workbench.sideBar.location`.
    pub fn toggle_side_bar_position(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let other = match self.settings.workbench.side_bar_location {
            SideBarLocation::Left => SideBarLocation::Right,
            SideBarLocation::Right => SideBarLocation::Left,
        };
        let value = Value::String(other.as_str().into());
        self.set_user_setting("workbench.sideBar.location", value, window, cx);
    }

    /// `workbench.action.toggleStatusbarVisibility`: writes `workbench.statusBar.visible`.
    pub fn toggle_status_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = !self.settings.workbench.status_bar_visible;
        self.set_user_setting(
            "workbench.statusBar.visible",
            Value::Bool(visible),
            window,
            cx,
        );
    }

    /// `workbench.action.toggleActivityBarVisibility`: writes `workbench.activityBar.location`,
    /// `hidden`, or back to `default`.
    pub fn toggle_activity_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let location =
            if self.settings.workbench.activity_bar_location == ActivityBarLocation::Hidden {
                ActivityBarLocation::Default
            } else {
                ActivityBarLocation::Hidden
            };
        let value = Value::String(location.as_str().into());
        self.set_user_setting("workbench.activityBar.location", value, window, cx);
    }

    /// Keeps what is shown and how big for the next start: after every change, as the app may
    /// not get to save it on the way out.
    pub fn save_layout(&self) {
        if let Some(store) = &self.store
            && let Err(err) = store.save_layout(&self.layout)
        {
            eprintln!("could not save the layout: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
    use state::StateStore;

    use super::*;
    use crate::keymap;

    fn start(
        cx: &mut TestAppContext,
        store: Option<Rc<StateStore>>,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn x(name: &'static str, cx: &mut VisualTestContext) -> Option<f32> {
        cx.debug_bounds(name).map(|bounds| bounds.origin.x.as_f32())
    }

    #[gpui::test]
    fn ctrl_b_hides_and_shows_the_side_bar(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert_eq!(x("side-bar", cx), None);
        // The editor moves next to the activity bar.
        assert_eq!(x("editor-area", cx), Some(48.0));
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert_eq!(x("side-bar", cx), Some(48.0));
    }

    #[gpui::test]
    fn ctrl_j_shows_and_hides_the_panel(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        assert_eq!(x("panel", cx), None);
        cx.simulate_keystrokes("ctrl-j");
        cx.run_until_parked();
        assert_eq!(x("panel", cx), Some(348.0));
        run(&shell, "workbench.action.closePanel", cx);
        assert_eq!(x("panel", cx), None);
    }

    #[gpui::test]
    fn a_maximized_panel_opens_maximized_again(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.toggleMaximizedPanel", cx);
        assert_eq!(cx.debug_bounds("editor-area"), None);
        let panel = cx.debug_bounds("panel").unwrap();
        assert_eq!(panel.size.height, px(743.0));
        // `workbench.panel.opensMaximized` is `preserve` by default.
        run(&shell, "workbench.action.togglePanel", cx);
        run(&shell, "workbench.action.togglePanel", cx);
        assert_eq!(cx.debug_bounds("editor-area"), None);
        run(&shell, "workbench.action.toggleMaximizedPanel", cx);
        assert!(cx.debug_bounds("editor-area").is_some());
        run(&shell, "workbench.action.togglePanel", cx);
        run(&shell, "workbench.action.togglePanel", cx);
        assert!(cx.debug_bounds("editor-area").is_some());
    }

    #[gpui::test]
    fn the_panel_moves_beside_the_editor(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.positionPanelRight", cx);
        let panel = cx.debug_bounds("panel").unwrap();
        let editor = cx.debug_bounds("editor-area").unwrap();
        assert_eq!(panel.origin.x, editor.origin.x + editor.size.width);
        assert_eq!(panel.size.height, px(743.0));
        run(&shell, "workbench.action.positionPanelLeft", cx);
        let panel = cx.debug_bounds("panel").unwrap();
        assert_eq!(panel.origin.x, px(348.0));
        run(&shell, "workbench.action.positionPanelTop", cx);
        let panel = cx.debug_bounds("panel").unwrap();
        assert_eq!(panel.origin.y, px(35.0));
    }

    #[gpui::test]
    fn the_explorer_item_hides_and_shows_the_side_bar(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        click("activity-explorer", cx);
        assert_eq!(x("side-bar", cx), None);
        click("activity-explorer", cx);
        assert_eq!(x("side-bar", cx), Some(48.0));
    }

    #[gpui::test]
    fn the_panels_buttons_maximize_and_hide_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.togglePanel", cx);
        click("panel-maximize", cx);
        assert_eq!(cx.debug_bounds("editor-area"), None);
        click("panel-maximize", cx);
        assert!(cx.debug_bounds("editor-area").is_some());
        click("panel-close", cx);
        assert_eq!(cx.debug_bounds("panel"), None);
    }

    #[gpui::test]
    fn the_title_bars_controls_toggle_the_side_bar_and_the_panel(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        // Left of the caption buttons: 22 px each, 4 px apart and 4 px from the buttons.
        let panel_toggle = cx.debug_bounds("layout-toggle-panel").unwrap();
        assert_eq!(
            panel_toggle.origin.x + panel_toggle.size.width,
            px(1062.0 - 4.0)
        );
        assert_eq!(panel_toggle.size, size(px(22.0), px(22.0)));
        click("layout-toggle-side-bar", cx);
        assert_eq!(x("side-bar", cx), None);
        click("layout-toggle-panel", cx);
        assert!(x("panel", cx).is_some());
    }

    #[gpui::test]
    fn ctrl_shift_e_shows_the_explorer_and_never_hides_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        cx.simulate_keystrokes("ctrl-shift-e");
        cx.run_until_parked();
        assert_eq!(x("side-bar", cx), Some(48.0));
        let focused = cx.update(|window, cx| {
            let explorer = shell.read(cx).explorer.focus_handle(cx);
            explorer.is_focused(window)
        });
        assert!(focused);
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        cx.simulate_keystrokes("ctrl-0");
        cx.run_until_parked();
        assert_eq!(x("side-bar", cx), Some(48.0));
    }

    #[gpui::test]
    fn the_layout_survives_a_restart(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, window) = start(cx, Some(store.clone()));
        run(&shell, "workbench.action.toggleSidebarVisibility", window);
        run(&shell, "workbench.action.toggleMaximizedPanel", window);
        window.update(|_, cx| shell.read(cx).save_layout());
        let layout = store.load_layout().unwrap();
        assert!(layout.side_bar_hidden);
        assert!(!layout.panel_hidden);
        assert!(layout.panel_was_last_maximized);
        // A new window shows them so.
        let (_shell, cx) = start(cx, Some(store));
        assert_eq!(x("side-bar", cx), None);
        assert_eq!(cx.debug_bounds("editor-area"), None);
        assert!(cx.debug_bounds("panel").is_some());
    }

    #[gpui::test]
    fn every_change_is_kept_at_once(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, cx) = start(cx, Some(store.clone()));
        // Nothing saves it on the way out: the app may be killed.
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        assert!(store.load_layout().unwrap().side_bar_hidden);
        run(&shell, "workbench.action.togglePanel", cx);
        assert!(!store.load_layout().unwrap().panel_hidden);
        run(&shell, "workbench.action.positionPanelRight", cx);
        assert_eq!(
            store.load_layout().unwrap().panel_position,
            Some(PanelPosition::Right)
        );
        run(&shell, "workbench.action.toggleMaximizedPanel", cx);
        assert!(store.load_layout().unwrap().panel_was_last_maximized);
        run(&shell, "workbench.action.closePanel", cx);
        assert!(store.load_layout().unwrap().panel_hidden);
        run(&shell, "workbench.view.explorer", cx);
        assert!(!store.load_layout().unwrap().side_bar_hidden);
    }

    #[gpui::test]
    fn the_layout_settings_are_written(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_owned();
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
            shell.use_files_in(&folder, window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        run(&shell, "workbench.action.toggleSidebarPosition", cx);
        run(&shell, "workbench.action.toggleStatusbarVisibility", cx);
        run(&shell, "workbench.action.toggleActivityBarVisibility", cx);
        let written = fs::read_to_string(dir.path().join("User").join("settings.json")).unwrap();
        for line in [
            "\"workbench.sideBar.location\": \"right\"",
            "\"workbench.statusBar.visible\": false",
            "\"workbench.activityBar.location\": \"hidden\"",
        ] {
            assert!(written.contains(line), "{written}");
        }
        // The side bar on the right, no activity bar, no status bar.
        assert_eq!(x("editor-area", cx), Some(0.0));
        assert_eq!(cx.debug_bounds("activity-bar"), None);
        assert_eq!(cx.debug_bounds("status-bar"), None);
        let side_bar = cx.debug_bounds("side-bar").unwrap();
        assert_eq!(side_bar.origin.x + side_bar.size.width, px(1200.0));
        run(&shell, "workbench.action.toggleActivityBarVisibility", cx);
        let written = fs::read_to_string(dir.path().join("User").join("settings.json")).unwrap();
        assert!(written.contains("\"workbench.activityBar.location\": \"default\""));
    }
}
