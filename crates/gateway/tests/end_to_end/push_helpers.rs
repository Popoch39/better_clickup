//! What the tests of push need: a Gateway with a public URL, a simulated ClickUp that accepts
//! webhooks, deliveries signed the way ClickUp signs them, and Change notices read through the
//! public client.

use std::time::Duration;

use clickup::{ChangeNotice, ChangeNotices};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{ENCRYPTION_KEY, client_for, config, start_gateway};
use gateway::StoreLocation;

/// The public URL the Gateway is configured with, where ClickUp would deliver.
pub const PUBLIC_URL: &str = "https://gateway.example";
/// The Workspace the streams are opened for.
pub const WORKSPACE_ID: &str = "9001";
/// The webhook ClickUp creates for John Doe.
pub const WEBHOOK_ID: &str = "4b67ac88-e506-4a29-9d42-26e504e3435e";
/// The secret ClickUp signs the deliveries of [`WEBHOOK_ID`] with.
pub const WEBHOOK_SECRET: &str = "O94IM25S7PXBPYTMNXLLET230SRP0S89COR7B1YOJ2ZIE8WQNK5UUKEF26W0Z5GA";

/// How long a test waits for a Change notice before deciding none comes.
const NOTICE_WAIT: Duration = Duration::from_secs(5);

/// Starts a Gateway with an in-memory store and [`PUBLIC_URL`], pointed at `clickup`.
pub async fn start_gateway_with_push(clickup: &MockServer) -> String {
    let mut config = config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY);
    config.public_url = Some(PUBLIC_URL.to_owned());
    start_gateway(config).await
}

/// ClickUp creates the webhook `webhook_id` with `secret` in [`WORKSPACE_ID`] for a request
/// carrying `credential` as the raw `Authorization` value.
pub async fn accept_webhook(
    clickup: &MockServer,
    credential: &str,
    webhook_id: &str,
    secret: &str,
) {
    Mock::given(method("POST"))
        .and(path(format!("/v2/team/{WORKSPACE_ID}/webhook")))
        .and(header("Authorization", credential))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": webhook_id,
            "webhook": {
                "id": webhook_id,
                "userid": 123,
                "team_id": WORKSPACE_ID,
                "endpoint": format!("{PUBLIC_URL}/webhooks/clickup"),
                "events": ["*"],
                "health": {"status": "active", "fail_count": 0},
                "secret": secret,
            }
        })))
        .mount(clickup)
        .await;
}

/// Opens the stream of Change notices of [`WORKSPACE_ID`] with `session_token`.
pub async fn open_change_notices(gateway: &str, session_token: &str) -> ChangeNotices {
    client_for(gateway, session_token)
        .change_notices(WORKSPACE_ID)
        .await
        .expect("the stream opens")
}

/// The next Change notice of `notices`, or `None` when none comes in a few seconds.
pub async fn next_notice(notices: &mut ChangeNotices) -> Option<ChangeNotice> {
    tokio::time::timeout(NOTICE_WAIT, notices.next())
        .await
        .ok()
        .flatten()
}

/// A delivery of the Task event `event` for `task_id` with one history item, as ClickUp sends
/// it for [`WEBHOOK_ID`].
pub fn task_event(event: &str, task_id: &str, history_item_id: &str) -> Value {
    json!({
        "event": event,
        "task_id": task_id,
        "webhook_id": WEBHOOK_ID,
        "history_items": [{
            "id": history_item_id,
            "type": 1,
            "date": "1642734631523",
            "field": "status",
            "parent_id": "162641062",
            "data": {},
            "source": null,
            "user": {"id": 123, "username": "John Doe"},
        }],
    })
}

/// Posts `delivery` to the webhook route of `gateway`, signed with `secret` as ClickUp signs:
/// the hexadecimal HMAC-SHA256 of the body in `X-Signature`. Returns the status of the answer.
pub async fn deliver(gateway: &str, delivery: &Value, secret: &str) -> reqwest::StatusCode {
    let body = serde_json::to_vec(delivery).expect("a delivery serializes");
    let signature = sign(&body, secret);
    reqwest::Client::new()
        .post(format!("{gateway}/webhooks/clickup"))
        .header("Content-Type", "application/json")
        .header("X-Signature", signature)
        .body(body)
        .send()
        .await
        .expect("the Gateway answers")
        .status()
}

/// The signature ClickUp sends with `body` for a webhook of `secret`.
pub fn sign(body: &[u8], secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length works");
    mac.update(body);
    hex::encode(mac.finalize().into_bytes())
}
