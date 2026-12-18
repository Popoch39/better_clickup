//! The checkbox of the Spatial design: an edge around the surface, which fills with ink under a
//! white mark as it is ticked. The Checklist items tick it, and the List view checks its rows and
//! its groups with it.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::colors;

/// The box, as large as the checkbox of the design.
pub const CHECK_BOX_SIDE: f32 = 16.;
const RADIUS: f32 = 4.;
const EDGE: f32 = 1.5;
const MARK_SIZE: f32 = 11.;

/// What the box shows once it is ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckMark {
    /// A tick: the box is checked.
    Tick,
    /// A dash: some of what the box stands for is checked, not all of it.
    Dash,
}

impl CheckMark {
    fn icon(self) -> IconName {
        match self {
            Self::Tick => IconName::Check,
            Self::Dash => IconName::Minus,
        }
    }
}

/// The box, filled with ink under `mark` as `ticked` goes from 0 to 1.
pub fn check_box(ticked: f32, mark: CheckMark) -> Div {
    let fill = div()
        .absolute()
        .inset_0()
        .rounded(px(RADIUS))
        .bg(rgb(colors().ink).opacity(ticked))
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(mark.icon())
                .size(px(MARK_SIZE))
                .text_color(rgb(colors().on_ink).opacity(ticked)),
        );
    let inside = div()
        .size_full()
        .rounded(px(RADIUS - EDGE))
        .bg(rgb(colors().surface));
    div()
        .relative()
        .flex_none()
        .size(px(CHECK_BOX_SIDE))
        .p(px(EDGE))
        .rounded(px(RADIUS))
        .bg(rgb(colors().border_strong))
        .child(inside)
        .child(fill)
}
