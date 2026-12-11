//! Ending a Session.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;

use super::error::ApiError;
use super::session::SessionTokenHash;
use crate::state::AppState;
use crate::webhook_lifecycle;

/// Ends the Session whose Session Token the request carries, deleting its ClickUp credential with
/// it, expired or not, and the user's webhooks unless another Session of theirs is live. The
/// webhooks are deleted at ClickUp after the answer, so that ClickUp being slow or failing does
/// not hold the sign-out back.
pub(crate) async fn sign_out(
    State(state): State<Arc<AppState>>,
    SessionTokenHash(token_hash): SessionTokenHash,
) -> Result<StatusCode, ApiError> {
    let user_id = state
        .store
        .delete_session(&token_hash)
        .await
        .map_err(ApiError::internal("could not delete a Session"))?
        .ok_or(ApiError::Unauthorized)?;
    let retired = webhook_lifecycle::retire_webhooks_of_departed(&state, &user_id).await;
    tokio::spawn(async move { webhook_lifecycle::delete_at_clickup(&state, retired).await });
    Ok(StatusCode::NO_CONTENT)
}
