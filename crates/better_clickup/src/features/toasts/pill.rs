//! The dark pill every toast of the stack is drawn in, as the Spatial design has it, risen in,
//! faded in and grown to its width as it comes.

use gpui_kit::{InteractiveElement, Styled, px, rgb};

use crate::theme::metrics::lifted_shadow;
use crate::theme::palette::colors;

/// The width of a toast once in place, as the Spatial design has it.
pub(super) const WIDTH: f32 = 320.;
/// How much narrower a toast starts as it comes in: gpui has no transform, so the pill grows
/// from 0.96 of its width in place of a scale.
const START_SCALE: f32 = 0.96;
/// How far below its place a toast starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

/// Lays `toast` out as a pill of the stack, `presence` of the way in, from 0 to 1.
pub(super) fn toast_pill<E: Styled + InteractiveElement>(toast: E, presence: f32) -> E {
    let scale = START_SCALE + (1. - START_SCALE) * presence;
    toast
        .relative()
        .top(px(RISE * (1. - presence)))
        .opacity(presence)
        .w(px(WIDTH * scale))
        .py(px(12.))
        .pl(px(18.))
        .pr(px(10.))
        .rounded_full()
        .bg(rgb(colors().ink_panel))
        .shadow(lifted_shadow(1.))
        // The view under the toast takes no pointer through it.
        .occlude()
}
