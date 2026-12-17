//! The surface of the date picker, the popover surface every chip opens, and the lines that
//! divide it.

use gpui_kit::{AnimationElement, Div, Styled as _, div, px, rgb};

use crate::features::board::task_detail::popover_surface;
use crate::theme::palette::colors;

pub use popover_surface::surface;

/// The width of the lines between the parts of the panel.
pub const DIVIDER: f32 = 1.;

/// Brings `surface` in as the date picker opens; each opening is its own number, so that each
/// plays it.
pub fn enter(surface: Div, opening: u64) -> AnimationElement<Div> {
    popover_surface::enter(surface, "date-picker-enter", opening)
}

/// A line across the panel.
pub fn divider() -> Div {
    div().flex_none().h(px(DIVIDER)).bg(rgb(colors().border))
}

/// A line down the panel.
pub fn vertical_divider() -> Div {
    div()
        .flex_none()
        .w(px(DIVIDER))
        .h_full()
        .bg(rgb(colors().border))
}
