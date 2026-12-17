//! The Subtasks of a Task, one row each, as the Spatial sheet lists them: a ring in the colour of
//! the Status of the Subtask, filled under a tick once it is done, and its name, faded and struck
//! through once it is done.

use clickup::{StatusKind, Subtask};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    div, px, rgb,
};

use crate::theme::palette::{colors, status_color};

const ROW_HEIGHT: f32 = 32.;
const ROW_GAP: f32 = 2.;
/// The ring, inside its edge, and its edge: as large as the checkbox of the design.
const RING_SIDE: f32 = 12.;
const RING_EDGE: f32 = 1.6;
/// The dot inside the ring of a Status in progress.
const DOT_SIDE: f32 = 5.;
const TICK_SIZE: f32 = 10.;

/// The rows of the Subtasks of a Task.
#[derive(IntoElement)]
pub struct SubtaskList {
    rows: Vec<SubtaskRow>,
}

impl SubtaskList {
    /// The rows of `subtasks`; none for a Task without Subtasks.
    pub fn of(subtasks: &[Subtask]) -> Option<Self> {
        (!subtasks.is_empty()).then(|| Self {
            rows: subtasks.iter().map(SubtaskRow::new).collect(),
        })
    }
}

impl RenderOnce for SubtaskList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex()
            .gap(px(ROW_GAP))
            .children(self.rows.into_iter().map(SubtaskRow::row))
    }
}

/// What a row shows of a Subtask.
struct SubtaskRow {
    name: SharedString,
    color: Hsla,
    done: bool,
    in_progress: bool,
}

impl SubtaskRow {
    fn new(subtask: &Subtask) -> Self {
        Self {
            name: SharedString::from(subtask.name.clone()),
            color: status_color(subtask.status.color.as_deref()),
            done: subtask.status.is_done(),
            in_progress: subtask.status.kind == StatusKind::Custom,
        }
    }

    /// The ring, then the name.
    fn row(self) -> Div {
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(rgb(if self.done {
                colors().muted
            } else {
                colors().text_strong
            }))
            .when(self.done, Div::line_through)
            .child(self.name);
        h_flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(ROW_HEIGHT))
            .px(px(8.))
            .child(ring(self.color, self.done, self.in_progress))
            .child(name)
    }
}

/// The ring in the colour of the Status, filled under a white tick once `done`, with the dot of
/// a Status in progress.
fn ring(color: Hsla, done: bool, in_progress: bool) -> Div {
    let side = RING_SIDE + 2. * RING_EDGE;
    let ring = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded_full()
        .border(px(RING_EDGE))
        .border_color(color);
    if done {
        return ring.bg(color).child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().surface)),
        );
    }
    ring.bg(rgb(colors().surface)).when(in_progress, |ring| {
        ring.child(div().size(px(DOT_SIDE)).rounded_full().bg(color))
    })
}
