//! Window, rendering, input and layout. The only crate that depends on GPUI.

use gpui::{
    App, Bounds, Context, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use gpui_platform::application;

struct Hello {
    text: SharedString,
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .justify_center()
            .items_center()
            .bg(rgb(0x1e1e1e))
            .text_xl()
            .text_color(rgb(0xcccccc))
            .child(format!("Hello, {}!", self.text))
    }
}

/// Opens the main window and runs the event loop. Returns when the app quits.
pub fn run() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // The benchmark harness (crates/bench) finds the window by this title.
                titlebar: Some(TitlebarOptions {
                    title: Some("xscode".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| Hello {
                    text: "xscode".into(),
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
