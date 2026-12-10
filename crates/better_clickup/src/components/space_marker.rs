//! The square that stands for a Space in its row: its avatar, or its initial on its color.

use clickup::Space;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::label::Label;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Hsla, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce, Rgba,
    SharedString, SharedUri, Styled as _, StyledImage as _, Window, black, div, img, px, white,
};

use crate::services::{AvatarLoader, AvatarSource};
use crate::theme::motion::fade_in;

/// The side of the square, in logical pixels.
const SIDE: Pixels = px(24.);
/// Above this relative luminance, black text reads better than white on a color.
const LIGHT_COLOR_LUMINANCE: f32 = 0.6;

/// The initial always stands in the square, so the row never has a hole; the avatar fades in
/// over it once it has loaded.
#[derive(IntoElement)]
pub struct SpaceMarker {
    avatar_url: Option<SharedUri>,
    initial: Div,
}

impl SpaceMarker {
    pub fn new(space: &Space, cx: &App) -> Self {
        Self {
            avatar_url: space.avatar_url.clone().map(SharedUri::from),
            initial: initial_marker(space, cx),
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
                    .rounded_sm()
                    .object_fit(ObjectFit::Cover);
                marker.child(fade_in(avatar, "avatar"))
            })
    }
}

/// The initial of a Space on its color, or on a neutral one.
fn initial_marker(space: &Space, cx: &App) -> Div {
    let theme = cx.theme();
    let color = space
        .color
        .as_deref()
        .and_then(|color| Rgba::try_from(color).ok());
    let (background, foreground) = match color {
        Some(color) => (Hsla::from(color), readable_on(color)),
        None => (theme.muted, theme.muted_foreground),
    };
    div()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .bg(background)
        .child(Label::new(initial(&space.name)).text_color(foreground))
}

/// The first letter of a name, in upper case.
fn initial(name: &str) -> SharedString {
    name.trim()
        .chars()
        .next()
        .map(|first| first.to_uppercase().collect::<String>())
        .unwrap_or_default()
        .into()
}

/// The text color that stands out on `background`.
fn readable_on(background: Rgba) -> Hsla {
    let luminance = 0.299 * background.r + 0.587 * background.g + 0.114 * background.b;
    if luminance > LIGHT_COLOR_LUMINANCE {
        black()
    } else {
        white()
    }
}
