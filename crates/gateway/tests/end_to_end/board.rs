//! The board of a List, one Task, and moving a Task, through the Gateway.

use std::time::{Duration, UNIX_EPOCH};

use serde_json::json;
use wiremock::MockServer;
use wiremock::matchers::{body_json, header, query_param};

use crate::common::{clickup_request, client_for, gateway_request, ok, signed_in_gateway};

/// A Task as ClickUp sends it, at the Status "to do".
fn wire_task(id: &str, name: &str) -> serde_json::Value {
    json!({
        "id": id,
        "name": name,
        "status": {"status": "to do", "color": "#868b94", "type": "open", "orderindex": 0},
        "orderindex": "1.00000",
    })
}

#[tokio::test]
async fn reads_the_statuses_and_the_tasks_of_a_list() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/list/900")
        .respond_with(ok(json!({"id": "900", "statuses": [
            {"status": "to do", "color": "#868b94", "orderindex": 0, "type": "open"},
        ]})))
        .mount(&clickup)
        .await;
    clickup_request("GET", "/v2/list/900/task")
        .and(query_param("archived", "false"))
        .and(query_param("include_closed", "true"))
        .and(query_param("subtasks", "true"))
        .and(query_param("page", "0"))
        .respond_with(ok(json!({
            "tasks": [wire_task("abc", "Write the release notes")],
            "last_page": true,
        })))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let board = client_for(&gateway, &session_token)
        .board_content("900")
        .await;

    let shown = board.ok().map(|board| {
        let statuses: Vec<String> = board
            .statuses
            .into_iter()
            .map(|status| status.name)
            .collect();
        let tasks: Vec<String> = board.tasks.into_iter().map(|task| task.name).collect();
        (statuses, tasks)
    });
    assert_eq!(
        shown,
        Some((
            vec!["to do".to_owned()],
            vec!["Write the release notes".to_owned()]
        ))
    );
}

#[tokio::test]
async fn moves_a_task_with_the_status_the_client_sends() {
    let clickup = MockServer::start().await;
    clickup_request("PUT", "/v2/task/abc")
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({"status": "in progress"})))
        .respond_with(ok(json!({
            "id": "abc",
            "name": "Write the release notes",
            "status": {"status": "in progress", "color": "#3b5bdb", "type": "custom", "orderindex": 1},
            "orderindex": "1.00000",
        })))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let task = client_for(&gateway, &session_token)
        .move_task("abc", "in progress")
        .await;

    assert_eq!(
        task.ok().map(|task| task.status),
        Some("in progress".to_owned())
    );
}

#[tokio::test]
async fn reads_one_task_as_clickup_answers_it() {
    let clickup = MockServer::start().await;
    let task = wire_task("abc", "Write the release notes");
    clickup_request("GET", "/v2/task/abc")
        .respond_with(ok(task.clone()))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let answer = gateway_request(
        &gateway,
        reqwest::Method::GET,
        "/v2/task/abc",
        &session_token,
    )
    .await;

    let body = answer.bytes().await.expect("the body arrives");
    let read: serde_json::Value = serde_json::from_slice(&body).expect("the body is JSON");
    assert_eq!(read, task);
}

#[tokio::test]
async fn reads_the_tasks_of_a_list_updated_since_an_instant() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/list/900/task")
        .and(query_param("date_updated_gt", "1765000000000"))
        .and(query_param("page", "0"))
        .respond_with(ok(json!({
            "tasks": [wire_task("abc", "Write the release notes")],
            "last_page": true,
        })))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let since = UNIX_EPOCH + Duration::from_millis(1_765_000_000_000);
    let tasks = client_for(&gateway, &session_token)
        .updated_tasks("900", since)
        .await;

    assert_eq!(
        tasks
            .ok()
            .map(|tasks| tasks.into_iter().map(|task| task.id).collect::<Vec<_>>()),
        Some(vec!["abc".to_owned()])
    );
}
