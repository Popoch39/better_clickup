//! The properties of the Task in the sheet, as a row of chips under its name: its Status, its
//! priority, its due date, its assignees and its tags. They reuse the pieces of the card.

use clickup::{Priority, Status, Task, User};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, px, rgb,
};

use crate::components::AvatarStack;
use crate::features::board::due_date::{DueDate, task_due_date};
use crate::features::board::task_parts::{due_colors, priority_mark, status_dot, tag_names};
use crate::format::{assignee_names, status_label};
use crate::theme::palette::{BORDER, INK, SURFACE, TEXT_SECONDARY, status_color};
use crate::theme::typography::TEXT_SIZE;

const CHIP_HEIGHT: f32 = 30.;
const CHIP_PADDING_X: f32 = 12.;
const CHIP_GAP: f32 = 8.;
const AVATAR_SIDE: f32 = 22.;
const CALENDAR_ICON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub(super) struct PropertyChips {
    status_label: SharedString,
    status_color: Hsla,
    priority: Option<Priority>,
    due: Option<DueDate>,
    assignees: Vec<User>,
    tags: Vec<SharedString>,
}

impl PropertyChips {
    /// The properties of `task`, which is at `status` of the board.
    pub(super) fn new(task: &Task, status: Option<&Status>) -> Self {
        let done = status.is_some_and(Status::is_done);
        Self {
            status_label: status_label(&task.status).into(),
            status_color: status_color(status.and_then(|status| status.color.as_deref())),
            priority: task.priority,
            due: task_due_date(task, done),
            assignees: task.assignees.clone(),
            tags: tag_names(task),
        }
    }
}

impl RenderOnce for PropertyChips {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let status = chip()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(INK))
            .child(status_dot(self.status_color))
            .child(self.status_label);
        let priority = self
            .priority
            .map(|priority| chip().child(priority_mark(priority).text_size(px(TEXT_SIZE))));
        let assignees = (!self.assignees.is_empty()).then(|| assignees_chip(&self.assignees));
        h_flex()
            .flex_wrap()
            .gap(px(CHIP_GAP))
            .child(status)
            .children(priority)
            .children(self.due.as_ref().map(due_chip))
            .children(assignees)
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

/// The avatars of the assignees, then their names.
fn assignees_chip(assignees: &[User]) -> Div {
    chip()
        .pl(px(4.))
        .gap(px(8.))
        .child(AvatarStack::new(assignees, px(AVATAR_SIDE)))
        .child(assignee_names(assignees))
}
