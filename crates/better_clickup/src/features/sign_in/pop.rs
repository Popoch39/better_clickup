//! A mark that pops into place: it grows from smaller than its size, overshoots a little and
//! settles, as the design's `pop` keyframes. gpui has no transform, so the mark is built at each
//! size inside a box of its final size, which keeps what is around it still.

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt as _, Div, IntoElement, ParentElement as _, Styled as _, div, px,
};

use crate::theme::motion::POP;

/// How long the pop takes.
const DURATION: Duration = Duration::from_millis(280);
/// The share of its size the mark starts at.
const START_SCALE: f32 = 0.6;

/// Pops the mark `build` makes at a scale, in a box `side` pixels wide, once when it first
/// appears. Keyed by `id`.
pub(super) fn pop_in(
    id: &'static str,
    side: f32,
    build: impl Fn(f32) -> Div + 'static,
) -> impl IntoElement {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side));
    let animation = Animation::new(DURATION).with_easing(|progress| POP.sample(progress));
    frame.with_animation(id, animation, move |frame, delta| {
        let scale = START_SCALE + (1. - START_SCALE) * delta;
        frame.opacity(delta.clamp(0., 1.)).child(build(scale))
    })
}
