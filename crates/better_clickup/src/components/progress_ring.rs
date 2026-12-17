//! A ring that closes clockwise from noon as work gets done, as the List header shows how far
//! its List is.

use std::f32::consts::{PI, TAU};

use gpui_kit::base::transition;
use gpui_kit::{
    App, Bounds, ElementId, Hsla, IntoElement, LineCap, PathBuilder, PathStyle, Pixels, Point,
    RenderOnce, StrokeOptions, Styled as _, Window, canvas, point, px, rgb,
};

use super::progress_bar::done_fraction;
use crate::theme::motion::{self, PROGRESS};
use crate::theme::palette::colors;

const SIDE: f32 = 44.;
/// The radius of the middle of the stroke, and the stroke, as shares of the side.
const RADIUS_SHARE: f32 = 18. / SIDE;
const STROKE_SHARE: f32 = 5. / SIDE;

/// The ring eases to a new value, so a reload that changes it reads as progress.
#[derive(IntoElement)]
pub struct ProgressRing {
    id: ElementId,
    fraction: f32,
    side: f32,
}

impl ProgressRing {
    /// A ring closed `done` out of `total`; open when there is nothing to do.
    pub fn new(id: impl Into<ElementId>, done: usize, total: usize) -> Self {
        Self {
            id: id.into(),
            fraction: done_fraction(done, total),
            side: SIDE,
        }
    }

    /// Draws the ring `side` pixels across in place of the List header's size, its stroke
    /// scaled with it.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }
}

impl RenderOnce for ProgressRing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fraction = transition(self.id, self.fraction, motion::eased(PROGRESS), window, cx);
        let side = self.side;
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| paint_ring(bounds, side, fraction, window),
        )
        .flex_none()
        .size(px(side))
    }
}

/// The grey track, then the ink arc over it.
fn paint_ring(bounds: Bounds<Pixels>, side: f32, fraction: f32, window: &mut Window) {
    let circle = Circle {
        center: bounds.center(),
        radius: side * RADIUS_SHARE,
        stroke: side * STROKE_SHARE,
    };
    if let Ok(track) = circle.arc(1.).build() {
        window.paint_path(track, Hsla::from(rgb(colors().border)));
    }
    if fraction > 0.
        && let Ok(progress) = circle.arc(fraction).build()
    {
        window.paint_path(progress, Hsla::from(rgb(colors().ink)));
    }
}

/// The circle the ring is stroked along.
struct Circle {
    center: Point<Pixels>,
    radius: f32,
    stroke: f32,
}

impl Circle {
    /// A round-capped stroke along the circle from noon, clockwise, `fraction` of the way
    /// round.
    fn arc(&self, fraction: f32) -> PathBuilder {
        let Self {
            center,
            radius,
            stroke,
        } = *self;
        let mut path =
            PathBuilder::stroke(px(stroke)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: stroke,
                line_cap: LineCap::Round,
                ..StrokeOptions::default()
            }));
        let radii = point(px(radius), px(radius));
        let on_circle = |angle: f32| {
            point(
                center.x + px(radius * angle.sin()),
                center.y - px(radius * angle.cos()),
            )
        };
        path.move_to(on_circle(0.));
        if fraction >= 1. {
            // An arc cannot end where it starts: a whole circle is two halves.
            path.arc_to(radii, px(0.), false, true, on_circle(PI));
            path.arc_to(radii, px(0.), false, true, on_circle(0.));
            path.close();
        } else {
            let angle = fraction * TAU;
            path.arc_to(radii, px(0.), angle > PI, true, on_circle(angle));
        }
        path
    }
}
