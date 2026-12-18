//! How the Board runs its Refresh: it wakes when a cycle is due, runs the reads the Refresh asks
//! for and applies their answers. A Remote change is told to the views as [`Refreshed`], not by
//! notifying them, so that only the columns and the drawer it touches draw again, and a cycle
//! that changes nothing draws nothing.

use std::sync::Arc;
use std::time::Instant;

use clickup::{BoardContent, Comment, Error};
use gpui_kit::Context;

use super::{Board, BoardState};
use crate::features::board::refresh::{Now, Read, Request};
use crate::features::board::remote_change::{
    Touched, apply_board, apply_updated_tasks, changed_since_read,
};
use crate::features::board::state::{Freshness, Refreshed};
use crate::services::RuntimeBridge;
use crate::theme::motion::LEAVE;

impl Board {
    /// Takes in whether the window has the focus: the Refresh stops without it, and reads the
    /// whole board and the newest Comments of the open Task when it comes back.
    pub fn set_focused(&mut self, focused: bool, cx: &mut Context<Self>) {
        let requests =
            self.refresh
                .focus(focused, Now::current(), self.selection.task_with_comments());
        for request in requests {
            self.start_read(request, cx);
        }
        self.schedule_refresh(cx);
    }

    /// Wakes the Refresh when its next cycle is due, in place of the wake planned so far. None is
    /// planned while the window has no focus.
    pub(super) fn schedule_refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_timer = self.refresh.next_due().map(|due| {
            cx.spawn(async move |board, cx| {
                let wait = due.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                board.update(cx, |board, cx| board.run_cycle(cx)).ok();
            })
        });
    }

    fn run_cycle(&mut self, cx: &mut Context<Self>) {
        let requests = self
            .refresh
            .tick(Now::current(), self.selection.task_with_comments());
        for request in requests {
            self.start_read(request, cx);
        }
        self.schedule_refresh(cx);
    }

    /// Runs on the network the read `request` asks for, and applies its answer.
    pub(super) fn start_read(&mut self, request: Request, cx: &mut Context<Self>) {
        let Request { number, read } = request;
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        match read {
            Read::Board => {
                self.load_task = Some(RuntimeBridge::load(
                    async move { client.board_content(&list_id).await },
                    move |board: &mut Self, result, cx| board.finish_board(number, result, cx),
                    cx,
                ));
            }
            Read::UpdatedTasks { since } => {
                self.load_task = Some(RuntimeBridge::load(
                    async move { client.updated_tasks(&list_id, since).await },
                    move |board: &mut Self, result, cx| {
                        board.finish_updated_tasks(number, result, cx);
                    },
                    cx,
                ));
            }
            Read::NewestComments { task_id } => {
                let read_task_id = task_id.clone();
                self.comments_refresh = Some(RuntimeBridge::load(
                    async move {
                        let newest = client.newest_comments(&read_task_id).await;
                        newest.map(|newest| newest.comments)
                    },
                    move |board: &mut Self, result, cx| {
                        board.finish_newest_comments(number, &task_id, result, cx);
                    },
                    cx,
                ));
            }
        }
    }

    pub(super) fn finish_board(
        &mut self,
        number: u64,
        result: Result<BoardContent, Error>,
        cx: &mut Context<Self>,
    ) {
        let now = Now::current();
        let shown = self.freshness(now.instant);
        if !self.answered(number, result.as_ref().map(|_| ()), now, cx) {
            return;
        }
        let fresh = match result {
            Ok(fresh) => fresh,
            Err(error) => return self.fail_board_read(error, &shown, now.instant, cx),
        };
        match self.content.get_mut() {
            BoardState::Loaded(content) => {
                let changed = owned_ids(changed_since_read(content, &fresh.tasks));
                let toasts = self.toasts.read(cx);
                let touched = apply_board(content, fresh, |task_id| {
                    self.refresh.ignores(number, task_id) || toasts.is_removing(task_id)
                });
                // ClickUp does not say what changed: it may be the Attachments.
                self.read_attachments_again(changed.iter().map(String::as_str), cx);
                self.tell_refreshed(touched, &shown, now.instant, cx);
            }
            BoardState::Loading | BoardState::Failed(_) => self.show_loaded(fresh, cx),
        }
    }

    fn finish_updated_tasks(
        &mut self,
        number: u64,
        result: Result<Vec<clickup::Task>, Error>,
        cx: &mut Context<Self>,
    ) {
        let now = Now::current();
        let shown = self.freshness(now.instant);
        if !self.answered(number, result.as_ref().map(|_| ()), now, cx) {
            return;
        }
        match result {
            Ok(updated) => self.apply_updated(number, updated, &shown, now, cx),
            Err(error) => self.fail_board_read(error, &shown, now.instant, cx),
        }
    }

    /// Puts `updated`, Tasks the read `number` read again, in their place on the board, and
    /// reads the whole board when one is at a Status the board lacks.
    pub(super) fn apply_updated(
        &mut self,
        number: u64,
        updated: Vec<clickup::Task>,
        shown: &Freshness,
        now: Now,
        cx: &mut Context<Self>,
    ) {
        let BoardState::Loaded(content) = self.content.get() else {
            return;
        };
        // ClickUp does not say what changed: it may be the Attachments. The reads overlap, so
        // only the Tasks whose time of change moved are read again, not every Task read twice.
        let changed = owned_ids(changed_since_read(content, &updated));
        self.read_attachments_again(changed.iter().map(String::as_str), cx);
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return;
        };
        let toasts = self.toasts.read(cx);
        let touched = apply_updated_tasks(content, updated, |task_id| {
            self.refresh.ignores(number, task_id) || toasts.is_removing(task_id)
        });
        if touched.needs_board {
            let request = self.refresh.read_board(now);
            self.start_read(request, cx);
        }
        self.tell_refreshed(touched, shown, now.instant, cx);
    }

    fn finish_newest_comments(
        &mut self,
        number: u64,
        task_id: &str,
        result: Result<Vec<Comment>, Error>,
        cx: &mut Context<Self>,
    ) {
        let now = Now::current();
        if !self.answered(number, result.as_ref().map(|_| ()), now, cx) {
            return;
        }
        if let Ok(mut newest) = result {
            self.without_comments_deleting(&mut newest, cx);
            if self.selection.refresh_comments(task_id, newest) {
                cx.emit(Refreshed {
                    drawer: true,
                    ..Refreshed::default()
                });
            }
        }
    }

    /// Tells the Refresh how the read `number` went, and returns whether its answer is awaited.
    /// The next cycle may be due at another time after it, such as once a rate limit resets. A
    /// refused Session is told even for an answer no longer awaited.
    pub(super) fn answered(
        &mut self,
        number: u64,
        result: Result<(), &Error>,
        now: Now,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Err(error) = result {
            Self::take_in_failure(error, cx);
        }
        let awaited = self.refresh.answered(number, result, now);
        if awaited {
            self.schedule_refresh(cx);
        }
        awaited
    }

    /// A failed read of the board is silent once it has loaded: only "Updated … ago" ages. A
    /// board loading shows why it could not; one that failed already stays as it is.
    fn fail_board_read(
        &mut self,
        error: Error,
        shown: &Freshness,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        match self.content.get() {
            BoardState::Loaded(_) => self.tell_refreshed(Touched::default(), shown, now, cx),
            BoardState::Loading => {
                self.content.set(BoardState::Failed(error));
                self.settle_task_to_open(cx);
                cx.notify();
            }
            BoardState::Failed(_) => {}
        }
    }

    /// Shows `content`, the board loaded where it was loading or had failed to: every view
    /// draws again. A Task waiting for its Undo toast to close stays away.
    fn show_loaded(&mut self, mut content: BoardContent, cx: &mut Context<Self>) {
        let toasts = self.toasts.read(cx);
        content.tasks.retain(|task| !toasts.is_removing(&task.id));
        self.content.set(BoardState::Loaded(content));
        self.recall_attachments(cx);
        // The drawer closes on a Task the board no longer has.
        if self.selected_task().is_none() {
            self.selection.close();
        }
        self.settle_task_to_open(cx);
        cx.notify();
    }

    /// Tells the views what a Remote change `touched`, and whether "Updated … ago" no longer
    /// reads as `shown`. The drawer closes on a Task that left, a drag of a Task that changed
    /// Status or left is cancelled, every Task that came to a column lands there, and every Task
    /// that left stays a while as it leaves. Nothing is told when nothing shows differently.
    pub(super) fn tell_refreshed(
        &mut self,
        touched: Touched,
        shown: &Freshness,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        let drag_cancelled = self.cancel_overtaken_drag();
        // A Task whose Status changed elsewhere can no longer undo its move.
        self.close_overtaken_undo_toasts(cx);
        // The Tasks that came to a column rise in, as one moved here does.
        if !touched.arrived.is_empty() {
            self.moves.land_all(&touched.arrived);
            self.departures.get_mut().forget(&touched.arrived);
        }
        if !touched.left.is_empty() {
            self.leave(touched.left, cx);
        }
        let drawer_closed = self.selected_task().is_none() && self.selection.close();
        let selected_changed = self
            .selection
            .task_id()
            .is_some_and(|task_id| touched.tasks.contains(task_id));
        if selected_changed {
            // It may have changed Status: one more in its history.
            self.read_status_history(cx);
        }
        let refreshed = Refreshed {
            drawer: drawer_closed || selected_changed || touched.columns,
            header: drawer_closed
                || touched.columns
                || !touched.tasks.is_empty()
                || self.freshness(now) != *shown,
            columns: touched.columns,
            statuses: touched.statuses,
            drag_cancelled,
        };
        if !refreshed.is_empty() {
            cx.emit(refreshed);
        }
    }

    /// Keeps the Tasks `left` while their cards fold away, then forgets them and draws their
    /// columns again without them.
    pub(super) fn leave(&mut self, left: Vec<clickup::Task>, cx: &mut Context<Self>) {
        self.forget_checks(left.iter().map(|task| task.id.as_str()));
        let timer = cx.spawn(async move |board, cx| {
            cx.background_executor().timer(LEAVE).await;
            board
                .update(cx, |board, cx| board.forget_departures(cx))
                .ok();
        });
        self.departures.get_mut().start(left, timer);
    }

    fn forget_departures(&mut self, cx: &mut Context<Self>) {
        let statuses = self.departures.get_mut().end();
        if !statuses.is_empty() {
            cx.emit(Refreshed {
                statuses,
                ..Refreshed::default()
            });
        }
    }

    /// Forgets the drag of a Task a Remote change took from the Status it is dragged from, and
    /// returns whether there was one.
    fn cancel_overtaken_drag(&mut self) -> bool {
        let BoardState::Loaded(content) = self.content.get() else {
            return false;
        };
        let overtaken = self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.is_overtaken(content));
        if overtaken {
            self.drag = None;
        }
        overtaken
    }
}

/// `ids`, owned, so that the board they were read from can change meanwhile.
fn owned_ids(ids: Vec<&str>) -> Vec<String> {
    ids.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Entity, TestAppContext};

    use super::super::tests::board_telling_refusals;
    use super::*;
    use crate::features::board::fixtures::{status, task};

    #[test]
    fn an_unauthorized_answer_to_a_read_of_the_board_tells_that_the_session_ended() {
        let mut cx = TestAppContext::single();
        let (board, refused) = board_telling_refusals(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_board(1, Err(Error::Unauthorized), cx);
        });

        assert!(refused.get());
    }

    #[test]
    fn every_task_that_arrives_in_one_refresh_lands() {
        let mut cx = TestAppContext::single();
        let (board, _) = board_telling_refusals(&mut cx);
        let board_with = |tasks| BoardContent {
            statuses: vec![status("to do")],
            tasks,
        };

        board.update(&mut cx, |board, cx| {
            board.finish_board(1, Ok(board_with(vec![task("a", "to do", 1.)])), cx);
            let whole = board.refresh.read_board(Now::current());
            let fresh = board_with(vec![
                task("a", "to do", 1.),
                task("m", "to do", 2.),
                task("n", "to do", 3.),
            ]);
            board.finish_board(whole.number, Ok(fresh), cx);
        });

        let landed: Vec<String> = board.read_with(&cx, |board, _| {
            board
                .landings()
                .iter()
                .map(|landing| landing.task_id.clone())
                .collect()
        });
        assert_eq!(landed, ["m", "n"]);
    }

    /// The ids of the Tasks that leave the board.
    fn departing(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            board
                .departures()
                .iter()
                .map(|task| task.id.clone())
                .collect()
        })
    }

    /// Reads again the board of the Tasks a and b, and finds only a there.
    fn b_leaves(board: &Entity<Board>, cx: &mut TestAppContext) {
        let board_with = |tasks| BoardContent {
            statuses: vec![status("to do")],
            tasks,
        };
        board.update(cx, |board, cx| {
            let both = board_with(vec![task("a", "to do", 1.), task("b", "to do", 2.)]);
            board.finish_board(1, Ok(both), cx);
            let whole = board.refresh.read_board(Now::current());
            let fresh = board_with(vec![task("a", "to do", 1.)]);
            board.finish_board(whole.number, Ok(fresh), cx);
        });
    }

    #[test]
    fn a_task_that_leaves_the_board_stays_while_it_leaves() {
        let mut cx = TestAppContext::single();
        let (board, _) = board_telling_refusals(&mut cx);

        b_leaves(&board, &mut cx);

        assert_eq!(departing(&board, &cx), ["b"]);
    }

    #[test]
    fn a_task_that_left_the_board_goes_once_it_has_left() {
        let mut cx = TestAppContext::single();
        let (board, _) = board_telling_refusals(&mut cx);
        b_leaves(&board, &mut cx);

        cx.executor().advance_clock(LEAVE);
        cx.run_until_parked();

        assert!(departing(&board, &cx).is_empty());
    }

    #[test]
    fn a_rate_limited_answer_to_a_read_of_the_board_keeps_the_session() {
        let mut cx = TestAppContext::single();
        let (board, refused) = board_telling_refusals(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_board(1, Err(Error::RateLimited { reset_at: None }), cx);
        });

        assert!(!refused.get());
    }
}
