//! Window, rendering, input and layout. The only crate that depends on GPUI.

mod colors;
mod editor_font;
mod editor_input;
mod editor_keys;
mod editor_mouse;
mod editor_shapes;
mod editor_view;
mod layout;
mod scroll_test;
mod shell;
mod title_bar;
mod window_icon;
mod window_state;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use buffer::{Eol, TextBuffer};
pub use editor::{EditorOptions, FontOptions, LineNumbers};
use gpui::{App, Focusable, TitlebarOptions, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use state::StateStore;

use crate::editor_view::EditorView;
use crate::shell::Shell;

/// The window title. The app's name is not chosen yet; the benchmark harness (crates/bench) finds
/// the window by this title.
const WINDOW_TITLE: &str = "xscode";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunOptions {
    /// Where state is kept. `None` means `state::default_user_data_dir()`.
    pub user_data_dir: Option<PathBuf>,
    /// The text to show. `None` leaves the editor area empty.
    pub text: Option<String>,
    pub editor: EditorOptions,
    /// Scroll the text for this long, print how even the frames were, and quit.
    pub scroll_test: Option<Duration>,
}

/// Opens the main window and runs the event loop. Returns when the app quits.
pub fn run(options: RunOptions) {
    let RunOptions {
        user_data_dir,
        text,
        editor,
        scroll_test,
    } = options;
    let store = open_store(user_data_dir).map(Rc::new);
    application().run(move |cx: &mut App| {
        editor_keys::bind(cx);
        let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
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
                if let Some(store) = store {
                    window_state::save_on_close(window, cx, store);
                }
                let editor = text.map(|text| {
                    // As in VS Code on Windows, text without line breaks gets CRLF.
                    let buffer = TextBuffer::new(&text, Eol::CrLf);
                    cx.new(|cx| EditorView::new(buffer, editor, cx))
                });
                if let Some(editor) = &editor {
                    window.focus(&editor.focus_handle(cx), cx);
                }
                if let (Some(duration), Some(editor)) = (scroll_test, &editor) {
                    scroll_test::start(editor.clone(), duration, window);
                }
                cx.new(|cx| Shell::new(editor, window, cx))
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
/// saved) when there is no user data folder or the file can't be opened, for example because
/// another instance has it open.
fn open_store(user_data_dir: Option<PathBuf>) -> Option<StateStore> {
    let dir = user_data_dir.or_else(state::default_user_data_dir)?;
    match StateStore::open(&dir) {
        Ok(store) => Some(store),
        Err(err) => {
            eprintln!("window placement will not be saved: {err}");
            None
        }
    }
}
