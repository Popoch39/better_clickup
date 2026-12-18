//! A ring around an element, outside its edge: the accent ring of a selected card, the glow of a
//! focused field. gpui rounds a shadow spread out from an element with the corners of the element
//! itself (`Window::paint_drop_shadows`), so that a ring drawn as one comes out tighter at its
//! corners than the edge it follows. This one widens its corners by its width, as a CSS spread
//! shadow does.

use gpui_kit::{Div, Hsla, Styled as _, div, px, rgb};

use crate::theme::metrics::SELECTED_RING_WIDTH;
use crate::theme::palette::colors;

/// A ring `width` wide in `color` around its parent, which is `relative`, rounded at `radius`
/// and edged by a border `border` wide: the ring lies outside that border.
pub fn outer_ring(color: Hsla, width: f32, radius: f32, border: f32) -> Div {
    let offset = px(-(width + border));
    div()
        .absolute()
        .top(offset)
        .bottom(offset)
        .left(offset)
        .right(offset)
        .rounded(px(radius + width))
        .border(px(width))
        .border_color(color)
}

/// The accent ring of a selected surface edged by a one-pixel border and rounded at `radius`,
/// such as the card whose Task is open, eased in by `strength` from 0 to 1.
pub fn selected_ring(strength: f32, radius: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    outer_ring(accent.opacity(strength), SELECTED_RING_WIDTH, radius, 1.)
}
