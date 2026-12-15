//! Restores the main window where it was closed, and saves its placement when it closes.

use std::rc::Rc;

use gpui::{
    App, Bounds, DisplayId, Pixels, PlatformDisplay, Window, WindowBounds, point, px, size,
};
use state::{Display, Rect, StateStore, WindowMode, WindowState};

pub fn to_saved(bounds: WindowBounds, display: Option<String>) -> WindowState {
    let (mode, bounds) = match bounds {
        WindowBounds::Windowed(bounds) => (WindowMode::Normal, bounds),
        WindowBounds::Maximized(bounds) => (WindowMode::Maximized, bounds),
        WindowBounds::Fullscreen(bounds) => (WindowMode::Fullscreen, bounds),
    };
    WindowState {
        mode,
        bounds: rect(bounds),
        display,
    }
}

pub fn to_window_bounds(state: &WindowState) -> WindowBounds {
    let b = state.bounds;
    let bounds = Bounds::new(point(px(b.x), px(b.y)), size(px(b.width), px(b.height)));
    match state.mode {
        WindowMode::Normal => WindowBounds::Windowed(bounds),
        WindowMode::Maximized => WindowBounds::Maximized(bounds),
        WindowMode::Fullscreen => WindowBounds::Fullscreen(bounds),
    }
}

fn rect(bounds: Bounds<Pixels>) -> Rect {
    Rect::new(
        bounds.origin.x.as_f32(),
        bounds.origin.y.as_f32(),
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    )
}

/// The display's UUID is its id: it survives restarts, unlike `DisplayId` (an `HMONITOR`). On
/// Windows GPUI derives it from the device name (`\\.\DISPLAYn`), which Windows can reassign when
/// monitors are re-plugged; `state::validate` then still checks the window is on that display,
/// except in full screen.
pub fn display_info(display: &dyn PlatformDisplay) -> Display {
    Display {
        id: display.uuid().ok().map(|id| id.to_string()),
        bounds: rect(display.bounds()),
        work_area: rect(display.visible_bounds()),
    }
}

/// Where the main window opens: its saved placement if that is still on a screen, else VS Code's
/// default size centred on the primary display. The display id goes to GPUI too: it converts the
/// bounds with that display's scale factor.
pub fn initial(store: Option<&StateStore>, cx: &App) -> (Option<WindowBounds>, Option<DisplayId>) {
    let platform_displays = cx.displays();
    let displays: Vec<Display> = platform_displays
        .iter()
        .map(|display| display_info(display.as_ref()))
        .collect();
    let primary = cx
        .primary_display()
        .map(|display| display_info(display.as_ref()));
    let saved = store.and_then(|store| {
        store.load_window().unwrap_or_else(|err| {
            eprintln!("could not read the window state: {err}");
            None
        })
    });
    let Some(state) = state::restore(saved.as_ref(), &displays, primary.as_ref()) else {
        return (None, None);
    };
    let display_id = state.display.as_ref().and_then(|id| {
        platform_displays
            .iter()
            .zip(&displays)
            .find(|(_, info)| info.id.as_ref() == Some(id))
            .map(|(display, _)| display.id())
    });
    (Some(to_window_bounds(&state)), display_id)
}

/// Saves the placement when the window closes, and when Windows ends the session with the window
/// still open (that path runs the app's quit callbacks, not the window's close callback).
pub fn save_on_close(window: &mut Window, cx: &mut App, store: Rc<StateStore>) {
    let on_close = store.clone();
    window.on_window_should_close(cx, move |window, cx| {
        save(window, cx, &on_close);
        true
    });
    let handle = window.window_handle();
    cx.on_app_quit(move |cx| {
        // Fails when the window closed first, which already saved it.
        let _ = handle.update(cx, |_, window, cx| save(window, cx, &store));
        async {}
    })
    .detach();
}

fn save(window: &Window, cx: &App, store: &StateStore) {
    let display = window
        .display(cx)
        .and_then(|display| display.uuid().ok())
        .map(|id| id.to_string());
    if let Err(err) = store.save_window(&to_saved(window.window_bounds(), display)) {
        eprintln!("could not save the window state: {err}");
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, WindowBounds, point, px, size};
    use state::{Rect, WindowMode, WindowState};

    use super::*;

    fn bounds() -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(10.0), px(20.0)), size(px(800.0), px(600.0)))
    }

    #[test]
    fn each_window_mode_round_trips() {
        for (gpui_bounds, mode) in [
            (WindowBounds::Windowed(bounds()), WindowMode::Normal),
            (WindowBounds::Maximized(bounds()), WindowMode::Maximized),
            (WindowBounds::Fullscreen(bounds()), WindowMode::Fullscreen),
        ] {
            let saved = to_saved(gpui_bounds, Some("a".into()));
            assert_eq!(
                saved,
                WindowState {
                    mode,
                    bounds: Rect::new(10.0, 20.0, 800.0, 600.0),
                    display: Some("a".into()),
                }
            );
            assert_eq!(to_window_bounds(&saved), gpui_bounds);
        }
    }
}
