//! Changing the priority or the assignees of a Task on the board, before ClickUp confirms it: the
//! change shows at once, then stays, or rolls back if ClickUp refuses it.

use clickup::{BoardContent, Priority, Task, User};

/// A change the user makes to a Task, other than its Status (see `task_move.rs`).
#[derive(Debug, Clone, PartialEq)]
pub enum TaskChange {
    /// Sets the priority, or clears it with none.
    Priority(Option<Priority>),
    /// Adds the user to the assignees.
    Assign(User),
    /// Removes the user, by their id, from the assignees.
    Unassign(String),
}

/// A change of a Task shown on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskEdit {
    pub task_id: String,
    /// The name of the Task when it changed, to tell which one ClickUp refused to change even
    /// once the board no longer has it.
    pub task_name: String,
    /// What the change did, which tells how to undo it.
    done: Done,
}

#[derive(Debug, Clone, PartialEq)]
enum Done {
    Priority {
        from: Option<Priority>,
        to: Option<Priority>,
    },
    Assigned(User),
    /// The user was removed from the place `at` among the assignees.
    Unassigned {
        user: User,
        at: usize,
    },
}

impl TaskEdit {
    /// Makes `change` to the Task `task_id` at once. Nothing changes, and there is nothing to
    /// confirm, when the board has no such Task or the change would leave it as it is.
    pub fn apply(content: &mut BoardContent, task_id: &str, change: TaskChange) -> Option<Self> {
        let task = content.tasks.iter_mut().find(|task| task.id == task_id)?;
        let done = match change {
            TaskChange::Priority(to) => {
                let from = std::mem::replace(&mut task.priority, to);
                (from != to).then_some(Done::Priority { from, to })?
            }
            TaskChange::Assign(user) => {
                if is_assigned(task, &user.id) {
                    return None;
                }
                task.assignees.push(user.clone());
                Done::Assigned(user)
            }
            TaskChange::Unassign(user_id) => {
                let at = task.assignees.iter().position(|user| user.id == user_id)?;
                Done::Unassigned {
                    user: task.assignees.remove(at),
                    at,
                }
            }
        };
        Some(Self {
            task_id: task_id.to_owned(),
            task_name: task.name.clone(),
            done,
        })
    }

    /// Undoes the change, after ClickUp refused it. Returns whether it was undone: a Task
    /// changed again since keeps what that later change made of it.
    pub fn roll_back(&self, content: &mut BoardContent) -> bool {
        let Some(task) = content
            .tasks
            .iter_mut()
            .find(|task| task.id == self.task_id)
        else {
            return false;
        };
        match &self.done {
            Done::Priority { from, to } if task.priority == *to => task.priority = *from,
            Done::Assigned(user) if is_assigned(task, &user.id) => {
                task.assignees.retain(|assignee| assignee.id != user.id);
            }
            Done::Unassigned { user, at } if !is_assigned(task, &user.id) => {
                let at = (*at).min(task.assignees.len());
                task.assignees.insert(at, user.clone());
            }
            _ => return false,
        }
        true
    }
}

/// Whether the user `user_id` is among the assignees of `task`.
pub fn is_assigned(task: &Task, user_id: &str) -> bool {
    task.assignees.iter().any(|user| user.id == user_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::{status, task, user};

    /// A board of one Task, "a", of normal priority and assigned to Ada and Alan.
    fn board() -> BoardContent {
        let mut a = task("a", "to do", 1.);
        a.priority = Some(Priority::Normal);
        a.assignees = vec![user("1", "Ada"), user("2", "Alan")];
        BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![a],
        }
    }

    fn task_a(content: &BoardContent) -> &Task {
        &content.tasks[0]
    }

    fn assignee_ids(content: &BoardContent) -> Vec<&str> {
        task_a(content)
            .assignees
            .iter()
            .map(|user| user.id.as_str())
            .collect()
    }

    #[test]
    fn shows_the_new_priority_at_once() {
        let mut content = board();

        let edit = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::Urgent)),
        );

        assert!(edit.is_some());
        assert_eq!(task_a(&content).priority, Some(Priority::Urgent));
    }

    #[test]
    fn leaves_a_priority_set_to_what_it_is_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::Normal)),
        );

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn changes_nothing_on_a_task_the_board_does_not_have() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "z", TaskChange::Priority(None));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn adds_an_assignee_after_the_others() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::Assign(user("3", "Grace")));

        assert_eq!(assignee_ids(&content), ["1", "2", "3"]);
    }

    #[test]
    fn does_not_assign_someone_twice() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Assign(user("1", "Ada")));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn removes_an_assignee() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::Unassign("1".to_owned()));

        assert_eq!(assignee_ids(&content), ["2"]);
    }

    #[test]
    fn rolls_back_each_kind_of_change() {
        let changes = [
            TaskChange::Priority(None),
            TaskChange::Assign(user("3", "Grace")),
            TaskChange::Unassign("1".to_owned()),
        ];
        for change in changes {
            let mut content = board();
            let edit =
                TaskEdit::apply(&mut content, "a", change.clone()).expect("the Task changes");

            let rolled_back = edit.roll_back(&mut content);

            assert!(rolled_back, "{change:?}");
            assert_eq!(content, board(), "{change:?}");
        }
    }

    #[test]
    fn leaves_a_task_changed_again_since_as_the_later_change_made_it() {
        let mut content = board();
        let first = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::High)),
        )
        .expect("the priority changes");
        TaskEdit::apply(&mut content, "a", TaskChange::Priority(Some(Priority::Low)))
            .expect("the priority changes again");

        let rolled_back = first.roll_back(&mut content);

        assert!(!rolled_back);
        assert_eq!(task_a(&content).priority, Some(Priority::Low));
    }
}
