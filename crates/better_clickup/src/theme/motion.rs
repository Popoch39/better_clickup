//! The shared timing of the interface: how long a change takes and how it eases, so that every
//! screen moves alike.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::base::{Easing, Interpolate, Transition, TransitionId, transition};
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, App, ElementId, IntoElement, SpringConfig,
    Styled, Window, ease_out_quint, px,
};

/// How long something that appears takes to fade in: a screen, loaded content, an avatar.
const FADE_IN: Duration = Duration::from_millis(200);
/// How long something that leaves takes to fade out and fold away: as long as it took to come.
pub const LEAVE: Duration = FADE_IN;
/// How far below its place a view starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

/// The curve every Spatial transition follows, CSS `cubic-bezier(.2, .8, .2, 1)`: a quick start
/// that settles softly.
pub const EASE: Easing = Easing::CubicBezier {
    x1: 0.2,
    y1: 0.8,
    x2: 0.2,
    y2: 1.,
};
/// A control answering the pointer or the keyboard: hover, press, focus.
pub const CONTROL: Duration = Duration::from_millis(160);
/// A row taking or losing the highlight, in a list driven from the keyboard.
pub const HIGHLIGHT: Duration = Duration::from_millis(120);
/// The quickest change of the design, for gpui-kit's own small motions, and for a panel laid
/// over the window as it leaves.
pub const QUICK: Duration = Duration::from_millis(140);
/// A panel appearing over the window: the Command palette.
pub const OVERLAY: Duration = Duration::from_millis(180);
/// A panel sliding in from the edge of a view, or out of it: the drawer of a Task.
pub const SLIDE: Duration = Duration::from_millis(220);
/// The slowest change of the design, for gpui-kit's larger motions.
pub const SLOW: Duration = Duration::from_millis(260);
/// A progress ring filling up to its new value.
pub const PROGRESS: Duration = Duration::from_millis(300);

/// A chevron turning as its section opens or closes.
pub const TURN: SpringConfig = spring(0.2, 0.);
/// A section growing to its content or folding away.
pub const RESIZE: SpringConfig = spring(0.24, 0.);

/// A transition over `duration` on the design's curve, for `gpui_kit::base::transition`.
pub fn eased(duration: Duration) -> Transition {
    Transition::new(duration).easing(EASE)
}

/// Eases a value of a control, such as its fill or its lift, towards `target` as the pointer or
/// the keyboard changes it, over [`CONTROL`] on the design's curve. Keyed by `id` like
/// `gpui_kit::base::transition`.
pub fn ease_control<T>(
    id: impl Into<TransitionId>,
    target: T,
    window: &mut Window,
    cx: &mut App,
) -> T
where
    T: Interpolate + PartialEq + 'static,
{
    transition(id, target, eased(CONTROL), window, cx)
}

/// Fades `element` in from transparent when it first appears. Give each state its own `id`: a
/// new id fades in again, the same one stays put.
pub fn fade_in<E>(element: E, id: impl Into<ElementId>) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(
        id,
        Animation::new(FADE_IN).with_easing(ease_out_quint()),
        |element, delta| element.opacity(delta),
    )
}

/// Fades `element` in while it rises the last few pixels to its place, as a view of the Spatial
/// design appears. Keyed like [`fade_in`]. The offset is relative, so nothing around moves.
pub fn rise_in<E>(element: E, id: impl Into<ElementId>) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    rise_in_after(element, id, Duration::ZERO)
}

/// Rises `element` in as [`rise_in`] does, once `delay` has passed: what appears together, such
/// as the tiles of a page, comes in one after the other. Hidden while it waits.
pub fn rise_in_after<E>(
    element: E,
    id: impl Into<ElementId>,
    delay: Duration,
) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let total = delay + FADE_IN;
    let start = delay.as_secs_f32() / total.as_secs_f32();
    element.with_animation(
        id,
        Animation::new(total)
            .with_easing(move |progress| EASE.sample(((progress - start) / (1. - start)).max(0.))),
        |element, delta| {
            element
                .relative()
                .top(px(RISE * (1. - delta)))
                .opacity(delta)
        },
    )
}

/// The animation of something that leaves, over [`LEAVE`] on the design's curve.
pub fn leaving() -> Animation {
    Animation::new(LEAVE).with_easing(|progress| EASE.sample(progress))
}

/// Fades `element` out to transparent as it leaves, over [`LEAVE`]. Keyed like [`fade_in`].
pub fn fade_out<E>(element: E, id: impl Into<ElementId>) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(id, leaving(), |element, delta| element.opacity(1. - delta))
}

/// A spring described by how long it takes to settle, in seconds, and how much it overshoots,
/// 0 for none.
const fn spring(duration: f32, bounce: f32) -> SpringConfig {
    let omega = TAU / duration;
    SpringConfig::new(omega * omega, 2. * (1. - bounce) * omega, 1.)
}
