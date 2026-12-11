//! The mark of the application: its initial on an ink square.

use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::theme::palette::{INK, SURFACE};
use crate::theme::typography::Typography as _;

const SIDE: f32 = 36.;
const RADIUS: f32 = 11.;
const INITIAL_SIZE: f32 = 16.;

#[derive(IntoElement)]
pub struct AppLogo;

impl RenderOnce for AppLogo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SIDE))
            .rounded(px(RADIUS))
            .bg(rgb(INK))
            .text_color(rgb(SURFACE))
            .display_font()
            .font_weight(FontWeight::BOLD)
            .text_size(px(INITIAL_SIZE))
            .child("B")
    }
}
