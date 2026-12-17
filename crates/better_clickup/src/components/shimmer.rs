//! A placeholder block with a band of light sweeping across it, while the picture it stands for
//! loads.

use std::time::Duration;

use gpui_kit::component::{StyledExt as _, h_flex};
use gpui_kit::{
    Animation, AnimationExt as _, App, Div, Hsla, IntoElement, ParentElement as _, RenderOnce,
    StyleRefinement, Styled, Window, div, linear_color_stop, linear_gradient, relative, rgb, white,
};

use crate::theme::motion::EASE;
use crate::theme::palette::colors;

/// How long the band takes to cross the block.
const SWEEP: Duration = Duration::from_millis(1200);
/// The width of the band, as a share of the block.
const BAND_WIDTH: f32 = 0.24;
/// Where the left edge of the band starts and ends its sweep, as shares of the width of the
/// block: it crosses from right to left.
const BAND_FROM: f32 = 0.78;
const BAND_TO: f32 = -0.02;
/// How bright the band is at its centre.
const GLOW: f32 = 0.7;

/// Sized and shaped by its caller through `Styled`. Every shimmer sweeps on one clock shared by
/// the application. It animates for as long as it is drawn: draw it only while something loads,
/// and only on screen.
#[derive(IntoElement)]
pub struct Shimmer {
    style: StyleRefinement,
}

impl Shimmer {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Shimmer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Shimmer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let sweep = Animation::new(SWEEP)
            .repeat_synced()
            .with_easing(|progress| EASE.sample(progress));
        div()
            .relative()
            .overflow_hidden()
            .bg(rgb(colors().border_soft))
            .refine_style(&self.style)
            .child(band().with_animation("shimmer", sweep, |band, delta| {
                band.left(relative(BAND_FROM + (BAND_TO - BAND_FROM) * delta))
            }))
    }
}

/// The band of light: clear at its edges, bright at its centre.
fn band() -> Div {
    let glow: Hsla = white().opacity(GLOW);
    let clear: Hsla = white().opacity(0.);
    h_flex()
        .absolute()
        .top_0()
        .bottom_0()
        .w(relative(BAND_WIDTH))
        .child(half_band(clear, glow))
        .child(half_band(glow, clear))
}

/// One half of the band, fading from `left` to `right`.
fn half_band(left: Hsla, right: Hsla) -> Div {
    div().flex_1().h_full().bg(linear_gradient(
        90.,
        linear_color_stop(left, 0.),
        linear_color_stop(right, 1.),
    ))
}
