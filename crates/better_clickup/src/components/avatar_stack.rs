//! People side by side, each avatar overlapping the one before, as a Task or a List shows who
//! works on it.

use clickup::User;
use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, RenderOnce, Styled as _,
    Window, div, px, rgb,
};

use super::Avatar;
use super::avatar::ring_around;
use crate::theme::palette::{BACKGROUND, SURFACE, TEXT_SECONDARY};

/// The white ring that parts an avatar from the one it overlaps.
const RING: Pixels = px(2.);
/// How far each avatar slides over the one before.
const OVERLAP: Pixels = px(6.);
const COUNT_SIZE: Pixels = px(10.);

/// Renders nothing for nobody: the caller says what an empty stack means.
#[derive(IntoElement)]
pub struct AvatarStack {
    avatars: Vec<Avatar>,
    side: Pixels,
    /// How many people are left out, told by a "+n" at the end.
    hidden: usize,
    /// The colour of the rings, that of what the stack lies on.
    ring_color: Hsla,
}

impl AvatarStack {
    /// Every one of `people`, as avatars of `side` (the ring adds to it).
    pub fn new<'a>(people: impl IntoIterator<Item = &'a User>, side: Pixels) -> Self {
        Self {
            avatars: people
                .into_iter()
                .map(|person| avatar(person, side))
                .collect(),
            side,
            hidden: 0,
            ring_color: rgb(SURFACE).into(),
        }
    }

    /// Shows the first `count` people only, and how many more there are.
    pub fn limit(mut self, count: usize) -> Self {
        if self.avatars.len() > count {
            self.hidden += self.avatars.len() - count;
            self.avatars.truncate(count);
        }
        self
    }

    /// Rings the avatars in `color`, that of what the stack lies on, as a row under the pointer.
    pub fn ring_color(mut self, color: Hsla) -> Self {
        self.ring_color = color;
        self
    }

    /// The "+n" closing the stack: a neutral disc of the size of an avatar.
    fn hidden_count(&self) -> Div {
        let count = div()
            .flex()
            .items_center()
            .justify_center()
            .size(self.side)
            .rounded_full()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT_SECONDARY))
            .text_size(COUNT_SIZE)
            .font_weight(FontWeight::SEMIBOLD)
            .child(format!("+{}", self.hidden));
        ring_around(count, RING, self.ring_color)
    }
}

impl RenderOnce for AvatarStack {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let hidden_count = (self.hidden > 0).then(|| overlapping(self.hidden_count()));
        let ring_color = self.ring_color;
        h_flex()
            .flex_none()
            .pl(OVERLAP)
            .children(
                self.avatars
                    .into_iter()
                    .map(|avatar| overlapping(avatar.ring_color(ring_color))),
            )
            .children(hidden_count)
    }
}

/// `element` slid over the one before it.
fn overlapping(element: impl IntoElement) -> Div {
    div().flex_none().ml(-OVERLAP).child(element)
}

/// The avatar of `person`, ringed to part it from the one it overlaps.
fn avatar(person: &User, side: Pixels) -> Avatar {
    Avatar::for_user(person, side).ring(RING)
}
