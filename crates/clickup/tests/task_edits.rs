//! Changing the priority, the dates and the assignees of a Task, driven through the public client against a
//! simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{Error, Priority};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// The Task `abc` as ClickUp answers a change, with the priority and the assignees given.
fn answered_task(priority: Value, assignees: Value) -> Value {
    json!({
        "id": "abc",
        "name": "Write the release notes",
        "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
        "orderindex": "1.00000",
        "priority": priority,
        "assignees": assignees,
    })
}

/// Answers only a `PUT` of the Task `abc` with `body`, once.
async fn respond_to_change(server: &MockServer, body: Value, response: ResponseTemplate) {
    Mock::given(method("PUT"))
        .and(path("/v2/task/abc"))
        .and(header("Authorization", AUTHORIZATION))
        .and(body_json(body))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn sends_the_level_of_the_priority_and_returns_the_task_clickup_answers_with() {
    let server = MockServer::start().await;
    let answer = answered_task(json!({"priority": "high"}), json!([]));
    respond_to_change(
        &server,
        json!({"priority": 2}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .set_priority("abc", Some(Priority::High))
        .await
        .expect("the priority changes");

    assert_eq!(task.priority, Some(Priority::High));
}

#[tokio::test]
async fn clears_the_priority_with_null() {
    let server = MockServer::start().await;
    let answer = answered_task(Value::Null, json!([]));
    respond_to_change(
        &server,
        json!({"priority": null}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .set_priority("abc", None)
        .await
        .expect("the priority clears");

    assert_eq!(task.priority, None);
}

#[tokio::test]
async fn sends_both_dates_in_milliseconds_and_reads_them_back() {
    let server = MockServer::start().await;
    let mut answer = answered_task(Value::Null, json!([]));
    answer["start_date"] = json!("1765411200000");
    answer["due_date"] = json!("1766016000000");
    respond_to_change(
        &server,
        json!({"start_date": 1_765_411_200_000_u64, "due_date": 1_766_016_000_000_u64}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .set_dates(
            "abc",
            Some(at_millis(1_765_411_200_000)),
            Some(at_millis(1_766_016_000_000)),
        )
        .await
        .expect("the dates change");

    assert_eq!(task.start_date, Some(at_millis(1_765_411_200_000)));
    assert_eq!(task.due_date, Some(at_millis(1_766_016_000_000)));
}

#[tokio::test]
async fn clears_a_date_with_null() {
    let server = MockServer::start().await;
    let mut answer = answered_task(Value::Null, json!([]));
    answer["due_date"] = json!("1766016000000");
    respond_to_change(
        &server,
        json!({"start_date": null, "due_date": 1_766_016_000_000_u64}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .set_dates("abc", None, Some(at_millis(1_766_016_000_000)))
        .await
        .expect("the start date clears");

    assert_eq!(task.start_date, None);
}

fn at_millis(millis: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
}

#[tokio::test]
async fn adds_an_assignee_by_their_numeric_id() {
    let server = MockServer::start().await;
    let answer = answered_task(Value::Null, json!([{"id": 812, "username": "Ada"}]));
    respond_to_change(
        &server,
        json!({"assignees": {"add": [812], "rem": []}}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .assign("abc", "812")
        .await
        .expect("the user is assigned");

    let assignees: Vec<&str> = task.assignees.iter().map(|user| user.id.as_str()).collect();
    assert_eq!(assignees, ["812"]);
}

#[tokio::test]
async fn removes_an_assignee_by_their_numeric_id() {
    let server = MockServer::start().await;
    let answer = answered_task(Value::Null, json!([]));
    respond_to_change(
        &server,
        json!({"assignees": {"add": [], "rem": [812]}}),
        ResponseTemplate::new(200).set_body_json(answer),
    )
    .await;

    let task = client_for(&server)
        .unassign("abc", "812")
        .await
        .expect("the user is unassigned");

    assert!(task.assignees.is_empty());
}

#[tokio::test]
async fn fails_with_the_message_clickup_refuses_a_change_with() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Assignee not found", "ECODE": "ITEM_015"}));
    respond_to_change(
        &server,
        json!({"assignees": {"add": [812], "rem": []}}),
        failure,
    )
    .await;

    let result = client_for(&server).assign("abc", "812").await;

    assert!(
        matches!(&result, Err(Error::Api { status: 400, message: Some(message), .. }) if message == "Assignee not found"),
        "{result:?}"
    );
}
