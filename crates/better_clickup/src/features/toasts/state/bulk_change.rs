//! The Undo toasts of the changes made from the bulk bar to the checked Tasks: their Status,
//! assignees, dates, priority or tags. The change reaches ClickUp at once; undoing it sets each
//! Task back to its own previous value, through the Board of its List while one is open, so that
//! the Tasks change back on screen too, or straight to ClickUp otherwise. A Task changed again
//! since is left as it is, and the toast closes once none of its Tasks can be undone.

use std::sync::Arc;

use clickup::{Client, Error, Priority};
use gpui_kit::{Context, Task, WeakEntity};

use super::bulk_tallies::TallyId;
use super::{Toast, ToastContent, ToastId, Toasts};
use crate::features::board::{TaskChange, send_change};
use crate::services::RuntimeBridge;

/// What a change sets on one Task: its Status, or another of its properties.
#[derive(Clone, Debug, PartialEq)]
pub enum BulkValue {
    /// The name of a Status.
    Status(String),
    Field(TaskChange),
}

impl BulkValue {
    /// Whether `task` holds the value: still as the change left it.
    pub fn holds(&self, task: &clickup::Task) -> bool {
        match self {
            Self::Status(status) => task.status == *status,
            Self::Field(change) => change.holds(task),
        }
    }
}

/// What a change made to several Tasks at once did, as its Undo toast tells it.
#[derive(Clone, Debug, PartialEq)]
pub enum BulkChangeKind {
    /// Moved them to the Status of this name.
    Status(String),
    /// Set their priority, or cleared it with none.
    Priority(Option<Priority>),
    /// Set their start or due date.
    Dates,
    /// Assigned the user of this name to them, or unassigned them when not `assigned`.
    Assignee { name: String, assigned: bool },
    /// Gave them the tag of this name, or took it off when not `added`.
    Tag { name: String, added: bool },
}

/// One Task of a change made to several at once.
#[derive(Clone, Debug)]
pub struct BulkEdit {
    task_id: String,
    /// The value the Task had, which undoing sets back.
    before: BulkValue,
    /// The value the change set, which the Task must still hold to be undone.
    after: BulkValue,
}

impl BulkEdit {
    /// The Task `task_id`, changed from `before` to `after`.
    pub fn new(task_id: &str, before: BulkValue, after: BulkValue) -> Self {
        Self {
            task_id: task_id.to_owned(),
            before,
            after,
        }
    }

    pub fn task_id(&self) -> &str {
        &self.task_id
    }

    pub fn before(&self) -> &BulkValue {
        &self.before
    }

    pub fn after(&self) -> &BulkValue {
        &self.after
    }
}

/// A change made from the bulk bar to several Tasks of the List `list_id`, which its Undo toast
/// can set back.
pub struct BulkChange {
    list_id: String,
    kind: BulkChangeKind,
    edits: Vec<BulkEdit>,
    /// The client of the Session the Tasks were changed in.
    client: Arc<Client>,
}

impl BulkChange {
    /// `edits`, the Tasks of the List `list_id` that `kind` changed, through `client`.
    pub fn new(
        list_id: &str,
        kind: BulkChangeKind,
        edits: Vec<BulkEdit>,
        client: Arc<Client>,
    ) -> Self {
        Self {
            list_id: list_id.to_owned(),
            kind,
            edits,
            client,
        }
    }

    pub fn kind(&self) -> &BulkChangeKind {
        &self.kind
    }

    /// How many Tasks the change changed.
    pub fn count(&self) -> usize {
        self.edits.len()
    }

    /// Whether any of the Tasks still holds what the change set, as `task_of` tells the Tasks
    /// of its List: none for a Task the List no longer has.
    fn can_undo<'a>(&self, task_of: impl Fn(&str) -> Option<&'a clickup::Task>) -> bool {
        self.edits
            .iter()
            .any(|edit| task_of(&edit.task_id).is_some_and(|task| edit.after.holds(task)))
    }
}

/// A value sent back to ClickUp by undoing a change with no Board of its List to do it, kept
/// until ClickUp answers it.
pub(super) struct SentBulkRestore {
    tally: TallyId,
    /// The Task set back, to its value `before`.
    edit: BulkEdit,
    _request: Task<()>,
}

impl Toast {
    /// The change the toast can set back, when it is the Undo toast of a bulk change.
    fn bulk_change(&self) -> Option<&BulkChange> {
        match &self.content {
            ToastContent::BulkChange(change) => Some(change.as_ref()),
            ToastContent::Error(_)
            | ToastContent::Removal(_)
            | ToastContent::CommentDeletion(_)
            | ToastContent::StatusChange(_) => None,
        }
    }
}

impl Toasts {
    /// Shows the Undo toast of `change`, made to several Tasks at once from the bulk bar.
    pub fn show_bulk_change(&mut self, change: BulkChange, cx: &mut Context<Self>) {
        self.push(ToastContent::BulkChange(Box::new(change)), cx);
    }

    /// Closes the Undo toasts of the bulk changes of the List `list_id` none of whose Tasks still
    /// holds what the change set, as `task_of` tells the Tasks of the List.
    pub fn close_overtaken_bulk_changes<'a>(
        &mut self,
        list_id: &str,
        task_of: impl Fn(&str) -> Option<&'a clickup::Task>,
        cx: &mut Context<Self>,
    ) {
        let closed: Vec<ToastId> = self
            .toasts
            .iter()
            .filter(|toast| {
                toast
                    .bulk_change()
                    .is_some_and(|change| change.list_id == list_id && !change.can_undo(&task_of))
            })
            .map(Toast::id)
            .collect();
        for id in closed {
            self.dismiss(id, cx);
        }
    }

    /// Sets each Task of `change` back to its previous value: through the Board of its List when
    /// one is open and loaded, which leaves the Tasks changed since as they are, straight to
    /// ClickUp otherwise.
    pub(super) fn undo_bulk_change(&mut self, change: BulkChange, cx: &mut Context<Self>) {
        let board = self
            .boards
            .get(&change.list_id)
            .and_then(WeakEntity::upgrade);
        let restored = board.is_some_and(|board| {
            board.update(cx, |board, cx| board.restore_bulk_change(&change.edits, cx))
        });
        if !restored {
            self.send_bulk_back(change, cx);
        }
    }

    /// Asks ClickUp to set each Task of `change` back to its previous value, and keeps each
    /// request until ClickUp answers it.
    fn send_bulk_back(&mut self, change: BulkChange, cx: &mut Context<Self>) {
        let tally = self.tallies.start(true);
        for edit in change.edits {
            let client = Arc::clone(&change.client);
            let (task_id, value) = (edit.task_id.clone(), edit.before.clone());
            let answered_id = edit.task_id.clone();
            let request = RuntimeBridge::load(
                async move { send_value(&client, &task_id, value).await },
                move |toasts: &mut Self, result, cx| {
                    toasts.finish_bulk_restore(&answered_id, result, cx);
                },
                cx,
            );
            self.tallies.sent(tally);
            self.bulk_restores.push(SentBulkRestore {
                tally,
                edit,
                _request: request,
            });
        }
    }

    /// Takes in ClickUp's answer to the value of the Task `task_id` sent back by an undo: once
    /// ClickUp has answered every Task of that undo, an error toast tells how many it refused.
    pub(crate) fn finish_bulk_restore(
        &mut self,
        task_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self
            .bulk_restores
            .iter()
            .position(|sent| sent.edit.task_id == task_id)
        else {
            return;
        };
        let sent = self.bulk_restores.remove(place);
        if let Some(notice) = self.tallies.answered(sent.tally, result) {
            self.show_error(notice, cx);
        }
    }
}

/// Asks ClickUp to set `value` on the Task `task_id`.
async fn send_value(client: &Client, task_id: &str, value: BulkValue) -> Result<(), Error> {
    match value {
        BulkValue::Status(status) => client.move_task(task_id, &status).await.map(drop),
        BulkValue::Field(change) => send_change(client, task_id, change).await,
    }
}

/// The Tasks whose value was sent back to ClickUp by an undo and not answered yet, each with the
/// value sent, for the tests of what sends one.
#[cfg(test)]
pub(crate) fn sent_bulk_restores(cx: &mut gpui_kit::App) -> Vec<(String, BulkValue)> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .bulk_restores
        .iter()
        .map(|sent| (sent.edit.task_id.clone(), sent.edit.before.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::Notice;
    use crate::features::board::fixtures::task;
    use crate::features::toasts::{newest_notice, newest_undo_toast};

    /// A ClickUp URL nothing answers at: the requests a test sends never come back.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

    /// The toasts of an app that can send requests.
    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
            Toasts::global(cx)
        })
    }

    fn priority(priority: Option<Priority>) -> BulkValue {
        BulkValue::Field(TaskChange::Priority(priority))
    }

    /// The priority of the Tasks "a", at High before, and "b", at none before, of the List 900
    /// set to Urgent.
    fn urgent_change() -> BulkChange {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let urgent = Some(Priority::Urgent);
        let edits = vec![
            BulkEdit::new("a", priority(Some(Priority::High)), priority(urgent)),
            BulkEdit::new("b", priority(None), priority(urgent)),
        ];
        BulkChange::new(
            "900",
            BulkChangeKind::Priority(urgent),
            edits,
            Arc::new(client),
        )
    }

    fn show(toasts: &Entity<Toasts>, change: BulkChange, cx: &mut TestAppContext) {
        toasts.update(cx, |toasts, cx| toasts.show_bulk_change(change, cx));
    }

    fn undo_newest(toasts: &Entity<Toasts>, cx: &mut TestAppContext) {
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts.update(cx, |toasts, cx| toasts.undo(id, cx));
    }

    /// The Task `task_id` at the priority `priority`.
    fn at(task_id: &str, priority: Option<Priority>) -> clickup::Task {
        clickup::Task {
            priority,
            ..task(task_id, "to do", 1.)
        }
    }

    #[test]
    fn a_bulk_change_shows_one_undo_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        show(&toasts, urgent_change(), &mut cx);

        let shown = toasts.read_with(&cx, |toasts, _| toasts.toasts().len());
        assert_eq!(shown, 1);
        assert!(cx.update(newest_undo_toast).is_some());
    }

    #[test]
    fn a_bulk_change_undone_with_no_board_open_sends_each_previous_value() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, urgent_change(), &mut cx);

        undo_newest(&toasts, &mut cx);

        let sent = cx.update(sent_bulk_restores);
        let expected = [
            ("a".to_owned(), priority(Some(Priority::High))),
            ("b".to_owned(), priority(None)),
        ];
        assert_eq!(sent, expected);
        assert!(cx.update(newest_undo_toast).is_none());
    }

    #[test]
    fn an_undo_clickup_partly_refuses_tells_how_many_tasks_failed() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, urgent_change(), &mut cx);
        undo_newest(&toasts, &mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_bulk_restore("a", Err(Error::Unauthorized), cx);
            toasts.finish_bulk_restore("b", Ok(()), cx);
        });

        let refused = cx.update(|cx| {
            newest_notice(cx, |notice| match notice {
                Some(Notice::BulkChangeRefused {
                    failed,
                    total,
                    undoing,
                    ..
                }) => Some((*failed, *total, *undoing)),
                _ => None,
            })
        });
        assert_eq!(refused, Some((1, 2, true)));
    }

    #[test]
    fn an_undo_clickup_takes_whole_tells_nothing() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, urgent_change(), &mut cx);
        undo_newest(&toasts, &mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_bulk_restore("a", Ok(()), cx);
            toasts.finish_bulk_restore("b", Ok(()), cx);
        });

        let shown = toasts.read_with(&cx, |toasts, _| toasts.toasts().len());
        assert_eq!(shown, 0);
    }

    #[test]
    fn a_bulk_change_keeps_its_undo_toast_while_one_task_holds_it() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, urgent_change(), &mut cx);
        let tasks = [
            at("a", Some(Priority::Low)),
            at("b", Some(Priority::Urgent)),
        ];

        toasts.update(&mut cx, |toasts, cx| {
            toasts.close_overtaken_bulk_changes(
                "900",
                |id| tasks.iter().find(|task| task.id == id),
                cx,
            );
        });

        assert!(cx.update(newest_undo_toast).is_some());
    }

    #[test]
    fn a_bulk_change_none_of_whose_tasks_holds_it_loses_its_undo_toast() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show(&toasts, urgent_change(), &mut cx);
        let tasks = [at("a", Some(Priority::Low)), at("b", None)];

        toasts.update(&mut cx, |toasts, cx| {
            toasts.close_overtaken_bulk_changes(
                "900",
                |id| tasks.iter().find(|task| task.id == id),
                cx,
            );
        });

        assert!(cx.update(newest_undo_toast).is_none());
        assert!(cx.update(sent_bulk_restores).is_empty());
    }
}
