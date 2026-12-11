//! What a webhook delivery from ClickUp becomes: a Change notice on the streams of its user, once
//! its signature checks out, and only once per change.

use clickup::{ChangeKind, ChangeNotice};
use reqwest::StatusCode;
use serde_json::json;
use wiremock::MockServer;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, ResponseTemplate};

use crate::common::{PERSONAL_API_TOKEN, accept_personal_api_token, sign_in};
use crate::push_helpers::{
    WEBHOOK_ID, WEBHOOK_SECRET, accept_webhook, deliver, next_notice, open_change_notices,
    start_gateway_with_push, task_event,
};

/// Jane Roe, a second user of the Gateway, with her own Personal API Token and webhook.
const JANE_PERSONAL_API_TOKEN: &str = "pk_45678_JANEPERSONALTOKEN";
const JANE_WEBHOOK_ID: &str = "9c2d17e0-58a4-4f0e-a51b-7e0e3c2f9b11";
const JANE_WEBHOOK_SECRET: &str =
    "JANE5S7PXBPYTMNXLLET230SRP0S89COR7B1YOJ2ZIE8WQNK5UUKEF26W0Z5GAO94IM2";

/// A Gateway with a public URL where John Doe is signed in, and his webhook ready at ClickUp.
async fn gateway_with_john_signed_in(clickup: &MockServer) -> (String, String) {
    accept_personal_api_token(clickup).await;
    accept_webhook(clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(clickup).await;
    let session_token = sign_in(&gateway).await;
    (gateway, session_token)
}

fn notice(kind: ChangeKind, task_id: &str) -> ChangeNotice {
    ChangeNotice {
        kind,
        task_id: task_id.to_owned(),
    }
}

#[tokio::test]
async fn a_signed_delivery_reaches_the_stream_as_a_change_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(
        next_notice(&mut notices).await,
        Some(notice(ChangeKind::TaskChanged, "1vj38vv"))
    );
}

#[tokio::test]
async fn a_signed_delivery_is_acknowledged() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    let status = deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_delivery_signed_with_another_secret_is_refused() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    let status = deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        "another secret",
    )
    .await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_delivery_signed_with_another_secret_produces_no_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("taskUpdated", "forged", "100"),
        "another secret",
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "101"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(
        next_notice(&mut notices).await,
        Some(notice(ChangeKind::TaskChanged, "1vj38vv"))
    );
}

#[tokio::test]
async fn a_delivery_without_a_signature_is_refused() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    let status = reqwest::Client::new()
        .post(format!("{gateway}/webhooks/clickup"))
        .header("Content-Type", "application/json")
        .body(task_event("taskUpdated", "1vj38vv", "100").to_string())
        .send()
        .await
        .map(|answer| answer.status());

    assert_eq!(status.ok(), Some(StatusCode::FORBIDDEN));
}

#[tokio::test]
async fn a_delivery_for_a_webhook_the_gateway_does_not_know_is_refused() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let _notices = open_change_notices(&gateway, &session_token).await;
    let mut delivery = task_event("taskUpdated", "1vj38vv", "100");
    delivery["webhook_id"] = "an-unknown-webhook".into();

    let status = deliver(&gateway, &delivery, WEBHOOK_SECRET).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_repeated_delivery_produces_one_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "2kx49ww", "101"),
        WEBHOOK_SECRET,
    )
    .await;

    let received = [
        next_notice(&mut notices).await,
        next_notice(&mut notices).await,
    ];
    assert_eq!(
        received,
        [
            Some(notice(ChangeKind::TaskChanged, "1vj38vv")),
            Some(notice(ChangeKind::TaskChanged, "2kx49ww")),
        ]
    );
}

#[tokio::test]
async fn the_task_updated_sent_alongside_a_more_specific_event_produces_no_second_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("taskMoved", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "2kx49ww", "101"),
        WEBHOOK_SECRET,
    )
    .await;

    let received = [
        next_notice(&mut notices).await,
        next_notice(&mut notices).await,
    ];
    assert_eq!(
        received,
        [
            Some(notice(ChangeKind::TaskMoved, "1vj38vv")),
            Some(notice(ChangeKind::TaskChanged, "2kx49ww")),
        ]
    );
}

#[tokio::test]
async fn an_edited_comment_is_told_even_when_clickup_reuses_the_history_item_of_its_posting() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("taskCommentPosted", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskCommentUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    let received = [
        next_notice(&mut notices).await,
        next_notice(&mut notices).await,
    ];
    assert_eq!(
        received,
        [
            Some(notice(ChangeKind::CommentPosted, "1vj38vv")),
            Some(notice(ChangeKind::CommentChanged, "1vj38vv")),
        ]
    );
}

#[tokio::test]
async fn a_repeated_deletion_produces_one_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;
    let deletion = json!({"event": "taskDeleted", "task_id": "1vj38vv", "webhook_id": WEBHOOK_ID});

    deliver(&gateway, &deletion, WEBHOOK_SECRET).await;
    deliver(&gateway, &deletion, WEBHOOK_SECRET).await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "2kx49ww", "101"),
        WEBHOOK_SECRET,
    )
    .await;

    let received = [
        next_notice(&mut notices).await,
        next_notice(&mut notices).await,
    ];
    assert_eq!(
        received,
        [
            Some(notice(ChangeKind::TaskDeleted, "1vj38vv")),
            Some(notice(ChangeKind::TaskChanged, "2kx49ww")),
        ]
    );
}

#[tokio::test]
async fn each_event_of_tasks_and_comments_is_told_as_its_kind_of_change() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;
    let events = [
        ("taskCreated", "101"),
        ("taskUpdated", "102"),
        ("taskMoved", "103"),
        ("taskCommentPosted", "104"),
        ("taskCommentUpdated", "105"),
    ];

    for (event, history_item_id) in events {
        deliver(
            &gateway,
            &task_event(event, "1vj38vv", history_item_id),
            WEBHOOK_SECRET,
        )
        .await;
    }
    let deletion = json!({"event": "taskDeleted", "task_id": "1vj38vv", "webhook_id": WEBHOOK_ID});
    deliver(&gateway, &deletion, WEBHOOK_SECRET).await;

    let mut kinds = Vec::new();
    for _ in 0..6 {
        kinds.push(next_notice(&mut notices).await.map(|notice| notice.kind));
    }
    assert_eq!(
        kinds,
        [
            Some(ChangeKind::TaskCreated),
            Some(ChangeKind::TaskChanged),
            Some(ChangeKind::TaskMoved),
            Some(ChangeKind::CommentPosted),
            Some(ChangeKind::CommentChanged),
            Some(ChangeKind::TaskDeleted),
        ]
    );
}

#[tokio::test]
async fn an_event_that_is_not_about_tasks_or_comments_produces_no_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    deliver(
        &gateway,
        &task_event("spaceUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "2kx49ww", "101"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(
        next_notice(&mut notices).await,
        Some(notice(ChangeKind::TaskChanged, "2kx49ww"))
    );
}

#[tokio::test]
async fn a_notice_reaches_only_the_streams_of_the_user_whose_webhook_received_it() {
    let clickup = MockServer::start().await;
    let (gateway, john_session) = gateway_with_john_signed_in(&clickup).await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", JANE_PERSONAL_API_TOKEN))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 456, "username": "Jane Roe"}})),
        )
        .mount(&clickup)
        .await;
    accept_webhook(
        &clickup,
        JANE_PERSONAL_API_TOKEN,
        JANE_WEBHOOK_ID,
        JANE_WEBHOOK_SECRET,
    )
    .await;
    let jane_session = clickup::sign_in_with_personal_api_token(&gateway, JANE_PERSONAL_API_TOKEN)
        .await
        .expect("the Gateway accepts Jane's token");
    let _john_notices = open_change_notices(&gateway, &john_session).await;
    let mut jane_notices = open_change_notices(&gateway, &jane_session).await;

    deliver(
        &gateway,
        &task_event("taskUpdated", "johns-task", "100"),
        WEBHOOK_SECRET,
    )
    .await;
    let mut janes_delivery = task_event("taskUpdated", "janes-task", "101");
    janes_delivery["webhook_id"] = JANE_WEBHOOK_ID.into();
    deliver(&gateway, &janes_delivery, JANE_WEBHOOK_SECRET).await;

    assert_eq!(
        next_notice(&mut jane_notices).await,
        Some(notice(ChangeKind::TaskChanged, "janes-task"))
    );
}

#[tokio::test]
async fn every_stream_of_the_user_receives_the_notice() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    let other_session = sign_in(&gateway).await;
    let _first = open_change_notices(&gateway, &session_token).await;
    let mut second = open_change_notices(&gateway, &other_session).await;

    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(
        next_notice(&mut second).await,
        Some(notice(ChangeKind::TaskChanged, "1vj38vv"))
    );
}
