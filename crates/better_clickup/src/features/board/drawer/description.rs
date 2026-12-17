//! The description of a Task in the drawer, as plain text in a sunken well.

use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px,
    relative, rgb,
};

use crate::theme::metrics::RADIUS_CARD;
use crate::theme::palette::colors;

const PADDING: f32 = 14.;
const LINE_HEIGHT: f32 = 1.55;

#[derive(IntoElement)]
pub(super) struct Description {
    /// The text, with its line breaks; none for a Task without a description.
    text: Option<SharedString>,
}

impl Description {
    pub(super) fn new(text: Option<&str>) -> Self {
        Self {
            text: text.map(|text| SharedString::from(text.to_owned())),
        }
    }
}

impl RenderOnce for Description {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let well = div()
            .p(px(PADDING))
            .rounded(px(RADIUS_CARD))
            .bg(rgb(colors().well))
            .line_height(relative(LINE_HEIGHT));
        match self.text {
            Some(text) => well.text_color(rgb(colors().text_strong)).child(text),
            None => well.text_color(rgb(colors().muted)).child("No description"),
        }
    }
}
