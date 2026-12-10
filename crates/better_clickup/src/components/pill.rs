//! A small rounded chip with a word in it: a tag, a due date.

use gpui_kit::{
    App, Div, IntoElement, ParentElement as _, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, div, px, rgb,
};

use crate::theme::palette::{BACKGROUND, TEXT_SECONDARY};
use crate::theme::typography::SMALL_TEXT_SIZE;

/// Neutral by default; callers colour it, or pad it more, through `Styled`.
#[derive(IntoElement)]
pub struct Pill {
    base: Div,
    label: SharedString,
}

impl Pill {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            base: div()
                .flex_none()
                .px(px(8.))
                .py(px(2.))
                .rounded_full()
                .bg(rgb(BACKGROUND))
                .text_color(rgb(TEXT_SECONDARY))
                .text_size(px(SMALL_TEXT_SIZE))
                .whitespace_nowrap(),
            label: label.into(),
        }
    }
}

impl Styled for Pill {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Pill {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.base.child(self.label)
    }
}
