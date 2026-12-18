//! The operations that list people: who a Task of a List can be assigned to, the members of a
//! Workspace and its User groups.

use crate::error::Error;
use crate::model::{User, UserGroup};
use crate::wire;

use super::Client;

impl Client {
    /// Lists the members of the List `list_id`: the users who can see it, and so can be assigned
    /// its Tasks, in the order ClickUp gives them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a List it
    /// no longer has.
    pub async fn list_members(&self, list_id: &str) -> Result<Vec<User>, Error> {
        let envelope: wire::MembersEnvelope =
            self.get(&format!("/v2/list/{list_id}/member")).await?;
        Ok(envelope.members.into_iter().map(User::from).collect())
    }

    /// Lists the members of the Workspace `workspace_id`, in the order ClickUp gives them; none
    /// for a Workspace the Authorized User is not in.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn workspace_members(&self, workspace_id: &str) -> Result<Vec<User>, Error> {
        let envelope: wire::TeamMembersEnvelope = self.get("/v2/team").await?;
        Ok(envelope
            .teams
            .into_iter()
            .find(|team| team.is(workspace_id))
            .map(|team| team.into_users().collect())
            .unwrap_or_default())
    }

    /// Lists the User groups of the Workspace `workspace_id`, with their members, in the order
    /// ClickUp gives them.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn user_groups(&self, workspace_id: &str) -> Result<Vec<UserGroup>, Error> {
        let envelope: wire::UserGroupsEnvelope = self
            .get(&format!("/v2/group?team_id={workspace_id}"))
            .await?;
        Ok(envelope.groups.into_iter().map(UserGroup::from).collect())
    }
}
