//! The Tasks created on a board: the Status whose field takes the name of a new Task, and the
//! Tasks shown before ClickUp confirms them.

use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Creations {
    /// The Status whose field for a new Task is open, if one is.
    draft: Option<String>,
    /// The ids the Tasks created here show under until ClickUp answers.
    pending: HashSet<String>,
    /// Numbers the Tasks created here, so that each one shows under an id of its own.
    count: u64,
}

impl Creations {
    pub(super) fn draft(&self) -> Option<&str> {
        self.draft.as_deref()
    }

    /// Opens the field for a new Task at the Status `status`, in place of one open elsewhere.
    /// Returns whether it changed.
    pub(super) fn open_draft(&mut self, status: &str) -> bool {
        if self.draft.as_deref() == Some(status) {
            return false;
        }
        self.draft = Some(status.to_owned());
        true
    }

    /// Closes the field for a new Task. Returns whether it was open.
    pub(super) fn close_draft(&mut self) -> bool {
        self.draft.take().is_some()
    }

    /// The id the next Task created here shows under, which no ClickUp Task has, noted as
    /// waiting for ClickUp.
    pub(super) fn start(&mut self) -> String {
        self.count += 1;
        let local_id = format!("local-task-{}", self.count);
        self.pending.insert(local_id.clone());
        local_id
    }

    /// Forgets the Task `local_id`, which ClickUp answered.
    pub(super) fn answered(&mut self, local_id: &str) {
        self.pending.remove(local_id);
    }

    /// Whether `task_id` is the id of a Task created here that ClickUp has not answered yet.
    pub(super) fn is_pending(&self, task_id: &str) -> bool {
        self.pending.contains(task_id)
    }
}
