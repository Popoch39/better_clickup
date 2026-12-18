//! How the Board reads the Status history of the selected Task: once it opens, and again once
//! its Status changed, here or in ClickUp.

use std::sync::Arc;

use clickup::{Error, StatusVisit};
use gpui_kit::Context;

use super::Board;
use crate::features::board::state::Refreshed;
use crate::services::RuntimeBridge;

impl Board {
    /// The Status history of the Task `task_id`, oldest first, once it is read: that of the
    /// selected Task, or of the last one while the drawer or the sheet leaves.
    pub fn status_history(&self, task_id: &str) -> Option<&[StatusVisit]> {
        self.status_history.of(task_id)
    }

    /// Reads the Status history of the selected Task, unless the one read is that of the Status
    /// it is at or a read is in flight.
    pub(super) fn read_status_history(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.selected_task() else {
            return;
        };
        if !self.status_history.needs_read(&task.id, &task.status) {
            return;
        }
        let (task_id, status) = (task.id.clone(), task.status.clone());
        let client = Arc::clone(&self.client);
        let (read_task_id, answer_task_id) = (task_id.clone(), task_id.clone());
        let read = RuntimeBridge::load(
            async move { client.status_history(&read_task_id).await },
            move |board: &mut Self, result, cx| {
                board.finish_status_history(&answer_task_id, result, cx);
            },
            cx,
        );
        self.status_history.start(&task_id, &status, read);
    }

    /// Takes in the Status history of the Task `task_id`. One ClickUp does not give reads as
    /// empty, so that the activity shows without it.
    fn finish_status_history(
        &mut self,
        task_id: &str,
        result: Result<Vec<StatusVisit>, Error>,
        cx: &mut Context<Self>,
    ) {
        let visits = result.unwrap_or_else(|error| {
            Self::take_in_failure(&error, cx);
            Vec::new()
        });
        if self.status_history.finish(task_id, visits) {
            cx.emit(Refreshed {
                drawer: true,
                ..Refreshed::default()
            });
        }
    }
}

#[cfg(test)]
impl Board {
    /// Takes in `visits` as the Status history of the Task `task_id`, for the tests of the
    /// views.
    pub(crate) fn answer_status_history(
        &mut self,
        task_id: &str,
        visits: Vec<StatusVisit>,
        cx: &mut Context<Self>,
    ) {
        self.finish_status_history(task_id, Ok(visits), cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::BoardContent;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    fn visit(status: &str) -> StatusVisit {
        StatusVisit {
            status: status.to_owned(),
            color: None,
            since: SystemTime::UNIX_EPOCH + Duration::from_secs(60),
        }
    }

    #[test]
    fn the_history_of_the_task_opened_shows_once_read() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(&mut cx, content);

        board.update(&mut cx, |board, cx| {
            board.select_task("a", cx);
            board.answer_status_history("a", vec![visit("to do")], cx);
        });

        let shown = board.read_with(&cx, |board, _| board.status_history("a").map(<[_]>::to_vec));
        assert_eq!(shown, Some(vec![visit("to do")]));
    }

    #[test]
    fn a_history_clickup_does_not_give_reads_as_empty() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(&mut cx, content);

        board.update(&mut cx, |board, cx| {
            board.select_task("a", cx);
            let refusal = Error::Api {
                status: 400,
                message: Some("Time in Status ClickApp is not enabled".to_owned()),
                code: None,
            };
            board.finish_status_history("a", Err(refusal), cx);
        });

        let shown = board.read_with(&cx, |board, _| board.status_history("a").map(<[_]>::to_vec));
        assert_eq!(shown, Some(Vec::new()));
    }
}
