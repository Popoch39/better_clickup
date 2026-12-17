//! A person's avatar: their picture in a circle, or their initials on their colour, with a white
//! ring where avatars overlap.

use clickup::User;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement as _, Pixels, RenderOnce,
    Rgba, SharedString, SharedUri, Styled as _, StyledImage as _, Window, div, img, px, rgb,
};

use crate::format::initials;
use crate::services::{AvatarLoader, AvatarSource};
use crate::theme::motion::fade_in;
use crate::theme::palette::{
    AVATAR_FALLBACK, AVATAR_FALLBACK_TEXT, SURFACE, clickup_color, readable_on,
};

/// From this side up, initials are set larger, as on the rail; smaller avatars use small ones.
const LARGE_SIDE: Pixels = px(32.);
const LARGE_INITIALS_SIZE: Pixels = px(12.);
const SMALL_INITIALS_SIZE: Pixels = px(10.);

/// The initials always stand in the circle, so it never has a hole; the picture fades in over
/// them once it has loaded.
#[derive(IntoElement)]
pub struct Avatar {
    initials: SharedString,
    side: Pixels,
    color: Option<Rgba>,
    picture: Option<SharedUri>,
    ring: Option<Pixels>,
    ring_color: Hsla,
}

impl Avatar {
    pub fn new(initials: impl Into<SharedString>, side: Pixels) -> Self {
        Self {
            initials: initials.into(),
            side,
            color: None,
            picture: None,
            ring: None,
            ring_color: rgb(SURFACE).into(),
        }
    }

    /// The avatar of `person`: their picture, else their initials on their colour. ClickUp's
    /// initials, else those of their name.
    pub fn for_user(person: &User, side: Pixels) -> Self {
        let initials = person
            .initials
            .clone()
            .map_or_else(|| initials(&person.username), Into::into);
        Self::new(initials, side)
            .color(person.color.as_deref())
            .picture(person.avatar_url.as_deref())
    }

    /// A white ring of `width` around the circle, outside its side, which parts the avatar from
    /// those it overlaps.
    pub fn ring(mut self, width: Pixels) -> Self {
        self.ring = Some(width);
        self
    }

    /// Draws the ring in `color`, that of what the avatar lies on, in place of white.
    pub fn ring_color(mut self, color: Hsla) -> Self {
        self.ring_color = color;
        self
    }

    /// The person's colour, as ClickUp gives it (a hex code such as `#7b68ee`). Without one, or
    /// with one that does not read, the avatar takes the design's.
    pub fn color(mut self, color: Option<&str>) -> Self {
        self.color = clickup_color(color);
        self
    }

    /// The address of the person's picture.
    pub fn picture(mut self, url: Option<&str>) -> Self {
        self.picture = url.map(|url| SharedUri::from(url.to_owned()));
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = (f32::from(self.side) * window.scale_factor()).ceil() as u32;
        // gpui loads the image off the UI thread and draws the view again once it has it.
        let picture = self
            .picture
            .and_then(|uri| window.use_asset::<AvatarLoader>(&AvatarSource { uri, side }, cx))
            .and_then(Result::ok);
        let (background, foreground): (Hsla, Hsla) = match self.color {
            Some(color) => (color.into(), readable_on(color)),
            None => (
                rgb(AVATAR_FALLBACK).into(),
                rgb(AVATAR_FALLBACK_TEXT).into(),
            ),
        };
        let initials_size = if self.side >= LARGE_SIDE {
            LARGE_INITIALS_SIZE
        } else {
            SMALL_INITIALS_SIZE
        };
        let circle = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.side)
            .rounded_full()
            .bg(background)
            .text_color(foreground)
            .text_size(initials_size)
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.initials)
            .when_some(picture, |avatar, picture| {
                let picture = img(picture)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover);
                avatar.child(fade_in(picture, "picture"))
            });
        // The ring is a white disc under the circle rather than a border on it, so that the
        // colour of the circle does not fringe its outer edge.
        match self.ring {
            Some(ring) => ring_around(circle, ring, self.ring_color).into_any_element(),
            None => circle.into_any_element(),
        }
    }
}

/// `element`, a circle, on a disc of `color` `width` wider all round.
pub(super) fn ring_around(element: impl IntoElement, width: Pixels, color: Hsla) -> Div {
    div()
        .flex_none()
        .p(width)
        .rounded_full()
        .bg(color)
        .child(element)
}
