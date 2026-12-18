//! Archiving and deleting Tasks from their cards: the card folds away at once while ClickUp is
//! asked, and the Task comes back with a notice when ClickUp refuses.

use std::collections::BTreeSet;
use std::sync::Arc;

use clickup::Error;
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::columns::insert_in_order;
use crate::features::board::state::notice::Notice;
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
    /// Archives the Task `task_id`: its card folds away at once while ClickUp archives it.
    pub fn archive_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.remove_task(task_id, Removal::Archive, cx);
    }

    /// Deletes the Task `task_id`: its card folds away at once while ClickUp deletes it.
    pub fn delete_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.remove_task(task_id, Removal::Delete, cx);
    }

    /// Takes the Task `task_id` off the board, its card folding away, and asks ClickUp for
    /// `removal`. The drawer closes on it. Nothing happens for a Task ClickUp has not created
    /// yet, nor for one the board does not have at the top level.
    fn remove_task(&mut self, task_id: &str, removal: Removal, cx: &mut Context<Self>) {
        if self.creations.is_pending(task_id) {
            return;
        }
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return;
        };
        let Some(place) = content.tasks.iter().position(|task| task.id == task_id) else {
            return;
        };
        let task = content.tasks.remove(place);
        self.leave(vec![task.clone()], cx);
        if self.selection.task_id() == Some(task_id) {
            self.close_task(cx);
        }
        // A read of the board asked before ClickUp answers may still have the Task.
        self.refresh.move_started(task_id);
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
        cx.notify();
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
        if let BoardState::Loaded(content) = self.content.get_mut()
            && content.task(&task.id).is_none()
        {
            self.departures
                .get_mut()
                .forget(&BTreeSet::from([task.id.clone()]));
            self.moves.land(&task.id);
            insert_in_order(content, task);
        }
        let notice = Notice::TaskNotRemoved {
            task_name,
            removal,
            error,
        };
        self.show_notice(notice, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;
    use crate::features::toasts::newest_notice;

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
