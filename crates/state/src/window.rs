//! The main window's saved placement, and the check that puts it back on a screen that exists.
//!
//! Follows VS Code 1.150.0: `src/vs/platform/windows/electron-main/windows.ts`
//! (`WindowStateValidator`), `src/vs/platform/window/electron-main/window.ts`
//! (`defaultWindowState`) and `src/vs/platform/window/common/window.ts`
//! (`DEFAULT_EMPTY_WINDOW_SIZE`, `WindowMinimumSize`).

use serde::{Deserialize, Serialize};

/// A rectangle in logical pixels, in the platform's global screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    Normal,
    Maximized,
    Fullscreen,
}

/// What is saved when the window closes. `bounds` is the restored (not maximized) placement, so
/// un-maximizing after a restart puts the window back where it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub mode: WindowMode,
    pub bounds: Rect,
    /// The display the window was on, by the platform's id for it (on Windows a UUID derived from
    /// the device name, stable across restarts but not when monitors are renumbered).
    pub display: Option<String>,
}

/// A display as the platform reports it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: Option<String>,
    pub bounds: Rect,
    /// The bounds minus the taskbar.
    pub work_area: Rect,
}

impl Rect {
    fn right(self) -> f32 {
        self.x + self.width
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }

    fn is_positive(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    fn overlap_area(self, other: Rect) -> f32 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        if width > 0.0 && height > 0.0 {
            width * height
        } else {
            0.0
        }
    }
}

impl Display {
    /// VS Code's `getWorkingArea`: the work area, or the whole display when the platform reports
    /// an empty work area.
    fn working_area(&self) -> Option<Rect> {
        if self.work_area.is_positive() {
            Some(self.work_area)
        } else if self.bounds.is_positive() {
            Some(self.bounds)
        } else {
            None
        }
    }
}

/// VS Code's `DEFAULT_EMPTY_WINDOW_SIZE`. The app opens no folders yet, so the empty-window size.
pub const DEFAULT_SIZE: (f32, f32) = (1200.0, 800.0);

/// VS Code's `WindowMinimumSize` (`WIDTH`, `HEIGHT`).
pub const MINIMUM_SIZE: (f32, f32) = (400.0, 270.0);

/// How much of a window must stay on screen to be dragged back (VS Code's 128 px).
const VISIBLE_MARGIN: f32 = 128.0;

/// The default size, shrunk to fit if needed, centred in the display's work area.
pub fn default_state(display: &Display) -> WindowState {
    let area = display.working_area().unwrap_or(display.bounds);
    let width = DEFAULT_SIZE.0.min(area.width);
    let height = DEFAULT_SIZE.1.min(area.height);
    WindowState {
        mode: WindowMode::Normal,
        bounds: Rect::new(
            area.x + (area.width - width) / 2.0,
            area.y + (area.height - height) / 2.0,
            width,
            height,
        ),
        display: display.id.clone(),
    }
}

/// VS Code's `WindowStateValidator.validateWindowState`: the saved state moved onto the displays
/// that exist now, or `None` when it can't be (then the caller uses `default_state`). The result
/// names the display the window ends up on.
pub fn validate(state: &WindowState, displays: &[Display]) -> Option<WindowState> {
    let bounds = state.bounds;
    let finite = [bounds.x, bounds.y, bounds.width, bounds.height]
        .iter()
        .all(|value| value.is_finite());
    if !finite || !bounds.is_positive() {
        return None;
    }

    match displays {
        [] => None,
        // One display: be strict, pull the window into the work area.
        [display] => Some(WindowState {
            mode: state.mode,
            bounds: display
                .working_area()
                .map_or(bounds, |area| clamp_into(bounds, area)),
            display: display.id.clone(),
        }),
        _ => {
            // Full screen goes back to the display it was on. VS Code drops the saved size here;
            // it is kept, so leaving full screen restores it.
            if state.mode == WindowMode::Fullscreen
                && let Some(display) = displays
                    .iter()
                    .find(|display| display.id.is_some() && display.id == state.display)
            {
                let bounds = if is_on(bounds, display) {
                    bounds
                } else {
                    Rect::new(
                        display.bounds.x,
                        display.bounds.y,
                        bounds.width,
                        bounds.height,
                    )
                };
                return Some(WindowState {
                    mode: WindowMode::Fullscreen,
                    bounds,
                    display: display.id.clone(),
                });
            }
            // The display it was on, if it still exists and the window is still on it. VS Code
            // goes by overlap alone, but on Windows GPUI divides each display's origin by that
            // display's own scale, so with mixed DPI the logical rectangles overlap and the
            // largest overlap can be a display the window was never on.
            if let Some(display) = displays.iter().find(|display| {
                display.id.is_some() && display.id == state.display && is_on(bounds, display)
            }) {
                return Some(WindowState {
                    mode: state.mode,
                    bounds,
                    display: display.id.clone(),
                });
            }
            // Otherwise the display with most of the window (Electron's `getDisplayMatching`),
            // as long as some of the window is in its work area.
            let display = displays
                .iter()
                .map(|display| (display, bounds.overlap_area(display.bounds)))
                .filter(|(_, area)| *area > 0.0)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(display, _)| display)?;
            is_on(bounds, display).then(|| WindowState {
                mode: state.mode,
                bounds,
                display: display.id.clone(),
            })
        }
    }
}

/// The saved state if it is still on a screen; else the default on the primary display (or the
/// first display, if the platform names no primary).
pub fn restore(
    saved: Option<&WindowState>,
    displays: &[Display],
    primary: Option<&Display>,
) -> Option<WindowState> {
    saved
        .and_then(|state| validate(state, displays))
        .or_else(|| primary.or(displays.first()).map(default_state))
}

/// The single-display branch of `validateWindowState`, step by step.
fn clamp_into(mut bounds: Rect, area: Rect) -> Rect {
    // Not off the left or top.
    bounds.x = bounds.x.max(area.x);
    bounds.y = bounds.y.max(area.y);
    // Not larger than the work area.
    bounds.width = bounds.width.min(area.width);
    bounds.height = bounds.height.min(area.height);
    // At least VISIBLE_MARGIN on screen at the right and bottom, else flush with those edges.
    if bounds.x > area.right() - VISIBLE_MARGIN {
        bounds.x = area.right() - bounds.width;
    }
    if bounds.y > area.bottom() - VISIBLE_MARGIN {
        bounds.y = area.bottom() - bounds.height;
    }
    // Again, since the last step can move it.
    bounds.x = bounds.x.max(area.x);
    bounds.y = bounds.y.max(area.y);
    bounds
}

/// VS Code's `validateWindowStateOnDisplay`: some of the window is in the display's work area.
fn is_on(bounds: Rect, display: &Display) -> bool {
    display.working_area().is_some_and(|area| {
        bounds.right() > area.x
            && bounds.bottom() > area.y
            && bounds.x < area.right()
            && bounds.y < area.bottom()
    })
}
