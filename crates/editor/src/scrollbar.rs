//! The size and position of a scrollbar's slider. Follows VS Code 1.150.0's
//! `src/vs/base/browser/ui/scrollbar/scrollbarState.ts`, without arrows.

/// Small enough for long files, large enough to grab.
const MINIMUM_SLIDER_SIZE: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrollbar {
    slider_size: f64,
    slider_position: f64,
    /// Slider pixels per content pixel.
    ratio: f64,
}

impl Scrollbar {
    /// `opposite` is the space the other scrollbar takes at the end of the track. `None` when
    /// everything fits, or when there is no room for a slider.
    pub fn new(view: f64, content: f64, position: f64, opposite: f64) -> Option<Self> {
        let track = (view - opposite).max(0.0);
        if content <= view || track <= MINIMUM_SLIDER_SIZE {
            return None;
        }
        let slider_size = (view * track / content).floor().max(MINIMUM_SLIDER_SIZE);
        let ratio = (track - slider_size) / (content - view);
        Some(Self {
            slider_size,
            slider_position: (position * ratio).round(),
            ratio,
        })
    }

    pub fn slider_size(&self) -> f64 {
        self.slider_size
    }

    pub fn slider_position(&self) -> f64 {
        self.slider_position
    }

    /// The scroll position that centres the slider at `offset` on the track.
    pub fn position_for_click(&self, offset: f64) -> f64 {
        ((offset - self.slider_size / 2.0) / self.ratio).round()
    }

    /// How far the content moves when the slider moves by `delta`. VS Code computes this from the
    /// rounded slider position, so there the content jumps a little when a drag starts.
    pub fn distance_for_drag(&self, delta: f64) -> f64 {
        delta / self.ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VS Code's `scrollbarState.test.ts`, "inflates slider size" (MIT, Copyright (c) Microsoft
    /// Corporation).
    #[test]
    fn inflates_slider_size() {
        let bar = Scrollbar::new(339.0, 42423.0, 32787.0, 0.0).unwrap();
        assert_eq!(bar.slider_size(), 20.0);
        assert_eq!(bar.slider_position(), 249.0);
        assert_eq!(bar.position_for_click(259.0), 32849.0);

        let bar = Scrollbar::new(339.0, 42423.0, 32849.0, 0.0).unwrap();
        assert_eq!(bar.slider_position(), 249.0);
    }

    #[test]
    fn is_not_needed_when_everything_fits() {
        assert_eq!(Scrollbar::new(100.0, 100.0, 0.0, 0.0), None);
        assert_eq!(Scrollbar::new(0.0, 0.0, 0.0, 0.0), None);
        assert_eq!(
            Scrollbar::new(15.0, 900.0, 0.0, 0.0),
            None,
            "no room for a slider"
        );
    }

    #[test]
    fn dragging_over_the_whole_track_scrolls_to_the_end() {
        let bar = Scrollbar::new(200.0, 1000.0, 0.0, 14.0).unwrap();
        let track = 200.0 - 14.0 - bar.slider_size();
        assert!((bar.distance_for_drag(track) - 800.0).abs() < 1e-6);
        assert_eq!(bar.distance_for_drag(0.0), 0.0);
    }
}
