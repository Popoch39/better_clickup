//! The Board entity: what the Board view of one open List has loaded, and the operations that
//! change it. Views read it and call its operations; it holds no element code. It composes the
//! drag in progress, the moves sent to ClickUp and the selected Task with its Comments, and keeps
//! them up to date with ClickUp through the Refresh (see the `refreshing` module).

mod adding_attachments;
mod attaching;
mod bulk_change;
mod checking;
mod columns;
mod creating;
mod custom_fields;
mod deleting_comments;
mod editing;
mod fields;
mod history;
mod refreshing;
mod removing;
mod status_undo;
mod threading;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use clickup::{
    AuthorizedUser, BoardContent, Client, Comment, Error, List, NewestComments, OlderComments,
    Status, UserGroup,
};
use gpui_kit::{App, Context, Entity, EventEmitter, Subscription, Task};

use super::attachments::AttachmentReads;
use super::comment_to_show::{CommentAt, CommentToShow, ShownComment};
use super::creations::Creations;
use super::departures::Departures;
use super::drag::Drag;
use super::members::Members;
use super::moves::{Landing, Moves};
use super::notice::Notice;
use super::pending_attachments::PendingAttachments;
use super::refreshed::{Freshness, Refreshed};
use super::requests::Requests;
use super::revised::Revised;
use super::session_refused::SessionRefused;
use super::space_tags::SpaceTags;
use super::status_history::StatusHistoryRead;
use super::task_checks::TaskChecks;
use super::task_order::{Step, TaskPlace, place_of, step_from};
use super::task_selection::{CommentsState, TaskSelection};
use super::task_to_open::{Opening, TaskToOpen};
use super::threads::Threads;
use crate::features::board::due_date::today;
use crate::features::board::filter::{FoldedNames, TaskFilter};
use crate::features::board::refresh::{Now, Refresh};
use crate::features::board::task_move::{Refusal, TaskMove};
use crate::features::toasts::{BulkTallies, TallyId, Toasts};
use crate::format::relative_time;
use crate::services::RuntimeBridge;
use crate::session::{Filter, ends_session};

use columns::ColumnsRead;
pub use editing::CommentNotPosted;
pub use removing::Removal;
pub use threading::{ReplyNotPosted, ReplyStarted};

/// The board of one List. Opening another List makes a new one, which drops this one and the
/// loads it has in flight.
pub struct Board {
    list: List,
    client: Arc<Client>,
    /// The same client for what the user sees without waiting on it, the Covers of the cards:
    /// it leaves room in the rate limit to the Comments of a Task opened and to the edits.
    secondary_client: Arc<Client>,
    /// Who the Session acts for, the author of the Comments posted here.
    authorized_user: AuthorizedUser,
    /// The User groups the Authorized User belongs to in the Workspace of the List, whose
    /// Mentions concern them, as far as the Session has read them.
    user_groups: Rc<[UserGroup]>,
    /// Every User group of the Workspace of the List, which the composer offers to Mention.
    workspace_user_groups: Rc<[UserGroup]>,
    /// The Filter of the List, kept for the Session, which both views of the board apply.
    filter: Entity<Filter>,
    /// The board, with a count of its changes, which tells the views whether what they show of
    /// it may have changed.
    content: Revised<BoardState>,
    /// The names of the Tasks of the board folded for the search, with the revision of the
    /// board they were folded at.
    folded_names: RefCell<Option<(u64, Rc<FoldedNames>)>>,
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
    /// The card being dragged, if a drag started on this board.
    drag: Option<Drag>,
    moves: Moves,
    /// The changes of Tasks and Comments sent to ClickUp, other than moves.
    requests: Requests,
    /// How ClickUp answers the changes of several Tasks at once and their undos, to tell its
    /// refusals together.
    tallies: BulkTallies,
    /// Who the Tasks can be assigned to, loaded once a Task opens; none until then.
    members: Option<Members>,
    members_load: Option<Task<()>>,
    /// The tags of the Space of the open Task, loaded once its tag menu opens; none until then.
    space_tags: Option<SpaceTags>,
    space_tags_load: Option<Task<()>>,
    /// The toasts of the shell, where the notices of the board show: they outlive it.
    toasts: Entity<Toasts>,
    /// The Tasks that left the board, kept while their cards fold away, with a count of their
    /// changes as the content has.
    departures: Revised<Departures>,
    selection: TaskSelection,
    /// The Task whose drawer was asked for from outside the Board view, until the board can
    /// tell whether its List has it.
    task_to_open: TaskToOpen,
    /// The Comment of the Task asked for to bring into view, such as from a Notification.
    comment_to_show: CommentToShow,
    /// The thread to unfold in the Task asked for, once it opens: the Task and the Comment
    /// whose thread it is, as for a Notification about a reply.
    thread_to_unfold: Option<(String, String)>,
    /// The Attachments of the Tasks whose cards came on screen, and their reads.
    attachments: AttachmentReads,
    /// The files being attached to the Tasks.
    pending_attachments: PendingAttachments,
    /// The Status history of the selected Task, and its read.
    status_history: StatusHistoryRead,
    /// The columns of the List view, read once it shows the board.
    columns: ColumnsRead,
    /// Whether the Checklists of the open Task hide the items ticked off.
    hides_resolved_items: bool,
    /// Whether the properties of the open Task hide those that are empty.
    hides_empty_fields: bool,
    /// The field for a new Task, and the Tasks created here that ClickUp has not answered yet.
    creations: Creations,
    /// The Status each Task checked done here was at before, by the id of the Task, where
    /// checking it again takes it back.
    checked_from: HashMap<String, String>,
    /// The Tasks checked in the List view, which the bulk bar changes all at once.
    checks: TaskChecks,
    /// The threads of the Comments of the selected Task: which are unfolded, and their replies.
    threads: Threads,
    /// The reads of replies in flight, by the id of their Comment.
    thread_reads: HashMap<String, Task<()>>,
    /// Unchecks the Tasks a change of the Filter hides.
    _filter_changed: Subscription,
    /// Puts back the Tasks of this List whose removal was undone or refused.
    _removals_ended: Subscription,
    /// Takes the Comments of this List off once deleted, or puts them back when the deletion is
    /// undone or refused.
    _comment_deletions_ended: Subscription,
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

impl EventEmitter<Refreshed> for Board {}

impl EventEmitter<SessionRefused> for Board {}

impl Board {
    /// The board of `list`, which starts loading at once, then refreshes while the window is
    /// `focused`. It acts for `authorized_user`, and its views apply `filter`.
    pub fn new(
        list: List,
        client: Arc<Client>,
        authorized_user: AuthorizedUser,
        filter: Entity<Filter>,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter_changed = cx.observe(&filter, |board: &mut Self, _, cx| {
            board.uncheck_hidden(cx);
        });
        let toasts = Toasts::global(cx);
        let removals_ended = cx.subscribe(&toasts, Self::take_in_removal_end);
        let comment_deletions_ended = cx.subscribe(&toasts, Self::take_in_comment_deletion_end);
        let weak_board = cx.weak_entity();
        toasts.update(cx, |toasts, _| toasts.attach_board(&list.id, weak_board));
        let mut board = Self {
            list,
            secondary_client: Arc::new(client.secondary()),
            client,
            authorized_user,
            user_groups: Rc::from([]),
            workspace_user_groups: Rc::from([]),
            filter,
            content: Revised::new(BoardState::Loading),
            folded_names: RefCell::new(None),
            refresh: Refresh::new(focused, Instant::now()),
            refresh_timer: None,
            load_task: None,
            comments_refresh: None,
            drag: None,
            moves: Moves::default(),
            requests: Requests::default(),
            tallies: BulkTallies::default(),
            members: None,
            members_load: None,
            space_tags: None,
            space_tags_load: None,
            toasts,
            departures: Revised::new(Departures::default()),
            selection: TaskSelection::new(),
            task_to_open: TaskToOpen::default(),
            comment_to_show: CommentToShow::default(),
            thread_to_unfold: None,
            attachments: AttachmentReads::default(),
            pending_attachments: PendingAttachments::default(),
            status_history: StatusHistoryRead::default(),
            columns: ColumnsRead::default(),
            hides_resolved_items: false,
            hides_empty_fields: false,
            creations: Creations::default(),
            checked_from: HashMap::new(),
            checks: TaskChecks::default(),
            threads: Threads::default(),
            thread_reads: HashMap::new(),
            _filter_changed: filter_changed,
            _removals_ended: removals_ended,
            _comment_deletions_ended: comment_deletions_ended,
        };
        board.reload(cx);
        board.schedule_refresh(cx);
        board
    }

    pub fn state(&self) -> &BoardState {
        self.content.get()
    }

    /// A count that moves whenever the content of the board or the Tasks leaving it may have
    /// changed: the cards and what the header says of the List. A view that reads them again
    /// only once it moved skips going through the whole board when something else changed, such
    /// as the selected Task, the drag or the Comments.
    pub fn content_revision(&self) -> u64 {
        self.content.revision() + self.departures.revision()
    }

    /// The List of the board.
    pub fn list(&self) -> &List {
        &self.list
    }

    /// The Filter of the List, which both views of the board apply.
    pub fn filter(&self) -> &Entity<Filter> {
        &self.filter
    }

    /// The Filter of the List, as it applies today to the Tasks of the Authorized User.
    pub fn task_filter<'a>(&'a self, cx: &'a App) -> TaskFilter<'a> {
        TaskFilter::new(self.filter.read(cx), &self.authorized_user.id, today())
            .with_folded_names(self.folded_names())
    }

    /// The names of the Tasks of the board folded for the search, folded again once the board
    /// changed: a keystroke in the search folds none.
    fn folded_names(&self) -> Rc<FoldedNames> {
        let revision = self.content.revision();
        let mut cached = self.folded_names.borrow_mut();
        if let Some((folded_at, names)) = cached.as_ref()
            && *folded_at == revision
        {
            return Rc::clone(names);
        }
        let names = Rc::new(match self.content.get() {
            BoardState::Loaded(content) => FoldedNames::of(content),
            BoardState::Loading | BoardState::Failed(_) => FoldedNames::default(),
        });
        *cached = Some((revision, Rc::clone(&names)));
        names
    }

    /// How fresh the board is at `now`.
    pub fn freshness(&self, now: Instant) -> Freshness {
        if matches!(self.content.get(), BoardState::Loading) {
            return Freshness::Loading;
        }
        let Some(updated_at) = self.refresh.updated_at() else {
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

    /// The Task `task_id` of the loaded board: a top-level Task, or a Subtask of one.
    pub fn task(&self, task_id: &str) -> Option<&clickup::Task> {
        match self.content.get() {
            BoardState::Loaded(content) => content.task(task_id),
            _ => None,
        }
    }

    /// The Task `task_id` of the loaded board, looked for first at `place` among its Tasks,
    /// where the column of its card last saw it: a card on screen finds its Task without going
    /// through the whole board on every frame.
    pub fn task_at(&self, place: usize, task_id: &str) -> Option<&clickup::Task> {
        let BoardState::Loaded(content) = self.content.get() else {
            return None;
        };
        content
            .tasks
            .get(place)
            .filter(|task| task.id == task_id)
            .or_else(|| self.task(task_id))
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
        match self.content.get() {
            BoardState::Loaded(content) => content.status_of(task),
            BoardState::Loading | BoardState::Failed(_) => None,
        }
    }

    /// Where the selected Task stands among the Tasks the columns show, as the Filter keeps
    /// them.
    pub fn selected_task_place(&self, cx: &App) -> Option<TaskPlace> {
        match self.content.get() {
            BoardState::Loaded(content) => {
                place_of(content, self.selection.task_id()?, &self.task_filter(cx))
            }
            BoardState::Loading | BoardState::Failed(_) => None,
        }
    }

    /// Selects the Task one `step` from the selected one, in the order the columns show
    /// them, skipping those the Filter hides. Nothing happens while no Task the board shows is
    /// selected.
    pub fn step_selected_task(&mut self, step: Step, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.content.get() else {
            return;
        };
        let Some(selected) = self.selection.task_id() else {
            return;
        };
        let filter = self.task_filter(cx);
        if let Some(task_id) = step_from(content, selected, step, &filter).map(str::to_owned) {
            self.select_task(&task_id, cx);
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
        self.departures.get().tasks()
    }

    /// Loads the board again from ClickUp, showing it loading, in place of a read in flight.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content.set(BoardState::Loading);
        let request = self.refresh.read_board(Now::current());
        self.start_read(request, cx);
        cx.notify();
    }

    /// Opens the summary of the Task `task_id` in the drawer as soon as the board can show it:
    /// at once on a loaded board that has it, else once it has loaded. A loaded board that does
    /// not have it loads again, as the Task may have come into the List since; a Task the board
    /// loaded since it was asked for does not have is reported gone, with a notice. Nothing
    /// opens on a board that failed to load. The Comment `comment` of the Task, when given, is
    /// brought into view once it shows, its thread unfolded as the Task opens for a reply.
    pub fn open_task(
        &mut self,
        task_id: &str,
        comment: Option<CommentAt<'_>>,
        cx: &mut Context<Self>,
    ) {
        self.comment_to_show.ask(task_id, comment);
        self.thread_to_unfold = comment
            .and_then(|comment| comment.thread_id)
            .map(|thread_id| (task_id.to_owned(), thread_id.to_owned()));
        let opening = self.task_to_open.ask(task_id, self.content.get());
        self.follow(opening, cx);
    }

    /// The Comment of the selected Task to bring into view, asked for with the Task, once its
    /// Comments show it.
    pub fn comment_to_show(&self) -> Option<ShownComment<'_>> {
        let thread = self
            .comment_to_show
            .thread_id()
            .and_then(|thread_id| self.thread(thread_id));
        self.comment_to_show
            .shown(self.selection.task_id(), self.selection.comments(), thread)
    }

    /// Opens or reports gone the Task asked for, now that the board has loaded or failed to.
    fn settle_task_to_open(&mut self, cx: &mut Context<Self>) {
        let opening = self.task_to_open.board_loaded(self.content.get());
        self.follow(opening, cx);
    }

    /// Does what `opening` says of the Task asked for.
    fn follow(&mut self, opening: Opening, cx: &mut Context<Self>) {
        match opening {
            Opening::Open(task_id) => {
                self.select_task(&task_id, cx);
                self.unfold_thread_asked(&task_id, cx);
            }
            Opening::Reload => self.reload(cx),
            Opening::Gone(task_id) => self.report_gone(&task_id, cx),
            Opening::Nothing => {}
        }
    }

    /// Unfolds the thread asked for with the Task `task_id`, now that it opened.
    fn unfold_thread_asked(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if let Some((task, thread_id)) = self.thread_to_unfold.take()
            && task == task_id
        {
            self.unfold_thread(&thread_id, cx);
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
    /// loads its Comments in place of a load in flight. A Task ClickUp has not created yet does
    /// not open.
    pub fn select_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if self.creations.is_pending(task_id) {
            return;
        }
        if self.selection.select(task_id) {
            self.comment_to_show.follow_selection(Some(task_id));
            self.forget_threads();
            self.load_comments(cx);
            self.read_status_history(cx);
            self.load_members(cx);
            cx.emit(TaskOpened {
                task_id: task_id.to_owned(),
            });
            cx.notify();
        }
    }

    /// Closes the drawer, and stops loading the Comments it no longer shows.
    pub fn close_task(&mut self, cx: &mut Context<Self>) {
        self.comment_to_show.follow_selection(None);
        if self.selection.close() {
            cx.notify();
        }
    }

    /// Loads the Comments of the selected Task again, after they failed to.
    pub fn reload_comments(&mut self, cx: &mut Context<Self>) {
        self.load_comments(cx);
        cx.notify();
    }

    /// Loads the newest page of Comments of the selected Task, one request, so that they show
    /// at once; the older ones load after them.
    fn load_comments(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.selection.task_id().map(str::to_owned) else {
            return;
        };
        let client = Arc::clone(&self.client);
        let load = RuntimeBridge::load(
            async move { client.newest_comments(&task_id).await },
            Self::finish_comments,
            cx,
        );
        self.selection.load_comments(load);
    }

    fn finish_comments(&mut self, result: Result<NewestComments, Error>, cx: &mut Context<Self>) {
        if let Err(error) = &result {
            Self::take_in_failure(error, cx);
        }
        match result {
            Ok(NewestComments {
                mut comments,
                older,
            }) => {
                self.without_comments_deleting(&mut comments, cx);
                self.selection
                    .finish_comments(Ok(comments), older.is_some());
                if let Some(older) = older {
                    self.load_older_comments(older, cx);
                }
            }
            Err(error) => self.selection.finish_comments(Err(error), false),
        }
        cx.notify();
    }

    /// Loads the Comments of the selected Task older than those shown, from `from`.
    fn load_older_comments(&mut self, from: OlderComments, cx: &mut Context<Self>) {
        let Some(task_id) = self.selection.task_id().map(str::to_owned) else {
            return;
        };
        let client = Arc::clone(&self.client);
        let read_task_id = task_id.clone();
        let load = RuntimeBridge::load(
            async move { client.older_comments(&read_task_id, &from).await },
            move |board: &mut Self, result, cx| board.finish_older_comments(&task_id, result, cx),
            cx,
        );
        self.selection.load_older_comments(load);
    }

    fn finish_older_comments(
        &mut self,
        task_id: &str,
        result: Result<Vec<Comment>, Error>,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = &result {
            Self::take_in_failure(error, cx);
        }
        let result = result.map(|mut older| {
            self.without_comments_deleting(&mut older, cx);
            older
        });
        if self.selection.finish_older_comments(task_id, result) {
            cx.notify();
        }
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
        self.move_with_undo(task_id, status, cx);
        cx.notify();
    }

    /// Moves the Task `task_id` to the Status `status` at once, asks ClickUp to make the
    /// same move, and returns the move. Nothing happens for the Status the Task is already at,
    /// nor for a Task ClickUp has not created yet. A move of several Tasks at once counts its
    /// request in `tally`, which tells ClickUp's refusals together.
    fn move_task(
        &mut self,
        task_id: &str,
        status: &str,
        tally: Option<TallyId>,
        cx: &mut Context<Self>,
    ) -> Option<TaskMove> {
        if self.creations.is_pending(task_id) {
            return None;
        }
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return None;
        };
        let task_move = TaskMove::apply(content, task_id, status)?;
        let moved = task_move.clone();
        let number = self.moves.land(task_id);
        self.refresh.move_started(task_id);
        if let Some(tally) = tally {
            self.tallies.sent(tally);
        }
        let client = Arc::clone(&self.client);
        let (task_id, status) = (task_id.to_owned(), status.to_owned());
        let request = RuntimeBridge::load(
            async move { client.move_task(&task_id, &status).await },
            move |board: &mut Self, result, cx| {
                board.finish_move(number, &task_move, tally, result, cx);
            },
            cx,
        );
        self.moves.send(number, request);
        Some(moved)
    }

    fn finish_move(
        &mut self,
        number: u64,
        task_move: &TaskMove,
        tally: Option<TallyId>,
        result: Result<clickup::Task, Error>,
        cx: &mut Context<Self>,
    ) {
        self.moves.answered(number);
        self.refresh.move_settled(&task_move.task_id);
        // A board loading again or that failed to has no moved Task to settle or roll back, but
        // a refused move is still told.
        let content = match self.content.get_mut() {
            BoardState::Loaded(content) => Some(content),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
        match result {
            Ok(answered) => {
                if let Some(content) = content {
                    task_move.settle(content, answered);
                }
                self.tally_answer(tally, Ok(()), cx);
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                let Refusal {
                    task_name,
                    rolled_back,
                } = task_move.refuse(content);
                if rolled_back {
                    self.moves.land(&task_move.task_id);
                    self.close_overtaken_undo_toasts(cx);
                }
                if tally.is_some() {
                    self.tally_answer(tally, Err(error), cx);
                } else {
                    self.show_notice(Notice::MoveRefused { task_name, error }, cx);
                }
            }
        }
        // A move ClickUp took is one more Status in the history of the Task.
        self.read_status_history(cx);
        cx.notify();
    }

    /// Shows `notice` in the toasts of the shell, until it is closed or hides by itself.
    fn show_notice(&self, notice: Notice, cx: &mut Context<Self>) {
        self.toasts
            .update(cx, |toasts, cx| toasts.show_error(notice, cx));
    }

    /// Tells the views that the Session ended when `error`, the failure of a request of the
    /// board, [`ends_session`].
    fn take_in_failure(error: &Error, cx: &mut Context<Self>) {
        if ends_session(error) {
            cx.emit(SessionRefused);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};

    use super::*;

    /// A ClickUp URL nothing answers at: the reads a test starts never come back.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

    /// The board of a List, its first read in flight, and whether it told that the Session ended.
    pub(super) fn board_telling_refusals(
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, Rc<Cell<bool>>) {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
            // The cards and rows open gpui-kit popovers, which read its theme as they draw.
            gpui_kit::init(cx);
        });
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let filter = cx.new(|_| Filter::default());
        let board = cx.new(|cx| {
            Board::new(
                List {
                    id: "900".to_owned(),
                    name: "Sprint".to_owned(),
                    color: None,
                },
                Arc::new(client),
                crate::features::board::fixtures::user("183", "Maya Chen"),
                filter,
                true,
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

    /// A board that has loaded `content`, for the tests of the views that read it.
    pub(crate) fn loaded_board(cx: &mut TestAppContext, content: BoardContent) -> Entity<Board> {
        let (board, _) = board_telling_refusals(cx);
        board.update(cx, |board, _| {
            board.content.set(BoardState::Loaded(content))
        });
        board
    }

    /// Shows `content` on `board` as its first read would, for the tests of the views that watch
    /// the board load.
    pub(crate) fn show_loaded(
        board: &Entity<Board>,
        content: BoardContent,
        cx: &mut VisualTestContext,
    ) {
        board.update(cx, |board, cx| {
            board.content.set(BoardState::Loaded(content));
            cx.notify();
        });
    }

    /// Applies `fresh` to `board` as a Refresh reading the whole board again does: a Remote
    /// change.
    pub(crate) fn refresh_board(
        board: &Entity<Board>,
        fresh: BoardContent,
        cx: &mut VisualTestContext,
    ) {
        board.update(cx, |board, cx| {
            let whole = board.refresh.read_board(Now::current());
            board.finish_board(whole.number, Ok(fresh), cx);
        });
    }

    /// Answers the read of the columns of the List view of `board` with `columns`.
    pub(crate) fn answer_list_columns(
        board: &Entity<Board>,
        columns: Option<clickup::ListColumns>,
        cx: &mut VisualTestContext,
    ) {
        board.update(cx, |board, cx| board.finish_list_columns(Ok(columns), cx));
    }

    /// Answers the read of the members of the List of `board` with `members`.
    pub(crate) fn answer_members(
        board: &Entity<Board>,
        members: Vec<clickup::User>,
        cx: &mut VisualTestContext,
    ) {
        board.update(cx, |board, cx| board.finish_members(Ok(members), cx));
    }

    /// Answers the read of the tags of the Space `space_id` with `tags`.
    pub(crate) fn answer_space_tags(
        board: &Entity<Board>,
        space_id: &str,
        tags: Vec<clickup::Tag>,
        cx: &mut VisualTestContext,
    ) {
        board.update(cx, |board, cx| {
            board.finish_space_tags(space_id.to_owned(), Ok(tags), cx);
        });
    }

    /// Answers the read of the Comments of the selected Task of `board` with `comments`.
    pub(crate) fn answer_comments(
        board: &Entity<Board>,
        comments: Vec<Comment>,
        cx: &mut VisualTestContext,
    ) {
        let newest = NewestComments {
            comments,
            older: None,
        };
        board.update(cx, |board, cx| board.finish_comments(Ok(newest), cx));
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

    /// The Comment `id`, written `minute` minutes into the epoch.
    fn comment(id: &str, minute: u64) -> Comment {
        Comment {
            id: id.to_owned(),
            author: crate::features::board::fixtures::user("7", "Theo Martin"),
            date: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(minute * 60)),
            text: format!("Comment {id}"),
            images: Vec::new(),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    /// The ids of the Comments `board` shows, or none while they are not loaded.
    fn shown_ids(board: &Entity<Board>, cx: &TestAppContext) -> Option<Vec<String>> {
        board.read_with(cx, |board, _| match board.comments() {
            CommentsState::Loaded(comments) => {
                Some(comments.iter().map(|comment| comment.id.clone()).collect())
            }
            CommentsState::Loading | CommentsState::Failed(_) => None,
        })
    }

    /// A board whose Task `a` is selected and shows its newest Comments, c3 and c4.
    fn board_showing_newest_comments(cx: &mut TestAppContext) -> Entity<Board> {
        let (board, _) = board_telling_refusals(cx);
        board.update(cx, |board, cx| {
            board.select_task("a", cx);
            let newest = NewestComments {
                comments: vec![comment("c3", 3), comment("c4", 4)],
                older: None,
            };
            board.finish_comments(Ok(newest), cx);
        });
        board
    }

    #[test]
    fn the_newest_comments_show_before_the_older_ones_load() {
        let mut cx = TestAppContext::single();

        let board = board_showing_newest_comments(&mut cx);

        assert_eq!(shown_ids(&board, &cx), Some(vec!["c3".into(), "c4".into()]));
    }

    #[test]
    fn the_older_comments_show_before_the_newest_once_loaded() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_older_comments("a", Ok(vec![comment("c1", 1), comment("c2", 2)]), cx);
        });

        let expected = ["c1", "c2", "c3", "c4"].map(String::from).to_vec();
        assert_eq!(shown_ids(&board, &cx), Some(expected));
    }

    #[test]
    fn the_older_comments_of_another_task_change_nothing() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.finish_older_comments("b", Ok(vec![comment("c1", 1)]), cx);
        });

        assert_eq!(shown_ids(&board, &cx), Some(vec!["c3".into(), "c4".into()]));
    }

    #[test]
    fn older_comments_that_fail_to_load_show_why_in_place_of_the_comments() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);

        board.update(&mut cx, |board, cx| {
            let failure = Error::Api {
                status: 500,
                message: None,
                code: None,
            };
            board.finish_older_comments("a", Err(failure), cx);
        });

        let failed = board.read_with(&cx, |board, _| {
            matches!(board.comments(), CommentsState::Failed(_))
        });
        assert!(failed);
    }

    fn ids(names: &[&str]) -> Option<Vec<String>> {
        Some(names.iter().map(|name| (*name).to_owned()).collect())
    }

    /// Opens the Task `b`, then the Task `a` again.
    fn reopen_task_a(board: &Entity<Board>, cx: &mut TestAppContext) {
        board.update(cx, |board, cx| {
            board.select_task("b", cx);
            board.select_task("a", cx);
        });
    }

    /// Answers the read of the newest Comments of the selected Task with `comments`.
    fn answer_newest(board: &Entity<Board>, comments: Vec<Comment>, cx: &mut TestAppContext) {
        board.update(cx, |board, cx| {
            let newest = NewestComments {
                comments,
                older: None,
            };
            board.finish_comments(Ok(newest), cx);
        });
    }

    #[test]
    fn a_task_opened_again_shows_its_comments_at_once() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);

        reopen_task_a(&board, &mut cx);

        assert_eq!(shown_ids(&board, &cx), ids(&["c3", "c4"]));
    }

    #[test]
    fn a_task_opened_for_the_first_time_shows_its_comments_loading() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);

        board.update(&mut cx, |board, cx| board.select_task("b", cx));

        assert_eq!(shown_ids(&board, &cx), None);
    }

    #[test]
    fn the_comments_read_again_replace_those_shown_again() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);
        reopen_task_a(&board, &mut cx);

        // c3 was deleted in ClickUp meanwhile, and c5 posted.
        answer_newest(&board, vec![comment("c4", 4), comment("c5", 5)], &mut cx);

        assert_eq!(shown_ids(&board, &cx), ids(&["c4", "c5"]));
    }

    #[test]
    fn the_older_comments_read_again_replace_those_shown_again() {
        let mut cx = TestAppContext::single();
        let board = board_showing_newest_comments(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.finish_older_comments("a", Ok(vec![comment("c1", 1), comment("c2", 2)]), cx);
        });
        reopen_task_a(&board, &mut cx);
        board.update(&mut cx, |board, _| {
            // A full page: the older Comments load after it.
            let newest = vec![comment("c3", 3), comment("c4", 4)];
            board.selection.finish_comments(Ok(newest), true);
        });

        // c1 was deleted in ClickUp meanwhile.
        board.update(&mut cx, |board, cx| {
            board.finish_older_comments("a", Ok(vec![comment("c2", 2)]), cx);
        });

        assert_eq!(shown_ids(&board, &cx), ids(&["c2", "c3", "c4"]));
    }

    #[test]
    fn the_search_matches_a_task_by_the_name_it_was_renamed_to_since_it_was_last_searched() {
        let mut cx = TestAppContext::single();
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![crate::features::board::fixtures::status("to do")],
                tasks: vec![crate::features::board::fixtures::task("a", "to do", 0.)],
            },
        );
        let filter = board.read_with(&cx, |board, _| board.filter().clone());
        filter.update(&mut cx, |filter, _| {
            filter.set_search("week");
        });
        let keeps_a = |cx: &mut TestAppContext| {
            board.read_with(cx, |board, cx| {
                let BoardState::Loaded(content) = board.content.get() else {
                    return false;
                };
                board.task_filter(cx).keeps(&content.tasks[0], false)
            })
        };
        let before = keeps_a(&mut cx);

        board.update(&mut cx, |board, _| {
            if let BoardState::Loaded(content) = board.content.get_mut() {
                "Week grid".clone_into(&mut content.tasks[0].name);
            }
        });

        assert_eq!((before, keeps_a(&mut cx)), (false, true));
    }
}
