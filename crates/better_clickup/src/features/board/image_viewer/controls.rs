//! The controls laid over the dimmed window around the image: the bar at the top, which names the
//! image, says where it stands in the gallery and where it is laid, opens its file outside the
//! application and closes the viewer; and the arrows either side, which go to the image before
//! or after it.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px, rgb, white,
};

use super::gallery::Gallery;
use super::view::ImageViewer;
use crate::components::HoverSurface;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The height of the bar at the top of the viewer.
pub(super) const TOP_BAR_HEIGHT: f32 = 64.;
const BAR_PADDING_X: f32 = 20.;
const BUTTON_HEIGHT: f32 = 36.;
const BUTTON_ICON_SIZE: f32 = 16.;
const CLOSE_ICON_SIZE: f32 = 18.;
/// How strong the secondary line of the caption is, over the scrim.
const CAPTION_MUTED_OPACITY: f32 = 0.62;
/// How light the fill of a control is over the scrim, at rest and under the pointer.
const REST_FILL_OPACITY: f32 = 0.1;
const HOVER_FILL_OPACITY: f32 = 0.18;
const ARROW_SIDE: f32 = 44.;
const ARROW_ICON_SIZE: f32 = 22.;
/// How far the arrows lie inside the room either side of the image.
const ARROW_INSET: f32 = 22.;

/// Which way an arrow goes.
#[derive(Clone, Copy)]
pub(super) enum Way {
    Previous,
    Next,
}

impl Way {
    fn key(self) -> &'static str {
        match self {
            Way::Previous => "image-viewer-previous",
            Way::Next => "image-viewer-next",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Way::Previous => IconName::ChevronLeft,
            Way::Next => IconName::ChevronRight,
        }
    }
}

/// The bar at the top of the viewer, as visible as `progress`.
pub(super) fn top_bar(gallery: &Gallery, progress: f32, cx: &mut Context<ImageViewer>) -> Div {
    let file_url = gallery.current().file_url().clone();
    h_flex()
        .flex_none()
        .h(px(TOP_BAR_HEIGHT))
        .px(px(BAR_PADDING_X))
        .gap(px(12.))
        .items_center()
        .opacity(progress)
        .text_color(white())
        .child(caption(gallery))
        .child(open_file_button(file_url))
        .child(close_button(cx))
}

/// The name of the image, and under it where it stands in the gallery and where it is laid.
fn caption(gallery: &Gallery) -> Div {
    let image = gallery.current();
    let place = (gallery.count() > 1).then(|| {
        SharedString::from(format!(
            "{} / {}",
            gallery.current_index() + 1,
            gallery.count()
        ))
    });
    let origin = image.origin().cloned();
    let has_detail = place.is_some() || origin.is_some();
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(image.name().clone()),
        )
        .when(has_detail, |caption| {
            caption.child(caption_detail(place, origin))
        })
}

/// "3 / 7 · Comment by Ana", or the part of it that applies.
fn caption_detail(place: Option<SharedString>, origin: Option<SharedString>) -> Div {
    let separator = (place.is_some() && origin.is_some()).then_some("·");
    h_flex()
        .gap(px(6.))
        .min_w_0()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(white().opacity(CAPTION_MUTED_OPACITY))
        .children(place.map(|place| div().flex_none().data_font().child(place)))
        .children(separator)
        .children(origin.map(|origin| div().min_w_0().truncate().child(origin)))
}

/// A control laid over the scrim: light fills on the dark ink, white marks. A click on it is not
/// one on the scrim under it, which would close the viewer.
fn scrim_control(id: &'static str, radius: f32) -> HoverSurface {
    let light: Hsla = white();
    HoverSurface::new(id, px(radius))
        .occlude()
        .foreground(white())
        .resting(light.opacity(REST_FILL_OPACITY))
        .hover_fill(light.opacity(HOVER_FILL_OPACITY))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
}

/// Opens the file of the image as ClickUp serves it, outside the application.
fn open_file_button(file_url: SharedString) -> HoverSurface {
    scrim_control("image-viewer-open-file", RADIUS_CONTROL)
        .h(px(BUTTON_HEIGHT))
        .px(px(12.))
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| cx.open_url(&file_url))
        .child(Icon::new(IconName::ExternalLink).size(px(BUTTON_ICON_SIZE)))
        .child("Open original")
}

fn close_button(cx: &mut Context<ImageViewer>) -> HoverSurface {
    scrim_control("image-viewer-close", RADIUS_CONTROL)
        .size(px(BUTTON_HEIGHT))
        .on_click(cx.listener(|viewer, _, window, cx| viewer.dismiss(window, cx)))
        .child(Icon::new(IconName::Close).size(px(CLOSE_ICON_SIZE)))
}

/// The arrows either side of the image, laid over its whole room. Each fades out at the end of the
/// gallery it points to.
pub(super) fn arrows(
    gallery: &Gallery,
    progress: f32,
    window: &mut Window,
    cx: &mut Context<ImageViewer>,
) -> Div {
    let previous = arrow(Way::Previous, gallery.has_previous(), progress, window, cx);
    let next = arrow(Way::Next, gallery.has_next(), progress, window, cx);
    h_flex()
        .absolute()
        .inset_0()
        .items_center()
        .justify_between()
        .px(px(ARROW_INSET))
        .child(previous)
        .child(next)
}

/// The arrow that goes `way`, as visible as `progress` while it can go there. One that cannot
/// fades out, and takes no pointer.
fn arrow(
    way: Way,
    can_go: bool,
    progress: f32,
    window: &mut Window,
    cx: &mut Context<ImageViewer>,
) -> AnyElement {
    let shown = ease_control(
        (way.key(), "shown"),
        if can_go { 1. } else { 0. },
        window,
        cx,
    ) * progress;
    let icon = Icon::new(way.icon()).size(px(ARROW_ICON_SIZE));
    if !can_go {
        let rest: Hsla = white();
        return div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(ARROW_SIDE))
            .rounded_full()
            .bg(rest.opacity(REST_FILL_OPACITY))
            .text_color(white())
            .opacity(shown)
            .child(icon)
            .into_any_element();
    }
    scrim_control(way.key(), ARROW_SIDE / 2.)
        .size(px(ARROW_SIDE))
        .opacity(shown)
        .on_click(cx.listener(move |viewer, _, _, cx| viewer.go(way, cx)))
        .child(icon)
        .into_any_element()
}

/// The ink that dims what the window shows: as dark as the scrim of the viewer at `opacity`.
pub(super) fn scrim_color(opacity: f32) -> Hsla {
    let shadow: Hsla = rgb(colors().shadow).into();
    shadow.opacity(opacity)
}
