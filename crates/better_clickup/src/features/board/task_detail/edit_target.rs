//! What the chips of a Task change: Tasks of the board, one or the several checked in the List
//! view, whose changes go to ClickUp at once, or the Task being filled in before it is created.
//! Several Tasks show what they all share, and a change made to them touches only what it
//! changes, each keeping the rest of its own.

use std::rc::Rc;

use clickup::{Priority, Task, User};
use gpui_kit::{App, Context, Entity, Subscription};

use crate::features::board::state::Board;
use crate::features::board::task_draft::TaskDraft;
use crate::features::board::task_edit::{TaskChange, TaskDates, is_assigned};
use crate::features::toasts::{BulkChangeKind, BulkValue};

#[derive(Clone)]
pub enum EditTarget {
    Tasks {
        board: Entity<Board>,
        task_ids: Rc<[String]>,
        /// Whether the Tasks are those checked in the List view, which the bulk bar changes
        /// together under one Undo toast.
        bulk: bool,
    },
    Draft(Entity<TaskDraft>),
}

impl EditTarget {
    /// The Task `task_id` of `board`.
    pub fn task(board: &Entity<Board>, task_id: &str) -> Self {
        Self::Tasks {
            board: board.clone(),
            task_ids: Rc::from([task_id.to_owned()]),
            bulk: false,
        }
    }

    /// The Tasks `task_ids` of `board`, checked in the List view and changed together from the
    /// bulk bar, under one Undo toast.
    pub fn tasks(board: &Entity<Board>, task_ids: Rc<[String]>) -> Self {
        Self::Tasks {
            board: board.clone(),
            task_ids,
            bulk: true,
        }
    }

    pub fn change_status(&self, status: &str, cx: &mut App) {
        match self {
            Self::Tasks {
                board,
                task_ids,
                bulk: true,
            } => board.update(cx, |board, cx| {
                let changes = task_ids
                    .iter()
                    .map(|task_id| (task_id.clone(), BulkValue::Status(status.to_owned())))
                    .collect();
                board.change_tasks(BulkChangeKind::Status(status.to_owned()), changes, cx);
            }),
            Self::Tasks {
                board,
                task_ids,
                bulk: false,
            } => board.update(cx, |board, cx| {
                for task_id in task_ids.iter() {
                    board.change_status(task_id, status, cx);
                }
            }),
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_status(status, cx)),
        }
    }

    pub fn set_priority(&self, priority: Option<Priority>, cx: &mut App) {
        match self {
            Self::Tasks {
                board,
                task_ids,
                bulk: true,
            } => board.update(cx, |board, cx| {
                // A Task already at `priority` is left as it is.
                let changes = task_ids
                    .iter()
                    .map(|task_id| field(task_id, TaskChange::Priority(priority)))
                    .collect();
                board.change_tasks(BulkChangeKind::Priority(priority), changes, cx);
            }),
            Self::Tasks {
                board,
                task_ids,
                bulk: false,
            } => board.update(cx, |board, cx| {
                for task_id in task_ids.iter() {
                    if board
                        .task(task_id)
                        .is_some_and(|task| task.priority != priority)
                    {
                        board.set_priority(task_id, priority, cx);
                    }
                }
            }),
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_priority(priority, cx)),
        }
    }

    /// Sets the dates the picker shows to `dates`: each Task takes the date that changed, and
    /// keeps its own other date.
    pub fn set_dates(&self, dates: TaskDates, cx: &mut App) {
        let shown = self.dates(cx);
        match self {
            Self::Tasks {
                board,
                task_ids,
                bulk,
            } => board.update(cx, |board, cx| {
                let changed: Vec<(&String, TaskDates)> = task_ids
                    .iter()
                    .filter_map(|task_id| {
                        let own = board.task(task_id).map(TaskDates::of)?;
                        let merged = merged_dates(dates, shown, own);
                        (merged != own).then_some((task_id, merged))
                    })
                    .collect();
                if *bulk {
                    let changes = changed
                        .into_iter()
                        .map(|(task_id, merged)| field(task_id, TaskChange::Dates(merged)))
                        .collect();
                    board.change_tasks(BulkChangeKind::Dates, changes, cx);
                } else {
                    for (task_id, merged) in changed {
                        board.set_dates(task_id, merged, cx);
                    }
                }
            }),
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_dates(dates, cx)),
        }
    }

    /// Assigns the Tasks to `user`, or unassigns them when they all are.
    pub fn toggle_assignee(&self, user: &User, cx: &mut App) {
        match self {
            Self::Tasks {
                board,
                task_ids,
                bulk,
            } => board.update(cx, |board, cx| {
                let assigned = |board: &Board, task_id: &str| {
                    board
                        .task(task_id)
                        .is_some_and(|task| is_assigned(task, &user.id))
                };
                let all_assigned = task_ids.iter().all(|task_id| assigned(board, task_id));
                if *bulk {
                    assign_together(board, task_ids, user, !all_assigned, cx);
                    return;
                }
                for task_id in task_ids.iter() {
                    // Toggles only the Tasks that are not yet as the others will be.
                    if assigned(board, task_id) == all_assigned {
                        board.toggle_assignee(task_id, user, cx);
                    }
                }
            }),
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.toggle_assignee(user, cx)),
        }
    }

    /// The priority the Tasks share; none when they differ.
    pub fn priority(&self, cx: &App) -> Option<Priority> {
        match self {
            Self::Tasks {
                board, task_ids, ..
            } => shared(board.read(cx), task_ids, |task| task.priority).flatten(),
            Self::Draft(draft) => draft.read(cx).task().priority,
        }
    }

    /// The people every one of the Tasks is assigned to.
    pub fn assignees(&self, cx: &App) -> Vec<User> {
        match self {
            Self::Tasks {
                board, task_ids, ..
            } => {
                let board = board.read(cx);
                let mut tasks = task_ids.iter().filter_map(|task_id| board.task(task_id));
                let Some(first) = tasks.next() else {
                    return Vec::new();
                };
                let others: Vec<&Task> = tasks.collect();
                first
                    .assignees
                    .iter()
                    .filter(|user| others.iter().all(|task| is_assigned(task, &user.id)))
                    .cloned()
                    .collect()
            }
            Self::Draft(draft) => draft.read(cx).task().assignees.clone(),
        }
    }

    /// The dates the Tasks share, each none when they differ.
    pub fn dates(&self, cx: &App) -> TaskDates {
        match self {
            Self::Tasks {
                board, task_ids, ..
            } => {
                let board = board.read(cx);
                TaskDates {
                    start: shared(board, task_ids, |task| task.start_date).flatten(),
                    due: shared(board, task_ids, |task| task.due_date).flatten(),
                }
            }
            Self::Draft(draft) => TaskDates::of(draft.read(cx).task()),
        }
    }

    /// Draws `view` again whenever the Tasks may have changed.
    pub fn observe<V: 'static>(&self, cx: &mut Context<V>) -> Subscription {
        match self {
            Self::Tasks { board, .. } => cx.observe(board, |_, _, cx| cx.notify()),
            Self::Draft(draft) => cx.observe(draft, |_, _, cx| cx.notify()),
        }
    }
}

/// Assigns `user` to the Tasks `task_ids` of `board`, or unassigns them when not `assign`,
/// together under one Undo toast. A Task already as the others will be is left as it is.
fn assign_together(
    board: &mut Board,
    task_ids: &[String],
    user: &User,
    assign: bool,
    cx: &mut Context<Board>,
) {
    let change = if assign {
        TaskChange::Assign(user.clone())
    } else {
        TaskChange::Unassign(user.id.clone())
    };
    let changes = task_ids
        .iter()
        .map(|task_id| field(task_id, change.clone()))
        .collect();
    let kind = BulkChangeKind::Assignee {
        name: user.username.clone(),
        assigned: assign,
    };
    board.change_tasks(kind, changes, cx);
}

/// The value `change` sets on the Task `task_id`.
fn field(task_id: &str, change: TaskChange) -> (String, BulkValue) {
    (task_id.to_owned(), BulkValue::Field(change))
}

/// The dates a Task that has `own` takes when the picker, which showed `shown`, is set to
/// `dates`: the date that changed, and its own other date.
fn merged_dates(dates: TaskDates, shown: TaskDates, own: TaskDates) -> TaskDates {
    TaskDates {
        start: if dates.start == shown.start {
            own.start
        } else {
            dates.start
        },
        due: if dates.due == shown.due {
            own.due
        } else {
            dates.due
        },
    }
}

/// What `read` reads of each of the Tasks `task_ids` of `board`, when they all agree; none
/// when they differ or none is on the board.
fn shared<T: PartialEq>(
    board: &Board,
    task_ids: &[String],
    read: impl Fn(&Task) -> T,
) -> Option<T> {
    let mut values = task_ids
        .iter()
        .filter_map(|task_id| board.task(task_id))
        .map(read);
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::BoardContent;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::loaded_board;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    /// A board of `tasks`, and the target of all of them.
    fn target_of(tasks: Vec<Task>, cx: &mut TestAppContext) -> (Entity<Board>, EditTarget) {
        let ids: Rc<[String]> = tasks.iter().map(|task| task.id.clone()).collect();
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks,
            },
        );
        let target = EditTarget::tasks(&board, ids);
        (board, target)
    }

    fn with_priority(id: &str, priority: Option<Priority>) -> Task {
        Task {
            priority,
            ..task(id, "to do", 0.)
        }
    }

    fn with_assignees(id: &str, assignees: Vec<User>) -> Task {
        Task {
            assignees,
            ..task(id, "to do", 0.)
        }
    }

    fn with_dates(id: &str, start: Option<SystemTime>, due: Option<SystemTime>) -> Task {
        Task {
            start_date: start,
            due_date: due,
            ..task(id, "to do", 0.)
        }
    }

    fn priorities(board: &Entity<Board>, cx: &TestAppContext) -> Vec<Option<Priority>> {
        board.read_with(cx, |board, _| {
            ["a", "b"]
                .iter()
                .map(|id| board.task(id).and_then(|task| task.priority))
                .collect()
        })
    }

    #[test]
    fn tasks_of_different_priorities_share_none() {
        let mut cx = TestAppContext::single();
        let (_, target) = target_of(
            vec![
                with_priority("a", Some(Priority::High)),
                with_priority("b", Some(Priority::Low)),
            ],
            &mut cx,
        );

        assert_eq!(cx.read(|cx| target.priority(cx)), None);
    }

    #[test]
    fn a_priority_set_on_several_tasks_reaches_each() {
        let mut cx = TestAppContext::single();
        let (board, target) = target_of(
            vec![
                with_priority("a", None),
                with_priority("b", Some(Priority::Low)),
            ],
            &mut cx,
        );

        cx.update(|cx| target.set_priority(Some(Priority::Urgent), cx));

        assert_eq!(
            priorities(&board, &cx),
            [Some(Priority::Urgent), Some(Priority::Urgent)]
        );
    }

    #[test]
    fn the_assignees_of_several_tasks_are_those_they_share() {
        let mut cx = TestAppContext::single();
        let (ada, bob) = (user("1", "Ada"), user("2", "Bob"));
        let (_, target) = target_of(
            vec![
                with_assignees("a", vec![ada.clone(), bob.clone()]),
                with_assignees("b", vec![bob.clone()]),
            ],
            &mut cx,
        );

        assert_eq!(cx.read(|cx| target.assignees(cx)), [bob]);
    }

    fn assigned_to(board: &Entity<Board>, user_id: &str, cx: &TestAppContext) -> Vec<bool> {
        board.read_with(cx, |board, _| {
            ["a", "b"]
                .iter()
                .map(|id| {
                    board
                        .task(id)
                        .is_some_and(|task| is_assigned(task, user_id))
                })
                .collect()
        })
    }

    #[test]
    fn toggling_someone_some_of_the_tasks_have_assigns_them_to_all() {
        let mut cx = TestAppContext::single();
        let ada = user("1", "Ada");
        let (board, target) = target_of(
            vec![
                with_assignees("a", vec![ada.clone()]),
                with_assignees("b", Vec::new()),
            ],
            &mut cx,
        );

        cx.update(|cx| target.toggle_assignee(&ada, cx));

        assert_eq!(assigned_to(&board, "1", &cx), [true, true]);
    }

    #[test]
    fn toggling_someone_all_the_tasks_have_unassigns_them_from_all() {
        let mut cx = TestAppContext::single();
        let ada = user("1", "Ada");
        let (board, target) = target_of(
            vec![
                with_assignees("a", vec![ada.clone()]),
                with_assignees("b", vec![ada.clone()]),
            ],
            &mut cx,
        );

        cx.update(|cx| target.toggle_assignee(&ada, cx));

        assert_eq!(assigned_to(&board, "1", &cx), [false, false]);
    }

    #[test]
    fn a_due_date_set_on_several_tasks_keeps_the_start_date_of_each() {
        let mut cx = TestAppContext::single();
        let now = SystemTime::now();
        let (one, two, due) = (now - DAY, now - 2 * DAY, now + 3 * DAY);
        let (board, target) = target_of(
            vec![
                with_dates("a", Some(one), None),
                with_dates("b", Some(two), None),
            ],
            &mut cx,
        );

        cx.update(|cx| {
            let shown = target.dates(cx);
            target.set_dates(
                TaskDates {
                    due: Some(due),
                    ..shown
                },
                cx,
            );
        });

        let dates: Vec<TaskDates> = board.read_with(&cx, |board, _| {
            ["a", "b"]
                .iter()
                .filter_map(|id| board.task(id).map(TaskDates::of))
                .collect()
        });
        assert_eq!(
            dates,
            [
                TaskDates {
                    start: Some(one),
                    due: Some(due)
                },
                TaskDates {
                    start: Some(two),
                    due: Some(due)
                },
            ]
        );
    }
}
