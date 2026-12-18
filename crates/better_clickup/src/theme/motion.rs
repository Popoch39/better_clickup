//! The shared timing of the interface: how long a change takes and how it eases, so that every
//! screen moves alike.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::base::{Easing, Interpolate, Transition, TransitionId, transition};
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, App, Div, ElementId, IntoElement, SpringConfig,
    Styled, Window, div, ease_out_quint, px, rgb,
};

use crate::theme::palette::colors;

/// How long something that appears takes to fade in: a screen, loaded content, an avatar.
const FADE_IN: Duration = Duration::from_millis(200);
/// How long something that leaves takes to fade out and fold away: as long as it took to come.
pub const LEAVE: Duration = FADE_IN;
/// How far below its place a view starts as it rises in, in logical pixels.
const RISE: f32 = 8.;
/// How far a layout switched to slides in from, and the one it replaces slides away, in logical
/// pixels.
pub const SWITCH_SHIFT: f32 = 24.;

/// The curve every Spatial transition follows, CSS `cubic-bezier(.2, .8, .2, 1)`: a quick start
/// that settles softly.
pub const EASE: Easing = Easing::CubicBezier {
    x1: 0.2,
    y1: 0.8,
    x2: 0.2,
    y2: 1.,
};
/// The curve of something that pops into place, CSS `cubic-bezier(.3, 1.5, .5, 1)`: it overshoots
/// a little and settles back.
pub const POP: Easing = Easing::CubicBezier {
    x1: 0.3,
    y1: 1.5,
    x2: 0.5,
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
/// A switch flipping: its knob sliding to the other end and its track taking the other fill.
pub const SWITCH: Duration = Duration::from_millis(180);
/// A panel sliding in from the edge of a view, or out of it: the drawer of a Task.
pub const SLIDE: Duration = Duration::from_millis(220);
/// Each part of the shell rising or sliding in as the shell first shows.
pub const SHELL_ENTRANCE: Duration = Duration::from_millis(360);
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

/// A veil of the shell's background, laid over the whole of its parent, that fades away as
/// [`fade_in`] fades content in: the same picture over the background, but the content under it
/// keeps its opacity and its place, so the cached views in it reuse what they drew on every frame
/// of the fade instead of drawing again. It takes no pointer event: what is under it stays live.
/// Keyed like [`fade_in`]; the parent must be positioned.
pub fn veil_out(id: impl Into<ElementId>) -> AnimationElement<Div> {
    div()
        .absolute()
        .inset_0()
        .bg(rgb(colors().background))
        .with_animation(
            id,
            Animation::new(FADE_IN).with_easing(ease_out_quint()),
            |veil, delta| veil.opacity(1. - delta),
        )
}

/// How a part of a screen comes in when the screen first shows: after `delay`, it fades in
/// over `duration` on the design's curve while it moves the last pixels to its place, from
/// `rise` pixels below and `slide` pixels to the side (negative from the left).
#[derive(Clone, Copy)]
pub struct Entrance {
    pub delay: Duration,
    pub duration: Duration,
    pub rise: f32,
    pub slide: f32,
}

impl Entrance {
    /// Rises `rise` pixels to its place over `duration`, after `delay` milliseconds.
    pub const fn rise(rise: f32, duration: Duration, delay_ms: u64) -> Self {
        Self {
            delay: Duration::from_millis(delay_ms),
            duration,
            rise,
            slide: 0.,
        }
    }

    /// Slides `slide` pixels to its place over `duration`, after `delay` milliseconds.
    pub const fn slide(slide: f32, duration: Duration, delay_ms: u64) -> Self {
        Self {
            delay: Duration::from_millis(delay_ms),
            duration,
            rise: 0.,
            slide,
        }
    }
}

/// Plays `entrance` on `element` once, when it first appears: hidden through the delay, then
/// in. Keyed like [`fade_in`]. The offsets are relative, so nothing around moves; `element`
/// must not be positioned absolutely.
pub fn enter<E>(element: E, id: impl Into<ElementId>, entrance: Entrance) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let Entrance {
        delay,
        duration,
        rise,
        slide,
    } = entrance;
    let place = move |element: E, delta: f32| {
        element
            .relative()
            .top(px(rise * (1. - delta)))
            .left(px(slide * (1. - delta)))
            .opacity(delta.clamp(0., 1.))
    };
    delayed(
        element,
        id,
        delay,
        Animation::new(duration).with_easing(|progress| EASE.sample(progress)),
        place,
    )
}

/// Plays `animation` on `element` after `delay`, holding it at the start of the animation
/// meanwhile. Keyed like [`fade_in`].
pub fn delayed<E>(
    element: E,
    id: impl Into<ElementId>,
    delay: Duration,
    animation: Animation,
    animator: impl Fn(E, f32) -> E + 'static,
) -> AnimationElement<E>
where
    E: IntoElement + 'static,
{
    if delay.is_zero() {
        return element.with_animation(id, animation, animator);
    }
    element.with_animations(
        id,
        vec![Animation::new(delay), animation],
        move |element, step, delta| animator(element, if step == 0 { 0. } else { delta }),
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

/// Slides `element` in from `from` pixels to the side (negative from the left) while it fades
/// in, over [`SLOW`] on the design's curve: the layout the dock switches to. Keyed like
/// [`fade_in`]. The offset is relative, so nothing around moves.
pub fn switch_in<E>(element: E, id: impl Into<ElementId>, from: f32) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(
        id,
        Animation::new(SLOW).with_easing(|progress| EASE.sample(progress)),
        move |element, delta| {
            element
                .relative()
                .left(px(from * (1. - delta)))
                .opacity(delta)
        },
    )
}

/// Slides `element`, laid absolutely over its whole parent, `to` pixels to the side while it
/// fades out, over [`LEAVE`]: the layout the dock switches away from. Keyed like [`fade_in`].
pub fn switch_out<E>(element: E, id: impl Into<ElementId>, to: f32) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    element.with_animation(id, leaving(), move |element, delta| {
        element
            .left(px(to * delta))
            .right(px(-to * delta))
            .opacity(1. - delta)
    })
}

/// The animation of something that leaves, over [`LEAVE`] on the design's curve.
pub fn leaving() -> Animation {
    Animation::new(LEAVE).with_easing(|progress| EASE.sample(progress))
}

/// Fades `element` out to transparent as it leaves, over [`QUICK`] on the design's curve:
/// gone before the place it leaves has folded away. Keyed like [`fade_in`].
pub fn fade_out<E>(element: E, id: impl Into<ElementId>) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let fading = Animation::new(QUICK).with_easing(|progress| EASE.sample(progress));
    element.with_animation(id, fading, |element, delta| element.opacity(1. - delta))
}

/// A spring described by how long it takes to settle, in seconds, and how much it overshoots,
/// 0 for none.
const fn spring(duration: f32, bounce: f32) -> SpringConfig {
    let omega = TAU / duration;
    SpringConfig::new(omega * omega, 2. * (1. - bounce) * omega, 1.)
}
