//! The operation about the user the credential acts for.

use crate::error::Error;
use crate::model::AuthorizedUser;
use crate::wire;

use super::Client;

impl Client {
    /// Fetches the Authorized User, which is also how a credential is validated.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: this operation has no failure of its own.
    pub async fn authorized_user(&self) -> Result<AuthorizedUser, Error> {
        let envelope: wire::UserEnvelope = self.get("/v2/user").await?;
        Ok(envelope.user.into())
    }
}
