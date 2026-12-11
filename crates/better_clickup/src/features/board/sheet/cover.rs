//! The cover of the sheet: the preview of the first image attached to the Task, wide across the
//! top of the sheet, with how many files the Task has. It makes its room as the sheet learns that
//! the Task has an image, rather than pushing what is under it down at once; it shimmers while
//! the image loads and fades it in once it is there; a tall image stands whole on a neutral
//! ground.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, IntoElement, ObjectFit, ParentElement as _,
    RenderImage, RenderOnce, SharedString, Styled as _, StyledImage as _, Window, div, img, px,
    rgb, white,
};

use super::view::SHEET_WIDTH;
use crate::components::Shimmer;
use crate::features::board::card_cover::{Cover, CoverSize, unavailable};
use crate::format::files_label;
use crate::services::is_portrait;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::{SLIDE, eased, fade_in};
use crate::theme::palette::{BACKGROUND, BORDER_SOFT, INK};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const HEIGHT: f32 = 220.;
const MARGIN_TOP: f32 = 10.;
const MARGIN_X: f32 = 14.;
/// The width of the edge of the sheet, which the cover lies inside too.
const SHEET_EDGE: f32 = 1.;
/// The size the image is fitted to: the cover of a sheet at its full width.
const SIZE: CoverSize = CoverSize {
    width: SHEET_WIDTH - 2. * (MARGIN_X + SHEET_EDGE),
    height: HEIGHT,
};
/// How dark the chip that counts the files is, over the image.
const CHIP_OPACITY: f32 = 0.72;
const CHIP_ICON_SIZE: f32 = 14.;
const CHIP_INSET: f32 = 10.;

#[derive(IntoElement)]
pub(super) struct SheetCover {
    id: ElementId,
    /// None while the Attachments of the Task are read, or when they hold no image.
    cover: Option<Cover>,
}

impl SheetCover {
    /// The room of the cover of the sheet of the Task `task_id`, holding `cover` if it has one.
    pub(super) fn new(task_id: &str, cover: Option<Cover>) -> Self {
        Self {
            id: ElementId::Name(SharedString::from(format!("task-sheet-cover-{task_id}"))),
            cover,
        }
    }
}

impl RenderOnce for SheetCover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A sheet that opens on a Task whose image is known has its cover at once.
        let target = if self.cover.is_some() { 1. } else { 0. };
        let reveal = transition(
            (self.id.clone(), "reveal"),
            target,
            eased(SLIDE),
            window,
            cx,
        );
        let room = div()
            .relative()
            .flex_none()
            .mx(px(MARGIN_X))
            .mt(px(MARGIN_TOP * reveal))
            .h(px(HEIGHT * reveal))
            .opacity(reveal)
            .overflow_hidden();
        match self.cover {
            Some(cover) => room.child(frame(self.id, &cover, window, cx)),
            None => room,
        }
    }
}

/// The cover at its full height, whatever room it has made yet, so that the image is never
/// squashed.
fn frame(id: ElementId, cover: &Cover, window: &mut Window, cx: &mut App) -> Div {
    let loaded = cover.load(SIZE, window, cx);
    // Only an image the sheet waited for fades in: one already loaded shows at once.
    let waited = window.use_keyed_state(id, cx, |_, _| loaded.is_none());
    let waited = *waited.read(cx);
    let preview = match loaded {
        None => Shimmer::new()
            .size_full()
            .rounded(px(RADIUS_CARD))
            .into_any_element(),
        Some(Ok(image)) => picture(image, waited),
        Some(Err(_)) => unavailable().into_any_element(),
    };
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(HEIGHT))
        .rounded(px(RADIUS_CARD))
        .overflow_hidden()
        .bg(rgb(BORDER_SOFT))
        .child(preview)
        .child(files_chip(cover.attachments()))
}

/// The image: filling the cover, or whole on a neutral ground when it is too tall to crop well.
/// It fades in when the sheet `waited` for it.
fn picture(image: Arc<RenderImage>, waited: bool) -> AnyElement {
    let size = image.size(0);
    let portrait = is_portrait(size.width.0.max(1) as u32, size.height.0.max(1) as u32);
    let fit = if portrait {
        ObjectFit::Contain
    } else {
        ObjectFit::Cover
    };
    let picture = div()
        .size_full()
        .rounded(px(RADIUS_CARD))
        .bg(rgb(BACKGROUND))
        .child(
            img(image)
                .size_full()
                .rounded(px(RADIUS_CARD))
                .object_fit(fit),
        );
    if waited {
        fade_in(picture, "sheet-cover-picture").into_any_element()
    } else {
        picture.into_any_element()
    }
}

/// The chip at the bottom right of the cover: how many files the Task has.
fn files_chip(count: usize) -> Div {
    let ink: Hsla = rgb(INK).into();
    h_flex()
        .absolute()
        .right(px(CHIP_INSET))
        .bottom(px(CHIP_INSET))
        .items_center()
        .gap(px(5.))
        .px(px(9.))
        .py(px(3.))
        .rounded_full()
        .bg(ink.opacity(CHIP_OPACITY))
        .text_color(white())
        .display_font()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(Icon::new(IconName::Paperclip).size(px(CHIP_ICON_SIZE)))
        .child(files_label(count))
}
