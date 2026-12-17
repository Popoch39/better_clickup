//! The surface of a popover a chip or a mark opens, such as the date picker or the priority menu: a
//! floating panel of the Spatial design that comes down the last pixels out of what opened it as
//! it fades in.

use gpui_kit::component::v_flex;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, Div, ElementId, Styled as _, px, rgb,
};

use crate::theme::metrics::{RADIUS_PANEL, popover_shadow};
use crate::theme::motion::{EASE, OVERLAY};
use crate::theme::palette::colors;

/// How far above its place the panel starts as it comes in: out of what it opens below.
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

/// Brings `surface` in as the popover opens, over [`OVERLAY`] on the design's curve. `name`
/// tells one popover from another, and each opening is its own number, so that each plays it.
pub fn enter(surface: Div, name: &'static str, opening: u64) -> AnimationElement<Div> {
    surface.with_animation(
        ElementId::NamedInteger(name.into(), opening),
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
