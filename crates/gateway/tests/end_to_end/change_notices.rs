//! Opening the stream of Change notices of a Workspace, which registers the user's webhook at
//! ClickUp.

use std::time::Duration;

use clickup::ChangeNoticesError;
use gateway::{RateLimit, StoreLocation};
use serde_json::Value;
use wiremock::MockServer;

use crate::common::{
    ENCRYPTION_KEY, PERSONAL_API_TOKEN, accept_personal_api_token, client_for, config, sign_in,
    start_gateway, start_gateway_for,
};
use crate::push_helpers::{
    PUBLIC_URL, WEBHOOK_ID, WEBHOOK_SECRET, WORKSPACE_ID, accept_webhook, open_change_notices,
    start_gateway_with_push,
};

/// The bodies of the webhook creations ClickUp received.
async fn webhook_creations(clickup: &MockServer) -> Vec<Value> {
    let webhook_path = format!("/v2/team/{WORKSPACE_ID}/webhook");
    clickup
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|request| request.method.as_str() == "POST" && request.url.path() == webhook_path)
        .map(|request| serde_json::from_slice(&request.body).expect("a JSON body"))
        .collect()
}

#[tokio::test]
async fn opening_the_stream_creates_a_webhook_pointed_at_the_public_url() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let _notices = open_change_notices(&gateway, &session_token).await;

    let endpoints: Vec<Value> = webhook_creations(&clickup)
        .await
        .into_iter()
        .map(|body| body["endpoint"].clone())
        .collect();
    assert_eq!(endpoints, [format!("{PUBLIC_URL}/webhooks/clickup")]);
}

#[tokio::test]
async fn opening_the_stream_asks_clickup_for_the_events_of_tasks_and_comments() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let _notices = open_change_notices(&gateway, &session_token).await;

    let events: Vec<Value> = webhook_creations(&clickup)
        .await
        .into_iter()
        .map(|body| body["events"].clone())
        .collect();
    assert_eq!(
        events,
        [serde_json::json!([
            "taskCreated",
            "taskUpdated",
            "taskDeleted",
            "taskMoved",
            "taskCommentPosted",
            "taskCommentUpdated"
        ])]
    );
}

#[tokio::test]
async fn opening_the_stream_again_does_not_create_a_second_webhook() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(&clickup).await;
    let session_token = sign_in(&gateway).await;
    let _first = open_change_notices(&gateway, &session_token).await;

    let _second = open_change_notices(&gateway, &session_token).await;

    assert_eq!(webhook_creations(&clickup).await.len(), 1);
}

#[tokio::test]
async fn another_session_of_the_same_user_does_not_create_a_second_webhook() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(&clickup).await;
    let first_session = sign_in(&gateway).await;
    let second_session = sign_in(&gateway).await;
    let _first = open_change_notices(&gateway, &first_session).await;

    let _second = open_change_notices(&gateway, &second_session).await;

    assert_eq!(webhook_creations(&clickup).await.len(), 1);
}

#[tokio::test]
async fn without_a_public_url_the_client_reports_that_push_is_unavailable() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let notices = client_for(&gateway, &session_token)
        .change_notices(WORKSPACE_ID)
        .await;

    assert!(matches!(notices, Err(ChangeNoticesError::PushUnavailable)));
}

#[tokio::test]
async fn without_a_public_url_no_webhook_is_created() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let _ = client_for(&gateway, &session_token)
        .change_notices(WORKSPACE_ID)
        .await;

    assert_eq!(webhook_creations(&clickup).await.len(), 0);
}

#[tokio::test]
async fn an_unknown_session_token_cannot_open_the_stream() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_with_push(&clickup).await;

    let notices = client_for(&gateway, "an-unknown-session-token")
        .change_notices(WORKSPACE_ID)
        .await;

    assert!(matches!(
        notices,
        Err(ChangeNoticesError::Request(clickup::Error::Unauthorized))
    ));
}

#[tokio::test]
async fn the_stream_sends_keep_alives_while_nothing_changes() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let mut config = config(&clickup, StoreLocation::InMemory, ENCRYPTION_KEY);
    config.public_url = Some(PUBLIC_URL.to_owned());
    config.keep_alive_interval = Duration::from_millis(50);
    let gateway = start_gateway(config).await;
    let session_token = sign_in(&gateway).await;
    let mut stream = reqwest::Client::new()
        .get(format!(
            "{gateway}/workspaces/{WORKSPACE_ID}/change-notices"
        ))
        .bearer_auth(&session_token)
        .send()
        .await
        .expect("the stream opens");

    let first_chunk = tokio::time::timeout(Duration::from_secs(5), stream.chunk()).await;

    let keep_alive = first_chunk.ok().and_then(Result::ok).flatten();
    assert_eq!(keep_alive.as_deref(), Some(&b":\n\n"[..]));
}

#[tokio::test]
async fn opening_streams_counts_against_the_rate_limit_of_the_session() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let mut config = config(&clickup, StoreLocation::InMemory, ENCRYPTION_KEY);
    config.public_url = Some(PUBLIC_URL.to_owned());
    config.session_rate_limit = RateLimit {
        requests: 1,
        window: Duration::from_secs(60),
    };
    let gateway = start_gateway(config).await;
    let session_token = sign_in(&gateway).await;
    let _first = open_change_notices(&gateway, &session_token).await;

    let second = client_for(&gateway, &session_token)
        .change_notices(WORKSPACE_ID)
        .await;

    assert!(matches!(
        second,
        Err(ChangeNoticesError::Request(
            clickup::Error::RateLimited { .. }
        ))
    ));
}
