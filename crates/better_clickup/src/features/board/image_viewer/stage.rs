//! The image the viewer shows, in the room between its bars: whole, as large as that room allows
//! at its own pixels. It grows to its place as the viewer opens, and slides in from the side the
//! viewer goes to as the image changes.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderImage, Size, Styled as _, Window, div, img, px, rgb, size,
};

use super::controls::TOP_BAR_HEIGHT;
use super::filmstrip::FILMSTRIP_HEIGHT;
use super::gallery::ViewedImage;
use crate::components::Shimmer;
use crate::features::board::card_cover::unavailable;
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{fade_in, switch_in};
use crate::theme::palette::colors;

/// The room kept either side of the image, wide enough for the arrows when there are several
/// images to go through.
pub(super) const ARROW_ROOM: f32 = 88.;
const SIDE_MARGIN: f32 = 56.;
/// The room kept under the image when no strip of thumbnails is there: as much as above it.
const BOTTOM_MARGIN: f32 = TOP_BAR_HEIGHT;
/// The room kept between the image and the bars above and below it.
const STAGE_PADDING_Y: f32 = 8.;
/// The size of the room the image takes while it loads or when it cannot be read.
const PLACEHOLDER: Size<f32> = Size {
    width: 480.,
    height: 300.,
};
/// How small the image starts as the viewer opens, as a share of its size.
const START_SCALE: f32 = 0.96;
/// How far below its place the image starts as the viewer opens.
const RISE: f32 = 10.;

/// An image ready to show: what draws it, and the size it shows at.
pub(super) struct Shown {
    element: AnyElement,
    size: Size<f32>,
}

/// The room the image may take: the window less the bars above and below it, and less the room
/// either side, which holds the arrows when the gallery holds `several` images.
pub(super) fn room(window: &Window, several: bool) -> Size<f32> {
    let viewport = window.viewport_size();
    let (side, below) = if several {
        (ARROW_ROOM, FILMSTRIP_HEIGHT)
    } else {
        (SIDE_MARGIN, BOTTOM_MARGIN)
    };
    size(
        (f32::from(viewport.width) - 2. * side).max(1.),
        (f32::from(viewport.height) - TOP_BAR_HEIGHT - below - 2. * STAGE_PADDING_Y).max(1.),
    )
}

/// `image` as far as it is loaded, at the size it shows at within `room`: a shimmer while it
/// loads, a word when it cannot be read.
pub(super) fn shown_image(
    image: &ViewedImage,
    room: Size<f32>,
    window: &mut Window,
    cx: &mut App,
) -> Shown {
    match image.cover().load_whole(window, cx) {
        None => Shown {
            element: Shimmer::new(PLACEHOLDER.width)
                .size_full()
                .rounded(px(RADIUS_PANEL))
                .into_any_element(),
            size: within(PLACEHOLDER, room),
        },
        Some(Err(_)) => Shown {
            element: unavailable()
                .rounded(px(RADIUS_PANEL))
                .bg(rgb(colors().surface))
                .into_any_element(),
            size: within(PLACEHOLDER, room),
        },
        Some(Ok(loaded)) => {
            let picture = img(loaded.clone()).size_full().rounded(px(RADIUS_PANEL));
            let id = format!("image-viewer-{}", image.cover().image_id());
            Shown {
                element: fade_in(div().size_full().child(picture), id).into_any_element(),
                size: within(natural_size(&loaded, window), room),
            }
        }
    }
}

/// The size of `image` at its own pixels on the screen.
fn natural_size(image: &Arc<RenderImage>, window: &Window) -> Size<f32> {
    let pixels = image.size(0);
    let scale = window.scale_factor();
    size(
        pixels.width.0 as f32 / scale,
        pixels.height.0 as f32 / scale,
    )
}

/// `natural` shrunk to stand whole within `room`, keeping its shape; never enlarged.
pub(super) fn within(natural: Size<f32>, room: Size<f32>) -> Size<f32> {
    let shrink = (room.width / natural.width.max(1.))
        .min(room.height / natural.height.max(1.))
        .min(1.);
    size(natural.width * shrink, natural.height * shrink)
}

/// `shown`, at its size, growing to it and rising to its place as `progress` goes from 0 to 1.
/// Once the image changed, `switch` keys its slide in and says how far to the side it starts.
/// A click on it is not one on the scrim under it.
pub(super) fn arriving(shown: Shown, progress: f32, switch: Option<(ElementId, f32)>) -> Div {
    let scale = START_SCALE + (1. - START_SCALE) * progress;
    let picture = div()
        .size_full()
        .rounded(px(RADIUS_PANEL))
        .shadow(sheet_shadow(progress))
        .child(shown.element);
    let picture = match switch {
        Some((id, from)) => switch_in(picture, id, from).into_any_element(),
        None => picture.into_any_element(),
    };
    div()
        .relative()
        .flex_none()
        .top(px(RISE * (1. - progress)))
        .w(px(shown.size.width * scale))
        .h(px(shown.size.height * scale))
        .opacity(progress)
        .occlude()
        .child(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_larger_than_the_room_is_shrunk_to_stand_whole() {
        let shown = within(size(3000., 1000.), size(1500., 900.));

        assert_eq!((shown.width, shown.height), (1500., 500.));
    }

    #[test]
    fn an_image_smaller_than_the_room_shows_at_its_own_size() {
        let shown = within(size(379., 714.), size(1500., 900.));

        assert_eq!((shown.width, shown.height), (379., 714.));
    }
}
