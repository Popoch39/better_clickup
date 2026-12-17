//! The chips under the description of a new Task, the ones the sheet and the drawer of a Task
//! show: its Status, priority, dates and assignees, which change the Task being filled in.

use clickup::Status;
use gpui_kit::component::h_flex;
use gpui_kit::{App, Entity, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, px};

use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneePicker, DatesPicker, EditTarget, PriorityPicker, StatusPicker,
};
use crate::features::board::task_draft::TaskDraft;

const CHIP_GAP: f32 = 8.;

#[derive(IntoElement)]
pub(super) struct DraftChips {
    status: StatusPicker,
    priority: PriorityPicker,
    dates: DatesPicker,
    assignees: AssigneePicker,
}

impl DraftChips {
    /// The chips of the Task `draft` holds, which is to be created on `board`.
    pub(super) fn new(board: &Entity<Board>, draft: &Entity<TaskDraft>, cx: &App) -> Self {
        let task = draft.read(cx).task();
        let status = board
            .read(cx)
            .statuses()
            .iter()
            .find(|status| status.name == task.status);
        let done = status.is_some_and(Status::is_done);
        let target = EditTarget::Draft(draft.clone());
        Self {
            status: StatusPicker::new(board, task, status).editing(target.clone()),
            priority: PriorityPicker::new(board, task).editing(target.clone()),
            dates: DatesPicker::new(board, task, done).editing(target.clone()),
            assignees: AssigneePicker::new(board, task).editing(target),
        }
    }
}

impl RenderOnce for DraftChips {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        h_flex()
            .flex_wrap()
            .gap(px(CHIP_GAP))
            .child(self.status)
            .child(self.priority)
            .child(self.dates)
            .child(self.assignees)
    }
}
