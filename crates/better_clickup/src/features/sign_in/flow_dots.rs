//! The dots that flow from the app to ClickUp while a sign-in waits: a strip of accent dots
//! sliding right, one gap a cycle, so the loop never shows. The strip is an SVG the window moves
//! from frame to frame on its own: the form it sits in is not drawn again while it flows, however
//! long the sign-in waits.

use std::time::Duration;

use gpui_kit::{
    IntoElement, ParentElement as _, Styled as _, TimedTransformation, Transformation, div, point,
    px, rgb, svg,
};

use crate::app::FLOW_DOTS;
use crate::theme::palette::colors;

const WIDTH: f32 = 84.;
const HEIGHT: f32 = 6.;
/// The space from one dot to the next, which the strip slides by each cycle.
const PITCH: f32 = 12.;
/// Enough dots to cover the strip as it slides by one pitch, as many as [`FLOW_DOTS`] draws.
const DOTS: f32 = 9.;
const CYCLE: Duration = Duration::from_millis(500);

pub(super) fn flow_dots() -> impl IntoElement {
    let flow = TimedTransformation::new(CYCLE)
        .from(Transformation::default())
        .to(Transformation::translate(point(px(PITCH), px(0.))));
    let strip = svg()
        .path(FLOW_DOTS)
        .absolute()
        .top_0()
        .left(px(-PITCH))
        .w(px(PITCH * DOTS))
        .h(px(HEIGHT))
        .text_color(rgb(colors().accent))
        .with_timed_transformation(flow);
    div()
        .relative()
        .flex_none()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .overflow_hidden()
        .child(strip)
}
