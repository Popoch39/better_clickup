//! What the Board view of a List shows.

use super::status::Status;
use super::task::Task;

/// The Statuses of a List and its top-level Tasks, ready to show one column per Status.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardContent {
    /// The Statuses of the List, in its order, then one per Status a Task is at that the List
    /// does not have.
    pub statuses: Vec<Status>,
    /// The Tasks of the List that are not Subtasks, in the order ClickUp shows them.
    pub tasks: Vec<Task>,
}

impl BoardContent {
    /// The Status of the board `task` is at.
    pub fn status_of(&self, task: &Task) -> Option<&Status> {
        self.statuses
            .iter()
            .find(|status| status.name == task.status)
    }
}
