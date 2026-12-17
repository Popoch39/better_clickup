//! The mark of a Task assigned to nobody: an empty seat.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::colors;

/// The dashed circle of a Task assigned to nobody, and its edge.
const UNASSIGNED_SIDE: f32 = 22.;
const UNASSIGNED_EDGE: f32 = 1.5;
const UNASSIGNED_ICON_SIZE: f32 = 12.;
/// The smaller seat of a row of the List view, as high as its avatars, and its person.
const SMALL_SIDE: f32 = 17.;
const SMALL_ICON_SIZE: f32 = 11.;

/// An empty seat: a person on a dashed circle.
pub fn unassigned_mark() -> Div {
    seat(UNASSIGNED_SIDE, UNASSIGNED_ICON_SIZE)
}

/// The empty seat of a row of the List view, as high as the avatars of a row.
pub fn small_unassigned_mark() -> Div {
    seat(SMALL_SIDE, SMALL_ICON_SIZE)
}

/// A dashed circle of `side` inside its edge, with a person of `icon_size` on it.
fn seat(side: f32, icon_size: f32) -> Div {
    let side = side + UNASSIGNED_EDGE * 2.;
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
        .border_color(rgb(colors().unassigned))
        .text_color(rgb(colors().muted))
        .child(Icon::new(IconName::User).size(px(icon_size)))
}
