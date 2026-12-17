//! What the chips of a Task change: a Task of the board, whose changes go to ClickUp at once, or
//! the Task being filled in before it is created.

use clickup::{Priority, User};
use gpui_kit::{App, Context, Entity, Subscription};

use crate::features::board::state::Board;
use crate::features::board::task_draft::TaskDraft;
use crate::features::board::task_edit::TaskDates;

#[derive(Clone)]
pub enum EditTarget {
    Task {
        board: Entity<Board>,
        task_id: String,
    },
    Draft(Entity<TaskDraft>),
}

impl EditTarget {
    /// The Task `task_id` of `board`.
    pub fn task(board: &Entity<Board>, task_id: &str) -> Self {
        Self::Task {
            board: board.clone(),
            task_id: task_id.to_owned(),
        }
    }

    pub fn change_status(&self, status: &str, cx: &mut App) {
        match self {
            Self::Task { board, task_id } => {
                board.update(cx, |board, cx| board.change_status(task_id, status, cx));
            }
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_status(status, cx)),
        }
    }

    pub fn set_priority(&self, priority: Option<Priority>, cx: &mut App) {
        match self {
            Self::Task { board, task_id } => {
                board.update(cx, |board, cx| board.set_priority(task_id, priority, cx));
            }
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_priority(priority, cx)),
        }
    }

    pub fn set_dates(&self, dates: TaskDates, cx: &mut App) {
        match self {
            Self::Task { board, task_id } => {
                board.update(cx, |board, cx| board.set_dates(task_id, dates, cx));
            }
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.set_dates(dates, cx)),
        }
    }

    /// Assigns the Task to `user`, or unassigns them when it was.
    pub fn toggle_assignee(&self, user: &User, cx: &mut App) {
        match self {
            Self::Task { board, task_id } => {
                board.update(cx, |board, cx| board.toggle_assignee(task_id, user, cx));
            }
            Self::Draft(draft) => draft.update(cx, |draft, cx| draft.toggle_assignee(user, cx)),
        }
    }

    /// The priority of the Task as it stands.
    pub fn priority(&self, cx: &App) -> Option<Priority> {
        match self {
            Self::Task { board, task_id } => board.read(cx).task(task_id)?.priority,
            Self::Draft(draft) => draft.read(cx).task().priority,
        }
    }

    /// The assignees of the Task as they stand.
    pub fn assignees<'a>(&self, cx: &'a App) -> &'a [User] {
        match self {
            Self::Task { board, task_id } => board
                .read(cx)
                .task(task_id)
                .map_or(&[], |task| task.assignees.as_slice()),
            Self::Draft(draft) => &draft.read(cx).task().assignees,
        }
    }

    /// The dates of the Task as they stand.
    pub fn dates(&self, cx: &App) -> TaskDates {
        match self {
            Self::Task { board, task_id } => board
                .read(cx)
                .task(task_id)
                .map(TaskDates::of)
                .unwrap_or_default(),
            Self::Draft(draft) => TaskDates::of(draft.read(cx).task()),
        }
    }

    /// Draws `view` again whenever the Task may have changed.
    pub fn observe<V: 'static>(&self, cx: &mut Context<V>) -> Subscription {
        match self {
            Self::Task { board, .. } => cx.observe(board, |_, _, cx| cx.notify()),
            Self::Draft(draft) => cx.observe(draft, |_, _, cx| cx.notify()),
        }
    }
}
