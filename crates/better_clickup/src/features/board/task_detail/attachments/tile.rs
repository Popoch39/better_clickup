//! One Attachment of a Task as a tile: the preview of an image, or the icon of the type of any
//! other file, over its name and type. The preview of an image shimmers while it loads and fades
//! in. Under the pointer the tile lights up and a chip tells what a click does: view the image
//! whole, or open the file outside the application.

use clickup::Attachment;
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb, white,
};

use super::file_type;
use crate::components::{PointerState, Shimmer};
use crate::features::board::card_cover::{Cover, CoverFrame, CoverSize, picture, unavailable};
use crate::features::board::image_viewer::ImageViewer;
use crate::features::board::state::Board;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_SMALL};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// Names each tile to the tests that look for them.
pub const TILE_SELECTOR: &str = "task-attachment";
/// The width of a tile: two side by side fill the drawer.
const TILE_WIDTH: f32 = 172.;
/// How far the preview lies inside the edge of its tile, as a cover inside its card.
const PREVIEW_INSET: f32 = 4.;
const BORDER_WIDTH: f32 = 1.;
const PREVIEW_HEIGHT: f32 = 104.;
const PREVIEW_WIDTH: f32 = TILE_WIDTH - 2. * (PREVIEW_INSET + BORDER_WIDTH);
/// The size an image is fitted to, in logical pixels.
const PREVIEW_SIZE: CoverSize = CoverSize {
    width: PREVIEW_WIDTH,
    height: PREVIEW_HEIGHT,
};
const FRAME: CoverFrame = CoverFrame {
    height: PREVIEW_HEIGHT,
    radius: RADIUS_SMALL,
};
const TYPE_ICON_SIZE: f32 = 28.;
const LABEL_SIZE: f32 = 11.;
/// How dark the chip over a hovered preview is.
const CHIP_OPACITY: f32 = 0.72;
const CHIP_SIDE: f32 = 24.;
const CHIP_ICON_SIZE: f32 = 12.;
const CHIP_INSET: f32 = 6.;

/// What the preview of a tile shows.
enum Preview {
    /// An image, read from the address of its Attachment.
    Image(Cover),
    /// The icon of the type of a file that is no image.
    FileType(IconName),
}

/// What a click on a tile does.
enum Opening {
    /// Views the image `image_id` whole, among the other images of the Task `task_id`.
    Image {
        board: Entity<Board>,
        task_id: SharedString,
        image_id: SharedString,
    },
    /// Opens the file at this address outside the application.
    File(SharedString),
}

impl Opening {
    fn open(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Image {
                board,
                task_id,
                image_id,
            } => ImageViewer::view_task_image(board, task_id, image_id, window, cx),
            Self::File(url) => cx.open_url(url),
        }
    }

    /// The icon of the chip that tells what a click does.
    fn icon(&self) -> IconName {
        match self {
            Self::Image { .. } => IconName::Maximize,
            Self::File(_) => IconName::ExternalLink,
        }
    }
}

#[derive(IntoElement)]
pub(super) struct AttachmentTile {
    id: ElementId,
    name: SharedString,
    label: SharedString,
    preview: Preview,
    opening: Opening,
}

impl AttachmentTile {
    /// The tile of `attachment`, of the Task `task_id` of `board`. Its address is `fresh` when it
    /// was read since the board opened.
    pub(super) fn new(
        task_id: &str,
        attachment: &Attachment,
        fresh: bool,
        board: &Entity<Board>,
    ) -> Self {
        let id = format!("task-{task_id}-attachment-{}", attachment.id);
        let (preview, opening) = match Cover::of(std::slice::from_ref(attachment), fresh) {
            Some(cover) => {
                let opening = Opening::Image {
                    board: board.clone(),
                    task_id: SharedString::from(task_id.to_owned()),
                    image_id: cover.image_id().clone(),
                };
                (Preview::Image(cover), opening)
            }
            None => (
                Preview::FileType(file_type::icon(attachment)),
                Opening::File(SharedString::from(attachment.url.clone())),
            ),
        };
        Self {
            id: ElementId::Name(SharedString::from(id)),
            name: SharedString::from(attachment.name.clone()),
            label: file_type::label(attachment),
            preview,
            opening,
        }
    }
}

impl RenderOnce for AttachmentTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let (hovered, pressed) = (pointer.hovered(cx), pointer.pressed(cx));
        let hover = ease_control(
            (self.id.clone(), "hover"),
            if hovered { 1. } else { 0. },
            window,
            cx,
        );
        let border = ease_control(
            (self.id.clone(), "border"),
            border_color(hovered, pressed),
            window,
            cx,
        );
        let preview = preview_frame(&self.id, &self.preview, window, cx)
            .child(chip(self.opening.icon(), hover));
        let name = self.name.clone();
        let opening = self.opening;
        pointer
            .attach(div().id(self.id.clone()))
            .debug_selector(|| TILE_SELECTOR.to_owned())
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w(px(TILE_WIDTH))
            .p(px(PREVIEW_INSET))
            .rounded(px(RADIUS_CARD))
            .border(px(BORDER_WIDTH))
            .border_color(border)
            .bg(rgb(colors().surface))
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .on_click(move |_, window, cx| opening.open(window, cx))
            .child(hover_fill(hover))
            .child(preview)
            .child(caption(self.name, self.label))
    }
}

/// The edge of a tile: stronger under the pointer, and stronger still under a press.
fn border_color(hovered: bool, pressed: bool) -> Hsla {
    let palette = colors();
    let edge = match (hovered, pressed) {
        (_, true) => palette.text_secondary,
        (true, false) => palette.border_strong,
        (false, false) => palette.border,
    };
    rgb(edge).into()
}

/// The fill of a hovered tile, as visible as `hover`, under its content.
fn hover_fill(hover: f32) -> Div {
    let fill: Hsla = rgb(colors().hover).into();
    div()
        .absolute()
        .inset_0()
        .rounded(px(RADIUS_CARD - BORDER_WIDTH))
        .bg(fill.opacity(fill.a * hover))
}

/// The room of the preview, with the preview in it.
fn preview_frame(id: &ElementId, preview: &Preview, window: &mut Window, cx: &mut App) -> Div {
    let frame = div()
        .relative()
        .w_full()
        .h(px(PREVIEW_HEIGHT))
        .rounded(px(RADIUS_SMALL))
        .overflow_hidden()
        .bg(rgb(colors().border_soft));
    match preview {
        Preview::Image(cover) => frame.child(image(id, cover, window, cx)),
        Preview::FileType(icon) => frame.child(file_type_mark(*icon)),
    }
}

/// The image of `cover`, as far as it is loaded: it shimmers until then, and fades in once the
/// tile waited for it.
fn image(id: &ElementId, cover: &Cover, window: &mut Window, cx: &mut App) -> AnyElement {
    let loaded = cover.load(PREVIEW_SIZE, window, cx);
    // Only an image the tile waited for fades in: one already loaded shows at once.
    let waited = window.use_keyed_state((id.clone(), "waited"), cx, |_, _| loaded.is_none());
    match loaded {
        None => Shimmer::new(PREVIEW_WIDTH)
            .size_full()
            .rounded(px(RADIUS_SMALL))
            .into_any_element(),
        Some(Ok(loaded)) => picture(loaded, *waited.read(cx), FRAME, (id.clone(), "picture")),
        Some(Err(_)) => unavailable().into_any_element(),
    }
}

/// The icon of the type of a file that is no image, in the middle of the preview.
fn file_type_mark(icon: IconName) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(colors().well))
        .text_color(rgb(colors().muted))
        .child(Icon::new(icon).size(px(TYPE_ICON_SIZE)))
}

/// The chip at the top right of a hovered preview, as visible as `opacity`.
fn chip(icon: IconName, opacity: f32) -> Div {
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
        .child(Icon::new(icon).size(px(CHIP_ICON_SIZE)))
}

/// The name of the file, cut short when too long, over its type.
fn caption(name: SharedString, label: SharedString) -> Div {
    v_flex()
        .relative()
        .min_w_0()
        .px(px(6.))
        .pb(px(4.))
        .gap(px(1.))
        .child(
            div()
                .truncate()
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(colors().text_strong))
                .child(name),
        )
        .child(
            div()
                .data_font()
                .text_size(px(LABEL_SIZE))
                .text_color(rgb(colors().muted))
                .child(label),
        )
}
