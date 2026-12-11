//! Reading the stream of Change notices of a Workspace, served by a simulated Gateway.

mod common;

use clickup::{ChangeKind, ChangeNotice, ChangeNoticesError, Error};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

const WORKSPACE_ID: &str = "9001";

/// The Gateway answers the stream of [`WORKSPACE_ID`] with `response`.
async fn respond_to_stream_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/workspaces/{WORKSPACE_ID}/change-notices")))
        .and(header("Authorization", AUTHORIZATION))
        .and(header("Accept", "text/event-stream"))
        .respond_with(response)
        .mount(server)
        .await;
}

/// A stream whose body is `events` and then ends.
fn event_stream(events: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(events.to_owned(), "text/event-stream")
}

fn notice(kind: ChangeKind, task_id: &str) -> ChangeNotice {
    ChangeNotice {
        kind,
        task_id: task_id.to_owned(),
    }
}

#[tokio::test]
async fn reads_each_change_notice_of_the_stream() {
    let server = MockServer::start().await;
    respond_to_stream_request(
        &server,
        event_stream(concat!(
            "data: {\"kind\":\"task_moved\",\"task_id\":\"1vj38vv\"}\n\n",
            "data: {\"kind\":\"comment_posted\",\"task_id\":\"2kx49ww\"}\n\n",
        )),
    )
    .await;
    let mut notices = client_for(&server)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens");

    let received = [notices.next().await, notices.next().await];

    assert_eq!(
        received,
        [
            Some(notice(ChangeKind::TaskMoved, "1vj38vv")),
            Some(notice(ChangeKind::CommentPosted, "2kx49ww")),
        ]
    );
}

#[tokio::test]
async fn reads_every_kind_of_change() {
    let server = MockServer::start().await;
    let kinds = [
        "task_created",
        "task_changed",
        "task_deleted",
        "task_moved",
        "comment_posted",
        "comment_changed",
    ];
    let events: String = kinds
        .iter()
        .map(|kind| format!("data: {}\n\n", json!({"kind": kind, "task_id": "1vj38vv"})))
        .collect();
    respond_to_stream_request(&server, event_stream(&events)).await;
    let mut notices = client_for(&server)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens");

    let mut received = Vec::new();
    for _ in kinds {
        received.push(notices.next().await.map(|notice| notice.kind));
    }

    assert_eq!(
        received,
        [
            Some(ChangeKind::TaskCreated),
            Some(ChangeKind::TaskChanged),
            Some(ChangeKind::TaskDeleted),
            Some(ChangeKind::TaskMoved),
            Some(ChangeKind::CommentPosted),
            Some(ChangeKind::CommentChanged),
        ]
    );
}

#[tokio::test]
async fn skips_keep_alives() {
    let server = MockServer::start().await;
    respond_to_stream_request(
        &server,
        event_stream(":\n\n:\n\ndata: {\"kind\":\"task_changed\",\"task_id\":\"1vj38vv\"}\n\n"),
    )
    .await;
    let mut notices = client_for(&server)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens");

    let received = notices.next().await;

    assert_eq!(received, Some(notice(ChangeKind::TaskChanged, "1vj38vv")));
}

#[tokio::test]
async fn skips_an_event_it_does_not_understand() {
    let server = MockServer::start().await;
    respond_to_stream_request(
        &server,
        event_stream(concat!(
            "data: {\"kind\":\"list_renamed\",\"list_id\":\"162641062\"}\n\n",
            "data: {\"kind\":\"task_changed\",\"task_id\":\"1vj38vv\"}\n\n",
        )),
    )
    .await;
    let mut notices = client_for(&server)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens");

    let received = notices.next().await;

    assert_eq!(received, Some(notice(ChangeKind::TaskChanged, "1vj38vv")));
}

#[tokio::test]
async fn reports_a_dropped_stream_once_the_gateway_ends_it() {
    let server = MockServer::start().await;
    respond_to_stream_request(
        &server,
        event_stream("data: {\"kind\":\"task_changed\",\"task_id\":\"1vj38vv\"}\n\n"),
    )
    .await;
    let mut notices = client_for(&server)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens");
    let _ = notices.next().await;

    let after_the_end = notices.next().await;

    assert_eq!(after_the_end, None);
}

#[tokio::test]
async fn reports_that_push_is_unavailable_when_the_gateway_says_so() {
    let server = MockServer::start().await;
    respond_to_stream_request(
        &server,
        ResponseTemplate::new(503).set_body_json(json!({
            "err": "The Gateway cannot push Change notices: it has no public URL",
            "ECODE": "GATEWAY_PUSH_UNAVAILABLE",
        })),
    )
    .await;

    let notices = client_for(&server).change_notices(WORKSPACE_ID).await;

    assert!(matches!(notices, Err(ChangeNoticesError::PushUnavailable)));
}

#[tokio::test]
async fn another_unavailable_answer_is_an_api_error() {
    let server = MockServer::start().await;
    respond_to_stream_request(&server, ResponseTemplate::new(503)).await;

    let notices = client_for(&server).change_notices(WORKSPACE_ID).await;

    assert!(matches!(
        notices,
        Err(ChangeNoticesError::Request(Error::Api { status: 503, .. }))
    ));
}

#[tokio::test]
async fn an_unauthorized_answer_is_unauthorized() {
    let server = MockServer::start().await;
    respond_to_stream_request(&server, ResponseTemplate::new(401)).await;

    let notices = client_for(&server).change_notices(WORKSPACE_ID).await;

    assert!(matches!(
        notices,
        Err(ChangeNoticesError::Request(Error::Unauthorized))
    ));
}
