//! Payloads of the webhooks of a Workspace.

use serde::{Deserialize, Serialize};

use super::Id;
use crate::model::{RegisteredWebhook, Webhook};

/// Body of `POST /v2/team/{team_id}/webhook`.
#[derive(Serialize)]
pub(crate) struct CreateWebhookRequest<'a> {
    /// Where ClickUp delivers.
    pub(crate) endpoint: &'a str,
    /// The names of the ClickUp events to deliver.
    pub(crate) events: &'a [&'a str],
}

/// Body of `PUT /v2/webhook/{webhook_id}`.
#[derive(Serialize)]
pub(crate) struct UpdateWebhookRequest<'a> {
    pub(crate) endpoint: &'a str,
    pub(crate) events: &'a [&'a str],
    /// `active` to set a suspended webhook delivering again.
    pub(crate) status: &'a str,
}

/// Answer to `GET /v2/team/{team_id}/webhook`.
#[derive(Deserialize)]
pub(crate) struct WebhooksEnvelope {
    pub(crate) webhooks: Vec<ListedWebhook>,
}

#[derive(Deserialize)]
pub(crate) struct ListedWebhook {
    id: Id,
    #[serde(default)]
    health: WebhookHealth,
}

/// How ClickUp's deliveries to a webhook fare.
#[derive(Deserialize, Default)]
struct WebhookHealth {
    /// `active`, `failing` or `suspended`.
    #[serde(default)]
    status: String,
}

impl From<ListedWebhook> for RegisteredWebhook {
    fn from(webhook: ListedWebhook) -> Self {
        Self {
            id: webhook.id.into(),
            suspended: webhook.health.status == "suspended",
        }
    }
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
