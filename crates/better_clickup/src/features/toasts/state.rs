//! The toasts of the shell, which outlive the Board of the List they are about, in order, each
//! until it is closed or hides by itself, and where the stack floats: the error notices of the
//! board, and the Undo toasts of the Tasks taken off their List. ClickUp is asked to remove such a
//! Task only once its Undo toast closes (ADR 0011), so undoing it sends nothing.

mod bulk_change;
mod bulk_tallies;
mod status_change;
mod waiting;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{Client, Error};
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Global, Task, WeakEntity};

use super::comment_deletion::{CommentDeletion, CommentDeletionEnded};
use crate::features::board::{Board, Notice, Removal};
use crate::services::RuntimeBridge;

use bulk_change::SentBulkRestore;
#[cfg(test)]
pub(crate) use bulk_change::sent_bulk_restores;
pub use bulk_change::{BulkChange, BulkChangeKind, BulkEdit, BulkValue};
pub use bulk_tallies::{BulkTallies, TallyId};
use status_change::SentRestore;
#[cfg(test)]
pub(crate) use status_change::sent_status_restores;
pub use status_change::{StatusChange, StatusMove};

/// How long a toast stays before it hides by itself.
const TOAST_LIFETIME: Duration = Duration::from_secs(6);
/// How many toasts show at once: the oldest leaves as another one comes.
const MAX_TOASTS: usize = 3;

/// Names one toast for as long as the app runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

impl ToastId {
    /// The number of the toast, which keys what is drawn of it.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// A toast of the stack, which hides by itself after a while.
pub struct Toast {
    id: ToastId,
    content: ToastContent,
    countdown: Countdown,
    /// Hides the toast once its time is up, while its countdown runs; dropped with it.
    _expiry: Option<Task<()>>,
}

/// How long a toast has left to show: it counts down while the stack runs, and holds while the
/// stack is paused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Countdown {
    /// The time left when the countdown last started to run, or for as long as it holds.
    left: Duration,
    /// When the countdown last started to run; none while it holds.
    since: Option<Instant>,
}

impl Countdown {
    /// How long a toast shows in all, when nothing pauses it.
    pub const LIFETIME: Duration = TOAST_LIFETIME;

    /// The time left at `now`.
    pub fn left_at(self, now: Instant) -> Duration {
        match self.since {
            Some(since) => self
                .left
                .saturating_sub(now.saturating_duration_since(since)),
            None => self.left,
        }
    }

    /// Whether the countdown runs.
    pub fn is_running(self) -> bool {
        self.since.is_some()
    }

    /// A whole lifetime counting down from `now`, for the tests of what draws a countdown.
    #[cfg(test)]
    pub fn running_from(now: Instant) -> Self {
        Self {
            left: TOAST_LIFETIME,
            since: Some(now),
        }
    }

    /// The countdown held at `now`, with the time it had left then.
    fn hold(self, now: Instant) -> Self {
        Self {
            left: self.left_at(now),
            since: None,
        }
    }

    /// The countdown running again from `now`, with the time it had left.
    fn run(self, now: Instant) -> Self {
        Self {
            left: self.left,
            since: Some(now),
        }
    }
}

/// What a toast is about.
pub enum ToastContent {
    /// An error notice.
    Error(Notice),
    /// The Undo toast of a Task taken off its List, removed in ClickUp once the toast closes.
    Removal(Box<TaskRemoval>),
    /// The Undo toast of a Comment taken off its Task, deleted in ClickUp once the toast closes.
    CommentDeletion(Box<CommentDeletion>),
    /// The Undo toast of a Task moved to another Status, which ClickUp already took.
    StatusChange(Box<StatusChange>),
    /// The Undo toast of a change made to several Tasks at once from the bulk bar, which
    /// ClickUp already took.
    BulkChange(Box<BulkChange>),
}

impl Toast {
    pub fn id(&self) -> ToastId {
        self.id
    }

    pub fn content(&self) -> &ToastContent {
        &self.content
    }

    /// How long the toast has left to show.
    pub fn countdown(&self) -> Countdown {
        self.countdown
    }

    /// What the toast tells, when it is an error notice.
    #[cfg(test)]
    pub fn notice(&self) -> Option<&Notice> {
        match &self.content {
            ToastContent::Error(notice) => Some(notice),
            ToastContent::Removal(_)
            | ToastContent::StatusChange(_)
            | ToastContent::CommentDeletion(_)
            | ToastContent::BulkChange(_) => None,
        }
    }

    /// Whether the toast is an Undo toast, which its Undo button can take back.
    fn is_undoable(&self) -> bool {
        !matches!(self.content, ToastContent::Error(_))
    }

    /// The Task the toast can bring back, when it is the Undo toast of a removal.
    fn removal(&self) -> Option<&TaskRemoval> {
        match &self.content {
            ToastContent::Removal(removal) => Some(removal.as_ref()),
            ToastContent::Error(_)
            | ToastContent::StatusChange(_)
            | ToastContent::CommentDeletion(_)
            | ToastContent::BulkChange(_) => None,
        }
    }

    /// The Comment the toast can bring back, when it is the Undo toast of a Comment deletion.
    fn comment_deletion(&self) -> Option<&CommentDeletion> {
        match &self.content {
            ToastContent::CommentDeletion(deletion) => Some(deletion.as_ref()),
            ToastContent::Error(_)
            | ToastContent::Removal(_)
            | ToastContent::StatusChange(_)
            | ToastContent::BulkChange(_) => None,
        }
    }
}

/// The Tasks taken off the board of their List by one action, which ClickUp is asked to archive
/// or delete once its Undo toast closes.
pub struct TaskRemoval {
    removal: Removal,
    list_id: String,
    /// The Tasks as the board had them, to put them back in their place.
    tasks: Vec<clickup::Task>,
    /// The client of the Session the Tasks were taken off in.
    client: Arc<Client>,
}

impl TaskRemoval {
    /// The Tasks `tasks` of the List `list_id`, to `removal` through `client`.
    pub fn new(
        removal: Removal,
        list_id: &str,
        tasks: Vec<clickup::Task>,
        client: Arc<Client>,
    ) -> Self {
        Self {
            removal,
            list_id: list_id.to_owned(),
            tasks,
            client,
        }
    }

    pub fn removal(&self) -> Removal {
        self.removal
    }

    pub fn tasks(&self) -> &[clickup::Task] {
        &self.tasks
    }
}

/// The removal of one Task sent to ClickUp, kept until ClickUp answers it.
struct SentRemoval {
    removal: Removal,
    list_id: String,
    task: clickup::Task,
    _request: Task<()>,
}

/// The deletion of a Comment sent to ClickUp, kept until ClickUp answers it.
struct SentCommentDeletion {
    deletion: CommentDeletion,
    _request: Task<()>,
}

/// That a removal is over, for the board of its List: the Task left the List in ClickUp, or it
/// comes back, undone or refused by ClickUp.
pub struct RemovalEnded {
    pub list_id: String,
    pub task: clickup::Task,
    /// Whether the Task comes back to its List.
    pub restored: bool,
}

/// Where the stack floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToastPlacement {
    /// Near the bottom of the window, where no dock is.
    Bottom,
    /// Over the dock of the List shown, slid sideways by `shift` logical pixels with it.
    OverDock { shift: f32 },
}

/// The toasts of the shell. One for the app, from [`Toasts::global`].
pub struct Toasts {
    /// Oldest first.
    toasts: Vec<Toast>,
    /// The removals whose Undo toast closed, until ClickUp answers them.
    sent: Vec<SentRemoval>,
    /// The Comment deletions whose Undo toast closed, until ClickUp answers them.
    sent_comments: Vec<SentCommentDeletion>,
    /// The Statuses sent back to ClickUp by undoing a move with no Board of its List to do it,
    /// until ClickUp answers them.
    restores: Vec<SentRestore>,
    /// The values sent back to ClickUp by undoing a bulk change with no Board of its List to do
    /// it, until ClickUp answers them.
    bulk_restores: Vec<SentBulkRestore>,
    /// How ClickUp answers those undos, to tell its refusals together.
    tallies: BulkTallies,
    /// The Board open on each List, by the id of the List, which undoes the moves of its Tasks.
    boards: HashMap<String, WeakEntity<Board>>,
    next_id: u64,
    /// Whether the main area shows a List, with its dock.
    list_shown: bool,
    /// How far the dock of the List is slid sideways, from its centre.
    dock_shift: f32,
    /// Whether the time of every toast holds, while the pointer is over the stack.
    paused: bool,
    /// Those waiting for ClickUp to answer every removal and Comment deletion sent, as the app or
    /// the Session ends.
    answer_waiters: Vec<tokio::sync::oneshot::Sender<()>>,
}

struct GlobalToasts(Entity<Toasts>);

impl EventEmitter<RemovalEnded> for Toasts {}

impl EventEmitter<CommentDeletionEnded> for Toasts {}

impl Global for GlobalToasts {}

impl Toasts {
    /// The toasts of the app, made the first time they are asked for.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(GlobalToasts(toasts)) = cx.try_global::<GlobalToasts>() {
            return toasts.clone();
        }
        let toasts = cx.new(|_| Self::new());
        cx.set_global(GlobalToasts(toasts.clone()));
        toasts
    }

    fn new() -> Self {
        Self {
            toasts: Vec::new(),
            sent: Vec::new(),
            sent_comments: Vec::new(),
            restores: Vec::new(),
            bulk_restores: Vec::new(),
            tallies: BulkTallies::default(),
            boards: HashMap::new(),
            next_id: 0,
            list_shown: false,
            dock_shift: 0.,
            paused: false,
            answer_waiters: Vec::new(),
        }
    }

    /// The toasts showing, oldest first.
    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    /// Shows `notice` in front of the stack until it is closed or hides by itself. The oldest
    /// toast leaves when the stack is full.
    pub fn show_error(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.push(ToastContent::Error(notice), cx);
    }

    /// Shows the Undo toast of `removal`, a Task just taken off its List, in front of the stack.
    /// ClickUp is asked for `removal` once its toast closes, or once newer toasts push it out of
    /// the stack.
    pub fn show_removal(&mut self, removal: TaskRemoval, cx: &mut Context<Self>) {
        self.push(ToastContent::Removal(Box::new(removal)), cx);
    }

    /// Shows the Undo toast of `deletion`, a Comment just taken off its Task, in front of the
    /// stack. ClickUp is asked to delete the Comment once its toast closes.
    pub fn show_comment_deletion(&mut self, deletion: CommentDeletion, cx: &mut Context<Self>) {
        self.push(ToastContent::CommentDeletion(Box::new(deletion)), cx);
    }

    /// Whether the Comment `comment_id` was taken off its Task and ClickUp has not deleted it
    /// yet: a read of the Comments keeps it away.
    pub fn is_deleting_comment(&self, comment_id: &str) -> bool {
        let shown = self.toasts.iter().filter_map(Toast::comment_deletion);
        let sent = self.sent_comments.iter().map(|sent| &sent.deletion);
        shown
            .chain(sent)
            .any(|deletion| deletion.comment().id == comment_id)
    }

    /// Asks ClickUp to delete the Comment of `deletion`, and keeps it until ClickUp answers.
    fn send_comment_deletion(&mut self, deletion: CommentDeletion, cx: &mut Context<Self>) {
        let client = deletion.client();
        let comment_id = deletion.comment().id.clone();
        let answered_id = comment_id.clone();
        let request = RuntimeBridge::load(
            async move { client.delete_comment(&comment_id).await },
            move |toasts: &mut Self, result, cx| {
                toasts.finish_comment_deletion(&answered_id, result, cx);
            },
            cx,
        );
        self.sent_comments.push(SentCommentDeletion {
            deletion,
            _request: request,
        });
    }

    /// Takes in ClickUp's answer to the deletion of the Comment `comment_id`: it stays away once
    /// deleted, and comes back with an error toast when ClickUp refused.
    pub(crate) fn finish_comment_deletion(
        &mut self,
        comment_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self
            .sent_comments
            .iter()
            .position(|sent| sent.deletion.comment().id == comment_id)
        else {
            return;
        };
        let sent = self.sent_comments.remove(place);
        let refused = result.is_err();
        if let Err(error) = result {
            self.show_error(Notice::CommentNotDeleted { error }, cx);
        }
        cx.emit(sent.deletion.ended(refused));
        self.tell_answered();
    }

    /// Shows `content` in front of the stack until it is closed or hides by itself. The oldest
    /// toast leaves when the stack is full.
    fn push(&mut self, content: ToastContent, cx: &mut Context<Self>) {
        let id = ToastId(self.next_id);
        self.next_id += 1;
        let held = Countdown {
            left: TOAST_LIFETIME,
            since: None,
        };
        let (countdown, expiry) = if self.paused {
            (held, None)
        } else {
            let now = cx.background_executor().now();
            (held.run(now), Some(expire(id, TOAST_LIFETIME, cx)))
        };
        self.toasts.push(Toast {
            id,
            content,
            countdown,
            _expiry: expiry,
        });
        if self.toasts.len() > MAX_TOASTS {
            let oldest = self.toasts[0].id;
            self.dismiss(oldest, cx);
        }
        cx.notify();
    }

    /// Takes the toast `id` away, if it still shows. The removal of an Undo toast is sent to
    /// ClickUp.
    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let Some(toast) = self.take(id) else {
            return;
        };
        match toast.content {
            ToastContent::Removal(removal) => self.send(*removal, cx),
            ToastContent::CommentDeletion(deletion) => self.send_comment_deletion(*deletion, cx),
            ToastContent::Error(_)
            | ToastContent::StatusChange(_)
            | ToastContent::BulkChange(_) => {}
        }
        cx.notify();
    }

    /// Takes the Undo toast `id` away and undoes what it tells: Tasks taken off their List, or a
    /// Comment taken off its Task, go back to the board of their List, sending nothing; a Task
    /// moved goes back to the Status it was at; the Tasks of a bulk change go back to their own
    /// previous values. Nothing happens for a toast that is not an Undo toast, or no longer shows.
    pub fn undo(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let undoable = self
            .toasts
            .iter()
            .any(|toast| toast.id == id && toast.is_undoable());
        if !undoable {
            return;
        }
        match self.take(id).map(|toast| toast.content) {
            Some(ToastContent::Removal(removal)) => {
                for task in removal.tasks {
                    emit_ended(removal.list_id.clone(), task, true, cx);
                }
            }
            Some(ToastContent::CommentDeletion(deletion)) => cx.emit(deletion.ended(true)),
            Some(ToastContent::StatusChange(change)) => self.undo_status_change(*change, cx),
            Some(ToastContent::BulkChange(change)) => self.undo_bulk_change(*change, cx),
            Some(ToastContent::Error(_)) | None => {}
        }
        cx.notify();
    }

    /// Undoes the newest Undo toast, as Ctrl+Z does; the next call undoes the one behind it.
    /// Error toasts have nothing to undo and are passed over.
    pub fn undo_newest(&mut self, cx: &mut Context<Self>) {
        let newest = self.toasts.iter().rev().find(|toast| toast.is_undoable());
        if let Some(id) = newest.map(Toast::id) {
            self.undo(id, cx);
        }
    }

    /// Whether the Task `task_id` was taken off its List and ClickUp has not removed it yet:
    /// a read of the board keeps it away.
    pub fn is_removing(&self, task_id: &str) -> bool {
        let shown = self
            .toasts
            .iter()
            .filter_map(Toast::removal)
            .flat_map(|removal| &removal.tasks);
        let sent = self.sent.iter().map(|sent| &sent.task);
        shown.chain(sent).any(|task| task.id == task_id)
    }

    /// Takes the toast `id` out of the stack, if it shows. An emptied stack is no longer paused:
    /// no pointer can be over it.
    fn take(&mut self, id: ToastId) -> Option<Toast> {
        let place = self.toasts.iter().position(|toast| toast.id == id)?;
        let toast = self.toasts.remove(place);
        if self.toasts.is_empty() {
            self.paused = false;
        }
        Some(toast)
    }

    /// Whether the time of every toast holds.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Holds the time of every toast while `paused`, as the pointer is over the stack, and lets
    /// each run again for the time it had left once the pause ends.
    pub fn set_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        if self.paused == paused || self.toasts.is_empty() {
            return;
        }
        self.paused = paused;
        let now = cx.background_executor().now();
        for toast in &mut self.toasts {
            if paused {
                toast.countdown = toast.countdown.hold(now);
                toast._expiry = None;
            } else {
                toast.countdown = toast.countdown.run(now);
                toast._expiry = Some(expire(toast.id, toast.countdown.left, cx));
            }
        }
        cx.notify();
    }

    /// Asks ClickUp for `removal`, one request per Task, and keeps each until ClickUp answers.
    fn send(&mut self, removal: TaskRemoval, cx: &mut Context<Self>) {
        for task in removal.tasks {
            let client = Arc::clone(&removal.client);
            self.send_one(removal.removal, &removal.list_id, task, client, cx);
        }
    }

    /// Asks ClickUp for `kind` of the Task `task` of the List `list_id`, and keeps it until
    /// ClickUp answers.
    fn send_one(
        &mut self,
        kind: Removal,
        list_id: &str,
        task: clickup::Task,
        client: Arc<Client>,
        cx: &mut Context<Self>,
    ) {
        let task_id = task.id.clone();
        let answered_id = task_id.clone();
        let request = RuntimeBridge::load(
            async move {
                match kind {
                    Removal::Archive => client.archive_task(&task_id).await,
                    Removal::Delete => client.delete_task(&task_id).await,
                }
            },
            move |toasts: &mut Self, result, cx| toasts.finish_removal(&answered_id, result, cx),
            cx,
        );
        self.sent.push(SentRemoval {
            removal: kind,
            list_id: list_id.to_owned(),
            task,
            _request: request,
        });
    }

    /// Takes in ClickUp's answer to the removal of the Task `task_id`: the Task stays away once
    /// removed, and comes back with an error toast when ClickUp refused.
    pub(crate) fn finish_removal(
        &mut self,
        task_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self.sent.iter().position(|sent| sent.task.id == task_id) else {
            return;
        };
        let sent = self.sent.remove(place);
        if let Err(error) = result {
            let notice = Notice::TaskNotRemoved {
                task_name: sent.task.name.clone(),
                removal: sent.removal,
                error,
            };
            self.show_error(notice, cx);
            emit_ended(sent.list_id, sent.task, true, cx);
        } else {
            emit_ended(sent.list_id, sent.task, false, cx);
        }
        self.tell_answered();
    }

    /// Where the stack floats: over the dock while the main area shows a List.
    pub fn placement(&self) -> ToastPlacement {
        if self.list_shown {
            ToastPlacement::OverDock {
                shift: self.dock_shift,
            }
        } else {
            ToastPlacement::Bottom
        }
    }

    /// Tells whether the main area shows a List, whose dock the stack floats over.
    pub fn set_list_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.list_shown != shown {
            self.list_shown = shown;
            cx.notify();
        }
    }

    /// Tells how far the dock of the List is slid sideways, `shift` logical pixels from its
    /// centre, left when negative.
    pub fn set_dock_shift(&mut self, shift: f32, cx: &mut Context<Self>) {
        if self.dock_shift != shift {
            self.dock_shift = shift;
            cx.notify();
        }
    }
}

/// Hides the toast `id` once `left` has passed.
fn expire(id: ToastId, left: Duration, cx: &mut Context<Toasts>) -> Task<()> {
    cx.spawn(async move |toasts, cx| {
        cx.background_executor().timer(left).await;
        // Toasts already released have nothing left to hide.
        toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx)).ok();
    })
}

/// Tells the board of the List `list_id` that the removal of its Task `task` is over: the Task
/// comes back when `restored`.
fn emit_ended(list_id: String, task: clickup::Task, restored: bool, cx: &mut Context<Toasts>) {
    cx.emit(RemovalEnded {
        list_id,
        task,
        restored,
    });
}

/// What `read` makes of the notice of the newest toast of the app, for the tests of what shows
/// one.
#[cfg(test)]
pub(crate) fn newest_notice<R>(cx: &mut App, read: impl FnOnce(Option<&Notice>) -> R) -> R {
    let toasts = Toasts::global(cx);
    read(toasts.read(cx).toasts().last().and_then(Toast::notice))
}

/// The ids of the Tasks whose removal was sent to ClickUp and not answered yet, for the tests of
/// what sends one.
#[cfg(test)]
pub(crate) fn sent_removals(cx: &mut App) -> Vec<String> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .sent
        .iter()
        .map(|sent| sent.task.id.clone())
        .collect()
}

/// The ids of the Comments whose deletion was sent to ClickUp and not answered yet, for the tests
/// of what sends one.
#[cfg(test)]
pub(crate) fn sent_comment_deletions(cx: &mut App) -> Vec<String> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .sent_comments
        .iter()
        .map(|sent| sent.deletion.comment().id.clone())
        .collect()
}

/// The newest Undo toast of the app, for the tests of what shows one.
#[cfg(test)]
pub(crate) fn newest_undo_toast(cx: &mut App) -> Option<ToastId> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .toasts()
        .iter()
        .rev()
        .find(|toast| toast.is_undoable())
        .map(Toast::id)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use clickup::Error;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::board::fixtures::task;

    /// A ClickUp URL nothing listens at, for the client the removals are sent with.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(Toasts::global)
    }

    fn task_gone(list_name: &str) -> Notice {
        Notice::TaskGone {
            list_name: list_name.to_owned(),
        }
    }

    /// The names of the Lists the toasts showing tell a Task is gone from, oldest first.
    fn gone_from(toasts: &Entity<Toasts>, cx: &TestAppContext) -> Vec<String> {
        toasts.read_with(cx, |toasts, _| {
            toasts
                .toasts()
                .iter()
                .map(|toast| match toast.notice() {
                    Some(Notice::TaskGone { list_name }) => list_name.clone(),
                    _ => "other".to_owned(),
                })
                .collect()
        })
    }

    /// The ids of the Tasks whose removal was told over, each with whether it came back.
    type Ended = Rc<RefCell<Vec<(String, bool)>>>;

    /// The toasts of an app whose requests never get an answer, and the removals they tell are
    /// over: a test replays ClickUp's answers with `finish_removal`.
    fn removal_toasts(cx: &mut TestAppContext) -> (Entity<Toasts>, Ended) {
        cx.update(|cx| {
            RuntimeBridge::silent()
                .expect("the runtime starts")
                .install(cx);
        });
        let toasts = toasts(cx);
        let ended = Rc::new(RefCell::new(Vec::new()));
        let told = Rc::clone(&ended);
        cx.update(|cx| {
            cx.subscribe(&toasts, move |_, ended: &RemovalEnded, _| {
                told.borrow_mut()
                    .push((ended.task.id.clone(), ended.restored));
            })
            .detach();
        });
        (toasts, ended)
    }

    /// The `removal` of the Tasks `task_ids` of the List 900, waiting for its Undo toast to
    /// close.
    fn removal_of(removal: Removal, task_ids: &[&str]) -> TaskRemoval {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let tasks = task_ids.iter().map(|id| task(id, "to do", 1.)).collect();
        TaskRemoval::new(removal, "900", tasks, Arc::new(client))
    }

    /// Shows the Undo toast of `removal`, and returns it.
    fn show(toasts: &Entity<Toasts>, removal: TaskRemoval, cx: &mut TestAppContext) -> ToastId {
        toasts.update(cx, |toasts, cx| {
            toasts.show_removal(removal, cx);
            toasts
                .toasts()
                .last()
                .map(Toast::id)
                .expect("the toast shows")
        })
    }

    /// Shows the Undo toast of the archive of the Task `task_id`, and returns it.
    fn show_archive(toasts: &Entity<Toasts>, task_id: &str, cx: &mut TestAppContext) -> ToastId {
        show(toasts, removal_of(Removal::Archive, &[task_id]), cx)
    }

    /// Shows the Undo toast of the deletion of the Tasks `task_ids`, and returns it.
    fn show_deletion(
        toasts: &Entity<Toasts>,
        task_ids: &[&str],
        cx: &mut TestAppContext,
    ) -> ToastId {
        show(toasts, removal_of(Removal::Delete, task_ids), cx)
    }

    fn sent(cx: &mut TestAppContext) -> Vec<String> {
        cx.update(sent_removals)
    }

    fn undo_newest(toasts: &Entity<Toasts>, cx: &mut TestAppContext) {
        toasts.update(cx, |toasts, cx| toasts.undo_newest(cx));
    }

    #[test]
    fn undoing_the_newest_walks_back_the_stack() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        show_archive(&toasts, "b", &mut cx);

        undo_newest(&toasts, &mut cx);
        undo_newest(&toasts, &mut cx);

        let given_back = [("b".to_owned(), true), ("a".to_owned(), true)];
        assert_eq!(*ended.borrow(), given_back);
    }

    #[test]
    fn undoing_the_newest_passes_over_an_error_in_front() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        undo_newest(&toasts, &mut cx);

        assert_eq!(*ended.borrow(), [("a".to_owned(), true)]);
        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn undoing_the_newest_leaves_errors_alone_when_no_undo_toast_shows() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        undo_newest(&toasts, &mut cx);

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn an_archive_waits_for_its_undo_toast_to_close() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);

        show_archive(&toasts, "a", &mut cx);
        cx.executor()
            .advance_clock(TOAST_LIFETIME - Duration::from_millis(1));

        assert!(sent(&mut cx).is_empty());
    }

    #[test]
    fn an_archive_is_sent_once_its_undo_toast_times_out() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);

        cx.executor().advance_clock(TOAST_LIFETIME);

        assert_eq!(sent(&mut cx), ["a"]);
    }

    #[test]
    fn an_archive_is_sent_once_its_undo_toast_is_closed() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        assert_eq!(sent(&mut cx), ["a"]);
    }

    #[test]
    fn three_undo_toasts_stack_and_send_nothing() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);

        for task_id in ["a", "b", "c"] {
            show_archive(&toasts, task_id, &mut cx);
        }

        assert!(sent(&mut cx).is_empty());
        let shown = toasts.read_with(&cx, |toasts, _| toasts.toasts().len());
        assert_eq!(shown, 3);
    }

    #[test]
    fn a_fourth_undo_toast_pushes_out_the_oldest_and_sends_its_archive() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        for task_id in ["a", "b", "c"] {
            show_archive(&toasts, task_id, &mut cx);
        }

        show_archive(&toasts, "d", &mut cx);

        assert_eq!(sent(&mut cx), ["a"]);
        let removing = toasts.read_with(&cx, |toasts, _| {
            ["b", "c", "d"].map(|task_id| toasts.is_removing(task_id))
        });
        assert_eq!(removing, [true; 3]);
    }

    #[test]
    fn an_older_undo_toast_can_still_be_undone() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let oldest = show_archive(&toasts, "a", &mut cx);
        show_archive(&toasts, "b", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.undo(oldest, cx));

        assert_eq!(*ended.borrow(), [("a".to_owned(), true)]);
    }

    #[test]
    fn an_undone_archive_is_never_sent() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.undo(id, cx));
        cx.executor().advance_clock(TOAST_LIFETIME);

        assert!(sent(&mut cx).is_empty());
        assert!(toasts.read_with(&cx, |toasts, _| toasts.toasts().is_empty()));
    }

    #[test]
    fn an_undone_archive_gives_its_task_back() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.undo(id, cx));

        assert_eq!(*ended.borrow(), [("a".to_owned(), true)]);
        assert!(!toasts.read_with(&cx, |toasts, _| toasts.is_removing("a")));
    }

    #[test]
    fn a_task_is_kept_away_until_clickup_archived_it() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));
        assert!(toasts.read_with(&cx, |toasts, _| toasts.is_removing("a")));

        toasts.update(&mut cx, |toasts, cx| toasts.finish_removal("a", Ok(()), cx));

        assert!(!toasts.read_with(&cx, |toasts, _| toasts.is_removing("a")));
        assert_eq!(*ended.borrow(), [("a".to_owned(), false)]);
    }

    #[test]
    fn an_archive_clickup_refuses_gives_its_task_back_with_an_error() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_removal("a", Err(Error::Unauthorized), cx);
        });

        assert_eq!(*ended.borrow(), [("a".to_owned(), true)]);
        let refused = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(
                    notice,
                    Some(Notice::TaskNotRemoved {
                        removal: Removal::Archive,
                        ..
                    })
                )
            })
        });
        assert!(refused);
    }

    /// How long the newest toast has left to show.
    fn newest_time_left(toasts: &Entity<Toasts>, cx: &mut TestAppContext) -> Duration {
        let now = cx.executor().now();
        toasts.read_with(cx, |toasts, _| {
            toasts
                .toasts()
                .last()
                .map(|toast| toast.countdown().left_at(now))
                .expect("a toast shows")
        })
    }

    fn pause(toasts: &Entity<Toasts>, paused: bool, cx: &mut TestAppContext) {
        toasts.update(cx, |toasts, cx| toasts.set_paused(paused, cx));
    }

    #[test]
    fn no_toast_expires_while_the_stack_is_paused() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);

        pause(&toasts, true, &mut cx);
        cx.executor().advance_clock(TOAST_LIFETIME * 3);

        assert!(sent(&mut cx).is_empty());
    }

    #[test]
    fn a_resumed_toast_runs_for_the_time_it_had_left() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        cx.executor().advance_clock(Duration::from_secs(2));
        pause(&toasts, true, &mut cx);
        cx.executor().advance_clock(Duration::from_secs(30));

        pause(&toasts, false, &mut cx);
        cx.executor().advance_clock(Duration::from_millis(3999));
        assert!(sent(&mut cx).is_empty());
        cx.executor().advance_clock(Duration::from_millis(1));

        assert_eq!(sent(&mut cx), ["a"]);
    }

    #[test]
    fn a_toast_shown_while_paused_waits_for_the_pause_to_end() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        pause(&toasts, true, &mut cx);

        show_archive(&toasts, "b", &mut cx);
        cx.executor().advance_clock(TOAST_LIFETIME * 2);

        assert!(sent(&mut cx).is_empty());
    }

    #[test]
    fn a_running_toast_has_less_time_left_as_time_passes() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);

        cx.executor().advance_clock(Duration::from_secs(2));

        assert_eq!(newest_time_left(&toasts, &mut cx), Duration::from_secs(4));
    }

    #[test]
    fn a_paused_toast_keeps_its_time_left() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        cx.executor().advance_clock(Duration::from_secs(2));

        pause(&toasts, true, &mut cx);
        cx.executor().advance_clock(Duration::from_secs(10));

        assert_eq!(newest_time_left(&toasts, &mut cx), Duration::from_secs(4));
    }

    #[test]
    fn an_emptied_stack_pauses_no_more() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        let id = show_archive(&toasts, "a", &mut cx);
        pause(&toasts, true, &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.undo(id, cx));

        show_archive(&toasts, "b", &mut cx);
        cx.executor().advance_clock(TOAST_LIFETIME);

        assert_eq!(sent(&mut cx), ["b"]);
    }

    #[test]
    fn a_deletion_of_several_tasks_shows_one_undo_toast() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);

        show_deletion(&toasts, &["a", "b"], &mut cx);

        let shown = toasts.read_with(&cx, |toasts, _| toasts.toasts().len());
        assert_eq!(shown, 1);
        assert!(sent(&mut cx).is_empty());
    }

    #[test]
    fn every_task_of_a_deletion_is_sent_once_its_undo_toast_closes() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = removal_toasts(&mut cx);
        let id = show_deletion(&toasts, &["a", "b"], &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        assert_eq!(sent(&mut cx), ["a", "b"]);
    }

    #[test]
    fn an_undone_deletion_gives_every_task_back_sending_nothing() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let id = show_deletion(&toasts, &["a", "b"], &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.undo(id, cx));
        cx.executor().advance_clock(TOAST_LIFETIME);

        let given_back = [("a".to_owned(), true), ("b".to_owned(), true)];
        assert_eq!(*ended.borrow(), given_back);
        assert!(sent(&mut cx).is_empty());
    }

    #[test]
    fn a_task_of_a_deletion_clickup_refuses_comes_back_alone_with_an_error() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = removal_toasts(&mut cx);
        let id = show_deletion(&toasts, &["a", "b"], &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_removal("b", Err(Error::Unauthorized), cx);
        });

        assert_eq!(*ended.borrow(), [("b".to_owned(), true)]);
        assert!(toasts.read_with(&cx, |toasts, _| toasts.is_removing("a")));
        let refused = cx.update(|cx| {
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
        assert!(refused);
    }

    /// The deletion of the Comment `comment_id` of the Task "a" of the List 900, waiting for its
    /// Undo toast to close.
    fn comment_deletion_of(comment_id: &str) -> CommentDeletion {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let comment = clickup::Comment {
            id: comment_id.to_owned(),
            author: crate::features::board::fixtures::user("183", "Maya Chen"),
            date: None,
            text: "On it.".to_owned(),
            reply_count: 0,
            images: Vec::new(),
        };
        CommentDeletion::new("900", "a", comment, Arc::new(client))
    }

    /// The ids of the Comments whose deletion was told over, each with whether it came back.
    type CommentsEnded = Rc<RefCell<Vec<(String, bool)>>>;

    /// The toasts of an app whose requests never get an answer, and the Comment deletions they tell
    /// are over.
    fn comment_toasts(cx: &mut TestAppContext) -> (Entity<Toasts>, CommentsEnded) {
        let (toasts, _) = removal_toasts(cx);
        let ended = Rc::new(RefCell::new(Vec::new()));
        let told = Rc::clone(&ended);
        cx.update(|cx| {
            cx.subscribe(&toasts, move |_, ended: &CommentDeletionEnded, _| {
                told.borrow_mut()
                    .push((ended.comment.id.clone(), ended.restored));
            })
            .detach();
        });
        (toasts, ended)
    }

    /// Shows the Undo toast of the deletion of the Comment `comment_id`, and returns it.
    fn show_comment_deletion(
        toasts: &Entity<Toasts>,
        comment_id: &str,
        cx: &mut TestAppContext,
    ) -> ToastId {
        toasts.update(cx, |toasts, cx| {
            toasts.show_comment_deletion(comment_deletion_of(comment_id), cx);
            toasts
                .toasts()
                .last()
                .map(Toast::id)
                .expect("the toast shows")
        })
    }

    fn sent_comments(cx: &mut TestAppContext) -> Vec<String> {
        cx.update(sent_comment_deletions)
    }

    #[test]
    fn a_comment_deletion_waits_for_its_undo_toast_to_close() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = comment_toasts(&mut cx);

        show_comment_deletion(&toasts, "c1", &mut cx);
        cx.executor()
            .advance_clock(TOAST_LIFETIME - Duration::from_millis(1));

        assert!(sent_comments(&mut cx).is_empty());
        assert!(toasts.read_with(&cx, |toasts, _| toasts.is_deleting_comment("c1")));
    }

    #[test]
    fn a_comment_deletion_is_sent_once_its_undo_toast_times_out() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = comment_toasts(&mut cx);
        show_comment_deletion(&toasts, "c1", &mut cx);

        cx.executor().advance_clock(TOAST_LIFETIME);

        assert_eq!(sent_comments(&mut cx), ["c1"]);
    }

    #[test]
    fn a_comment_deletion_is_sent_once_its_undo_toast_is_closed() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = comment_toasts(&mut cx);
        let id = show_comment_deletion(&toasts, "c1", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        assert_eq!(sent_comments(&mut cx), ["c1"]);
    }

    #[test]
    fn a_comment_deletion_is_sent_once_a_fourth_undo_toast_pushes_its_own_out() {
        let mut cx = TestAppContext::single();
        let (toasts, _) = comment_toasts(&mut cx);
        show_comment_deletion(&toasts, "c1", &mut cx);
        for task_id in ["a", "b"] {
            show_archive(&toasts, task_id, &mut cx);
        }
        assert!(sent_comments(&mut cx).is_empty());

        show_archive(&toasts, "c", &mut cx);

        assert_eq!(sent_comments(&mut cx), ["c1"]);
    }

    #[test]
    fn an_undone_comment_deletion_gives_the_comment_back_sending_nothing() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = comment_toasts(&mut cx);
        let id = show_comment_deletion(&toasts, "c1", &mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.undo(id, cx));
        cx.executor().advance_clock(TOAST_LIFETIME);

        assert_eq!(*ended.borrow(), [("c1".to_owned(), true)]);
        assert!(sent_comments(&mut cx).is_empty());
        assert!(!toasts.read_with(&cx, |toasts, _| toasts.is_deleting_comment("c1")));
    }

    #[test]
    fn a_comment_is_kept_away_until_clickup_deleted_it() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = comment_toasts(&mut cx);
        let id = show_comment_deletion(&toasts, "c1", &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));
        assert!(toasts.read_with(&cx, |toasts, _| toasts.is_deleting_comment("c1")));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_comment_deletion("c1", Ok(()), cx);
        });

        assert!(!toasts.read_with(&cx, |toasts, _| toasts.is_deleting_comment("c1")));
        assert_eq!(*ended.borrow(), [("c1".to_owned(), false)]);
    }

    #[test]
    fn a_comment_deletion_clickup_refuses_gives_the_comment_back_with_an_error() {
        let mut cx = TestAppContext::single();
        let (toasts, ended) = comment_toasts(&mut cx);
        let id = show_comment_deletion(&toasts, "c1", &mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(id, cx));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_comment_deletion("c1", Err(Error::Unauthorized), cx);
        });

        assert_eq!(*ended.borrow(), [("c1".to_owned(), true)]);
        let refused = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::CommentNotDeleted { .. }))
            })
        });
        assert!(refused);
    }

    #[test]
    fn an_error_shows_in_the_stack() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn an_error_shows_until_its_time_is_up() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        cx.executor()
            .advance_clock(TOAST_LIFETIME - Duration::from_millis(1));

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn an_error_hides_by_itself_once_its_time_is_up() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        cx.executor().advance_clock(TOAST_LIFETIME);

        assert!(gone_from(&toasts, &cx).is_empty());
    }

    #[test]
    fn a_dismissed_error_leaves_the_others() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
            toasts.show_error(task_gone("Sprint 15"), cx);
        });
        let first = toasts.read_with(&cx, |toasts, _| toasts.toasts()[0].id());

        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(first, cx));

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 15"]);
    }

    #[test]
    fn the_stack_keeps_the_three_newest() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            for name in ["1", "2", "3", "4"] {
                toasts.show_error(task_gone(name), cx);
            }
        });

        assert_eq!(gone_from(&toasts, &cx), ["2", "3", "4"]);
    }

    #[test]
    fn the_newest_is_the_last_shown() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
            let error = Error::Unauthorized;
            toasts.show_error(Notice::CommentNotDeleted { error }, cx);
        });

        let newest = toasts.read_with(&cx, |toasts, _| {
            matches!(
                toasts.toasts().last().and_then(Toast::notice),
                Some(Notice::CommentNotDeleted { .. })
            )
        });
        assert!(newest);
    }

    #[test]
    fn the_stack_floats_near_the_bottom_without_a_list() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.set_dock_shift(-200., cx));

        let placement = toasts.read_with(&cx, |toasts, _| toasts.placement());
        assert_eq!(placement, ToastPlacement::Bottom);
    }

    #[test]
    fn the_stack_floats_over_the_dock_of_the_list_shown() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.set_list_shown(true, cx);
            toasts.set_dock_shift(-200., cx);
        });

        let placement = toasts.read_with(&cx, |toasts, _| toasts.placement());
        assert_eq!(placement, ToastPlacement::OverDock { shift: -200. });
    }

    #[test]
    fn telling_the_same_placement_again_notifies_no_one() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.set_list_shown(true, cx));
        let notified = Rc::new(Cell::new(0));
        let counter = notified.clone();
        let _observer =
            cx.update(|cx| cx.observe(&toasts, move |_, _| counter.set(counter.get() + 1)));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.set_list_shown(true, cx);
            toasts.set_dock_shift(0., cx);
        });

        assert_eq!(notified.get(), 0);
    }
}
