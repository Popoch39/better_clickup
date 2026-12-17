//! Ticking a Checklist item off and back, driven through the public client against a simulated
//! ClickUp.

mod common;

use clickup::Error;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// The Checklist `c1` as ClickUp answers a change, its item `i1` ticked off when `resolved`.
fn answered_checklist(resolved: bool) -> Value {
    json!({"checklist": {
        "id": "c1",
        "task_id": "abc",
        "name": "Review",
        "orderindex": 1,
        "items": [{"id": "i1", "name": "Test", "orderindex": 0, "resolved": resolved, "children": []}],
    }})
}

/// Answers only a `PUT` of the item `i1` of the Checklist `c1` with `body`, once.
async fn respond_to_change(server: &MockServer, body: Value, response: ResponseTemplate) {
    Mock::given(method("PUT"))
        .and(path("/v2/checklist/c1/checklist_item/i1"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(body))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn ticks_an_item_off_and_returns_the_checklist_clickup_answers_with() {
    let server = MockServer::start().await;
    respond_to_change(
        &server,
        json!({"resolved": true}),
        ResponseTemplate::new(200).set_body_json(answered_checklist(true)),
    )
    .await;

    let checklist = client_for(&server)
        .set_checklist_item_resolved("c1", "i1", true)
        .await
        .expect("the item is ticked off");

    assert_eq!(checklist.resolved_count(), 1);
}

#[tokio::test]
async fn unticks_an_item() {
    let server = MockServer::start().await;
    respond_to_change(
        &server,
        json!({"resolved": false}),
        ResponseTemplate::new(200).set_body_json(answered_checklist(false)),
    )
    .await;

    let checklist = client_for(&server)
        .set_checklist_item_resolved("c1", "i1", false)
        .await
        .expect("the item is unticked");

    assert_eq!(checklist.resolved_count(), 0);
}

#[tokio::test]
async fn fails_as_an_api_error_when_clickup_refuses_the_change() {
    let server = MockServer::start().await;
    respond_to_change(
        &server,
        json!({"resolved": true}),
        ResponseTemplate::new(404)
            .set_body_json(json!({"err": "Item not found", "ECODE": "CHECK_004"})),
    )
    .await;

    let result = client_for(&server)
        .set_checklist_item_resolved("c1", "i1", true)
        .await;

    assert!(
        matches!(result, Err(Error::Api { status: 404, .. })),
        "{result:?}"
    );
}
