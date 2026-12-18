//! The Undo toasts of the moves of Tasks to another Status: dragging a card to another column,
//! choosing a Status in a menu or checking a Task done. The move reaches ClickUp at once, and its
//! Undo toast moves the Task back; a newer change of its Status closes that toast.

use std::sync::Arc;

use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::toasts::{StatusChange, StatusMove};

impl Board {
    /// Moves the Task `task_id` to the Status `status` as the user asked, and shows the Undo
    /// toast of the move.
    pub(super) fn move_with_undo(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        let Some(task_move) = self.move_task(task_id, status, None, cx) else {
            return;
        };
        let moved = StatusMove {
            task_id: &task_move.task_id,
            task_name: &task_move.task_name,
            before: &task_move.from,
            after: &task_move.to,
        };
        let change = StatusChange::new(&self.list.id, moved, Arc::clone(&self.client));
        self.toasts
            .update(cx, |toasts, cx| toasts.show_status_change(change, cx));
        self.close_overtaken_undo_toasts(cx);
    }

    /// Moves the Task `task_id` back to the Status `status`, as undoing its move does, with no
    /// Undo toast of its own. Returns whether it moved: not while the board has no such Task
    /// loaded, nor when the Task is at `status` already.
    pub fn restore_status(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) -> bool {
        let moved = self.move_task(task_id, status, None, cx).is_some();
        if moved {
            cx.notify();
        }
        moved
    }

    /// Closes the Undo toasts of the moves of this List whose Task is no longer at the Status
    /// the move set, and of the bulk changes none of whose Tasks still holds what it set:
    /// undoing them would overwrite a newer change.
    pub(super) fn close_overtaken_undo_toasts(&self, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.content.get() else {
            return;
        };
        let status_of = |task_id: &str| content.task(task_id).map(|task| task.status.as_str());
        let task_of = |task_id: &str| content.task(task_id);
        self.toasts.update(cx, |toasts, cx| {
            toasts.close_overtaken_moves(&self.list.id, status_of, cx);
            toasts.close_overtaken_bulk_changes(&self.list.id, task_of, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use clickup::{BoardContent, Client, StatusKind};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status_of_kind, task};
    use crate::features::board::refresh::Now;
    use crate::features::board::state::loaded_board;
    use crate::features::toasts::{
        StatusChange, StatusMove, Toasts, newest_undo_toast, sent_status_restores,
    };

    /// A board of the Statuses "to do" and "done", with the Task "a" at `status`.
    fn content(status: &str) -> BoardContent {
        BoardContent {
            statuses: vec![
                status_of_kind("to do", StatusKind::Open),
                status_of_kind("done", StatusKind::Done),
            ],
            tasks: vec![task("a", status, 1.)],
        }
    }

    fn status_of_a(board: &Entity<Board>, cx: &TestAppContext) -> Option<String> {
        board.read_with(cx, |board, _| {
            board.task("a").map(|task| task.status.clone())
        })
    }

    fn undo_shows(cx: &mut TestAppContext) -> bool {
        cx.update(newest_undo_toast).is_some()
    }

    /// Undoes the newest Undo toast of the app, as its Undo button does.
    fn undo(cx: &mut TestAppContext) {
        let toasts = cx.update(Toasts::global);
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts.update(cx, |toasts, cx| toasts.undo(id, cx));
    }

    /// Answers a read of the whole board of `board` asked now with `fresh`, as a Refresh does.
    fn read_whole_board(board: &Entity<Board>, fresh: BoardContent, cx: &mut TestAppContext) {
        board.update(cx, |board, cx| {
            let whole = board.refresh.read_board(Now::current());
            board.finish_board(whole.number, Ok(fresh), cx);
        });
    }

    /// Shows the Undo toast of a move of the Task "a" of the List 900 to "done", sent and settled
    /// a while ago.
    fn show_settled_move(cx: &mut TestAppContext) {
        let client = Client::with_personal_api_token("pk_test", Some("http://127.0.0.1:9"))
            .expect("the client builds");
        let moved = StatusMove {
            task_id: "a",
            task_name: "Task a",
            before: "to do",
            after: "done",
        };
        let change = StatusChange::new("900", moved, Arc::new(client));
        let toasts = cx.update(Toasts::global);
        toasts.update(cx, |toasts, cx| toasts.show_status_change(change, cx));
    }

    #[test]
    fn dropping_a_card_on_another_column_shows_an_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));

        board.update(&mut cx, |board, cx| board.drop_task("a", "done", cx));

        assert!(undo_shows(&mut cx));
    }

    #[test]
    fn choosing_a_status_shows_an_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));

        board.update(&mut cx, |board, cx| board.change_status("a", "done", cx));

        assert!(undo_shows(&mut cx));
    }

    #[test]
    fn checking_a_task_done_shows_an_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));

        board.update(&mut cx, |board, cx| board.toggle_done("a", cx));

        assert!(undo_shows(&mut cx));
    }

    #[test]
    fn a_drop_on_the_same_column_shows_no_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));

        board.update(&mut cx, |board, cx| board.drop_task("a", "to do", cx));

        assert!(!undo_shows(&mut cx));
    }

    #[test]
    fn an_undone_move_puts_the_task_back_at_its_previous_status() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));
        board.update(&mut cx, |board, cx| board.change_status("a", "done", cx));

        undo(&mut cx);

        assert_eq!(status_of_a(&board, &cx).as_deref(), Some("to do"));
        // The board sent it, as it sends any move.
        assert!(cx.update(sent_status_restores).is_empty());
        assert!(!undo_shows(&mut cx));
    }

    #[test]
    fn a_move_undone_once_its_board_is_gone_sends_the_previous_status() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));
        board.update(&mut cx, |board, cx| board.change_status("a", "done", cx));
        drop(board);
        cx.run_until_parked();

        undo(&mut cx);

        let sent = cx.update(sent_status_restores);
        assert_eq!(sent, [("a".to_owned(), "to do".to_owned())]);
    }

    #[test]
    fn a_later_move_of_the_task_closes_the_older_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("to do"));
        board.update(&mut cx, |board, cx| board.change_status("a", "done", cx));
        let first = cx.update(newest_undo_toast);

        board.update(&mut cx, |board, cx| board.change_status("a", "to do", cx));

        let shown: Vec<_> = cx.update(|cx| {
            Toasts::global(cx)
                .read(cx)
                .toasts()
                .iter()
                .map(|toast| toast.id())
                .collect()
        });
        assert_eq!(shown.len(), 1);
        assert_ne!(shown.first().copied(), first);
    }

    #[test]
    fn a_remote_change_of_the_status_closes_the_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("done"));
        show_settled_move(&mut cx);

        read_whole_board(&board, content("to do"), &mut cx);

        assert!(!undo_shows(&mut cx));
    }

    #[test]
    fn a_refresh_that_keeps_the_status_keeps_the_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(&mut cx, content("done"));
        show_settled_move(&mut cx);

        read_whole_board(&board, content("done"), &mut cx);

        assert!(undo_shows(&mut cx));
    }
}
