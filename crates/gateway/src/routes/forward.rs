//! Forwarding a request to ClickUp with the credential of its Session, and ClickUp's answer back
//! unchanged.

use std::sync::Arc;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use axum::response::{IntoResponse, Response};

use super::error::ApiError;
use super::rate_limit::WithinRateLimit;
use super::session::SessionCredential;
use crate::state::AppState;

/// The headers of ClickUp's answer the client reads, passed back as they are.
const PASSED_BACK_HEADERS: [HeaderName; 2] =
    [CONTENT_TYPE, HeaderName::from_static("x-ratelimit-reset")];

/// Sends the request to the same path of ClickUp, with its body and the credential of the
/// Session, and answers with ClickUp's status, body and the headers the client reads. A Session
/// over the Gateway's rate limit is refused before its request reaches ClickUp.
pub(crate) async fn to_clickup(
    State(state): State<Arc<AppState>>,
    SessionCredential(credential): SessionCredential,
    _: WithinRateLimit,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let mut authorization = HeaderValue::from_str(&credential).map_err(ApiError::internal(
        "could not send a credential as a header value",
    ))?;
    authorization.set_sensitive(true);
    let path = uri
        .path_and_query()
        .map_or(uri.path(), |path| path.as_str());
    let request = state
        .http
        .request(method.clone(), format!("{}{path}", state.clickup_base_url))
        .header(AUTHORIZATION, authorization);
    let started = Instant::now();
    let answer = with_body(request, &headers, body)
        .send()
        .await
        .map_err(unreachable_clickup)?;
    tracing::info!(
        %method,
        %path,
        status = answer.status().as_u16(),
        elapsed_ms = started.elapsed().as_millis(),
        "ClickUp answered a forwarded request"
    );
    pass_back(answer).await
}

/// The request with the body the client sent and its `Content-Type`, if it sent one.
fn with_body(
    mut request: reqwest::RequestBuilder,
    headers: &HeaderMap,
    body: Bytes,
) -> reqwest::RequestBuilder {
    if let Some(content_type) = headers.get(CONTENT_TYPE) {
        request = request.header(CONTENT_TYPE, content_type.clone());
    }
    if body.is_empty() {
        request
    } else {
        request.body(body)
    }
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
