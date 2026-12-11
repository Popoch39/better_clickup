//! The Tasks of a Workspace, a page at a time, and those updated since an instant, through the
//! Gateway: the walk and the delta of the Task index.

use std::time::{Duration, UNIX_EPOCH};

use serde_json::json;
use wiremock::MockServer;
use wiremock::matchers::query_param;

use crate::common::{clickup_request, client_for, ok, signed_in_gateway};

/// A Task of the Workspace as ClickUp sends it, in the List 900 of the Space 790.
fn wire_task(id: &str) -> serde_json::Value {
    json!({
        "id": id,
        "name": format!("Task {id}"),
        "status": {"status": "to do", "color": "#87909e", "type": "open", "orderindex": 0},
        "date_updated": "1765411200000",
        "archived": false,
        "parent": null,
        "list": {"id": "900", "name": "Sprint 14", "access": true},
        "space": {"id": "790"},
    })
}

#[tokio::test]
async fn reads_a_page_of_the_tasks_of_a_workspace() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/team/9001/task")
        .and(query_param("page", "2"))
        .and(query_param("order_by", "updated"))
        .and(query_param("reverse", "false"))
        .respond_with(ok(json!({"tasks": [wire_task("abc")], "last_page": true})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let page = client_for(&gateway, &session_token)
        .workspace_tasks("9001", 2)
        .await;

    let read = page.ok().map(|page| {
        page.tasks
            .into_iter()
            .map(|task| task.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(read, Some(vec!["abc".to_owned()]));
}

#[tokio::test]
async fn reads_the_tasks_of_a_workspace_updated_since_an_instant() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/team/9001/task")
        .and(query_param("page", "0"))
        .and(query_param("order_by", "updated"))
        .and(query_param("date_updated_gt", "1765000000000"))
        .and(query_param("include_closed", "true"))
        .respond_with(ok(json!({"tasks": [wire_task("abc")], "last_page": true})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let since = UNIX_EPOCH + Duration::from_millis(1_765_000_000_000);
    let page = client_for(&gateway, &session_token)
        .workspace_tasks_updated_since("9001", since, 0)
        .await;

    let read = page.ok().map(|page| {
        page.tasks
            .into_iter()
            .map(|task| task.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(read, Some(vec!["abc".to_owned()]));
}
