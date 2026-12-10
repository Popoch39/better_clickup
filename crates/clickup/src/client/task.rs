//! The operations on one Task.

use crate::error::Error;
use crate::model::Task;
use crate::wire;

use super::Client;

impl Client {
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
