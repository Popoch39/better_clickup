//! The operations on one Task.

use crate::error::Error;
use crate::model::{Attachment, Task};
use crate::wire;

use super::Client;

impl Client {
    /// Reads the Task `task_id` again, as far as it is still on the board of the List
    /// `list_id`: none once it moved to another List, was archived or became a Subtask. Its
    /// Subtask progress is left unset, as only the other Tasks of the List can tell it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a Task
    /// it no longer has.
    pub async fn task_in_list(&self, list_id: &str, task_id: &str) -> Result<Option<Task>, Error> {
        let task: wire::WireTask = self.get(&format!("/v2/task/{task_id}")).await?;
        Ok(task.is_on_board_of(list_id).then(|| Task::from(task)))
    }

    /// Lists the Attachments of the Task `task_id`, in the order ClickUp gives them. ClickUp
    /// sends them with one Task read on its own only, so a board reads them Task by Task.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a Task
    /// it no longer has.
    pub async fn task_attachments(&self, task_id: &str) -> Result<Vec<Attachment>, Error> {
        let task: wire::TaskAttachments = self.get(&format!("/v2/task/{task_id}")).await?;
        Ok(task.into_attachments())
    }

    /// Moves the Task `task_id` to the Status named `status` of its List, and returns the Task
    /// as ClickUp holds it after the move.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the move, for instance to a Status the
    /// List does not have.
    pub async fn move_task(&self, task_id: &str, status: &str) -> Result<Task, Error> {
        let request = wire::MoveTaskRequest { status };
        let task: wire::WireTask = self.put(&format!("/v2/task/{task_id}"), &request).await?;
        Ok(Task::from(task))
    }
}
