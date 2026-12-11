//! Signing in to the Gateway with a Personal API Token.

use clickup::Error;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{PERSONAL_API_TOKEN, accept_personal_api_token, sign_in, start_gateway_for};

#[tokio::test]
async fn a_personal_api_token_clickup_refuses_is_unauthorized() {
    let clickup = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&clickup)
        .await;
    let gateway = start_gateway_for(&clickup).await;

    let session_token =
        clickup::sign_in_with_personal_api_token(&gateway, PERSONAL_API_TOKEN).await;

    assert!(matches!(session_token, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn each_sign_in_gets_a_session_token_of_its_own() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;

    let first = sign_in(&gateway).await;
    let second = sign_in(&gateway).await;

    assert_ne!(first, second);
}

#[tokio::test]
async fn the_session_token_does_not_contain_the_personal_api_token() {
    let clickup = MockServer::start().await;
    accept_personal_api_token(&clickup).await;
    let gateway = start_gateway_for(&clickup).await;

    let session_token = sign_in(&gateway).await;

    assert!(!session_token.contains(PERSONAL_API_TOKEN));
}
