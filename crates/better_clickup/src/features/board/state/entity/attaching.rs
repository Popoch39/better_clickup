//! How the Board reads the Attachments of its Tasks, which the cards draw their cover from: one
//! Task at a time as its card comes on screen, and again once the Task changed in ClickUp.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use clickup::{Attachment, Error};
use gpui_kit::Context;

use super::super::attachments::AttachmentReads;
use super::super::refreshed::Refreshed;
use super::{Board, BoardState};
use crate::services::{AttachmentCache, RuntimeBridge};

/// How long the reads are held when ClickUp does not say when its rate limit resets.
const RATE_LIMIT_HOLD: Duration = Duration::from_secs(60);

impl Board {
    /// The Attachments of the Tasks of the board, as far as they are read.
    pub fn attachments(&self) -> &AttachmentReads {
        &self.attachments
    }

    /// Takes the Attachments the Tasks of the loaded board were last known to have, from the
    /// boards opened before and the launches before, so that their cards show their cover at
    /// once. Each is still read as its card comes on screen, unless a board read it moments ago.
    pub(super) fn recall_attachments(&mut self, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.content.get() else {
            return;
        };
        let now = Instant::now();
        for task in &content.tasks {
            if let Some(attachments) = AttachmentCache::fresh(&task.id, now, cx) {
                self.attachments.recall_fresh(&task.id, attachments);
            } else if let Some(attachments) = AttachmentCache::of(&task.id, cx) {
                self.attachments.recall(&task.id, attachments);
            }
        }
    }

    /// Reads the Attachments of the Task `task_id`, whose card came on screen, unless they were
    /// asked for already.
    pub fn show_attachments(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.attachments.ask(task_id);
        self.start_attachment_reads(cx);
    }

    /// Reads again the Attachments of the Tasks `task_ids` that were asked for, as ClickUp says
    /// these Tasks changed without saying how.
    pub(super) fn read_attachments_again<'a>(
        &mut self,
        task_ids: impl Iterator<Item = &'a str>,
        cx: &mut Context<Self>,
    ) {
        for task_id in task_ids {
            self.attachments.ask_again(task_id);
        }
        self.start_attachment_reads(cx);
    }

    /// Starts the reads that are waiting, as many as may run at once.
    fn start_attachment_reads(&mut self, cx: &mut Context<Self>) {
        while let Some(task_id) = self.attachments.next() {
            let client = Arc::clone(&self.secondary_client);
            let (read_task_id, answer_task_id) = (task_id.clone(), task_id.clone());
            let read = RuntimeBridge::load(
                async move { client.task_attachments(&read_task_id).await },
                move |board: &mut Self, result, cx| {
                    board.finish_attachment_read(&answer_task_id, result, cx);
                },
                cx,
            );
            self.attachments.start(task_id, read);
        }
    }

    /// Takes in the answer to the read of the Task `task_id`: the column of the Task, and its
    /// sheet when it is open, draw again when its card shows other Attachments, and the next reads start. A read ClickUp
    /// refused for its rate limit runs again once the limit resets; any other failure leaves the
    /// card as it is.
    fn finish_attachment_read(
        &mut self,
        task_id: &str,
        result: Result<Vec<Attachment>, Error>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(attachments) => {
                AttachmentCache::note_read(task_id, Instant::now(), cx);
                if self.attachments.finish(task_id, attachments) {
                    let read = self.attachments.of(task_id).unwrap_or_default();
                    AttachmentCache::remember(task_id, read, cx);
                    self.draw_card_again(task_id, cx);
                }
            }
            Err(Error::RateLimited { reset_at }) => {
                self.hold_attachment_reads(task_id, reset_at, cx)
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                self.attachments.fail(task_id);
            }
        }
        self.start_attachment_reads(cx);
    }

    /// Holds the reads until the rate limit of ClickUp resets at `reset_at`, then reads the
    /// Task `task_id` again and the Tasks waiting after it.
    fn hold_attachment_reads(
        &mut self,
        task_id: &str,
        reset_at: Option<SystemTime>,
        cx: &mut Context<Self>,
    ) {
        let hold = hold_until(reset_at, SystemTime::now());
        let release = cx.spawn(async move |board, cx| {
            cx.background_executor().timer(hold).await;
            board
                .update(cx, |board, cx| {
                    board.attachments.release();
                    board.start_attachment_reads(cx);
                })
                .ok();
        });
        self.attachments.hold(task_id, release);
    }

    /// Draws again the column of the Task `task_id`, and the drawer or the sheet when that Task is
    /// the selected one: their cover comes from its Attachments too.
    pub(super) fn draw_card_again(&self, task_id: &str, cx: &mut Context<Self>) {
        if let Some(task) = self.task(task_id) {
            cx.emit(Refreshed {
                statuses: [task.status.clone()].into(),
                drawer: self.selected_task_id() == Some(task_id),
                ..Refreshed::default()
            });
        }
    }
}

#[cfg(test)]
impl Board {
    /// Takes in `attachments` as the answer to the read of the Task `task_id`, for the tests of
    /// the views that show them.
    pub(crate) fn answer_attachments(
        &mut self,
        task_id: &str,
        attachments: Vec<Attachment>,
        cx: &mut Context<Self>,
    ) {
        self.show_attachments(task_id, cx);
        self.finish_attachment_read(task_id, Ok(attachments), cx);
    }
}

/// How long to hold the reads from `now` for a rate limit that resets at `reset_at`.
fn hold_until(reset_at: Option<SystemTime>, now: SystemTime) -> Duration {
    match reset_at {
        // A reset already past still waits a moment, so that the reads do not spin.
        Some(reset_at) => reset_at
            .duration_since(now)
            .unwrap_or_default()
            .max(Duration::from_secs(1)),
        None => RATE_LIMIT_HOLD,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use clickup::BoardContent;
    use gpui_kit::{Entity, TestAppContext};

    use super::super::tests::board_telling_refusals;
    use super::*;
    use crate::features::board::column_view::ColumnView;
    use crate::features::board::fixtures::{status, task};

    fn screenshot() -> Attachment {
        Attachment {
            id: "shot".to_owned(),
            name: "shot.png".to_owned(),
            extension: Some("png".to_owned()),
            url: "https://attachments.example/shot.png".to_owned(),
            thumbnail_url: None,
        }
    }

    /// A loaded board with the Task `a` at "to do", and the Statuses whose columns it said to
    /// draw again.
    fn loaded_board(cx: &mut TestAppContext) -> (Entity<Board>, Rc<RefCell<Vec<String>>>) {
        let (board, _) = board_telling_refusals(cx);
        board.update(cx, |board, _| {
            board.content.set(BoardState::Loaded(BoardContent {
                statuses: vec![status("to do"), status("done")],
                tasks: vec![task("a", "to do", 1.)],
            }));
        });
        let drawn = Rc::new(RefCell::new(Vec::new()));
        let told = Rc::clone(&drawn);
        cx.update(|cx| {
            cx.subscribe(&board, move |_, refreshed: &Refreshed, _| {
                told.borrow_mut().extend(refreshed.statuses.iter().cloned());
            })
            .detach();
        });
        (board, drawn)
    }

    #[test]
    fn the_attachments_read_draw_again_the_column_of_their_task_only() {
        let mut cx = TestAppContext::single();
        let (board, drawn) = loaded_board(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Ok(vec![screenshot()]), cx);
        });

        assert_eq!(*drawn.borrow(), ["to do"]);
    }

    /// Whether the views of the selected Task were told to draw again, from now on.
    fn drawer_told(board: &Entity<Board>, cx: &mut TestAppContext) -> Rc<Cell<bool>> {
        let told = Rc::new(Cell::new(false));
        let tell = Rc::clone(&told);
        cx.update(|cx| {
            cx.subscribe(board, move |_, refreshed: &Refreshed, _| {
                tell.set(tell.get() || refreshed.drawer);
            })
            .detach();
        });
        told
    }

    #[test]
    fn the_attachments_read_of_the_selected_task_draw_its_sheet_again() {
        let mut cx = TestAppContext::single();
        let (board, _) = loaded_board(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.select_task("a", cx);
            board.show_attachments("a", cx);
        });
        let told = drawer_told(&board, &mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_attachment_read("a", Ok(vec![screenshot()]), cx);
        });

        assert!(told.get());
    }

    #[test]
    fn the_attachments_read_of_another_task_leave_the_sheet_as_it_is() {
        let mut cx = TestAppContext::single();
        let (board, _) = loaded_board(&mut cx);
        board.update(&mut cx, |board, cx| board.show_attachments("a", cx));
        let told = drawer_told(&board, &mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_attachment_read("a", Ok(vec![screenshot()]), cx);
        });

        assert!(!told.get());
    }

    #[test]
    fn a_task_read_without_attachments_draws_nothing_again() {
        let mut cx = TestAppContext::single();
        let (board, drawn) = loaded_board(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Ok(Vec::new()), cx);
        });

        assert!(drawn.borrow().is_empty());
    }

    #[test]
    fn the_attachments_read_are_kept_for_the_next_board_of_the_list() {
        let mut cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        let (board, _) = loaded_board(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Ok(vec![screenshot()]), cx);
        });

        let (reopened, _) = loaded_board(&mut cx);
        reopened.update(&mut cx, |board, cx| board.recall_attachments(cx));

        let (shown, asked) = reopened.read_with(&cx, |board, _| {
            let attachments = board.attachments();
            (
                attachments.of("a").map(<[Attachment]>::to_vec),
                attachments.is_asked("a"),
            )
        });
        assert_eq!((shown, asked), (Some(vec![screenshot()]), false));
    }

    #[test]
    fn a_board_opened_again_moments_later_takes_the_attachments_read_as_fresh() {
        let mut cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        let (board, _) = loaded_board(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Ok(vec![screenshot()]), cx);
        });

        let (reopened, _) = loaded_board(&mut cx);
        // Attachments recalled from long ago are not fresh until read again.
        let fresh = reopened.update(&mut cx, |board, cx| {
            board.recall_attachments(cx);
            board.attachments().is_fresh("a")
        });

        assert!(fresh);
    }

    #[test]
    fn a_rate_limited_read_keeps_the_task_asked_for_and_the_session() {
        let mut cx = TestAppContext::single();
        let (board, refused) = board_telling_refusals(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Err(Error::RateLimited { reset_at: None }), cx);
        });

        assert!(!refused.get());
        assert!(board.read_with(&cx, |board, _| board.attachments().is_asked("a")));
    }

    #[test]
    fn an_unauthorized_answer_to_a_read_tells_that_the_session_ended() {
        let mut cx = TestAppContext::single();
        let (board, refused) = board_telling_refusals(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.show_attachments("a", cx);
            board.finish_attachment_read("a", Err(Error::Unauthorized), cx);
        });

        assert!(refused.get());
    }

    #[test]
    fn only_the_cards_on_screen_ask_for_the_attachments_of_their_task() {
        let mut cx = TestAppContext::single();
        // A card opens its assignee menu in a popover of gpui-kit, which reads its theme.
        cx.update(gpui_kit::init);
        let (board, _) = board_telling_refusals(&mut cx);
        // Far more cards than a window is high.
        let tasks = (0..200).map(|place| task(&format!("task-{place}"), "to do", f64::from(place)));
        board.update(&mut cx, |board, _| {
            board.content.set(BoardState::Loaded(BoardContent {
                statuses: vec![status("to do")],
                tasks: tasks.collect(),
            }));
        });

        let column_board = board.clone();
        let (_column, cx) =
            cx.add_window_view(|window, cx| ColumnView::to_do(column_board, window, cx));
        cx.run_until_parked();

        let asked = board.read_with(cx, |board, _| {
            ["task-0", "task-199"].map(|task_id| board.attachments().is_asked(task_id))
        });
        assert_eq!(asked, [true, false]);
    }

    #[test]
    fn the_column_draws_the_cover_of_a_task_once_its_attachments_are_read() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (board, drawn) = loaded_board(&mut cx);
        let column_board = board.clone();
        let (_column, cx) =
            cx.add_window_view(|window, cx| ColumnView::to_do(column_board, window, cx));
        cx.run_until_parked();

        board.update(cx, |board, cx| {
            board.finish_attachment_read("a", Ok(vec![screenshot(), screenshot()]), cx);
        });
        cx.run_until_parked();

        assert_eq!(*drawn.borrow(), ["to do"]);
    }

    #[test]
    fn a_rate_limit_holds_the_reads_until_it_resets() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);

        let hold = hold_until(Some(now + Duration::from_secs(20)), now);

        assert_eq!(hold, Duration::from_secs(20));
    }

    #[test]
    fn a_rate_limit_that_does_not_say_when_it_resets_holds_the_reads_a_minute() {
        assert_eq!(hold_until(None, SystemTime::UNIX_EPOCH), RATE_LIMIT_HOLD);
    }
}
