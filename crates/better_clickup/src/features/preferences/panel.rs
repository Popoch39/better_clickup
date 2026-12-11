//! A panel of the Preferences page: a surface holding one subject, its title and the line that
//! says what it is about over what the caller adds to it.

use gpui_kit::component::v_flex;
use gpui_kit::{Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, rgb};

use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::palette::{BORDER, MUTED, SURFACE};
use crate::theme::typography::Typography as _;

const TITLE_SIZE: f32 = 15.;
const PADDING: f32 = 24.;

/// A panel titled `title`, with `hint` under it; its content follows them.
pub(super) fn panel(title: impl Into<SharedString>, hint: impl Into<SharedString>) -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .child(title.into());
    let hint = div().text_color(rgb(MUTED)).child(hint.into());
    v_flex()
        .gap(px(18.))
        .p(px(PADDING))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(RADIUS_PANEL))
        .child(v_flex().gap(px(4.)).child(title).child(hint))
}
