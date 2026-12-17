//! A placeholder block with a band of light sweeping across it, while the picture it stands for
//! loads.

use std::time::Duration;

use gpui_kit::component::StyledExt as _;
use gpui_kit::{
    App, Easing, IntoElement, ParentElement as _, RenderOnce, StyleRefinement, Styled,
    TimedTransformation, Transformation, Window, div, point, px, rgb, size, svg, white,
};

use crate::app::SHIMMER_BAND;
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
/// How many times its width the band is stretched to in height, around the middle of the block,
/// so that it covers any block it sweeps; the block clips it. Its picture is drawn square, and
/// stays sharp stretched: it only changes across.
const BAND_STRETCH: f32 = 20.;

/// Sized and shaped by its caller through `Styled`, `width` logical pixels wide, which the band
/// crosses. Every shimmer sweeps on one clock shared by the application.
///
/// The band is an SVG the window moves from frame to frame in the scene it already has: the view
/// that draws a shimmer is not drawn again while it sweeps, nor is the window laid out again.
/// Under reduced motion, the band stays still.
#[derive(IntoElement)]
pub struct Shimmer {
    width: f32,
    style: StyleRefinement,
}

impl Shimmer {
    pub fn new(width: f32) -> Self {
        Self {
            width,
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
        div()
            .relative()
            .overflow_hidden()
            .bg(rgb(colors().border_soft))
            .refine_style(&self.style)
            .child(band(self.width))
    }
}

/// The band of light, at the start of its sweep across a block `width` pixels wide.
fn band(width: f32) -> impl IntoElement {
    let stretch = size(1., BAND_STRETCH);
    let start = Transformation::scale(stretch);
    let end = start.with_translation(point(px((BAND_TO - BAND_FROM) * width), px(0.)));
    svg()
        .path(SHIMMER_BAND)
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(BAND_FROM * width))
        .w(px(BAND_WIDTH * width))
        .text_color(white().opacity(GLOW))
        .with_timed_transformation(
            TimedTransformation::new(SWEEP)
                .from(start)
                .to(end)
                // The nearest gpui has to the curve of the design: a quick start that settles.
                .with_easing(Easing::EaseOutQuint),
        )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, Entity, Render, StyleRefinement, TestAppContext, Window,
    };

    use super::*;

    /// A view showing a shimmer, which counts how many times it is drawn.
    struct Loading {
        drawn: Rc<Cell<usize>>,
    }

    impl Render for Loading {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.drawn.set(self.drawn.get() + 1);
            Shimmer::new(200.).size_full()
        }
    }

    /// Lays the view out apart, as the columns and the panels of the app are.
    struct Holder {
        loading: Entity<Loading>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let size = StyleRefinement::default().w(px(200.)).h(px(120.));
            div().child(self.loading.clone().cached(size))
        }
    }

    #[test]
    fn a_shimmer_sweeps_without_drawing_its_view_again() {
        let mut cx = TestAppContext::single();
        let drawn = Rc::new(Cell::new(0));
        let counted = Rc::clone(&drawn);
        let (_, cx) = cx.add_window_view(move |_, cx| Holder {
            loading: cx.new(|_| Loading { drawn: counted }),
        });
        cx.run_until_parked();
        let before = drawn.get();

        for _ in 0..10 {
            cx.executor().advance_clock(SWEEP / 10);
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        }

        assert_eq!(drawn.get(), before);
    }
}
