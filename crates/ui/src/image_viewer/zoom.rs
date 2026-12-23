#[cfg(test)]
mod tests {
    use super::*;

    /// `imageViewer.test.ts`: "steps through the predefined zoom levels".
    #[test]
    fn steps_through_the_predefined_zoom_levels() {
        let scales = [0.05, 0.1, 0.95, 1.0, 2.5, 20.0, 25.0];
        assert_eq!(
            scales.map(next_level),
            [0.1, 0.2, 1.0, 1.5, 3.0, 20.0, 20.0]
        );
        assert_eq!(
            scales.map(previous_level),
            [0.1, 0.1, 0.9, 0.9, 2.0, 15.0, 20.0]
        );
    }

    #[test]
    fn an_image_is_made_smaller_to_fit_and_never_larger() {
        assert_eq!(fit((800.0, 600.0), (40.0, 20.0)), 1.0);
        assert_eq!(fit((820.0, 620.0), (1600.0, 100.0)), 0.5);
        assert_eq!(fit((820.0, 620.0), (100.0, 2400.0)), 0.25);
        assert_eq!(fit((10.0, 10.0), (100.0, 100.0)), 0.0);
    }

    #[test]
    fn a_scrollbar_can_make_the_other_one_needed() {
        let at = |scale| Zoom {
            scale: Scale::By(scale),
            ..Zoom::default()
        };
        // Both fit.
        let layout = at(1.0).layout((100.0, 100.0), (100.0, 100.0));
        assert_eq!(layout.client, (100.0, 100.0));
        // Too high alone: it still fits beside the scrollbar.
        let layout = at(1.0).layout((100.0, 100.0), (90.0, 120.0));
        assert_eq!(layout.client, (90.0, 100.0));
        // Too high, and then too wide; and the other way round.
        let layout = at(1.0).layout((100.0, 100.0), (95.0, 120.0));
        assert_eq!(layout.client, (90.0, 90.0));
        let layout = at(1.0).layout((100.0, 100.0), (120.0, 95.0));
        assert_eq!(layout.client, (90.0, 90.0));
    }

    #[test]
    fn what_is_in_the_middle_stays_there() {
        let (view, image) = ((400.0, 300.0), (1000.0, 1000.0));
        let mut zoom = Zoom::default();
        zoom.set(Scale::By(1.0), view, image);
        let layout = zoom.layout(view, image);
        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
        // Another place: at a quarter of the image.
        zoom.scroll_to(250.0 - 195.0, 250.0 - 145.0, &layout);
        zoom.set(Scale::By(2.0), view, image);
        assert_eq!((zoom.left, zoom.top), (500.0 - 195.0, 500.0 - 145.0));
        // Never past an edge.
        zoom.set(Scale::By(0.4), view, image);
        assert_eq!(zoom.left, 0.0);
        zoom.set(Scale::By(25.0), view, image);
        assert_eq!(zoom.scale, Scale::By(20.0));
        zoom.set(Scale::Fit, view, image);
        assert_eq!(zoom, Zoom::default());
    }

    #[test]
    fn the_wheel_changes_the_scale_a_little() {
        assert!((wheel(1.0, true) - 1.075).abs() < 1e-6);
        assert!((wheel(1.0, false) - 0.925).abs() < 1e-6);
    }

    #[test]
    fn scales_have_a_label() {
        assert_eq!(Scale::Fit.label(), "Whole Image");
        assert_eq!(Scale::By(1.5).label(), "150%");
        assert_eq!(Scale::By(1.075).label(), "108%");
    }
}
