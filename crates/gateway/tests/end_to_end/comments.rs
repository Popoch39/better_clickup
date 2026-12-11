//! The Comments of a Task, read through the Gateway.

use serde_json::json;
use wiremock::MockServer;
use wiremock::matchers::{query_param, query_param_is_missing};

use crate::common::{clickup_request, client_for, ok, signed_in_gateway};

/// A Comment as ClickUp sends it.
fn wire_comment(id: &str, text: &str, date_millis: u64) -> serde_json::Value {
    json!({
        "id": id,
        "comment_text": text,
        "user": {"id": 183, "username": "Maya Chen"},
        "date": date_millis.to_string(),
        "reply_count": "0",
    })
}

#[tokio::test]
async fn reads_the_comments_of_a_task_page_after_page() {
    let clickup = MockServer::start().await;
    let newest_page: Vec<serde_json::Value> = (1..=25)
        .rev()
        .map(|number| wire_comment(&format!("c{number}"), "Newer", 1_765_000_000_000 + number))
        .collect();
    clickup_request("GET", "/v2/task/abc/comment")
        .and(query_param_is_missing("start"))
        .respond_with(ok(json!({"comments": newest_page})))
        .mount(&clickup)
        .await;
    clickup_request("GET", "/v2/task/abc/comment")
        .and(query_param("start", "1765000000001"))
        .and(query_param("start_id", "c1"))
        .respond_with(ok(json!({"comments": [
            wire_comment("c0", "The oldest", 1_765_000_000_000),
        ]})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let comments = client_for(&gateway, &session_token)
        .task_comments("abc")
        .await;

    let oldest = comments
        .ok()
        .and_then(|comments| comments.into_iter().next())
        .map(|comment| comment.text);
    assert_eq!(oldest, Some("The oldest".to_owned()));
}

#[tokio::test]
async fn reads_the_newest_comments_of_a_task() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/task/abc/comment")
        .and(query_param_is_missing("start"))
        .respond_with(ok(json!({"comments": [
            wire_comment("c1", "The newest", 1_765_000_000_000),
        ]})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let comments = client_for(&gateway, &session_token)
        .newest_comments("abc")
        .await;

    assert_eq!(
        comments.ok().map(|comments| comments
            .into_iter()
            .map(|comment| comment.text)
            .collect::<Vec<_>>()),
        Some(vec!["The newest".to_owned()])
    );
}
