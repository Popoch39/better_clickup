//! Changing the priority, the dates, the assignees or a Checklist item of a Task on the board,
//! before ClickUp confirms it: the change shows at once, then stays, or rolls back if ClickUp refuses it.

use std::time::SystemTime;

use clickup::{BoardContent, ChecklistItem, Priority, Task, User};

/// A change the user makes to a Task, other than its Status (see `task_move.rs`).
#[derive(Debug, Clone, PartialEq)]
pub enum TaskChange {
    /// Sets the priority, or clears it with none.
    Priority(Option<Priority>),
    /// Sets the start and the due date, clearing each that is none.
    Dates(TaskDates),
    /// Adds the user to the assignees.
    Assign(User),
    /// Removes the user, by their id, from the assignees.
    Unassign(String),
    /// Ticks an item of a Checklist off, or unticks it.
    ResolveItem(ItemResolution),
}

/// The start and the due date of a Task, each none when it has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TaskDates {
    pub start: Option<SystemTime>,
    pub due: Option<SystemTime>,
}

impl TaskDates {
    pub fn of(task: &Task) -> Self {
        Self {
            start: task.start_date,
            due: task.due_date,
        }
    }

    fn set_on(self, task: &mut Task) {
        task.start_date = self.start;
        task.due_date = self.due;
    }
}

/// Which item of which Checklist to tick off when `resolved`, or untick otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResolution {
    pub checklist_id: String,
    pub item_id: String,
    pub resolved: bool,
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
    Dates {
        from: TaskDates,
        to: TaskDates,
    },
    Assigned(User),
    /// The user was removed from the place `at` among the assignees.
    Unassigned {
        user: User,
        at: usize,
    },
    Resolved(ItemResolution),
}

impl TaskEdit {
    /// Makes `change` to the Task `task_id` at once. Nothing changes, and there is nothing to
    /// confirm, when the board has no such Task or the change would leave it as it is.
    pub fn apply(content: &mut BoardContent, task_id: &str, change: TaskChange) -> Option<Self> {
        let task = content.task_mut(task_id)?;
        let done = match change {
            TaskChange::Priority(to) => {
                let from = std::mem::replace(&mut task.priority, to);
                (from != to).then_some(Done::Priority { from, to })?
            }
            TaskChange::Dates(to) => {
                let from = TaskDates::of(task);
                to.set_on(task);
                (from != to).then_some(Done::Dates { from, to })?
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
            TaskChange::ResolveItem(resolution) => {
                let item = checklist_item(task, &resolution)?;
                if item.resolved == resolution.resolved {
                    return None;
                }
                item.resolved = resolution.resolved;
                Done::Resolved(resolution)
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
        let Some(task) = content.task_mut(&self.task_id) else {
            return false;
        };
        match &self.done {
            Done::Priority { from, to } if task.priority == *to => task.priority = *from,
            Done::Dates { from, to } if TaskDates::of(task) == *to => from.set_on(task),
            Done::Assigned(user) if is_assigned(task, &user.id) => {
                task.assignees.retain(|assignee| assignee.id != user.id);
            }
            Done::Unassigned { user, at } if !is_assigned(task, &user.id) => {
                let at = (*at).min(task.assignees.len());
                task.assignees.insert(at, user.clone());
            }
            Done::Resolved(resolution) => match checklist_item(task, resolution) {
                Some(item) if item.resolved == resolution.resolved => {
                    item.resolved = !resolution.resolved;
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// The item of `task` that `resolution` names, if the Task still has it.
fn checklist_item<'a>(
    task: &'a mut Task,
    resolution: &ItemResolution,
) -> Option<&'a mut ChecklistItem> {
    task.checklists
        .iter_mut()
        .find(|checklist| checklist.id == resolution.checklist_id)?
        .items
        .iter_mut()
        .find(|item| item.id == resolution.item_id)
}

/// Whether the user `user_id` is among the assignees of `task`.
pub fn is_assigned(task: &Task, user_id: &str) -> bool {
    task.assignees.iter().any(|user| user.id == user_id)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::Checklist;

    use super::*;
    use crate::features::board::fixtures::{status, task, user, with_subtasks};

    /// A board of one Task, "a", of normal priority, assigned to Ada and Alan, with a Checklist
    /// "c" of one item "i" not ticked off.
    fn board() -> BoardContent {
        let mut a = task("a", "to do", 1.);
        a.priority = Some(Priority::Normal);
        a.assignees = vec![user("1", "Ada"), user("2", "Alan")];
        a.checklists = vec![Checklist {
            id: "c".to_owned(),
            name: "Review".to_owned(),
            items: vec![ChecklistItem {
                id: "i".to_owned(),
                name: "Test".to_owned(),
                resolved: false,
                depth: 0,
            }],
        }];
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
    fn changes_the_priority_of_a_subtask_under_its_parent() {
        let mut content = board();
        content.tasks[0] = with_subtasks(content.tasks[0].clone(), &[("s", status("to do"))]);

        TaskEdit::apply(
            &mut content,
            "s",
            TaskChange::Priority(Some(Priority::High)),
        )
        .expect("the Subtask changes");

        let subtask = &task_a(&content).subtask_list[0].task;
        assert_eq!(subtask.priority, Some(Priority::High));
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

    /// Starts `start` and is due `due` days after the epoch.
    fn dates(start: Option<u64>, due: Option<u64>) -> TaskDates {
        let day = |days: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(days * 86_400);
        TaskDates {
            start: start.map(day),
            due: due.map(day),
        }
    }

    #[test]
    fn shows_the_new_dates_at_once() {
        let mut content = board();
        let to = dates(Some(3), Some(9));

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Dates(to));

        assert!(edit.is_some());
        assert_eq!(TaskDates::of(task_a(&content)), to);
    }

    #[test]
    fn leaves_dates_set_to_what_they_are_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Dates(TaskDates::default()));

        assert_eq!(edit, None);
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

    /// Ticks the item "i" of the Checklist "c" off when `resolved`, unticks it otherwise.
    fn resolve(resolved: bool) -> TaskChange {
        TaskChange::ResolveItem(ItemResolution {
            checklist_id: "c".to_owned(),
            item_id: "i".to_owned(),
            resolved,
        })
    }

    fn item_resolved(content: &BoardContent) -> bool {
        task_a(content).checklists[0].items[0].resolved
    }

    #[test]
    fn ticks_a_checklist_item_off_at_once() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", resolve(true));

        assert!(edit.is_some());
        assert!(item_resolved(&content));
    }

    #[test]
    fn leaves_an_item_ticked_to_what_it_is_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", resolve(false));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn changes_nothing_for_an_item_the_task_does_not_have() {
        let mut content = board();
        let change = TaskChange::ResolveItem(ItemResolution {
            checklist_id: "c".to_owned(),
            item_id: "gone".to_owned(),
            resolved: true,
        });

        let edit = TaskEdit::apply(&mut content, "a", change);

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn rolls_back_each_kind_of_change() {
        let changes = [
            TaskChange::Priority(None),
            TaskChange::Dates(dates(None, Some(4))),
            TaskChange::Assign(user("3", "Grace")),
            TaskChange::Unassign("1".to_owned()),
            resolve(true),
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
