//! The ring of the Status of a Subtask, as the Spatial sheet draws its checkbox: in the colour of
//! the Status, with a dot while it is in progress, filled under a tick once it is done.

use clickup::{Status, StatusKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::{colors, status_color};

/// The ring, inside its edge, and its edge: as large as the checkbox of the design.
const RING_SIDE: f32 = 12.;
const RING_EDGE: f32 = 1.6;
/// The dot inside the ring of a Status in progress.
const DOT_SIDE: f32 = 5.;
const TICK_SIZE: f32 = 10.;

/// The ring of `status`.
pub fn status_ring(status: &Status) -> Div {
    let color = status_color(status.color.as_deref());
    let side = RING_SIDE + 2. * RING_EDGE;
    let ring = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded_full()
        .border(px(RING_EDGE))
        .border_color(color);
    if status.is_done() {
        return ring.bg(color).child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().surface)),
        );
    }
    ring.bg(rgb(colors().surface))
        .when(status.kind == StatusKind::Custom, |ring| {
            ring.child(div().size(px(DOT_SIDE)).rounded_full().bg(color))
        })
}
