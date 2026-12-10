//! The properties of a Task in the drawer, one labelled row each: Status, assignees, due date,
//! priority, tags and Subtasks. They reuse the pieces of the card, a size up.

use clickup::{Priority, Status, SubtaskProgress, Task, User};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use crate::components::{AvatarStack, Pill, ProgressBar};
use crate::features::board::due_date::{self, DueDate};
use crate::features::board::task_parts::{
    due_pill, priority_mark, status_color, status_dot, tag_pill,
};
use crate::format::status_label;
use crate::theme::palette::{BACKGROUND, INK, MUTED};
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The column of the names of the properties.
const LABEL_WIDTH: f32 = 92.;
const ROW_GAP: f32 = 10.;
/// The height of a row holding nothing taller than a line, so that every row is as high.
const ROW_MIN_HEIGHT: f32 = 28.;
const VALUE_GAP: f32 = 8.;
const AVATAR_SIDE: f32 = 24.;
/// The padding of the Status and due date chips, a size up from the card's pills.
const CHIP_PADDING_X: f32 = 10.;
const CHIP_PADDING_Y: f32 = 3.;
const SUBTASK_BAR_WIDTH: f32 = 120.;
const SUBTASK_BAR_HEIGHT: f32 = 6.;

#[derive(IntoElement)]
pub(super) struct TaskProperties {
    status_label: SharedString,
    status_color: Hsla,
    assignees: Vec<User>,
    due: Option<DueDate>,
    priority: Option<Priority>,
    tags: Vec<SharedString>,
    subtasks: SubtaskProgress,
}

impl TaskProperties {
    /// The properties of `task`, which is at `status` of the board.
    pub(super) fn new(task: &Task, status: Option<&Status>) -> Self {
        let done = status.is_some_and(Status::is_done);
        Self {
            status_label: status_label(&task.status).into(),
            status_color: status_color(status.and_then(|status| status.color.as_deref())),
            assignees: task.assignees.clone(),
            due: task
                .due_date
                .and_then(|due| DueDate::new(due, done, due_date::today())),
            priority: task.priority,
            tags: task.tags.iter().cloned().map(SharedString::from).collect(),
            subtasks: task.subtasks,
        }
    }

    /// The Status as a neutral chip with its coloured dot.
    fn status(&self) -> Vec<AnyElement> {
        let chip = h_flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(CHIP_PADDING_X))
            .py(px(CHIP_PADDING_Y))
            .rounded_full()
            .bg(rgb(BACKGROUND))
            .font_weight(FontWeight::MEDIUM)
            .child(status_dot(self.status_color))
            .child(self.status_label.clone());
        vec![chip.into_any_element()]
    }

    /// The avatars of the assignees, then their names.
    fn assignees(&self) -> Vec<AnyElement> {
        let avatars = (!self.assignees.is_empty())
            .then(|| AvatarStack::new(&self.assignees, px(AVATAR_SIDE)).into_any_element());
        let names = div()
            .min_w_0()
            .child(assignee_names(&self.assignees))
            .into_any_element();
        avatars.into_iter().chain([names]).collect()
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

    fn priority(&self) -> Vec<AnyElement> {
        let priority = match self.priority {
            Some(priority) => priority_mark(priority)
                .text_size(px(TEXT_SIZE))
                .text_color(rgb(INK))
                .into_any_element(),
            None => div().child("None").into_any_element(),
        };
        vec![priority]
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
        v_flex()
            .gap(px(ROW_GAP))
            .child(row("Status", self.status()))
            .child(row("Assignees", self.assignees()))
            .child(row("Due", self.due()))
            .child(row("Priority", self.priority()))
            .child(row("Tags", self.tags()))
            .child(row("Subtasks", self.subtasks()))
    }
}

/// A property: its name on the left, its values after it, wrapping when they do not fit.
fn row(label: &'static str, values: Vec<AnyElement>) -> Div {
    let label = div()
        .flex_none()
        .w(px(LABEL_WIDTH))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(MUTED))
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

/// The names of the people a Task is assigned to, in their order, or that nobody is.
fn assignee_names(assignees: &[User]) -> String {
    if assignees.is_empty() {
        return "Unassigned".to_owned();
    }
    assignees
        .iter()
        .map(|assignee| assignee.username.as_str())
        .collect::<Vec<_>>()
        .join(", ")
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

    fn user(username: &str) -> User {
        User {
            id: username.to_owned(),
            username: username.to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    #[test]
    fn names_the_assignees_in_their_order() {
        let assignees = [user("Maya Chen"), user("Theo Martin")];
        assert_eq!(assignee_names(&assignees), "Maya Chen, Theo Martin");
        assert_eq!(assignee_names(&assignees[..1]), "Maya Chen");
    }

    #[test]
    fn says_when_nobody_is_assigned() {
        assert_eq!(assignee_names(&[]), "Unassigned");
    }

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
