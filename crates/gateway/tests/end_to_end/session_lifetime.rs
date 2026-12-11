//! How long a Session lasts: it ends by itself once unused for the configured lifetime, and each
//! authenticated request pushes that end back.

use std::time::Duration;

use clickup::Error;
use gateway::Config;
use tokio::time::sleep;
use wiremock::MockServer;

use crate::common::{
    ENCRYPTION_KEY, StoreDirectory, accept_personal_api_token, client_for, config, john_doe,
    sign_in, start_gateway, start_gateway_with_session_lifetime,
};

/// The lifetime of a Session in these tests, short enough to wait it out.
const SESSION_LIFETIME: Duration = Duration::from_secs(1);

#[tokio::test]
async fn a_session_token_unused_for_the_lifetime_is_unauthorized() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_with_session_lifetime(&clickup, SESSION_LIFETIME).await;
    let session_token = sign_in(&gateway).await;

    sleep(SESSION_LIFETIME + Duration::from_millis(500)).await;
    let user = client_for(&gateway, &session_token).authorized_user().await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn each_request_inside_the_lifetime_pushes_the_end_of_the_session_back() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_with_session_lifetime(&clickup, SESSION_LIFETIME).await;
    let session_token = sign_in(&gateway).await;
    let client = client_for(&gateway, &session_token);

    // Each request comes before the lifetime has passed since the previous one, while the last
    // comes well after the lifetime has passed since signing in.
    for _ in 0..3 {
        sleep(SESSION_LIFETIME * 6 / 10).await;
        let _ = client.authorized_user().await;
    }
    let user = client.authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe()));
}

#[tokio::test]
async fn the_purge_deletes_an_expired_session_from_the_store() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let directory = StoreDirectory::new();
    let purging = start_gateway(Config {
        session_lifetime: SESSION_LIFETIME,
        session_purge_interval: Duration::from_millis(100),
        ..config(&clickup, directory.store(), ENCRYPTION_KEY)
    })
    .await;
    let session_token = sign_in(&purging).await;
    sleep(SESSION_LIFETIME + Duration::from_millis(500)).await;

    // A Gateway on the same store whose Sessions last 30 days would still serve the Session,
    // had the purge not deleted it.
    let lasting = start_gateway(config(&clickup, directory.store(), ENCRYPTION_KEY)).await;
    let user = client_for(&lasting, &session_token).authorized_user().await;

    assert!(matches!(user, Err(Error::Unauthorized)));
}
