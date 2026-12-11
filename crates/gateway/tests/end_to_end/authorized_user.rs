//! Reading the Authorized User through the Gateway with a Session Token.

use clickup::{Client, Error};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{
    PERSONAL_API_TOKEN, accept_personal_api_token, client_for, john_doe, sign_in, start_gateway_for,
};

#[tokio::test]
async fn reads_the_authorized_user_through_the_gateway_with_a_session_token() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let user = client_for(&gateway, &session_token).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe()));
}

#[tokio::test]
async fn sends_clickup_the_personal_api_token_as_the_raw_authorization() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let _ = client_for(&gateway, &session_token).authorized_user().await;

    let requests = clickup.received_requests().await.unwrap_or_default();
    let forwarded = requests
        .last()
        .map(|request| request.headers.get("Authorization").cloned());
    assert_eq!(
        forwarded,
        Some(Some(PERSONAL_API_TOKEN.parse().expect("a header value")))
    );
}

#[tokio::test]
async fn returns_the_failure_clickup_answers_with() {
    let clickup = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 123, "username": "John Doe"}})),
        )
        .up_to_n_times(1)
        .mount(&clickup)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .respond_with(
            ResponseTemplate::new(500)
                .set_body_json(json!({"err": "Something broke", "ECODE": "APP_001"})),
        )
        .mount(&clickup)
        .await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;

    let user = client_for(&gateway, &session_token).authorized_user().await;

    assert!(matches!(
        user,
        Err(Error::Api { status: 500, message: Some(message), code: Some(code) })
            if message == "Something broke" && code == "APP_001"
    ));
}

#[tokio::test]
async fn an_unknown_session_token_is_unauthorized() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;

    let user = client_for(&gateway, "an-unknown-session-token")
        .authorized_user()
        .await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn an_unknown_session_token_reaches_nothing_at_clickup() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;

    let _ = client_for(&gateway, "an-unknown-session-token")
        .authorized_user()
        .await;

    assert_eq!(
        clickup
            .received_requests()
            .await
            .map(|requests| requests.len()),
        Some(0)
    );
}

#[tokio::test]
async fn a_client_built_with_the_personal_api_token_cannot_go_through_the_gateway() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;
    sign_in(&gateway).await;

    let client = Client::with_personal_api_token(PERSONAL_API_TOKEN, Some(&gateway))
        .expect("the client builds");
    let user = client.authorized_user().await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}
