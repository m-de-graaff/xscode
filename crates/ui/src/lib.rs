//! Window, rendering, input and layout. The only crate that depends on GPUI.

mod active_theme;
mod activity_bar;
mod colors;
mod command_palette;
mod commands;
mod context_menu;
mod editor_brackets;
mod editor_folding;
mod editor_font;
mod editor_input;
mod editor_mouse;
mod editor_shapes;
mod editor_sticky;
mod editor_syntax;
mod editor_view;
pub mod editors;
mod explorer;
mod file_icons;
mod files;
mod find_widget;
mod full_screen;
mod go_to_file;
mod go_to_symbol;
mod goto_line;
mod icons;
mod keymap;
mod layout;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "a later task opens the previews")
)]
mod markdown_preview;
mod notifications;
mod open_recent;
mod panel;
mod parts;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "a later task opens the previews")
)]
mod pictures;
mod previews;
mod quick_access;
mod quick_pick;
mod quick_text_search;
mod sashes;
mod scroll_test;
mod search_editor;
mod search_view;
mod shell;
mod status_bar;
mod status_pickers;
mod tab_bar;
mod text_field;
mod title_bar;
mod user_files;
mod view_quick_access;
mod web;
mod window_icon;
mod window_state;
mod workbench_layout;
mod workspace;
mod zen_mode;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use backend::Backend;
use gpui::{App, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use state::StateStore;

use crate::shell::Shell;

/// The window title without a file, and the end of it with one. The app's name is not chosen yet;
/// the benchmark harness (crates/bench) finds the window by it.
const WINDOW_TITLE: &str = "xscode";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunOptions {
    /// Where state and settings are kept. `None` means `state::default_user_data_dir()`.
    /// Needs an absolute path, for the same reason as `file`.
    pub user_data_dir: Option<PathBuf>,
    /// The file to show. `None` leaves the editor area empty. Needs an absolute path: a file dialog
    /// can change the current folder.
    pub file: Option<PathBuf>,
    /// The folder to open as the workspace. `None` opens the one that was open last, unless there
    /// is a file. Needs an absolute path, as `file`.
    pub folder: Option<PathBuf>,
    /// Scroll this text for a while, print how even the frames were, and quit.
    pub scroll_test: Option<(String, Duration)>,
}

/// Opens the main window on the files of `backend` and runs the event loop. Returns when the app
/// quits.
pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
    let RunOptions {
        user_data_dir,
        file,
        folder,
        scroll_test,
    } = options;
    let user_data_dir = user_data_dir.or_else(state::default_user_data_dir);
    let store = user_data_dir.as_deref().and_then(open_store).map(Rc::new);
    application().run(move |cx: &mut App| {
        cx.set_http_client(web::WebClient::new());
        active_theme::install(cx);
        keymap::install(cx);
        let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
        let full_screen = matches!(window_bounds, Some(WindowBounds::Fullscreen(_)));
        let window = cx.open_window(
            WindowOptions {
                window_bounds,
                display_id,
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    // Drawn by title_bar.rs. The title is still the window's text, which the
                    // benchmark harness and the taskbar read.
                    appears_transparent: true,
                    ..Default::default()
                }),
                // By default GPUI draws a window without focus at 30 fps at most. The wheel also
                // scrolls the editor then, and an idle window draws nothing either way.
                inactive_frame_interval: None,
                window_min_size: Some(size(px(state::MINIMUM_SIZE.0), px(state::MINIMUM_SIZE.1))),
                ..Default::default()
            },
            move |window, cx| {
                window_icon::follow_theme(window, cx);
                if let Some(store) = &store {
                    window_state::save_on_quit(window, cx, store.clone());
                }
                cx.new(|cx| {
                    let mut shell = Shell::new(backend, store, window, cx);
                    shell.opens_full_screen = full_screen;
                    if let Some(dir) = &user_data_dir {
                        shell.use_files_in(dir, window, cx);
                        if shell.store.is_some() {
                            shell.keep_backups_in(dir);
                        }
                    }
                    if let Some((text, duration)) = scroll_test {
                        let view = shell.show_text(&text, window, cx);
                        scroll_test::start(view, duration, window);
                    } else {
                        shell.start_up(folder, file, window, cx);
                    }
                    shell
                })
            },
        );
        // No logger is installed yet, so a failed window must not be swallowed: say why and
        // quit, rather than keep running with no window.
        cx.spawn(async move |cx| {
            if let Err(err) = window.await {
                eprintln!("could not open the window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// The state store, or `None` (the window still opens, at the default place, and nothing is
/// saved) when the file can't be opened, for example because another instance has it open.
fn open_store(user_data_dir: &Path) -> Option<StateStore> {
    match StateStore::open(user_data_dir) {
        Ok(store) => Some(store),
        Err(err) => {
            eprintln!("window placement will not be saved: {err}");
            None
        }
    }
}
