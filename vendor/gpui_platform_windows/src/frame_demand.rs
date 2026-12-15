// Added by xscode (P05); not in upstream gpui_platform_windows 0.3.0. See PATCHES.md.

//! Which windows need vsync ticks.
//!
//! Upstream invalidates every window at every vsync, so an idle window still gets a `WM_PAINT`
//! 60 or more times a second and the UI thread wakes for each. This keeps the rule of GPUI's
//! macOS backend (`gpui_platform_apple::display_link::FrameDemand`): a window gets ticks only
//! while GPUI asks for frames or has just presented one, and the vsync thread sleeps while no
//! window needs any.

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

/// Called by the code that spawns the vsync thread, with its handle, right after spawning it.
/// Not by the thread itself: after a quick detach and attach, an old thread that starts late
/// would replace the new one, then exit.
pub(crate) fn register_vsync_thread(thread: Thread) {
    *VSYNC_THREAD.lock().unwrap_or_else(|err| err.into_inner()) = Some(thread);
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
        let (started, wait) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            started.send(()).unwrap();
            let start = Instant::now();
            std::thread::park_timeout(Duration::from_secs(10));
            start.elapsed()
        });
        register_vsync_thread(thread.thread().clone());
        wait.recv().unwrap();
        FrameDemand::default().wake();
        assert!(thread.join().unwrap() < Duration::from_secs(5));
    }
}
