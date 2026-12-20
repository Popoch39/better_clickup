//! The Undo toasts of the Tasks archived or deleted. A Task leaves its board at once, but
//! ClickUp is asked to remove it only once its Undo toast closes (ADR 0011), so undoing it sends
//! nothing; until ClickUp answers, a read of the board keeps the Task away.

use std::sync::Arc;

use clickup::{Client, Error};
use gpui_kit::{Context, Task};

use super::{ToastContent, Toasts, ask_clickup};
use crate::features::board::{Notice, Removal};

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
pub(super) struct SentRemoval {
    removal: Removal,
    list_id: String,
    task: clickup::Task,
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

impl ToastContent {
    /// The Tasks the toast can bring back, when it is the Undo toast of a removal.
    fn removal(&self) -> Option<&TaskRemoval> {
        match self {
            Self::Removal(removal) => Some(removal),
            _ => None,
        }
    }
}

impl Toasts {
    /// Shows the Undo toast of `removal`, a Task just taken off its List, in front of the stack.
    /// ClickUp is asked for `removal` once its toast closes, or once newer toasts push it out of
    /// the stack.
    pub fn show_removal(&mut self, removal: TaskRemoval, cx: &mut Context<Self>) {
        self.push(ToastContent::Removal(Box::new(removal)), cx);
    }

    /// Whether the Task `task_id` was taken off its List and ClickUp has not removed it yet:
    /// a read of the board keeps it away.
    pub fn is_removing(&self, task_id: &str) -> bool {
        let shown = self
            .toasts
            .iter()
            .filter_map(|toast| toast.content.removal())
            .flat_map(|removal| &removal.tasks);
        let sent = self.sent.iter().map(|sent| &sent.task);
        shown.chain(sent).any(|task| task.id == task_id)
    }

    /// Gives the Tasks of `removal` back to the board of their List, sending nothing.
    pub(super) fn undo_removal(&mut self, removal: TaskRemoval, cx: &mut Context<Self>) {
        for task in removal.tasks {
            emit_ended(removal.list_id.clone(), task, true, cx);
        }
    }

    /// Asks ClickUp for `removal`, one request per Task, and keeps each until ClickUp answers.
    pub(super) fn send_removal(&mut self, removal: TaskRemoval, cx: &mut Context<Self>) {
        for task in removal.tasks {
            let client = Arc::clone(&removal.client);
            self.send_task_removal(removal.removal, &removal.list_id, task, client, cx);
        }
    }

    /// Asks ClickUp for `kind` of the Task `task` of the List `list_id`, and keeps it until
    /// ClickUp answers.
    fn send_task_removal(
        &mut self,
        kind: Removal,
        list_id: &str,
        task: clickup::Task,
        client: Arc<Client>,
        cx: &mut Context<Self>,
    ) {
        let task_id = task.id.clone();
        let request = ask_clickup(
            task.id.clone(),
            async move {
                match kind {
                    Removal::Archive => client.archive_task(&task_id).await,
                    Removal::Delete => client.delete_task(&task_id).await,
                }
            },
            Self::finish_removal,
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

/// The ids of the Tasks whose removal was sent to ClickUp and not answered yet, for the tests of
/// what sends one.
#[cfg(test)]
pub(crate) fn sent_removals(cx: &mut gpui_kit::App) -> Vec<String> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .sent
        .iter()
        .map(|sent| sent.task.id.clone())
        .collect()
}
