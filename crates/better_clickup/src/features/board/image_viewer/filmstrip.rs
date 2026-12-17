//! The strip of thumbnails at the bottom of the viewer, one per image of the gallery: the one
//! shown stands out in a ring, a click on another shows it. It scrolls sideways when the gallery
//! holds more than the window has room for, keeping the image shown in view.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, ClickEvent, Context, Div, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, img, px, rgb, white,
};

use super::controls::scrim_color;
use super::gallery::Gallery;
use super::stage::ARROW_ROOM;
use super::view::ImageViewer;
use crate::components::{ClickHandler, PointerState, Shimmer};
use crate::features::board::card_cover::{Cover, CoverSize};
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const THUMB_SIDE: f32 = 52.;
const THUMB_RADIUS: f32 = 8.;
/// The size a thumbnail's image is fitted to, in logical pixels.
const THUMB_SIZE: CoverSize = CoverSize {
    width: THUMB_SIDE,
    height: THUMB_SIDE,
};
const THUMB_GAP: f32 = 6.;
const STRIP_PADDING: f32 = 6.;
/// The room kept under the strip, from the bottom of the window.
const BOTTOM_MARGIN: f32 = 20.;
/// The height of the strip with the room under it: what the image leaves it.
pub(super) const FILMSTRIP_HEIGHT: f32 = THUMB_SIDE + 2. * STRIP_PADDING + BOTTOM_MARGIN;
/// How dark the well the thumbnails sit in is, over the scrim.
const WELL_OPACITY: f32 = 0.5;
/// How visible a thumbnail is: the one shown, one under the pointer, the others.
const SHOWN_OPACITY: f32 = 1.;
const HOVER_OPACITY: f32 = 0.85;
const REST_OPACITY: f32 = 0.5;
const UNAVAILABLE_ICON_SIZE: f32 = 16.;

/// The strip of the thumbnails of `gallery`, as visible as `progress`, scrolled by `scroll`.
pub(super) fn filmstrip(
    gallery: &Gallery,
    scroll: &ScrollHandle,
    progress: f32,
    cx: &mut Context<ImageViewer>,
) -> Div {
    let shown = gallery.current_index();
    let thumbnails = gallery.images().iter().enumerate().map(|(index, image)| {
        let show = cx.listener(move |viewer, _: &ClickEvent, _, cx| viewer.show(index, cx));
        Thumbnail::new(image.cover().clone(), index == shown, Box::new(show))
    });
    let strip = div()
        .id("image-viewer-filmstrip")
        .flex()
        .min_w_0()
        .max_w_full()
        .gap(px(THUMB_GAP))
        .p(px(STRIP_PADDING))
        .rounded(px(RADIUS_PANEL))
        .bg(scrim_color(WELL_OPACITY))
        .overflow_x_scroll()
        .track_scroll(scroll)
        // A click between two thumbnails is not one on the scrim, which would close the viewer.
        .occlude()
        .children(thumbnails);
    h_flex()
        .flex_none()
        .h(px(FILMSTRIP_HEIGHT))
        .pb(px(BOTTOM_MARGIN))
        .px(px(ARROW_ROOM))
        .justify_center()
        .opacity(progress)
        .child(strip)
}

/// The thumbnail of one image of the gallery.
#[derive(IntoElement)]
struct Thumbnail {
    id: ElementId,
    cover: Cover,
    /// Whether its image is the one the viewer shows.
    shown: bool,
    on_click: ClickHandler,
}

impl Thumbnail {
    fn new(cover: Cover, shown: bool, on_click: ClickHandler) -> Self {
        Self {
            id: ElementId::from((
                ElementId::from("image-viewer-thumbnail"),
                cover.image_id().clone(),
            )),
            cover,
            shown,
            on_click,
        }
    }
}

impl RenderOnce for Thumbnail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let target = match (self.shown, pointer.hovered(cx)) {
            (true, _) => SHOWN_OPACITY,
            (false, true) => HOVER_OPACITY,
            (false, false) => REST_OPACITY,
        };
        let opacity = ease_control((self.id.clone(), "opacity"), target, window, cx);
        let ring = ease_control(
            (self.id.clone(), "ring"),
            if self.shown { 1. } else { 0. },
            window,
            cx,
        );
        let ring_color: Hsla = white();
        pointer
            .attach(div().id(self.id.clone()))
            .flex_none()
            .size(px(THUMB_SIDE))
            .rounded(px(THUMB_RADIUS))
            .overflow_hidden()
            .border_2()
            .border_color(ring_color.opacity(ring))
            .bg(rgb(colors().border_soft))
            .opacity(opacity)
            .cursor_pointer()
            .on_click(self.on_click)
            .child(thumbnail_picture(&self.cover, window, cx))
    }
}

/// The image of a thumbnail, cropped to fill it, as far as it is loaded.
fn thumbnail_picture(cover: &Cover, window: &mut Window, cx: &mut App) -> Div {
    let picture = div().size_full().flex().items_center().justify_center();
    match cover.load(THUMB_SIZE, window, cx) {
        None => picture.child(Shimmer::new(THUMB_SIDE).size_full()),
        Some(Ok(image)) => picture.child(img(image).size_full().object_fit(ObjectFit::Cover)),
        Some(Err(_)) => picture
            .text_color(rgb(colors().muted))
            .child(Icon::new(IconName::ImageOff).size(px(UNAVAILABLE_ICON_SIZE))),
    }
}
