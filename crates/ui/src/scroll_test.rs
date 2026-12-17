//! Scrolls the editor a fixed distance every frame and reports how evenly the frames came:
//! `cargo run --release -p ui --example scroll`.

use std::time::{Duration, Instant};

use gpui::{App, Entity, Window};

use crate::editor_view::EditorView;

/// Three lines per frame: a fast flick of the wheel, with new lines to shape in every frame.
const STEP: f64 = 57.0;
/// Opening the window and drawing each glyph for the first time are not scrolling.
const WARM_UP_FRAMES: usize = 60;

struct Run {
    view: Entity<EditorView>,
    duration: Duration,
    step: f64,
    warm_up: usize,
    started: Instant,
    last: Instant,
    intervals: Vec<Duration>,
}

/// Scrolls up and down for `duration`, prints the report and quits the app.
pub fn start(view: Entity<EditorView>, duration: Duration, window: &Window) {
    let now = Instant::now();
    let run = Run {
        view,
        duration,
        step: STEP,
        warm_up: WARM_UP_FRAMES,
        started: now,
        last: now,
        intervals: Vec::new(),
    };
    window.on_next_frame(move |window, cx| run.frame(window, cx));
}

impl Run {
    fn frame(mut self, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        if self.warm_up > 0 {
            self.warm_up -= 1;
            self.started = now;
        } else {
            self.intervals.push(now - self.last);
        }
        self.last = now;
        if now - self.started >= self.duration {
            match Report::new(self.intervals, window.refresh_interval(cx)) {
                Some(report) => report.print(),
                None => println!("no frames were drawn"),
            }
            cx.quit();
            return;
        }
        let step = self.step;
        if !self
            .view
            .update(cx, |view, cx| view.scroll_by(0.0, step, cx))
        {
            self.step = -step;
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
    }
}

struct Report {
    frames: usize,
    refresh: Duration,
    median: Duration,
    p99: Duration,
    worst: Duration,
    late: usize,
}

impl Report {
    /// Without a known refresh interval, the median stands in for it.
    fn new(mut intervals: Vec<Duration>, refresh: Option<Duration>) -> Option<Self> {
        intervals.sort_unstable();
        let frames = intervals.len();
        let worst = *intervals.last()?;
        let median = intervals[frames / 2];
        let refresh = refresh.unwrap_or(median);
        Some(Self {
            frames,
            refresh,
            median,
            p99: intervals[(frames * 99 / 100).min(frames - 1)],
            worst,
            late: intervals.iter().filter(|i| **i > refresh * 3 / 2).count(),
        })
    }

    fn is_smooth(&self) -> bool {
        self.late * 100 <= self.frames
    }

    fn print(&self) {
        println!(
            "{} frames, refresh {:.1?}: median {:.1?}, p99 {:.1?}, worst {:.1?}, {} late: {}",
            self.frames,
            self.refresh,
            self.median,
            self.p99,
            self.worst,
            self.late,
            if self.is_smooth() {
                "smooth"
            } else {
                "NOT SMOOTH"
            }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_over_one_and_a_half_refreshes_are_late() {
        let ms = Duration::from_millis;
        let mut intervals = vec![ms(10); 98];
        intervals.extend([ms(15), ms(16)]);
        let report = Report::new(intervals, Some(ms(10))).unwrap();
        assert_eq!(report.frames, 100);
        assert_eq!(report.median, ms(10));
        assert_eq!(report.worst, ms(16));
        assert_eq!(report.late, 1);
        assert!(report.is_smooth());
    }

    #[test]
    fn more_than_one_percent_late_is_not_smooth() {
        let ms = Duration::from_millis;
        let mut intervals = vec![ms(10); 98];
        intervals.extend([ms(30), ms(30)]);
        assert!(!Report::new(intervals, None).unwrap().is_smooth());
    }

    #[test]
    fn no_frames_give_no_report() {
        assert!(Report::new(Vec::new(), None).is_none());
    }
}
