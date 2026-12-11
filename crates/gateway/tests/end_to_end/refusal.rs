//! The Gateway refuses what is outside the routes the app uses, without reaching ClickUp.

use reqwest::{Method, StatusCode};
use wiremock::MockServer;

use crate::common::{gateway_request, signed_in_gateway};

/// The number of requests ClickUp received.
async fn requests_received_by(clickup: &MockServer) -> Option<usize> {
    clickup
        .received_requests()
        .await
        .map(|requests| requests.len())
}

/// The `ECODE` of an answer of the Gateway, if its body is a ClickUp-shaped error.
async fn error_code(answer: reqwest::Response) -> Option<String> {
    let body = answer.bytes().await.ok()?;
    let error: serde_json::Value = serde_json::from_slice(&body).ok()?;
    error.get("ECODE")?.as_str().map(str::to_owned)
}

#[tokio::test]
async fn a_route_outside_the_allowlist_is_refused() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let answer = gateway_request(
        &gateway,
        Method::GET,
        "/v2/team/9001/webhook",
        &session_token,
    )
    .await;

    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        error_code(answer).await,
        Some("GATEWAY_ROUTE_REFUSED".to_owned())
    );
}

#[tokio::test]
async fn a_route_outside_the_allowlist_reaches_nothing_at_clickup() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    gateway_request(
        &gateway,
        Method::GET,
        "/v2/team/9001/webhook",
        &session_token,
    )
    .await;

    assert_eq!(
        requests_received_by(&clickup).await,
        Some(1),
        "only the sign-in reached ClickUp"
    );
}

#[tokio::test]
async fn a_method_outside_the_allowlist_is_refused() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let answer = gateway_request(&gateway, Method::DELETE, "/v2/task/abc", &session_token).await;

    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        error_code(answer).await,
        Some("GATEWAY_ROUTE_REFUSED".to_owned())
    );
}

#[tokio::test]
async fn a_method_outside_the_allowlist_reaches_nothing_at_clickup() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    gateway_request(&gateway, Method::DELETE, "/v2/task/abc", &session_token).await;

    assert_eq!(
        requests_received_by(&clickup).await,
        Some(1),
        "only the sign-in reached ClickUp"
    );
}
