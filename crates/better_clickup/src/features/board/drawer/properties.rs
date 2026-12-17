//! The properties of a Task in the drawer, one labelled row each: Status, assignees, due date,
//! priority, tags and Subtasks. The Status, the assignees and the priority are chips that change
//! them; the others reuse the pieces of the card, a size up.

use clickup::{Status, SubtaskProgress, Task};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use crate::components::{Pill, ProgressBar};
use crate::features::board::due_date::{DueDate, task_due_date};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{AssigneePicker, PriorityPicker, StatusPicker};
use crate::features::board::task_parts::{due_pill, tag_names, tag_pill};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The column of the names of the properties.
const LABEL_WIDTH: f32 = 92.;
const ROW_GAP: f32 = 10.;
/// The height of a row holding nothing taller than a line, so that every row is as high.
const ROW_MIN_HEIGHT: f32 = 28.;
const VALUE_GAP: f32 = 8.;
/// The padding of the due date chip, a size up from the card's pills.
const CHIP_PADDING_X: f32 = 10.;
const CHIP_PADDING_Y: f32 = 3.;
const SUBTASK_BAR_WIDTH: f32 = 120.;
const SUBTASK_BAR_HEIGHT: f32 = 6.;

#[derive(IntoElement)]
pub(super) struct TaskProperties {
    status: StatusPicker,
    assignees: AssigneePicker,
    due: Option<DueDate>,
    priority: PriorityPicker,
    tags: Vec<SharedString>,
    subtasks: SubtaskProgress,
}

impl TaskProperties {
    /// The properties of `task`, which is at `status` of `board`.
    pub(super) fn new(task: &Task, status: Option<&Status>, board: &Entity<Board>) -> Self {
        let done = status.is_some_and(Status::is_done);
        Self {
            status: StatusPicker::new(board, task, status),
            assignees: AssigneePicker::new(board, task),
            due: task_due_date(task, done),
            priority: PriorityPicker::new(board, task),
            tags: tag_names(task),
            subtasks: task.subtasks,
        }
    }

    /// The due date in the tone of its urgency, as on the card.
    fn due(&self) -> Vec<AnyElement> {
        let pill = match &self.due {
            Some(due) => due_pill(due),
            None => Pill::new("No date").font_weight(FontWeight::MEDIUM),
        };
        let chip = pill
            .px(px(CHIP_PADDING_X))
            .py(px(CHIP_PADDING_Y))
            .text_size(px(TEXT_SIZE));
        vec![chip.into_any_element()]
    }

    fn tags(&self) -> Vec<AnyElement> {
        if self.tags.is_empty() {
            return vec![Pill::new("None").into_any_element()];
        }
        self.tags
            .iter()
            .map(|tag| tag_pill(tag).into_any_element())
            .collect()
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
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .child(subtask_summary(self.subtasks))
            .into_any_element();
        bar.into_iter().chain([summary]).collect()
    }
}

impl RenderOnce for TaskProperties {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (due, tags, subtasks) = (self.due(), self.tags(), self.subtasks());
        v_flex()
            .gap(px(ROW_GAP))
            .child(row("Status", vec![self.status.into_any_element()]))
            .child(row("Assignees", vec![self.assignees.into_any_element()]))
            .child(row("Due", due))
            .child(row("Priority", vec![self.priority.into_any_element()]))
            .child(row("Tags", tags))
            .child(row("Subtasks", subtasks))
    }
}

/// A property: its name on the left, its values after it, wrapping when they do not fit.
fn row(label: &'static str, values: Vec<AnyElement>) -> Div {
    let label = div()
        .flex_none()
        .w(px(LABEL_WIDTH))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(label);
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
