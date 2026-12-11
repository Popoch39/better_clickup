//! The authorized-user operation, driven through the public client against a simulated ClickUp.

mod common;

use clickup::{AuthorizedUser, Client, Error};
use std::error::Error as _;
use std::net::TcpListener;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{ACCESS_TOKEN, AUTHORIZATION, client_for};

const PERSONAL_API_TOKEN: &str = "pk_81234_TESTPERSONALTOKEN";

/// A base URL nothing listens on: the port is taken from the system, then released.
fn unreachable_base_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
    let address = listener.local_addr().expect("the listener has an address");
    format!("http://{address}")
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

/// John Doe, with this identifier and no avatar.
fn john_doe(id: &str) -> AuthorizedUser {
    AuthorizedUser {
        id: id.to_owned(),
        username: "John Doe".to_owned(),
        initials: None,
        color: None,
        avatar_url: None,
    }
}

async fn respond_to_user_request(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn returns_the_authorized_user_when_clickup_accepts_the_access_token() {
    let server = MockServer::start().await;
    let body = json!({"user": {"id": 123, "username": "John Doe"}});
    respond_to_user_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let user = client_for(&server).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe("123")));
}

#[tokio::test]
async fn returns_the_avatar_of_the_authorized_user() {
    let server = MockServer::start().await;
    let body = json!({"user": {
        "id": 123,
        "username": "John Doe",
        "initials": "JD",
        "color": "#7b68ee",
        "profilePicture": "https://attachments.clickup.com/profilePictures/123_abc.jpg"
    }});
    respond_to_user_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let user = client_for(&server).authorized_user().await;

    let expected = AuthorizedUser {
        initials: Some("JD".to_owned()),
        color: Some("#7b68ee".to_owned()),
        avatar_url: Some("https://attachments.clickup.com/profilePictures/123_abc.jpg".to_owned()),
        ..john_doe("123")
    };
    assert_eq!(user.ok(), Some(expected));
}

#[tokio::test]
async fn reads_a_null_avatar_as_no_avatar() {
    let server = MockServer::start().await;
    let body = json!({"user": {
        "id": 123,
        "username": "John Doe",
        "initials": null,
        "color": null,
        "profilePicture": null
    }});
    respond_to_user_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let user = client_for(&server).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe("123")));
}

#[tokio::test]
async fn sends_the_access_token_as_a_bearer_authorization() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 123, "username": "John Doe"}})),
        )
        .mount(&server)
        .await;

    let user = client_for(&server).authorized_user().await;

    assert!(user.is_ok(), "{user:?}");
}

#[tokio::test]
async fn accepts_an_id_given_as_a_string() {
    let server = MockServer::start().await;
    let body = json!({"user": {"id": "u-123", "username": "John Doe"}});
    respond_to_user_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let user = client_for(&server).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe("u-123")));
}

#[tokio::test]
async fn tolerates_unknown_fields_and_missing_optional_ones() {
    let server = MockServer::start().await;
    let body = json!({"user": {"id": 123, "username": "John Doe", "color": null, "week_start_day": 1, "future": {"a": []}}, "extra": true});
    respond_to_user_request(&server, ResponseTemplate::new(200).set_body_json(body)).await;

    let user = client_for(&server).authorized_user().await;

    assert_eq!(user.ok(), Some(john_doe("123")));
}

#[tokio::test]
async fn maps_a_401_to_unauthorized() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(401)
        .set_body_json(json!({"err": "Token invalid", "ECODE": "OAUTH_025"}));
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}

#[tokio::test]
async fn maps_the_missing_header_400_to_unauthorized() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(400)
        .set_body_json(json!({"err": "Authorization header required", "ECODE": "OAUTH_017"}));
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(matches!(result, Err(Error::Unauthorized)), "{result:?}");
}

#[tokio::test]
async fn maps_a_429_to_rate_limited_with_the_reset_time() {
    let server = MockServer::start().await;
    let reset_at = UNIX_EPOCH + Duration::from_secs(1_765_387_200);
    let response = ResponseTemplate::new(429).insert_header("X-RateLimit-Reset", "1765387200");
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(
        matches!(result, Err(Error::RateLimited { reset_at: Some(at) }) if at == reset_at),
        "{result:?}"
    );
}

#[tokio::test]
async fn maps_a_429_without_a_reset_header_to_rate_limited() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(429);
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(
        matches!(result, Err(Error::RateLimited { reset_at: None })),
        "{result:?}"
    );
}

#[tokio::test]
async fn maps_another_failing_status_to_an_api_error() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(404)
        .set_body_json(json!({"err": "Route not found", "ECODE": "APP_001"}));
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    let Err(Error::Api {
        status,
        message,
        code,
    }) = result
    else {
        panic!("expected an API error, got {result:?}");
    };
    assert_eq!(
        (status, message.as_deref(), code.as_deref()),
        (404, Some("Route not found"), Some("APP_001"))
    );
}

#[tokio::test]
async fn maps_a_failing_status_without_a_json_body_to_an_api_error() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(502).set_body_string("<html>Bad Gateway</html>");
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(
        matches!(
            result,
            Err(Error::Api {
                status: 502,
                message: None,
                code: None
            })
        ),
        "{result:?}"
    );
}

#[tokio::test]
async fn maps_a_malformed_body_to_decode() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(200).set_body_json(json!({"user": {"id": 123}}));
    respond_to_user_request(&server, response).await;

    let result = client_for(&server).authorized_user().await;

    assert!(matches!(result, Err(Error::Decode(_))), "{result:?}");
}

#[tokio::test]
async fn maps_an_unreachable_server_to_transport() {
    let client = Client::with_access_token(ACCESS_TOKEN, Some(&unreachable_base_url()))
        .expect("the client builds");

    let result = client.authorized_user().await;

    assert!(matches!(result, Err(Error::Transport(_))), "{result:?}");
}

#[test]
fn refuses_an_access_token_that_cannot_be_a_header_value() {
    let result = Client::with_access_token("81234\nINJECTED", None);

    assert!(matches!(result, Err(Error::Unauthorized)));
}

#[test]
fn refuses_a_personal_api_token_that_cannot_be_a_header_value() {
    let result = Client::with_personal_api_token("pk_81234\nINJECTED", None);

    assert!(matches!(result, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn sends_a_personal_api_token_as_the_raw_authorization_value() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", PERSONAL_API_TOKEN))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 123, "username": "John Doe"}})),
        )
        .mount(&server)
        .await;
    let client = Client::with_personal_api_token(PERSONAL_API_TOKEN, Some(&server.uri()))
        .expect("the client builds");

    let user = client.authorized_user().await;

    assert!(user.is_ok(), "{user:?}");
}

#[tokio::test]
async fn sends_a_ready_authorization_value_as_it_is() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 123, "username": "John Doe"}})),
        )
        .mount(&server)
        .await;
    let client =
        Client::with_authorization(AUTHORIZATION, Some(&server.uri())).expect("the client builds");

    let user = client.authorized_user().await;

    assert!(user.is_ok(), "{user:?}");
}

#[test]
fn refuses_an_authorization_value_that_cannot_be_a_header_value() {
    let result = Client::with_authorization("Bearer 81234\nINJECTED", None);

    assert!(matches!(result, Err(Error::Unauthorized)));
}

#[tokio::test]
async fn keeps_the_access_token_out_of_a_transport_error() {
    let client = Client::with_access_token(ACCESS_TOKEN, Some(&unreachable_base_url()))
        .expect("the client builds");

    let error = client
        .authorized_user()
        .await
        .expect_err("nothing listens on the base URL");

    assert!(!everything_printed_by(&error).contains(ACCESS_TOKEN));
}

#[tokio::test]
async fn keeps_the_access_token_out_of_an_api_error() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(500)
        .set_body_json(json!({"err": "Internal error", "ECODE": "APP_500"}));
    respond_to_user_request(&server, response).await;

    let error = client_for(&server)
        .authorized_user()
        .await
        .expect_err("the server answers 500");

    assert!(!everything_printed_by(&error).contains(ACCESS_TOKEN));
}

#[tokio::test]
async fn describes_an_api_error_with_its_status_message_and_code() {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(500)
        .set_body_json(json!({"err": "Internal error", "ECODE": "APP_500"}));
    respond_to_user_request(&server, response).await;

    let error = client_for(&server)
        .authorized_user()
        .await
        .expect_err("the server answers 500");

    assert_eq!(
        error.to_string(),
        "ClickUp returned HTTP 500: Internal error (APP_500)"
    );
}
