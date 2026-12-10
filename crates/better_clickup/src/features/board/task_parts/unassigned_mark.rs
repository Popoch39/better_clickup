//! The mark of a Task assigned to nobody: an empty seat.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::{MUTED, UNASSIGNED};

/// The dashed circle of a Task assigned to nobody, and its edge.
const UNASSIGNED_SIDE: f32 = 22.;
const UNASSIGNED_EDGE: f32 = 1.5;
const UNASSIGNED_ICON_SIZE: f32 = 12.;

/// An empty seat: a person on a dashed circle.
pub fn unassigned_mark() -> Div {
    let side = UNASSIGNED_SIDE + UNASSIGNED_EDGE * 2.;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        // Dashes only draw well on a radius of exactly half the side.
        .rounded(px(side / 2.))
        .border(px(UNASSIGNED_EDGE))
        .border_dashed()
        .border_color(rgb(UNASSIGNED))
        .text_color(rgb(MUTED))
        .child(Icon::new(IconName::User).size(px(UNASSIGNED_ICON_SIZE)))
}
