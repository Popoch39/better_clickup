//! The operation behind Home: the Tasks of a Workspace assigned to a user, one page at a time.

use crate::error::Error;
use crate::model::AssignedTasksPage;
use crate::wire;

use super::{Client, TASKS_PER_PAGE, path_segment};

impl Client {
    /// Loads the page `page` of the Tasks of the Workspace `workspace_id` assigned to the user
    /// `assignee_id`, the first page being 0: its Tasks that are neither closed nor archived,
    /// Subtasks included, each with its Status, priority, Due date, where it sits and who it is
    /// assigned to.
    ///
    /// The caller walks the pages. A page is the last one when it is empty or short of a full
    /// page, whatever it says, or when it says so.
    ///
    /// # Errors
    ///
    /// Any [`Error`]; [`Error::RateLimited`] tells when the page can be asked again.
    pub async fn assigned_tasks(
        &self,
        workspace_id: &str,
        assignee_id: &str,
        page: u32,
    ) -> Result<AssignedTasksPage, Error> {
        // Closed Tasks are left out unless asked for; the endpoint has no parameter that leaves
        // the archived ones out.
        let assignee = path_segment(assignee_id);
        let path = format!(
            "/v2/team/{workspace_id}/task?page={page}&assignees[]={assignee}&subtasks=true"
        );
        let wire::AssignedTasksEnvelope { tasks, last_page } = self.get(&path).await?;
        // Counted before any Task is left out: a full page stays one.
        let is_last = tasks.len() < TASKS_PER_PAGE || last_page == Some(true);
        Ok(AssignedTasksPage {
            tasks: tasks
                .into_iter()
                .filter(|task| !task.is_archived())
                .map(Into::into)
                .collect(),
            is_last,
        })
    }
}
