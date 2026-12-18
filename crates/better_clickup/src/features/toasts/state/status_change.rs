//! The Undo toasts of the Tasks moved to another Status. A move reaches ClickUp at once; undoing
//! it sends the Status the Task was at back, through the Board of its List while one is open, so
//! that the Task goes back on screen too, or straight to ClickUp otherwise. A Task whose Status
//! changed since its move loses its Undo toast: undoing would overwrite that newer change.

use std::sync::Arc;

use clickup::{Client, Error};
use gpui_kit::{Context, Task, WeakEntity};

use super::{Toast, ToastContent, ToastId, Toasts};
use crate::features::board::{Board, Notice};
use crate::services::RuntimeBridge;

/// A Task of the List `list_id` moved from one Status to another, which its Undo toast can move
/// back.
pub struct StatusChange {
    list_id: String,
    task_id: String,
    task_name: String,
    /// The Status the Task was at, which undoing sends back.
    before: String,
    /// The Status the Task was moved to, which it must still be at to be undone.
    after: String,
    /// The client of the Session the Task was moved in.
    client: Arc<Client>,
}

/// Where a Task was moved, from which Status to which.
pub struct StatusMove<'a> {
    pub task_id: &'a str,
    pub task_name: &'a str,
    pub before: &'a str,
    pub after: &'a str,
}

impl StatusChange {
    /// `moved`, a move of a Task of the List `list_id` sent through `client`.
    pub fn new(list_id: &str, moved: StatusMove<'_>, client: Arc<Client>) -> Self {
        Self {
            list_id: list_id.to_owned(),
            task_id: moved.task_id.to_owned(),
            task_name: moved.task_name.to_owned(),
            before: moved.before.to_owned(),
            after: moved.after.to_owned(),
            client,
        }
    }

    pub fn task_name(&self) -> &str {
        &self.task_name
    }

    /// The name of the Status the Task was moved to.
    pub fn after(&self) -> &str {
        &self.after
    }
}

/// A Status sent back to ClickUp by an undo, kept until ClickUp answers it.
pub(super) struct SentRestore {
    change: StatusChange,
    _request: Task<()>,
}

impl Toast {
    /// The move the toast can take back, when it is the Undo toast of one.
    fn status_change(&self) -> Option<&StatusChange> {
        match &self.content {
            ToastContent::StatusChange(change) => Some(change.as_ref()),
            ToastContent::Error(_)
            | ToastContent::Removal(_)
            | ToastContent::CommentDeletion(_)
            | ToastContent::BulkChange(_) => None,
        }
    }
}

impl Toasts {
    /// Lets `board`, while it is alive, undo the moves of the Tasks of the List `list_id`.
    pub fn attach_board(&mut self, list_id: &str, board: WeakEntity<Board>) {
        self.boards.retain(|_, board| board.upgrade().is_some());
        self.boards.insert(list_id.to_owned(), board);
    }

    /// Shows the Undo toast of `change`, a Task just moved. The Undo toast of an older move of
    /// the same Task closes: undoing it would overwrite this one.
    pub fn show_status_change(&mut self, change: StatusChange, cx: &mut Context<Self>) {
        self.close_status_changes(|older| older.task_id == change.task_id, cx);
        self.push(ToastContent::StatusChange(Box::new(change)), cx);
    }

    /// Closes the Undo toasts of the moves of Tasks of the List `list_id` that are no longer at
    /// the Status their move set, as `status_of` tells the Status of a Task: none for a Task the
    /// List no longer has.
    pub fn close_overtaken_moves<'a>(
        &mut self,
        list_id: &str,
        status_of: impl Fn(&str) -> Option<&'a str>,
        cx: &mut Context<Self>,
    ) {
        self.close_status_changes(
            |change| {
                change.list_id == list_id
                    && status_of(&change.task_id) != Some(change.after.as_str())
            },
            cx,
        );
    }

    /// Closes the Undo toasts of the moves `overtaken` tells, without undoing them.
    fn close_status_changes(
        &mut self,
        overtaken: impl Fn(&StatusChange) -> bool,
        cx: &mut Context<Self>,
    ) {
        let closed: Vec<ToastId> = self
            .toasts
            .iter()
            .filter(|toast| toast.status_change().is_some_and(&overtaken))
            .map(Toast::id)
            .collect();
        for id in closed {
            self.dismiss(id, cx);
        }
    }

    /// Moves the Task of `change` back to the Status it was at: through the Board of its List
    /// when one is open and has the Task, straight to ClickUp otherwise.
    pub(super) fn undo_status_change(&mut self, change: StatusChange, cx: &mut Context<Self>) {
        let board = self
            .boards
            .get(&change.list_id)
            .and_then(WeakEntity::upgrade);
        let restored = board.is_some_and(|board| {
            board.update(cx, |board, cx| {
                board.restore_status(&change.task_id, &change.before, cx)
            })
        });
        if !restored {
            self.send_status_back(change, cx);
        }
    }

    /// Asks ClickUp to move the Task of `change` back to the Status it was at, and keeps the
    /// request until ClickUp answers.
    fn send_status_back(&mut self, change: StatusChange, cx: &mut Context<Self>) {
        let client = Arc::clone(&change.client);
        let (task_id, before) = (change.task_id.clone(), change.before.clone());
        let answered_id = task_id.clone();
        let request = RuntimeBridge::load(
            async move { client.move_task(&task_id, &before).await.map(drop) },
            move |toasts: &mut Self, result, cx| {
                toasts.finish_status_restore(&answered_id, result, cx);
            },
            cx,
        );
        self.restores.push(SentRestore {
            change,
            _request: request,
        });
    }

    /// Takes in ClickUp's answer to the Status of the Task `task_id` sent back by an undo: an
    /// error toast tells when ClickUp refused it.
    pub(crate) fn finish_status_restore(
        &mut self,
        task_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self
            .restores
            .iter()
            .position(|sent| sent.change.task_id == task_id)
        else {
            return;
        };
        let change = self.restores.remove(place).change;
        if let Err(error) = result {
            let task_name = change.task_name;
            self.show_error(Notice::MoveRefused { task_name, error }, cx);
        }
    }
}

/// The Tasks whose Status was sent back to ClickUp by an undo and not answered yet, each with the
/// Status sent, for the tests of what sends one.
#[cfg(test)]
pub(crate) fn sent_status_restores(cx: &mut gpui_kit::App) -> Vec<(String, String)> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .restores
        .iter()
        .map(|sent| (sent.change.task_id.clone(), sent.change.before.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::toasts::{newest_notice, newest_undo_toast};

    /// A ClickUp URL nothing listens at, for the client the requests are sent with.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

    /// The toasts of an app whose requests never get an answer: a test replays ClickUp's
    /// answers with `finish_status_restore`.
    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(|cx| {
            RuntimeBridge::silent()
                .expect("the runtime starts")
                .install(cx);
            Toasts::global(cx)
        })
    }

    /// The move of the Task `task_id` of the List 900 from "to do" to `after`.
    fn moved(task_id: &str, after: &str) -> StatusChange {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let moved = StatusMove {
            task_id,
            task_name: "Fix login",
            before: "to do",
            after,
        };
        StatusChange::new("900", moved, Arc::new(client))
    }

    fn show(toasts: &Entity<Toasts>, change: StatusChange, cx: &mut TestAppContext) {
        toasts.update(cx, |toasts, cx| toasts.show_status_change(change, cx));
    }

    /// The ids of the Tasks whose moves show an Undo toast, oldest first.
    fn moves_shown(toasts: &Entity<Toasts>, cx: &TestAppContext) -> Vec<String> {
        toasts.read_with(cx, |toasts, _| {
            toasts
                .toasts()
                .iter()
                .filter_map(Toast::status_change)
                .map(|change| change.task_id.clone())
                .collect()
        })
    }

    fn undo_newest(toasts: &Entity<Toasts>, cx: &mut TestAppContext) {
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts.update(cx, |toasts, cx| toasts.undo(id, cx));
    }

    #[test]
    fn a_move_shows_an_undo_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        show(&toasts, moved("a", "done"), &mut cx);

        assert_eq!(moves_shown(&toasts, &cx), ["a"]);
    }

    #[test]
    fn a_move_undone_with_no_board_open_sends_the_previous_status() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "done"), &mut cx);

        undo_newest(&toasts, &mut cx);

        let sent = cx.update(sent_status_restores);
        assert_eq!(sent, [("a".to_owned(), "to do".to_owned())]);
        assert!(moves_shown(&toasts, &cx).is_empty());
    }

    #[test]
    fn an_undo_clickup_refuses_shows_an_error_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "done"), &mut cx);
        undo_newest(&toasts, &mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_status_restore("a", Err(Error::Unauthorized), cx);
        });

        let refused = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::MoveRefused { task_name, .. }) if task_name == "Fix login")
            })
        });
        assert!(refused);
    }

    #[test]
    fn a_newer_move_of_the_same_task_closes_the_older_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "doing"), &mut cx);

        show(&toasts, moved("a", "done"), &mut cx);

        let afters: Vec<String> = toasts.read_with(&cx, |toasts, _| {
            toasts
                .toasts()
                .iter()
                .filter_map(Toast::status_change)
                .map(|change| change.after.clone())
                .collect()
        });
        assert_eq!(afters, ["done"]);
        assert!(cx.update(sent_status_restores).is_empty());
    }

    #[test]
    fn a_move_of_another_task_keeps_the_older_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "done"), &mut cx);

        show(&toasts, moved("b", "done"), &mut cx);

        assert_eq!(moves_shown(&toasts, &cx), ["a", "b"]);
    }

    #[test]
    fn a_task_at_another_status_since_its_move_loses_its_undo_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "done"), &mut cx);
        show(&toasts, moved("b", "done"), &mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.close_overtaken_moves("900", |task_id| (task_id == "b").then_some("done"), cx);
        });

        assert_eq!(moves_shown(&toasts, &cx), ["b"]);
        assert!(cx.update(sent_status_restores).is_empty());
    }

    #[test]
    fn the_tasks_of_another_list_keep_their_undo_toasts() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, moved("a", "done"), &mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.close_overtaken_moves("901", |_| None, cx);
        });

        assert_eq!(moves_shown(&toasts, &cx), ["a"]);
    }
}
