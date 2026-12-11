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
    register_webhook(&state, &clickup, &user_id, &workspace_id, &endpoint).await?;
    Ok(event_stream(notices, state.push.keep_alive_interval))
}

/// Creates the webhook of `user_id` in `workspace_id` at ClickUp, unless one is recorded.
async fn register_webhook(
    state: &AppState,
    clickup: &clickup::Client,
    user_id: &str,
    workspace_id: &str,
    endpoint: &str,
) -> Result<(), ApiError> {
    let _registration = state.push.registration.lock().await;
    if state
        .store
        .has_webhook(user_id, workspace_id)
        .await
        .map_err(store_failure)?
    {
        return Ok(());
    }
    let webhook = clickup
        .create_webhook(workspace_id, endpoint, &WEBHOOK_EVENTS)
        .await
        .map_err(clickup_failure)?;
    let sealed_secret = state.cipher.seal(&webhook.secret).map_err(|error| {
        tracing::error!(%error, "could not encrypt the secret of a webhook");
        ApiError::Internal
    })?;
    let webhook = StoredWebhook {
        webhook_id: webhook.id,
        user_id: user_id.to_owned(),
        workspace_id: workspace_id.to_owned(),
        sealed_secret,
    };
    state
        .store
        .insert_webhook(&webhook)
        .await
        .map_err(store_failure)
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
