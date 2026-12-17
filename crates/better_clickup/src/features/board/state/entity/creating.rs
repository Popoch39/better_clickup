//! Creating Tasks from the board: the field that takes the name of a new Task, open at one
//! Status at a time, and the Task it creates, which shows at once, is sent to ClickUp, and leaves
//! with a notice when ClickUp refuses it.

use std::sync::Arc;

use clickup::Error;
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::state::notice::Notice;
use crate::features::board::task_create::TaskCreation;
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

    /// Opens the field for a new Task at the first Status of the List, once the board has
    /// loaded.
    pub fn open_first_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(status) = self.statuses().first().map(|status| status.name.clone()) {
            self.open_draft(&status, cx);
        }
    }

    /// Closes the field for a new Task.
    pub fn close_draft(&mut self, cx: &mut Context<Self>) {
        if self.creations.close_draft() {
            cx.notify();
        }
    }

    /// Creates a Task named `name` at the Status of the open field: it shows at once at the end
    /// of its column while ClickUp creates it. Returns whether it was created: not for a blank
    /// name, while no field is open, or before the board has loaded.
    pub fn create_task(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let Some(status) = self.creations.draft().map(str::to_owned) else {
            return false;
        };
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return false;
        };
        let local_id = self.creations.start();
        let Some(creation) = TaskCreation::apply(content, local_id.clone(), name, &status) else {
            self.creations.answered(&local_id);
            return false;
        };
        self.moves.land(&local_id);
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        let (name, status) = (creation.name.clone(), creation.status.clone());
        let request = RuntimeBridge::load(
            async move { client.create_task(&list_id, &name, &status).await },
            move |board: &mut Self, result, cx| board.finish_create(number, &creation, result, cx),
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
        true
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
mod tests {
    use clickup::{BoardContent, Task};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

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

    /// Opens the field at "done" and creates "Write the notes" there; returns its local id.
    fn create_at_done(board: &Entity<Board>, cx: &mut TestAppContext) -> String {
        board.update(cx, |board, cx| {
            board.open_draft("done", cx);
            assert!(board.create_task("Write the notes", cx));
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
            status: "done".to_owned(),
        };
        board.update(cx, |board, cx| {
            board.finish_create(1, &creation, result, cx)
        });
    }

    #[test]
    fn the_new_task_shows_at_once_at_the_status_of_the_open_field() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let local_id = create_at_done(&board, &mut cx);

        let shown = tasks(&board, &cx).last().cloned();
        assert_eq!(shown, Some((local_id, "done".to_owned())));
    }

    #[test]
    fn nothing_is_created_while_no_field_is_open() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let created = board.update(&mut cx, |board, cx| {
            board.create_task("Write the notes", cx)
        });

        assert!(!created);
        assert_eq!(tasks(&board, &cx).len(), 1);
    }

    #[test]
    fn the_first_field_opens_at_the_first_status() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.open_first_draft(cx));

        let draft = board.read_with(&cx, |board, _| board.draft_status().map(str::to_owned));
        assert_eq!(draft.as_deref(), Some("to do"));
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
