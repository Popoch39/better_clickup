//! The top row of a card: the custom id of its Task.

use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};
use gpui_kit::{Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, rgb};

/// The custom id of the Task, as the card draws it; nothing when it has none.
pub fn id_row(custom_id: Option<SharedString>) -> Option<Div> {
    custom_id.map(|custom_id| {
        div()
            .min_w_0()
            .truncate()
            .data_font()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(colors().muted))
            .child(custom_id)
    })
}
