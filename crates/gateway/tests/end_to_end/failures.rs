//! ClickUp's failures on a forwarded route reach the client unchanged, so it reports the same
//! typed errors as when it talks to ClickUp directly.

use std::time::{Duration, UNIX_EPOCH};

use clickup::Error;
use serde_json::json;
use wiremock::{MockServer, ResponseTemplate};

use crate::common::{clickup_request, client_for, signed_in_gateway};

/// ClickUp answers `answer` to any request for the Workspaces.
async fn answer_workspaces_with(clickup: &MockServer, answer: ResponseTemplate) {
    clickup_request("GET", "/v2/team")
        .respond_with(answer)
        .mount(clickup)
        .await;
}

#[tokio::test]
async fn a_credential_clickup_no_longer_accepts_is_unauthorized() {
    let clickup = MockServer::start().await;
    let refusal = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));
    answer_workspaces_with(&clickup, refusal).await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let workspaces = client_for(&gateway, &session_token).workspaces().await;

    assert!(
        matches!(workspaces, Err(Error::Unauthorized)),
        "{workspaces:?}"
    );
}

#[tokio::test]
async fn clickup_s_rate_limit_is_reported_with_the_time_it_resets() {
    let clickup = MockServer::start().await;
    let limited = ResponseTemplate::new(429)
        .insert_header("X-RateLimit-Reset", "1765387200")
        .set_body_json(json!({"err": "Rate limit reached", "ECODE": "APP_002"}));
    answer_workspaces_with(&clickup, limited).await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let workspaces = client_for(&gateway, &session_token).workspaces().await;

    let expected_reset = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    assert!(
        matches!(workspaces, Err(Error::RateLimited { reset_at: Some(at) }) if at == expected_reset),
        "{workspaces:?}"
    );
}

#[tokio::test]
async fn a_refused_move_is_reported_with_clickup_s_status_message_and_code() {
    let clickup = MockServer::start().await;
    clickup_request("PUT", "/v2/task/abc")
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({"err": "Status does not exist", "ECODE": "ITEM_114"})),
        )
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let moved = client_for(&gateway, &session_token)
        .move_task("abc", "in progress")
        .await;

    assert!(
        matches!(
            &moved,
            Err(Error::Api { status: 400, message: Some(message), code: Some(code) })
                if message == "Status does not exist" && code == "ITEM_114"
        ),
        "{moved:?}"
    );
}
