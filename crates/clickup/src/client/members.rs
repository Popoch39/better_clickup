//! The operation that lists who a Task of a List can be assigned to.

use crate::error::Error;
use crate::model::User;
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
}
