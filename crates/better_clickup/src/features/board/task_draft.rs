//! The Task the user is filling in before it is created: its Status, priority, dates and
//! assignees, which the chips of the sheet for a new Task change. Nothing reaches ClickUp until it
//! is created.

use clickup::{Priority, Task, User};
use gpui_kit::Context;

use super::task_create::blank_task;
use super::task_edit::{TaskDates, is_assigned};

pub struct TaskDraft {
    task: Task,
}

impl TaskDraft {
    pub fn new() -> Self {
        Self {
            task: blank_task("", ""),
        }
    }

    pub fn task(&self) -> &Task {
        &self.task
    }

    /// Starts over with a Task that has nothing yet, at the Status `status`.
    pub fn reset(&mut self, status: &str, cx: &mut Context<Self>) {
        self.task = blank_task("", status);
        cx.notify();
    }

    pub fn set_status(&mut self, status: &str, cx: &mut Context<Self>) {
        if self.task.status != status {
            status.clone_into(&mut self.task.status);
            cx.notify();
        }
    }

    pub fn set_priority(&mut self, priority: Option<Priority>, cx: &mut Context<Self>) {
        if self.task.priority != priority {
            self.task.priority = priority;
            cx.notify();
        }
    }

    pub fn set_dates(&mut self, dates: TaskDates, cx: &mut Context<Self>) {
        if TaskDates::of(&self.task) != dates {
            self.task.start_date = dates.start;
            self.task.due_date = dates.due;
            cx.notify();
        }
    }

    /// Assigns the Task to `user`, or unassigns them when it was.
    pub fn toggle_assignee(&mut self, user: &User, cx: &mut Context<Self>) {
        if is_assigned(&self.task, &user.id) {
            self.task
                .assignees
                .retain(|assignee| assignee.id != user.id);
        } else {
            self.task.assignees.push(user.clone());
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::user;

    fn draft(cx: &mut TestAppContext) -> Entity<TaskDraft> {
        let draft = cx.new(|_| TaskDraft::new());
        draft.update(cx, |draft, cx| draft.reset("to do", cx));
        draft
    }

    #[test]
    fn a_user_picked_twice_is_unassigned() {
        let mut cx = TestAppContext::single();
        let draft = draft(&mut cx);
        let maya = user("183", "Maya Chen");

        draft.update(&mut cx, |draft, cx| {
            draft.toggle_assignee(&maya, cx);
            draft.toggle_assignee(&maya, cx);
        });

        assert!(draft.read_with(&cx, |draft, _| draft.task().assignees.is_empty()));
    }

    #[test]
    fn starting_over_forgets_what_was_set() {
        let mut cx = TestAppContext::single();
        let draft = draft(&mut cx);

        draft.update(&mut cx, |draft, cx| {
            draft.set_priority(Some(Priority::Urgent), cx);
            draft.reset("done", cx);
        });

        let task = draft.read_with(&cx, |draft, _| draft.task().clone());
        assert_eq!((task.status.as_str(), task.priority), ("done", None));
    }
}
