//! The logo of the app, the Lightstack. It can build in as it first appears: capsule after capsule
//! rises through the baseline into place, left to right, then the mark holds still.

use std::time::Duration;

use gpui_kit::{
    Animation, App, ElementId, IntoElement, ParentElement as _, RenderOnce, Transformation,
    Window, point, px,
};

use super::lightstack::{LAYERS, Layer, frame};
use crate::theme::motion::{EASE, delayed};

/// The height of the mark in the rail.
const HEIGHT: f32 = 28.;

/// How long each capsule takes to rise into place, and how long after the one before it it
/// starts, in milliseconds.
const RISE_MS: u64 = 320;
const STAGGER_MS: u64 = 80;
const RISE: Duration = Duration::from_millis(RISE_MS);
const STAGGER: Duration = Duration::from_millis(STAGGER_MS);
/// How long the build-in takes, from the first capsule starting to the last of the four in place.
const BUILD_IN: Duration = Duration::from_millis(3 * STAGGER_MS + RISE_MS);

#[derive(IntoElement)]
pub struct AppLogo {
    height: f32,
    build_in: Option<(ElementId, Duration)>,
}

impl AppLogo {
    pub fn new() -> Self {
        Self {
            height: HEIGHT,
            build_in: None,
        }
    }

    /// The mark `height` pixels high, from the top of its stem to its baseline.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Builds in once, `delay` after it first appears, hidden until then. Keyed by `id` like
    /// `theme::motion::fade_in`: the same id builds in once, a new one builds in again.
    pub fn build_in(mut self, id: impl Into<ElementId>, delay: Duration) -> Self {
        self.build_in = Some((id.into(), delay));
        self
    }
}

impl Default for AppLogo {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for AppLogo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let height = self.height;
        match self.build_in {
            None => frame(height)
                .children(LAYERS.map(|layer| layer.svg(height)))
                .into_any_element(),
            // Only the transformations of the layers change from frame to frame: nothing is laid
            // out again, and the shapes are not drawn again either.
            Some((id, delay)) => delayed(
                frame(height),
                id,
                delay,
                Animation::new(BUILD_IN),
                move |frame, progress| {
                    frame.children(LAYERS.map(|layer| {
                        let below = hidden_share(layer.capsule_index(), progress);
                        layer
                            .svg(height)
                            .with_transformation(lowered(layer, below, height))
                    }))
                },
            )
            .into_any_element(),
        }
    }
}

/// `layer` lowered by `share` of the height of its capsule, under the baseline.
fn lowered(layer: Layer, share: f32, height: f32) -> Transformation {
    Transformation::translate(point(px(0.), px(layer.rise_height(height) * share)))
}

/// How much of the capsule `capsule` still hides under the baseline at `progress` of the
/// build-in, from 1, all of it, to 0 once it stands in place.
fn hidden_share(capsule: usize, progress: f32) -> f32 {
    let elapsed = progress * BUILD_IN.as_secs_f32();
    let start = STAGGER.as_secs_f32() * capsule as f32;
    let risen = ((elapsed - start) / RISE.as_secs_f32()).clamp(0., 1.);
    1. - EASE.sample(risen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_in_should_start_with_every_capsule_hidden() {
        let hidden: Vec<f32> = (0..4).map(|capsule| hidden_share(capsule, 0.)).collect();

        assert_eq!(hidden, [1.; 4]);
    }

    #[test]
    fn build_in_should_end_with_every_capsule_in_place() {
        let hidden: Vec<f32> = (0..4).map(|capsule| hidden_share(capsule, 1.)).collect();

        assert_eq!(hidden, [0.; 4]);
    }

    #[test]
    fn build_in_should_raise_the_stem_before_the_bowl() {
        assert!(hidden_share(0, 0.3) < hidden_share(3, 0.3));
    }
}
