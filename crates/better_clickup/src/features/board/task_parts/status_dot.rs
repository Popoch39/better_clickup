//! The round mark of a Status, in the colour ClickUp gives it.

use gpui_kit::{Div, Hsla, Styled as _, div, px, rgb};

use crate::theme::palette::{STATUS_FALLBACK, clickup_color};

const STATUS_DOT_SIDE: f32 = 8.;

/// The colour ClickUp gives a Status, such as `#3b5bdb`, or a neutral grey when it gives none
/// that reads.
pub fn status_color(color: Option<&str>) -> Hsla {
    clickup_color(color)
        .unwrap_or_else(|| rgb(STATUS_FALLBACK))
        .into()
}

/// The round mark of a Status, in its colour.
pub fn status_dot(color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(STATUS_DOT_SIDE))
        .rounded_full()
        .bg(color)
}
