//! The operation that reads how the List view of a List is laid out.

use crate::error::Error;
use crate::model::ListColumns;
use crate::wire;

use super::Client;

impl Client {
    /// Reads the columns of the List view of the List `list_id`, as the user set them in
    /// ClickUp; none when the List has no List view that sets columns.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a List it
    /// no longer has.
    pub async fn list_columns(&self, list_id: &str) -> Result<Option<ListColumns>, Error> {
        let envelope: wire::ViewsEnvelope = self.get(&format!("/v2/list/{list_id}/view")).await?;
        Ok(envelope.list_columns())
    }
}
