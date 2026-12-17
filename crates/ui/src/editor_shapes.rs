//! The shape of a selection. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/selections/selections.ts`, without the rounded inner corners.

use gpui::{Bounds, Corners, Pixels, point, px, size};

/// `editor.roundedSelection`.
const RADIUS: Pixels = px(3.0);

/// The part of a selection on one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    pub top: Pixels,
    pub left: Pixels,
    pub right: Pixels,
}

/// The rectangles to paint for the strips of one selection, from the top down. A corner is round
/// unless the strip above or below covers it. Edges closer than `slack` count as aligned.
pub fn selection_quads(
    strips: &[Strip],
    line_height: Pixels,
    slack: Pixels,
) -> Vec<(Bounds<Pixels>, Corners<Pixels>)> {
    let corner = |neighbour: Option<&Strip>, x: Pixels| {
        let covers = |strip: &Strip| strip.left - slack <= x && x <= strip.right + slack;
        if neighbour.is_some_and(covers) {
            px(0.0)
        } else {
            RADIUS
        }
    };
    let quad = |(index, strip): (usize, &Strip)| {
        let above = index.checked_sub(1).and_then(|above| strips.get(above));
        let below = strips.get(index + 1);
        let bounds = Bounds::new(
            point(strip.left, strip.top),
            size(strip.right - strip.left, line_height),
        );
        let corners = Corners {
            top_left: corner(above, strip.left),
            top_right: corner(above, strip.right),
            bottom_right: corner(below, strip.right),
            bottom_left: corner(below, strip.left),
        };
        (bounds, corners)
    };
    strips.iter().enumerate().map(quad).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which corners are round: top left, top right, bottom right, bottom left.
    fn round(strips: &[(f32, f32)]) -> Vec<[bool; 4]> {
        let strips: Vec<Strip> = strips
            .iter()
            .enumerate()
            .map(|(line, (left, right))| Strip {
                top: px(line as f32 * 19.0),
                left: px(*left),
                right: px(*right),
            })
            .collect();
        selection_quads(&strips, px(19.0), px(2.0))
            .into_iter()
            .map(|(_, c)| [c.top_left, c.top_right, c.bottom_right, c.bottom_left])
            .map(|corners| corners.map(|corner| corner > px(0.0)))
            .collect()
    }

    #[test]
    fn outer_corners_are_round() {
        assert_eq!(round(&[(0.0, 50.0)]), [[true; 4]]);
        // From the middle of a line to the middle of the third.
        let rounded = [
            [true, true, false, false],
            [true, true, true, false],
            [false, false, true, true],
        ];
        assert_eq!(round(&[(30.0, 80.0), (0.0, 100.0), (0.0, 40.0)]), rounded);
        // Edges that almost line up.
        let rounded = [[true, true, false, false], [false, false, true, true]];
        assert_eq!(round(&[(0.0, 50.0), (0.0, 51.0)]), rounded);
    }
}
