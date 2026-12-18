//! The main window's root view: the workbench regions. Only the editor area has content so far.
//! `files.rs` opens and saves what is in it.

use std::rc::Rc;
use std::sync::Arc;

use backend::Backend;
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Task, Window, div,
    prelude::*, px, rgba,
};
use settings::Settings;
use state::{Backups, StateStore};

use crate::active_theme;
use crate::explorer::{Explorer, OpenFile};
use crate::files::Document;
use crate::keymap::{self, RunCommand};
use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
use crate::tab_bar::{self, TabInfo};
use crate::user_files::UserFiles;
use crate::{WINDOW_TITLE, window_state};

/// The commands that work in the open editor with the keyboard anywhere in the window: the ones
/// whose keys have `editorIsOpen` in their when-clause.
const OPEN_EDITOR_COMMANDS: &[&str] = &[
    "actions.find",
    "editor.action.startFindReplaceAction",
    "editor.action.toggleWordWrap",
];

pub struct Shell {
    pub backend: Arc<dyn Backend>,
    pub settings: Settings,
    /// Where the settings come from. `None` without a user data folder: they are the defaults then.
    pub user_files: Option<UserFiles>,
    /// Where the placement of the window is kept.
    pub store: Option<Rc<StateStore>>,
    /// `None` when no file is open.
    pub document: Option<Document>,
    pub title: SharedString,
    /// The work that was started last. It waits for what was started before it.
    pub last_work: Option<Task<()>>,
    /// How much work has not finished.
    pub running: usize,
    /// The question whether the window may close was asked, or waits for other work.
    pub closing: bool,
    /// The window closes: what is unsaved was saved, backed up or given up.
    pub closed: bool,
    /// Where unsaved text is backed up. `None` without a user data folder of this app's own.
    pub backups: Option<Backups>,
    /// Has the focus when no editor is open, so that keys work.
    focus: FocusHandle,
    /// The folder of the open file, in the side bar.
    pub explorer: Entity<Explorer>,
}

impl Shell {
    pub fn new(
        backend: Arc<dyn Backend>,
        store: Option<Rc<StateStore>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The title bar dims when the window loses focus, and swaps the maximize glyph for the
        // restore glyph while maximized.
        cx.observe_window_activation(window, |shell, window, cx| {
            keymap::cancel_pending(cx);
            // Another program can have changed them.
            if window.is_window_active() {
                shell.reload_user_files(window, cx);
            } else {
                shell.window_deactivated(window, cx);
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_bounds(window, |_, _, cx| cx.notify())
            .detach();
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let close = shell.update(cx, |shell, cx| {
                let close = shell.may_close(window, cx);
                if close {
                    shell.save_placement(window, cx);
                }
                close
            });
            close.unwrap_or(true)
        });
        // Windows ends the session with the window open.
        cx.on_app_quit(|shell, cx| {
            shell.back_up_now(cx);
            async {}
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let explorer = cx.new(|cx| Explorer::new(backend.clone(), cx));
        cx.subscribe_in(&explorer, window, |shell, _, OpenFile(path), window, cx| {
            shell.open_existing(path.clone(), window, cx);
        })
        .detach();
        Self {
            explorer,
            backend,
            settings: Settings::default(),
            user_files: None,
            store,
            document: None,
            title: WINDOW_TITLE.into(),
            last_work: None,
            running: 0,
            closing: false,
            closed: false,
            backups: None,
            focus,
        }
    }

    pub fn save_placement(&self, window: &Window, cx: &App) {
        if let Some(store) = &self.store {
            window_state::save(window, cx, store);
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let sizes = Sizes::for_window(viewport.width.as_f32(), viewport.height.as_f32());

        let colors = active_theme::colors(cx);
        let title_bar = crate::title_bar::title_bar(self.title.clone(), &colors, window);
        let activity_bar = div()
            .debug_selector(|| "activity-bar".into())
            .flex_none()
            .w(px(ACTIVITY_BAR_WIDTH))
            .h_full()
            .bg(rgba(colors.activity_bar_bg))
            .border_r_1()
            .border_color(rgba(colors.activity_bar_border));
        let side_bar = div()
            .debug_selector(|| "side-bar".into())
            .flex_none()
            .w(px(sizes.side_bar_width))
            .h_full()
            .bg(rgba(colors.side_bar_bg))
            .border_r_1()
            .border_color(rgba(colors.side_bar_border))
            .child(self.explorer.clone());
        let tab_bar = self.document.as_ref().map(|doc| {
            let path = doc.path_or_name();
            let tab = TabInfo {
                path: &path,
                dirty: doc.is_dirty(cx),
                language_id: doc.language_id,
            };
            tab_bar::tab_bar(tab, &colors, window, cx)
        });
        let editor = self.document.as_ref().map(|doc| {
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(doc.view.clone())
        });
        let editor_area = div()
            .debug_selector(|| "editor-area".into())
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .bg(rgba(colors.editor_bg))
            .children(tab_bar)
            .children(editor);
        let panel = div()
            .debug_selector(|| "panel".into())
            .flex_none()
            .w_full()
            .h(px(sizes.panel_height))
            .bg(rgba(colors.panel_bg))
            .border_t_1()
            .border_color(rgba(colors.panel_border));
        let status_bar = div()
            .debug_selector(|| "status-bar".into())
            .flex_none()
            .w_full()
            .h(px(STATUS_BAR_HEIGHT))
            .bg(rgba(colors.status_bar_bg))
            .border_t_1()
            .border_color(rgba(colors.status_bar_border));

        let mut context = gpui::KeyContext::default();
        if self.document.is_some() {
            context.add("editorIsOpen");
        }
        div()
            .key_context(context)
            .track_focus(&self.focus)
            .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
                if shell.run(&command.id, window, cx) {
                    return;
                }
                // Ctrl+F and Ctrl+H work in the open editor from anywhere in the window, through
                // `editorIsOpen`. Other commands, such as undo and paste, stay where the keyboard is.
                if !OPEN_EDITOR_COMMANDS.contains(&command.id.as_str()) {
                    return;
                }
                if let Some(doc) = &shell.document {
                    let (id, args) = (&command.id, &command.args);
                    doc.view
                        .update(cx, |view, cx| view.run(id, args, window, cx));
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(colors.editor_bg))
            .child(title_bar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_row()
                    .child(activity_bar)
                    .child(side_bar)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(editor_area)
                            .child(panel),
                    ),
            )
            .child(status_bar)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, px, size};

    use super::*;

    fn empty(window: &mut Window, cx: &mut Context<Shell>) -> Shell {
        let backend = Arc::new(backend::LocalBackend);
        Shell::new(backend, None, window, cx)
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"))
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[gpui::test]
    fn regions_have_vs_code_default_sizes(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        // 800 high: title 35, status 22, so 743 in between; panel 800 / 3 = 266.
        assert_eq!(bounds(cx, "title-bar"), rect(0.0, 0.0, 1200.0, 35.0));
        assert_eq!(bounds(cx, "activity-bar"), rect(0.0, 35.0, 48.0, 743.0));
        assert_eq!(bounds(cx, "side-bar"), rect(48.0, 35.0, 300.0, 743.0));
        assert_eq!(bounds(cx, "editor-area"), rect(348.0, 35.0, 852.0, 477.0));
        assert_eq!(bounds(cx, "panel"), rect(348.0, 512.0, 852.0, 266.0));
        assert_eq!(bounds(cx, "status-bar"), rect(0.0, 778.0, 1200.0, 22.0));
    }

    #[gpui::test]
    fn side_bar_and_panel_follow_the_window_size(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1000.0), px(600.0)));
        cx.run_until_parked();

        assert_eq!(bounds(cx, "side-bar").size.width, px(250.0));
        assert_eq!(bounds(cx, "panel").size.height, px(200.0));
    }

    #[gpui::test]
    fn caption_buttons_sit_at_the_right_of_the_title_bar(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        // Three 46 px buttons, close at the right edge; the rest is the drag area.
        assert_eq!(bounds(cx, "caption-close").origin.x, px(1154.0));
        assert_eq!(bounds(cx, "caption-max").origin.x, px(1108.0));
        assert_eq!(bounds(cx, "caption-min").origin.x, px(1062.0));
        for name in ["caption-min", "caption-max", "caption-close"] {
            assert_eq!(bounds(cx, name).size.width, px(46.0), "{name}");
        }
        assert_eq!(bounds(cx, "title-drag").origin.x, px(0.0));
        assert_eq!(bounds(cx, "title-drag").size.width, px(1062.0));
        assert_eq!(bounds(cx, "title-bar"), rect(0.0, 0.0, 1200.0, 35.0));
    }

    #[gpui::test]
    fn the_editor_fills_the_editor_area_below_its_tab(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        let area = bounds(cx, "editor-area");
        assert_eq!(bounds(cx, "tab-bar"), rect(348.0, 35.0, 852.0, 35.0));
        assert_eq!(bounds(cx, "tab").origin, area.origin);
        assert_eq!(bounds(cx, "tab").size.height, px(35.0));
        assert_eq!(bounds(cx, "editor"), rect(348.0, 70.0, 852.0, 442.0));
    }

    #[gpui::test]
    fn the_tab_shows_the_icon_of_the_file_and_whether_it_is_saved(cx: &mut TestAppContext) {
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        // Untitled text is plain text, which has an icon of its own.
        let icon = bounds(cx, "tab-icon");
        assert_eq!(icon.origin.x - bounds(cx, "tab").origin.x, px(10.0));
        assert_eq!(icon.size, size(px(16.0), px(16.0)));
        assert!(cx.debug_bounds("tab-dirty").is_none());

        cx.simulate_input("x");
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-dirty").is_some());

        // Without file icons, the name starts where the icon was.
        cx.update(|_, cx| crate::file_icons::use_icon_theme(None, None, cx).unwrap());
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-icon").is_none());
        drop(shell);
    }

    #[gpui::test]
    fn no_file_no_tab(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-bar").is_none());
    }

    #[gpui::test]
    fn ctrl_f_finds_in_the_open_editor_from_anywhere(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            // The keyboard is somewhere else in the window.
            window.focus(&shell.focus, cx);
            shell
        });
        cx.simulate_keystrokes("ctrl-f");
        let revealed = cx.update(|_, cx| {
            let view = &shell.read(cx).document.as_ref().unwrap().view;
            view.read(cx).editor.find_state().is_revealed
        });
        assert!(revealed);
    }

    #[gpui::test]
    fn edit_keys_elsewhere_do_not_change_the_open_editor(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            window.focus(&shell.focus, cx);
            shell
        });
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("pasted".into()));
        cx.simulate_keystrokes("ctrl-a ctrl-v ctrl-x");
        let text = cx.update(|_, cx| {
            let view = &shell.read(cx).document.as_ref().unwrap().view;
            view.read(cx).editor.buffer().text()
        });
        assert_eq!(text, "hello");
    }
}
