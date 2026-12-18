//! A part of the window as VS Code draws it without Modern UI: a rectangle in its background, with
//! a 1 px line along the edge its theme gives a border, when the theme sets one. The line lies
//! over the part's edge, as the activity bar's `::before` does, so the content keeps its size.

use gpui::{Div, IntoElement, ParentElement, Styled, div, prelude::*, px, rgba};

use crate::layout::{Edge, Part};

const BORDER: f32 = 1.0;

/// A part with `content` in it at its place in the window. A `border` of 0 is none.
pub fn part(
    part: &Part,
    name: &'static str,
    background: u32,
    border: u32,
    content: impl IntoElement,
) -> Div {
    let bounds = part.bounds;
    let line = part.border.filter(|_| border & 0xff != 0).map(|edge| {
        let line = div()
            .debug_selector(move || format!("{name}-border"))
            .absolute()
            .bg(rgba(border));
        match edge {
            Edge::Left => line.left_0().top_0().h_full().w(px(BORDER)),
            Edge::Right => line.right_0().top_0().h_full().w(px(BORDER)),
            Edge::Top => line.left_0().top_0().w_full().h(px(BORDER)),
            Edge::Bottom => line.left_0().bottom_0().w_full().h(px(BORDER)),
        }
    });
    div()
        .debug_selector(move || name.into())
        .absolute()
        .left(px(bounds.x))
        .top(px(bounds.y))
        .w(px(bounds.width))
        .h(px(bounds.height))
        .overflow_hidden()
        .bg(rgba(background))
        .child(div().relative().size_full().child(content))
        .children(line)
}
