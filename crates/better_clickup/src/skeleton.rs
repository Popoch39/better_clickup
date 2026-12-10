//! A placeholder bar that pulses while the content it stands for loads.

use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, StyledExt as _};
use gpui_kit::{
    Animation, AnimationExt as _, App, IntoElement, RenderOnce, StyleRefinement, Styled, Window,
    div, ease_in_out,
};

const PULSE: Duration = Duration::from_millis(1400);
/// How many times a second the pulse redraws. Its opacity moves too little per frame to tell
/// 30 Hz from the display rate, and every redraw renders the whole screen that waits.
const PULSE_RATE: f32 = 30.;

/// gpui-kit has a skeleton too, but it redraws on every frame and each one keeps its own clock.
/// This one steps at [`PULSE_RATE`] on a clock shared by every skeleton, so a screen full of
/// them wakes once per step.
#[derive(IntoElement)]
pub struct Skeleton {
    style: StyleRefinement,
}

impl Skeleton {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .rounded_sm()
            .bg(cx.theme().skeleton)
            .refine_style(&self.style)
            .with_animation(
                "skeleton",
                Animation::new(PULSE)
                    .repeat_synced()
                    .with_steps((PULSE.as_secs_f32() * PULSE_RATE).round() as usize)
                    .with_easing(ease_in_out),
                |bar, delta| bar.opacity(pulse(delta)),
            )
    }
}

/// How opaque a skeleton is `delta` of the way through its pulse.
fn pulse(delta: f32) -> f32 {
    let fade = 1. - (delta * std::f32::consts::TAU).cos().abs() * 0.5;
    0.6 + fade * 0.4
}
