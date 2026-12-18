//! The construction of the mark, as the identity sheet draws it: a ruler, the cap, bowl and base
//! lines, the axis of each capsule and the clear space around the mark, measured in its own units.
//! The lines draw in one after the other while the mark builds in over them, then everything holds
//! still: the panel it sits in is drawn again for the length of the entrance only.

use std::time::Duration;

use gpui_kit::{
    Animation, AnyElement, App, Div, Hsla, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px, rgb,
};

use crate::components::AppLogo;
use crate::theme::motion::{EASE, delayed};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// How many logical pixels a unit of the mark takes in the figure.
pub(super) const SCALE: f32 = 2.5;
/// The mark, in its units: its width and height, the width of a capsule, the top of the tallest
/// capsule of the bowl under the cap line, and the clear space it keeps around it.
const MARK_UNITS_WIDE: f32 = 85.;
const MARK_UNITS_HIGH: f32 = 104.;
const CAPSULE_UNITS: f32 = 28.;
const BOWL_UNITS_DOWN: f32 = 36.;
const CLEAR_UNITS: f32 = 14.;
/// Where each capsule starts, in units from the left of the mark.
const CAPSULE_LEFTS: [f32; 4] = [0., 19., 38., 57.];

/// The column the measures are written in, on each side of the clear space.
const MARGIN: f32 = 64.;
/// The ruler along the top, and the room under it before the clear space.
const RULER_HEIGHT: f32 = 8.;
const MINOR_TICK: f32 = 4.;
const TICK_STEP: f32 = 8.;
/// Every this many ticks, a tick as high as the ruler.
const MAJOR_EVERY: usize = 8;
const RULER_GAP: f32 = 16.;
/// How far under the baseline the measure of a capsule runs, and how high its end ticks are.
const MEASURE_DROP: f32 = 16.;
const MEASURE_TICK: f32 = 6.;
/// The text of the measures, and how far above its line a measure sits.
const LABEL_SIZE: f32 = 11.;
const LABEL_HEIGHT: f32 = 16.;
const LABEL_LIFT: f32 = 2.;
/// How strongly the lines are tinted with the text of the panel: the faint lines and the marked
/// ones.
const FAINT: f32 = 0.10;
const MARKED: f32 = 0.16;

/// How long a line takes to draw, and when each one starts; the clear space and the measures fade
/// in once the lines are down, and the mark builds in over them.
const DRAW: Duration = Duration::from_millis(260);
const FADE: Duration = Duration::from_millis(240);
const BASE_DELAY_MS: u64 = 0;
const CAP_DELAY_MS: u64 = 40;
const BOWL_DELAY_MS: u64 = 80;
const AXIS_DELAY_MS: u64 = 60;
const AXIS_STAGGER_MS: u64 = 40;
const CLEAR_DELAY_MS: u64 = 200;
const MEASURES_DELAY_MS: u64 = 520;
const MARK_DELAY: Duration = Duration::from_millis(140);

/// Where the parts of the figure lie, in logical pixels from its top left corner.
struct Layout {
    width: f32,
    height: f32,
    mark_left: f32,
    mark_top: f32,
    baseline: f32,
    clear_top: f32,
    clear_width: f32,
    clear_height: f32,
}

impl Layout {
    const fn new() -> Self {
        let clear = CLEAR_UNITS * SCALE;
        let mark_width = MARK_UNITS_WIDE * SCALE;
        let mark_height = MARK_UNITS_HIGH * SCALE;
        let clear_top = RULER_HEIGHT + RULER_GAP;
        let mark_top = clear_top + clear;
        let clear_width = mark_width + 2. * clear;
        let clear_height = mark_height + 2. * clear;
        Self {
            width: 2. * MARGIN + clear_width,
            height: clear_top + clear_height,
            mark_left: MARGIN + clear,
            mark_top,
            baseline: mark_top + mark_height,
            clear_top,
            clear_width,
            clear_height,
        }
    }
}

const LAYOUT: Layout = Layout::new();

/// The figure, at its own fixed size.
#[derive(IntoElement)]
pub(super) struct ConstructionFigure;

impl RenderOnce for ConstructionFigure {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mark = div()
            .absolute()
            .left(px(LAYOUT.mark_left))
            .top(px(LAYOUT.mark_top))
            .child(
                AppLogo::new()
                    .height(MARK_UNITS_HIGH * SCALE)
                    .build_in("construction-mark", MARK_DELAY),
            );
        div()
            .relative()
            .flex_none()
            .w(px(LAYOUT.width))
            .h(px(LAYOUT.height))
            .child(ruler())
            .children(guides())
            .children(axes())
            .child(clear_space())
            .child(measures())
            .child(mark)
    }
}

/// A line tinted `share` with the text of the panel.
fn line_color(share: f32) -> Hsla {
    let ink: Hsla = rgb(colors().on_ink_panel).into();
    ink.opacity(share)
}

/// The ticks along the top, every few pixels, a taller one every few ticks. They fade in with the
/// clear space.
fn ruler() -> AnyElement {
    let count = (LAYOUT.width / TICK_STEP) as usize;
    let ticks = (0..=count).map(|index| {
        let major = index % MAJOR_EVERY == 0;
        let height = if major { RULER_HEIGHT } else { MINOR_TICK };
        div()
            .absolute()
            .left(px((index as f32 * TICK_STEP).min(LAYOUT.width - 1.)))
            .top(px(RULER_HEIGHT - height))
            .w(px(1.))
            .h(px(height))
            .bg(line_color(if major { MARKED } else { FAINT }))
    });
    fade_after(
        div().absolute().inset_0().children(ticks),
        "construction-ruler",
        CLEAR_DELAY_MS,
    )
}

/// The cap, bowl and base lines, across the whole figure, each drawing in from the left.
fn guides() -> [AnyElement; 3] {
    let bowl = LAYOUT.mark_top + BOWL_UNITS_DOWN * SCALE;
    [
        across("construction-cap", LAYOUT.mark_top, FAINT, CAP_DELAY_MS),
        across("construction-bowl", bowl, FAINT, BOWL_DELAY_MS),
        across("construction-base", LAYOUT.baseline, MARKED, BASE_DELAY_MS),
    ]
}

/// A line across the figure at `top`, drawing in from the left after `delay_ms`.
fn across(id: &'static str, top: f32, share: f32, delay_ms: u64) -> AnyElement {
    let line = div()
        .absolute()
        .left_0()
        .top(px(top))
        .h(px(1.))
        .bg(line_color(share));
    drawn(line, id, delay_ms, |line, length| {
        line.w(px(LAYOUT.width * length))
    })
}

/// The axis of each capsule, down through the clear space, each drawing in from the top a beat
/// after the one on its left.
fn axes() -> impl Iterator<Item = AnyElement> {
    let ids = [
        "construction-axis-0",
        "construction-axis-1",
        "construction-axis-2",
        "construction-axis-3",
    ];
    CAPSULE_LEFTS
        .iter()
        .zip(ids)
        .enumerate()
        .map(|(index, (left, id))| {
            let centre = LAYOUT.mark_left + (left + CAPSULE_UNITS / 2.) * SCALE;
            let axis = div()
                .absolute()
                .left(px(centre.floor()))
                .top(px(LAYOUT.clear_top))
                .w(px(1.))
                .bg(line_color(FAINT));
            let delay = AXIS_DELAY_MS + AXIS_STAGGER_MS * index as u64;
            drawn(axis, id, delay, |axis, length| {
                axis.h(px(LAYOUT.clear_height * length))
            })
        })
}

/// The dashed edge of the space the mark keeps clear around it.
fn clear_space() -> AnyElement {
    let edge = div()
        .absolute()
        .left(px(MARGIN))
        .top(px(LAYOUT.clear_top))
        .w(px(LAYOUT.clear_width))
        .h(px(LAYOUT.clear_height))
        .border_1()
        .border_dashed()
        .border_color(line_color(MARKED));
    fade_after(edge, "construction-clear-space", CLEAR_DELAY_MS)
}

/// The measures, in the units of the mark: the height of each line, the width of a capsule under
/// the stem, and the clear space.
fn measures() -> AnyElement {
    let above = |top: f32| top - LABEL_HEIGHT - LABEL_LIFT;
    let bowl = LAYOUT.mark_top + BOWL_UNITS_DOWN * SCALE;
    let capsule_width = CAPSULE_UNITS * SCALE;
    let measure_top = LAYOUT.baseline + MEASURE_DROP;
    let clear_right = MARGIN + LAYOUT.clear_width;
    let clear_bottom = LAYOUT.clear_top + LAYOUT.clear_height;
    let group = div()
        .absolute()
        .inset_0()
        .child(label("cap 104").left_0().top(px(above(LAYOUT.mark_top))))
        .child(label("bowl 68").left_0().top(px(above(bowl))))
        .child(label("base 0").left_0().top(px(above(LAYOUT.baseline))))
        .child(capsule_measure(capsule_width).top(px(measure_top)))
        .child(
            label("28")
                .w(px(capsule_width))
                .text_center()
                .left(px(LAYOUT.mark_left))
                .top(px(measure_top + LABEL_LIFT)),
        )
        .child(
            label("clear r 14")
                .right(px(LAYOUT.width - clear_right + LABEL_HEIGHT / 2.))
                .top(px(clear_bottom - LABEL_HEIGHT - LABEL_HEIGHT / 2.)),
        );
    fade_after(group, "construction-measures", MEASURES_DELAY_MS)
}

/// The width of a capsule, `width` pixels: a rule with a tick at each end, under the stem.
fn capsule_measure(width: f32) -> Div {
    let tick = || {
        div()
            .absolute()
            .top(px(-MEASURE_TICK / 2.))
            .w(px(1.))
            .h(px(MEASURE_TICK))
            .bg(rgb(colors().on_ink_muted))
    };
    div()
        .absolute()
        .left(px(LAYOUT.mark_left))
        .w(px(width))
        .h(px(1.))
        .bg(rgb(colors().on_ink_muted))
        .child(tick().left_0())
        .child(tick().right_0())
}

/// A measure, in the data face of the design.
fn label(text: &'static str) -> Div {
    div()
        .absolute()
        .h(px(LABEL_HEIGHT))
        .data_font()
        .text_size(px(LABEL_SIZE))
        .line_height(px(LABEL_HEIGHT))
        .text_color(rgb(colors().on_ink_muted))
        .whitespace_nowrap()
        .child(text)
}

/// `line` drawing in after `delay_ms`, its length set by `extend` from 0 to 1 of its full length.
fn drawn(
    line: Div,
    id: &'static str,
    delay_ms: u64,
    extend: impl Fn(Div, f32) -> Div + 'static,
) -> AnyElement {
    delayed(
        line,
        id,
        Duration::from_millis(delay_ms),
        Animation::new(DRAW).with_easing(|progress| EASE.sample(progress)),
        extend,
    )
    .into_any_element()
}

/// `element` fading in after `delay_ms`, hidden until then.
fn fade_after(element: Div, id: &'static str, delay_ms: u64) -> AnyElement {
    delayed(
        element,
        id,
        Duration::from_millis(delay_ms),
        Animation::new(FADE).with_easing(|progress| EASE.sample(progress)),
        |element, opacity| element.opacity(opacity),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clear_space_keeps_fourteen_units_around_the_mark() {
        let left_gap = LAYOUT.mark_left - MARGIN;

        assert_eq!(left_gap, CLEAR_UNITS * SCALE);
    }

    #[test]
    fn the_baseline_lies_at_the_foot_of_the_stem() {
        assert_eq!(LAYOUT.baseline - LAYOUT.mark_top, MARK_UNITS_HIGH * SCALE);
    }
}
