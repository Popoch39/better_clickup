//! Signing in, from a credential to its Authorized User: through ClickUp OAuth on the Gateway,
//! where the browser comes back with a one-time code the Gateway exchanges for a Session Token, or
//! with a Personal API Token the Gateway exchanges for a Session Token.

use std::io;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error};

use crate::services::{CallbackListener, SessionTokenStore, keep_session_token};

/// How a sign-in gets its credential.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    /// The user authorizes the OAuth App in the browser.
    OAuth,
    /// The user gives a Personal API Token.
    PersonalApiToken,
    /// The Session Token kept in the system keyring by an earlier launch.
    StoredSessionToken,
}

/// Why a sign-in failed.
#[derive(Debug)]
pub enum SignInError {
    /// The redirect of the authorization could not be listened for, such as when another
    /// program holds the port.
    Listen(io::Error),
    /// The browser came back without a code: the user did not authorize the OAuth App.
    Denied,
    /// ClickUp refused the OAuth sign-in the Gateway ran.
    ClickupRefused,
    /// The Gateway has no OAuth App to sign in through.
    OAuthUnavailable,
    /// The Gateway could not complete the OAuth sign-in, or no longer knows its one-time code.
    GatewayFailed,
    /// ClickUp rejected the Personal API Token.
    RejectedToken,
    /// A call to ClickUp failed.
    Clickup(Error),
    /// The Gateway refused the Session, or ClickUp the credential it holds, after the sign-in.
    SessionEnded,
}

impl From<Error> for SignInError {
    fn from(error: Error) -> Self {
        Self::Clickup(error)
    }
}

/// Waits for the browser to come back from the OAuth sign-in the Gateway at `gateway_url` runs,
/// exchanges the one-time code it brings for a Session Token, and fetches the Authorized User of
/// the Session. Runs on the tokio runtime.
///
/// `state` is the one the sign-in page of the Gateway was opened with. The app never sees the
/// client secret of the OAuth App nor the Access Token: the Gateway keeps both. The Session Token
/// is kept in `token_store`, when there is one, for the next launch.
pub async fn authorize(
    listener: CallbackListener,
    state: String,
    gateway_url: String,
    token_store: Option<Arc<dyn SessionTokenStore>>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let one_time_code = listener.wait_for_code(&state).await?;
    let session_token = clickup::sign_in_with_one_time_code(&gateway_url, &one_time_code)
        .await
        .map_err(one_time_code_error)?;
    open_session(session_token, &gateway_url, token_store).await
}

/// A refused one-time code is one the Gateway no longer knows, as when it expired.
fn one_time_code_error(error: Error) -> SignInError {
    match error {
        Error::Unauthorized => SignInError::GatewayFailed,
        error => SignInError::Clickup(error),
    }
}

/// Signs in to the Gateway at `gateway_url` with a Personal API Token, which the Gateway checks
/// with ClickUp and keeps, and fetches the Authorized User of the Session it starts. Runs on the
/// tokio runtime.
///
/// The client returned acts with the Session Token only: the Personal API Token is dropped here.
/// The Session Token is kept in `token_store`, when there is one, for the next launch.
pub async fn check_personal_api_token(
    token: String,
    gateway_url: String,
    token_store: Option<Arc<dyn SessionTokenStore>>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let session_token = clickup::sign_in_with_personal_api_token(&gateway_url, &token)
        .await
        .map_err(token_check_error)?;
    open_session(session_token, &gateway_url, token_store).await
}

/// Fetches the Authorized User of the Session the Gateway at `gateway_url` just started with
/// `session_token`, then keeps the Session Token in `token_store`, when there is one, for the
/// next launch.
async fn open_session(
    session_token: String,
    gateway_url: &str,
    token_store: Option<Arc<dyn SessionTokenStore>>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let client = Client::with_session_token(&session_token, gateway_url)?;
    let user = client.authorized_user().await?;
    if let Some(store) = token_store {
        keep_session_token(store, session_token).await;
    }
    Ok((user, client))
}

/// A refusal while checking a Personal API Token is about that token.
fn token_check_error(error: Error) -> SignInError {
    match error {
        Error::Unauthorized => SignInError::RejectedToken,
        error => SignInError::Clickup(error),
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use crate::services::CallbackListener;

    use wiremock::matchers::{body_string, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::services::MemoryStore;

    const PERSONAL_API_TOKEN: &str = "pk_81234_TESTPERSONALTOKEN";
    const SESSION_TOKEN: &str = "4f0c-session-token";

    fn json(status: u16, body: &str) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
    }

    /// The Gateway answers `response` to signing in with [`PERSONAL_API_TOKEN`].
    async fn answer_sign_in(gateway: &MockServer, response: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path("/sign-in/personal-api-token"))
            .and(body_string(format!(
                r#"{{"personal_api_token":"{PERSONAL_API_TOKEN}"}}"#
            )))
            .respond_with(response)
            .mount(gateway)
            .await;
    }

    /// The Gateway starts a Session for [`PERSONAL_API_TOKEN`], with [`SESSION_TOKEN`].
    async fn start_session(gateway: &MockServer) {
        let started = json(200, &format!(r#"{{"session_token":"{SESSION_TOKEN}"}}"#));
        answer_sign_in(gateway, started).await;
    }

    /// The Gateway answers `body` to `GET request_path` sent with [`SESSION_TOKEN`].
    async fn answer_session_request(gateway: &MockServer, request_path: &str, body: &str) {
        Mock::given(method("GET"))
            .and(path(request_path))
            .and(header("Authorization", format!("Bearer {SESSION_TOKEN}")))
            .respond_with(json(200, body))
            .mount(gateway)
            .await;
    }

    async fn sign_in_to(gateway: &MockServer) -> Result<(AuthorizedUser, Client), SignInError> {
        sign_in_keeping_token_in(gateway, MemoryStore::holding(None)).await
    }

    async fn sign_in_keeping_token_in(
        gateway: &MockServer,
        store: Arc<MemoryStore>,
    ) -> Result<(AuthorizedUser, Client), SignInError> {
        check_personal_api_token(PERSONAL_API_TOKEN.to_owned(), gateway.uri(), Some(store)).await
    }

    /// The URL of a local port nothing listens on.
    fn unreachable_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        format!("http://{address}")
    }

    #[tokio::test]
    async fn signs_in_through_the_gateway_with_a_personal_api_token() {
        let gateway = MockServer::start().await;
        start_session(&gateway).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;

        let signed_in = sign_in_to(&gateway).await;

        let username = signed_in.ok().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn the_session_reaches_clickup_through_the_gateway_with_its_session_token() {
        let gateway = MockServer::start().await;
        start_session(&gateway).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;
        let teams = r#"{"teams": [{"id": "9001", "name": "Acme"}]}"#;
        answer_session_request(&gateway, "/v2/team", teams).await;
        let (_, client) = sign_in_to(&gateway)
            .await
            .expect("the Gateway starts a Session");

        let workspaces = client.workspaces().await;

        let names: Option<Vec<String>> = workspaces.ok().map(|workspaces| {
            workspaces
                .into_iter()
                .map(|workspace| workspace.name)
                .collect()
        });
        assert_eq!(names, Some(vec!["Acme".to_owned()]));
    }

    const APP_STATE: &str = "0123456789abcdef0123456789abcdef";
    const ONE_TIME_CODE: &str = "TESTONETIMECODE";

    /// The Gateway answers `response` to signing in with [`ONE_TIME_CODE`].
    async fn answer_one_time_code(gateway: &MockServer, response: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path("/sign-in/one-time-code"))
            .and(body_string(format!(
                r#"{{"one_time_code":"{ONE_TIME_CODE}"}}"#
            )))
            .respond_with(response)
            .mount(gateway)
            .await;
    }

    /// Waits for the browser on a listener of its own, while the browser comes back to it with
    /// `query`, and gives the outcome of the OAuth sign-in through `gateway`.
    async fn authorize_with(
        gateway: &MockServer,
        query: &str,
    ) -> Result<(AuthorizedUser, Client), SignInError> {
        authorize_keeping_token_in(gateway, query, MemoryStore::holding(None)).await
    }

    /// As [`authorize_with`], keeping the Session Token in `store`.
    async fn authorize_keeping_token_in(
        gateway: &MockServer,
        query: &str,
        store: Arc<MemoryStore>,
    ) -> Result<(AuthorizedUser, Client), SignInError> {
        let listener = CallbackListener::bind_to(0).expect("a local port is free");
        let back_to_app = format!("{}?{query}", listener.redirect_uri());
        let signing_in = tokio::spawn(authorize(
            listener,
            APP_STATE.to_owned(),
            gateway.uri(),
            Some(store),
        ));
        reqwest::get(back_to_app)
            .await
            .expect("the listener answers");
        signing_in.await.expect("the sign-in does not panic")
    }

    #[tokio::test]
    async fn signs_in_through_the_gateway_with_the_one_time_code_of_an_oauth_sign_in() {
        let gateway = MockServer::start().await;
        let started = json(200, &format!(r#"{{"session_token":"{SESSION_TOKEN}"}}"#));
        answer_one_time_code(&gateway, started).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;

        let signed_in =
            authorize_with(&gateway, &format!("code={ONE_TIME_CODE}&state={APP_STATE}")).await;

        let username = signed_in.ok().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn keeps_the_session_token_of_an_oauth_sign_in_in_the_keyring() {
        let gateway = MockServer::start().await;
        let started = json(200, &format!(r#"{{"session_token":"{SESSION_TOKEN}"}}"#));
        answer_one_time_code(&gateway, started).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;
        let store = MemoryStore::holding(None);

        let query = format!("code={ONE_TIME_CODE}&state={APP_STATE}");
        let _ = authorize_keeping_token_in(&gateway, &query, store.clone()).await;

        assert_eq!(store.session_token().as_deref(), Some(SESSION_TOKEN));
    }

    #[tokio::test]
    async fn a_one_time_code_the_gateway_refuses_is_a_failure_of_the_gateway() {
        let gateway = MockServer::start().await;
        let refused = json(
            401,
            r#"{"err": "Not signed in to the Gateway", "ECODE": "GATEWAY_UNAUTHORIZED"}"#,
        );
        answer_one_time_code(&gateway, refused).await;

        let signed_in =
            authorize_with(&gateway, &format!("code={ONE_TIME_CODE}&state={APP_STATE}")).await;

        assert!(matches!(signed_in, Err(SignInError::GatewayFailed)));
    }

    #[tokio::test]
    async fn a_refusal_the_gateway_sends_back_fails_the_oauth_sign_in() {
        let gateway = MockServer::start().await;

        let signed_in = authorize_with(
            &gateway,
            &format!("error=clickup_refused&state={APP_STATE}"),
        )
        .await;

        assert!(matches!(signed_in, Err(SignInError::ClickupRefused)));
    }

    #[tokio::test]
    async fn keeps_the_session_token_in_the_keyring() {
        let gateway = MockServer::start().await;
        start_session(&gateway).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;
        let store = MemoryStore::holding(None);

        let _ = sign_in_keeping_token_in(&gateway, store.clone()).await;

        assert_eq!(store.session_token().as_deref(), Some(SESSION_TOKEN));
    }

    #[tokio::test]
    async fn signs_in_when_the_keyring_is_unavailable() {
        let gateway = MockServer::start().await;
        start_session(&gateway).await;
        let user = r#"{"user": {"id": 123, "username": "John Doe"}}"#;
        answer_session_request(&gateway, "/v2/user", user).await;

        let signed_in = sign_in_keeping_token_in(&gateway, MemoryStore::unavailable()).await;

        assert!(signed_in.is_ok());
    }

    #[tokio::test]
    async fn keeps_nothing_when_the_gateway_refuses_the_personal_api_token() {
        let gateway = MockServer::start().await;
        let refused = json(
            401,
            r#"{"err": "Not signed in to the Gateway", "ECODE": "GATEWAY_UNAUTHORIZED"}"#,
        );
        answer_sign_in(&gateway, refused).await;
        let store = MemoryStore::holding(None);

        let _ = sign_in_keeping_token_in(&gateway, store.clone()).await;

        assert_eq!(store.session_token(), None);
    }

    #[tokio::test]
    async fn rejects_a_personal_api_token_the_gateway_refuses() {
        let gateway = MockServer::start().await;
        let refused = json(
            401,
            r#"{"err": "Not signed in to the Gateway", "ECODE": "GATEWAY_UNAUTHORIZED"}"#,
        );
        answer_sign_in(&gateway, refused).await;

        let signed_in = sign_in_to(&gateway).await;

        assert!(matches!(signed_in, Err(SignInError::RejectedToken)));
    }

    #[tokio::test]
    async fn fails_to_reach_a_gateway_that_does_not_answer() {
        let signed_in =
            check_personal_api_token(PERSONAL_API_TOKEN.to_owned(), unreachable_url(), None).await;

        assert!(matches!(
            signed_in,
            Err(SignInError::Clickup(Error::Transport(_)))
        ));
    }
}
