//! The priority of a Task: a square in its colour, and its name.

use clickup::Priority;
use gpui_kit::component::h_flex;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::theme::palette::{
    PRIORITY_HIGH, PRIORITY_LOW, PRIORITY_NORMAL, PRIORITY_URGENT, TEXT_SECONDARY,
};
use crate::theme::typography::SMALL_TEXT_SIZE;

const PRIORITY_MARK_SIDE: f32 = 8.;

/// The coloured square of a priority and its name.
pub fn priority_mark(priority: Priority) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(TEXT_SECONDARY))
        .child(
            div()
                .flex_none()
                .size(px(PRIORITY_MARK_SIDE))
                .rounded(px(2.))
                .bg(rgb(priority_color(priority))),
        )
        .child(priority_label(priority))
}

/// The name of a priority, as the card and the menus show it.
pub fn priority_label(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "Urgent",
        Priority::High => "High",
        Priority::Normal => "Normal",
        Priority::Low => "Low",
    }
}

/// The colour of a priority, as its mark and its flag show it.
pub fn priority_color(priority: Priority) -> u32 {
    match priority {
        Priority::Urgent => PRIORITY_URGENT,
        Priority::High => PRIORITY_HIGH,
        Priority::Normal => PRIORITY_NORMAL,
        Priority::Low => PRIORITY_LOW,
    }
}
