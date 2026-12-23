#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::tests::picture;

    fn wanted(size: (u32, u32), scale: f32, from: Pair, to: Pair) -> Option<Wanted> {
        Wanted::new(&picture(size.0, size.1), scale, 1.0, from, to)
    }

    #[test]
    fn an_image_near_its_own_size_is_right_as_it_is() {
        for scale in [0.6, 1.0, 2.0] {
            assert_eq!(wanted((40, 20), scale, (0.0, 0.0), (40.0, 20.0)), None);
        }
    }

    #[test]
    fn pixels_are_made_squares_around_what_shows() {
        let of = |from, to| wanted((1000, 1000), 5.0, from, to).unwrap();
        let first = of((100.5, 0.0), (300.5, 200.0));
        assert_eq!(first.how, How::Squares(5));
        let region = |x, y, width, height| Region {
            x,
            y,
            width,
            height,
        };
        assert_eq!(first.shown, region(100, 0, 201, 200));
        assert_eq!(first.made, region(50, 0, 301, 250));
        // A little further it still serves, and further on not.
        assert!(first.serves(&of((140.0, 40.0), (340.0, 240.0))));
        assert!(!first.serves(&of((240.0, 0.0), (440.0, 200.0))));
    }

    #[test]
    fn an_image_too_large_for_a_texture_is_made_in_part() {
        let of = |scale| wanted((20_000, 10), scale, (0.0, 0.0), (800.0, 10.0)).unwrap();
        assert_eq!(of(1.0).how, How::Squares(1));
        assert_eq!(of(1.0).made.width, 1000);
        assert_eq!(of(0.1).how, How::Smaller(0.1));
    }

    #[test]
    fn a_pixel_becomes_a_square() {
        let pixels = [[1; 4], [2; 4], [3; 4], [4; 4]].concat();
        let part = Region {
            x: 1,
            y: 0,
            width: 1,
            height: 2,
        };
        let made = squares(&pixels, 2, part, 2);
        assert_eq!(made.dimensions(), (2, 4));
        let rows: Vec<u8> = made.pixels().map(|pixel| pixel.0[0]).collect();
        assert_eq!(rows, [2, 2, 2, 2, 4, 4, 4, 4]);
    }

    #[test]
    fn pixels_that_do_not_show_have_no_color_in_a_smaller_image() {
        let pixels = [[200, 100, 0, 255], [0, 0, 0, 0]].concat();
        let part = Region {
            x: 0,
            y: 0,
            width: 2,
            height: 1,
        };
        let made = smaller(&pixels, 2, part, 0.5);
        assert_eq!(made.dimensions(), (1, 1));
        assert_eq!(made.get_pixel(0, 0).0, [200, 100, 0, 127]);
    }
}
