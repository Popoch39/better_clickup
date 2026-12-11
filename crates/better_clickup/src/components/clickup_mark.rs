//! The mark of ClickUp in its colours: a chevron over a smile. The chevron can lift a little, as
//! it does under the pointer on the button that signs in through ClickUp.

use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, img, px,
};

use crate::app::{CLICKUP_MARK_BOTTOM, CLICKUP_MARK_TOP};

#[derive(IntoElement)]
pub struct ClickUpMark {
    side: f32,
    lift: f32,
}

impl ClickUpMark {
    /// The mark in a square `side` pixels wide.
    pub fn new(side: f32) -> Self {
        Self { side, lift: 0. }
    }

    /// Lifts the chevron `lift` pixels above its place.
    pub fn lift(mut self, lift: f32) -> Self {
        self.lift = lift;
        self
    }
}

impl RenderOnce for ClickUpMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let side = px(self.side);
        let stroke = |path: &'static str| img(path).absolute().top_0().left_0().size(side);
        div()
            .relative()
            .flex_none()
            .size(side)
            .child(stroke(CLICKUP_MARK_BOTTOM))
            .child(stroke(CLICKUP_MARK_TOP).top(px(-self.lift)))
    }
}
