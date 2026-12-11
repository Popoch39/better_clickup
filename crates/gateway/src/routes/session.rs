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

/// The hash of the Session Token the request carries as a `Bearer` `Authorization` value, by
/// which the store and the rate limit know its Session. The token is hashed once per request:
/// every extractor that needs the hash after the first reads it from the request.
#[derive(Clone)]
pub(crate) struct SessionTokenHash(pub(crate) String);

impl<S: Send + Sync> FromRequestParts<S> for SessionTokenHash {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        if let Some(hash) = parts.extensions.get::<Self>() {
            return Ok(hash.clone());
        }
        let session_token = bearer_token(parts).ok_or(ApiError::Unauthorized)?;
        let hash = Self(session_token::hash(session_token));
        parts.extensions.insert(hash.clone());
        Ok(hash)
    }
}

/// The ClickUp credential of the live Session whose Session Token the request carries as a
/// `Bearer` `Authorization` value, in the form ClickUp takes it as an `Authorization` value:
/// raw for a Personal API Token, `Bearer` for an Access Token. A Session unused for its lifetime
/// is unauthorized; any other is used, which pushes its end back.
pub(crate) struct SessionCredential(pub(crate) String);

impl FromRequestParts<Arc<AppState>> for SessionCredential {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let SessionTokenHash(token_hash) =
            SessionTokenHash::from_request_parts(parts, state).await?;
        let now = SystemTime::now();
        let sealed = state
            .store
            .use_session(
                &token_hash,
                now,
                earliest_live_use(now, state.session_lifetime),
            )
            .await
            .map_err(ApiError::internal("could not read a Session"))?
            .ok_or(ApiError::Unauthorized)?;
        let credential = state.cipher.open(&sealed).map_err(ApiError::internal(
            "could not decrypt the credential of a Session",
        ))?;
        Ok(Self(credential))
    }
}

/// The Session Token of a `Bearer` `Authorization` header.
fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}
