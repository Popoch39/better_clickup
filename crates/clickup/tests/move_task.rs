//! Moving a Task to another Status, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, UNIX_EPOCH};

use clickup::Error;
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: Task `abc` set to the Status "in progress".
async fn respond_to_move_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("PUT"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({"status": "in progress"})))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn sends_the_status_name_and_returns_the_task_clickup_answers_with() {
    let server = MockServer::start().await;
    let answer = json!({
        "id": "abc",
        "name": "Write the release notes",
        "status": {"status": "in progress", "color": "#3b5bdb", "type": "custom", "orderindex": 1},
        "orderindex": "12.50000",
        "parent": null,
    });
    respond_to_move_request(&server, ResponseTemplate::new(200).set_body_json(answer)).await;

    let task = client_for(&server)
        .move_task("abc", "in progress")
        .await
        .expect("the Task moves");

    assert_eq!(task.id, "abc");
    assert_eq!(task.name, "Write the release notes");
    assert_eq!(task.status, "in progress");
    assert_eq!(task.order_index, 12.5);
}

#[tokio::test]
async fn fails_as_unauthorized_when_clickup_no_longer_accepts_the_token() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));
    respond_to_move_request(&server, failure).await;

    let result = client_for(&server).move_task("abc", "in progress").await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}

#[tokio::test]
async fn fails_as_rate_limited_with_the_time_the_limit_resets() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");
    respond_to_move_request(&server, failure).await;

    let result = client_for(&server).move_task("abc", "in progress").await;

    let expected_reset = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    assert!(
        matches!(result, Err(Error::RateLimited { reset_at: Some(at) }) if at == expected_reset),
        "{result:?}"
    );
}

#[tokio::test]
async fn fails_with_the_message_and_code_clickup_refuses_the_move_with() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Status does not exist", "ECODE": "ITEM_114"}));
    respond_to_move_request(&server, failure).await;

    let result = client_for(&server).move_task("abc", "in progress").await;

    match result {
        Err(Error::Api {
            status,
            message,
            code,
        }) => {
            assert_eq!(status, 400);
            assert_eq!(message.as_deref(), Some("Status does not exist"));
            assert_eq!(code.as_deref(), Some("ITEM_114"));
        }
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn fails_to_decode_an_answer_that_is_not_a_task() {
    let server = MockServer::start().await;
    respond_to_move_request(
        &server,
        ResponseTemplate::new(200).set_body_string("<html>"),
    )
    .await;

    let result = client_for(&server).move_task("abc", "in progress").await;

    assert!(matches!(result, Err(Error::Decode(_))), "{result:?}");
}
