//! Ending a Session.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::http::request::Parts;

use super::error::ApiError;
use super::session::bearer_token;
use crate::session_token;
use crate::state::AppState;
use crate::webhook_lifecycle;

/// Ends the Session whose Session Token the request carries, deleting its ClickUp credential with
/// it, expired or not, and the user's webhooks unless another Session of theirs is live. The
/// webhooks are deleted at ClickUp after the answer, so that ClickUp being slow or failing does
/// not hold the sign-out back.
pub(crate) async fn sign_out(
    State(state): State<Arc<AppState>>,
    parts: Parts,
) -> Result<StatusCode, ApiError> {
    let session_token = bearer_token(&parts).ok_or(ApiError::Unauthorized)?;
    let user_id = state
        .store
        .delete_session(&session_token::hash(session_token))
        .await
        .map_err(|error| {
            tracing::error!(%error, "could not delete a Session");
            ApiError::Internal
        })?
        .ok_or(ApiError::Unauthorized)?;
    let retired = webhook_lifecycle::retire_webhooks_of_departed(&state, &user_id).await;
    tokio::spawn(async move { webhook_lifecycle::delete_at_clickup(&state, retired).await });
    Ok(StatusCode::NO_CONTENT)
}
