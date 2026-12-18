//! The Tasks of a List updated since a given time, driven through the public client against a
//! simulated ClickUp.

mod common;

use std::time::{Duration, SystemTime};

use clickup::{Error, SubtaskProgress, Task};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

/// The instant the tests ask for the Tasks updated after.
const SINCE_MILLIS: u64 = 1_765_411_200_000;

fn since() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(SINCE_MILLIS)
}

/// Answers only the documented request: page `page` of the Tasks of List 900 updated after
/// [`SINCE_MILLIS`], archived ones left out, closed ones and Subtasks included.
async fn respond_to_updated_tasks_request(
    server: &MockServer,
    page: u32,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path("/v2/list/900/task"))
        .and(query_param("archived", "false"))
        .and(query_param("include_closed", "true"))
        .and(query_param("subtasks", "true"))
        .and(query_param("date_updated_gt", SINCE_MILLIS.to_string()))
        .and(query_param("page", page.to_string()))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// A Task as ClickUp sends it, the Subtask of `parent` when there is one.
fn wire_task(id: &str, status: &str, orderindex: u32, parent: Option<&str>) -> serde_json::Value {
    json!({
        "id": id,
        "name": format!("Task {id}"),
        "status": {"status": status, "color": "#87909e", "type": "custom", "orderindex": 0},
        "orderindex": orderindex,
        "parent": parent,
    })
}

/// A Task with nothing but its place.
fn task(id: &str, status: &str, order_index: f64) -> Task {
    Task {
        id: id.to_owned(),
        custom_id: None,
        name: format!("Task {id}"),
        status: status.to_owned(),
        order_index,
        priority: None,
        start_date: None,
        due_date: None,
        assignees: Vec::new(),
        tags: Vec::new(),
        time_estimate: None,
        time_spent: None,
        points: None,
        space_id: None,
        custom_fields: Vec::new(),
        subtasks: SubtaskProgress::default(),
        subtask_list: Vec::new(),
        checklists: Vec::new(),
        description: None,
        markdown_description: None,
        updated_at: None,
        created_at: None,
        creator: None,
        closed_at: None,
        done_at: None,
    }
}

#[tokio::test]
async fn returns_the_tasks_updated_since_page_after_page_without_their_subtasks() {
    let server = MockServer::start().await;
    let first = json!({"tasks": [
        wire_task("a", "to do", 2, None),
        wire_task("s", "done", 1, Some("a")),
    ], "last_page": false});
    let last = json!({"tasks": [wire_task("b", "done", 1, None)], "last_page": true});
    respond_to_updated_tasks_request(&server, 0, ok(first)).await;
    respond_to_updated_tasks_request(&server, 1, ok(last)).await;

    let tasks = client_for(&server).updated_tasks("900", since()).await;

    let expected = vec![task("a", "to do", 2.), task("b", "done", 1.)];
    assert_eq!(tasks.ok(), Some(expected));
}

#[tokio::test]
async fn returns_no_task_when_nothing_changed() {
    let server = MockServer::start().await;
    respond_to_updated_tasks_request(&server, 0, ok(json!({"tasks": [], "last_page": true}))).await;

    let tasks = client_for(&server).updated_tasks("900", since()).await;

    assert_eq!(tasks.ok(), Some(Vec::new()));
}

#[tokio::test]
async fn fails_as_rate_limited_with_the_reset_time() {
    let server = MockServer::start().await;
    let failure = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765411260");
    respond_to_updated_tasks_request(&server, 0, failure).await;

    let result = client_for(&server).updated_tasks("900", since()).await;

    let expected_reset = SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_411_260);
    assert!(
        matches!(result, Err(Error::RateLimited { reset_at: Some(at) }) if at == expected_reset),
        "{result:?}"
    );
}
