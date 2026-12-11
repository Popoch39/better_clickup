//! The life of a user's webhook: kept while it serves someone, deleted at ClickUp once it no longer
//! does, and healed when a stream opens.

use std::time::Duration;

use tokio::time::{Instant, sleep};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use clickup::{ChangeKind, ChangeNotice, ChangeNotices};
use serde_json::{Value, json};

use gateway::{Config, StoreLocation};

use crate::common::{
    ENCRYPTION_KEY, PERSONAL_API_TOKEN, accept_personal_api_token, client_for, config, sign_in,
    start_gateway,
};
use crate::push_helpers::{
    PUBLIC_URL, WEBHOOK_ID, WEBHOOK_SECRET, WORKSPACE_ID, accept_webhook, deliver, list_webhooks,
    listed_webhook, next_notice, open_change_notices, start_gateway_with_push, task_event,
};

/// How long a test waits for ClickUp to receive a deletion before deciding none comes.
const DELETION_WAIT: Duration = Duration::from_secs(5);
/// An interval between purges short enough for a test to see several.
const FREQUENT_PURGE: Duration = Duration::from_millis(100);
/// A delay without a stream after which a webhook is deleted, short enough to wait out.
const SHORT_IDLE_DELAY: Duration = Duration::from_millis(300);

/// A Gateway configuration with a public URL and an in-memory store, pointed at `clickup`.
fn config_with_push(clickup: &MockServer) -> Config {
    Config {
        public_url: Some(PUBLIC_URL.to_owned()),
        ..config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY)
    }
}

/// A Gateway with a public URL, pointed at `clickup`, that deletes a webhook once no stream has
/// been open for [`SHORT_IDLE_DELAY`]. Its frequent keep-alives make it notice soon that a client
/// left.
async fn start_gateway_with_short_idle_delay(clickup: &MockServer) -> String {
    start_gateway(Config {
        webhook_idle_delay: SHORT_IDLE_DELAY,
        keep_alive_interval: Duration::from_millis(50),
        ..config_with_push(clickup)
    })
    .await
}

/// The webhook ClickUp creates for John Doe when his first one is gone.
const NEW_WEBHOOK_ID: &str = "7d1f0c3a-2b8e-4f6d-9a51-3c2e8b7f6a40";
const NEW_WEBHOOK_SECRET: &str =
    "NEWM25S7PXBPYTMNXLLET230SRP0S89COR7B1YOJ2ZIE8WQNK5UUKEF26W0Z5GAO94I";

/// ClickUp creates the webhook `webhook_id` with `secret` once, before any other.
async fn accept_webhook_once(clickup: &MockServer, webhook_id: &str, secret: &str) {
    Mock::given(method("POST"))
        .and(path(format!("/v2/team/{WORKSPACE_ID}/webhook")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": webhook_id,
            "webhook": {"id": webhook_id, "secret": secret},
        })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(clickup)
        .await;
}

/// ClickUp updates the webhook `webhook_id`.
async fn accept_webhook_update(clickup: &MockServer, webhook_id: &str) {
    Mock::given(method("PUT"))
        .and(path(format!("/v2/webhook/{webhook_id}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": webhook_id})))
        .mount(clickup)
        .await;
}

/// The bodies of the updates of `webhook_id` ClickUp received.
async fn webhook_updates(clickup: &MockServer, webhook_id: &str) -> Vec<Value> {
    let webhook_path = format!("/v2/webhook/{webhook_id}");
    clickup
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|request| request.method.as_str() == "PUT" && request.url.path() == webhook_path)
        .map(|request| serde_json::from_slice(&request.body).expect("a JSON body"))
        .collect()
}

/// How many webhooks ClickUp was asked to create.
async fn webhook_creations(clickup: &MockServer) -> usize {
    clickup
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|request| {
            request.method.as_str() == "POST" && request.url.path().ends_with("/webhook")
        })
        .count()
}

/// ClickUp fails to delete the webhook `webhook_id` once, with a failure that may pass.
async fn fail_webhook_deletion_once(clickup: &MockServer, webhook_id: &str) {
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/webhook/{webhook_id}")))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(clickup)
        .await;
}

/// ClickUp deletes the webhook `webhook_id`.
async fn accept_webhook_deletion(clickup: &MockServer, webhook_id: &str) {
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/webhook/{webhook_id}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(clickup)
        .await;
}

/// How many deletions of `webhook_id` ClickUp received.
async fn deletions(clickup: &MockServer, webhook_id: &str) -> usize {
    let webhook_path = format!("/v2/webhook/{webhook_id}");
    clickup
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|request| request.method.as_str() == "DELETE" && request.url.path() == webhook_path)
        .count()
}

/// Whether ClickUp receives at least `count` deletions of `webhook_id` within a few seconds.
async fn receives_deletions(clickup: &MockServer, webhook_id: &str, count: usize) -> bool {
    let deadline = Instant::now() + DELETION_WAIT;
    while Instant::now() < deadline {
        if deletions(clickup, webhook_id).await >= count {
            return true;
        }
        sleep(Duration::from_millis(20)).await;
    }
    false
}

/// Whether `notices` ends within a few seconds, so that its client would open it again.
async fn ends(notices: &mut ChangeNotices) -> bool {
    matches!(
        tokio::time::timeout(DELETION_WAIT, notices.next()).await,
        Ok(None)
    )
}

/// A Gateway with a public URL where John Doe is signed in, and his webhook ready at ClickUp.
async fn gateway_with_john_signed_in(clickup: &MockServer) -> (String, String) {
    accept_personal_api_token(clickup).await;
    accept_webhook(clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway_with_push(clickup).await;
    let session_token = sign_in(&gateway).await;
    (gateway, session_token)
}

#[tokio::test]
async fn a_webhook_without_a_stream_for_the_idle_delay_is_deleted_at_clickup() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let gateway = start_gateway_with_short_idle_delay(&clickup).await;
    let session_token = sign_in(&gateway).await;

    drop(open_change_notices(&gateway, &session_token).await);

    assert!(receives_deletions(&clickup, WEBHOOK_ID, 1).await);
}

#[tokio::test]
async fn reopening_a_stream_inside_the_idle_delay_keeps_the_webhook() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let gateway = start_gateway_with_short_idle_delay(&clickup).await;
    let session_token = sign_in(&gateway).await;
    drop(open_change_notices(&gateway, &session_token).await);

    let _notices = open_change_notices(&gateway, &session_token).await;
    sleep(SHORT_IDLE_DELAY * 4).await;

    assert_eq!(deletions(&clickup, WEBHOOK_ID).await, 0);
}

#[tokio::test]
async fn opening_a_stream_after_an_idle_deletion_creates_a_new_webhook() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let gateway = start_gateway_with_short_idle_delay(&clickup).await;
    let session_token = sign_in(&gateway).await;
    drop(open_change_notices(&gateway, &session_token).await);
    assert!(receives_deletions(&clickup, WEBHOOK_ID, 1).await);

    let _notices = open_change_notices(&gateway, &session_token).await;

    assert_eq!(webhook_creations(&clickup).await, 2);
}

#[tokio::test]
async fn opening_a_stream_reactivates_a_suspended_webhook() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    accept_webhook_update(&clickup, WEBHOOK_ID).await;
    drop(open_change_notices(&gateway, &session_token).await);
    list_webhooks(&clickup, json!([listed_webhook(WEBHOOK_ID, "suspended")])).await;

    let _notices = open_change_notices(&gateway, &session_token).await;

    let statuses: Vec<Value> = webhook_updates(&clickup, WEBHOOK_ID)
        .await
        .into_iter()
        .map(|body| body["status"].clone())
        .collect();
    assert_eq!(statuses, [json!("active")]);
}

#[tokio::test]
async fn opening_a_stream_keeps_an_active_webhook_as_it_is() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    accept_webhook_update(&clickup, WEBHOOK_ID).await;
    drop(open_change_notices(&gateway, &session_token).await);

    let _notices = open_change_notices(&gateway, &session_token).await;

    assert_eq!(webhook_updates(&clickup, WEBHOOK_ID).await.len(), 0);
}

#[tokio::test]
async fn opening_a_stream_creates_a_new_webhook_when_clickup_no_longer_knows_it() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    drop(open_change_notices(&gateway, &session_token).await);
    list_webhooks(&clickup, json!([])).await;

    let _notices = open_change_notices(&gateway, &session_token).await;

    assert_eq!(webhook_creations(&clickup).await, 2);
}

#[tokio::test]
async fn the_deliveries_of_a_webhook_created_again_reach_the_stream() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook_once(&clickup, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook(
        &clickup,
        PERSONAL_API_TOKEN,
        NEW_WEBHOOK_ID,
        NEW_WEBHOOK_SECRET,
    )
    .await;
    let gateway = start_gateway_with_push(&clickup).await;
    let session_token = sign_in(&gateway).await;
    drop(open_change_notices(&gateway, &session_token).await);
    list_webhooks(&clickup, json!([])).await;
    let mut notices = open_change_notices(&gateway, &session_token).await;

    let mut delivery = task_event("taskUpdated", "1vj38vv", "100");
    delivery["webhook_id"] = json!(NEW_WEBHOOK_ID);
    deliver(&gateway, &delivery, NEW_WEBHOOK_SECRET).await;

    assert_eq!(
        next_notice(&mut notices).await,
        Some(ChangeNotice {
            kind: ChangeKind::TaskChanged,
            task_id: "1vj38vv".to_owned(),
        })
    );
}

#[tokio::test]
async fn signing_out_deletes_the_webhook_at_clickup() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    client_for(&gateway, &session_token)
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");

    assert!(receives_deletions(&clickup, WEBHOOK_ID, 1).await);
}

#[tokio::test]
async fn signing_out_succeeds_when_clickup_fails_to_delete_the_webhook() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    fail_webhook_deletion_once(&clickup, WEBHOOK_ID).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    let signed_out = client_for(&gateway, &session_token).sign_out().await;

    assert!(signed_out.is_ok());
}

#[tokio::test]
async fn the_purge_retries_a_deletion_that_failed_at_sign_out() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    fail_webhook_deletion_once(&clickup, WEBHOOK_ID).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let gateway = start_gateway(Config {
        session_purge_interval: FREQUENT_PURGE,
        ..config_with_push(&clickup)
    })
    .await;
    let session_token = sign_in(&gateway).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    client_for(&gateway, &session_token)
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");

    assert!(receives_deletions(&clickup, WEBHOOK_ID, 2).await);
}

#[tokio::test]
async fn the_purge_of_an_expired_session_deletes_its_webhook_at_clickup() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let gateway = start_gateway(Config {
        session_lifetime: Duration::from_secs(1),
        session_purge_interval: FREQUENT_PURGE,
        ..config_with_push(&clickup)
    })
    .await;
    let session_token = sign_in(&gateway).await;

    let _notices = open_change_notices(&gateway, &session_token).await;

    assert!(receives_deletions(&clickup, WEBHOOK_ID, 1).await);
}

#[tokio::test]
async fn signing_out_keeps_the_webhook_and_the_streams_of_the_user_in_other_sessions() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let other_session_token = sign_in(&gateway).await;
    let mut notices = open_change_notices(&gateway, &other_session_token).await;

    client_for(&gateway, &session_token)
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");
    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    assert_eq!(
        next_notice(&mut notices).await,
        Some(ChangeNotice {
            kind: ChangeKind::TaskChanged,
            task_id: "1vj38vv".to_owned(),
        })
    );
}

#[tokio::test]
async fn signing_out_of_the_last_session_of_the_user_deletes_the_webhook_at_clickup() {
    let clickup = MockServer::start().await;
    let (gateway, session_token) = gateway_with_john_signed_in(&clickup).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let other_session_token = sign_in(&gateway).await;
    let mut notices = open_change_notices(&gateway, &other_session_token).await;

    for session_token in [session_token, other_session_token] {
        client_for(&gateway, &session_token)
            .sign_out()
            .await
            .expect("the Gateway signs the Session out");
    }

    assert!(receives_deletions(&clickup, WEBHOOK_ID, 1).await);
    assert!(ends(&mut notices).await);
}

#[tokio::test]
async fn the_purge_of_an_expired_session_keeps_the_webhook_of_the_user_signed_in_elsewhere() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    accept_webhook(&clickup, PERSONAL_API_TOKEN, WEBHOOK_ID, WEBHOOK_SECRET).await;
    accept_webhook_deletion(&clickup, WEBHOOK_ID).await;
    let lifetime = Duration::from_secs(2);
    let gateway = start_gateway(Config {
        session_lifetime: lifetime,
        session_purge_interval: FREQUENT_PURGE,
        ..config_with_push(&clickup)
    })
    .await;
    sign_in(&gateway).await;
    sleep(lifetime / 2).await;
    let later_session_token = sign_in(&gateway).await;
    let mut notices = open_change_notices(&gateway, &later_session_token).await;

    // The first Session has expired and been purged; the later one is still live.
    sleep(lifetime / 2 + Duration::from_millis(400)).await;
    deliver(
        &gateway,
        &task_event("taskUpdated", "1vj38vv", "100"),
        WEBHOOK_SECRET,
    )
    .await;

    assert!(next_notice(&mut notices).await.is_some());
    assert_eq!(deletions(&clickup, WEBHOOK_ID).await, 0);
}
