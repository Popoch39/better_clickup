//! Starting a Session with a ClickUp credential: a Personal API Token, or the one-time code that
//! ends an OAuth sign-in.

use std::sync::Arc;
use std::time::SystemTime;

use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use crate::session_token;
use crate::state::AppState;

/// What signing in with a Personal API Token sends.
#[derive(Deserialize)]
pub(crate) struct PersonalApiTokenSignIn {
    personal_api_token: String,
}

/// What signing in with the one-time code of an OAuth sign-in sends.
#[derive(Deserialize)]
pub(crate) struct OneTimeCodeSignIn {
    one_time_code: String,
}

/// What the Gateway answers when a Session starts.
#[derive(Serialize)]
pub(crate) struct SessionStarted {
    session_token: String,
}

/// Starts a Session with a Personal API Token once ClickUp accepts it.
pub(crate) async fn with_personal_api_token(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PersonalApiTokenSignIn>,
) -> Result<Json<SessionStarted>, ApiError> {
    let user = check_personal_api_token(&state, &request.personal_api_token).await?;
    let session_token = start_session(&state, &user.id, &request.personal_api_token).await?;
    Ok(Json(SessionStarted { session_token }))
}

/// Starts a Session with the Access Token an OAuth sign-in got, in exchange for its one-time
/// code. An unknown, used or expired code is unauthorized.
pub(crate) async fn with_one_time_code(
    State(state): State<Arc<AppState>>,
    Json(request): Json<OneTimeCodeSignIn>,
) -> Result<Json<SessionStarted>, ApiError> {
    let granted = state
        .oauth
        .one_time_codes
        .take(&request.one_time_code)
        .ok_or(ApiError::Unauthorized)?;
    let session_token =
        record_session(&state, &granted.user_id, &granted.sealed_credential).await?;
    Ok(Json(SessionStarted { session_token }))
}

/// Asks ClickUp for the Authorized User of the token, which is how ClickUp validates it.
async fn check_personal_api_token(
    state: &AppState,
    token: &str,
) -> Result<clickup::AuthorizedUser, ApiError> {
    let client = clickup::Client::with_personal_api_token(token, Some(&state.clickup_base_url))
        .map_err(sign_in_error)?;
    client.authorized_user().await.map_err(sign_in_error)
}

/// Records a Session of the ClickUp user `user_id` holding `credential`, sealed, and returns its
/// new Session Token.
async fn start_session(
    state: &AppState,
    user_id: &str,
    credential: &str,
) -> Result<String, ApiError> {
    let sealed = state.cipher.seal(credential).map_err(|error| {
        tracing::error!(%error, "could not encrypt a credential");
        ApiError::Internal
    })?;
    record_session(state, user_id, &sealed).await
}

/// Records a Session of the ClickUp user `user_id` holding the `sealed` credential, and returns
/// its new Session Token.
async fn record_session(
    state: &AppState,
    user_id: &str,
    sealed: &[u8],
) -> Result<String, ApiError> {
    let session_token = session_token::generate();
    state
        .store
        .insert_session(
            &session_token::hash(&session_token),
            user_id,
            sealed,
            SystemTime::now(),
        )
        .await
        .map_err(|error| {
            tracing::error!(%error, "could not record a Session");
            ApiError::Internal
        })?;
    Ok(session_token)
}

/// How a failure of ClickUp to check a credential is answered.
fn sign_in_error(error: clickup::Error) -> ApiError {
    match error {
        clickup::Error::Unauthorized => ApiError::Unauthorized,
        error => {
            tracing::warn!(%error, "ClickUp could not check a credential");
            ApiError::BadGateway
        }
    }
}
