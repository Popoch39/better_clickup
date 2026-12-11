//! The Board entity: what the Board view of one open List has loaded, and the operations that
//! change it. Views read it and call its operations; it holds no element code. It composes the
//! drag in progress, the moves sent to ClickUp and the selected Task with its Comments, and keeps
//! them up to date with ClickUp through the Refresh (see the `refreshing` module).

mod attaching;
mod noticing;
mod refreshing;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{BoardContent, Client, Comment, Error, Status};
use gpui_kit::{Context, Entity, EventEmitter, Subscription, Task};

use super::attachments::AttachmentReads;
use super::departures::Departures;
use super::drag::Drag;
use super::moves::{Landing, MoveFailure, Moves};
use super::refreshed::{Freshness, Refreshed};
use super::session_refused::SessionRefused;
use super::task_selection::{CommentsState, TaskSelection};
use crate::features::board::refresh::{Now, Refresh};
use crate::features::board::task_move::{Refusal, TaskMove};
use crate::format::relative_time;
use crate::services::{ChangeNoticeStream, RuntimeBridge};
use crate::session::ends_session;

/// How long the message of a refused move stays before it hides by itself.
const MOVE_FAILURE_SHOWN: Duration = Duration::from_secs(6);

/// The board of one List. Opening another List makes a new one, which drops this one and the
/// loads it has in flight.
pub struct Board {
    list_id: String,
    client: Arc<Client>,
    content: BoardState,
    /// What to read from ClickUp, and when, to show each Remote change.
    refresh: Refresh,
    /// Wakes the Refresh when its next cycle is due; replaced each time it is due at another time.
    refresh_timer: Option<Task<()>>,
    /// The read of the board in flight, whole or of its updated Tasks. A newer one replaces it,
    /// which discards the older result.
    load_task: Option<Task<()>>,
    /// The read of the newest Comments of the selected Task in flight. It runs to its end, so
    /// that the Refresh learns of its answer even once the drawer shows another Task.
    comments_refresh: Option<Task<()>>,
    /// The reads of Tasks of the board a Change notice named, in flight, by the id of their Task.
    /// A newer read of a Task replaces the one in flight.
    task_reads: HashMap<String, Task<()>>,
    /// The card being dragged, if a drag started on this board.
    drag: Option<Drag>,
    moves: Moves,
    /// The Tasks that left the board, kept while their cards fold away.
    departures: Departures,
    selection: TaskSelection,
    /// The Attachments of the Tasks whose cards came on screen, and their reads.
    attachments: AttachmentReads,
    /// Tells the Refresh whether the stream of Change notices is up, and each notice.
    _change_notices: Subscription,
}

/// The board, as far as it is loaded.
pub enum BoardState {
    Loading,
    Loaded(BoardContent),
    Failed(Error),
}

impl EventEmitter<Refreshed> for Board {}

impl EventEmitter<SessionRefused> for Board {}

impl Board {
    /// The board of the List `list_id`, which starts loading at once, then refreshes on the
    /// `change_notices` of its Workspace, or while the window is `focused` when they are down.
    pub fn new(
        list_id: String,
        client: Arc<Client>,
        focused: bool,
        change_notices: &Entity<ChangeNoticeStream>,
        cx: &mut Context<Self>,
    ) -> Self {
        let streaming = change_notices.read(cx).is_up();
        let followed = cx.subscribe(change_notices, |board: &mut Self, _, event, cx| {
            board.take_in_stream(event, cx);
        });
        let mut board = Self {
            list_id,
            client,
            content: BoardState::Loading,
            refresh: Refresh::new(focused, Instant::now()),
            refresh_timer: None,
            load_task: None,
            comments_refresh: None,
            task_reads: HashMap::new(),
            drag: None,
            moves: Moves::default(),
            departures: Departures::default(),
            selection: TaskSelection::new(),
            attachments: AttachmentReads::default(),
            _change_notices: followed,
        };
        // A stream already up counts from the first read of the board.
        let first = streaming
            .then(|| board.refresh.stream_up(Now::current()))
            .flatten();
        match first {
            Some(request) => board.start_read(request, cx),
            None => board.reload(cx),
        }
        board.schedule_refresh(cx);
        board
    }

    pub fn state(&self) -> &BoardState {
        &self.content
    }

    /// How fresh the board is at `now`.
    pub fn freshness(&self, now: Instant) -> Freshness {
        if matches!(self.content, BoardState::Loading) {
            return Freshness::Loading;
        }
        // Up to date as long as the stream of Change notices is up: a change would have shown.
        let updated_at = if self.refresh.is_streaming() {
            Some(now)
        } else {
            self.refresh.updated_at()
        };
        let Some(updated_at) = updated_at else {
            return Freshness::Never;
        };
        let ago = relative_time(now.saturating_duration_since(updated_at));
        if self.refresh.is_unreachable(now) {
            return Freshness::Unreachable { ago };
        }
        Freshness::Updated {
            ago,
            stale: self.refresh.is_stale(now),
        }
    }

    /// The Task `task_id` of the loaded board.
    pub fn task(&self, task_id: &str) -> Option<&clickup::Task> {
        match &self.content {
            BoardState::Loaded(content) => content.tasks.iter().find(|task| task.id == task_id),
            _ => None,
        }
    }

    /// The Task whose card is being dragged. Kept after a drag ends outside any column, so a
    /// view reads it only while gpui has a drag going.
    pub fn dragged_task_id(&self) -> Option<&str> {
        self.drag.as_ref().map(Drag::task_id)
    }

    /// The Status of the column a drop would move the dragged Task to: the column under the
    /// pointer, unless it is the one the Task comes from. Read like [`Self::dragged_task_id`].
    pub fn drop_target(&self) -> Option<&str> {
        self.drag.as_ref()?.drop_target()
    }

    /// The Task whose summary the drawer shows. It stays selected while the board loads again.
    pub fn selected_task_id(&self) -> Option<&str> {
        self.selection.task_id()
    }

    /// The selected Task, as far as the board is loaded.
    pub fn selected_task(&self) -> Option<&clickup::Task> {
        self.task(self.selection.task_id()?)
    }

    /// The Status of the board the selected Task is at.
    pub fn selected_task_status(&self) -> Option<&Status> {
        let task = self.selected_task()?;
        match &self.content {
            BoardState::Loaded(content) => content.status_of(task),
            BoardState::Loading | BoardState::Failed(_) => None,
        }
    }

    /// The Comments of the selected Task. Once the drawer closes, those of the Task it showed.
    pub fn comments(&self) -> &CommentsState {
        self.selection.comments()
    }

    pub fn landings(&self) -> &[Landing] {
        self.moves.landings()
    }

    /// The Tasks that have just left the board, as it had them, while their cards fold away.
    pub fn departures(&self) -> &[clickup::Task] {
        self.departures.tasks()
    }

    pub fn move_failure(&self) -> Option<&MoveFailure> {
        self.moves.failure()
    }

    /// Loads the board again from ClickUp, showing it loading, in place of a read in flight.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content = BoardState::Loading;
        let request = self.refresh.read_board(Now::current());
        self.start_read(request, cx);
        cx.notify();
    }

    /// Opens the summary of the Task `task_id` in the drawer, in place of the one it shows, and
    /// loads its Comments in place of a load in flight.
    pub fn select_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if self.selection.select(task_id) {
            self.load_comments(cx);
            cx.notify();
        }
    }

    /// Closes the drawer, and stops loading the Comments it no longer shows.
    pub fn close_task(&mut self, cx: &mut Context<Self>) {
        if self.selection.close() {
            cx.notify();
        }
    }

    /// Loads the Comments of the selected Task again, after they failed to.
    pub fn reload_comments(&mut self, cx: &mut Context<Self>) {
        self.load_comments(cx);
        cx.notify();
    }

    fn load_comments(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.selection.task_id().map(str::to_owned) else {
            return;
        };
        let client = Arc::clone(&self.client);
        let load = RuntimeBridge::load(
            async move { client.task_comments(&task_id).await },
            Self::finish_comments,
            cx,
        );
        self.selection.load_comments(load);
    }

    fn finish_comments(&mut self, result: Result<Vec<Comment>, Error>, cx: &mut Context<Self>) {
        if let Err(error) = &result {
            Self::take_in_failure(error, cx);
        }
        self.selection.finish_comments(result);
        cx.notify();
    }

    /// Notes that the card of the Task `task_id`, at the Status `from`, is being dragged.
    pub fn start_drag(&mut self, task_id: &str, from: &str, cx: &mut Context<Self>) {
        self.drag = Some(Drag::new(task_id, from));
        cx.notify();
    }

    /// Notes whether the pointer of the drag is `inside` the column of the Status `status`.
    pub fn drag_over(&mut self, status: &str, inside: bool, cx: &mut Context<Self>) {
        if self
            .drag
            .as_mut()
            .is_some_and(|drag| drag.point(status, inside))
        {
            cx.notify();
        }
    }

    /// Forgets the drag, which ended without a drop on a column.
    pub fn cancel_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// Ends the drag with the Task `task_id` dropped on the column of the Status `status`,
    /// which moves it there.
    pub fn drop_task(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        self.drag = None;
        self.move_task(task_id, status, cx);
        cx.notify();
    }

    /// Moves the Task `task_id` to the Status `status` at once, and asks ClickUp to make the
    /// same move. Nothing happens for the Status the Task is already at.
    fn move_task(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = &mut self.content else {
            return;
        };
        let Some(task_move) = TaskMove::apply(content, task_id, status) else {
            return;
        };
        let number = self.moves.land(task_id);
        self.refresh.move_started(task_id);
        let client = Arc::clone(&self.client);
        let (task_id, status) = (task_id.to_owned(), status.to_owned());
        let request = RuntimeBridge::load(
            async move { client.move_task(&task_id, &status).await },
            move |board: &mut Self, result, cx| board.finish_move(number, &task_move, result, cx),
            cx,
        );
        self.moves.send(number, request);
    }

    fn finish_move(
        &mut self,
        number: u64,
        task_move: &TaskMove,
        result: Result<clickup::Task, Error>,
        cx: &mut Context<Self>,
    ) {
        self.moves.answered(number);
        self.refresh.move_settled(&task_move.task_id);
        // A board loading again or that failed to has no moved Task to settle or roll back, but
        // a refused move is still told.
        let content = match &mut self.content {
            BoardState::Loaded(content) => Some(content),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
        match result {
            Ok(answered) => {
                if let Some(content) = content {
                    task_move.settle(content, answered);
                }
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                let Refusal {
                    task_name,
                    rolled_back,
                } = task_move.refuse(content);
                if rolled_back {
                    self.moves.land(&task_move.task_id);
                }
                self.show_move_failure(task_name, error, cx);
            }
        }
        cx.notify();
    }

    fn show_move_failure(&mut self, task_name: String, error: Error, cx: &mut Context<Self>) {
        let hide_timer = cx.spawn(async move |board, cx| {
            cx.background_executor().timer(MOVE_FAILURE_SHOWN).await;
            board
                .update(cx, |board, cx| board.dismiss_move_failure(cx))
                .ok();
        });
        self.moves.show_failure(task_name, error, hide_timer);
    }

    /// Tells the views that the Session ended when `error`, the failure of a request of the
    /// board, [`ends_session`].
    fn take_in_failure(error: &Error, cx: &mut Context<Self>) {
        if ends_session(error) {
            cx.emit(SessionRefused);
        }
    }

    /// Hides the message of a refused move.
    pub fn dismiss_move_failure(&mut self, cx: &mut Context<Self>) {
        if self.moves.hide_failure() {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{AppContext as _, Entity, TestAppContext};

    use super::*;

    /// A Gateway URL nothing answers at: the reads a test starts never come back.
    const SILENT_GATEWAY_URL: &str = "http://127.0.0.1:9";

    /// The board of a List, its first read in flight, and whether it told that the Session ended.
    pub(super) fn board_telling_refusals(
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, Rc<Cell<bool>>) {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        let client = Client::with_session_token("session-token", SILENT_GATEWAY_URL)
            .expect("the client builds");
        let change_notices = cx.new(|_| ChangeNoticeStream::default());
        let board = cx.new(|cx| {
            Board::new(
                "900".to_owned(),
                Arc::new(client),
                true,
                &change_notices,
                cx,
            )
        });
        let refused = Rc::new(Cell::new(false));
        let told = Rc::clone(&refused);
        cx.update(|cx| {
            cx.subscribe(&board, move |_, _: &SessionRefused, _| told.set(true))
                .detach();
        });
        (board, refused)
    }

    #[test]
    fn an_unauthorized_answer_to_the_comments_tells_that_the_session_ended() {
        let mut cx = TestAppContext::single();
        let (board, refused) = board_telling_refusals(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_comments(Err(Error::Unauthorized), cx);
        });

        assert!(refused.get());
    }
}
