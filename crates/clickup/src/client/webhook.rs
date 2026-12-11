//! Registering a webhook, through which ClickUp tells of each change in a Workspace.

use crate::error::Error;
use crate::model::Webhook;
use crate::wire;

use super::Client;

impl Client {
    /// Creates a webhook in the Workspace `workspace_id` that delivers the ClickUp `events` to
    /// `endpoint`. ClickUp ties it to the user the credential acts for: it fires only for what
    /// that user can see.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the webhook, for instance an
    /// endpoint it cannot use.
    pub async fn create_webhook(
        &self,
        workspace_id: &str,
        endpoint: &str,
        events: &[&str],
    ) -> Result<Webhook, Error> {
        let request = wire::CreateWebhookRequest { endpoint, events };
        let created: wire::WebhookEnvelope = self
            .post(&format!("/v2/team/{workspace_id}/webhook"), &request)
            .await?;
        Ok(created.webhook.into())
    }
}
