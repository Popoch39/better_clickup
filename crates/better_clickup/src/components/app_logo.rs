//! The mark of the application, the Check Bolt: a checkmark whose long stroke strikes as a
//! lightning bolt, white on an accent tile. It can strike in as it first appears: the tile pops
//! into place, the bolt comes down along its own diagonal, and the tile gives under it as it lands.

use std::f32::consts::PI;
use std::time::Duration;

use gpui_kit::{
    Animation, App, ElementId, IntoElement, ParentElement as _, RenderOnce, Styled as _, Svg,
    Transformation, Window, div, point, px, rgb, size, svg,
};

use crate::app::{APP_LOGO_BOLT, APP_LOGO_TILE};
use crate::theme::motion::{EASE, POP, delayed};
use crate::theme::palette::colors;

/// The side of the mark in the rail.
const SIDE: f32 = 36.;
/// The share of the tile the bolt covers, and how far left of the centre it sits, as the design
/// draws the app icon. The corner radius, 22% of the side, is in the tile's SVG.
const MARK_SHARE: f32 = 0.63;
const MARK_NUDGE_SHARE: f32 = 1. / 280.;

/// How long the strike takes, from the first frame to the tile settling under the bolt.
const STRIKE: Duration = Duration::from_millis(540);

#[derive(IntoElement)]
pub struct AppLogo {
    side: f32,
    strike: Option<(ElementId, Duration)>,
}

impl AppLogo {
    pub fn new() -> Self {
        Self {
            side: SIDE,
            strike: None,
        }
    }

    /// The mark `side` pixels wide, its corners and its bolt in proportion.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    /// Strikes in once, `delay` after it first appears, hidden until then. Keyed by `id` like
    /// `theme::motion::fade_in`: the same id strikes once, a new one strikes again.
    pub fn strike_in(mut self, id: impl Into<ElementId>, delay: Duration) -> Self {
        self.strike = Some((id.into(), delay));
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
        let side = self.side;
        let frame = div().relative().flex_none().size(px(side));
        match self.strike {
            None => frame
                .child(tile(side, Transformation::default()))
                .child(bolt(side, Transformation::default()))
                .into_any_element(),
            // Only the transformations of the two SVGs change from frame to frame: nothing is laid
            // out again, and the shapes are not drawn again either.
            Some((id, delay)) => delayed(
                frame,
                id,
                delay,
                Animation::new(STRIKE),
                move |frame, progress| {
                    let moment = Strike::at(progress, side);
                    frame
                        .child(tile(side, moment.tile))
                        .child(bolt(side, moment.bolt))
                },
            )
            .into_any_element(),
        }
    }
}

/// The accent tile, filling the frame.
fn tile(side: f32, transformation: Transformation) -> Svg {
    svg()
        .path(APP_LOGO_TILE)
        .absolute()
        .top_0()
        .left_0()
        .size(px(side))
        .text_color(rgb(colors().accent))
        .with_transformation(transformation)
}

/// The white bolt, in the middle of the tile.
fn bolt(side: f32, transformation: Transformation) -> Svg {
    let mark = side * MARK_SHARE;
    let inset = (side - mark) / 2.;
    svg()
        .path(APP_LOGO_BOLT)
        .absolute()
        .top(px(inset))
        .left(px(inset - side * MARK_NUDGE_SHARE))
        .size(px(mark))
        .text_color(rgb(colors().surface))
        .with_transformation(transformation)
}

/// Where the two parts of the mark are at one moment of the strike.
struct Strike {
    tile: Transformation,
    bolt: Transformation,
}

/// The phases of the strike, as shares of its length: the tile pops in, the bolt comes down a
/// little after it, and the tile gives under the bolt as it lands.
const TILE_POP: (f32, f32) = (0., 0.5);
const TILE_FADE: (f32, f32) = (0., 0.3);
const BOLT_FALL: (f32, f32) = (0.2, 0.8);
const BOLT_FADE: (f32, f32) = (0.2, 0.45);
const IMPACT: (f32, f32) = (0.66, 1.);
/// The scales the tile and the bolt start from, and how much the tile gives at the impact.
const TILE_START_SCALE: f32 = 0.7;
const BOLT_START_SCALE: f32 = 0.55;
const IMPACT_DEPTH: f32 = 0.045;
/// How far up and to the right the bolt starts, as a share of the side: along its own diagonal.
const BOLT_REACH: f32 = 0.22;

impl Strike {
    /// The moment `progress`, from 0 to 1, of the strike of a mark `side` pixels wide.
    fn at(progress: f32, side: f32) -> Self {
        let impact = 1. - IMPACT_DEPTH * (PI * phase(progress, IMPACT)).sin();
        let tile_scale = lerp(TILE_START_SCALE, 1., POP.sample(phase(progress, TILE_POP))) * impact;
        let tile = Transformation::scale(size(tile_scale, tile_scale))
            .with_alpha(EASE.sample(phase(progress, TILE_FADE)));

        let fall = phase(progress, BOLT_FALL);
        let reach = side * BOLT_REACH * (1. - EASE.sample(fall));
        let bolt_scale = lerp(BOLT_START_SCALE, 1., POP.sample(fall)) * impact;
        let bolt = Transformation::scale(size(bolt_scale, bolt_scale))
            .with_translation(point(px(reach), px(-reach)))
            .with_alpha(EASE.sample(phase(progress, BOLT_FADE)));
        Self { tile, bolt }
    }
}

/// How far `progress` is through the phase `(start, end)`, from 0 before it to 1 after it.
fn phase(progress: f32, (start, end): (f32, f32)) -> f32 {
    ((progress - start) / (end - start)).clamp(0., 1.)
}

fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strike_should_end_with_the_mark_at_rest() {
        let end = Strike::at(1., SIDE);
        assert_eq!(
            (end.tile, end.bolt),
            (Transformation::default(), Transformation::default())
        );
    }

    #[test]
    fn strike_should_start_with_the_tile_hidden_and_small() {
        let start = Strike::at(0., SIDE);
        let expected =
            Transformation::scale(size(TILE_START_SCALE, TILE_START_SCALE)).with_alpha(0.);
        assert_eq!(start.tile, expected);
    }
}
