//! A part of the window as Modern UI draws it: a card with a 1 px border and rounded corners, on
//! the shell's background (`contrib/modernUI/browser/media/floatingPanels.css` and
//! `roundedCorners.css` in VS Code 1.150.0).
//!
//! GPUI clips children to rectangles, so what a part draws inside would cover the rounded
//! corners. Each corner is therefore painted over afterwards in the shell's color: a frame as wide
//! as the radius, twice as round, around the card and clipped to it, whose inner edge is the
//! card's rounded outline.

use gpui::{Div, IntoElement, ParentElement, Styled, div, prelude::*, px, rgba};

use crate::layout::{BORDER, Card, Side};

/// The colors of a card.
#[derive(Debug, Clone, Copy)]
pub struct CardColors {
    pub background: u32,
    /// 0 for none.
    pub border: u32,
    /// What is around the card.
    pub shell: u32,
}

/// A card with `content` inside its border, at its place in the window.
pub fn card(card: &Card, name: &'static str, colors: CardColors, content: impl IntoElement) -> Div {
    let bounds = card.bounds;
    let corners = card.corners;
    let radius = |corner: f32| px(corner);
    let inside = div()
        .absolute()
        .top(px(BORDER))
        .left(px(BORDER))
        .right(px(BORDER))
        .bottom(px(BORDER))
        .overflow_hidden()
        .bg(rgba(colors.background))
        .child(content);
    // Twice the radius, around the card by the radius: the inner edge has the card's radius.
    let largest = corners
        .top_left
        .max(corners.top_right)
        .max(corners.bottom_right)
        .max(corners.bottom_left);
    let mask = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top(px(-largest))
                .left(px(-largest))
                .w(px(bounds.width + 2.0 * largest))
                .h(px(bounds.height + 2.0 * largest))
                .border(px(largest))
                .border_color(rgba(colors.shell))
                .rounded_tl(radius(2.0 * corners.top_left))
                .rounded_tr(radius(2.0 * corners.top_right))
                .rounded_br(radius(2.0 * corners.bottom_right))
                .rounded_bl(radius(2.0 * corners.bottom_left)),
        );
    let frame = (colors.border & 0xff != 0).then(|| {
        let frame = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .border_color(rgba(colors.border))
            .rounded_tl(radius(corners.top_left))
            .rounded_tr(radius(corners.top_right))
            .rounded_br(radius(corners.bottom_right))
            .rounded_bl(radius(corners.bottom_left))
            .border_t_1()
            .border_b_1();
        // Where the side bar meets the activity bar, the activity bar's border is the line.
        match card.seam {
            Some(Side::Left) => frame.border_r_1(),
            Some(Side::Right) => frame.border_l_1(),
            None => frame.border_l_1().border_r_1(),
        }
    });
    div()
        .debug_selector(move || name.into())
        .absolute()
        .left(px(bounds.x))
        .top(px(bounds.y))
        .w(px(bounds.width))
        .h(px(bounds.height))
        .child(inside)
        .when(largest > 0.0, |card| card.child(mask))
        .children(frame)
}
