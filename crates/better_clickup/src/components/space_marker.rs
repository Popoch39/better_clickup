//! The square that stands for a Space in its row: its avatar, or its initial on its color.

use clickup::Space;
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce,
    SharedUri, Styled as _, StyledImage as _, Window, div, img, px, rgb,
};

use crate::format::initial;
use crate::services::{AvatarLoader, AvatarSource};
use crate::theme::motion::fade_in;
use crate::theme::palette::{clickup_color, colors, readable_on};
use crate::theme::typography::Typography as _;

/// The side of the square, in logical pixels.
const SIDE: Pixels = px(20.);
const RADIUS: Pixels = px(6.);
const INITIAL_SIZE: Pixels = px(11.);

/// The initial stands in the square until the avatar has loaded, then the avatar fades in in its
/// place. Never both: the edge of the initial's fill would show through the anti-aliased edge of
/// the avatar as a light fringe.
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
        let marker = div().flex_none().size(SIDE);
        match avatar {
            Some(avatar) => {
                let avatar = img(avatar)
                    .size_full()
                    .rounded(RADIUS)
                    .object_fit(ObjectFit::Cover);
                marker.child(fade_in(avatar, "avatar"))
            }
            None => marker.child(self.initial.size_full()),
        }
    }
}

/// The initial of a Space on its color, or on a neutral one.
fn initial_marker(space: &Space) -> Div {
    let (background, foreground): (Hsla, Hsla) = match clickup_color(space.color.as_deref()) {
        Some(color) => (color.into(), readable_on(color)),
        None => (rgb(colors().background).into(), rgb(colors().muted).into()),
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
