//! When the animation clock gpui shares across the app started. gpui poses every timed
//! transformation of an SVG on that clock, which it keeps to itself, so a motion that must be at a
//! given point at a given instant, such as the bar of a toast emptying from the time it has left,
//! reads its start from here.

use std::time::Instant;

use gpui_kit::{App, Global};

struct AnimationEpoch(Instant);

impl Global for AnimationEpoch {}

/// Takes now as the start of the shared animation clock. Called first thing once the app runs:
/// gpui starts its clock as it makes the app, a moment before, and a motion that many
/// milliseconds early moves by no visible distance.
pub fn record_animation_epoch(cx: &mut App) {
    let now = cx.background_executor().now();
    cx.set_global(AnimationEpoch(now));
}

/// When the shared animation clock started, taken as now if it was not recorded yet.
pub fn animation_epoch(cx: &mut App) -> Instant {
    if let Some(AnimationEpoch(epoch)) = cx.try_global::<AnimationEpoch>() {
        return *epoch;
    }
    record_animation_epoch(cx);
    cx.global::<AnimationEpoch>().0
}
