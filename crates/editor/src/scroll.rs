//! The scroll position. Follows VS Code 1.150.0's `src/vs/base/common/scrollable.ts`,
//! `src/vs/editor/common/viewLayout/viewLayout.ts` and the wheel handling in
//! `src/vs/base/browser/ui/scrollbar/scrollableElement.ts`.

use std::ops::Range;

/// Pixels per line of wheel movement. VS Code scrolls 50 px per notch, and a notch is 3 lines
/// unless the user changed that in Windows.
const WHEEL_LINE: f64 = 50.0 / 3.0;

/// The number of lines per notch that stands for "one screen at a time" in Windows' mouse settings
/// (`WHEEL_PAGESCROLL`). GPUI passes it on as if it were a number of lines.
const WHEEL_PAGE: f64 = u32::MAX as f64;
/// More lines than any other setting gives, and less than a small part of a notch does with
/// `WHEEL_PAGE`.
const MAX_WHEEL_LINES: f64 = 1e6;

/// `editor.fastScrollSensitivity`.
const FAST_SCROLL: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollSize {
    pub view_width: f64,
    pub view_height: f64,
    pub content_width: f64,
    pub content_height: f64,
}

/// How far the content is scrolled, in pixels. `f64`, because `f32` skips pixels in a file of
/// about a million lines.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scroll {
    size: ScrollSize,
    left: f64,
    top: f64,
}

impl Scroll {
    pub fn left(&self) -> f64 {
        self.left
    }

    pub fn top(&self) -> f64 {
        self.top
    }

    pub fn size(&self) -> ScrollSize {
        self.size
    }

    /// Keeps the position, unless it is now past the end.
    pub fn set_size(&mut self, size: ScrollSize) {
        self.size = size;
        self.scroll_to(self.left, self.top);
    }

    /// Moves to the nearest position that exists. Returns whether anything moved.
    pub fn scroll_to(&mut self, left: f64, top: f64) -> bool {
        let before = (self.left, self.top);
        let size = self.size;
        self.left = left.min(size.content_width - size.view_width).max(0.0);
        self.top = top.min(size.content_height - size.view_height).max(0.0);
        before != (self.left, self.top)
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) -> bool {
        self.scroll_to(self.left + dx, self.top + dy)
    }
}

/// The position nearest to `position` that shows `target` in a view of this size. A target that does
/// not fit is shown from its start.
pub fn reveal(position: f64, view: f64, target: Range<f64>) -> f64 {
    if target.start < position || target.end - target.start > view {
        target.start
    } else {
        position.max(target.end - view)
    }
}

/// How fast to scroll while the mouse selects outside the view, in lines per second. Both numbers
/// are in lines. VS Code's `TopBottomDragScrollingOperation` in
/// `src/vs/editor/browser/controller/dragScrolling.ts`.
pub fn drag_scroll_speed(distance: f64, view: f64) -> f64 {
    if distance <= 1.5 {
        (view * (1.0 + distance)).max(30.0)
    } else if distance <= 3.0 {
        (view * (2.0 + distance)).max(60.0)
    } else {
        (view * (7.0 + distance)).max(200.0)
    }
}

/// The lines at least partly in view. Lines start at 1; the end is not included.
pub fn visible_lines(scroll: &Scroll, line_height: f64, line_count: usize) -> Range<usize> {
    let first = (scroll.top / line_height).floor() as usize + 1;
    let last = ((scroll.top + scroll.size.view_height) / line_height).ceil() as usize;
    first..last.min(line_count) + 1
}

/// The pixels for a wheel movement that Windows gives in lines. `view` is the size of the view in
/// the same direction, for wheels that scroll a screen per notch.
pub fn wheel_pixels(lines: f64, view: f64) -> f64 {
    if lines.abs() > MAX_WHEEL_LINES {
        lines / WHEEL_PAGE * view
    } else {
        lines * WHEEL_LINE
    }
}

/// How far to scroll for a wheel or touchpad movement in pixels: only along the axis that moved
/// most, and faster with Alt held.
pub fn wheel_scroll(dx: f64, dy: f64, fast: bool) -> (f64, f64) {
    let speed = if fast { -FAST_SCROLL } else { -1.0 };
    if dy.abs() >= dx.abs() {
        (0.0, dy * speed)
    } else {
        (dx * speed, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scroll(content_width: f64, content_height: f64) -> Scroll {
        let mut scroll = Scroll::default();
        scroll.set_size(ScrollSize {
            view_width: 100.0,
            view_height: 50.0,
            content_width,
            content_height,
        });
        scroll
    }

    #[test]
    fn stays_within_the_content() {
        let mut scroll = scroll(300.0, 1000.0);
        assert!(scroll.scroll_by(-5.0, 20.0));
        assert_eq!((scroll.left(), scroll.top()), (0.0, 20.0));
        assert!(scroll.scroll_to(1e12, 1e12));
        assert_eq!((scroll.left(), scroll.top()), (200.0, 950.0));
        assert!(!scroll.scroll_by(1.0, 1.0), "already at the end");
    }

    #[test]
    fn shrinking_content_moves_the_position_back() {
        let mut scroll = scroll(300.0, 1000.0);
        scroll.scroll_to(200.0, 950.0);
        scroll.set_size(ScrollSize {
            content_width: 50.0,
            content_height: 500.0,
            ..scroll.size()
        });
        assert_eq!((scroll.left(), scroll.top()), (0.0, 450.0));
    }

    #[test]
    fn visible_lines_include_partly_visible_ones() {
        let mut scroll = scroll(100.0, 1000.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 1..6);
        scroll.scroll_to(0.0, 5.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 1..7);
        scroll.scroll_to(0.0, 10.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 2..7);
        assert_eq!(
            visible_lines(&scroll, 10.0, 3),
            2..4,
            "stops at the last line"
        );
    }

    #[test]
    fn every_pixel_counts_in_a_huge_file() {
        let mut scroll = scroll(100.0, 27_000_000.0);
        scroll.scroll_to(0.0, 20_000_001.0);
        assert_eq!(scroll.top(), 20_000_001.0);
    }

    #[test]
    fn a_wheel_notch_is_50_pixels_or_one_screen() {
        assert_eq!(wheel_pixels(-3.0, 477.0), -50.0);
        let page = f64::from(u32::MAX as f32);
        assert!((wheel_pixels(-page, 477.0) + 477.0).abs() < 1e-3);
        assert!(
            (wheel_pixels(page / 120.0, 480.0) - 4.0).abs() < 1e-3,
            "a smooth wheel"
        );
    }

    #[test]
    fn the_wheel_moves_along_one_axis() {
        assert_eq!(wheel_scroll(1.0, -30.0, false), (0.0, 30.0));
        assert_eq!(wheel_scroll(-30.0, 1.0, false), (30.0, 0.0));
        assert_eq!(wheel_scroll(0.0, -30.0, true), (0.0, 150.0));
    }

    #[test]
    fn revealing_scrolls_as_little_as_possible() {
        assert_eq!(reveal(100.0, 50.0, 110.0..130.0), 100.0, "in view already");
        assert_eq!(reveal(100.0, 50.0, 90.0..110.0), 90.0);
        assert_eq!(reveal(100.0, 50.0, 140.0..160.0), 110.0);
        assert_eq!(reveal(100.0, 50.0, 120.0..200.0), 120.0, "does not fit");
    }

    #[test]
    fn dragging_further_out_scrolls_faster() {
        assert_eq!(drag_scroll_speed(1.0, 10.0), 30.0);
        assert_eq!(drag_scroll_speed(1.0, 40.0), 80.0);
        assert_eq!(drag_scroll_speed(2.0, 40.0), 160.0);
        assert_eq!(drag_scroll_speed(5.0, 40.0), 480.0);
    }
}
