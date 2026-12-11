//! The Gateway's own rate limit, per Session.

use std::time::{Duration, SystemTime};

use clickup::{Error, Workspace};
use gateway::{RateLimit, StoreLocation};
use serde_json::json;
use wiremock::MockServer;

use crate::common::{
    ENCRYPTION_KEY, accept_personal_api_token, clickup_request, client_for, config, ok, sign_in,
    start_gateway,
};

/// A Gateway pointed at `clickup` that lets each Session make `requests` requests per `window`.
async fn start_gateway_limited_to(clickup: &MockServer, requests: u32, window: Duration) -> String {
    accept_personal_api_token(clickup).await;
    clickup_request("GET", "/v2/team")
        .respond_with(ok(json!({"teams": []})))
        .mount(clickup)
        .await;
    let mut config = config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY);
    config.session_rate_limit = RateLimit { requests, window };
    start_gateway(config).await
}

/// Reads the Workspaces through `gateway` `times` times, and returns the last answer.
async fn read_workspaces(
    gateway: &str,
    session_token: &str,
    times: usize,
) -> Result<Vec<Workspace>, Error> {
    let client = client_for(gateway, session_token);
    let mut last = client.workspaces().await;
    for _ in 1..times {
        last = client.workspaces().await;
    }
    last
}

/// The number of requests for the Workspaces ClickUp received.
async fn workspaces_requests_received_by(clickup: &MockServer) -> Option<usize> {
    let requests = clickup.received_requests().await?;
    Some(
        requests
            .iter()
            .filter(|request| request.url.path() == "/v2/team")
            .count(),
    )
}

#[tokio::test]
async fn a_session_within_the_limit_is_served() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_limited_to(&clickup, 2, Duration::from_secs(60)).await;
    let session_token = sign_in(&gateway).await;

    let workspaces = read_workspaces(&gateway, &session_token, 2).await;

    assert_eq!(workspaces.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn a_session_over_the_limit_is_rate_limited_until_the_end_of_the_window() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_limited_to(&clickup, 2, Duration::from_secs(60)).await;
    let session_token = sign_in(&gateway).await;
    let before = SystemTime::now();

    let workspaces = read_workspaces(&gateway, &session_token, 3).await;

    let latest_reset = before + Duration::from_secs(62);
    assert!(
        matches!(workspaces, Err(Error::RateLimited { reset_at: Some(at) }) if at > before && at <= latest_reset),
        "{workspaces:?}"
    );
}

#[tokio::test]
async fn a_request_over_the_limit_reaches_nothing_at_clickup() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_limited_to(&clickup, 2, Duration::from_secs(60)).await;
    let session_token = sign_in(&gateway).await;

    let _ = read_workspaces(&gateway, &session_token, 3).await;

    assert_eq!(workspaces_requests_received_by(&clickup).await, Some(2));
}

#[tokio::test]
async fn another_session_is_not_affected() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_limited_to(&clickup, 2, Duration::from_secs(60)).await;
    let limited = sign_in(&gateway).await;
    let other = sign_in(&gateway).await;
    let _ = read_workspaces(&gateway, &limited, 3).await;

    let workspaces = read_workspaces(&gateway, &other, 1).await;

    assert_eq!(workspaces.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn a_session_is_served_again_once_the_window_has_passed() {
    let clickup = MockServer::start().await;
    let window = Duration::from_millis(200);
    let gateway = start_gateway_limited_to(&clickup, 1, window).await;
    let session_token = sign_in(&gateway).await;
    let _ = read_workspaces(&gateway, &session_token, 2).await;

    tokio::time::sleep(window).await;
    let workspaces = read_workspaces(&gateway, &session_token, 1).await;

    assert_eq!(workspaces.ok(), Some(Vec::new()));
}
