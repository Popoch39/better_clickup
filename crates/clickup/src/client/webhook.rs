//! Registering, listing, reactivating and deleting a webhook, through which ClickUp tells of each change in a Workspace.

use reqwest::Method;

use crate::error::Error;
use crate::model::{RegisteredWebhook, Webhook};
use crate::wire;

use super::Client;

/// The status a webhook delivers in, which a suspended one is set back to.
const ACTIVE_STATUS: &str = "active";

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

    /// The webhooks of the Workspace `workspace_id` that the user the credential acts for
    /// created, with whether ClickUp suspended each.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn webhooks(&self, workspace_id: &str) -> Result<Vec<RegisteredWebhook>, Error> {
        let listed: wire::WebhooksEnvelope = self
            .get(&format!("/v2/team/{workspace_id}/webhook"))
            .await?;
        Ok(listed.webhooks.into_iter().map(Into::into).collect())
    }

    /// Sets the webhook `webhook_id` delivering again, after ClickUp suspended it, to `endpoint`
    /// with the ClickUp `events`.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance a webhook it does not
    /// know.
    pub async fn reactivate_webhook(
        &self,
        webhook_id: &str,
        endpoint: &str,
        events: &[&str],
    ) -> Result<(), Error> {
        let request = wire::UpdateWebhookRequest {
            endpoint,
            events,
            status: ACTIVE_STATUS,
        };
        self.send_json_for_success(Method::PUT, &format!("/v2/webhook/{webhook_id}"), &request)
            .await
    }

    /// Deletes the webhook `webhook_id`: ClickUp stops delivering it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance a webhook it does not
    /// know.
    pub async fn delete_webhook(&self, webhook_id: &str) -> Result<(), Error> {
        self.delete(&format!("/v2/webhook/{webhook_id}")).await
    }
}
