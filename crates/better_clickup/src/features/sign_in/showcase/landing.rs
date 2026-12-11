//! How the card of the last column lands as the sample board comes in: it flies in from the
//! column before, overshoots its place a little and settles, as the design's `land` keyframes,
//! each stretch eased on the design's curve. Pure arithmetic, sampled once a frame.

use crate::theme::motion::EASE;

/// Where the card starts, as a share of the width of its column (negative: to the left), and in
/// logical pixels above its place.
const FROM_X: f32 = -1.2;
const FROM_Y: f32 = -30.;
/// Where it overshoots to, and when.
const OVERSHOOT_X: f32 = 0.02;
const OVERSHOOT_Y: f32 = 2.;
const OVERSHOOT_AT: f32 = 0.7;

/// Where the card stands at one instant of its landing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LandingFrame {
    /// How far it lies from its place, as a share of the width of its column.
    pub(super) x: f32,
    /// How far it lies from its place, in logical pixels.
    pub(super) y: f32,
    pub(super) opacity: f32,
}

/// The card at `progress` of its landing, from 0 to 1.
pub(super) fn landing_frame(progress: f32) -> LandingFrame {
    let progress = progress.clamp(0., 1.);
    if progress < OVERSHOOT_AT {
        let eased = EASE.sample(progress / OVERSHOOT_AT);
        LandingFrame {
            x: FROM_X + (OVERSHOOT_X - FROM_X) * eased,
            y: FROM_Y + (OVERSHOOT_Y - FROM_Y) * eased,
            opacity: eased,
        }
    } else {
        let eased = EASE.sample((progress - OVERSHOOT_AT) / (1. - OVERSHOOT_AT));
        LandingFrame {
            x: OVERSHOOT_X * (1. - eased),
            y: OVERSHOOT_Y * (1. - eased),
            opacity: 1.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_hidden_over_the_column_before() {
        let frame = landing_frame(0.);

        let expected = LandingFrame {
            x: FROM_X,
            y: FROM_Y,
            opacity: 0.,
        };
        assert_eq!(frame, expected);
    }

    #[test]
    fn overshoots_its_place_fully_shown() {
        let frame = landing_frame(OVERSHOOT_AT);

        let expected = LandingFrame {
            x: OVERSHOOT_X,
            y: OVERSHOOT_Y,
            opacity: 1.,
        };
        assert_eq!(frame, expected);
    }

    #[test]
    fn ends_in_its_place() {
        let frame = landing_frame(1.);

        let expected = LandingFrame {
            x: 0.,
            y: 0.,
            opacity: 1.,
        };
        assert_eq!(frame, expected);
    }
}
