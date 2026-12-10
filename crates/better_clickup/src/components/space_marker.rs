//! The square that stands for a Space in its row: its avatar, or its initial on its color.

use clickup::Space;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce,
    Rgba, SharedUri, Styled as _, StyledImage as _, Window, div, img, px, rgb,
};

use crate::format::initial;
use crate::services::{AvatarLoader, AvatarSource};
use crate::theme::motion::fade_in;
use crate::theme::palette::{BACKGROUND, MUTED, readable_on};
use crate::theme::typography::Typography as _;

/// The side of the square, in logical pixels.
const SIDE: Pixels = px(20.);
const RADIUS: Pixels = px(6.);
const INITIAL_SIZE: Pixels = px(11.);

/// The initial always stands in the square, so the row never has a hole; the avatar fades in
/// over it once it has loaded.
#[derive(IntoElement)]
pub struct SpaceMarker {
    avatar_url: Option<SharedUri>,
    initial: Div,
}

impl SpaceMarker {
    pub fn new(space: &Space) -> Self {
        Self {
            avatar_url: space.avatar_url.clone().map(SharedUri::from),
            initial: initial_marker(space),
        }
    }
}

impl RenderOnce for SpaceMarker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = (f32::from(SIDE) * window.scale_factor()).ceil() as u32;
        // gpui loads the image off the UI thread and draws the view again once it has it.
        let avatar = self
            .avatar_url
            .and_then(|uri| window.use_asset::<AvatarLoader>(&AvatarSource { uri, side }, cx))
            .and_then(Result::ok);
        div()
            .relative()
            .flex_none()
            .size(SIDE)
            .child(self.initial.size_full())
            .when_some(avatar, |marker, avatar| {
                let avatar = img(avatar)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(RADIUS)
                    .object_fit(ObjectFit::Cover);
                marker.child(fade_in(avatar, "avatar"))
            })
    }
}

/// The initial of a Space on its color, or on a neutral one.
fn initial_marker(space: &Space) -> Div {
    let color = space
        .color
        .as_deref()
        .and_then(|color| Rgba::try_from(color).ok());
    let (background, foreground): (Hsla, Hsla) = match color {
        Some(color) => (color.into(), readable_on(color)),
        None => (rgb(BACKGROUND).into(), rgb(MUTED).into()),
    };
    div()
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS)
        .bg(background)
        .text_color(foreground)
        .display_font()
        .font_weight(FontWeight::BOLD)
        .text_size(INITIAL_SIZE)
        .child(initial(&space.name))
}
