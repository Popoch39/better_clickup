//! The cover of the sheet: the preview of the first image attached to the Task, wide across the
//! top of the sheet, with how many files the Task has. It makes its room as the sheet learns that
//! the Task has an image, rather than pushing what is under it down at once; it shimmers while
//! the image loads and fades it in once it is there; a tall image stands whole on a neutral
//! ground. A click on the image views it whole, over the window.

use gpui_kit::assets::IconName;
use gpui_kit::base::transition;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb, white,
};

use super::view::SHEET_WIDTH;
use crate::components::Shimmer;
use crate::features::board::card_cover::{Cover, CoverFrame, CoverSize, picture, unavailable};
use crate::features::board::image_viewer::ImageViewer;
use crate::format::files_label;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::{SLIDE, eased};
use crate::theme::palette::colors;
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
/// The room the picture is drawn in.
const FRAME: CoverFrame = CoverFrame {
    height: HEIGHT,
    radius: RADIUS_CARD,
};
/// How dark the chips over the image are.
const CHIP_OPACITY: f32 = 0.72;
const CHIP_ICON_SIZE: f32 = 14.;
const CHIP_INSET: f32 = 10.;
/// The side of the round chip that says the image can be viewed whole.
const EXPAND_SIDE: f32 = 28.;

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
/// squashed. Once its image is there, a click on it views the image whole.
fn frame(id: ElementId, cover: &Cover, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let loaded = cover.load(SIZE, window, cx);
    // Only an image the sheet waited for fades in: one already loaded shows at once.
    let waited = window.use_keyed_state(id.clone(), cx, |_, _| loaded.is_none());
    let waited = *waited.read(cx);
    let viewable = matches!(loaded, Some(Ok(_)));
    let preview = match loaded {
        None => Shimmer::new(SIZE.width)
            .size_full()
            .rounded(px(RADIUS_CARD))
            .into_any_element(),
        Some(Ok(image)) => picture(image, waited, FRAME, "sheet-cover-picture"),
        Some(Err(_)) => unavailable().into_any_element(),
    };
    div()
        .id((id, "frame"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(HEIGHT))
        .rounded(px(RADIUS_CARD))
        .overflow_hidden()
        .bg(rgb(colors().border_soft))
        .child(preview)
        .child(files_chip(cover.attachments()))
        .when(viewable, |frame| {
            let cover = cover.clone();
            frame
                .cursor_pointer()
                .child(expand_chip())
                .on_click(move |_, window, cx| {
                    let cover = cover.clone();
                    ImageViewer::global(cx).update(cx, |viewer, cx| viewer.open(cover, window, cx));
                })
        })
}

/// The chip at the top right of a cover whose image can be viewed whole: what a click on it does.
fn expand_chip() -> Div {
    let shadow: Hsla = rgb(colors().shadow).into();
    div()
        .absolute()
        .top(px(CHIP_INSET))
        .right(px(CHIP_INSET))
        .flex()
        .items_center()
        .justify_center()
        .size(px(EXPAND_SIDE))
        .rounded_full()
        .bg(shadow.opacity(CHIP_OPACITY))
        .text_color(white())
        .child(Icon::new(IconName::Maximize).size(px(CHIP_ICON_SIZE)))
}

/// The chip at the bottom right of the cover: how many files the Task has.
fn files_chip(count: usize) -> Div {
    let shadow: Hsla = rgb(colors().shadow).into();
    h_flex()
        .absolute()
        .right(px(CHIP_INSET))
        .bottom(px(CHIP_INSET))
        .items_center()
        .gap(px(5.))
        .px(px(9.))
        .py(px(3.))
        .rounded_full()
        .bg(shadow.opacity(CHIP_OPACITY))
        .text_color(white())
        .display_font()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(Icon::new(IconName::Paperclip).size(px(CHIP_ICON_SIZE)))
        .child(files_label(count))
}
