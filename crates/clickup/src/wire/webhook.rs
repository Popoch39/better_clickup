//! Payloads of the webhooks of a Workspace.

use serde::{Deserialize, Serialize};

use super::Id;
use crate::model::Webhook;

/// Body of `POST /v2/team/{team_id}/webhook`.
#[derive(Serialize)]
pub(crate) struct CreateWebhookRequest<'a> {
    /// Where ClickUp delivers.
    pub(crate) endpoint: &'a str,
    /// The names of the ClickUp events to deliver.
    pub(crate) events: &'a [&'a str],
}

/// Answer to `POST /v2/team/{team_id}/webhook`.
#[derive(Deserialize)]
pub(crate) struct WebhookEnvelope {
    pub(crate) webhook: WireWebhook,
}

#[derive(Deserialize)]
pub(crate) struct WireWebhook {
    id: Id,
    /// The key ClickUp signs each delivery with.
    secret: String,
}

impl From<WireWebhook> for Webhook {
    fn from(webhook: WireWebhook) -> Self {
        Self {
            id: webhook.id.into(),
            secret: webhook.secret,
        }
    }
}
