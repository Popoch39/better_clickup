//! Opening the stream of Change notices of a Workspace: the user's webhook is registered at
//! ClickUp, then the stream stays open, with keep-alives while nothing changes.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::response::sse::{Event, KeepAlive, Sse};
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use super::error::ApiError;
use super::rate_limit::WithinRateLimit;
use super::session::SessionCredential;
use crate::push::{ChangeNotice, WEBHOOK_EVENTS};
use crate::state::AppState;
use crate::store::StoredWebhook;

/// Opens the stream of the Change notices of the Session's user in `workspace_id`, once the
/// user has a webhook in that Workspace.
pub(crate) async fn open(
    State(state): State<Arc<AppState>>,
    SessionCredential(credential): SessionCredential,
    _: WithinRateLimit,
    Path(workspace_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let endpoint = state
        .push
        .webhook_endpoint()
        .ok_or(ApiError::PushUnavailable)?;
    let clickup =
        clickup::Client::with_personal_api_token(&credential, Some(&state.clickup_base_url))
            .map_err(clickup_failure)?;
    let user_id = clickup.authorized_user().await.map_err(clickup_failure)?.id;
    let notices = state.push.streams.subscribe(&user_id, &workspace_id);
    let registration = Registration {
        user_id: &user_id,
        workspace_id: &workspace_id,
        credential: &credential,
        endpoint: &endpoint,
    };
    register_webhook(&state, &clickup, &registration).await?;
    Ok(event_stream(notices, state.push.keep_alive_interval))
}

/// The webhook a stream needs: the user's in the Workspace, delivering to the endpoint.
struct Registration<'a> {
    user_id: &'a str,
    workspace_id: &'a str,
    /// The user's ClickUp credential, kept with the webhook to delete it with.
    credential: &'a str,
    endpoint: &'a str,
}

/// Makes sure the webhook of `registration` delivers: the one recorded, reactivated if ClickUp
/// suspended it, or else a new one.
async fn register_webhook(
    state: &AppState,
    clickup: &clickup::Client,
    registration: &Registration<'_>,
) -> Result<(), ApiError> {
    let _registration = state.push.registration.lock().await;
    let recorded = state
        .store
        .webhook_of(registration.user_id, registration.workspace_id)
        .await
        .map_err(store_failure)?;
    if let Some(webhook_id) = recorded {
        if heal(clickup, &webhook_id, registration).await? {
            return Ok(());
        }
        state
            .store
            .forget_webhook(&webhook_id)
            .await
            .map_err(store_failure)?;
    }
    create_webhook(state, clickup, registration).await
}

/// Reactivates the recorded webhook `webhook_id` if ClickUp suspended it, and returns whether
/// ClickUp still knows it.
async fn heal(
    clickup: &clickup::Client,
    webhook_id: &str,
    registration: &Registration<'_>,
) -> Result<bool, ApiError> {
    let webhooks = clickup
        .webhooks(registration.workspace_id)
        .await
        .map_err(clickup_failure)?;
    let Some(webhook) = webhooks.iter().find(|webhook| webhook.id == webhook_id) else {
        return Ok(false);
    };
    if webhook.suspended {
        clickup
            .reactivate_webhook(webhook_id, registration.endpoint, &WEBHOOK_EVENTS)
            .await
            .map_err(clickup_failure)?;
    }
    Ok(true)
}

/// Creates the webhook of `registration` at ClickUp and records it.
async fn create_webhook(
    state: &AppState,
    clickup: &clickup::Client,
    registration: &Registration<'_>,
) -> Result<(), ApiError> {
    let webhook = clickup
        .create_webhook(
            registration.workspace_id,
            registration.endpoint,
            &WEBHOOK_EVENTS,
        )
        .await
        .map_err(clickup_failure)?;
    let webhook = StoredWebhook {
        webhook_id: webhook.id,
        user_id: registration.user_id.to_owned(),
        workspace_id: registration.workspace_id.to_owned(),
        sealed_secret: seal(state, &webhook.secret)?,
    };
    state
        .store
        .insert_webhook(&webhook, &seal(state, registration.credential)?)
        .await
        .map_err(store_failure)
}

/// `secret`, sealed to be kept in the store.
fn seal(state: &AppState, secret: &str) -> Result<Vec<u8>, ApiError> {
    state.cipher.seal(secret).map_err(|error| {
        tracing::error!(%error, "could not encrypt the secret or the credential of a webhook");
        ApiError::Internal
    })
}

/// The Server-Sent Events of `notices`, one per Change notice, with a keep-alive after each
/// silence of `keep_alive_interval`. A stream that falls too far behind ends, so that its client
/// reconnects and catches up.
fn event_stream(
    notices: broadcast::Receiver<ChangeNotice>,
    keep_alive_interval: Duration,
) -> impl IntoResponse {
    let events = BroadcastStream::new(notices)
        .map_while(Result::ok)
        .map(|notice| Event::default().json_data(notice));
    Sse::new(events).keep_alive(KeepAlive::new().interval(keep_alive_interval))
}

/// How a failure of ClickUp while opening a stream is answered.
fn clickup_failure(error: clickup::Error) -> ApiError {
    match error {
        clickup::Error::Unauthorized => ApiError::Unauthorized,
        error => {
            tracing::warn!(%error, "ClickUp failed while a stream opened");
            ApiError::BadGateway
        }
    }
}

fn store_failure(error: sqlx::Error) -> ApiError {
    tracing::error!(%error, "could not read or record a webhook");
    ApiError::Internal
}
