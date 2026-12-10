//! The Board entity: what the Board view of one open List has loaded, and the operations that
//! change it. Views read it and call its operations; it holds no element code.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{BoardContent, Client, Comment, Error};
use gpui_kit::{Context, Task};

use super::task_move::{Refusal, TaskMove};
use crate::services::RuntimeBridge;

/// How long the message of a refused move stays before it hides by itself.
const MOVE_FAILURE_SHOWN: Duration = Duration::from_secs(6);

/// The board of one List. Opening another List makes a new one, which drops this one and the
/// loads it has in flight.
pub struct Board {
    list_id: String,
    client: Arc<Client>,
    content: BoardState,
    /// When the board last loaded, for the "Updated … ago" of the header.
    loaded_at: Option<Instant>,
    /// The load in flight. A newer load replaces it, which discards the older result.
    load_task: Option<Task<()>>,
    /// The card being dragged, if a drag started on this board.
    drag: Option<Drag>,
    /// The moves sent to ClickUp and not answered yet, by their number.
    moves_in_flight: HashMap<u64, Task<()>>,
    /// Numbers moves and landings, so that each one is told apart from the last.
    move_count: u64,
    /// The last Task that landed in a column, by a move or by its roll back.
    landing: Option<Landing>,
    move_failure: Option<MoveFailure>,
    /// Hides the message of a refused move after a while; replaced by the next one.
    move_failure_timer: Option<Task<()>>,
    /// The Task whose summary the drawer shows.
    selected_task_id: Option<String>,
    /// The Comments of the selected Task, or of the last one once the drawer closes.
    comments: CommentsState,
    /// The load of the Comments in flight. Selecting another Task replaces it, which discards
    /// the older result.
    comments_task: Option<Task<()>>,
}

/// The board, as far as it is loaded.
pub enum BoardState {
    Loading,
    Loaded(BoardContent),
    Failed(Error),
}

/// The Comments of the selected Task, as far as they are loaded.
pub enum CommentsState {
    Loading,
    Loaded(Vec<Comment>),
    Failed(Error),
}

/// A card being dragged over the board.
struct Drag {
    task_id: String,
    /// The Status the Task is dragged from.
    from: String,
    /// The Status of the column under the pointer.
    over: Option<String>,
}

/// A Task that has just landed in a column. `number` changes with every landing, so that a
/// Task landing twice shows each time.
pub struct Landing {
    pub task_id: String,
    pub number: u64,
}

/// Why ClickUp refused to move a Task, kept while its message is shown and as it hides.
pub struct MoveFailure {
    pub task_name: String,
    pub error: Error,
    /// Whether the message shows; it keeps its text while it hides.
    pub shown: bool,
}

impl Board {
    /// The board of the List `list_id`, which starts loading at once.
    pub fn new(list_id: String, client: Arc<Client>, cx: &mut Context<Self>) -> Self {
        let mut board = Self {
            list_id,
            client,
            content: BoardState::Loading,
            loaded_at: None,
            load_task: None,
            drag: None,
            moves_in_flight: HashMap::new(),
            move_count: 0,
            landing: None,
            move_failure: None,
            move_failure_timer: None,
            selected_task_id: None,
            comments: CommentsState::Loading,
            comments_task: None,
        };
        board.reload(cx);
        board
    }

    pub fn state(&self) -> &BoardState {
        &self.content
    }

    /// When the board last loaded, if it ever did.
    pub fn loaded_at(&self) -> Option<Instant> {
        self.loaded_at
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
        self.drag.as_ref().map(|drag| drag.task_id.as_str())
    }

    /// The Status of the column a drop would move the dragged Task to: the column under the
    /// pointer, unless it is the one the Task comes from. Read like [`Self::dragged_task_id`].
    pub fn drop_target(&self) -> Option<&str> {
        let drag = self.drag.as_ref()?;
        drag.over.as_deref().filter(|over| *over != drag.from)
    }

    /// The Task whose summary the drawer shows. It stays selected while the board loads again.
    pub fn selected_task_id(&self) -> Option<&str> {
        self.selected_task_id.as_deref()
    }

    /// The selected Task, as far as the board is loaded.
    pub fn selected_task(&self) -> Option<&clickup::Task> {
        self.task(self.selected_task_id.as_deref()?)
    }

    /// The Comments of the selected Task. Once the drawer closes, those of the Task it showed.
    pub fn comments(&self) -> &CommentsState {
        &self.comments
    }

    pub fn landing(&self) -> Option<&Landing> {
        self.landing.as_ref()
    }

    pub fn move_failure(&self) -> Option<&MoveFailure> {
        self.move_failure.as_ref()
    }

    /// Loads the board again from ClickUp, in place of a load in flight.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content = BoardState::Loading;
        let client = Arc::clone(&self.client);
        let list_id = self.list_id.clone();
        self.load_task = Some(RuntimeBridge::load(
            async move { client.board_content(&list_id).await },
            Self::finish_load,
            cx,
        ));
        cx.notify();
    }

    /// Opens the summary of the Task `task_id` in the drawer, in place of the one it shows, and
    /// loads its Comments in place of a load in flight.
    pub fn select_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if self.selected_task_id.as_deref() != Some(task_id) {
            self.selected_task_id = Some(task_id.to_owned());
            self.load_comments(cx);
            cx.notify();
        }
    }

    /// Closes the drawer, and stops loading the Comments it no longer shows.
    pub fn close_task(&mut self, cx: &mut Context<Self>) {
        if self.selected_task_id.take().is_some() {
            self.comments_task = None;
            cx.notify();
        }
    }

    /// Loads the Comments of the selected Task again, after they failed to.
    pub fn reload_comments(&mut self, cx: &mut Context<Self>) {
        self.load_comments(cx);
        cx.notify();
    }

    fn load_comments(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.selected_task_id.clone() else {
            return;
        };
        self.comments = CommentsState::Loading;
        let client = Arc::clone(&self.client);
        self.comments_task = Some(RuntimeBridge::load(
            async move { client.task_comments(&task_id).await },
            Self::finish_comments,
            cx,
        ));
    }

    fn finish_comments(&mut self, result: Result<Vec<Comment>, Error>, cx: &mut Context<Self>) {
        self.comments = match result {
            Ok(comments) => CommentsState::Loaded(comments),
            Err(error) => CommentsState::Failed(error),
        };
        cx.notify();
    }

    /// Notes that the card of the Task `task_id`, at the Status `from`, is being dragged.
    pub fn start_drag(&mut self, task_id: &str, from: &str, cx: &mut Context<Self>) {
        self.drag = Some(Drag {
            task_id: task_id.to_owned(),
            from: from.to_owned(),
            over: None,
        });
        cx.notify();
    }

    /// Notes whether the pointer of the drag is `inside` the column of the Status `status`.
    /// Every column reports each move of the pointer, in no set order: a column the pointer is
    /// not in only clears itself.
    pub fn drag_over(&mut self, status: &str, inside: bool, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let over = match (inside, drag.over.as_deref()) {
            (true, current) if current != Some(status) => Some(status.to_owned()),
            (false, Some(current)) if current == status => None,
            _ => return,
        };
        drag.over = over;
        cx.notify();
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
        self.land(task_id);
        let number = self.move_count;
        let client = Arc::clone(&self.client);
        let (task_id, status) = (task_id.to_owned(), status.to_owned());
        let request = RuntimeBridge::load(
            async move { client.move_task(&task_id, &status).await },
            move |board: &mut Self, result, cx| board.finish_move(number, &task_move, result, cx),
            cx,
        );
        self.moves_in_flight.insert(number, request);
    }

    fn finish_move(
        &mut self,
        number: u64,
        task_move: &TaskMove,
        result: Result<clickup::Task, Error>,
        cx: &mut Context<Self>,
    ) {
        self.moves_in_flight.remove(&number);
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
                let Refusal {
                    task_name,
                    rolled_back,
                } = task_move.refuse(content);
                if rolled_back {
                    self.land(&task_move.task_id);
                }
                self.show_move_failure(task_name, error, cx);
            }
        }
        cx.notify();
    }

    /// Notes that the Task `task_id` has just landed in a column.
    fn land(&mut self, task_id: &str) {
        self.move_count += 1;
        self.landing = Some(Landing {
            task_id: task_id.to_owned(),
            number: self.move_count,
        });
    }

    fn show_move_failure(&mut self, task_name: String, error: Error, cx: &mut Context<Self>) {
        self.move_failure = Some(MoveFailure {
            task_name,
            error,
            shown: true,
        });
        self.move_failure_timer = Some(cx.spawn(async move |board, cx| {
            cx.background_executor().timer(MOVE_FAILURE_SHOWN).await;
            board
                .update(cx, |board, cx| board.dismiss_move_failure(cx))
                .ok();
        }));
    }

    /// Hides the message of a refused move.
    pub fn dismiss_move_failure(&mut self, cx: &mut Context<Self>) {
        if let Some(failure) = self.move_failure.as_mut().filter(|failure| failure.shown) {
            failure.shown = false;
            cx.notify();
        }
    }

    fn finish_load(&mut self, result: Result<BoardContent, Error>, cx: &mut Context<Self>) {
        self.content = match result {
            Ok(content) => {
                self.loaded_at = Some(Instant::now());
                BoardState::Loaded(content)
            }
            Err(error) => BoardState::Failed(error),
        };
        // The drawer closes on a Task the board no longer has.
        if self.selected_task().is_none() && self.selected_task_id.take().is_some() {
            self.comments_task = None;
        }
        cx.notify();
    }
}
