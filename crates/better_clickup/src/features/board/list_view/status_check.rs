//! The round check at the start of a row: the mark of the Status of its Task, which fills with
//! the colour of the Status and shows a tick once the Task is done. Clicking it marks the Task
//! done, or not done.

use clickup::{Status, StatusKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, Hsla, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use super::grid::CHECK_WIDTH;
use crate::components::{ClickHandler, HoverSurface};
use crate::theme::motion::ease_control;
use crate::theme::palette::{colors, status_color};

/// The rounding of the check's hover fill, a step tighter than a small button's.
const RADIUS: f32 = 7.;
/// How far the fill draws in under a press: the design scales the check to 0.88.
const PRESS_INSET: f32 = 0.06;
/// The ring of the check, inside its edge, and its edge.
const RING_SIDE: f32 = 13.;
const RING_EDGE: f32 = 1.6;
/// The dot inside the ring of a Status in progress.
const DOT_SIDE: f32 = 6.;
const TICK_SIZE: f32 = 10.;

#[derive(IntoElement)]
pub struct StatusCheck {
    id: ElementId,
    color: Hsla,
    done: bool,
    in_progress: bool,
    on_click: ClickHandler,
}

impl StatusCheck {
    /// The check of the Task `task_id`, at the Status `status`.
    pub fn new(
        task_id: &str,
        status: &Status,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: ElementId::from(SharedString::from(format!("list-check-{task_id}"))),
            color: status_color(status.color.as_deref()),
            done: status.is_done(),
            in_progress: status.kind == StatusKind::Custom,
            on_click: Box::new(on_click),
        }
    }
}

impl RenderOnce for StatusCheck {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let done_target = if self.done { 1. } else { 0. };
        let done = ease_control((self.id.clone(), "done"), done_target, window, cx);
        let ring = ring(self.color, done, self.in_progress);
        let on_click = self.on_click;
        HoverSurface::new(self.id, px(RADIUS))
            .hover_fill(rgb(colors().border))
            .press_inset(PRESS_INSET)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(CHECK_WIDTH))
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(ring)
    }
}

/// The ring in the colour of the Status, filled by `done` from 0 to 1 under a white tick, with
/// the dot of a Status in progress.
fn ring(color: Hsla, done: f32, in_progress: bool) -> Div {
    let fill = div()
        .absolute()
        .inset_0()
        .rounded_full()
        .bg(color.opacity(done));
    let tick = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .opacity(done)
        .child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().surface)),
        );
    let side = RING_SIDE + 2. * RING_EDGE;
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded_full()
        .border(px(RING_EDGE))
        .border_color(color)
        .bg(rgb(colors().surface))
        .when(in_progress, |ring| {
            ring.child(div().size(px(DOT_SIDE)).rounded_full().bg(color))
        })
        .child(fill)
        .child(tick)
}
