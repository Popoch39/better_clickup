//! The cover of a card: the preview of the first image attached to its Task, inset at the top of
//! the card. It shimmers while the image loads, fades it in once it is there, stands a tall
//! image whole on a neutral ground, and keeps its size when the image cannot be read, so that
//! the column never jumps.

use std::sync::Arc;

use clickup::Attachment;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, ImageCacheError, IntoElement, ObjectFit,
    ParentElement as _, RenderImage, RenderOnce, SharedString, SharedUri, Styled as _,
    StyledImage as _, Window, div, img, px, rgb, white,
};

use super::column::CARD_WIDTH;
use crate::components::Shimmer;
use crate::services::{CoverLoader, CoverSource, Fit, is_portrait};
use crate::theme::metrics::resting_shadow;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The height of a cover.
const HEIGHT: f32 = 128.;
/// How far the cover lies inside the edge of its card, at the top and on both sides.
const INSET: f32 = 4.;
/// The width of the edge of a card, which the cover lies inside too.
const CARD_EDGE: f32 = 1.;
const WIDTH: f32 = CARD_WIDTH - 2. * (INSET + CARD_EDGE);
/// The size a card draws its cover at, in logical pixels.
const CARD_COVER_SIZE: CoverSize = CoverSize {
    width: WIDTH,
    height: HEIGHT,
};
/// The corners of the cover follow those of its card, further in.
const RADIUS: f32 = 9.;
/// The room the picture of a card's cover is drawn in.
const CARD_FRAME: CoverFrame = CoverFrame {
    height: HEIGHT,
    radius: RADIUS,
};
/// The size an image viewed on its own is fitted within, in logical pixels: as large as a
/// window shows it, and no more to decode and keep.
const VIEWER_SIZE: CoverSize = CoverSize {
    width: 1600.,
    height: 1000.,
};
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

/// The image of a cover once its load ended: the image, or why it could not be read.
pub type Loaded = Result<Arc<RenderImage>, ImageCacheError>;

/// The room the picture of a cover is drawn in: how high it is, and how round its corners are.
#[derive(Clone, Copy)]
pub struct CoverFrame {
    pub height: f32,
    pub radius: f32,
}

/// The size a cover is drawn at, in logical pixels: its image is fitted to it before it is kept.
#[derive(Clone, Copy, Debug)]
pub struct CoverSize {
    pub width: f32,
    pub height: f32,
}

/// What a card previews of the Attachments of its Task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    /// The id of the first image among the Attachments, which names it for good.
    image: SharedString,
    /// Where the preview of that image is read from now.
    address: SharedUri,
    /// Whether that address was read since the board opened. One recalled from before may no
    /// longer work: ClickUp signs it for a while only.
    fresh: bool,
    /// How many Attachments the Task has, images or not.
    attachments: usize,
}

impl Cover {
    /// The cover of a Task with these `attachments`: none without an image among them. They
    /// are `fresh` when they were read since the board opened.
    pub fn of(attachments: &[Attachment], fresh: bool) -> Option<Self> {
        let first_image = attachments
            .iter()
            .find(|attachment| attachment.is_image())?;
        Some(Self {
            image: first_image.id.clone().into(),
            address: SharedUri::from(first_image.preview_url().to_owned()),
            fresh,
            attachments: attachments.len(),
        })
    }

    /// How many Attachments the Task of the cover has, images or not.
    pub fn attachments(&self) -> usize {
        self.attachments
    }

    /// The id of the image the cover previews, which names it for good.
    pub fn image_id(&self) -> &SharedString {
        &self.image
    }

    /// Which image the cover loads, fitted to `size` as `fit` says, at the `attempt` of that
    /// number.
    fn source(&self, size: CoverSize, fit: Fit, attempt: u8) -> CoverSource {
        CoverSource {
            image: self.image.clone(),
            uri: self.address.clone(),
            width: (size.width * DENSITY).round() as u32,
            height: (size.height * DENSITY).round() as u32,
            fit,
            attempt,
        }
    }

    /// The image of the cover, fitted to `size`, as far as it is loaded. gpui loads it off the
    /// UI thread and draws the view again once it has it.
    pub fn load(&self, size: CoverSize, window: &mut Window, cx: &mut App) -> Option<Loaded> {
        self.load_fitted(size, Fit::Cover, window, cx)
    }

    /// The whole image of the cover, as large as a window shows it, as far as it is loaded.
    pub fn load_whole(&self, window: &mut Window, cx: &mut App) -> Option<Loaded> {
        self.load_fitted(VIEWER_SIZE, Fit::Whole, window, cx)
    }

    /// The image of the cover fitted to `size` as `fit` says. An image that could not be read is
    /// tried once more, from a fresh address: the first try may have used one recalled that no
    /// longer works.
    fn load_fitted(
        &self,
        size: CoverSize,
        fit: Fit,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Loaded> {
        match window.use_asset::<CoverLoader>(&self.source(size, fit, 0), cx) {
            Some(Err(_)) if self.fresh => {
                window.use_asset::<CoverLoader>(&self.source(size, fit, 1), cx)
            }
            loaded => loaded,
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
        let loaded = self.cover.load(CARD_COVER_SIZE, window, cx);
        // Only an image the card waited for fades in: one that is there when the card comes on
        // screen, as it scrolls back, shows at once.
        let waited =
            window.use_keyed_state((self.card_id, "cover-waited"), cx, |_, _| loaded.is_none());
        let waited = *waited.read(cx);
        let preview = match loaded {
            None => Shimmer::new(WIDTH)
                .size_full()
                .rounded(px(RADIUS))
                .into_any_element(),
            Some(Ok(image)) => picture(image, waited, CARD_FRAME, "cover-picture"),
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
            .bg(rgb(colors().border_soft))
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

/// The image of a cover drawn in `frame`: filling it, or whole on a neutral ground when it is
/// too tall to crop well. It fades in, keyed by `fade_id`, when the cover `waited` for it.
pub fn picture(
    image: Arc<RenderImage>,
    waited: bool,
    frame: CoverFrame,
    fade_id: impl Into<ElementId>,
) -> AnyElement {
    let size = image.size(0);
    let (width, height) = (size.width.0.max(1) as u32, size.height.0.max(1) as u32);
    let picture = if is_portrait(width, height) {
        standing(image, width as f32 / height as f32, frame)
    } else {
        filling(image, frame)
    };
    if waited {
        fade_in(picture, fade_id).into_any_element()
    } else {
        picture.into_any_element()
    }
}

/// `image` cropped to fill `frame`.
fn filling(image: Arc<RenderImage>, frame: CoverFrame) -> Div {
    div().size_full().child(
        img(image)
            .size_full()
            .rounded(px(frame.radius))
            .object_fit(ObjectFit::Cover),
    )
}

/// `image`, `shape` times as wide as it is high, whole in the middle of `frame` like a sheet
/// laid on a neutral ground. Sized in pixels rather than to fill: gpui would otherwise lay the
/// image out at its own shape, wider than the frame.
fn standing(image: Arc<RenderImage>, shape: f32, frame: CoverFrame) -> Div {
    let sheet_height = frame.height - 2. * SHEET_MARGIN;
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
                .border_color(rgb(colors().border))
                .object_fit(ObjectFit::Cover),
        );
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(frame.radius))
        .bg(rgb(colors().background))
        .child(sheet)
}

/// What the cover says when its image cannot be read. It is not tried again.
pub fn unavailable() -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_color(rgb(colors().muted))
        .text_size(px(SMALL_TEXT_SIZE))
        .child(Icon::new(IconName::ImageOff).size(px(UNAVAILABLE_ICON_SIZE)))
        .child("Preview unavailable")
}

/// The chip at the bottom right of the cover of a Task with several Attachments: how many.
fn count_chip(attachments: usize) -> Div {
    let shadow: Hsla = rgb(colors().shadow).into();
    h_flex()
        .absolute()
        .right(px(6.))
        .bottom(px(6.))
        .items_center()
        .gap(px(4.))
        .px(px(7.))
        .py(px(2.))
        .rounded_full()
        .bg(shadow.opacity(CHIP_OPACITY))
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
        assert_eq!(Cover::of(&[attachment("spec", "pdf", false)], true), None);
    }

    #[test]
    fn the_same_image_read_at_another_address_loads_as_the_same_cover() {
        let signed = attachment("shot", "png", false);
        let signed_anew = Attachment {
            url: format!("{}?authz_token=other", signed.url),
            ..signed.clone()
        };

        let sources = [signed, signed_anew].map(|attachment| {
            Cover::of(&[attachment], true)
                .expect("an image gives a cover")
                .source(CARD_COVER_SIZE, Fit::Cover, 0)
        });

        assert!(sources[0] == sources[1]);
    }

    #[test]
    fn the_cover_previews_the_first_image_and_counts_every_attachment() {
        let attachments = [
            attachment("spec", "pdf", false),
            attachment("shot", "png", true),
            attachment("photo", "jpg", true),
        ];

        let expected = Cover {
            image: "shot".into(),
            address: "https://attachments.example/shot.png?size=large".into(),
            fresh: true,
            attachments: 3,
        };
        assert_eq!(Cover::of(&attachments, true), Some(expected));
    }
}
