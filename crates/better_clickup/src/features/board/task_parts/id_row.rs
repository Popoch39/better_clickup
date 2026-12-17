//! The top row of a card: the custom id of its Task and its priority.

use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, rgb,
};

/// The custom id of the Task on the left, its priority on the right, as the card draws it;
/// nothing when it has neither.
pub fn id_row(custom_id: Option<SharedString>, priority: Option<AnyElement>) -> Option<Div> {
    if custom_id.is_none() && priority.is_none() {
        return None;
    }
    let row = h_flex()
        .items_center()
        .gap(px(8.))
        .when_some(custom_id, |row, custom_id| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .display_font()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(rgb(colors().muted))
                    .child(custom_id),
            )
        })
        .child(div().flex_1())
        .children(priority);
    Some(row)
}
