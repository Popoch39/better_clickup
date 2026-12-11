//! The square that stands for a Workspace: its initial on ink.

use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::format::initial;
use crate::theme::palette::{INK, SURFACE};
use crate::theme::typography::Typography as _;

/// The side of the square, its radius and the size of its initial, in logical pixels.
struct Shape {
    side: f32,
    radius: f32,
    initial_size: f32,
}

/// The mark of the Workspace selector.
const REGULAR: Shape = Shape {
    side: 26.,
    radius: 8.,
    initial_size: 13.,
};
/// The mark of a row among others, the size of a Space marker.
const SMALL: Shape = Shape {
    side: 20.,
    radius: 6.,
    initial_size: 11.,
};

#[derive(IntoElement)]
pub struct WorkspaceMark {
    initial: SharedString,
    shape: Shape,
}

impl WorkspaceMark {
    pub fn new(name: &str) -> Self {
        Self {
            initial: initial(name),
            shape: REGULAR,
        }
    }

    /// The size of a Space marker, for a row among others.
    pub fn small(mut self) -> Self {
        self.shape = SMALL;
        self
    }
}

impl RenderOnce for WorkspaceMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Shape {
            side,
            radius,
            initial_size,
        } = self.shape;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(radius))
            .bg(rgb(INK))
            .text_color(rgb(SURFACE))
            .display_font()
            .font_weight(FontWeight::BOLD)
            .text_size(px(initial_size))
            .child(self.initial)
    }
}
