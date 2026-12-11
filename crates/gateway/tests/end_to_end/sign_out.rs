//! Signing out of the Gateway: the Session ends at once and its ClickUp credential is deleted.

use clickup::Error;
use wiremock::MockServer;

use crate::common::{
    ENCRYPTION_KEY, StoreDirectory, accept_personal_api_token, client_for, config, sign_in,
    start_gateway, start_gateway_for,
};

#[tokio::test]
async fn a_signed_out_session_token_is_unauthorized() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;
    let client = client_for(&gateway, &session_token);

    client
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");
    let user = client.authorized_user().await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn a_signed_out_session_token_reaches_nothing_at_clickup() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;
    let session_token = sign_in(&gateway).await;
    let client = client_for(&gateway, &session_token);

    client
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");
    let _ = client.authorized_user().await;

    let requests = clickup
        .received_requests()
        .await
        .map(|requests| requests.len());
    assert_eq!(requests, Some(1), "only the sign-in reached ClickUp");
}

#[tokio::test]
async fn signing_out_deletes_the_session_from_the_store() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let first = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let session_token = sign_in(&first).await;
    client_for(&first, &session_token)
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");

    let second = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let user = client_for(&second, &session_token).authorized_user().await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn signing_out_with_an_unknown_session_token_is_unauthorized() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway_for(&clickup).await;

    let signed_out = client_for(&gateway, "an-unknown-session-token")
        .sign_out()
        .await;

    assert!(matches!(signed_out, Err(Error::Unauthorized)));
}
