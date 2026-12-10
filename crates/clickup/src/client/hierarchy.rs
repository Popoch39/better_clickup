//! The operations that walk the hierarchy: Workspaces, their Spaces, and what a Space holds.

use futures::stream::{self, StreamExt as _};

use crate::error::Error;
use crate::model::{Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview};
use crate::wire;

use super::Client;

/// How many Spaces requests the overview keeps in flight at once, so that many Workspaces do
/// not turn into a burst that ClickUp rate limits.
const MAX_CONCURRENT_SPACES_REQUESTS: usize = 4;

impl Client {
    /// Lists the Workspaces the Authorized User can access, in the order ClickUp returns them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn workspaces(&self) -> Result<Vec<Workspace>, Error> {
        let envelope: wire::TeamsEnvelope = self.get("/v2/team").await?;
        Ok(envelope.teams.into_iter().map(Workspace::from).collect())
    }

    /// Lists the non-archived Spaces of a Workspace, in the order ClickUp returns them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn spaces(&self, workspace_id: &str) -> Result<Vec<Space>, Error> {
        let path = format!("/v2/team/{workspace_id}/space?archived=false");
        let envelope: wire::SpacesEnvelope = self.get(&path).await?;
        Ok(envelope.spaces.into_iter().map(Space::from).collect())
    }

    /// Loads the overview: every Workspace, in the order ClickUp returns them, with its
    /// non-archived Spaces. The Spaces of a few Workspaces are fetched at a time.
    ///
    /// # Errors
    ///
    /// Any [`Error`] that prevented listing the Workspaces. A failure to list the Spaces of one
    /// Workspace does not fail the operation: it is carried by the entry of that Workspace.
    pub async fn overview(&self) -> Result<Vec<WorkspaceOverview>, Error> {
        let workspaces = self.workspaces().await?;
        let loads = stream::iter(workspaces).map(|workspace| async move {
            let spaces = self.spaces(&workspace.id).await;
            WorkspaceOverview { workspace, spaces }
        });
        // `buffered` yields in the order of the Workspaces, whichever request ends first.
        Ok(loads
            .buffered(MAX_CONCURRENT_SPACES_REQUESTS)
            .collect()
            .await)
    }

    /// Loads the content of a Space: its non-archived Folders, each with its Lists, and its
    /// non-archived Lists that are in no Folder.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the content is whole or absent, so the operation fails when either of
    /// its two requests fails.
    pub async fn space_content(&self, space_id: &str) -> Result<SpaceContent, Error> {
        let (folders, folderless_lists) =
            futures::try_join!(self.folders(space_id), self.folderless_lists(space_id))?;
        Ok(SpaceContent {
            folders,
            folderless_lists,
        })
    }

    async fn folders(&self, space_id: &str) -> Result<Vec<Folder>, Error> {
        let path = format!("/v2/space/{space_id}/folder?archived=false");
        let envelope: wire::FoldersEnvelope = self.get(&path).await?;
        // The Lists of a hidden Folder are the folderless Lists, which have their own request.
        let visible = envelope.folders.into_iter().filter(|folder| !folder.hidden);
        Ok(visible.map(Folder::from).collect())
    }

    async fn folderless_lists(&self, space_id: &str) -> Result<Vec<List>, Error> {
        let path = format!("/v2/space/{space_id}/list?archived=false");
        let envelope: wire::ListsEnvelope = self.get(&path).await?;
        Ok(envelope.lists.into_iter().map(List::from).collect())
    }
}
