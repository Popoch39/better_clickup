//! The cover of a card: the preview of the first image attached to its Task, inset at the top of
//! the card. It shimmers while the image loads, fades it in once it is there, stands a tall
//! image whole on a neutral ground, and keeps its size when the image cannot be read, so that
//! the column never jumps.

use std::sync::Arc;

use clickup::Attachment;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, RenderOnce, SharedUri, Styled as _, StyledImage as _, Window, div, img, px, rgb,
    white,
};

use super::column::CARD_WIDTH;
use crate::components::Shimmer;
use crate::services::{CoverLoader, CoverSource, is_portrait};
use crate::theme::metrics::resting_shadow;
use crate::theme::motion::fade_in;
use crate::theme::palette::{BACKGROUND, BORDER, BORDER_SOFT, INK, MUTED};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The height of a cover.
const HEIGHT: f32 = 128.;
/// How far the cover lies inside the edge of its card, at the top and on both sides.
const INSET: f32 = 4.;
/// The width of the edge of a card, which the cover lies inside too.
const CARD_EDGE: f32 = 1.;
const WIDTH: f32 = CARD_WIDTH - 2. * (INSET + CARD_EDGE);
/// The corners of the cover follow those of its card, further in.
const RADIUS: f32 = 9.;
/// How many pixels of the image are kept per logical pixel of the cover: enough to stay sharp
/// on a dense screen, and no more to decode, keep and draw.
const DENSITY: f32 = 2.;
/// The space above and below a tall image that stands whole in the cover.
const SHEET_MARGIN: f32 = 8.;
const SHEET_RADIUS: f32 = 8.;
/// How dark the chip that counts the Attachments is, over the image.
const CHIP_OPACITY: f32 = 0.72;
const CHIP_TEXT_SIZE: f32 = 11.;
const CHIP_ICON_SIZE: f32 = 12.;
const UNAVAILABLE_ICON_SIZE: f32 = 20.;

/// What a card previews of the Attachments of its Task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    /// Where the preview of the first image is read from.
    image: SharedUri,
    /// How many Attachments the Task has, images or not.
    attachments: usize,
}

impl Cover {
    /// The cover of a Task with these `attachments`: none without an image among them.
    pub fn of(attachments: &[Attachment]) -> Option<Self> {
        let first_image = attachments
            .iter()
            .find(|attachment| attachment.is_image())?;
        Some(Self {
            image: SharedUri::from(first_image.preview_url().to_owned()),
            attachments: attachments.len(),
        })
    }

    /// Which image the cover loads, fitted to its size.
    fn source(&self) -> CoverSource {
        CoverSource {
            uri: self.image.clone(),
            width: (WIDTH * DENSITY).round() as u32,
            height: (HEIGHT * DENSITY).round() as u32,
        }
    }
}

/// The cover at the top of the card `card_id`, as far as it is revealed: it grows from nothing
/// at 0 to its place at 1, as the card learns that its Task has an image.
#[derive(IntoElement)]
pub struct CardCover {
    card_id: ElementId,
    cover: Cover,
    reveal: f32,
}

impl CardCover {
    pub fn new(card_id: ElementId, cover: Cover, reveal: f32) -> Self {
        Self {
            card_id,
            cover,
            reveal,
        }
    }
}

impl RenderOnce for CardCover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // gpui loads the image off the UI thread and draws the view again once it has it.
        let loaded = window.use_asset::<CoverLoader>(&self.cover.source(), cx);
        // Only an image the card waited for fades in: one that is there when the card comes on
        // screen, as it scrolls back, shows at once.
        let waited =
            window.use_keyed_state((self.card_id, "cover-waited"), cx, |_, _| loaded.is_none());
        let waited = *waited.read(cx);
        let preview = match loaded {
            None => Shimmer::new()
                .size_full()
                .rounded(px(RADIUS))
                .into_any_element(),
            Some(Ok(image)) => picture(image, waited),
            Some(Err(_)) => unavailable().into_any_element(),
        };
        // The frame keeps its full height while its slot grows, so the image is never squashed.
        let frame = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEIGHT))
            .rounded(px(RADIUS))
            .bg(rgb(BORDER_SOFT))
            .child(preview)
            .children((self.cover.attachments > 1).then(|| count_chip(self.cover.attachments)));
        div()
            .relative()
            .flex_none()
            .mx(px(INSET))
            .mt(px(INSET * self.reveal))
            .h(px(HEIGHT * self.reveal))
            .opacity(self.reveal)
            .overflow_hidden()
            .child(frame)
    }
}

/// The image of the cover: filling it, or whole on a neutral ground when it is too tall to crop
/// well. It fades in when the card `waited` for it.
fn picture(image: Arc<RenderImage>, waited: bool) -> AnyElement {
    let size = image.size(0);
    let (width, height) = (size.width.0.max(1) as u32, size.height.0.max(1) as u32);
    let picture = if is_portrait(width, height) {
        standing(image, width as f32 / height as f32)
    } else {
        filling(image)
    };
    if waited {
        fade_in(picture, "cover-picture").into_any_element()
    } else {
        picture.into_any_element()
    }
}

/// `image` cropped to fill the cover.
fn filling(image: Arc<RenderImage>) -> Div {
    div().size_full().child(
        img(image)
            .size_full()
            .rounded(px(RADIUS))
            .object_fit(ObjectFit::Cover),
    )
}

/// `image`, `shape` times as wide as it is high, whole in the middle of the cover like a sheet
/// laid on a neutral ground.
fn standing(image: Arc<RenderImage>, shape: f32) -> Div {
    let sheet_height = HEIGHT - 2. * SHEET_MARGIN;
    let sheet = div()
        .flex_none()
        .rounded(px(SHEET_RADIUS))
        .shadow(resting_shadow())
        .child(
            img(image)
                .h(px(sheet_height))
                .w(px(sheet_height * shape))
                .rounded(px(SHEET_RADIUS))
                .border_1()
                .border_color(rgb(BORDER))
                .object_fit(ObjectFit::Cover),
        );
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .bg(rgb(BACKGROUND))
        .child(sheet)
}

/// What the cover says when its image cannot be read. It is not tried again.
fn unavailable() -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_color(rgb(MUTED))
        .text_size(px(SMALL_TEXT_SIZE))
        .child(Icon::new(IconName::ImageOff).size(px(UNAVAILABLE_ICON_SIZE)))
        .child("Preview unavailable")
}

/// The chip at the bottom right of the cover of a Task with several Attachments: how many.
fn count_chip(attachments: usize) -> Div {
    let ink: Hsla = rgb(INK).into();
    h_flex()
        .absolute()
        .right(px(6.))
        .bottom(px(6.))
        .items_center()
        .gap(px(4.))
        .px(px(7.))
        .py(px(2.))
        .rounded_full()
        .bg(ink.opacity(CHIP_OPACITY))
        .text_color(white())
        .display_font()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(CHIP_TEXT_SIZE))
        .child(Icon::new(IconName::Paperclip).size(px(CHIP_ICON_SIZE)))
        .child(attachments.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(id: &str, extension: &str, thumbnail: bool) -> Attachment {
        let url = format!("https://attachments.example/{id}.{extension}");
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.{extension}"),
            extension: Some(extension.to_owned()),
            thumbnail_url: thumbnail.then(|| format!("{url}?size=large")),
            url,
        }
    }

    #[test]
    fn a_task_without_an_image_among_its_attachments_has_no_cover() {
        assert_eq!(Cover::of(&[attachment("spec", "pdf", false)]), None);
    }

    #[test]
    fn the_cover_previews_the_first_image_and_counts_every_attachment() {
        let attachments = [
            attachment("spec", "pdf", false),
            attachment("shot", "png", true),
            attachment("photo", "jpg", true),
        ];

        let expected = Cover {
            image: "https://attachments.example/shot.png?size=large".into(),
            attachments: 3,
        };
        assert_eq!(Cover::of(&attachments), Some(expected));
    }
}
