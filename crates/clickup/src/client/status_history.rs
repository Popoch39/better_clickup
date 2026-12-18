//! The Status history of a Task.

use crate::error::Error;
use crate::model::StatusVisit;
use crate::wire;

use super::Client;

impl Client {
    /// Lists the Statuses the Task `task_id` went through, oldest first, each with when it
    /// reached it. ClickUp records them only while the Total time in Status ClickApp is on, and
    /// does not say who moved the Task.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance in a Workspace where
    /// the Total time in Status ClickApp is off.
    pub async fn status_history(&self, task_id: &str) -> Result<Vec<StatusVisit>, Error> {
        let history: wire::TimeInStatus = self
            .get(&format!("/v2/task/{task_id}/time_in_status"))
            .await?;
        Ok(history.into_visits())
    }
}
