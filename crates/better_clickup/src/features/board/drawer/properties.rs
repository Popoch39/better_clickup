//! The properties of a Task in the drawer, one labelled row each: Status, assignees, dates,
//! priority, time estimate, time tracked, Sprint points, tags and Subtasks, then the Custom Fields
//! of the Task. The Status, the assignees, the dates, the priority, the estimate, the points, the
//! tags and the Custom Fields this client changes are chips that change them; the others read
//! only, and a Custom Field read only shows only when the Task holds something in it.

use clickup::{Status, SubtaskProgress, Task};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};
use jiff::civil::Date;

use crate::components::ProgressBar;
use crate::features::board::due_date::today;
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneePicker, DatesPicker, FieldEditor, FieldPicker, PriorityPicker, Quantity, QuantityPicker,
    StatusPicker, TagPicker, tracked_value,
};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The column of the names of the properties.
const LABEL_WIDTH: f32 = 92.;
const ROW_GAP: f32 = 10.;
/// The height of a row holding nothing taller than a line, so that every row is as high.
const ROW_MIN_HEIGHT: f32 = 28.;
const VALUE_GAP: f32 = 8.;
const SUBTASK_BAR_WIDTH: f32 = 120.;
const SUBTASK_BAR_HEIGHT: f32 = 6.;

#[derive(IntoElement)]
pub(super) struct TaskProperties {
    status: StatusPicker,
    assignees: AssigneePicker,
    dates: DatesPicker,
    priority: PriorityPicker,
    estimate: QuantityPicker,
    tracked: AnyElement,
    points: QuantityPicker,
    tags: TagPicker,
    subtasks: SubtaskProgress,
    /// The Custom Fields of the Task: their name and value.
    custom_fields: Vec<(SharedString, FieldPicker)>,
}

impl TaskProperties {
    /// The properties of `task`, which is at `status` of `board`.
    pub(super) fn new(task: &Task, status: Option<&Status>, board: &Entity<Board>) -> Self {
        let done = status.is_some_and(Status::is_done);
        Self {
            status: StatusPicker::new(board, task, status),
            assignees: AssigneePicker::new(board, task),
            dates: DatesPicker::new(board, task, done),
            priority: PriorityPicker::new(board, task),
            estimate: QuantityPicker::new(board, task, Quantity::Estimate),
            tracked: tracked_value(task),
            points: QuantityPicker::new(board, task, Quantity::Points),
            tags: TagPicker::new(board, task),
            subtasks: task.subtasks,
            custom_fields: custom_fields(task, board, today()),
        }
    }

    /// How many Subtasks are done, as a bar and in words.
    fn subtasks(&self) -> Vec<AnyElement> {
        let bar = (self.subtasks.total > 0).then(|| {
            ProgressBar::new(self.subtasks.done, self.subtasks.total)
                .w(px(SUBTASK_BAR_WIDTH))
                .h(px(SUBTASK_BAR_HEIGHT))
                .into_any_element()
        });
        let summary = div()
            .data_font()
            .font_weight(FontWeight::SEMIBOLD)
            .child(subtask_summary(self.subtasks))
            .into_any_element();
        bar.into_iter().chain([summary]).collect()
    }
}

impl RenderOnce for TaskProperties {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let subtasks = self.subtasks();
        v_flex()
            .gap(px(ROW_GAP))
            .child(row("Status", vec![self.status.into_any_element()]))
            .child(row("Assignees", vec![self.assignees.into_any_element()]))
            .child(row("Dates", vec![self.dates.into_any_element()]))
            .child(row("Priority", vec![self.priority.into_any_element()]))
            .child(row("Estimate", vec![self.estimate.into_any_element()]))
            .child(row("Tracked", vec![self.tracked]))
            .child(row("Points", vec![self.points.into_any_element()]))
            .child(row("Tags", vec![self.tags.into_any_element()]))
            .child(row("Subtasks", subtasks))
            .children(
                self.custom_fields
                    .into_iter()
                    .map(|(name, value)| row(name, vec![value.into_any_element()])),
            )
    }
}

/// The Custom Fields of `task` of `board`, as they read on `today`: those this client changes,
/// and those it reads only that the Task holds something in.
fn custom_fields(
    task: &Task,
    board: &Entity<Board>,
    today: Date,
) -> Vec<(SharedString, FieldPicker)> {
    task.custom_fields
        .iter()
        .filter(|field| field.value.is_some() || FieldEditor::edits(field))
        .map(|field| {
            (
                SharedString::from(field.name.clone()),
                FieldPicker::new(board, task, field, today),
            )
        })
        .collect()
}

/// A property: its name on the left, its values after it, wrapping when they do not fit.
fn row(label: impl Into<SharedString>, values: Vec<AnyElement>) -> Div {
    let label = div()
        .flex_none()
        .w(px(LABEL_WIDTH))
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(label.into());
    let values = h_flex()
        .flex_1()
        .min_w_0()
        .min_h(px(ROW_MIN_HEIGHT))
        .flex_wrap()
        .items_center()
        .gap(px(VALUE_GAP))
        .children(values);
    h_flex().items_center().child(label).child(values)
}

/// How many Subtasks are done out of how many, as "3 of 5", or that there are none.
fn subtask_summary(subtasks: SubtaskProgress) -> String {
    if subtasks.total == 0 {
        "None".to_owned()
    } else {
        format!("{} of {}", subtasks.done, subtasks.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_how_many_subtasks_are_done_out_of_how_many() {
        assert_eq!(
            subtask_summary(SubtaskProgress { total: 5, done: 3 }),
            "3 of 5"
        );
        assert_eq!(
            subtask_summary(SubtaskProgress { total: 4, done: 4 }),
            "4 of 4"
        );
    }

    #[test]
    fn says_when_there_is_no_subtask() {
        assert_eq!(subtask_summary(SubtaskProgress::default()), "None");
    }
}
