//! A key of the keyboard drawn as a small cap, where the interface hints at a shortcut.

use gpui_kit::{
    App, Div, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, px, relative, rgb,
};

use crate::theme::palette::{BACKGROUND, BORDER, SURFACE, TEXT_SECONDARY};

const TEXT_SIZE: f32 = 11.;
const LINE_HEIGHT: f32 = 1.2;
const RADIUS: f32 = 6.;

/// Filled with the colour of the window, to sit on a white surface; callers pad it otherwise
/// through `Styled`.
#[derive(IntoElement)]
pub struct KeyCap {
    base: Div,
    label: SharedString,
}

impl KeyCap {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            base: div()
                .flex_none()
                .px(px(7.))
                .py(px(2.))
                .rounded(px(RADIUS))
                .bg(rgb(BACKGROUND))
                .text_color(rgb(TEXT_SECONDARY))
                .text_size(px(TEXT_SIZE))
                .line_height(relative(LINE_HEIGHT))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap(),
            label: label.into(),
        }
    }

    /// A white cap with an edge, to sit on a tinted surface such as a highlighted row.
    pub fn outlined(mut self) -> Self {
        self.base = self
            .base
            .px(px(5.))
            .py(px(1.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER));
        self
    }
}

impl Styled for KeyCap {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for KeyCap {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.base.child(self.label)
    }
}
