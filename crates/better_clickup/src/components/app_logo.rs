//! The mark of the application: its initial on an ink square.

use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::theme::palette::{INK, SURFACE};
use crate::theme::typography::Typography as _;

/// The side of the mark in the rail.
const SIDE: f32 = 36.;
/// The corner radius and the size of the initial, as shares of the side.
const RADIUS_SHARE: f32 = 0.3;
const INITIAL_SHARE: f32 = 0.44;

#[derive(IntoElement)]
pub struct AppLogo {
    side: f32,
}

impl AppLogo {
    pub fn new() -> Self {
        Self { side: SIDE }
    }

    /// The mark `side` pixels wide, its corners and its initial in proportion.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }
}

impl Default for AppLogo {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for AppLogo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let side = self.side;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px((side * RADIUS_SHARE).round()))
            .bg(rgb(INK))
            .text_color(rgb(SURFACE))
            .display_font()
            .font_weight(FontWeight::BOLD)
            .text_size(px((side * INITIAL_SHARE).round()))
            .child("B")
    }
}
