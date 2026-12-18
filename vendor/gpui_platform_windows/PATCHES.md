# Local patches to gpui_platform_windows 0.3.0

Upstream: crates.io `gpui_platform_windows` 0.3.0 (zed-industries/zed, commit
`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`, `crates/gpui_platform_windows`), Apache-2.0
(`LICENSE-APACHE`). Used through `[patch.crates-io]` in the workspace `Cargo.toml`.

## What changed (P05, 2026-12-15)

Idle windows get no vsync ticks. Upstream's vsync thread calls `RedrawWindow` on every window at
every vsync, so an idle window costs a `WM_PAINT` and a UI-thread wake-up 60+ times a second.
GPUI's macOS backend pauses instead after a tick in which GPUI neither presented nor asked for a
frame, and wakes through `PlatformWindow::frame_waker`. This patch does the same on Windows:

- `src/frame_demand.rs` (new): `FrameDemand` per window; the vsync thread's registration (by
  the spawning code, so a late-starting old thread can't take over after a GPU restart) and
  wake-up.
- `src/window.rs`: `WindowsWindowState::frame_demand`; `frame_waker()` implemented;
  `draw()` records a presented frame.
- `src/platform.rs`: `TrackedWindow::demand`; the vsync thread ticks only windows that want
  frames and sleeps (250 ms poll) when none do; stopping it unparks it.
- `src/events.rs`: a deferred re-entrant draw asks for a frame. A touchpad pointer hit test asks
  for a frame, and so does each draw while a gesture runs or coasts: DirectManipulation is only
  pumped in `draw_window`, which upstream reached every vsync.
- `src/direct_manipulation.rs`: tracks whether a gesture is running or coasting.

While every window is idle, the vsync thread wakes every 250 ms instead of every vsync. Two
upstream checks run at that pace then: presentability (minimized, hidden or cloaked), reported to
GPUI's visibility observers up to 250 ms late (rendering does not wait on it), and device loss.

A window put at its first placement on a display with another scale than the primary one keeps
its size (P15, 2026-12-18). The placement is already in that display's pixels, but moving there
from the primary display, where `CreateWindowExW` put it, sends `WM_DPICHANGED`, and upstream
applied its suggested rect: the window grew by the ratio of the scales at every start.

- `src/window.rs`: `WindowsWindowState::placing`, set by `place` around `SetWindowPlacement`.
- `src/events.rs`: `handle_dpi_changed_msg` keeps the window's rect while `placing` is set, and
  takes the new scale.

Every changed place is marked with an `xscode:` comment.

## Upgrading GPUI

1. Copy the new version's crate over this folder, then re-apply the `xscode:` changes (diff this
   folder against the 0.3.0 registry copy to get them).
2. If upstream implements `frame_waker` for Windows itself, delete this folder and the
   `[patch.crates-io]` entry instead.
3. Re-run the idle benchmark (`docs/reference/benchmarks.md`) to confirm.
