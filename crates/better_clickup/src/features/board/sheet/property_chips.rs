//! The properties of the Task in the sheet, as a row of chips under its name: its Status, its
//! priority, its due date, its assignees and its tags. The Status, the priority and the assignees
//! are chips that change them; the others reuse the pieces of the card.

use clickup::{Status, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, px, rgb,
};

use crate::features::board::due_date::{DueDate, task_due_date};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{AssigneePicker, PriorityPicker, StatusPicker};
use crate::features::board::task_parts::{due_colors, tag_names};
use crate::theme::palette::{BORDER, SURFACE, TEXT_SECONDARY};

const CHIP_HEIGHT: f32 = 30.;
const CHIP_PADDING_X: f32 = 12.;
const CHIP_GAP: f32 = 8.;
const CALENDAR_ICON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub(super) struct PropertyChips {
    status: StatusPicker,
    priority: PriorityPicker,
    due: Option<DueDate>,
    assignees: AssigneePicker,
    tags: Vec<SharedString>,
}

impl PropertyChips {
    /// The properties of `task`, which is at `status` of `board`.
    pub(super) fn new(task: &Task, status: Option<&Status>, board: &Entity<Board>) -> Self {
        let done = status.is_some_and(Status::is_done);
        Self {
            status: StatusPicker::new(board, task, status),
            priority: PriorityPicker::new(board, task),
            due: task_due_date(task, done),
            assignees: AssigneePicker::new(board, task),
            tags: tag_names(task),
        }
    }
}

impl RenderOnce for PropertyChips {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .flex_wrap()
            .gap(px(CHIP_GAP))
            .child(self.status)
            .child(self.priority)
            .children(self.due.as_ref().map(due_chip))
            .child(self.assignees)
            .children(self.tags.iter().map(|tag| chip().child(format!("#{tag}"))))
    }
}

/// A rounded chip of the row, with a thin edge.
fn chip() -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(7.))
        .h(px(CHIP_HEIGHT))
        .px(px(CHIP_PADDING_X))
        .rounded_full()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .text_color(rgb(TEXT_SECONDARY))
        .whitespace_nowrap()
}

/// The due date, filled in the tone of its urgency, as on the card.
fn due_chip(due: &DueDate) -> Div {
    let (fill, text) = due_colors(due.tone);
    chip()
        .gap(px(6.))
        .bg(rgb(fill))
        .border_color(rgb(fill))
        .text_color(rgb(text))
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(IconName::Calendar).size(px(CALENDAR_ICON_SIZE)))
        .child(due.label.clone())
}
