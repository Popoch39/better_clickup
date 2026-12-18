//! The changes the bulk bar makes to the checked Tasks at once: their Status, assignees, dates,
//! priority or tags. The change reaches ClickUp at once, under one Undo toast that sets each Task
//! back to its own previous value; ClickUp's refusals, of the change or of its undo, are told
//! together with how many Tasks failed.

use std::sync::Arc;

use clickup::Error;
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::toasts::{BulkChange, BulkChangeKind, BulkEdit, BulkValue, TallyId};

impl Board {
    /// Sets each value of `changes` on its Task, as the bulk bar does to the checked Tasks, and
    /// shows one Undo toast telling `kind` for the Tasks that changed. A Task that already holds
    /// its value is left as it is.
    pub fn change_tasks(
        &mut self,
        kind: BulkChangeKind,
        changes: Vec<(String, BulkValue)>,
        cx: &mut Context<Self>,
    ) {
        let tally = self.tallies.start(false);
        let edits: Vec<BulkEdit> = changes
            .into_iter()
            .filter_map(|(task_id, value)| self.set_value(&task_id, value, tally, cx))
            .collect();
        self.tallies.forget_unsent(tally);
        if edits.is_empty() {
            return;
        }
        let change = BulkChange::new(&self.list.id, kind, edits, Arc::clone(&self.client));
        self.toasts
            .update(cx, |toasts, cx| toasts.show_bulk_change(change, cx));
        self.close_overtaken_undo_toasts(cx);
        cx.notify();
    }

    /// Sets each Task of `edits` back to its previous value, as undoing its bulk change does,
    /// with no Undo toast of its own. A Task changed again since, or no longer on the board, is
    /// left as it is. Returns whether the board could: not while it is not loaded.
    pub fn restore_bulk_change(&mut self, edits: &[BulkEdit], cx: &mut Context<Self>) -> bool {
        if !matches!(self.content.get(), BoardState::Loaded(_)) {
            return false;
        }
        let tally = self.tallies.start(true);
        for edit in edits {
            let holds = self
                .task(edit.task_id())
                .is_some_and(|task| edit.after().holds(task));
            if holds {
                self.set_value(edit.task_id(), edit.before().clone(), tally, cx);
            }
        }
        self.tallies.forget_unsent(tally);
        cx.notify();
        true
    }

    /// Sets `value` on the Task `task_id` at once and asks ClickUp to set it too, counting the
    /// request in `tally`. Returns what changed, with the value it had: none when the Task
    /// already holds `value`, or is not on the board.
    fn set_value(
        &mut self,
        task_id: &str,
        value: BulkValue,
        tally: TallyId,
        cx: &mut Context<Self>,
    ) -> Option<BulkEdit> {
        let before = match &value {
            BulkValue::Status(status) => {
                let task_move = self.move_task(task_id, status, Some(tally), cx)?;
                BulkValue::Status(task_move.from)
            }
            BulkValue::Field(change) => {
                let edit = self.send_edit(task_id, change.clone(), Some(tally), cx)?;
                BulkValue::Field(edit.undoing()?)
            }
        };
        Some(BulkEdit::new(task_id, before, value))
    }

    /// Takes in ClickUp's answer to a request counted in `tally`, if any: an error toast tells
    /// how many Tasks ClickUp refused once it has answered them all.
    pub(super) fn tally_answer(
        &mut self,
        tally: Option<TallyId>,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let notice = tally.and_then(|tally| self.tallies.answered(tally, result));
        if let Some(notice) = notice {
            self.show_notice(notice, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use clickup::{BoardContent, Priority, StatusKind};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::Notice;
    use crate::features::board::TaskChange;
    use crate::features::board::fixtures::{status_of_kind, task, user};
    use crate::features::board::state::loaded_board;
    use crate::features::board::task_detail::EditTarget;
    use crate::features::toasts::{Toasts, newest_notice, newest_undo_toast, sent_bulk_restores};

    /// A board of the Statuses "to do", "doing" and "done", with the Tasks "a", at High
    /// priority in "to do", and "b", at no priority in "doing".
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        let mut a = task("a", "to do", 1.);
        a.priority = Some(Priority::High);
        let b = task("b", "doing", 2.);
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![
                    status_of_kind("to do", StatusKind::Open),
                    status_of_kind("doing", StatusKind::Custom),
                    status_of_kind("done", StatusKind::Done),
                ],
                tasks: vec![a, b],
            },
        )
    }

    /// The Tasks "a" and "b" of `board`, as the bulk bar changes them.
    fn checked(board: &Entity<Board>) -> EditTarget {
        EditTarget::tasks(board, Rc::from(["a".to_owned(), "b".to_owned()]))
    }

    fn priorities(board: &Entity<Board>, cx: &TestAppContext) -> Vec<Option<Priority>> {
        board.read_with(cx, |board, _| {
            ["a", "b"]
                .iter()
                .map(|id| board.task(id).and_then(|task| task.priority))
                .collect()
        })
    }

    fn statuses(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            ["a", "b"]
                .iter()
                .filter_map(|id| board.task(id).map(|task| task.status.clone()))
                .collect()
        })
    }

    fn undo_toasts(cx: &mut TestAppContext) -> usize {
        cx.update(|cx| {
            let toasts = Toasts::global(cx);
            let toasts = toasts.read(cx);
            toasts.toasts().len()
        })
    }

    /// Undoes the newest Undo toast of the app, as its Undo button does.
    fn undo(cx: &mut TestAppContext) {
        let toasts = cx.update(Toasts::global);
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts.update(cx, |toasts, cx| toasts.undo(id, cx));
    }

    fn set_urgent(board: &Entity<Board>, cx: &mut TestAppContext) {
        let target = checked(board);
        cx.update(|cx| target.set_priority(Some(Priority::Urgent), cx));
    }

    #[test]
    fn a_bulk_priority_shows_one_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        set_urgent(&board, &mut cx);

        assert_eq!(undo_toasts(&mut cx), 1);
    }

    #[test]
    fn a_priority_set_on_one_task_shows_no_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let target = EditTarget::task(&board, "a");

        cx.update(|cx| target.set_priority(Some(Priority::Urgent), cx));

        assert_eq!(undo_toasts(&mut cx), 0);
    }

    #[test]
    fn an_undone_bulk_priority_sets_each_task_back_to_its_own() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        set_urgent(&board, &mut cx);

        undo(&mut cx);

        assert_eq!(priorities(&board, &cx), [Some(Priority::High), None]);
        // The board sent them, as it sends any change.
        assert!(cx.update(sent_bulk_restores).is_empty());
    }

    #[test]
    fn a_task_changed_again_since_is_left_as_it_is_by_the_undo() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        set_urgent(&board, &mut cx);
        board.update(&mut cx, |board, cx| {
            board.set_priority("a", Some(Priority::Low), cx);
        });

        undo(&mut cx);

        assert_eq!(priorities(&board, &cx), [Some(Priority::Low), None]);
    }

    #[test]
    fn a_bulk_change_whose_tasks_all_changed_again_loses_its_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        set_urgent(&board, &mut cx);

        board.update(&mut cx, |board, cx| {
            board.set_priority("a", Some(Priority::Low), cx);
            board.set_priority("b", None, cx);
        });

        assert!(cx.update(newest_undo_toast).is_none());
    }

    #[test]
    fn an_undone_bulk_move_puts_each_task_back_at_its_own_status() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let changes = ["a", "b"]
            .map(|id| (id.to_owned(), BulkValue::Status("done".to_owned())))
            .to_vec();
        let kind = BulkChangeKind::Status("done".to_owned());
        board.update(&mut cx, |board, cx| {
            board.change_tasks(kind, changes, cx);
        });
        assert_eq!(statuses(&board, &cx), ["done", "done"]);
        assert_eq!(undo_toasts(&mut cx), 1);

        undo(&mut cx);

        assert_eq!(statuses(&board, &cx), ["to do", "doing"]);
    }

    #[test]
    fn a_bulk_assignment_undone_unassigns_only_the_tasks_it_assigned() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let ada = user("1", "Ada");
        board.update(&mut cx, |board, cx| board.toggle_assignee("a", &ada, cx));
        let target = checked(&board);
        cx.update(|cx| target.toggle_assignee(&ada, cx));

        undo(&mut cx);

        let assigned: Vec<bool> = board.read_with(&cx, |board, _| {
            ["a", "b"]
                .iter()
                .map(|id| {
                    board
                        .task(id)
                        .is_some_and(|task| !task.assignees.is_empty())
                })
                .collect()
        });
        assert_eq!(assigned, [true, false]);
    }

    #[test]
    fn a_bulk_change_clickup_refuses_tells_how_many_tasks_failed() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let changes = ["a", "b"]
            .map(|id| (id.to_owned(), BulkValue::Field(TaskChange::Priority(None))))
            .to_vec();

        board.update(&mut cx, |board, cx| {
            board.change_tasks(BulkChangeKind::Priority(None), changes, cx);
        });

        // Only "a" had a priority to clear; the silent ClickUp refuses it.
        let told = refusal(&mut cx);
        assert_eq!(told, Some((1, 1, false)));
    }

    /// Runs the app until ClickUp, which nothing answers for in a test, has refused what the
    /// board sent, and returns how many Tasks the notice tells failed, out of how many.
    fn refusal(cx: &mut TestAppContext) -> Option<(usize, usize, bool)> {
        for _ in 0..500 {
            cx.run_until_parked();
            let told = cx.update(|cx| {
                newest_notice(cx, |notice| match notice {
                    Some(Notice::BulkChangeRefused {
                        failed,
                        total,
                        undoing,
                        ..
                    }) => Some((*failed, *total, *undoing)),
                    _ => None,
                })
            });
            if told.is_some() {
                return told;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }
}
