//! The round mark of a Status, or of a List, in the colour ClickUp gives it.

use gpui_kit::{Div, Hsla, Styled as _, div, px};

const STATUS_DOT_SIDE: f32 = 8.;

/// The round mark of a Status, or of a List, in its colour.
pub fn status_dot(color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(STATUS_DOT_SIDE))
        .rounded_full()
        .bg(color)
}
