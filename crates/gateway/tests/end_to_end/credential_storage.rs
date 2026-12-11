//! How the Gateway keeps a Session in a store kept in a file: the credential encrypted with the
//! key of the configuration, and only a hash of the Session Token.

use sha2::{Digest, Sha256};
use wiremock::MockServer;

use crate::common::{
    ENCRYPTION_KEY, OTHER_ENCRYPTION_KEY, PERSONAL_API_TOKEN, StoreDirectory,
    accept_personal_api_token, client_for, config, john_doe, sign_in, start_gateway,
};

#[tokio::test]
async fn the_store_does_not_hold_the_personal_api_token_in_clear() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let gateway = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;

    sign_in(&gateway).await;

    let stored = directory.all_bytes();
    assert!(!contains(&stored, PERSONAL_API_TOKEN));
}

#[tokio::test]
async fn the_store_does_not_hold_the_session_token() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let gateway = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;

    let session_token = sign_in(&gateway).await;

    let stored = directory.all_bytes();
    assert!(!contains(&stored, &session_token));
}

#[tokio::test]
async fn a_gateway_with_the_same_store_and_key_serves_the_session() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let first = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let session_token = sign_in(&first).await;

    let second = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let user = client_for(&second, &session_token).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe()));
}

#[tokio::test]
async fn a_gateway_with_another_key_cannot_use_the_stored_credential() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let first = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let session_token = sign_in(&first).await;

    let second = start_gateway(config(&clickup, directory.store(), OTHER_ENCRYPTION_KEY)).await;
    let _ = client_for(&second, &session_token).authorized_user().await;

    let requests = clickup
        .received_requests()
        .await
        .map(|requests| requests.len());
    assert_eq!(requests, Some(1), "only the sign-in reached ClickUp");
}

#[tokio::test]
async fn a_session_signed_out_leaves_no_trace_in_the_store_file() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let gateway = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let session_token = sign_in(&gateway).await;
    // The store keys the Session by this hash, in the same row as its sealed credential.
    let token_hash = hex::encode(Sha256::digest(session_token.as_bytes()));
    assert!(contains(&directory.all_bytes(), &token_hash));

    client_for(&gateway, &session_token)
        .sign_out()
        .await
        .expect("the Gateway signs the Session out");

    assert!(!contains(&directory.all_bytes(), &token_hash));
}

/// Whether `text` appears anywhere in `bytes`.
fn contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}
