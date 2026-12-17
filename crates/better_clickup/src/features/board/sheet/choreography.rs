//! How the parts of the sheet move as it comes in, from one clock: the scrim dims the window, the
//! surface rises to its place as it lands, then the content follows it a beat later. Leaving plays
//! the same clock backwards, so the content goes first and the scrim last. Pure arithmetic,
//! sampled once a frame: nothing here allocates.

use crate::theme::motion::EASE;

/// How far below its place the surface starts, in logical pixels.
const SURFACE_RISE: f32 = 18.;
/// How far below its place the content starts, within the surface.
const CONTENT_RISE: f32 = 8.;
/// Where the scrim has finished darkening, on the clock of the entrance.
const SCRIM_END: f32 = 0.65;
/// Where the surface is wholly opaque: well before it has landed, so that it never looks like a
/// ghost sliding in.
const SURFACE_OPAQUE_END: f32 = 0.4;
/// Where the surface has landed.
const SURFACE_LANDED: f32 = 0.9;
/// Where the content starts to come in, once the surface is mostly there.
const CONTENT_START: f32 = 0.25;

/// The state of each part of the sheet at one instant of its entrance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::features::board) struct SheetFrame {
    /// How far the scrim has darkened, from 0 to 1.
    pub(in crate::features::board) scrim: f32,
    /// How opaque the surface and its top bar are, from 0 to 1.
    pub(in crate::features::board) surface_opacity: f32,
    /// How far below its place the surface lies, in logical pixels.
    pub(in crate::features::board) surface_offset: f32,
    /// How far the surface has landed, from 0 to 1: its shadow deepens with it.
    pub(in crate::features::board) lift: f32,
    /// How opaque the content under the top bar is, from 0 to 1.
    pub(in crate::features::board) content_opacity: f32,
    /// How far below its place the content lies, in logical pixels.
    pub(in crate::features::board) content_offset: f32,
}

/// The parts of the sheet at `clock`, from 0 (closed) to 1 (open), which runs at an even pace.
pub(in crate::features::board) fn sheet_frame(clock: f32) -> SheetFrame {
    let clock = clock.clamp(0., 1.);
    let landing = phase(clock, 0., SURFACE_LANDED);
    let content = phase(clock, CONTENT_START, 1.);
    SheetFrame {
        scrim: phase(clock, 0., SCRIM_END),
        surface_opacity: phase(clock, 0., SURFACE_OPAQUE_END),
        surface_offset: SURFACE_RISE * (1. - landing),
        lift: landing,
        content_opacity: content,
        content_offset: CONTENT_RISE * (1. - content),
    }
}

/// How far a part that moves between `start` and `end` of the clock is at `clock`, eased on
/// the curve of the design.
fn phase(clock: f32, start: f32, end: f32) -> f32 {
    let linear = ((clock - start) / (end - start)).clamp(0., 1.);
    EASE.sample(linear)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_shows_before_the_sheet_comes_in() {
        let frame = sheet_frame(0.);

        let expected = SheetFrame {
            scrim: 0.,
            surface_opacity: 0.,
            surface_offset: SURFACE_RISE,
            lift: 0.,
            content_opacity: 0.,
            content_offset: CONTENT_RISE,
        };
        assert_eq!(frame, expected);
    }

    #[test]
    fn everything_is_in_place_once_the_sheet_is_open() {
        let frame = sheet_frame(1.);

        let expected = SheetFrame {
            scrim: 1.,
            surface_opacity: 1.,
            surface_offset: 0.,
            lift: 1.,
            content_opacity: 1.,
            content_offset: 0.,
        };
        assert_eq!(frame, expected);
    }

    #[test]
    fn the_content_waits_for_the_surface() {
        let frame = sheet_frame(CONTENT_START);

        assert_eq!(frame.content_opacity, 0.);
        assert!(frame.surface_opacity > 0.5);
    }

    #[test]
    fn the_surface_is_opaque_before_it_lands() {
        let frame = sheet_frame(SURFACE_OPAQUE_END);

        assert_eq!(frame.surface_opacity, 1.);
        assert!(frame.surface_offset > 0.);
    }

    #[test]
    fn a_clock_out_of_range_is_held_to_it() {
        assert_eq!(sheet_frame(1.5), sheet_frame(1.));
    }
}
