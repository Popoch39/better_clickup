//! The Tasks the user checks in the List view, which the bulk bar changes all at once.

use std::rc::Rc;
use std::sync::Arc;

use clickup::Status;
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::state::task_checks::GroupCheck;

impl Board {
    pub fn is_checked(&self, task_id: &str) -> bool {
        self.checks.contains(task_id)
    }

    /// The ids of the checked Tasks.
    pub fn checked_tasks(&self) -> Rc<[String]> {
        self.checks.ids()
    }

    /// How many of `task_ids`, the Tasks of a group, are checked.
    pub fn group_check(&self, task_ids: &[Arc<str>]) -> GroupCheck {
        self.checks.of_group(task_ids)
    }

    /// Checks the Task `task_id`, or unchecks it when it is checked.
    pub fn toggle_checked(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.checks.toggle(task_id);
        cx.notify();
    }

    /// Checks every Task of `task_ids` when `checked`, unchecks them otherwise.
    pub fn set_checked(&mut self, task_ids: &[Arc<str>], checked: bool, cx: &mut Context<Self>) {
        if self.checks.set(task_ids.iter().map(|id| &**id), checked) {
            cx.notify();
        }
    }

    /// Unchecks every Task.
    pub fn clear_checks(&mut self, cx: &mut Context<Self>) {
        if self.checks.clear() {
            cx.notify();
        }
    }

    /// Unchecks the checked Tasks the Filter hides, as it just changed: the bulk bar never acts
    /// on a Task the user cannot see.
    pub(super) fn uncheck_hidden(&mut self, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.content.get() else {
            return;
        };
        let filter = self.task_filter(cx);
        let hidden: Vec<&str> = content
            .tasks
            .iter()
            .filter(|task| {
                let done = content.status_of(task).is_some_and(Status::is_done);
                self.checks.contains(&task.id) && !filter.keeps(task, done)
            })
            .map(|task| task.id.as_str())
            .collect();
        if self.checks.set(hidden, false) {
            cx.notify();
        }
    }

    /// Forgets the checks of `task_ids`, Tasks that left the board.
    pub(super) fn forget_checks<'a>(&mut self, task_ids: impl IntoIterator<Item = &'a str>) {
        self.checks.set(task_ids, false);
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::TestAppContext;

    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    #[test]
    fn a_task_leaving_the_board_is_no_longer_checked() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 1.), task("b", "to do", 2.)],
        };
        let board = loaded_board(&mut cx, content);
        board.update(&mut cx, |board, cx| {
            board.toggle_checked("a", cx);
            board.toggle_checked("b", cx);
        });

        board.update(&mut cx, |board, cx| board.delete_task("a", cx));

        let checked = board.read_with(&cx, |board, _| board.checked_tasks());
        assert_eq!(&*checked, ["b"]);
    }
}
