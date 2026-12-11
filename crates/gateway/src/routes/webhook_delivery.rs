//! Receiving a webhook delivery from ClickUp: checked against its signature, acknowledged at
//! once, then sent as a Change notice to the streams of the webhook's user.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::Deserialize;
use serde_json::Value;

use clickup::ChangeNotice;

use crate::push::{kind_of_event, signature};
use crate::state::AppState;
use crate::store::StoredWebhook;

/// The header ClickUp signs a delivery in.
const SIGNATURE_HEADER: &str = "x-signature";

/// What the Gateway reads of a delivery. ClickUp sends more, which a Change notice leaves out.
#[derive(Deserialize)]
struct Delivery {
    webhook_id: String,
    event: String,
    task_id: Option<String>,
    /// The changes the delivery tells of. `taskDeleted` has none.
    #[serde(default)]
    history_items: Vec<HistoryItem>,
}

#[derive(Deserialize)]
struct HistoryItem {
    /// A string in ClickUp's examples; read leniently in case it comes as a number.
    id: Value,
}

impl Delivery {
    /// The ids of the changes the delivery tells of, which ClickUp keeps when it repeats a
    /// delivery or sends `taskUpdated` alongside a more specific event. A delivery without history
    /// items is its own change.
    fn change_ids(&self, task_id: &str) -> Vec<String> {
        if self.history_items.is_empty() {
            return vec![format!("{}:{task_id}", self.event)];
        }
        self.history_items
            .iter()
            .map(|item| match &item.id {
                Value::String(id) => id.clone(),
                id => id.to_string(),
            })
            .collect()
    }
}

/// Acknowledges a delivery whose signature checks out, then fans its Change notice out. Any other
/// delivery is refused and goes no further.
pub(crate) async fn receive(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    match accept(&state, &headers, &body).await {
        Ok((webhook, delivery)) => {
            tracing::info!(
                event = %delivery.event,
                webhook_id = %delivery.webhook_id,
                task_id = delivery.task_id.as_deref(),
                "received a webhook delivery"
            );
            tokio::spawn(async move { fan_out(&state, &webhook, delivery) });
            StatusCode::OK
        }
        Err(status) => status,
    }
}

/// The webhook a delivery is for and the delivery, once its signature checks out.
async fn accept(
    state: &AppState,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(StoredWebhook, Delivery), StatusCode> {
    let delivery: Delivery = serde_json::from_slice(body).map_err(|error| {
        tracing::warn!(%error, "refused a webhook delivery ClickUp's shape does not fit");
        StatusCode::BAD_REQUEST
    })?;
    let webhook = state
        .store
        .webhook(&delivery.webhook_id)
        .await
        .map_err(|error| {
            tracing::error!(%error, "could not read a webhook");
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        // 401 and 410 would make ClickUp suspend the webhook: a refusal is a 403.
        .ok_or_else(|| {
            refuse(
                &delivery,
                "refused a delivery for a webhook the Gateway does not know",
            )
        })?;
    let secret = state.cipher.open(&webhook.sealed_secret).map_err(|error| {
        tracing::error!(%error, "could not decrypt the secret of a webhook");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let signature = headers
        .get(SIGNATURE_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| refuse(&delivery, "refused a delivery without a signature"))?;
    if !signature::is_valid(body, &secret, signature) {
        return Err(refuse(
            &delivery,
            "refused a delivery whose signature does not check out",
        ));
    }
    Ok((webhook, delivery))
}

/// Logs why a delivery is refused, and refuses it.
fn refuse(delivery: &Delivery, reason: &str) -> StatusCode {
    tracing::warn!(event = %delivery.event, webhook_id = %delivery.webhook_id, "{reason}");
    StatusCode::FORBIDDEN
}

/// Sends the Change notice `delivery` tells of to the streams of the webhook's user, unless it
/// was told already.
fn fan_out(state: &AppState, webhook: &StoredWebhook, delivery: Delivery) {
    let (Some(kind), Some(task_id)) = (kind_of_event(&delivery.event), delivery.task_id.as_deref())
    else {
        tracing::info!(event = %delivery.event, "no Change notice for this event");
        return;
    };
    let change_ids = delivery.change_ids(task_id);
    if !state.push.is_due(&webhook.webhook_id, kind, &change_ids) {
        tracing::info!(?kind, task_id, "Change notice already sent for this change");
        return;
    }
    tracing::info!(?kind, task_id, "sending a Change notice");
    let task_id = task_id.to_owned();
    let notice = ChangeNotice { kind, task_id };
    state
        .push
        .streams
        .send(&webhook.user_id, &webhook.workspace_id, notice);
}
