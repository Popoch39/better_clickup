//! The round mark of a Status before a Task, as ClickUp draws it: a ring in the colour of the
//! Status, with a dot while work is in progress, filled under a white tick once the Task is done.

use clickup::{Status, StatusKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, Hsla, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::{colors, status_color};

/// The ring, inside its edge, and its edge.
const RING_SIDE: f32 = 13.;
const RING_EDGE: f32 = 1.6;
/// The dot inside the ring of a Status in progress, and the band of the surface between it and
/// the ring.
const DOT_SIDE: f32 = 6.;
const DOT_INSET: f32 = (RING_SIDE - DOT_SIDE) / 2.;
const TICK_SIZE: f32 = 10.;

/// The ring of a Task at `status`, as a row of the List view draws it: filled once the Task is
/// done, with the dot of a Status in progress.
pub fn task_status_ring(status: &Status) -> Div {
    let done = if status.is_done() { 1. } else { 0. };
    let in_progress = status.kind == StatusKind::Custom;
    status_ring(status_color(status.color.as_deref()), done, in_progress)
}

/// The ring in `color`, filled by `done` from 0 to 1 under a white tick, with the dot of a
/// Status in progress.
pub fn status_ring(color: Hsla, done: f32, in_progress: bool) -> Div {
    let fill = div()
        .absolute()
        .inset_0()
        .rounded_full()
        .bg(color.opacity(done));
    let tick = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .opacity(done)
        .child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().surface)),
        );
    let side = RING_SIDE + 2. * RING_EDGE;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded_full()
        .border(px(RING_EDGE))
        .border_color(color)
        .bg(rgb(colors().surface))
        .when(in_progress, |ring| ring.child(dot(color)))
        .child(fill)
        .child(tick)
}

/// The dot of a Status in progress: a disc in `color` filling the ring, under a band of the
/// surface as wide on every side. One quad, whose band the renderer draws evenly: a disc centred
/// by layout lands half a device pixel off at a fractional scale, as gpui rounds its size and its
/// place to device pixels apart.
fn dot(color: Hsla) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded_full()
        .bg(color)
        .border(px(DOT_INSET))
        .border_color(rgb(colors().surface))
}
