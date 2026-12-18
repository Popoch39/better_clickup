//! The track and knob of a switch of the Spatial design: a pill, dark while on and light grey
//! while off, whose white knob slides to the end that says which. Both ease over
//! [`SWITCH`] on the design's curve as the switch flips, and ask for no frame once settled.

use gpui_kit::base::{Interpolate as _, transition};
use gpui_kit::{
    App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _,
    Window, div, px, rgb,
};

use crate::theme::motion::{SWITCH, eased};
use crate::theme::palette::colors;

const TRACK_WIDTH: f32 = 28.;
const TRACK_HEIGHT: f32 = 16.;
const KNOB_SIDE: f32 = 12.;
/// The room between the knob and the edge of the track.
const KNOB_INSET: f32 = 2.;
/// How far the knob slides from off to on.
const KNOB_TRAVEL: f32 = TRACK_WIDTH - KNOB_SIDE - 2. * KNOB_INSET;

#[derive(IntoElement)]
pub struct SwitchTrack {
    /// Keys the easing of the switch, and names its knob for tests.
    id: &'static str,
    on: bool,
}

impl SwitchTrack {
    pub fn new(id: &'static str, on: bool) -> Self {
        Self { id, on }
    }
}

impl RenderOnce for SwitchTrack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let target = if self.on { 1. } else { 0. };
        // One value drives the knob and the fill, so that they move as one.
        let travel = transition(id, target, eased(SWITCH), window, cx);
        let off: Hsla = rgb(colors().switch_off).into();
        let on: Hsla = rgb(colors().ink).into();
        let knob = div()
            .debug_selector(move || id.to_owned())
            .absolute()
            .top(px(KNOB_INSET))
            .left(px(KNOB_INSET + KNOB_TRAVEL * travel))
            .size(px(KNOB_SIDE))
            .rounded_full()
            .bg(rgb(colors().on_ink));
        div()
            .flex_none()
            .relative()
            .w(px(TRACK_WIDTH))
            .h(px(TRACK_HEIGHT))
            .rounded_full()
            .bg(off.interpolate(&on, travel))
            .child(knob)
    }
}
