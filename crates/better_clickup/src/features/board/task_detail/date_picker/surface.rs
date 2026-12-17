//! The surface of the date picker: a floating panel of the Spatial design that comes down the
//! last pixels out of its chip as it fades in, and the lines that divide it.

use gpui_kit::component::v_flex;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, Div, ElementId, Styled as _, div, px, rgb,
};

use crate::theme::metrics::{RADIUS_PANEL, popover_shadow};
use crate::theme::motion::{EASE, OVERLAY};
use crate::theme::palette::colors;

/// The width of the lines between the parts of the panel.
pub const DIVIDER: f32 = 1.;
/// How far above its place the panel starts as it comes in: out of the chip below which it opens.
const ENTER_OFFSET: f32 = 6.;

/// The panel, empty, laid out as a column.
pub fn surface() -> Div {
    v_flex()
        .size_full()
        .overflow_hidden()
        .rounded(px(RADIUS_PANEL))
        .border_1()
        .border_color(rgb(colors().border))
        .bg(rgb(colors().surface))
        .text_color(rgb(colors().ink))
}

/// Brings `surface` in as the popover opens, over [`OVERLAY`] on the design's curve. Each
/// opening is its own number, so that each plays it.
pub fn enter(surface: Div, opening: u64) -> AnimationElement<Div> {
    surface.with_animation(
        ElementId::NamedInteger("date-picker-enter".into(), opening),
        Animation::new(OVERLAY).with_easing(|progress| EASE.sample(progress)),
        |surface, delta| {
            surface
                .relative()
                .top(px(-ENTER_OFFSET * (1. - delta)))
                .opacity(delta)
                .shadow(popover_shadow(delta))
        },
    )
}

/// A line across the panel.
pub fn divider() -> Div {
    div().flex_none().h(px(DIVIDER)).bg(rgb(colors().border))
}

/// A line down the panel.
pub fn vertical_divider() -> Div {
    div()
        .flex_none()
        .w(px(DIVIDER))
        .h_full()
        .bg(rgb(colors().border))
}
