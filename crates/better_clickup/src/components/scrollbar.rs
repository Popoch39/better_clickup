//! The scrollbar of the Spatial design: a slim ink pill with no track, quiet at rest, which
//! thickens and darkens under the pointer and while it is dragged. gpui-kit draws it and plays
//! its motion; this only dresses it.

use gpui_kit::component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use gpui_kit::{Hsla, px, rgb};

use crate::theme::palette::colors;

/// The strip along the edge the scrollbar answers the pointer in.
const TRACK_WIDTH: f32 = 10.;
/// The pill at rest, and how far it sits from the edge.
const THUMB_WIDTH: f32 = 4.;
const THUMB_INSET: f32 = 3.;
/// The pill under the pointer or dragged, from closer to the edge.
const THUMB_ACTIVE_WIDTH: f32 = 6.;
const THUMB_ACTIVE_INSET: f32 = 2.;
/// The shortest the pill gets, however wide what it scrolls.
const THUMB_MIN_LENGTH: f32 = 56.;
/// How dark the pill is at rest, under the pointer and while dragged.
const THUMB_OPACITY: f32 = 0.16;
const THUMB_HOVER_OPACITY: f32 = 0.3;
const THUMB_ACTIVE_OPACITY: f32 = 0.42;
/// Rounds the pill whole: clamped to half its width.
const PILL_RADIUS: f32 = 999.;

/// A horizontal scrollbar along the bottom of what `handle` scrolls, shown as long as there is
/// more to scroll to. Laid next to the scrolling element, after it, so that it draws over it.
#[track_caller]
pub fn horizontal_scrollbar(handle: &(impl ScrollbarHandle + Clone)) -> Scrollbar {
    spatial(Scrollbar::horizontal(handle))
}

/// Dresses `scrollbar` in the Spatial design and keeps it in sight.
fn spatial(scrollbar: Scrollbar) -> Scrollbar {
    let ink: Hsla = rgb(colors().ink).into();
    let clear = Hsla::transparent_black();
    scrollbar.mode(ScrollbarMode::Always).styles(|styles| {
        styles
            .track(|track| track.bg(clear).border_color(clear).width(px(TRACK_WIDTH)))
            .track_hover(|track| track.bg(clear).border_color(clear))
            .track_active(|track| track.bg(clear).border_color(clear))
            .thumb(|thumb| {
                thumb
                    .bg(ink.opacity(THUMB_OPACITY))
                    .width(px(THUMB_WIDTH))
                    .inset(px(THUMB_INSET))
                    .radius(px(PILL_RADIUS))
                    .min_length(px(THUMB_MIN_LENGTH))
            })
            .thumb_hover(|thumb| {
                thumb
                    .bg(ink.opacity(THUMB_HOVER_OPACITY))
                    .width(px(THUMB_ACTIVE_WIDTH))
                    .inset(px(THUMB_ACTIVE_INSET))
                    .radius(px(PILL_RADIUS))
                    .min_length(px(THUMB_MIN_LENGTH))
            })
            .thumb_active(|thumb| {
                thumb
                    .bg(ink.opacity(THUMB_ACTIVE_OPACITY))
                    .width(px(THUMB_ACTIVE_WIDTH))
                    .inset(px(THUMB_ACTIVE_INSET))
                    .radius(px(PILL_RADIUS))
                    .min_length(px(THUMB_MIN_LENGTH))
            })
    })
}
