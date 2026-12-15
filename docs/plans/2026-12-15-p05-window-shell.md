# P05 Window Shell Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** The app opens one GPUI window with VS Code's empty workbench regions and a VS Code-style title bar, reopens it where it was closed (position, size, maximized, display), and idles below this repo's CPU target.

**Architecture:** A new UI-free crate `state` holds the window placement model, a port of VS Code's on-screen check (`WindowStateValidator`) and a `redb` store in the user data folder. `ui` draws the regions and the custom title bar, restores the placement when it opens the window and saves it when the window closes. GPUI's Windows backend redraws every window at every vsync even when idle; a vendored, patched `gpui_platform_windows` 0.3.0 stops that, using the frame-demand rule GPUI's macOS backend already has.

**Tech stack:** Rust 1.100.1, `gpui` / `gpui_platform` 0.3.0 (Windows backend vendored and patched), `redb` 5.0.1, `serde` 1.0.230, `serde_json` 1.0.157, `thiserror` 2.0.21, `tempfile` 3.27.0 (tests), VS Code 1.150.0 source in `.opensrc/vscode` as the reference.

**Design source:** `docs/design/XSCode design document.md`: P05 row ("GPUI window, empty layout regions, window size and position restored" / "The window reopens where it was closed"), Baselines and targets ("Today's empty window already idles at 0.72 % of a core, above this repo's CPU target … worth checking in P05"), Workbench ("Layout: activity bar, side bar, editor groups with tabs and splits, bottom panel, status bar. Same sizes … as VS Code"), Tech stack ("App state storage | `redb` | … window state").

## Decisions taken with the user (2026-12-15)

| Question | Answer |
| --- | --- |
| Title bar | **Custom in P05**: VS Code's 35 px title bar, drag area, Windows caption buttons drawn by us |
| Idle CPU | **Patch GPUI** in P05: vendor `gpui_platform_windows` and stop vsync ticks for idle windows, then measure |

Decided while planning, from the design document and the code (change them only with the user):

| Question | Answer | Why |
| --- | --- | --- |
| Where state lives | New UI-free crate `state` | Testable on Linux; the design's "local state" box; later holds recent projects and local history |
| Storage | `redb`, table `ui_state`, key `window.main`, value JSON | The design picks `redb` for window state; JSON keeps the value readable and tolerant of added fields |
| User data folder | `%LOCALAPPDATA%\xscode`, overridable with `--user-data-dir <dir>` (VS Code's flag) | Window placement is per machine, so not roaming. `directories` is not used: it pulls in `option-ext` (MPL-2.0), which `deny.toml` does not allow |
| When state is saved | When the window closes (`on_window_should_close`) and when Windows ends the session (`on_app_quit`) | VS Code saves on close too. A killed process keeps the last saved placement |
| Region sizes | Activity bar 48, title bar 35, status bar 22, side bar `min(300, width / 4)`, panel `height / 3`; fixed until P20 | VS Code 1.150.0 defaults (sources in Task 3) |
| Colours | Dark Modern, hard-coded until P15 | VS Code's default theme |

## Global Constraints

- Rust `1.100.1`, pinned in `rust-toolchain.toml`. Edition 2024. Do not change the pin.
- `gpui` and `gpui_platform` stay at `0.3.0`. The vendored `gpui_platform_windows` is exactly 0.3.0 plus the changes listed in its `PATCHES.md`.
- Only `ui` depends on `gpui` or `gpui_platform`. `state` is UI-free: it builds and tests on Linux and is added to `$uiFree` in `scripts/check-gpui-boundary.ps1`. The vendored crate is not a workspace member.
- Workspace lints apply (`unsafe_code = "deny"`; `dbg_macro`, `todo`, `unimplemented` denied). `state`, `ui` and `app` contain no unsafe code. The vendored crate keeps upstream's unsafe code; the patch adds none.
- Clippy runs with `-D warnings` on Windows (`--workspace --all-targets`) and on Linux (UI-free crates, `--all-targets`).
- Source files are LF. Do not write files with `Set-Content`; use the Write tool, or `[IO.File]::WriteAllText`.
- New dependencies must pass `cargo deny check bans licenses sources`.
- Commit messages follow Conventional Commits, with no tool attribution trailers (as in the existing history).
- `origin` is a **public** repo. Benchmark configs and results stay under `D:\bench`, outside the repo.
- The app's name is not chosen. `xscode` is the working name: window title `"xscode"` (the benchmark harness finds the window by it) and the user data folder name `xscode`, one constant each.
- All local commands are PowerShell 7 from `D:\repos\xscode` unless stated. If a build fails with `could not open 'msvcrt.lib'` or `Cannot open include file: 'excpt.h'`, enter the Visual Studio dev shell as in `docs/reference/dev-environment.md` and rerun. (GPUI's `test-support` feature builds `vswhom-sys`, which needs it.)
- Pushing the branch and opening the PR are part of this phase; merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-15)

| Need | State |
| --- | --- |
| Workspace | 16 crates, CI green, `main` protected (fmt, linux, windows, deny required) |
| `ui` | `crates/ui/src/lib.rs`: one `Hello` view, 500×500 window centred, title `"xscode"`, native title bar; `pub fn run()` |
| `app` | `crates/app/src/main.rs` calls `ui::run()`; release builds use the `windows` subsystem (no console) |
| GPUI window API (0.3.0) | `Window::window_bounds() -> WindowBounds` (restore rect + Windowed/Maximized/Fullscreen; on Windows from `GetWindowPlacement`), `Window::display(&App)`, `PlatformDisplay::{id, uuid, bounds, visible_bounds}` (UUID stable across runs, `DisplayId` is an `HMONITOR` and is not), `WindowOptions::{window_bounds, display_id, window_min_size, titlebar}`, `Window::on_window_should_close`, `App::on_app_quit`, `TitlebarOptions::appears_transparent`, `WindowControlArea::{Drag, Min, Max, Close}` via `.window_control_area(..)` |
| GPUI restore fallback | `gpui_platform_windows-0.3.0/src/window.rs:1607-1631`: if the centre of the requested bounds is not on the requested display, the window gets that display's default bounds instead. A missing monitor can't strand the window |
| Idle CPU cause | `gpui_platform_windows-0.3.0/src/platform.rs:466-519`: the `VSyncProvider` thread calls `RedrawWindow` on every window at every vsync. `PlatformWindow::schedule_frame` is a no-op and `frame_waker` is not implemented (`window.rs:1418`, `gpui-0.3.0/src/platform.rs:1355`). GPUI's macOS backend pauses its display link after a tick in which GPUI neither presented nor asked for a frame (`gpui_platform_apple-0.3.0/src/display_link.rs`, `FrameDemand`) |
| Probes (scratchpad, 2026-12-15) | `redb` 5.0.1 get/put as in Task 2 works; a second `Database::create` on an open file fails with `DatabaseAlreadyOpen`. A `#[gpui::test]` with `add_window_view`, `simulate_resize(1200×800)` and `debug_bounds` returns exact element bounds. `cargo test -p gpui_platform_windows --lib` builds the tests of that non-member crate |
| Benchmarks | `D:\bench\p04.json` has scenario `xscode-app` (`target\release\app.exe`, title `xscode`, no args) |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/state/Cargo.toml` | Create | The crate |
| `crates/state/src/lib.rs` | Create | Module list and re-exports |
| `crates/state/src/window.rs` | Create | `Rect`, `WindowMode`, `WindowState`, `Display`; `default_state`, `validate`, `restore` (VS Code's rules) |
| `crates/state/tests/window.rs` | Create | Tests for `window.rs` |
| `crates/state/src/store.rs` | Create | `StateStore` on `redb`; `default_user_data_dir` |
| `crates/ui/Cargo.toml` | Modify | `state` dependency; `gpui` `test-support` for tests |
| `crates/ui/src/lib.rs` | Modify | `RunOptions`, `run(options)`: opens the store and the window |
| `crates/ui/src/colors.rs` | Create | Dark Modern colours used by the shell |
| `crates/ui/src/layout.rs` | Create | Region sizes (`Sizes::for_window`) and the fixed sizes |
| `crates/ui/src/shell.rs` | Create | `Shell`, the root view: the regions |
| `crates/ui/src/title_bar.rs` | Create | The custom title bar and caption buttons |
| `crates/ui/src/window_state.rs` | Create | GPUI ↔ `state` conversion, initial placement, save on close |
| `crates/app/src/main.rs` | Modify | `--user-data-dir` |
| `scripts/check-window-restore.ps1` | Create | End-to-end check: reopen where closed, normal and maximized |
| `scripts/check-gpui-boundary.ps1` | Modify | `state` is UI-free |
| `Cargo.toml` | Modify | `state` workspace dependency; `vendor` excluded; `[patch.crates-io]` |
| `vendor/gpui_platform_windows/**` | Create | Copy of the 0.3.0 crate, then the patch |
| `vendor/gpui_platform_windows/src/frame_demand.rs` | Create | Which windows need vsync ticks; parking the vsync thread |
| `vendor/gpui_platform_windows/PATCHES.md` | Create | What differs from upstream, why, how to re-apply or drop it |
| `crates/bench/scenarios.example.json` | Modify | `xscode-app` gets its own `--user-data-dir` |
| `docs/reference/benchmarks.md` | Modify | Same, for the real config |
| `docs/design/XSCode design document.md` | Modify | Results, the `state` crate, the GPUI patch, the user data folder |

---

### Task 1: The `state` crate: window placement and VS Code's on-screen check

**Files:**
- Create: `crates/state/Cargo.toml`, `crates/state/src/lib.rs`, `crates/state/src/window.rs`, `crates/state/tests/window.rs`
- Modify: `Cargo.toml` (workspace dependency), `scripts/check-gpui-boundary.ps1`, `Cargo.lock`

**Interfaces:**
- Consumes: the P03 workspace (`members = ["crates/*"]`, `[workspace.lints]`).
- Produces (all `pub` in `state`, re-exported from the crate root):
  - `Rect { x: f32, y: f32, width: f32, height: f32 }` (`Clone, Copy, Debug, PartialEq`, serde), `Rect::new(x, y, width, height) -> Rect` (`const`)
  - `WindowMode` (`Normal`, `Maximized`, `Fullscreen`; serde lowercase; `Clone, Copy, Debug, PartialEq, Eq`)
  - `WindowState { mode: WindowMode, bounds: Rect, display: Option<String> }` (`Clone, Debug, PartialEq`, serde)
  - `Display { id: Option<String>, bounds: Rect, work_area: Rect }` (`Clone, Debug, PartialEq`)
  - `DEFAULT_SIZE: (f32, f32) = (1200.0, 800.0)`, `MINIMUM_SIZE: (f32, f32) = (400.0, 270.0)`
  - `default_state(display: &Display) -> WindowState`
  - `validate(state: &WindowState, displays: &[Display]) -> Option<WindowState>`
  - `restore(saved: Option<&WindowState>, displays: &[Display], primary: Option<&Display>) -> Option<WindowState>`

- [ ] **Step 1: Create the branch**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p05-window-shell
```

- [ ] **Step 2: Create the crate with an empty module, and register it**

`crates/state/Cargo.toml`:

```toml
[package]
name = "state"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
serde = { version = "1.0.230", features = ["derive"] }

[dev-dependencies]
serde_json = "1.0.157"
```

`crates/state/src/lib.rs`:

```rust
//! App state kept between runs: the main window's placement now; recent projects and the local
//! history index later. UI-free, so it builds and is tested on Linux.

pub mod window;

pub use window::{
    DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
    validate,
};
```

`crates/state/src/window.rs` (types only for now, so the tests compile up to the missing functions):

```rust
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
        Self { x, y, width, height }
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
    /// The display the window was on, by the platform's stable id (a UUID on Windows).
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
```

Root `Cargo.toml`, under `[workspace.dependencies]`, after the `ui` line:

```toml
state = { path = "crates/state" }
```

`scripts/check-gpui-boundary.ps1`: add `'state'` to `$uiFree`, keeping it sorted:

```powershell
$uiFree = @('agent', 'ai', 'backend', 'bench', 'buffer', 'editor', 'exthost', 'fuzzy', 'git',
    'lsp', 'search', 'state', 'syntax', 'terminal', 'theme')
```

- [ ] **Step 3: Write the failing tests**

`crates/state/tests/window.rs`:

```rust
use state::{Display, Rect, WindowMode, WindowState, default_state, restore, validate};

/// 1920×1080 at the origin, taskbar of 40 at the bottom.
fn display_a() -> Display {
    Display {
        id: Some("a".into()),
        bounds: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        work_area: Rect::new(0.0, 0.0, 1920.0, 1040.0),
    }
}

/// 2560×1440 to the right of A, taskbar of 40 at the bottom.
fn display_b() -> Display {
    Display {
        id: Some("b".into()),
        bounds: Rect::new(1920.0, 0.0, 2560.0, 1440.0),
        work_area: Rect::new(1920.0, 0.0, 2560.0, 1400.0),
    }
}

fn normal(x: f32, y: f32, width: f32, height: f32, display: Option<&str>) -> WindowState {
    WindowState {
        mode: WindowMode::Normal,
        bounds: Rect::new(x, y, width, height),
        display: display.map(Into::into),
    }
}

#[test]
fn default_is_vs_code_size_centred_in_the_work_area() {
    assert_eq!(default_state(&display_a()), normal(360.0, 120.0, 1200.0, 800.0, Some("a")));
}

#[test]
fn default_shrinks_to_a_small_screen() {
    let small = Display {
        id: None,
        bounds: Rect::new(0.0, 0.0, 1024.0, 740.0),
        work_area: Rect::new(0.0, 0.0, 1024.0, 700.0),
    };
    assert_eq!(default_state(&small), normal(0.0, 0.0, 1024.0, 700.0, None));
}

#[test]
fn empty_or_broken_sizes_are_rejected() {
    let displays = [display_a()];
    assert_eq!(validate(&normal(10.0, 10.0, 0.0, 600.0, None), &displays), None);
    assert_eq!(validate(&normal(10.0, 10.0, 800.0, -1.0, None), &displays), None);
    assert_eq!(validate(&normal(f32::NAN, 10.0, 800.0, 600.0, None), &displays), None);
}

#[test]
fn no_displays_means_no_placement() {
    assert_eq!(validate(&normal(10.0, 10.0, 800.0, 600.0, None), &[]), None);
}

#[test]
fn one_display_keeps_a_window_that_fits_and_records_the_display() {
    let state = normal(200.0, 150.0, 1000.0, 700.0, None);
    assert_eq!(validate(&state, &[display_a()]), Some(normal(200.0, 150.0, 1000.0, 700.0, Some("a"))));
}

#[test]
fn one_display_pulls_the_top_left_corner_on_screen() {
    let state = normal(-50.0, -20.0, 800.0, 600.0, Some("a"));
    assert_eq!(validate(&state, &[display_a()]), Some(normal(0.0, 0.0, 800.0, 600.0, Some("a"))));
}

#[test]
fn one_display_shrinks_a_window_larger_than_the_work_area() {
    let state = normal(100.0, 100.0, 2500.0, 1200.0, Some("a"));
    assert_eq!(validate(&state, &[display_a()]), Some(normal(100.0, 100.0, 1920.0, 1040.0, Some("a"))));
}

#[test]
fn one_display_moves_a_window_hanging_off_the_bottom_right_back_in() {
    // Less than 128 px would be left on screen, so it moves to the far edges.
    let state = normal(1850.0, 1000.0, 800.0, 600.0, Some("a"));
    assert_eq!(validate(&state, &[display_a()]), Some(normal(1120.0, 440.0, 800.0, 600.0, Some("a"))));
}

#[test]
fn one_display_keeps_the_mode() {
    let state = WindowState { mode: WindowMode::Maximized, ..normal(200.0, 150.0, 1000.0, 700.0, None) };
    assert_eq!(validate(&state, &[display_a()]).map(|s| s.mode), Some(WindowMode::Maximized));
}

#[test]
fn several_displays_keep_a_window_where_it_is_and_name_its_display() {
    let state = normal(2000.0, 100.0, 1200.0, 800.0, Some("a"));
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(normal(2000.0, 100.0, 1200.0, 800.0, Some("b")))
    );
}

#[test]
fn several_displays_pick_the_one_with_most_of_the_window() {
    // 420 px of the width on A, 580 px on B.
    let state = normal(1500.0, 100.0, 1000.0, 600.0, None);
    assert_eq!(
        validate(&state, &[display_a(), display_b()]).and_then(|s| s.display),
        Some("b".to_string())
    );
}

#[test]
fn several_displays_reject_a_window_on_none_of_them() {
    let state = normal(5000.0, 100.0, 800.0, 600.0, Some("b"));
    assert_eq!(validate(&state, &[display_a(), display_b()]), None);
}

#[test]
fn full_screen_goes_back_to_its_display_keeping_the_restore_size() {
    let state = WindowState { mode: WindowMode::Fullscreen, ..normal(100.0, 100.0, 1200.0, 800.0, Some("b")) };
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(WindowState { mode: WindowMode::Fullscreen, ..normal(1920.0, 0.0, 1200.0, 800.0, Some("b")) })
    );
}

#[test]
fn full_screen_on_a_missing_display_falls_back_to_where_the_bounds_are() {
    let state = WindowState { mode: WindowMode::Fullscreen, ..normal(100.0, 100.0, 1200.0, 800.0, Some("gone")) };
    assert_eq!(
        validate(&state, &[display_a(), display_b()]),
        Some(WindowState { mode: WindowMode::Fullscreen, ..normal(100.0, 100.0, 1200.0, 800.0, Some("a")) })
    );
}

#[test]
fn restore_uses_a_valid_saved_state() {
    let saved = normal(200.0, 150.0, 1000.0, 700.0, Some("a"));
    assert_eq!(restore(Some(&saved), &[display_a()], Some(&display_a())), Some(saved));
}

#[test]
fn restore_falls_back_to_the_default_on_the_primary_display() {
    let off_screen = normal(9000.0, 100.0, 800.0, 600.0, Some("b"));
    let displays = [display_a(), display_b()];
    let expected = Some(default_state(&display_b()));
    assert_eq!(restore(None, &displays, Some(&display_b())), expected);
    assert_eq!(restore(Some(&off_screen), &displays, Some(&display_b())), expected);
}

#[test]
fn restore_without_a_primary_display_uses_the_first() {
    assert_eq!(restore(None, &[display_a()], None), Some(default_state(&display_a())));
    assert_eq!(restore(None, &[], None), None);
}

#[test]
fn saved_state_is_readable_json() {
    let state = WindowState { mode: WindowMode::Maximized, ..normal(10.0, 20.0, 800.0, 600.0, Some("a")) };
    let json = serde_json::to_string(&state).unwrap();
    assert_eq!(
        json,
        r#"{"mode":"maximized","bounds":{"x":10.0,"y":20.0,"width":800.0,"height":600.0},"display":"a"}"#
    );
    assert_eq!(serde_json::from_str::<WindowState>(&json).unwrap(), state);
}
```

- [ ] **Step 4: Run it, confirm it fails**

Run: `cargo test -p state`
Expect: FAIL to compile: `unresolved imports` for `default_state`, `restore`, `validate` (from `lib.rs` and the test).

- [ ] **Step 5: Implement**

Append to `crates/state/src/window.rs`:

```rust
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
        if width > 0.0 && height > 0.0 { width * height } else { 0.0 }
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
                    Rect::new(display.bounds.x, display.bounds.y, bounds.width, bounds.height)
                };
                return Some(WindowState {
                    mode: WindowMode::Fullscreen,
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
```

- [ ] **Step 6: Run it, confirm it passes**

Run: `cargo test -p state`
Expect: 18 tests pass.

Then: `cargo clippy -p state --all-targets -- -D warnings`, `cargo fmt --all --check`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1` (expect `OK`).

- [ ] **Step 7: Commit**

```powershell
git add crates/state Cargo.toml Cargo.lock scripts/check-gpui-boundary.ps1
git commit -m "feat(state): add the window placement model and VS Code's on-screen check"
```

---

### Task 2: The state store

**Files:**
- Create: `crates/state/src/store.rs`
- Modify: `crates/state/Cargo.toml`, `crates/state/src/lib.rs`, `Cargo.lock`

**Interfaces:**
- Consumes: `state::WindowState`, `state::Rect`, `state::WindowMode` (Task 1).
- Produces (re-exported from the crate root):
  - `StateStore::open(dir: &Path) -> Result<StateStore, StateError>`: creates `dir` and `dir/state.redb`; fails while the file is open elsewhere
  - `StateStore::load_window(&self) -> Result<Option<WindowState>, StateError>`: `Ok(None)` when nothing is saved or the value no longer parses
  - `StateStore::save_window(&self, state: &WindowState) -> Result<(), StateError>`
  - `StateError` (`Debug`, `Display`, `std::error::Error`; variants `CreateDir`, `Database`, `Encode`)
  - `STATE_FILE: &str = "state.redb"`
  - `default_user_data_dir() -> Option<PathBuf>`: `%LOCALAPPDATA%\xscode` on Windows; `$XDG_DATA_HOME/xscode` or `$HOME/.local/share/xscode` elsewhere

- [ ] **Step 1: Add the dependencies**

`crates/state/Cargo.toml`, replacing both dependency tables:

```toml
[dependencies]
redb = "5.0.1"
serde = { version = "1.0.230", features = ["derive"] }
serde_json = "1.0.157"
thiserror = "2.0.21"

[dev-dependencies]
tempfile = "3.27.0"
```

(`serde_json` moves from dev to normal: the store encodes with it, and the Task 1 test still uses it.)

Run: `cargo deny check bans licenses sources`
Expect: `bans ok, licenses ok, sources ok`.

- [ ] **Step 2: Write the failing tests, with the module skeleton**

`crates/state/src/lib.rs` becomes:

```rust
//! App state kept between runs: the main window's placement now; recent projects and the local
//! history index later. UI-free, so it builds and is tested on Linux.

pub mod store;
pub mod window;

pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
pub use window::{
    DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
    validate,
};
```

`crates/state/src/store.rs` (tests first; the items they use come in Step 4):

```rust
//! The state file: one `redb` database in the user data folder.

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::*;
    use crate::window::{Rect, WindowMode};

    fn sample() -> WindowState {
        WindowState {
            mode: WindowMode::Maximized,
            bounds: Rect::new(10.0, 20.0, 800.0, 600.0),
            display: Some("a".into()),
        }
    }

    #[test]
    fn open_creates_the_folder_and_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("nested").join("user-data");
        StateStore::open(&dir).unwrap();
        assert!(dir.join(STATE_FILE).is_file());
    }

    #[test]
    fn a_new_store_has_no_window_state() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_window().unwrap(), None);
    }

    #[test]
    fn saved_state_survives_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        StateStore::open(tmp.path()).unwrap().save_window(&sample()).unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_window().unwrap(), Some(sample()));
    }

    #[test]
    fn an_unreadable_value_reads_as_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        store.put(MAIN_WINDOW, b"not json").unwrap();
        assert_eq!(store.load_window().unwrap(), None);
    }

    #[test]
    fn a_second_open_of_the_same_file_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let _first = StateStore::open(tmp.path()).unwrap();
        assert!(StateStore::open(tmp.path()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn user_data_is_under_local_app_data() {
        let dir = user_data_dir_from(|name| {
            (name == "LOCALAPPDATA").then(|| OsString::from(r"C:\Users\u\AppData\Local"))
        });
        assert_eq!(dir, Some(PathBuf::from(r"C:\Users\u\AppData\Local\xscode")));
        assert_eq!(user_data_dir_from(|_| None), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn user_data_prefers_xdg_data_home() {
        let dir = user_data_dir_from(|name| match name {
            "XDG_DATA_HOME" => Some(OsString::from("/data")),
            "HOME" => Some(OsString::from("/home/u")),
            _ => None,
        });
        assert_eq!(dir, Some(PathBuf::from("/data/xscode")));
    }

    #[cfg(not(windows))]
    #[test]
    fn user_data_falls_back_to_home() {
        let dir = user_data_dir_from(|name| match name {
            "XDG_DATA_HOME" => Some(OsString::new()),
            "HOME" => Some(OsString::from("/home/u")),
            _ => None,
        });
        assert_eq!(dir, Some(PathBuf::from("/home/u/.local/share/xscode")));
        assert_eq!(user_data_dir_from(|_| None), None);
    }
}
```

- [ ] **Step 3: Run it, confirm it fails**

Run: `cargo test -p state`
Expect: FAIL to compile: `StateStore`, `StateError`, `STATE_FILE`, `default_user_data_dir`, `MAIN_WINDOW`, `user_data_dir_from`, `WindowState` not found.

- [ ] **Step 4: Implement**

Insert above the `#[cfg(test)]` module in `crates/state/src/store.rs`:

```rust
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableError};

use crate::window::WindowState;

/// The state file's name in the user data folder.
pub const STATE_FILE: &str = "state.redb";

/// The user data folder's name. The app's name is not chosen yet.
const APP_DIR: &str = "xscode";

/// UI state: small values, JSON-encoded so added fields don't break older files.
const UI_STATE: TableDefinition<&str, &[u8]> = TableDefinition::new("ui_state");
const MAIN_WINDOW: &str = "window.main";

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("could not create {path}: {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Database(#[from] redb::Error),
    #[error("could not encode the window state: {0}")]
    Encode(#[from] serde_json::Error),
}

pub struct StateStore {
    db: Database,
}

impl StateStore {
    /// Opens `state.redb` in `dir`, creating both if needed. Fails while the file is open in
    /// another `StateStore`, in this process or another (`redb`'s `DatabaseAlreadyOpen`).
    pub fn open(dir: &Path) -> Result<Self, StateError> {
        std::fs::create_dir_all(dir).map_err(|source| StateError::CreateDir {
            path: dir.to_path_buf(),
            source,
        })?;
        let db = Database::create(dir.join(STATE_FILE)).map_err(redb::Error::from)?;
        Ok(Self { db })
    }

    /// The main window's saved placement. `None` when nothing was saved, or when what was saved
    /// no longer parses (a format this version does not know).
    pub fn load_window(&self) -> Result<Option<WindowState>, StateError> {
        Ok(self
            .get(MAIN_WINDOW)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    pub fn save_window(&self, state: &WindowState) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(state)?;
        self.put(MAIN_WINDOW, &bytes).map_err(StateError::from)
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, redb::Error> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(UI_STATE) {
            Ok(table) => table,
            // Nothing was ever written.
            Err(TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        Ok(table.get(key)?.map(|value| value.value().to_vec()))
    }

    fn put(&self, key: &str, value: &[u8]) -> Result<(), redb::Error> {
        let txn = self.db.begin_write()?;
        {
            let mut table = txn.open_table(UI_STATE)?;
            table.insert(key, value)?;
        }
        txn.commit()?;
        Ok(())
    }
}

/// Where state is kept unless `--user-data-dir` says otherwise: `%LOCALAPPDATA%\xscode` on
/// Windows (per machine, like window placement), `$XDG_DATA_HOME/xscode` or
/// `~/.local/share/xscode` elsewhere.
pub fn default_user_data_dir() -> Option<PathBuf> {
    user_data_dir_from(|name| std::env::var_os(name))
}

fn user_data_dir_from(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |name: &str| var(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        non_empty("LOCALAPPDATA")?
    } else {
        non_empty("XDG_DATA_HOME")
            .or_else(|| non_empty("HOME").map(|home| home.join(".local").join("share")))?
    };
    Some(base.join(APP_DIR))
}
```

- [ ] **Step 5: Run it, confirm it passes**

Run: `cargo test -p state`
Expect: 18 window tests and 6 store tests pass on Windows (the two `not(windows)` tests run on Linux instead of the `windows` one).

Then: `cargo clippy -p state --all-targets -- -D warnings`, `cargo fmt --all --check`, `cargo deny check bans licenses sources`.

Linux, from WSL on a clone inside the distro or via CI after push: the same `cargo test -p state` must pass. Do not build across `/mnt/d`. If no Linux clone exists, rely on the CI `linux` job in Task 7 and check it there.

- [ ] **Step 6: Commit**

```powershell
git add crates/state Cargo.lock
git commit -m "feat(state): keep window state in a redb file in the user data folder"
```

---

### Task 3: The empty workbench regions

**Files:**
- Create: `crates/ui/src/colors.rs`, `crates/ui/src/layout.rs`, `crates/ui/src/shell.rs`
- Modify: `crates/ui/src/lib.rs`, `crates/ui/Cargo.toml`, `Cargo.lock`

**Interfaces:**
- Consumes: nothing from Tasks 1–2.
- Produces (crate-private in `ui`):
  - `colors::{TITLE_BAR_BG, ACTIVITY_BAR_BG, SIDE_BAR_BG, EDITOR_BG, PANEL_BG, STATUS_BAR_BG, BORDER}: u32` (0xRRGGBB). Only colours in use: an unused constant fails clippy's `dead_code` with `-D warnings`
  - `layout::{TITLE_BAR_HEIGHT, ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT}: f32`
  - `layout::Sizes { side_bar_width: f32, panel_height: f32 }`, `Sizes::for_window(width: f32, height: f32) -> Sizes`
  - `shell::Shell` (`Render`), `Shell::new(window: &mut Window, cx: &mut Context<Shell>) -> Shell`
  - Debug selectors (tests only): `title-bar`, `activity-bar`, `side-bar`, `editor-area`, `panel`, `status-bar`

- [ ] **Step 1: Enable GPUI's test support for `ui`'s tests**

`crates/ui/Cargo.toml`, add:

```toml
[dev-dependencies]
gpui = { workspace = true, features = ["test-support"] }
```

- [ ] **Step 2: Write the failing tests**

`crates/ui/src/layout.rs`:

```rust
//! Region sizes, as VS Code 1.150.0 lays out a new window. Sources, under `.opensrc/vscode/src/vs`:
//! `workbench/browser/parts/activitybar/activitybarPart.ts` (`ACTIVITYBAR_WIDTH` 48),
//! `workbench/browser/parts/statusbar/statusbarPart.ts` (`HEIGHT` 22),
//! `platform/window/common/window.ts` (`DEFAULT_CUSTOM_TITLEBAR_HEIGHT` 35),
//! `workbench/browser/layout.ts` (side bar `min(300, width / 4)`, panel `height / 3`).
//! Fixed until resizing comes in P20.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_bar_is_a_quarter_of_the_width_up_to_300() {
        assert_eq!(Sizes::for_window(1000.0, 600.0).side_bar_width, 250.0);
        assert_eq!(Sizes::for_window(1200.0, 800.0).side_bar_width, 300.0);
        assert_eq!(Sizes::for_window(2000.0, 1200.0).side_bar_width, 300.0);
    }

    #[test]
    fn panel_is_a_third_of_the_height_in_whole_pixels() {
        assert_eq!(Sizes::for_window(1200.0, 800.0).panel_height, 266.0);
        assert_eq!(Sizes::for_window(1000.0, 600.0).panel_height, 200.0);
    }
}
```

`crates/ui/src/shell.rs`:

```rust
//! The main window's root view: the workbench regions, empty for now.

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, px, size};

    use super::*;

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name).unwrap_or_else(|| panic!("no element {name}"))
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[gpui::test]
    fn regions_have_vs_code_default_sizes(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(Shell::new);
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
        let (_shell, cx) = cx.add_window_view(Shell::new);
        cx.simulate_resize(size(px(1000.0), px(600.0)));
        cx.run_until_parked();

        assert_eq!(bounds(cx, "side-bar").size.width, px(250.0));
        assert_eq!(bounds(cx, "panel").size.height, px(200.0));
    }
}
```

In `crates/ui/src/lib.rs`, add the module lines below the crate doc comment:

```rust
mod colors;
mod layout;
mod shell;
```

- [ ] **Step 3: Run it, confirm it fails**

Run: `cargo test -p ui`
Expect: FAIL to compile: `Sizes`, `Shell` not found; `colors.rs` missing.

- [ ] **Step 4: Implement**

`crates/ui/src/colors.rs`:

```rust
//! Dark Modern, VS Code 1.150.0's default theme
//! (`.opensrc/vscode/extensions/theme-defaults/themes/dark_modern.json`). Fixed until color
//! themes load in P15. Values are 0xRRGGBB for `gpui::rgb`.

pub const TITLE_BAR_BG: u32 = 0x181818; // titleBar.activeBackground
pub const ACTIVITY_BAR_BG: u32 = 0x181818; // activityBar.background
pub const SIDE_BAR_BG: u32 = 0x181818; // sideBar.background
pub const EDITOR_BG: u32 = 0x1f1f1f; // editor.background
pub const PANEL_BG: u32 = 0x181818; // panel.background
pub const STATUS_BAR_BG: u32 = 0x181818; // statusBar.background
pub const BORDER: u32 = 0x2b2b2b; // titleBar/activityBar/sideBar/panel/statusBar.border
```

`crates/ui/src/layout.rs`, above the test module:

```rust
pub const TITLE_BAR_HEIGHT: f32 = 35.0;
pub const ACTIVITY_BAR_WIDTH: f32 = 48.0;
pub const STATUS_BAR_HEIGHT: f32 = 22.0;

/// The sizes that depend on the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub side_bar_width: f32,
    pub panel_height: f32,
}

impl Sizes {
    pub fn for_window(width: f32, height: f32) -> Self {
        Self {
            side_bar_width: (width / 4.0).min(300.0).floor(),
            panel_height: (height / 3.0).floor(),
        }
    }
}
```

`crates/ui/src/shell.rs`, above the test module:

```rust
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, rgb};

use crate::colors;
use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes, TITLE_BAR_HEIGHT};

pub struct Shell;

impl Shell {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let sizes = Sizes::for_window(viewport.width.as_f32(), viewport.height.as_f32());

        let title_bar = div()
            .debug_selector(|| "title-bar".into())
            .flex_none()
            .w_full()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(rgb(colors::TITLE_BAR_BG))
            .border_b_1()
            .border_color(rgb(colors::BORDER));
        let activity_bar = div()
            .debug_selector(|| "activity-bar".into())
            .flex_none()
            .w(px(ACTIVITY_BAR_WIDTH))
            .h_full()
            .bg(rgb(colors::ACTIVITY_BAR_BG))
            .border_r_1()
            .border_color(rgb(colors::BORDER));
        let side_bar = div()
            .debug_selector(|| "side-bar".into())
            .flex_none()
            .w(px(sizes.side_bar_width))
            .h_full()
            .bg(rgb(colors::SIDE_BAR_BG))
            .border_r_1()
            .border_color(rgb(colors::BORDER));
        let editor_area = div()
            .debug_selector(|| "editor-area".into())
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .bg(rgb(colors::EDITOR_BG));
        let panel = div()
            .debug_selector(|| "panel".into())
            .flex_none()
            .w_full()
            .h(px(sizes.panel_height))
            .bg(rgb(colors::PANEL_BG))
            .border_t_1()
            .border_color(rgb(colors::BORDER));
        let status_bar = div()
            .debug_selector(|| "status-bar".into())
            .flex_none()
            .w_full()
            .h(px(STATUS_BAR_HEIGHT))
            .bg(rgb(colors::STATUS_BAR_BG))
            .border_t_1()
            .border_color(rgb(colors::BORDER));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::EDITOR_BG))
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
```

`crates/ui/src/lib.rs`: delete the `Hello` struct and its `Render` impl; in `run`, open a 1200×800 window with the shell as root view. Update the `gpui` import line to what the file now uses:

```rust
use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use crate::shell::Shell;
```

and in `run`:

```rust
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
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
            |window, cx| cx.new(|cx| Shell::new(window, cx)),
        );
```

(the `cx.spawn` error handling and `cx.activate(true)` below it stay as they are).

- [ ] **Step 5: Run it, confirm it passes**

Run: `cargo test -p ui`
Expect: 4 tests pass.

Then: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `cargo deny check bans licenses sources` (the `test-support` dev-dependencies are in the graph), `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`.

Look at it: `cargo run -p app`. Expect a 1200×800 window, native title bar (for now), dark regions with thin borders: activity bar left, side bar, editor area, panel below it, status bar at the bottom. Close it.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui Cargo.lock
git commit -m "feat(ui): lay out the empty workbench regions at VS Code's sizes"
```

---

### Task 4: The custom title bar

**Files:**
- Create: `crates/ui/src/title_bar.rs`
- Modify: `crates/ui/src/colors.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/lib.rs`

**Interfaces:**
- Consumes: `colors::*`, `layout::TITLE_BAR_HEIGHT`, `shell::Shell` (Task 3).
- Produces:
  - `title_bar::title_bar(window: &Window) -> impl IntoElement` (crate-private), keeping the `title-bar` debug selector
  - `colors::{TITLE_BAR_INACTIVE_BG, TITLE_BAR_FG, TITLE_BAR_INACTIVE_FG, CAPTION_HOVER_BG (0xRRGGBBAA, for gpui::rgba), CAPTION_CLOSE_HOVER_BG, CAPTION_CLOSE_HOVER_FG}: u32`
  - Debug selectors: `title-drag`, `caption-min`, `caption-max`, `caption-close`
  - Window option: `TitlebarOptions { title: Some("xscode"), appears_transparent: true, .. }`

- [ ] **Step 1: Write the failing test**

Append inside the test module of `crates/ui/src/shell.rs`:

```rust
    #[gpui::test]
    fn caption_buttons_sit_at_the_right_of_the_title_bar(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(Shell::new);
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
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p ui caption_buttons`
Expect: FAIL, panic `no element caption-close`.

- [ ] **Step 3: Implement**

`crates/ui/src/colors.rs`, append:

```rust
pub const TITLE_BAR_INACTIVE_BG: u32 = 0x1f1f1f; // titleBar.inactiveBackground
pub const TITLE_BAR_FG: u32 = 0xcccccc; // titleBar.activeForeground
pub const TITLE_BAR_INACTIVE_FG: u32 = 0x9d9d9d; // titleBar.inactiveForeground

/// Caption buttons as Windows 11 draws them on a dark title bar.
pub const CAPTION_HOVER_BG: u32 = 0xffffff1a; // white at 10 %, 0xRRGGBBAA for gpui::rgba
pub const CAPTION_CLOSE_HOVER_BG: u32 = 0xc42b1c;
pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffff;
```

`crates/ui/src/title_bar.rs`:

```rust
//! The custom title bar: a drag area with the window title, and the caption buttons.
//!
//! VS Code 1.150.0 draws its own title bar on Windows (`titlebarPart.ts`, 35 px high; buttons
//! 46 px wide in `titlebarpart.css`). Its buttons are the system's, through Electron's window
//! controls overlay; these use the same glyphs. Clicks on the buttons and the drag area are
//! handled by Windows itself: GPUI answers `WM_NCHITTEST` with the matching `HT*` code for each
//! `WindowControlArea`, which also gives the drag area double-click to maximize and the maximize
//! button Windows 11's snap layouts.

use gpui::{Window, WindowControlArea, div, prelude::*, px, rgb, rgba};

use crate::colors;
use crate::layout::TITLE_BAR_HEIGHT;

const CAPTION_BUTTON_WIDTH: f32 = 46.0;

/// Ships with Windows 11. These are its caption glyphs (ChromeMinimize, ChromeMaximize,
/// ChromeRestore, ChromeClose).
const ICON_FONT: &str = "Segoe Fluent Icons";
const MINIMIZE: &str = "\u{E921}";
const MAXIMIZE: &str = "\u{E922}";
const RESTORE: &str = "\u{E923}";
const CLOSE: &str = "\u{E8BB}";

pub fn title_bar(window: &Window) -> impl IntoElement {
    let (bg, fg) = if window.is_window_active() {
        (colors::TITLE_BAR_BG, colors::TITLE_BAR_FG)
    } else {
        (colors::TITLE_BAR_INACTIVE_BG, colors::TITLE_BAR_INACTIVE_FG)
    };
    let maximize = if window.is_maximized() { RESTORE } else { MAXIMIZE };

    div()
        .debug_selector(|| "title-bar".into())
        .flex_none()
        .flex()
        .flex_row()
        .w_full()
        .h(px(TITLE_BAR_HEIGHT))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .border_b_1()
        .border_color(rgb(colors::BORDER))
        .child(
            div()
                .id("title-drag")
                .debug_selector(|| "title-drag".into())
                .window_control_area(WindowControlArea::Drag)
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .child(window.window_title()),
        )
        .child(caption_button("caption-min", MINIMIZE, WindowControlArea::Min, false))
        .child(caption_button("caption-max", maximize, WindowControlArea::Max, false))
        .child(caption_button("caption-close", CLOSE, WindowControlArea::Close, true))
}

fn caption_button(
    id: &'static str,
    glyph: &'static str,
    area: WindowControlArea,
    close: bool,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .window_control_area(area)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(CAPTION_BUTTON_WIDTH))
        .h_full()
        .font_family(ICON_FONT)
        .text_size(px(10.0))
        .hover(move |style| {
            if close {
                style
                    .bg(rgb(colors::CAPTION_CLOSE_HOVER_BG))
                    .text_color(rgb(colors::CAPTION_CLOSE_HOVER_FG))
            } else {
                style.bg(rgba(colors::CAPTION_HOVER_BG))
            }
        })
        .child(glyph)
}
```

`crates/ui/src/shell.rs`:
- Replace the whole `let title_bar = div() … ;` binding with `let title_bar = crate::title_bar::title_bar(window);` and drop `TITLE_BAR_HEIGHT` from the `layout` import.
- Replace `Shell::new` with:

```rust
impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The title bar dims when the window loses focus, and swaps the maximize glyph for the
        // restore glyph while maximized.
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_window_bounds(window, |_, _, cx| cx.notify())
            .detach();
        Self
    }
}
```

`crates/ui/src/lib.rs`: add `mod title_bar;` to the module list, and hide the system title bar:

```rust
                titlebar: Some(TitlebarOptions {
                    title: Some("xscode".into()),
                    // Drawn by title_bar.rs. The title is still the window's text, which the
                    // benchmark harness and the taskbar read.
                    appears_transparent: true,
                    ..Default::default()
                }),
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p ui`
Expect: 5 tests pass.

Then: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`.

- [ ] **Step 5: Check it by hand**

Run: `cargo run -p app`. Each must hold; note any that don't in the PR and stop to fix before committing:

| Check | Expect |
| --- | --- |
| Look | No system caption; 35 px bar, `xscode` centred, three glyphs at the right |
| Drag the bar | The window moves; drag to the screen top maximizes (Aero Snap) |
| Double-click the bar | Maximizes; again restores; glyph switches between maximize and restore |
| Hover maximize | Windows 11 snap layouts flyout appears |
| Hover close / others | Close turns red with a white glyph; others a light highlight |
| Minimize, Close buttons | Minimize goes to the taskbar; Close quits the app |
| Maximized | Title bar fully visible, not cut off at the top |
| Click another window | Title bar dims to `#1f1f1f` / `#9d9d9d` |
| Resize from every edge, including the top | Works |
| `& target\debug\bench.exe windows --title xscode` (build `bench` first if needed) | Lists the window: the harness still finds it |

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): draw a VS Code-style title bar with Windows caption buttons"
```

---

### Task 5: Reopen the window where it was closed

**Files:**
- Create: `crates/ui/src/window_state.rs`, `scripts/check-window-restore.ps1`
- Modify: `crates/ui/Cargo.toml`, `crates/ui/src/lib.rs`, `crates/app/src/main.rs`, `Cargo.lock`

**Interfaces:**
- Consumes: `state::{StateStore, WindowState, WindowMode, Rect, Display, restore, default_user_data_dir, MINIMUM_SIZE}` (Tasks 1–2); `shell::Shell` (Task 3).
- Produces:
  - `ui::RunOptions { pub user_data_dir: Option<PathBuf> }` (`Clone, Debug, Default, PartialEq, Eq`), `ui::run(options: RunOptions)`
  - `window_state::to_saved(bounds: WindowBounds, display: Option<String>) -> WindowState`, `window_state::to_window_bounds(&WindowState) -> WindowBounds`, `window_state::display_info(&dyn PlatformDisplay) -> state::Display`, `window_state::initial(store: Option<&StateStore>, cx: &App) -> (Option<WindowBounds>, Option<DisplayId>)`, `window_state::save_on_close(window: &mut Window, cx: &mut App, store: Rc<StateStore>)` (all crate-private)
  - `app` argument `--user-data-dir <dir>`
  - `scripts/check-window-restore.ps1 [-Exe <path>]`: exit 0 when both cases pass

- [ ] **Step 1: Write the failing tests**

`crates/ui/Cargo.toml`, under `[dependencies]`:

```toml
state.workspace = true
```

`crates/ui/src/window_state.rs`:

```rust
//! Restores the main window where it was closed, and saves its placement when it closes.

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
```

`crates/app/src/main.rs` becomes:

```rust
// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::PathBuf;

fn main() {
    ui::run(parse_args(std::env::args_os().skip(1)));
}

/// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
/// VS Code. Other arguments are ignored until the app opens folders.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> ui::RunOptions {
    let mut options = ui::RunOptions::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--user-data-dir" {
            options.user_data_dir = args.next().map(PathBuf::from);
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> ui::RunOptions {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_use_the_default_folder() {
        assert_eq!(parse(&[]), ui::RunOptions::default());
    }

    #[test]
    fn user_data_dir_is_taken_from_the_next_argument() {
        let options = parse(&["--user-data-dir", r"D:\bench\profiles\xscode", "ignored"]);
        assert_eq!(options.user_data_dir, Some(PathBuf::from(r"D:\bench\profiles\xscode")));
    }

    #[test]
    fn a_trailing_flag_without_a_value_is_ignored() {
        assert_eq!(parse(&["--user-data-dir"]).user_data_dir, None);
    }
}
```

In `crates/ui/src/lib.rs`, add `mod window_state;` to the module list.

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p ui -p app`
Expect: FAIL to compile: `to_saved`, `to_window_bounds` not found in `window_state`; `RunOptions` not found in `ui`.

- [ ] **Step 3: Implement**

`crates/ui/src/window_state.rs`, above the test module:

```rust
use std::rc::Rc;

use gpui::{App, Bounds, DisplayId, Pixels, PlatformDisplay, Window, WindowBounds, point, px, size};
use state::{Display, Rect, StateStore, WindowMode, WindowState};

pub fn to_saved(bounds: WindowBounds, display: Option<String>) -> WindowState {
    let (mode, bounds) = match bounds {
        WindowBounds::Windowed(bounds) => (WindowMode::Normal, bounds),
        WindowBounds::Maximized(bounds) => (WindowMode::Maximized, bounds),
        WindowBounds::Fullscreen(bounds) => (WindowMode::Fullscreen, bounds),
    };
    WindowState { mode, bounds: rect(bounds), display }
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

/// The display's UUID is its id: it survives restarts, unlike `DisplayId` (an `HMONITOR`).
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
    let primary = cx.primary_display().map(|display| display_info(display.as_ref()));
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
```

`crates/ui/src/lib.rs`: the whole file becomes:

```rust
//! Window, rendering, input and layout. The only crate that depends on GPUI.

mod colors;
mod layout;
mod shell;
mod title_bar;
mod window_state;

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{App, TitlebarOptions, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use state::StateStore;

use crate::shell::Shell;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunOptions {
    /// Where state is kept. `None` means `state::default_user_data_dir()`.
    pub user_data_dir: Option<PathBuf>,
}

/// Opens the main window and runs the event loop. Returns when the app quits.
pub fn run(options: RunOptions) {
    let store = open_store(options.user_data_dir).map(Rc::new);
    application().run(move |cx: &mut App| {
        let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds,
                display_id,
                // The benchmark harness (crates/bench) finds the window by this title.
                titlebar: Some(TitlebarOptions {
                    title: Some("xscode".into()),
                    // Drawn by title_bar.rs. The title is still the window's text, which the
                    // benchmark harness and the taskbar read.
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(
                    px(state::MINIMUM_SIZE.0),
                    px(state::MINIMUM_SIZE.1),
                )),
                ..Default::default()
            },
            move |window, cx| {
                if let Some(store) = store {
                    window_state::save_on_close(window, cx, store);
                }
                cx.new(|cx| Shell::new(window, cx))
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
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p ui -p app`
Expect: 6 `ui` tests and 3 `app` tests pass.

Then: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`.

- [ ] **Step 5: Write the end-to-end check**

`scripts/check-window-restore.ps1`:

```powershell
<#
.SYNOPSIS
Checks that the app reopens where it was closed (the P05 "done when").

.DESCRIPTION
Starts the app with a new, empty --user-data-dir, moves and resizes its window, closes it the way
the close button does (WM_CLOSE), starts it again and compares the placement Windows reports
(restore rectangle and maximized state). Then the same with the window maximized. Prints one PASS
or FAIL line per case and exits 1 on any FAIL.
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\debug\app.exe')
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class XsWin {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)]
    public struct WINDOWPLACEMENT {
        public int length; public int flags; public int showCmd;
        public POINT ptMinPosition; public POINT ptMaxPosition; public RECT rcNormalPosition;
    }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool GetWindowPlacement(IntPtr hWnd, ref WINDOWPLACEMENT placement);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
'@
# Per-monitor DPI aware (-4), so the numbers are device pixels on every display.
[void][XsWin]::SetProcessDpiAwarenessContext([IntPtr]-4)

$SW_MAXIMIZE = 3
$SW_SHOWMAXIMIZED = 3
$WM_CLOSE = 0x0010
$SWP_NOZORDER_NOACTIVATE = 0x0014
$Exe = (Resolve-Path $Exe).Path

function Start-App([string]$dataDir) {
    $p = Start-Process -FilePath $Exe -ArgumentList @('--user-data-dir', "`"$dataDir`"") -PassThru
    $deadline = (Get-Date).AddSeconds(30)
    while ($p.MainWindowHandle -eq [IntPtr]::Zero) {
        if ($p.HasExited) { throw "the app exited with code $($p.ExitCode) before showing a window" }
        if ((Get-Date) -gt $deadline) { throw 'no window within 30 s' }
        Start-Sleep -Milliseconds 100
        $p.Refresh()
    }
    Start-Sleep -Milliseconds 500
    $p
}

function Get-Placement([IntPtr]$hwnd) {
    $wp = New-Object XsWin+WINDOWPLACEMENT
    $wp.length = [Runtime.InteropServices.Marshal]::SizeOf($wp)
    if (-not [XsWin]::GetWindowPlacement($hwnd, [ref]$wp)) { throw 'GetWindowPlacement failed' }
    [pscustomobject]@{
        Maximized = $wp.showCmd -eq $SW_SHOWMAXIMIZED
        Left = $wp.rcNormalPosition.Left
        Top = $wp.rcNormalPosition.Top
        Right = $wp.rcNormalPosition.Right
        Bottom = $wp.rcNormalPosition.Bottom
    }
}

function Close-App($p) {
    [void][XsWin]::PostMessage($p.MainWindowHandle, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not $p.WaitForExit(10000)) { $p.Kill(); throw 'the app did not exit within 10 s of WM_CLOSE' }
}

$failures = 0
function Compare-Placement([string]$name, $closed, $reopened) {
    # Logical-pixel floats round-trip through device pixels: allow 2 px.
    $near = { param($a, $b) [Math]::Abs($a - $b) -le 2 }
    $same = ($closed.Maximized -eq $reopened.Maximized) -and
        (& $near $closed.Left $reopened.Left) -and (& $near $closed.Top $reopened.Top) -and
        (& $near $closed.Right $reopened.Right) -and (& $near $closed.Bottom $reopened.Bottom)
    if ($same) {
        Write-Host "PASS $name"
    } else {
        Write-Host "FAIL $name`n  closed:   $closed`n  reopened: $reopened"
        $script:failures++
    }
}

$dataDir = Join-Path ([IO.Path]::GetTempPath()) ("xscode-restore-" + [guid]::NewGuid())
$app = $null
try {
    $app = Start-App $dataDir
    [void][XsWin]::SetWindowPos($app.MainWindowHandle, [IntPtr]::Zero, 200, 150, 1000, 700, $SWP_NOZORDER_NOACTIVATE)
    Start-Sleep -Milliseconds 500
    $closed = Get-Placement $app.MainWindowHandle
    Close-App $app
    $app = Start-App $dataDir
    Compare-Placement 'moved and resized window' $closed (Get-Placement $app.MainWindowHandle)

    [void][XsWin]::ShowWindow($app.MainWindowHandle, $SW_MAXIMIZE)
    Start-Sleep -Milliseconds 500
    $closed = Get-Placement $app.MainWindowHandle
    Close-App $app
    $app = Start-App $dataDir
    Compare-Placement 'maximized window' $closed (Get-Placement $app.MainWindowHandle)
    Close-App $app
    $app = $null
} finally {
    if ($app -and -not $app.HasExited) { $app.Kill() }
    Remove-Item -Recurse -Force $dataDir -ErrorAction SilentlyContinue
}
if ($failures -gt 0) { exit 1 }
```

- [ ] **Step 6: Watch the check fail without persistence, then pass**

To see the check catch a missing save: in `crates/ui/src/lib.rs` temporarily replace the line `if let Some(store) = store {` with `if let Some(store) = store.filter(|_| false) {`.

Run: `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`
Expect: `FAIL moved and resized window` (the reopened window is at the default place), exit code 1.

Revert that line, then run the same two commands.
Expect: `PASS moved and resized window`, `PASS maximized window`, exit code 0.

Also by hand, with `cargo run -p app`:
- Move the window to a second monitor if there is one, close, reopen: it opens on that monitor.
- Close with Alt+F4: reopens there too.
- `%LOCALAPPDATA%\xscode\state.redb` exists.
- Start a second `cargo run -p app` while one is open: it opens (at the default place) and stderr says `window placement will not be saved: …`.

- [ ] **Step 7: Commit**

```powershell
git add crates/ui crates/app scripts/check-window-restore.ps1 Cargo.lock
git commit -m "feat(ui): reopen the window where it was closed"
```

---

### Task 6: Patch GPUI so idle windows get no vsync ticks, and measure

**Files:**
- Create: `vendor/gpui_platform_windows/**` (copy), `vendor/gpui_platform_windows/src/frame_demand.rs`, `vendor/gpui_platform_windows/PATCHES.md`
- Modify: `Cargo.toml` (`exclude`, `[patch.crates-io]`), `Cargo.lock`, `vendor/gpui_platform_windows/src/{gpui_platform_windows,platform,window,events}.rs`, `crates/bench/scenarios.example.json`; outside the repo: `D:\bench\p04.json`

**Interfaces:**
- Consumes: GPUI 0.3.0's `PlatformWindow::frame_waker() -> Option<Rc<dyn Fn()>>` hook (GPUI calls it when a window becomes dirty or a throttled frame must retry, `gpui-0.3.0/src/window.rs:177-248`); the app from Task 5 as the thing measured.
- Produces:
  - In the vendored crate (crate-private): `FrameDemand` (`Default`) with `wake(&self)`, `did_present(&self)`, `take_tick(&self) -> bool`; `register_vsync_thread()`, `unpark_vsync_thread()`, `IDLE_POLL: Duration` (250 ms)
  - Results files `D:\bench\results\p05-before.jsonl`, `D:\bench\results\p05-after.jsonl` (outside the repo), read in Task 7

- [ ] **Step 1: Point the benchmark at its own user data folder, and measure before the patch**

`D:\bench\p04.json`, the `xscode-app` scenario gets args (so runs never touch the real `%LOCALAPPDATA%\xscode`):

```json
    {
      "name": "xscode-app",
      "exe": "D:\\repos\\xscode\\target\\release\\app.exe",
      "args": ["--user-data-dir", "D:\\bench\\profiles\\xscode\\user-data"],
      "title": "xscode"
    },
```

Make the same change in `crates/bench/scenarios.example.json`.

Close other programs, plug the laptop in, then:

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p04.json --scenario xscode-app --out D:\bench\results\p05-before.jsonl
& $bench idle --config D:\bench\p04.json --scenario xscode-app --out D:\bench\results\p05-before.jsonl
& $bench report D:\bench\results\p05-before.jsonl
```

Expect: idle CPU around P04's 0.72 % of a core or above (the window now has more to draw). Write the report table down; Task 7 needs it.

- [ ] **Step 2: Vendor the crate unchanged, and commit that alone**

```powershell
$src = Join-Path $env:USERPROFILE '.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\gpui_platform_windows-0.3.0'
New-Item -ItemType Directory -Force vendor | Out-Null
Copy-Item -Recurse $src vendor\gpui_platform_windows
Remove-Item vendor\gpui_platform_windows\Cargo.lock, vendor\gpui_platform_windows\.cargo_vcs_info.json, vendor\gpui_platform_windows\.cargo-ok -ErrorAction SilentlyContinue
```

Root `Cargo.toml`: extend `exclude` and add the patch after `[workspace.dependencies]`:

```toml
# Reference checkouts contain Cargo manifests of their own; vendor holds patched dependencies.
exclude = [".opensrc", "vendor"]
```

```toml
# GPUI's Windows backend, patched: idle windows get no vsync ticks (P05). What changed, and when
# to drop it: vendor/gpui_platform_windows/PATCHES.md.
[patch.crates-io]
gpui_platform_windows = { path = "vendor/gpui_platform_windows" }
```

Run: `cargo build -p app`
Then: `git diff Cargo.lock`
Expect: only the `gpui_platform_windows` entry changes (its `source` and `checksum` lines go away). Any other change means the copy's `Cargo.toml` resolved differently: stop and compare it with the registry copy.

Run: `cargo fmt --all --check` (`--all` also formats local path dependencies, so CI's fmt job covers `vendor/`; upstream's code already passes with our `rustfmt.toml`, checked 2026-12-15), `cargo deny check bans licenses sources`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

```powershell
git add vendor Cargo.toml Cargo.lock
git commit -m "build: vendor gpui_platform_windows 0.3.0 unchanged"
```

- [ ] **Step 3: Write the failing tests**

`vendor/gpui_platform_windows/src/gpui_platform_windows.rs`: add `mod frame_demand;` after `mod events;` and `pub(crate) use frame_demand::*;` after `pub(crate) use events::*;`.

`vendor/gpui_platform_windows/src/frame_demand.rs`:

```rust
// Added by xscode (P05); not in upstream gpui_platform_windows 0.3.0. See PATCHES.md.

//! Which windows need vsync ticks.
//!
//! Upstream invalidates every window at every vsync, so an idle window still gets a `WM_PAINT`
//! 60 or more times a second and the UI thread wakes for each. This keeps the rule of GPUI's
//! macOS backend (`gpui_platform_apple::display_link::FrameDemand`): a window gets ticks only
//! while GPUI asks for frames or has just presented one, and the vsync thread sleeps while no
//! window needs any.

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn an_idle_window_gets_no_ticks() {
        assert!(!FrameDemand::default().take_tick());
    }

    #[test]
    fn a_wake_gives_one_tick() {
        let demand = FrameDemand::default();
        demand.wake();
        assert!(demand.take_tick());
        assert!(!demand.take_tick());
    }

    #[test]
    fn a_presented_frame_gives_one_more_tick() {
        let demand = FrameDemand::default();
        demand.did_present();
        assert!(demand.take_tick());
        assert!(!demand.take_tick());
    }

    #[test]
    fn a_wake_unparks_the_vsync_thread() {
        let (registered, wait) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            register_vsync_thread();
            registered.send(()).unwrap();
            let start = Instant::now();
            std::thread::park_timeout(Duration::from_secs(10));
            start.elapsed()
        });
        wait.recv().unwrap();
        FrameDemand::default().wake();
        assert!(thread.join().unwrap() < Duration::from_secs(5));
    }
}
```

- [ ] **Step 4: Run it, confirm it fails**

Run: `cargo test -p gpui_platform_windows --lib frame_demand`
Expect: FAIL to compile: `FrameDemand`, `register_vsync_thread`, `Duration` not found.

- [ ] **Step 5: Implement `frame_demand.rs`**

Insert above the test module:

```rust
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::Thread;
use std::time::Duration;

/// How often a sleeping vsync thread still wakes, to notice windows that become presentable and
/// a lost GPU device (upstream checks both once per vsync).
pub(crate) const IDLE_POLL: Duration = Duration::from_millis(250);

/// One window's demand for frames. Shared by the window (UI thread), GPUI's frame waker and the
/// vsync thread.
#[derive(Default)]
pub(crate) struct FrameDemand {
    /// GPUI asked for a frame since the last tick.
    woken: AtomicBool,
    /// The window presented a frame since the last tick.
    presented: AtomicBool,
}

impl FrameDemand {
    /// GPUI wants a frame: the window became dirty, or a throttled frame must be retried.
    pub(crate) fn wake(&self) {
        self.woken.store(true, Ordering::Release);
        unpark_vsync_thread();
    }

    /// The window drew a frame. It gets one more tick, in case GPUI wants the next one.
    pub(crate) fn did_present(&self) {
        self.presented.store(true, Ordering::Release);
        unpark_vsync_thread();
    }

    /// For the vsync thread, once per window per vsync: whether to invalidate the window.
    pub(crate) fn take_tick(&self) -> bool {
        let woken = self.woken.swap(false, Ordering::AcqRel);
        let presented = self.presented.swap(false, Ordering::AcqRel);
        woken || presented
    }
}

/// The running vsync thread. A restarted thread (after a GPU device change) replaces the old one,
/// which exits at its next tick.
static VSYNC_THREAD: Mutex<Option<Thread>> = Mutex::new(None);

/// Called by the vsync thread when it starts.
pub(crate) fn register_vsync_thread() {
    *VSYNC_THREAD.lock().unwrap_or_else(|err| err.into_inner()) = Some(std::thread::current());
}

/// Wakes the vsync thread if it sleeps. Cheap when it doesn't: `unpark` only sets a token.
pub(crate) fn unpark_vsync_thread() {
    if let Some(thread) = VSYNC_THREAD
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .as_ref()
    {
        thread.unpark();
    }
}
```

Run: `cargo test -p gpui_platform_windows --lib frame_demand`
Expect: 4 tests pass.

- [ ] **Step 6: Wire it in**

`vendor/gpui_platform_windows/src/window.rs`:
- In `pub struct WindowsWindowState`, after `pub frame_signal: Arc<PlatformFrameSignal>,` add:

```rust
    /// xscode: whether the vsync thread should tick this window (frame_demand.rs).
    pub frame_demand: Arc<FrameDemand>,
```

- In `WindowsWindowState::new`, after `frame_signal: Arc::new(PlatformFrameSignal::new()),` add `frame_demand: Arc::new(FrameDemand::default()),`.
- In `impl PlatformWindow for WindowsWindow`, add next to `fn on_request_frame`:

```rust
    // xscode: GPUI calls this when the window needs a frame; without it (upstream) the vsync
    // thread ticks every window all the time.
    fn frame_waker(&self) -> Option<Rc<dyn Fn()>> {
        let demand = self.state.frame_demand.clone();
        Some(Rc::new(move || demand.wake()))
    }
```

- In `fn draw(&self, scene: &Scene)`, after the `.draw(…).log_err();` statement add:

```rust
        // xscode: one more tick after a frame, in case GPUI wants the next (frame_demand.rs).
        self.state.frame_demand.did_present();
```

`vendor/gpui_platform_windows/src/platform.rs`:
- `struct TrackedWindow`: add the field

```rust
    /// xscode: whether this window wants vsync ticks (frame_demand.rs).
    demand: Arc<FrameDemand>,
```

- In `fn open_window`, in the `TrackedWindow { … }` literal, add `demand: window.state.frame_demand.clone(),`.
- In `fn begin_vsync_thread`, the thread body becomes (unchanged lines kept as they are; the changes are `register_vsync_thread()`, `ticking`, the `take_tick` check and the `park_timeout`):

```rust
            .spawn(move || {
                // xscode: frame_demand.rs wakes this thread when a window wants frames.
                register_vsync_thread();
                let vsync_provider = VSyncProvider::new();
                loop {
                    let signal_source = vsync_provider.wait_for_vsync();
                    let signal_at = PlatformFrameSignal::capture(gpui_scheduler::Instant::now);
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    if let Err(err) = device_monitor() {
                        panic!("Device lost: {err}");
                    }
                    let Some(all_windows) = all_windows.upgrade() else {
                        break;
                    };
                    let mut ticking = false;
                    for hwnd in all_windows.read().iter() {
                        let presentable = is_window_presentable(hwnd.as_raw());
                        if hwnd.presentable.swap(presentable, Ordering::Relaxed) != presentable {
                            unsafe {
                                PostMessageW(
                                    Some(hwnd.as_raw()),
                                    WM_GPUI_PRESENTABILITY_CHANGED,
                                    WPARAM(validation_number),
                                    LPARAM(0),
                                )
                            }
                            .log_err();
                        }
                        // xscode: only windows that want frames get a WM_PAINT.
                        if !hwnd.demand.take_tick() {
                            continue;
                        }
                        ticking = true;
                        if let Some(signal_at) = signal_at {
                            if presentable {
                                hwnd.frame_signal.record(signal_at, signal_source);
                            } else {
                                // Hidden, minimized or cloaked windows may not
                                // paint until shown, so don't latch a signal.
                                hwnd.frame_signal.take();
                            }
                        }
                        unsafe {
                            RedrawWindow(Some(hwnd.as_raw()), None, None, RDW_INVALIDATE)
                                .ok()
                                .log_err();
                        }
                    }
                    // xscode: nothing to draw; sleep until a window wants frames.
                    if !ticking {
                        std::thread::park_timeout(IDLE_POLL);
                    }
                }
            })
```

(The `unsafe` blocks are upstream's, moved unchanged.)
- In `fn detach_gpu` and in `impl Drop for WindowsPlatform`, right after each `stop.store(true, Ordering::Release);` add:

```rust
            // xscode: a sleeping vsync thread must see the stop now (frame_demand.rs).
            unpark_vsync_thread();
```

`vendor/gpui_platform_windows/src/events.rs`, in `fn draw_window`, the re-entrant branch: replace the comment and add the wake before `ValidateRect`:

```rust
            // Validate the region so a nested message pump doesn't keep
            // re-dispatching WM_PAINT for the still-invalid region in a busy
            // loop until the in-progress draw unwinds. xscode: the vsync thread
            // only re-invalidates windows that want frames (frame_demand.rs),
            // so ask for one; the deferred frame is drawn at most one vsync late.
            self.state.frame_demand.wake();
            unsafe { ValidateRect(Some(handle), None).ok().log_err() };
```

- [ ] **Step 7: Run everything**

Run: `cargo fmt --all --check`, `cargo test -p gpui_platform_windows --lib frame_demand` (4 pass), `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build -p app`, `pwsh -NoProfile -File scripts/check-window-restore.ps1` (both PASS).

By hand, `cargo run -p app`. Each must hold; if one doesn't, stop and debug before measuring (`systematic-debugging`):

| Check | Expect |
| --- | --- |
| Hover the caption buttons quickly in and out | Highlight follows with no lag or stuck highlight |
| Resize from an edge, continuously | Content keeps up, no black or stale areas |
| Maximize, restore, minimize, restore from taskbar | Repaints correctly each time |
| Win+Tab, switch virtual desktop and back | Window content shows, not blank |
| Click another window and back | Title bar dims and brightens |
| Task Manager, Details, CPU column with the window idle | 0 most of the time |

- [ ] **Step 8: Write `PATCHES.md` and commit**

`vendor/gpui_platform_windows/PATCHES.md`:

```markdown
# Local patch to gpui_platform_windows 0.3.0

Upstream: crates.io `gpui_platform_windows` 0.3.0 (zed-industries/zed, commit
`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`, `crates/gpui_platform_windows`), Apache-2.0
(`LICENSE-APACHE`). Used through `[patch.crates-io]` in the workspace `Cargo.toml`.

## What changed (P05, 2026-12-15)

Idle windows get no vsync ticks. Upstream's vsync thread calls `RedrawWindow` on every window at
every vsync, so an idle window costs a `WM_PAINT` and a UI-thread wake-up 60+ times a second.
GPUI's macOS backend pauses instead after a tick in which GPUI neither presented nor asked for a
frame, and wakes through `PlatformWindow::frame_waker`. This patch does the same on Windows:

- `src/frame_demand.rs` (new): `FrameDemand` per window; the vsync thread's registration and
  wake-up.
- `src/window.rs`: `WindowsWindowState::frame_demand`; `frame_waker()` implemented;
  `draw()` records a presented frame.
- `src/platform.rs`: `TrackedWindow::demand`; the vsync thread ticks only windows that want
  frames and sleeps (250 ms poll) when none do; stopping it unparks it.
- `src/events.rs`: a deferred re-entrant draw asks for a frame.

Every changed place is marked with an `xscode:` comment.

## Upgrading GPUI

1. Copy the new version's crate over this folder, then re-apply the `xscode:` changes (diff this
   folder against the 0.3.0 registry copy to get them).
2. If upstream implements `frame_waker` for Windows itself, delete this folder and the
   `[patch.crates-io]` entry instead.
3. Re-run the idle benchmark (`docs/reference/benchmarks.md`) to confirm.
```

```powershell
git add vendor Cargo.toml Cargo.lock crates/bench/scenarios.example.json
git commit -m "perf(gpui): stop vsync redraws of idle windows on Windows"
```

- [ ] **Step 9: Measure after the patch**

Same conditions as Step 1:

```powershell
cargo build --release -p app
& $bench startup --config D:\bench\p04.json --scenario xscode-app --out D:\bench\results\p05-after.jsonl
& $bench idle --config D:\bench\p04.json --scenario xscode-app --out D:\bench\results\p05-after.jsonl
& $bench report D:\bench\results\p05-after.jsonl
```

Expect: idle CPU at most 0.59 % of a core (this repo's target), and well below Step 1. Startup to window at most 3860 ms; idle memory at most 279 MiB.

If idle CPU is still above 0.59 %: do not loosen the target and do not continue to Task 7. Use `systematic-debugging`: sample the idle process (Windows Performance Analyzer, or `bench sample --matches app.exe --table` twice 60 s apart) to find which thread still wakes, and report to the user with the numbers.

---

### Task 7: Results in the design document, and the PR

**Files:**
- Modify: `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md`

**Interfaces:**
- Consumes: the `bench report` tables from Task 6 Steps 1 and 9; everything above.
- Produces: the updated design document; a pushed branch and an open PR.

- [ ] **Step 1: Update the design document**

In `## Baselines and targets`, the VS Code table: rename the row `| Our app today (empty window) | …` to `| Our app, P04 (empty window) | …` (numbers unchanged) and add below it, with the medians from Task 6 Step 9 (`–` where the table has `–` for our app):

```markdown
| Our app, P05 (window shell, patched GPUI) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

Replace the paragraph's last two sentences ("Today's empty window already idles at 0.72 % … worth checking in P05.") with, filling in the two measured numbers:

```markdown
P04's empty window idled at 0.72 % of a core, above this repo's CPU target. P05 found why: GPUI's Windows backend redrew every window at every vsync, idle or not (`inactive_frame_interval` only spaces out frames a window asks for). A patched copy of `gpui_platform_windows` in `vendor/` stops the ticks while a window is idle, as GPUI's macOS backend does: the P05 window shell idles at <before> % without the patch and <after> % with it.
```

In `### Crates`, add a row after `backend`:

```markdown
| `state` | App state kept between runs: window placement (P05); later recent projects and the local history index | `redb` | App |
```

In `### UI and platform`, the GPUI row's notes: append `; the Windows backend is patched in `vendor/gpui_platform_windows` (see its `PATCHES.md`)`.

In `### Core and concurrency`, replace the `Paths and folders` row with:

```markdown
| Paths and folders | `dunce` | Clean Windows paths. State lives in `%LOCALAPPDATA%\<app>` (or `--user-data-dir`), read from the environment: `directories` would bring in `option-ext` (MPL-2.0), which `deny.toml` does not allow |
```

In `### Risks`, the GPUI row's mitigation becomes: `Pin a commit. Upgrade deliberately, not continuously. Keep local patches few, each documented in its PATCHES.md, and offer them upstream.`

`docs/reference/benchmarks.md`, `## Re-running in later phases`: add after the first paragraph:

```markdown
The `xscode-app` scenario passes `--user-data-dir D:\bench\profiles\xscode\user-data`, so runs
never read or write the app's real state. Since P05 the window reopens where it was last closed
in that folder; the harness ends the app with `taskkill /F`, which saves nothing, so the placement
stays as it was first saved.
```

- [ ] **Step 2: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 3: Commit, push, open the PR**

```powershell
git add "docs/design/XSCode design document.md" docs/reference/benchmarks.md
git commit -m "docs: record the P05 window shell results and the GPUI patch"
git push -u origin feat/p05-window-shell
```

Open the PR with `gh pr create` (use the `writing-commits-and-prs` skill for the title and body). The body names: what the window now does, the restore check and how to run it, the before/after idle numbers, the vendored GPUI patch and its `PATCHES.md`, and the hand checks from Tasks 4 and 6 with their results. Wait for CI (fmt, linux, windows, deny) to be green. Do not merge: ask the user.

## Self-review (2026-12-15)

1. **Spec coverage.** "GPUI window": Tasks 3–5. "Empty layout regions": Task 3 (regions), Task 4 (title bar, per the user's decision). "Window size and position restored": Tasks 1, 2, 5; maximized, full screen and display included. "Done when the window reopens where it was closed": `scripts/check-window-restore.ps1`, Task 5 Steps 5–6, and again in Tasks 6 and 7. Baselines note ("worth checking in P05"): Task 6, with the cause found during planning and the user's decision to patch. "Phases that touch rendering … re-run the benchmarks": Task 6 Steps 1 and 9. "Updates this document when it changes a design decision": Task 7 (new crate, GPUI patch, no `directories`). "Ships with its tests": every task.
2. **Placeholders.** None in the steps. The `<…>` values in Task 7 Step 1 are measurements taken in Task 6, named by step.
3. **Names.** `StateStore::{open, load_window, save_window}`, `state::{restore, validate, default_state, default_user_data_dir, MINIMUM_SIZE}`, `window_state::{to_saved, to_window_bounds, display_info, initial, save_on_close}`, `Shell::new`, `title_bar::title_bar`, `Sizes::for_window`, `FrameDemand::{wake, did_present, take_tick}`, `register_vsync_thread`, `unpark_vsync_thread`, `IDLE_POLL`, debug selectors: used with the same names in every task.
4. **Order.** Tasks 1→2→5 build the state path; 3→4→5 the window; Task 6 needs the finished app to measure and is independent of the patch's correctness until Step 7; Task 7 needs Task 6's numbers.
