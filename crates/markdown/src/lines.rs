#[cfg(test)]
mod tests {
    use super::*;

    /// As the TypeScript tests give them, whose element 0 is the page itself: here that is `None`.
    fn around(lines: &[usize], targets: &[f64]) -> Vec<(usize, Option<usize>)> {
        let map = Lines::new(lines.iter().copied());
        targets
            .iter()
            .map(|target| {
                let (previous, next) = map.around(*target);
                (previous.map_or(0, |at| at + 1), next.map(|at| at + 1))
            })
            .collect()
    }

    // `sourceLineMap.test.ts`

    #[test]
    fn preserves_boundaries_fractional_lines_and_the_first_exact_duplicate() {
        assert_eq!(
            around(
                &[2, 2, 4, 6],
                &[0.0, 1.0, 2.0, 2.8, 3.0, 4.0, 5.0, 6.0, 7.0]
            ),
            [
                (0, Some(1)),
                (0, Some(1)),
                (1, None),
                (1, None),
                (2, Some(3)),
                (3, None),
                (3, Some(4)),
                (4, None),
                (4, None),
            ]
        );
    }

    #[test]
    fn preserves_the_order_of_nested_and_out_of_order_parts() {
        assert_eq!(
            around(
                &[0, 0, 4, 2, 8, 8, 3, 12],
                &[0.0, 2.0, 4.0, 5.0, 8.0, 9.0, 12.0, 20.0]
            ),
            [
                (1, None),
                (2, Some(3)),
                (3, None),
                (4, Some(5)),
                (5, None),
                (7, Some(8)),
                (8, None),
                (8, None),
            ]
        );
    }

    #[test]
    fn an_empty_document_has_no_parts() {
        assert_eq!(around(&[], &[0.0, 100.0]), [(0, None), (0, None)]);
        assert_eq!(line_at(&[], 10.0), None);
        assert_eq!(offset_of(&[], 3.0), None);
    }

    // Our own, for `scroll-sync.ts`.

    fn drawn(line: usize, top: f32, height: f32) -> Drawn {
        Drawn {
            line,
            top,
            height,
            ..Drawn::default()
        }
    }

    #[test]
    fn a_height_is_a_line_between_the_parts_around_it() {
        let parts = [
            drawn(0, 20.0, 20.0),
            drawn(2, 60.0, 20.0),
            drawn(10, 100.0, 50.0),
        ];
        // Above the first part.
        assert_eq!(line_at(&parts, 0.0), Some(0.0));
        assert_eq!(line_at(&parts, 20.0), Some(0.0));
        assert_eq!(line_at(&parts, 50.0), Some(1.5));
        assert_eq!(line_at(&parts, 60.0), Some(2.0));
        assert_eq!(line_at(&parts, 80.0), Some(3.0));
        assert_eq!(line_at(&parts, 90.0), Some(8.0));
        // The last part goes on to its own end.
        assert_eq!(line_at(&parts, 125.0), Some(10.5));
    }

    #[test]
    fn a_line_is_at_a_height_between_the_parts_around_it() {
        let parts = [
            drawn(0, 20.0, 20.0),
            drawn(2, 60.0, 20.0),
            drawn(10, 100.0, 50.0),
        ];
        assert_eq!(offset_of(&parts, 0.0), Some(0.0));
        assert_eq!(offset_of(&parts, 1.0), Some(50.0));
        assert_eq!(offset_of(&parts, 2.0), Some(60.0));
        assert_eq!(offset_of(&parts, 2.5), Some(70.0));
        assert_eq!(offset_of(&parts, 6.0), Some(90.0));
        assert_eq!(offset_of(&parts, 10.5), Some(125.0));
        assert_eq!(offset_of(&parts, 40.0), Some(100.0));
    }

    #[test]
    fn the_lines_of_a_code_block_are_in_its_text() {
        let code = Drawn {
            line: 4,
            end_line: Some(8),
            top: 100.0,
            height: 112.0,
            padding: 16.0,
        };
        let parts = [drawn(0, 0.0, 20.0), code, drawn(10, 232.0, 20.0)];
        assert_eq!(offset_of(&parts, 6.0), Some(156.0));
        assert_eq!(line_at(&parts, 156.0), Some(6.0));
        // After it: from its end to the next part.
        assert_eq!(offset_of(&parts, 9.0), Some(222.0));
        assert_eq!(line_at(&parts, 196.0), Some(8.0));
    }

    #[test]
    fn a_part_with_others_in_it_goes_down_to_the_first() {
        // A list item with a paragraph in it.
        let parts = [
            drawn(1, 0.0, 100.0),
            drawn(1, 0.0, 30.0),
            drawn(3, 50.0, 50.0),
            drawn(3, 60.0, 30.0),
        ];
        assert_eq!(height(&parts, 0), 1.0);
        assert_eq!(height(&parts, 2), 10.0);
        assert_eq!(offset_of(&parts, 2.0), Some(40.0));
        let line = line_at(&parts, 40.0).unwrap();
        assert!((line - 2.6).abs() < 1e-6, "{line}");
    }
}
