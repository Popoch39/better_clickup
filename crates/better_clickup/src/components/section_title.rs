//! The small upper-case title over a section: the Spaces of the sidebar, a group of results.

use gpui_kit::{Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, rgb};

use crate::theme::palette::colors;

const TEXT_SIZE: f32 = 11.;

/// `title` is given in upper case: gpui does not transform text. Callers pad it.
pub fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors().muted))
        .child(title.into())
}
