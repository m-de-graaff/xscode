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
