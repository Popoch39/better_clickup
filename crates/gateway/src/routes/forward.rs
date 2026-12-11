//! Forwarding a request to ClickUp with the credential of its Session, and ClickUp's answer back
//! unchanged.

use std::sync::Arc;

use axum::extract::State;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use axum::response::{IntoResponse, Response};

use super::error::ApiError;
use super::session::SessionCredential;
use crate::state::AppState;

/// The headers of ClickUp's answer the client reads, passed back as they are.
const PASSED_BACK_HEADERS: [HeaderName; 2] =
    [CONTENT_TYPE, HeaderName::from_static("x-ratelimit-reset")];

/// Sends the request to the same path of ClickUp with the credential of the Session, and
/// answers with ClickUp's status, body and the headers the client reads.
pub(crate) async fn to_clickup(
    State(state): State<Arc<AppState>>,
    SessionCredential(credential): SessionCredential,
    method: Method,
    uri: Uri,
) -> Result<Response, ApiError> {
    let mut authorization = HeaderValue::from_str(&credential).map_err(|_| ApiError::Internal)?;
    authorization.set_sensitive(true);
    let path = uri
        .path_and_query()
        .map_or(uri.path(), |path| path.as_str());
    let answer = state
        .http
        .request(method, format!("{}{path}", state.clickup_base_url))
        .header(AUTHORIZATION, authorization)
        .send()
        .await
        .map_err(unreachable_clickup)?;
    pass_back(answer).await
}

/// ClickUp's answer as the Gateway's own.
async fn pass_back(answer: reqwest::Response) -> Result<Response, ApiError> {
    let status = answer.status();
    let headers: HeaderMap = PASSED_BACK_HEADERS
        .iter()
        .filter_map(|name| Some((name.clone(), answer.headers().get(name)?.clone())))
        .collect();
    let body = answer.bytes().await.map_err(unreachable_clickup)?;
    Ok((status, headers, body).into_response())
}

fn unreachable_clickup(error: reqwest::Error) -> ApiError {
    tracing::warn!(%error, "could not reach ClickUp");
    ApiError::BadGateway
}
