//! The Lightstack, the mark of the app: four capsules of flat ink standing on one baseline, a
//! tall stem and a bowl, which read as a lowercase b. Where two capsules cross, they print a third
//! ink. Each capsule and each crossing is an SVG of its own, in one ink, so that each can rise on
//! its own: the logo and its loader are both built from these layers.

use gpui_kit::{Div, Hsla, Styled as _, Svg, div, px, rgb, svg};

use crate::app::{LIGHTSTACK_CAPSULES, LIGHTSTACK_CROSSINGS};

/// The size of the drawing of the mark, in its own units: its width, and its height from the top
/// of the stem down to the baseline.
const UNITS_WIDE: f32 = 85.;
const UNITS_HIGH: f32 = 104.;
/// The height of each capsule, in units, from left to right: the stem, then the three of the bowl.
const CAPSULE_HEIGHTS: [f32; 4] = [104., 65., 68., 56.];
/// The inks of the capsules, from left to right: Flare, Sodium, Ion and Navy.
const CAPSULE_INKS: [u32; 4] = [0xE2563F, 0xE8C76A, 0x74C9CF, 0x4456A6];
/// The inks printed where each capsule crosses the next: Ember, Leaf and Deep Navy.
const CROSSING_INKS: [u32; 3] = [0xE88A4A, 0x78A664, 0x2B5391];
/// How opaque each ink is: flat ink lets a little of what is under it through.
const INK_OPACITY: f32 = 0.92;
/// The empty margin each layer's picture keeps around the mark, in units. The window samples a
/// moving picture a hair past its edges: with nothing drawn there, no stray line of a neighbouring
/// picture shows along the edge of a layer as it rises.
const MARGIN_UNITS: f32 = 8.;

/// One layer of the mark: its picture, its ink, and the capsule it rises with.
#[derive(Clone, Copy)]
pub(super) struct Layer {
    path: &'static str,
    ink: u32,
    capsule: usize,
}

/// The layers of the mark, in the order they are drawn: the four capsules, then where each crosses
/// the next, over them. A crossing rises with the later of its two capsules, the one on the right.
pub(super) const LAYERS: [Layer; 7] = [
    Layer::capsule(0),
    Layer::capsule(1),
    Layer::capsule(2),
    Layer::capsule(3),
    Layer::crossing(0),
    Layer::crossing(1),
    Layer::crossing(2),
];

impl Layer {
    const fn capsule(index: usize) -> Self {
        Self {
            path: LIGHTSTACK_CAPSULES[index],
            ink: CAPSULE_INKS[index],
            capsule: index,
        }
    }

    /// Where the capsule `left` crosses the one after it.
    const fn crossing(left: usize) -> Self {
        Self {
            path: LIGHTSTACK_CROSSINGS[left],
            ink: CROSSING_INKS[left],
            capsule: left + 1,
        }
    }

    /// The place of the capsule this layer rises with, from 0 on the left.
    pub(super) fn capsule_index(self) -> usize {
        self.capsule
    }

    /// The height of the capsule this layer rises with, in logical pixels, in a mark
    /// `mark_height` pixels high: how far below its place it hides under the baseline.
    pub(super) fn rise_height(self, mark_height: f32) -> f32 {
        CAPSULE_HEIGHTS[self.capsule] * mark_height / UNITS_HIGH
    }

    /// The layer over the whole frame of a mark `mark_height` pixels high, in its ink. Its
    /// picture overflows the frame by its margin on every side, which the frame clips.
    pub(super) fn svg(self, mark_height: f32) -> Svg {
        let ink: Hsla = rgb(self.ink).into();
        let unit = mark_height / UNITS_HIGH;
        let margin = MARGIN_UNITS * unit;
        svg()
            .path(self.path)
            .absolute()
            .top(px(-margin))
            .left(px(-margin))
            .w(px((UNITS_WIDE + 2. * MARGIN_UNITS) * unit))
            .h(px((UNITS_HIGH + 2. * MARGIN_UNITS) * unit))
            .text_color(ink.opacity(INK_OPACITY))
    }
}

/// The width of a mark `height` pixels high.
pub(super) fn width(height: f32) -> f32 {
    height * UNITS_WIDE / UNITS_HIGH
}

/// The frame a mark `height` pixels high is drawn in. Its bottom edge is the baseline: it hides
/// what has not risen above it yet.
pub(super) fn frame(height: f32) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(width(height)))
        .h(px(height))
        .overflow_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_crossing_rises_with_the_capsule_on_its_right() {
        let crossings: Vec<usize> = LAYERS[4..].iter().map(|layer| layer.capsule).collect();

        assert_eq!(crossings, [1, 2, 3]);
    }

    #[test]
    fn the_stem_hides_its_whole_height_under_the_baseline() {
        assert_eq!(LAYERS[0].rise_height(52.), 52.);
    }
}
