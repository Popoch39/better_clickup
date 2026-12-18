//! Creating Tasks from the board: the field that takes the name of a new Task, open at one
//! Status at a time, and the Task it creates, which shows at once, is sent to ClickUp, and leaves
//! with a notice when ClickUp refuses it.

use std::sync::Arc;

use clickup::Error;
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::state::notice::Notice;
use crate::features::board::task_create::{SubtaskCreation, TaskCreation};
use crate::features::board::task_edit::is_assigned;
use crate::services::RuntimeBridge;

impl Board {
    /// The Status whose field for a new Task is open, if one is.
    pub fn draft_status(&self) -> Option<&str> {
        self.creations.draft()
    }

    /// Opens the field for a new Task at the Status `status`, in place of one open elsewhere.
    pub fn open_draft(&mut self, status: &str, cx: &mut Context<Self>) {
        if self.creations.open_draft(status) {
            cx.notify();
        }
    }

    /// Closes the field for a new Task.
    pub fn close_draft(&mut self, cx: &mut Context<Self>) {
        if self.creations.close_draft() {
            cx.notify();
        }
    }

    /// Creates `task`, as the user filled it in: it shows at once at the end of the column of
    /// its Status while ClickUp creates it. Returns whether it was created: not for a blank
    /// name, at a Status the List does not have, or before the board has loaded. Under a Filter,
    /// the Task shows until the Filter next changes, and while Assigned to me is on, it is
    /// assigned to the Authorized User.
    pub fn create_task(&mut self, mut task: clickup::Task, cx: &mut Context<Self>) -> bool {
        let filtered = self.task_filter(cx).is_active();
        if self.filter.read(cx).assigned_to_me() && !is_assigned(&task, &self.authorized_user.id) {
            task.assignees.push(self.authorized_user.clone());
        }
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return false;
        };
        let local_id = self.creations.start();
        let Some(creation) = TaskCreation::apply(content, local_id.clone(), task) else {
            self.creations.answered(&local_id);
            return false;
        };
        if filtered {
            self.filter.update(cx, |filter, _| filter.exempt(&local_id));
        }
        self.moves.land(&local_id);
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        let new_task = creation.request.clone();
        let request = RuntimeBridge::load(
            async move { client.create_task(&list_id, &new_task).await },
            move |board: &mut Self, result, cx| board.finish_create(number, &creation, result, cx),
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
        true
    }

    /// Creates a Subtask named `name` under the Task `parent_id`: it shows at once, last of the
    /// Subtasks on the card of its parent, while ClickUp creates it. Returns whether it was
    /// created: not for a blank name, under a Task ClickUp has not created yet or the board does
    /// not have at the top level, or before the board has loaded.
    pub fn create_subtask(&mut self, parent_id: &str, name: &str, cx: &mut Context<Self>) -> bool {
        if self.creations.is_pending(parent_id) {
            return false;
        }
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return false;
        };
        let local_id = self.creations.start();
        let Some(creation) = SubtaskCreation::apply(content, local_id.clone(), parent_id, name)
        else {
            self.creations.answered(&local_id);
            return false;
        };
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        let new_task = creation.request.clone();
        let request = RuntimeBridge::load(
            async move { client.create_task(&list_id, &new_task).await },
            move |board: &mut Self, result, cx| {
                board.finish_subtask(number, &creation, result, cx);
            },
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
        true
    }

    /// Settles the Subtask shown on the one ClickUp created, or takes it away with a notice when
    /// ClickUp refused it.
    fn finish_subtask(
        &mut self,
        number: u64,
        creation: &SubtaskCreation,
        result: Result<clickup::Task, Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        self.creations.answered(&creation.local_id);
        if self.selection.task_id() == Some(creation.local_id.as_str()) {
            self.close_task(cx);
        }
        let content = match self.content.get_mut() {
            BoardState::Loaded(content) => Some(content),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
        match result {
            Ok(created) => {
                if let Some(content) = content {
                    creation.settle(content, created);
                }
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                if let Some(content) = content {
                    creation.refuse(content);
                }
                let task_name = creation.name.clone();
                self.show_notice(Notice::TaskNotCreated { task_name, error }, cx);
            }
        }
        cx.notify();
    }

    /// Settles the Task shown on the one ClickUp created, or takes it away with a notice when
    /// ClickUp refused it.
    fn finish_create(
        &mut self,
        number: u64,
        creation: &TaskCreation,
        result: Result<clickup::Task, Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        self.creations.answered(&creation.local_id);
        if self.selection.task_id() == Some(creation.local_id.as_str()) {
            self.close_task(cx);
        }
        // A Task the Filter kept while it was created stays kept under the id ClickUp gave it.
        let created_id = result.as_ref().ok().map(|created| created.id.as_str());
        self.filter.update(cx, |filter, _| {
            filter.follow_creation(&creation.local_id, created_id);
        });
        let content = match self.content.get_mut() {
            BoardState::Loaded(content) => Some(content),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
        match result {
            Ok(created) => {
                if let Some(content) = content {
                    creation.settle(content, created);
                }
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                if let Some(content) = content {
                    creation.refuse(content);
                }
                let task_name = creation.name.clone();
                self.show_notice(Notice::TaskNotCreated { task_name, error }, cx);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
impl Board {
    /// Settles the Task created under `local_id` on `created`, as ClickUp answers once it
    /// created it.
    pub(crate) fn answer_creation(
        &mut self,
        local_id: &str,
        created: clickup::Task,
        cx: &mut Context<Self>,
    ) {
        let creation = TaskCreation {
            local_id: local_id.to_owned(),
            name: created.name.clone(),
            request: clickup::NewTask::default(),
        };
        // No request is numbered 0: the one in flight is left to be refused.
        self.finish_create(0, &creation, Ok(created), cx);
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Task};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;
    use crate::features::board::task_create::blank_task;

    /// A board of a "to do" and a "done" Status, with the Task "a" to do.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do"), status("done")],
                tasks: vec![task("a", "to do", 1.)],
            },
        )
    }

    /// The ids and Statuses of the Tasks of `board`, in board order.
    fn tasks(board: &Entity<Board>, cx: &TestAppContext) -> Vec<(String, String)> {
        board.read_with(cx, |board, _| match board.state() {
            BoardState::Loaded(content) => content
                .tasks
                .iter()
                .map(|task| (task.id.clone(), task.status.clone()))
                .collect(),
            _ => Vec::new(),
        })
    }

    /// Creates "Write the notes" at "done"; returns its local id.
    fn create_at_done(board: &Entity<Board>, cx: &mut TestAppContext) -> String {
        board.update(cx, |board, cx| {
            assert!(board.create_task(blank_task("Write the notes", "done"), cx));
        });
        tasks(board, cx)
            .last()
            .map(|(id, _)| id.clone())
            .unwrap_or_default()
    }

    /// Answers the creation of the Task `local_id`, numbered 1, with `result`.
    fn answer(
        board: &Entity<Board>,
        local_id: &str,
        result: Result<Task, Error>,
        cx: &mut TestAppContext,
    ) {
        let creation = TaskCreation {
            local_id: local_id.to_owned(),
            name: "Write the notes".to_owned(),
            request: clickup::NewTask::default(),
        };
        board.update(cx, |board, cx| {
            board.finish_create(1, &creation, result, cx)
        });
    }

    #[test]
    fn the_new_task_shows_at_once_at_its_status() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let local_id = create_at_done(&board, &mut cx);

        let shown = tasks(&board, &cx).last().cloned();
        assert_eq!(shown, Some((local_id, "done".to_owned())));
    }

    #[test]
    fn nothing_is_created_at_a_status_the_list_does_not_have() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let created = board.update(&mut cx, |board, cx| {
            board.create_task(blank_task("Write the notes", "in review"), cx)
        });

        assert!(!created);
    }

    #[test]
    fn a_task_waiting_for_clickup_does_not_open() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let local_id = create_at_done(&board, &mut cx);

        board.update(&mut cx, |board, cx| board.select_task(&local_id, cx));

        let selected = board.read_with(&cx, |board, _| board.selected_task_id().is_some());
        assert!(!selected);
    }

    #[test]
    fn the_new_task_takes_the_id_clickup_gives_it() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let local_id = create_at_done(&board, &mut cx);

        answer(&board, &local_id, Ok(task("x", "done", 9.)), &mut cx);

        let ids: Vec<String> = tasks(&board, &cx).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["a", "x"]);
    }

    /// The ids of the Subtasks of the Task "a" of `board`.
    fn subtasks_of_a(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            board
                .task("a")
                .map(|task| {
                    task.subtask_list
                        .iter()
                        .map(|subtask| subtask.task.id.clone())
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    #[test]
    fn a_new_subtask_shows_at_once_under_its_parent() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let created = board.update(&mut cx, |board, cx| {
            board.create_subtask("a", "Write the notes", cx)
        });

        assert!(created);
        assert_eq!(subtasks_of_a(&board, &cx).len(), 1);
    }

    #[test]
    fn a_subtask_clickup_refuses_leaves_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.create_subtask("a", "Write the notes", cx);
        });
        let local_id = subtasks_of_a(&board, &cx).pop().unwrap_or_default();
        let creation = SubtaskCreation {
            local_id,
            parent_id: "a".to_owned(),
            name: "Write the notes".to_owned(),
            request: clickup::NewTask::default(),
        };

        board.update(&mut cx, |board, cx| {
            board.finish_subtask(1, &creation, Err(Error::Unauthorized), cx);
        });

        assert!(subtasks_of_a(&board, &cx).is_empty());
        let noticed = board.read_with(&cx, |board, _| {
            matches!(
                board.notice().map(|shown| &shown.notice),
                Some(Notice::TaskNotCreated { .. })
            )
        });
        assert!(noticed);
    }

    #[test]
    fn a_task_clickup_refuses_leaves_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let local_id = create_at_done(&board, &mut cx);

        answer(&board, &local_id, Err(Error::Unauthorized), &mut cx);

        assert_eq!(tasks(&board, &cx).len(), 1);
        let noticed = board.read_with(&cx, |board, _| {
            matches!(
                board.notice().map(|shown| &shown.notice),
                Some(Notice::TaskNotCreated { .. })
            )
        });
        assert!(noticed);
    }
}
