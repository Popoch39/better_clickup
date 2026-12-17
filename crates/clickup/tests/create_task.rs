//! Creating a Task in a List, driven through the public client against a simulated ClickUp.

mod common;

use std::time::{Duration, UNIX_EPOCH};

use clickup::{Error, NewTask, Priority};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request: a Task "Write the release notes" created in the List
/// `900` at the Status "to do".
async fn respond_to_create_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/v2/list/900/task"))
        .and(header("Authorization", AUTHORIZATION))
        .and(header("Content-Type", "application/json"))
        .and(body_json(
            json!({"name": "Write the release notes", "status": "to do"}),
        ))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

/// A Task "Write the release notes" to do, and nothing else.
fn release_notes() -> NewTask {
    NewTask {
        name: "Write the release notes".to_owned(),
        status: "to do".to_owned(),
        ..NewTask::default()
    }
}

#[tokio::test]
async fn sends_what_else_the_task_was_given() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/list/900/task"))
        .and(body_json(json!({
            "name": "Write the release notes",
            "status": "to do",
            "description": "For 0.3",
            "priority": 2,
            "start_date": 1_765_000_000_000_u64,
            "due_date": 1_765_400_000_000_u64,
            "assignees": [183, 184],
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "abc",
            "name": "Write the release notes",
            "status": {"status": "to do", "color": "#868b94", "type": "open", "orderindex": 0},
            "orderindex": "42.00000",
        })))
        .expect(1)
        .mount(&server)
        .await;
    let task = NewTask {
        description: Some("For 0.3".to_owned()),
        priority: Some(Priority::High),
        start_date: Some(UNIX_EPOCH + Duration::from_millis(1_765_000_000_000)),
        due_date: Some(UNIX_EPOCH + Duration::from_millis(1_765_400_000_000)),
        assignees: vec!["183".to_owned(), "184".to_owned()],
        ..release_notes()
    };

    let created = client_for(&server).create_task("900", &task).await;

    assert!(created.is_ok(), "{created:?}");
}

#[tokio::test]
async fn sends_the_parent_of_a_subtask() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/list/900/task"))
        .and(body_json(json!({
            "name": "Write the release notes",
            "status": "to do",
            "parent": "abc",
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "def",
            "name": "Write the release notes",
            "status": {"status": "to do", "color": "#868b94", "type": "open", "orderindex": 0},
            "orderindex": "43.00000",
            "parent": "abc",
        })))
        .expect(1)
        .mount(&server)
        .await;
    let task = NewTask {
        parent: Some("abc".to_owned()),
        ..release_notes()
    };

    let created = client_for(&server).create_task("900", &task).await;

    assert!(created.is_ok(), "{created:?}");
}

#[tokio::test]
async fn sends_the_name_and_the_status_and_returns_the_task_clickup_created() {
    let server = MockServer::start().await;
    let answer = json!({
        "id": "abc",
        "name": "Write the release notes",
        "status": {"status": "to do", "color": "#868b94", "type": "open", "orderindex": 0},
        "orderindex": "42.00000",
        "parent": null,
    });
    respond_to_create_request(&server, ResponseTemplate::new(200).set_body_json(answer)).await;

    let task = client_for(&server)
        .create_task("900", &release_notes())
        .await
        .expect("the Task is created");

    assert_eq!(
        (task.id.as_str(), task.name.as_str(), task.status.as_str()),
        ("abc", "Write the release notes", "to do")
    );
    assert_eq!(task.order_index, 42.);
}

#[tokio::test]
async fn fails_with_the_message_and_code_clickup_refuses_the_task_with() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Status does not exist", "ECODE": "ITEM_114"}));
    respond_to_create_request(&server, failure).await;

    let result = client_for(&server)
        .create_task("900", &release_notes())
        .await;

    assert!(
        matches!(&result, Err(Error::Api { status: 400, code: Some(code), .. }) if code == "ITEM_114"),
        "{result:?}"
    );
}

#[tokio::test]
async fn fails_as_unauthorized_when_clickup_no_longer_accepts_the_token() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));
    respond_to_create_request(&server, failure).await;

    let result = client_for(&server)
        .create_task("900", &release_notes())
        .await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}
