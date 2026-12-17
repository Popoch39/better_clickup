//! The loader of the app: its mark over a baseline, the ink of each capsule sinking under the
//! baseline and rising back, the stem first out and last back in. It runs while the app waits on
//! ClickUp, for as long as it waits.
//!
//! Each layer is an SVG the window moves from frame to frame in the scene it already has: the view
//! that shows a loader is not drawn again while it runs, nor is the window laid out again. Under
//! reduced motion the mark stands still, whole.

use std::time::Duration;

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Easing, IntoElement, ParentElement as _, RenderOnce, Styled as _, TimedTransformation,
    Transformation, Window, div, ease_in_out, point, px, rgb,
};

use super::lightstack::{LAYERS, Layer, frame, width};
use crate::theme::palette::colors;

/// The time from the mark standing whole, through every capsule sunk under the baseline, back to
/// the mark standing whole.
const CYCLE: Duration = Duration::from_millis(1720);
/// How long after the capsule on its left each capsule starts to show above the baseline, as a
/// share of half a cycle: the bowl rises after the stem and sinks before it.
const LEAD: f32 = 0.1;
/// How much wider than the mark the baseline runs.
const BASELINE_SHARE: f32 = 1.6;

/// The mark `height` pixels high over its baseline.
#[derive(IntoElement)]
pub struct LogoLoader {
    height: f32,
}

impl LogoLoader {
    pub fn new(height: f32) -> Self {
        Self { height }
    }
}

impl RenderOnce for LogoLoader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let height = self.height;
        let mark = frame(height).children(LAYERS.map(|layer| {
            layer
                .svg(height)
                .with_timed_transformation(cycle(layer, height))
        }));
        let baseline = div()
            .w(px(width(height) * BASELINE_SHARE))
            .h(px(1.))
            .bg(rgb(colors().border_strong));
        v_flex()
            .flex_none()
            .items_center()
            .child(mark)
            .child(baseline)
    }
}

/// The cycle of `layer` in a mark `height` pixels high: from its place down under the baseline
/// and back. It starts at its place, so that reduced motion, which holds the start, shows it.
fn cycle(layer: Layer, height: f32) -> TimedTransformation {
    let depth = layer.rise_height(height) * (1. + lag(layer.capsule_index()));
    TimedTransformation::new(CYCLE)
        .from(Transformation::default())
        .to(Transformation::translate(point(px(0.), px(depth))))
        .with_easing(Easing::EaseInOut)
        .alternate()
}

/// How much deeper than its own height the capsule `capsule` sinks, as a share of that height.
/// Every capsule moves on the same clock and stands in place at the same instant; one that sinks
/// deeper shows above the baseline later and hides under it sooner. The depth is the one at which
/// it shows `LEAD` of half a cycle after the capsule on its left.
fn lag(capsule: usize) -> f32 {
    let travelled = ease_in_out(LEAD * capsule as f32);
    travelled / (1. - travelled)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, Entity, Render, StyleRefinement, TestAppContext,
    };

    use super::*;

    #[test]
    fn the_stem_shows_as_soon_as_it_starts_to_rise() {
        assert_eq!(lag(0), 0.);
    }

    #[test]
    fn each_capsule_sinks_deeper_than_the_one_on_its_left() {
        let lags: Vec<f32> = (0..4).map(lag).collect();

        assert!(lags.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// A view showing a loader, which counts how many times it is drawn.
    struct Waiting {
        drawn: Rc<Cell<usize>>,
    }

    impl Render for Waiting {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.drawn.set(self.drawn.get() + 1);
            LogoLoader::new(48.)
        }
    }

    /// Lays the view out apart, as the panels of the app are.
    struct Holder {
        waiting: Entity<Waiting>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let size = StyleRefinement::default().w(px(120.)).h(px(80.));
            div().child(self.waiting.clone().cached(size))
        }
    }

    #[test]
    fn a_loader_runs_without_drawing_its_view_again() {
        let mut cx = TestAppContext::single();
        let drawn = Rc::new(Cell::new(0));
        let counted = Rc::clone(&drawn);
        let (_, cx) = cx.add_window_view(move |_, cx| Holder {
            waiting: cx.new(|_| Waiting { drawn: counted }),
        });
        cx.run_until_parked();
        let before = drawn.get();

        for _ in 0..10 {
            cx.executor().advance_clock(CYCLE / 10);
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        }

        assert_eq!(drawn.get(), before);
    }
}
