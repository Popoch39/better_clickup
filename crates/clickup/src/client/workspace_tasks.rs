//! The operation behind the search of the Tasks of a Workspace: its Tasks, one page at a time.

use std::time::{SystemTime, UNIX_EPOCH};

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
    /// first, each with the List, the Folder and the Space it sits in. The archived ones come
    /// by their identifier alone.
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
        self.tasks_page(&tasks_path(workspace_id, page)).await
    }

    /// Loads the page `page` of the Tasks of a Workspace updated after `since`, the first page
    /// being 0: those [`Self::workspace_tasks`] loads, and the closed ones as well, so that a
    /// Task closed since then is told apart from one that did not change. A Task archived since
    /// then comes by its identifier alone, as the archived ones of any page do.
    ///
    /// # Errors
    ///
    /// Any [`Error`]; [`Error::RateLimited`] tells when the page can be asked again.
    pub async fn workspace_tasks_updated_since(
        &self,
        workspace_id: &str,
        since: SystemTime,
        page: u32,
    ) -> Result<WorkspaceTasksPage, Error> {
        // An instant before the epoch asks for every Task.
        let since = since
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let path = format!(
            "{}&date_updated_gt={since}&include_closed=true",
            tasks_path(workspace_id, page)
        );
        self.tasks_page(&path).await
    }

    /// Loads the page of Tasks of a Workspace at `path`.
    async fn tasks_page(&self, path: &str) -> Result<WorkspaceTasksPage, Error> {
        let wire::WorkspaceTasksEnvelope { tasks, last_page } = self.get(path).await?;
        // Counted before any Task is left out: a full page stays one.
        let is_last = tasks.len() < TASKS_PER_PAGE || last_page == Some(true);
        let (archived, findable): (Vec<_>, Vec<_>) = tasks
            .into_iter()
            .filter(|task| !task.is_subtask())
            .partition(wire::WireWorkspaceTask::is_archived);
        Ok(WorkspaceTasksPage {
            tasks: findable.into_iter().map(Into::into).collect(),
            archived_task_ids: archived
                .into_iter()
                .map(wire::WireWorkspaceTask::into_id)
                .collect(),
            is_last,
        })
    }
}

/// The path of the page `page` of the Tasks of the Workspace `workspace_id`, the most recently
/// updated first.
fn tasks_path(workspace_id: &str, page: u32) -> String {
    format!(
        "/v2/team/{workspace_id}/task?page={page}&order_by=updated\
         &reverse={REVERSE_FOR_MOST_RECENTLY_UPDATED_FIRST}"
    )
}
