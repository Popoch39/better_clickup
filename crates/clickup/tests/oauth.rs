//! The OAuth operations, driven through the public API against a simulated ClickUp.

use std::error::Error as _;

use clickup::{Error, OAuthApp};
use reqwest::Url;
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "TESTCLIENTID";
const CLIENT_SECRET: &str = "TESTCLIENTSECRET";
const CODE: &str = "TESTCODE";
const REDIRECT_URI: &str = "http://127.0.0.1:8919/callback";

fn app() -> OAuthApp {
    OAuthApp::new(CLIENT_ID, CLIENT_SECRET)
}

async fn respond_to_token_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/v2/oauth/token"))
        .respond_with(response)
        .mount(server)
        .await;
}

/// Everything an error can print: its message, its debug form and its chain of sources.
fn everything_printed_by(error: &Error) -> String {
    let mut printed = format!("{error} {error:?}");
    let mut source = error.source();
    while let Some(cause) = source {
        printed.push_str(&format!(" {cause} {cause:?}"));
        source = cause.source();
    }
    printed
}

#[test]
fn points_the_authorization_url_at_the_clickup_authorization_page() {
    let url = Url::parse(&app().authorization_url(REDIRECT_URI, "STATE")).expect("a valid URL");

    assert_eq!(
        (url.origin().ascii_serialization(), url.path()),
        ("https://app.clickup.com".to_owned(), "/api")
    );
}

#[test]
fn carries_the_client_id_redirect_uri_and_state_in_the_authorization_url() {
    let url = Url::parse(&app().authorization_url(REDIRECT_URI, "STATE")).expect("a valid URL");

    let parameters: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let expected = [
        ("client_id", CLIENT_ID),
        ("redirect_uri", REDIRECT_URI),
        ("state", "STATE"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(parameters, expected);
}

#[test]
fn keeps_the_client_secret_out_of_the_authorization_url() {
    let url = app().authorization_url(REDIRECT_URI, "STATE");

    assert!(!url.contains(CLIENT_SECRET));
}

#[tokio::test]
async fn exchanges_the_code_for_an_access_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v2/oauth/token"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({
            "client_id": CLIENT_ID,
            "client_secret": CLIENT_SECRET,
            "code": CODE,
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"access_token": "TESTACCESSTOKEN"})),
        )
        .mount(&server)
        .await;

    let token = app().exchange_code(CODE, Some(&server.uri())).await;

    assert_eq!(token.ok().as_deref(), Some("TESTACCESSTOKEN"));
}

#[tokio::test]
async fn maps_a_refused_code_to_unauthorized() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Code invalid", "ECODE": "OAUTH_014"}));
    respond_to_token_request(&server, response).await;

    let result = app().exchange_code(CODE, Some(&server.uri())).await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}

#[tokio::test]
async fn maps_another_failing_status_to_an_api_error() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Client not found", "ECODE": "OAUTH_010"}));
    respond_to_token_request(&server, response).await;

    let result = app().exchange_code(CODE, Some(&server.uri())).await;

    assert!(
        matches!(result, Err(Error::Api { status: 400, .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn maps_an_answer_without_an_access_token_to_decode() {
    let server = MockServer::start().await;
    respond_to_token_request(&server, ResponseTemplate::new(200).set_body_json(json!({}))).await;

    let result = app().exchange_code(CODE, Some(&server.uri())).await;

    assert!(matches!(result, Err(Error::Decode(_))), "{result:?}");
}

#[tokio::test]
async fn keeps_the_client_secret_out_of_an_api_error() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(500)
        .set_body_json(json!({"err": "Internal error", "ECODE": "APP_500"}));
    respond_to_token_request(&server, response).await;

    let error = app()
        .exchange_code(CODE, Some(&server.uri()))
        .await
        .expect_err("the server answers 500");

    assert!(!everything_printed_by(&error).contains(CLIENT_SECRET));
}
