//! A thin bar that fills with ink as far as some work is done.

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, StyleRefinement, Styled, Window, div, px,
    relative, rgb,
};

use crate::theme::palette::colors;

const HEIGHT: f32 = 4.;

/// 4 px high by default; callers give it its width, or another height, through `Styled`.
#[derive(IntoElement)]
pub struct ProgressBar {
    fraction: f32,
    style: StyleRefinement,
}

impl ProgressBar {
    /// A bar filled `done` out of `total`; empty when there is nothing to do.
    pub fn new(done: usize, total: usize) -> Self {
        Self {
            fraction: done_fraction(done, total),
            style: StyleRefinement::default(),
        }
    }
}

impl ProgressBar {
    /// A bar filled by `fraction`, from 0 to 1: for one easing towards its value.
    pub fn filled(fraction: f32) -> Self {
        Self {
            fraction: fraction.clamp(0., 1.),
            style: StyleRefinement::default(),
        }
    }
}

/// How much of the work is done, from 0 to 1; none when there is nothing to do.
pub fn done_fraction(done: usize, total: usize) -> f32 {
    if total == 0 {
        0.
    } else {
        (done as f32 / total as f32).clamp(0., 1.)
    }
}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .h(px(HEIGHT))
            .rounded_full()
            .overflow_hidden()
            .bg(rgb(colors().border_soft))
            .refine_style(&self.style)
            .child(
                div()
                    .h_full()
                    .w(relative(self.fraction))
                    .rounded_full()
                    .bg(rgb(colors().ink)),
            )
    }
}
