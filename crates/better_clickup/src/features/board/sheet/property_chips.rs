//! The properties of the Task in the sheet, as a row of chips under its name: its Status, its
//! priority, its dates, its assignees and its tags. The Status, the priority, the dates and the
//! assignees are chips that change them; the tags reuse the pieces of the card.

use clickup::{Status, Task};
use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Div, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, px, rgb,
};

use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneePicker, DatesPicker, PriorityPicker, StatusPicker,
};
use crate::features::board::task_parts::tag_names;
use crate::theme::palette::colors;

const CHIP_HEIGHT: f32 = 30.;
const CHIP_PADDING_X: f32 = 12.;
const CHIP_GAP: f32 = 8.;

#[derive(IntoElement)]
pub(super) struct PropertyChips {
    status: StatusPicker,
    priority: PriorityPicker,
    dates: DatesPicker,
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
            dates: DatesPicker::new(board, task, done),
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
            .child(self.dates)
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
        .border_color(rgb(colors().border))
        .bg(rgb(colors().surface))
        .text_color(rgb(colors().text_secondary))
        .whitespace_nowrap()
}
