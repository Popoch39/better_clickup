//! The Session a request is made in, found from the Session Token it carries.

use std::sync::Arc;
use std::time::SystemTime;

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use super::error::ApiError;
use crate::session_lifetime::earliest_live_use;
use crate::session_token;
use crate::state::AppState;

/// The ClickUp credential of the live Session whose Session Token the request carries as a
/// `Bearer` `Authorization` value, in the form ClickUp takes it as an `Authorization` value:
/// raw for a Personal API Token, `Bearer` for an Access Token. A Session unused for its lifetime is unauthorized; any other
/// is used, which pushes its end back.
pub(crate) struct SessionCredential(pub(crate) String);

impl FromRequestParts<Arc<AppState>> for SessionCredential {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let session_token = bearer_token(parts).ok_or(ApiError::Unauthorized)?;
        let now = SystemTime::now();
        let sealed = state
            .store
            .use_session(
                &session_token::hash(session_token),
                now,
                earliest_live_use(now, state.session_lifetime),
            )
            .await
            .map_err(|error| {
                tracing::error!(%error, "could not read a Session");
                ApiError::Internal
            })?
            .ok_or(ApiError::Unauthorized)?;
        let credential = state.cipher.open(&sealed).map_err(|error| {
            tracing::error!(%error, "could not decrypt the credential of a Session");
            ApiError::Internal
        })?;
        Ok(Self(credential))
    }
}

/// The Session Token of a `Bearer` `Authorization` header.
pub(super) fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}
