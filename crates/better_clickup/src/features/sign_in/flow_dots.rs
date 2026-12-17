//! The dots that flow from the app to ClickUp while a sign-in waits: a strip of accent dots
//! sliding right, one gap a cycle, so the loop never shows. It runs only while it shows, and draws
//! again only the form it sits in, a view the sign-in screen caches.

use std::time::Duration;

use gpui_kit::component::h_flex;
use gpui_kit::{
    Animation, AnimationExt as _, IntoElement, ParentElement as _, Styled as _, div, px, rgb,
};

use crate::theme::palette::colors;

const WIDTH: f32 = 84.;
const HEIGHT: f32 = 6.;
/// The space from one dot to the next, which the strip slides by each cycle.
const PITCH: f32 = 12.;
const DOT: f32 = 4.;
/// Enough dots to cover the strip as it slides by one pitch.
const DOTS: usize = 9;
const CYCLE: Duration = Duration::from_millis(500);

pub(super) fn flow_dots() -> impl IntoElement {
    let dot = || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(PITCH))
            .h(px(HEIGHT))
            .child(div().size(px(DOT)).rounded_full().bg(rgb(colors().accent)))
    };
    let strip = h_flex().relative().children((0..DOTS).map(|_| dot()));
    let flow = strip.with_animation(
        "flow-dots",
        Animation::new(CYCLE).repeat(),
        |strip, delta| strip.left(px(PITCH * (delta - 1.))),
    );
    div()
        .flex_none()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .overflow_hidden()
        .child(flow)
}
