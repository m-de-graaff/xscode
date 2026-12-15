//! Window, rendering, input and layout. The only crate that depends on GPUI.

mod colors;
mod layout;
mod shell;
mod title_bar;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use crate::shell::Shell;

/// The window title. The app's name is not chosen yet; the benchmark harness (crates/bench) finds
/// the window by this title.
const WINDOW_TITLE: &str = "xscode";

/// Opens the main window and runs the event loop. Returns when the app quits.
pub fn run() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    // Drawn by title_bar.rs. The title is still the window's text, which the
                    // benchmark harness and the taskbar read.
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Shell::new(window, cx)),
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
