//! Signing in, from a credential to its Authorized User: through ClickUp OAuth, where the
//! browser comes back with a code to exchange for an Access Token, or with a Personal API Token
//! the Gateway exchanges for a Session Token.

use std::io;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp};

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

/// Waits for the user to authorize `app` in the browser, exchanges the code ClickUp sends back
/// for an Access Token, and validates that token by fetching its Authorized User. Runs on the
/// tokio runtime.
///
/// `state` is the one the authorization page was opened with. The exchange and every request
/// after it go to the Gateway at `gateway_url`, which does not run the OAuth exchange yet: this
/// sign-in fails until it does.
pub async fn authorize(
    app: Arc<OAuthApp>,
    listener: CallbackListener,
    state: String,
    gateway_url: String,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let code = listener.wait_for_code(&state).await?;
    let access_token = app.exchange_code(&code, Some(&gateway_url)).await?;
    let client = Client::with_access_token(&access_token, Some(&gateway_url))?;
    let user = client.authorized_user().await?;
    Ok((user, client))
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
    let client = Client::with_session_token(&session_token, &gateway_url)?;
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
