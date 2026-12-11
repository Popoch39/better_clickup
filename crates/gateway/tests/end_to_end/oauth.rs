//! Signing in to the Gateway through ClickUp OAuth: the browser goes from the Gateway to ClickUp
//! and back, the Gateway exchanges the code, then sends the browser to the app's loopback listener
//! with a one-time code the app exchanges for a Session Token.

use std::time::Duration;

use gateway::{Config, OAuthConfig, StoreLocation};
use reqwest::{StatusCode, Url};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{
    ENCRYPTION_KEY, StoreDirectory, client_for, config, john_doe, ok, start_gateway,
};
use crate::push_helpers::{
    PUBLIC_URL, WEBHOOK_ID, WEBHOOK_SECRET, accept_webhook, open_change_notices,
};

const CLIENT_ID: &str = "TESTCLIENTID";
const CLIENT_SECRET: &str = "TESTCLIENTSECRET";
/// The redirect URL registered in the OAuth App: the Gateway's.
const REDIRECT_URL: &str = "https://gateway.example/sign-in/oauth/callback";
/// Where the Gateway receives the browser back from ClickUp.
const CALLBACK_PATH: &str = "/sign-in/oauth/callback";
/// The loopback listener of the app (ADR 0002).
const APP_REDIRECT_URI: &str = "http://127.0.0.1:8919/callback";
const APP_STATE: &str = "0123456789abcdef0123456789abcdef";
const CODE: &str = "TESTCODE";
const ACCESS_TOKEN: &str = "81234_TESTACCESSTOKEN";

/// A configuration with the OAuth App, pointed at `clickup`, with an in-memory store.
fn oauth_config(clickup: &MockServer) -> Config {
    Config {
        oauth: Some(OAuthConfig {
            client_id: CLIENT_ID.to_owned(),
            client_secret: CLIENT_SECRET.to_owned(),
            redirect_url: REDIRECT_URL.to_owned(),
        }),
        ..config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY)
    }
}

async fn start_oauth_gateway(clickup: &MockServer) -> String {
    start_gateway(oauth_config(clickup)).await
}

/// ClickUp exchanges [`CODE`], sent with the client id and the client secret, for
/// [`ACCESS_TOKEN`].
async fn accept_code(clickup: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/v2/oauth/token"))
        .and(body_json(json!({
            "client_id": CLIENT_ID,
            "client_secret": CLIENT_SECRET,
            "code": CODE,
        })))
        .respond_with(ok(json!({"access_token": ACCESS_TOKEN})))
        .mount(clickup)
        .await;
}

/// ClickUp grants [`ACCESS_TOKEN`] for [`CODE`], and answers John Doe to it.
async fn grant_access(clickup: &MockServer) {
    accept_code(clickup).await;
    accept_access_token(clickup).await;
}

/// ClickUp answers `response` to every code exchange.
async fn answer_code_exchange(clickup: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/v2/oauth/token"))
        .respond_with(response)
        .mount(clickup)
        .await;
}

/// ClickUp answers John Doe to a request carrying [`ACCESS_TOKEN`] as a `Bearer` value.
async fn accept_access_token(clickup: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", format!("Bearer {ACCESS_TOKEN}")))
        .respond_with(ok(json!({"user": {"id": 123, "username": "John Doe"}})))
        .mount(clickup)
        .await;
}

/// A browser that shows where each answer sends it instead of going there.
fn browser() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("the browser builds")
}

/// Where an answer sends the browser.
fn location(answer: &reqwest::Response) -> Url {
    let location = answer
        .headers()
        .get(reqwest::header::LOCATION)
        .expect("the answer is a redirect")
        .to_str()
        .expect("the location is text");
    Url::parse(location).expect("the location is a URL")
}

fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// The browser opens the sign-in URL of the Gateway for the app's `state`.
async fn open_sign_in(gateway: &str, state: &str) -> reqwest::Response {
    let url = clickup::oauth_sign_in_url(gateway, state).expect("the sign-in URL builds");
    browser()
        .get(url)
        .send()
        .await
        .expect("the Gateway answers")
}

/// The state the Gateway sent ClickUp when the browser opened its sign-in URL.
async fn state_sent_to_clickup(gateway: &str) -> String {
    let answer = open_sign_in(gateway, APP_STATE).await;
    query_value(&location(&answer), "state").expect("the Gateway sends a state")
}

/// The browser comes back from ClickUp to the Gateway with `query`.
async fn come_back(gateway: &str, query: &[(&str, &str)]) -> reqwest::Response {
    browser()
        .get(format!("{gateway}{CALLBACK_PATH}"))
        .query(query)
        .send()
        .await
        .expect("the Gateway answers")
}

/// The user authorizes the OAuth App: the browser opens the sign-in URL, ClickUp sends it back
/// with [`CODE`]. Returns where the Gateway then sends the browser.
async fn authorize(gateway: &str) -> Url {
    let state = state_sent_to_clickup(gateway).await;
    location(&come_back(gateway, &[("code", CODE), ("state", &state)]).await)
}

/// The one-time code the Gateway sends the app once the user authorized the OAuth App.
async fn one_time_code(gateway: &str) -> String {
    query_value(&authorize(gateway).await, "code").expect("the app gets a one-time code")
}

/// Signs in through OAuth all the way, and returns the Session Token.
async fn sign_in_with_oauth(gateway: &str) -> String {
    let code = one_time_code(gateway).await;
    clickup::sign_in_with_one_time_code(gateway, &code)
        .await
        .expect("the Gateway starts a Session")
}

#[tokio::test]
async fn an_oauth_session_reaches_clickup_with_the_access_token_as_a_bearer_value() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;
    let session_token = sign_in_with_oauth(&gateway).await;

    let user = client_for(&gateway, &session_token).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe()));
}

#[tokio::test]
async fn the_sign_in_url_sends_the_browser_to_clickup_with_the_oauth_app_and_its_redirect_url() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_clickup = location(&open_sign_in(&gateway, APP_STATE).await);

    let sent = (
        to_clickup.origin().ascii_serialization(),
        query_value(&to_clickup, "client_id"),
        query_value(&to_clickup, "redirect_uri"),
    );
    let expected = (
        "https://app.clickup.com".to_owned(),
        Some(CLIENT_ID.to_owned()),
        Some(REDIRECT_URL.to_owned()),
    );
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn the_gateway_sends_clickup_a_state_of_its_own() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;

    let state = state_sent_to_clickup(&gateway).await;

    assert_ne!(state, APP_STATE);
}

#[tokio::test]
async fn the_sign_in_url_keeps_the_client_secret_out_of_the_browser() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_clickup = location(&open_sign_in(&gateway, APP_STATE).await);

    assert!(!to_clickup.as_str().contains(CLIENT_SECRET));
}

#[tokio::test]
async fn a_sign_in_the_app_gave_no_state_is_refused() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;

    let answer = browser()
        .get(format!("{gateway}/sign-in/oauth"))
        .send()
        .await
        .expect("the Gateway answers");

    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_browser_goes_back_to_the_loopback_listener_of_the_app_with_its_state() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_app = authorize(&gateway).await;

    let sent = (
        format!("{}{}", to_app.origin().ascii_serialization(), to_app.path()),
        query_value(&to_app, "state"),
    );
    assert_eq!(
        sent,
        (APP_REDIRECT_URI.to_owned(), Some(APP_STATE.to_owned()))
    );
}

#[tokio::test]
async fn the_one_time_code_is_not_the_access_token() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_app = authorize(&gateway).await;

    assert!(!to_app.as_str().contains(ACCESS_TOKEN));
}

#[tokio::test]
async fn a_redirect_without_a_state_is_refused() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;
    state_sent_to_clickup(&gateway).await;

    let answer = come_back(&gateway, &[("code", CODE)]).await;

    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_redirect_with_a_state_the_gateway_did_not_send_is_refused() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;
    state_sent_to_clickup(&gateway).await;

    let answer = come_back(&gateway, &[("code", CODE), ("state", APP_STATE)]).await;

    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_refused_redirect_never_reaches_clickup() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;

    come_back(&gateway, &[("code", CODE), ("state", "FORGED")]).await;

    let requests = clickup
        .received_requests()
        .await
        .map(|requests| requests.len());
    assert_eq!(requests, Some(0));
}

#[tokio::test]
async fn a_state_serves_one_redirect_only() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;
    let state = state_sent_to_clickup(&gateway).await;
    come_back(&gateway, &[("code", CODE), ("state", &state)]).await;

    let again = come_back(&gateway, &[("code", CODE), ("state", &state)]).await;

    assert_eq!(again.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_one_time_code_works_once() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_oauth_gateway(&clickup).await;
    let code = one_time_code(&gateway).await;
    clickup::sign_in_with_one_time_code(&gateway, &code)
        .await
        .expect("the first exchange starts a Session");

    let again = clickup::sign_in_with_one_time_code(&gateway, &code).await;

    assert!(
        matches!(again, Err(clickup::Error::Unauthorized)),
        "{again:?}"
    );
}

#[tokio::test]
async fn an_expired_one_time_code_is_refused() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let gateway = start_gateway(Config {
        one_time_code_lifetime: Duration::from_millis(100),
        ..oauth_config(&clickup)
    })
    .await;
    let code = one_time_code(&gateway).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    let session_token = clickup::sign_in_with_one_time_code(&gateway, &code).await;

    assert!(
        matches!(session_token, Err(clickup::Error::Unauthorized)),
        "{session_token:?}"
    );
}

#[tokio::test]
async fn a_one_time_code_the_gateway_did_not_issue_is_refused() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;

    let session_token = clickup::sign_in_with_one_time_code(&gateway, "FORGED").await;

    assert!(
        matches!(session_token, Err(clickup::Error::Unauthorized)),
        "{session_token:?}"
    );
}

#[tokio::test]
async fn a_denial_by_the_user_goes_back_to_the_app_as_such() {
    let clickup = MockServer::start().await;
    let gateway = start_oauth_gateway(&clickup).await;
    let state = state_sent_to_clickup(&gateway).await;

    let to_app =
        location(&come_back(&gateway, &[("error", "access_denied"), ("state", &state)]).await);

    let sent = (query_value(&to_app, "error"), query_value(&to_app, "state"));
    assert_eq!(
        sent,
        (Some("access_denied".to_owned()), Some(APP_STATE.to_owned()))
    );
}

#[tokio::test]
async fn a_code_clickup_refuses_goes_back_to_the_app_as_a_refusal() {
    let clickup = MockServer::start().await;
    let refused = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Code invalid", "ECODE": "OAUTH_014"}));
    answer_code_exchange(&clickup, refused).await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_app = authorize(&gateway).await;

    let sent = (query_value(&to_app, "error"), query_value(&to_app, "code"));
    assert_eq!(sent, (Some("clickup_refused".to_owned()), None));
}

#[tokio::test]
async fn a_failure_of_clickup_to_exchange_the_code_goes_back_to_the_app() {
    let clickup = MockServer::start().await;
    answer_code_exchange(&clickup, ResponseTemplate::new(500)).await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_app = authorize(&gateway).await;

    assert_eq!(
        query_value(&to_app, "error").as_deref(),
        Some("gateway_failed")
    );
}

#[tokio::test]
async fn without_an_oauth_app_the_browser_goes_back_to_the_app_with_oauth_unavailable() {
    let clickup = MockServer::start().await;
    let gateway = start_gateway(config(&clickup, StoreLocation::InMemory, ENCRYPTION_KEY)).await;

    let to_app = location(&open_sign_in(&gateway, APP_STATE).await);

    let sent = (query_value(&to_app, "error"), query_value(&to_app, "state"));
    assert_eq!(
        sent,
        (
            Some("oauth_unavailable".to_owned()),
            Some(APP_STATE.to_owned())
        )
    );
}

#[tokio::test]
async fn the_store_does_not_hold_the_access_token_in_clear() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let directory = StoreDirectory::new();
    let gateway = start_gateway(Config {
        store: directory.store(),
        ..oauth_config(&clickup)
    })
    .await;

    sign_in_with_oauth(&gateway).await;

    let stored = directory.all_bytes();
    assert!(
        !stored
            .windows(ACCESS_TOKEN.len())
            .any(|window| window == ACCESS_TOKEN.as_bytes())
    );
}

#[tokio::test]
async fn an_access_token_clickup_refuses_goes_back_to_the_app_as_a_refusal() {
    let clickup = MockServer::start().await;
    accept_code(&clickup).await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&clickup)
        .await;
    let gateway = start_oauth_gateway(&clickup).await;

    let to_app = authorize(&gateway).await;

    assert_eq!(
        query_value(&to_app, "error").as_deref(),
        Some("clickup_refused")
    );
}

#[tokio::test]
async fn an_oauth_session_registers_its_webhook_with_the_access_token_as_a_bearer_value() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let bearer = format!("Bearer {ACCESS_TOKEN}");
    accept_webhook(&clickup, &bearer, WEBHOOK_ID, WEBHOOK_SECRET).await;
    let gateway = start_gateway(Config {
        public_url: Some(PUBLIC_URL.to_owned()),
        ..oauth_config(&clickup)
    })
    .await;
    let session_token = sign_in_with_oauth(&gateway).await;

    let opened = client_for(&gateway, &session_token)
        .change_notices(crate::push_helpers::WORKSPACE_ID)
        .await;

    assert!(opened.is_ok(), "{:?}", opened.err());
}

#[tokio::test]
async fn signing_out_of_an_oauth_session_deletes_its_webhook_with_the_access_token() {
    let clickup = MockServer::start().await;
    grant_access(&clickup).await;
    let bearer = format!("Bearer {ACCESS_TOKEN}");
    accept_webhook(&clickup, &bearer, WEBHOOK_ID, WEBHOOK_SECRET).await;
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/webhook/{WEBHOOK_ID}")))
        .and(header("Authorization", bearer.as_str()))
        .respond_with(ok(json!({})))
        .mount(&clickup)
        .await;
    let gateway = start_gateway(Config {
        public_url: Some(PUBLIC_URL.to_owned()),
        ..oauth_config(&clickup)
    })
    .await;
    let session_token = sign_in_with_oauth(&gateway).await;
    let _notices = open_change_notices(&gateway, &session_token).await;

    client_for(&gateway, &session_token)
        .sign_out()
        .await
        .expect("the Session ends");

    assert!(deleted_with_bearer(&clickup, &bearer).await);
}

/// Whether ClickUp receives the deletion of [`WEBHOOK_ID`] with `bearer` within a few seconds.
async fn deleted_with_bearer(clickup: &MockServer, bearer: &str) -> bool {
    let webhook_path = format!("/v2/webhook/{WEBHOOK_ID}");
    for _ in 0..50 {
        let received = clickup.received_requests().await.unwrap_or_default();
        let deleted = received.iter().any(|request| {
            request.method.as_str() == "DELETE"
                && request.url.path() == webhook_path
                && request
                    .headers
                    .get("Authorization")
                    .is_some_and(|value| value.as_bytes() == bearer.as_bytes())
        });
        if deleted {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}
