//! How the Board follows the stream of Change notices: it tells the Refresh whether the stream
//! is up, and does what the Refresh asks for each notice: read the Task again, take it off the
//! board, or read later. A change it applies is told to the views as the Refresh tells them.

use std::sync::Arc;

use clickup::{Error, Task};
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::refresh::{Now, Reaction};
use crate::features::board::remote_change::remove_task;
use crate::services::{ChangeNoticeEvent, RuntimeBridge};

impl Board {
    /// Takes in `event` of the stream of Change notices of the Workspace.
    pub(super) fn take_in_stream(&mut self, event: &ChangeNoticeEvent, cx: &mut Context<Self>) {
        let now = Now::current();
        match event {
            ChangeNoticeEvent::Up => {
                if let Some(request) = self.refresh.stream_up(now) {
                    self.start_read(request, cx);
                }
            }
            ChangeNoticeEvent::Down => {
                let shown = self.freshness(now.instant);
                self.refresh.stream_down(now);
                self.tell_refreshed(Default::default(), &shown, now.instant, cx);
            }
            ChangeNoticeEvent::Notice(notice) => {
                let on_board = self.task(&notice.task_id).is_some();
                let open_task = self.selection.task_with_comments();
                match self.refresh.notice(notice, on_board, open_task, now) {
                    Some(Reaction::Read(request)) => self.start_read(request, cx),
                    Some(Reaction::Remove { task_id }) => self.take_off(&task_id, None, now, cx),
                    None => {}
                }
            }
        }
        self.schedule_refresh(cx);
    }

    /// Reads the Task `task_id` again, in place of a read of it in flight.
    pub(super) fn start_task_read(&mut self, number: u64, task_id: String, cx: &mut Context<Self>) {
        let client = Arc::clone(&self.client);
        let list_id = self.list_id.clone();
        let read_task_id = task_id.clone();
        let answer_task_id = task_id.clone();
        let read = RuntimeBridge::load(
            async move { client.task_in_list(&list_id, &read_task_id).await },
            move |board: &mut Self, result, cx| {
                board.finish_task_read(number, &answer_task_id, result, cx);
            },
            cx,
        );
        self.task_reads.insert(task_id, read);
    }

    /// Applies the Task `task_id` read again: in its place on the board, or off it once ClickUp
    /// no longer has it on the board of the List.
    fn finish_task_read(
        &mut self,
        number: u64,
        task_id: &str,
        result: Result<Option<Task>, Error>,
        cx: &mut Context<Self>,
    ) {
        let now = Now::current();
        let result = gone_when_not_found(result);
        if !self.answered(number, result.as_ref().map(|_| ()), now, cx) {
            return;
        }
        self.task_reads.remove(task_id);
        match result {
            Ok(Some(task)) => {
                let shown = self.freshness(now.instant);
                self.apply_updated(number, vec![task], &shown, now, cx);
            }
            Ok(None) => self.take_off(task_id, Some(number), now, cx),
            // A failed read is silent: the next whole board catches up.
            Err(_) => {}
        }
    }

    /// Takes the Task `task_id` off the board, as a notice said it was deleted or the read
    /// `number` found it gone; the answer of a read is ignored for a Task moved here since.
    fn take_off(&mut self, task_id: &str, number: Option<u64>, now: Now, cx: &mut Context<Self>) {
        let shown = self.freshness(now.instant);
        let BoardState::Loaded(content) = &mut self.content else {
            return;
        };
        let touched = remove_task(content, task_id, |task_id| {
            number.is_some_and(|number| self.refresh.ignores(number, task_id))
        });
        self.tell_refreshed(touched, &shown, now.instant, cx);
    }
}

/// `result` with a Task ClickUp says it does not have, as it was deleted, read as gone.
fn gone_when_not_found(result: Result<Option<Task>, Error>) -> Result<Option<Task>, Error> {
    match result {
        Err(Error::Api { status: 404, .. }) => Ok(None),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant, SystemTime};

    use clickup::{BoardContent, ChangeKind, ChangeNotice};
    use gpui_kit::{Entity, TestAppContext};

    use super::super::tests::board_telling_refusals;
    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::Refreshed;

    /// The Statuses whose columns each Remote change told to draw again.
    type Told = Rc<RefCell<Vec<Vec<String>>>>;

    /// A board whose first read loaded Tasks "a" to do and "b" in progress, with what it tells
    /// its views from then on.
    fn loaded_board(cx: &mut TestAppContext) -> (Entity<Board>, Told) {
        let (board, _) = board_telling_refusals(cx);
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![task("a", "to do", 1.), task("b", "in progress", 2.)],
        };
        board.update(cx, |board, cx| board.finish_board(1, Ok(content), cx));
        let told: Told = Rc::default();
        let telling = Rc::clone(&told);
        cx.update(|cx| {
            cx.subscribe(&board, move |_, refreshed: &Refreshed, _| {
                let statuses = refreshed.statuses.iter().cloned().collect();
                telling.borrow_mut().push(statuses);
            })
            .detach();
        });
        (board, told)
    }

    fn deleted(task_id: &str) -> ChangeNoticeEvent {
        ChangeNoticeEvent::Notice(ChangeNotice {
            kind: ChangeKind::TaskDeleted,
            task_id: task_id.to_owned(),
        })
    }

    /// Takes in `notice`, then runs the reads due once the notices that come together are
    /// gathered.
    fn take_in_and_read(board: &mut Board, notice: ChangeNotice, cx: &mut Context<Board>) {
        board.take_in_stream(&ChangeNoticeEvent::Notice(notice), cx);
        // Past the few hundred milliseconds over which notices are gathered.
        let gathered = Now {
            instant: Instant::now() + Duration::from_secs(1),
            wall: SystemTime::now(),
        };
        for request in board.refresh.tick(gathered, None) {
            board.start_read(request, cx);
        }
    }

    fn has_task(board: &Entity<Board>, task_id: &str, cx: &mut TestAppContext) -> bool {
        board.read_with(cx, |board, _| board.task(task_id).is_some())
    }

    #[test]
    fn a_task_a_notice_says_deleted_leaves_the_board_and_its_column_draws_again() {
        let mut cx = TestAppContext::single();
        let (board, told) = loaded_board(&mut cx);

        board.update(&mut cx, |board, cx| board.take_in_stream(&deleted("b"), cx));

        assert!(!has_task(&board, "b", &mut cx));
        assert_eq!(*told.borrow(), [vec!["in progress".to_owned()]]);
    }

    #[test]
    fn a_notice_that_changes_nothing_draws_nothing_again() {
        let mut cx = TestAppContext::single();
        let (board, told) = loaded_board(&mut cx);

        board.update(&mut cx, |board, cx| board.take_in_stream(&deleted("z"), cx));

        assert!(told.borrow().is_empty());
    }

    #[test]
    fn a_task_read_again_that_clickup_no_longer_has_leaves_the_board() {
        let mut cx = TestAppContext::single();
        let (board, _) = loaded_board(&mut cx);
        let not_found = Error::Api {
            status: 404,
            message: None,
            code: None,
        };

        board.update(&mut cx, |board, cx| {
            let changed = ChangeNotice {
                kind: ChangeKind::TaskChanged,
                task_id: "a".to_owned(),
            };
            take_in_and_read(board, changed, cx);
            board.finish_task_read(2, "a", Err(not_found), cx);
        });

        assert!(!has_task(&board, "a", &mut cx));
    }

    #[test]
    fn a_task_read_again_takes_its_new_place_on_the_board() {
        let mut cx = TestAppContext::single();
        let (board, told) = loaded_board(&mut cx);

        board.update(&mut cx, |board, cx| {
            let moved = ChangeNotice {
                kind: ChangeKind::TaskMoved,
                task_id: "a".to_owned(),
            };
            take_in_and_read(board, moved, cx);
            board.finish_task_read(2, "a", Ok(Some(task("a", "in progress", 3.))), cx);
        });

        let status = board.read_with(&cx, |board, _| board.task("a").map(|a| a.status.clone()));
        assert_eq!(status.as_deref(), Some("in progress"));
        assert_eq!(
            *told.borrow(),
            [vec!["in progress".to_owned(), "to do".to_owned()]]
        );
    }
}
