//! Archiving and deleting Tasks from their cards: the card folds away at once. An archive waits
//! for its Undo toast to close before ClickUp is asked (ADR 0011), and the Task comes back in
//! place when it is undone; a deletion is sent at once. A Task ClickUp refuses to remove comes
//! back with a notice.

use std::collections::BTreeSet;
use std::sync::Arc;

use clickup::Error;
use gpui_kit::{Context, Entity};

use super::{Board, BoardState};
use crate::features::board::columns::insert_in_order;
use crate::features::board::state::notice::Notice;
use crate::features::toasts::{RemovalEnded, TaskRemoval, Toasts};
use crate::services::RuntimeBridge;

/// How a Task leaves the board from its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// Out of the List until someone restores it in ClickUp.
    Archive,
    /// Into the trash of ClickUp, with its Subtasks.
    Delete,
}

impl Board {
    /// Archives the Task `task_id`: its card folds away at once, and an Undo toast shows,
    /// which asks ClickUp to archive it once it closes.
    pub fn archive_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        let Some(task) = self.take_off(task_id, cx) else {
            return;
        };
        let client = Arc::clone(&self.client);
        let removal = TaskRemoval::new(Removal::Archive, &self.list.id, task, client);
        self.toasts
            .update(cx, |toasts, cx| toasts.show_removal(removal, cx));
    }

    /// Deletes the Task `task_id`: its card folds away at once while ClickUp deletes it.
    pub fn delete_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.remove_task(task_id, Removal::Delete, cx);
    }

    /// Takes the Task `task_id` off the board, its card folding away, and returns it. The drawer
    /// closes on it. Nothing happens for a Task ClickUp has not created yet, nor for one the
    /// board does not have at the top level.
    fn take_off(&mut self, task_id: &str, cx: &mut Context<Self>) -> Option<clickup::Task> {
        if self.creations.is_pending(task_id) {
            return None;
        }
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return None;
        };
        let place = content.tasks.iter().position(|task| task.id == task_id)?;
        let task = content.tasks.remove(place);
        self.leave(vec![task.clone()], cx);
        if self.selection.task_id() == Some(task_id) {
            self.close_task(cx);
        }
        // A read of the board asked before ClickUp answers may still have the Task.
        self.refresh.move_started(task_id);
        cx.notify();
        Some(task)
    }

    /// Takes the Task `task_id` off the board and asks ClickUp for `removal` at once.
    fn remove_task(&mut self, task_id: &str, removal: Removal, cx: &mut Context<Self>) {
        let Some(task) = self.take_off(task_id, cx) else {
            return;
        };
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let removed_id = task_id.to_owned();
        let request = RuntimeBridge::load(
            async move {
                match removal {
                    Removal::Archive => client.archive_task(&removed_id).await,
                    Removal::Delete => client.delete_task(&removed_id).await,
                }
            },
            move |board: &mut Self, result, cx| {
                board.finish_removal(number, removal, task, result, cx);
            },
            cx,
        );
        self.requests.send(number, request);
    }

    /// Keeps the Task `task` off the board once ClickUp removed it, or brings it back to its
    /// place with a notice when ClickUp refused.
    fn finish_removal(
        &mut self,
        number: u64,
        removal: Removal,
        task: clickup::Task,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        self.refresh.move_settled(&task.id);
        let Err(error) = result else {
            return;
        };
        Self::take_in_failure(&error, cx);
        let task_name = task.name.clone();
        self.put_back(task, cx);
        let notice = Notice::TaskNotRemoved {
            task_name,
            removal,
            error,
        };
        self.show_notice(notice, cx);
    }

    /// Brings the Task `task`, taken off the board, back to its place: its card unfolds there.
    fn put_back(&mut self, task: clickup::Task, cx: &mut Context<Self>) {
        if let BoardState::Loaded(content) = self.content.get_mut()
            && content.task(&task.id).is_none()
        {
            self.departures
                .get_mut()
                .forget(&BTreeSet::from([task.id.clone()]));
            self.moves.land(&task.id);
            insert_in_order(content, task);
        }
        cx.notify();
    }

    /// Takes in that the removal of a Task of this List is over: reads of the board no longer
    /// need to keep it away, and it comes back when undone or refused.
    pub(super) fn take_in_removal_end(
        &mut self,
        _: Entity<Toasts>,
        ended: &RemovalEnded,
        cx: &mut Context<Self>,
    ) {
        if ended.list_id != self.list.id {
            return;
        }
        self.refresh.move_settled(&ended.task.id);
        if ended.restored {
            self.put_back(ended.task.clone(), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{Entity, TestAppContext};

    use super::super::tests::board_telling_refusals;
    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::refresh::Now;
    use crate::features::board::state::loaded_board;
    use crate::features::toasts::{newest_notice, newest_undo_toast, sent_removals};

    /// The board of one Status with the Tasks "a" and "b" to do, as ClickUp has it.
    fn a_and_b() -> BoardContent {
        BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 1.), task("b", "to do", 2.)],
        }
    }

    /// Closes the newest Undo toast of the app, as its close button does.
    fn close_undo_toast(cx: &mut TestAppContext) {
        let toasts = cx.update(Toasts::global);
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx));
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

    /// A board of one Status, with the Tasks "a" and "b" to do.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 1.), task("b", "to do", 2.)],
            },
        )
    }

    /// The ids of the Tasks of `board`, in board order.
    fn task_ids(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| match board.state() {
            BoardState::Loaded(content) => {
                content.tasks.iter().map(|task| task.id.clone()).collect()
            }
            _ => Vec::new(),
        })
    }

    #[test]
    fn an_archived_task_leaves_the_board_at_once() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.archive_task("a", cx));

        assert_eq!(task_ids(&board, &cx), ["b"]);
    }

    #[test]
    fn an_archive_is_not_sent_while_its_undo_toast_shows() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.archive_task("a", cx));

        assert!(cx.update(newest_undo_toast).is_some());
        assert!(cx.update(sent_removals).is_empty());
    }

    #[test]
    fn an_archive_is_sent_once_its_undo_toast_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.archive_task("a", cx));

        close_undo_toast(&mut cx);

        assert_eq!(cx.update(sent_removals), ["a"]);
    }

    #[test]
    fn an_undone_archive_brings_the_task_back_to_its_place() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.archive_task("a", cx));

        undo(&mut cx);

        assert_eq!(task_ids(&board, &cx), ["a", "b"]);
        let landed: Vec<String> = board.read_with(&cx, |board, _| {
            board
                .landings()
                .iter()
                .map(|landing| landing.task_id.clone())
                .collect()
        });
        assert_eq!(landed, ["a"]);
    }

    #[test]
    fn an_archive_clickup_refuses_brings_the_task_back_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.archive_task("a", cx));
        close_undo_toast(&mut cx);

        let toasts = cx.update(Toasts::global);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_removal("a", Err(Error::Unauthorized), cx);
        });

        assert_eq!(task_ids(&board, &cx), ["a", "b"]);
        let noticed = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(
                    notice,
                    Some(Notice::TaskNotRemoved {
                        removal: Removal::Archive,
                        ..
                    })
                )
            })
        });
        assert!(noticed);
    }

    #[test]
    fn a_refresh_keeps_a_task_waiting_to_be_archived_off_the_board() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.archive_task("a", cx));

        read_whole_board(&board, a_and_b(), &mut cx);

        assert_eq!(task_ids(&board, &cx), ["b"]);
    }

    #[test]
    fn a_new_board_of_the_list_keeps_a_task_waiting_to_be_archived_off() {
        let mut cx = TestAppContext::single();
        let first = board(&mut cx);
        first.update(&mut cx, |board, cx| board.archive_task("a", cx));
        drop(first);

        let (reopened, _) = board_telling_refusals(&mut cx);
        reopened.update(&mut cx, |board, cx| {
            board.finish_board(1, Ok(a_and_b()), cx)
        });

        assert_eq!(task_ids(&reopened, &cx), ["b"]);
    }

    #[test]
    fn a_refresh_of_a_new_board_keeps_a_task_waiting_to_be_archived_off() {
        let mut cx = TestAppContext::single();
        let first = board(&mut cx);
        first.update(&mut cx, |board, cx| board.archive_task("a", cx));
        drop(first);
        let reopened = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("b", "to do", 2.)],
            },
        );

        read_whole_board(&reopened, a_and_b(), &mut cx);

        assert_eq!(task_ids(&reopened, &cx), ["b"]);
    }

    #[test]
    fn an_archive_undone_once_its_board_is_gone_shows_on_the_list_opened_again() {
        let mut cx = TestAppContext::single();
        let first = board(&mut cx);
        first.update(&mut cx, |board, cx| board.archive_task("a", cx));
        drop(first);
        cx.run_until_parked();

        undo(&mut cx);
        let (reopened, _) = board_telling_refusals(&mut cx);
        reopened.update(&mut cx, |board, cx| {
            board.finish_board(1, Ok(a_and_b()), cx)
        });

        assert!(cx.update(sent_removals).is_empty());
        assert_eq!(task_ids(&reopened, &cx), ["a", "b"]);
    }

    #[test]
    fn a_deleted_task_folds_away_on_its_card() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.delete_task("a", cx));

        let leaving: Vec<String> = board.read_with(&cx, |board, _| {
            board
                .departures()
                .iter()
                .map(|task| task.id.clone())
                .collect()
        });
        assert_eq!(leaving, ["a"]);
    }

    #[test]
    fn removing_the_open_task_closes_the_drawer() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.select_task("a", cx));

        board.update(&mut cx, |board, cx| board.delete_task("a", cx));

        let selected = board.read_with(&cx, |board, _| board.selected_task_id().is_some());
        assert!(!selected);
    }

    #[test]
    fn a_task_clickup_refuses_to_remove_comes_back_to_its_place_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_task("a", cx));

        board.update(&mut cx, |board, cx| {
            let removed = task("a", "to do", 1.);
            board.finish_removal(1, Removal::Delete, removed, Err(Error::Unauthorized), cx);
        });

        assert_eq!(task_ids(&board, &cx), ["a", "b"]);
        let noticed = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(
                    notice,
                    Some(Notice::TaskNotRemoved {
                        removal: Removal::Delete,
                        ..
                    })
                )
            })
        });
        assert!(noticed);
    }

    #[test]
    fn a_notice_stays_once_its_board_is_dropped() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.delete_task("a", cx);
            let removed = task("a", "to do", 1.);
            board.finish_removal(1, Removal::Delete, removed, Err(Error::Unauthorized), cx);
        });

        drop(board);
        cx.run_until_parked();

        let noticed = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::TaskNotRemoved { .. }))
            })
        });
        assert!(noticed);
    }
}
