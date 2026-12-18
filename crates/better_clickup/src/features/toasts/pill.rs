//! The dark pill every toast of the stack is drawn in, as the Spatial design has it, risen in,
//! faded in and grown to its width as it comes, with the bar of its time along its bottom.

use gpui_kit::component::v_flex;
use gpui_kit::{
    Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled, px, rgb,
};

use super::progress_bar::{BarClock, INSET, ProgressBar};
use super::state::{Countdown, ToastId, Toasts};
use crate::components::CloseButton;
use crate::theme::metrics::lifted_shadow;
use crate::theme::palette::colors;

/// The width of a toast once in place, as the Spatial design has it.
pub(super) const WIDTH: f32 = 320.;
/// How much narrower a toast starts as it comes in: gpui has no transform, so the pill grows
/// from 0.96 of its width in place of a scale.
const START_SCALE: f32 = 0.96;
/// How far below its place a toast starts as it rises in, in logical pixels.
const RISE: f32 = 8.;
const CLOSE_SIDE: f32 = 28.;
const CLOSE_ICON_SIZE: f32 = 14.;

/// How a toast is drawn in the stack at this frame.
#[derive(Clone, Copy)]
pub(super) struct ToastFrame {
    /// How far the toast is in, from 0 to 1.
    pub(super) presence: f32,
    /// How much of its width the stack gives it: less behind the front toast.
    pub(super) scale: f32,
    /// The time the toast has left.
    pub(super) countdown: Countdown,
    pub(super) clock: BarClock,
}

/// Lays `content` out in the pill of a toast as `frame` has it.
pub(super) fn toast_pill(content: impl IntoElement + Styled, frame: ToastFrame) -> Div {
    let presence = frame.presence;
    let width = WIDTH * frame.scale * (START_SCALE + (1. - START_SCALE) * presence);
    let bar = ProgressBar::new(frame.countdown, width - 2. * INSET, frame.clock);
    v_flex()
        .relative()
        .top(px(RISE * (1. - presence)))
        .opacity(presence)
        .w(px(width))
        .rounded_full()
        .bg(rgb(colors().ink_panel))
        .shadow(lifted_shadow(1.))
        // The view under the toast, and the toasts behind it, take no pointer through it.
        .occlude()
        .child(content.py(px(12.)).pl(px(18.)).pr(px(10.)))
        .child(bar)
}

/// The button that closes the toast `id` of `toasts`, in the colours laid on ink.
pub(super) fn close_button(id: ToastId, toasts: &Entity<Toasts>) -> CloseButton {
    let toasts = toasts.clone();
    CloseButton::new(
        ("toast-close", id.number()),
        px(CLOSE_SIDE),
        px(CLOSE_ICON_SIZE),
    )
    .foreground(rgb(colors().on_ink_muted))
    .on_click(move |_, _, cx| toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx)))
}
