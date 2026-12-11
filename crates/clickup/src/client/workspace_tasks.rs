//! The operation behind the search of the Tasks of a Workspace: its Tasks, one page at a time.

use crate::error::Error;
use crate::model::WorkspaceTasksPage;
use crate::wire;

use super::{Client, TASKS_PER_PAGE};

/// What `reverse` says so that `order_by=updated` puts the most recently updated Task first.
///
/// Unverified: the reference only says that `reverse` displays the Tasks "in reverse order",
/// not which way the order goes without it, and it could not be checked against ClickUp. If
/// the pages come with the Tasks updated longest ago first, this is the one value to flip.
const REVERSE_FOR_MOST_RECENTLY_UPDATED_FIRST: bool = false;

impl Client {
    /// Loads the page `page` of the Tasks of a Workspace, the first page being 0: its
    /// non-archived Tasks that are neither closed nor Subtasks, the most recently updated
    /// first, each with the List, the Folder and the Space it sits in.
    ///
    /// The caller walks the pages, at the pace it chooses. A page is the last one when it is
    /// empty or short of a full page, whatever it says, or when it says so.
    ///
    /// # Errors
    ///
    /// Any [`Error`]; [`Error::RateLimited`] tells when the page can be asked again.
    pub async fn workspace_tasks(
        &self,
        workspace_id: &str,
        page: u32,
    ) -> Result<WorkspaceTasksPage, Error> {
        // Closed Tasks and Subtasks are left out unless asked for; the endpoint has no
        // parameter that leaves the archived ones out.
        let path = format!(
            "/v2/team/{workspace_id}/task?page={page}&order_by=updated\
             &reverse={REVERSE_FOR_MOST_RECENTLY_UPDATED_FIRST}"
        );
        let wire::WorkspaceTasksEnvelope { tasks, last_page } = self.get(&path).await?;
        // Counted before any Task is left out: a full page stays one.
        let is_last = tasks.len() < TASKS_PER_PAGE || last_page == Some(true);
        let tasks = tasks
            .into_iter()
            .filter(wire::WireWorkspaceTask::is_findable)
            .map(Into::into)
            .collect();
        Ok(WorkspaceTasksPage { tasks, is_last })
    }
}
