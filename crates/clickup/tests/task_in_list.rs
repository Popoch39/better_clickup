//! One Task read again on its own, as far as it is still on the board of its List, driven
//! through the public client against a simulated ClickUp.

mod common;

use clickup::Error;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// Answers only the documented request for the Task `abc`.
async fn respond_to_task_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The Task `abc` as ClickUp sends it, in the List `list_id`.
fn wire_task(list_id: &str) -> serde_json::Value {
    json!({
        "id": "abc",
        "name": "Write the release notes",
        "status": {"status": "in progress", "color": "#3b5bdb", "type": "custom", "orderindex": 1},
        "orderindex": "12.50000",
        "parent": null,
        "archived": false,
        "list": {"id": list_id, "name": "Sprint 14", "access": true},
    })
}

#[tokio::test]
async fn returns_the_task_of_the_list() {
    let server = MockServer::start().await;
    respond_to_task_request(&server, ok(wire_task("900"))).await;

    let task = client_for(&server)
        .task_in_list("900", "abc")
        .await
        .expect("the Task reads")
        .expect("the Task is in the List");

    assert_eq!(task.id, "abc");
    assert_eq!(task.name, "Write the release notes");
    assert_eq!(task.status, "in progress");
    assert_eq!(task.order_index, 12.5);
}

#[tokio::test]
async fn returns_no_task_once_it_moved_to_another_list() {
    let server = MockServer::start().await;
    respond_to_task_request(&server, ok(wire_task("901"))).await;

    let task = client_for(&server).task_in_list("900", "abc").await;

    assert_eq!(task.ok(), Some(None));
}

#[tokio::test]
async fn returns_no_task_once_it_is_archived() {
    let server = MockServer::start().await;
    let mut archived = wire_task("900");
    archived["archived"] = json!(true);
    respond_to_task_request(&server, ok(archived)).await;

    let task = client_for(&server).task_in_list("900", "abc").await;

    assert_eq!(task.ok(), Some(None));
}

#[tokio::test]
async fn returns_no_task_once_it_became_a_subtask() {
    let server = MockServer::start().await;
    let mut subtask = wire_task("900");
    subtask["parent"] = json!("xyz");
    respond_to_task_request(&server, ok(subtask)).await;

    let task = client_for(&server).task_in_list("900", "abc").await;

    assert_eq!(task.ok(), Some(None));
}

#[tokio::test]
async fn fails_with_the_status_clickup_answers_for_a_task_it_does_not_have() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(404)
        .set_body_json(json!({"err": "Task not found, deleted", "ECODE": "ITEM_013"}));
    respond_to_task_request(&server, failure).await;

    let result = client_for(&server).task_in_list("900", "abc").await;

    assert!(
        matches!(result, Err(Error::Api { status: 404, .. })),
        "{result:?}"
    );
}
