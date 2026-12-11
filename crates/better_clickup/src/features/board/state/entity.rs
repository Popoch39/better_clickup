//! The Board entity: what the Board view of one open List has loaded, and the operations that
//! change it. Views read it and call its operations; it holds no element code. It composes the
//! drag in progress, the moves sent to ClickUp and the selected Task with its Comments.

use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{BoardContent, Client, Comment, Error, List, Status};
use gpui_kit::{Context, EventEmitter, Task};

use super::drag::Drag;
use super::moves::{Landing, Moves};
use super::notice::{Notice, Notices, ShownNotice};
use super::task_selection::{CommentsState, TaskSelection};
use super::task_to_open::{Opening, TaskToOpen};
use crate::features::board::task_move::{Refusal, TaskMove};
use crate::services::RuntimeBridge;

/// How long a notice stays before it hides by itself.
const NOTICE_SHOWN: Duration = Duration::from_secs(6);

/// The board of one List. Opening another List makes a new one, which drops this one and the
/// loads it has in flight.
pub struct Board {
    list: List,
    client: Arc<Client>,
    content: BoardState,
    /// When the board last loaded, for the "Updated … ago" of the header.
    loaded_at: Option<Instant>,
    /// The load in flight. A newer load replaces it, which discards the older result.
    load_task: Option<Task<()>>,
    /// The card being dragged, if a drag started on this board.
    drag: Option<Drag>,
    moves: Moves,
    notices: Notices,
    selection: TaskSelection,
    /// The Task whose drawer was asked for from outside the Board view, until the board can
    /// tell whether its List has it.
    task_to_open: TaskToOpen,
}

/// That the drawer opened on a Task, however it was asked for: from its card or from outside
/// the Board view.
#[derive(Debug, Clone)]
pub struct TaskOpened {
    pub task_id: String,
}

impl EventEmitter<TaskOpened> for Board {}

/// That the Task `task_id` was asked for and turned out to be no longer in the List of the
/// board.
pub struct TaskGone {
    pub task_id: String,
}

impl EventEmitter<TaskGone> for Board {}

/// The board, as far as it is loaded.
pub enum BoardState {
    Loading,
    Loaded(BoardContent),
    Failed(Error),
}

impl Board {
    /// The board of `list`, which starts loading at once.
    pub fn new(list: List, client: Arc<Client>, cx: &mut Context<Self>) -> Self {
        let mut board = Self {
            list,
            client,
            content: BoardState::Loading,
            loaded_at: None,
            load_task: None,
            drag: None,
            moves: Moves::default(),
            notices: Notices::default(),
            selection: TaskSelection::new(),
            task_to_open: TaskToOpen::default(),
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

    pub fn landing(&self) -> Option<&Landing> {
        self.moves.landing()
    }

    /// The last notice, while it shows and as it hides.
    pub fn notice(&self) -> Option<&ShownNotice> {
        self.notices.last()
    }

    /// Loads the board again from ClickUp, in place of a load in flight.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content = BoardState::Loading;
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        self.load_task = Some(RuntimeBridge::load(
            async move { client.board_content(&list_id).await },
            Self::finish_load,
            cx,
        ));
        cx.notify();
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
        if self.selected_task().is_none() {
            self.selection.close();
        }
        let opening = self.task_to_open.board_loaded(&self.content);
        self.follow(opening, cx);
        cx.notify();
    }

    /// Opens the summary of the Task `task_id` in the drawer as soon as the board can show it:
    /// at once on a loaded board that has it, else once it has loaded. A loaded board that does
    /// not have it loads again, as the Task may have come into the List since; a Task the board
    /// loaded since it was asked for does not have is reported gone, with a notice. Nothing
    /// opens on a board that failed to load.
    pub fn open_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        let opening = self.task_to_open.ask(task_id, &self.content);
        self.follow(opening, cx);
    }

    /// Does what `opening` says of the Task asked for.
    fn follow(&mut self, opening: Opening, cx: &mut Context<Self>) {
        match opening {
            Opening::Open(task_id) => self.select_task(&task_id, cx),
            Opening::Reload => self.reload(cx),
            Opening::Gone(task_id) => self.report_gone(&task_id, cx),
            Opening::Nothing => {}
        }
    }

    /// Tells that the Task `task_id`, asked for, is no longer in the List: the drawer stays
    /// closed, and a notice says so.
    fn report_gone(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.close_task(cx);
        let list_name = self.list.name.clone();
        self.show_notice(Notice::TaskGone { list_name }, cx);
        cx.emit(TaskGone {
            task_id: task_id.to_owned(),
        });
        cx.notify();
    }

    /// Opens the summary of the Task `task_id` in the drawer, in place of the one it shows, and
    /// loads its Comments in place of a load in flight.
    pub fn select_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if self.selection.select(task_id) {
            self.load_comments(cx);
            cx.emit(TaskOpened {
                task_id: task_id.to_owned(),
            });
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
                    self.moves.land(&task_move.task_id);
                }
                self.show_notice(Notice::MoveRefused { task_name, error }, cx);
            }
        }
        cx.notify();
    }

    /// Shows `notice` in place of the last one, until it hides by itself.
    fn show_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let hide_timer = cx.spawn(async move |board, cx| {
            cx.background_executor().timer(NOTICE_SHOWN).await;
            board.update(cx, |board, cx| board.dismiss_notice(cx)).ok();
        });
        self.notices.show(notice, hide_timer);
    }

    /// Hides the last notice.
    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        if self.notices.hide() {
            cx.notify();
        }
    }
}
