//! Holding a Session to the Gateway's rate limit before its request reaches ClickUp.

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::error::ApiError;
use super::session::bearer_token;
use crate::session_token;
use crate::state::AppState;

/// A request the rate limit of its Session lets through. Extract it after
/// [`SessionCredential`](super::session::SessionCredential), so that only the requests of a
/// known Session are counted.
pub(crate) struct WithinRateLimit;

impl FromRequestParts<Arc<AppState>> for WithinRateLimit {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let session_token = bearer_token(parts).ok_or(ApiError::Unauthorized)?;
        state
            .rate_limiter
            .count(&session_token::hash(session_token))
            .map_err(|limit| ApiError::RateLimited {
                resets_in: limit.resets_in,
            })?;
        Ok(Self)
    }
}
