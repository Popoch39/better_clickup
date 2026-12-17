//! The images laid in a Comment or a description, under what it says: each a preview of the same
//! size, so that the text never jumps as they load. A preview shimmers while its image loads and fades it in;
//! a click on it views the image whole, over the window.

use clickup::Attachment;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    px, rgb, white,
};

use crate::components::{PointerState, Shimmer};
use crate::features::board::card_cover::{Cover, CoverFrame, CoverSize, picture, unavailable};
use crate::features::board::image_viewer::ImageViewer;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// The widest a preview is; it narrows with the column of the Comments.
const PREVIEW_WIDTH: f32 = 320.;
const PREVIEW_HEIGHT: f32 = 180.;
/// The size the image is fitted to, in logical pixels.
const PREVIEW_SIZE: CoverSize = CoverSize {
    width: PREVIEW_WIDTH,
    height: PREVIEW_HEIGHT,
};
const FRAME: CoverFrame = CoverFrame {
    height: PREVIEW_HEIGHT,
    radius: RADIUS_CARD,
};
const GAP: f32 = 6.;
/// How dark the chip over a hovered preview is.
const CHIP_OPACITY: f32 = 0.72;
const CHIP_SIDE: f32 = 26.;
const CHIP_ICON_SIZE: f32 = 13.;
const CHIP_INSET: f32 = 8.;

/// The previews of the images laid in one Comment or description.
#[derive(IntoElement)]
pub(super) struct ImagePreviews {
    previews: Vec<ImagePreview>,
}

impl ImagePreviews {
    /// The previews of `images`, laid in the text `owner` names, such as `comment-<id>`; none
    /// when it has none.
    pub(super) fn of(owner: &str, images: &[Attachment]) -> Option<Self> {
        let previews: Vec<ImagePreview> = images
            .iter()
            .filter_map(|image| ImagePreview::new(owner, image))
            .collect();
        (!previews.is_empty()).then_some(Self { previews })
    }
}

impl RenderOnce for ImagePreviews {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex().mt(px(GAP)).gap(px(GAP)).children(self.previews)
    }
}

/// The preview of one image of a Comment or a description.
#[derive(IntoElement)]
struct ImagePreview {
    id: ElementId,
    /// The image, read with the text it is laid in: its address works.
    cover: Cover,
}

impl ImagePreview {
    fn new(owner: &str, image: &Attachment) -> Option<Self> {
        let cover = Cover::of(std::slice::from_ref(image), true)?;
        let id = format!("{owner}-image-{}", image.id);
        Some(Self {
            id: ElementId::Name(SharedString::from(id)),
            cover,
        })
    }
}

impl RenderOnce for ImagePreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let loaded = self.cover.load(PREVIEW_SIZE, window, cx);
        // Only an image the preview waited for fades in: one already loaded shows at once.
        let waited =
            window.use_keyed_state((self.id.clone(), "waited"), cx, |_, _| loaded.is_none());
        let waited = *waited.read(cx);
        let viewable = matches!(loaded, Some(Ok(_)));
        let pointer = PointerState::track(&self.id, window, cx);
        let hover = ease_control(
            (self.id.clone(), "hover"),
            if viewable && pointer.hovered(cx) {
                1.
            } else {
                0.
            },
            window,
            cx,
        );
        let preview = match loaded {
            None => Shimmer::new(PREVIEW_WIDTH)
                .size_full()
                .rounded(px(RADIUS_CARD))
                .into_any_element(),
            Some(Ok(image)) => picture(image, waited, FRAME, (self.id.clone(), "picture")),
            Some(Err(_)) => unavailable().into_any_element(),
        };
        let frame = frame(pointer.attach(div().id(self.id.clone())))
            .child(preview)
            .child(expand_chip(hover));
        let cover = self.cover;
        frame.when(viewable, |frame| {
            frame.cursor_pointer().on_click(move |_, window, cx| {
                let cover = cover.clone();
                ImageViewer::global(cx).update(cx, |viewer, cx| viewer.open(cover, window, cx));
            })
        })
    }
}

/// The room of a preview: as wide as the column allows up to its width, and always as high.
fn frame(element: Stateful<Div>) -> Stateful<Div> {
    element
        .relative()
        .flex_none()
        .w_full()
        .max_w(px(PREVIEW_WIDTH))
        .h(px(PREVIEW_HEIGHT))
        .rounded(px(RADIUS_CARD))
        .overflow_hidden()
        .bg(rgb(colors().border_soft))
}

/// The chip at the top right of a hovered preview, as visible as `opacity`: a click views the
/// image whole.
fn expand_chip(opacity: f32) -> Div {
    let shadow: Hsla = rgb(colors().shadow).into();
    div()
        .absolute()
        .top(px(CHIP_INSET))
        .right(px(CHIP_INSET))
        .flex()
        .items_center()
        .justify_center()
        .size(px(CHIP_SIDE))
        .rounded_full()
        .opacity(opacity)
        .bg(shadow.opacity(CHIP_OPACITY))
        .text_color(white())
        .child(Icon::new(IconName::Maximize).size(px(CHIP_ICON_SIZE)))
}
