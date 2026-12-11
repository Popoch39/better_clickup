//! Ending a Session.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::http::request::Parts;

use super::error::ApiError;
use super::session::bearer_token;
use crate::session_token;
use crate::state::AppState;

/// Ends the Session whose Session Token the request carries, deleting its ClickUp credential with
/// it, expired or not.
pub(crate) async fn sign_out(
    State(state): State<Arc<AppState>>,
    parts: Parts,
) -> Result<StatusCode, ApiError> {
    let session_token = bearer_token(&parts).ok_or(ApiError::Unauthorized)?;
    let deleted = state
        .store
        .delete_session(&session_token::hash(session_token))
        .await
        .map_err(|error| {
            tracing::error!(%error, "could not delete a Session");
            ApiError::Internal
        })?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::Unauthorized)
    }
}
