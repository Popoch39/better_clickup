//! Signing in, from a credential to its Authorized User: through ClickUp OAuth, where the
//! browser comes back with a code to exchange for an Access Token, or with a Personal API Token.

use std::io;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp};

use crate::services::{CallbackListener, CredentialStore, keep_credential};

/// How a sign-in gets its credential.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    /// The user authorizes the OAuth App in the browser.
    OAuth,
    /// The user gives a Personal API Token.
    PersonalApiToken,
    /// The credential kept in the system keyring by an earlier launch.
    StoredCredential,
}

/// Why a sign-in failed.
#[derive(Debug)]
pub enum SignInError {
    /// The redirect of the authorization could not be listened for, such as when another
    /// program holds the port.
    Listen(io::Error),
    /// The browser came back without a code: the user did not authorize the OAuth App.
    Denied,
    /// No OAuth App is configured to sign in through.
    OAuthUnavailable,
    /// ClickUp rejected the Personal API Token.
    RejectedToken,
    /// A call to ClickUp failed.
    Clickup(Error),
    /// ClickUp no longer accepts the credential of the Session.
    SessionEnded,
}

impl From<Error> for SignInError {
    fn from(error: Error) -> Self {
        Self::Clickup(error)
    }
}

/// Waits for the user to authorize `app` in the browser, exchanges the code ClickUp sends back
/// for an Access Token, and fetches the Authorized User of that token. Runs on the tokio runtime.
///
/// `state` is the one the authorization page was opened with. `base_url` replaces the public
/// ClickUp API root, for a simulated server. The Access Token is kept in `credential_store`, when
/// there is one, for the next launch.
pub async fn authorize(
    app: Arc<OAuthApp>,
    listener: CallbackListener,
    state: String,
    base_url: Option<String>,
    credential_store: Option<Arc<dyn CredentialStore>>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let code = listener.wait_for_code(&state).await?;
    let access_token = app.exchange_code(&code, base_url.as_deref()).await?;
    let authorization = format!("Bearer {access_token}");
    let client = Client::with_authorization(&authorization, base_url.as_deref())?;
    let user = client.authorized_user().await?;
    keep(credential_store, authorization).await;
    Ok((user, client))
}

/// Checks a Personal API Token by fetching its Authorized User. Runs on the tokio runtime.
///
/// `base_url` replaces the public ClickUp API root, for a simulated server. The token is kept in
/// `credential_store`, when there is one, for the next launch.
pub async fn check_personal_api_token(
    token: String,
    base_url: Option<String>,
    credential_store: Option<Arc<dyn CredentialStore>>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let client =
        Client::with_personal_api_token(&token, base_url.as_deref()).map_err(token_check_error)?;
    let user = client.authorized_user().await.map_err(token_check_error)?;
    keep(credential_store, token).await;
    Ok((user, client))
}

/// Keeps `credential` in `store`, when there is one, for the next launch.
async fn keep(store: Option<Arc<dyn CredentialStore>>, credential: String) {
    if let Some(store) = store {
        keep_credential(store, credential).await;
    }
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
    const ACCESS_TOKEN: &str = "TESTACCESSTOKEN";
    const APP_STATE: &str = "0123456789abcdef0123456789abcdef";
    const CODE: &str = "TESTCODE";

    fn json(status: u16, body: &str) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
    }

    fn john_doe() -> ResponseTemplate {
        json(200, r#"{"user": {"id": 123, "username": "John Doe"}}"#)
    }

    fn refusal() -> ResponseTemplate {
        json(401, r#"{"err": "Token invalid", "ECODE": "OAUTH_025"}"#)
    }

    /// ClickUp answers `response` to the Authorized User asked with `authorization`.
    async fn answer_authorized_user(
        clickup: &MockServer,
        authorization: &str,
        response: ResponseTemplate,
    ) {
        Mock::given(method("GET"))
            .and(path("/v2/user"))
            .and(header("Authorization", authorization))
            .respond_with(response)
            .mount(clickup)
            .await;
    }

    /// ClickUp exchanges [`CODE`] for [`ACCESS_TOKEN`].
    async fn grant_access_token(clickup: &MockServer) {
        Mock::given(method("POST"))
            .and(path("/v2/oauth/token"))
            .and(body_string(format!(
                r#"{{"client_id":"client","client_secret":"secret","code":"{CODE}"}}"#
            )))
            .respond_with(json(
                200,
                &format!(r#"{{"access_token":"{ACCESS_TOKEN}"}}"#),
            ))
            .mount(clickup)
            .await;
    }

    async fn check_token_keeping_it_in(
        clickup: &MockServer,
        store: Arc<MemoryStore>,
    ) -> Result<(AuthorizedUser, Client), SignInError> {
        check_personal_api_token(
            PERSONAL_API_TOKEN.to_owned(),
            Some(clickup.uri()),
            Some(store),
        )
        .await
    }

    /// Waits for the browser on a listener of its own, while the browser comes back to it with
    /// `query`, and gives the outcome of the OAuth sign-in against `clickup`, keeping the
    /// credential in `store`.
    async fn authorize_keeping_token_in(
        clickup: &MockServer,
        query: &str,
        store: Arc<MemoryStore>,
    ) -> Result<(AuthorizedUser, Client), SignInError> {
        let listener = CallbackListener::bind_to(0).expect("a local port is free");
        let back_to_app = format!("{}?{query}", listener.redirect_uri());
        let signing_in = tokio::spawn(authorize(
            Arc::new(OAuthApp::new("client", "secret")),
            listener,
            APP_STATE.to_owned(),
            Some(clickup.uri()),
            Some(store),
        ));
        reqwest::get(back_to_app)
            .await
            .expect("the listener answers");
        signing_in.await.expect("the sign-in does not panic")
    }

    /// The URL of a local port nothing listens on.
    fn unreachable_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        format!("http://{address}")
    }

    #[tokio::test]
    async fn signs_in_with_a_personal_api_token() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, PERSONAL_API_TOKEN, john_doe()).await;

        let signed_in = check_token_keeping_it_in(&clickup, MemoryStore::holding(None)).await;

        let username = signed_in.ok().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn keeps_the_personal_api_token_in_the_keyring() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, PERSONAL_API_TOKEN, john_doe()).await;
        let store = MemoryStore::holding(None);

        let _ = check_token_keeping_it_in(&clickup, store.clone()).await;

        assert_eq!(store.credential().as_deref(), Some(PERSONAL_API_TOKEN));
    }

    #[tokio::test]
    async fn signs_in_when_the_keyring_is_unavailable() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, PERSONAL_API_TOKEN, john_doe()).await;

        let signed_in = check_token_keeping_it_in(&clickup, MemoryStore::unavailable()).await;

        assert!(signed_in.is_ok());
    }

    #[tokio::test]
    async fn rejects_a_personal_api_token_clickup_refuses() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, PERSONAL_API_TOKEN, refusal()).await;

        let signed_in = check_token_keeping_it_in(&clickup, MemoryStore::holding(None)).await;

        assert!(matches!(signed_in, Err(SignInError::RejectedToken)));
    }

    #[tokio::test]
    async fn keeps_nothing_when_clickup_refuses_the_personal_api_token() {
        let clickup = MockServer::start().await;
        answer_authorized_user(&clickup, PERSONAL_API_TOKEN, refusal()).await;
        let store = MemoryStore::holding(None);

        let _ = check_token_keeping_it_in(&clickup, store.clone()).await;

        assert_eq!(store.credential(), None);
    }

    #[tokio::test]
    async fn an_unreachable_clickup_fails_the_token_check() {
        let signed_in =
            check_personal_api_token(PERSONAL_API_TOKEN.to_owned(), Some(unreachable_url()), None)
                .await;

        assert!(matches!(
            signed_in,
            Err(SignInError::Clickup(Error::Transport(_)))
        ));
    }

    #[tokio::test]
    async fn signs_in_with_the_access_token_of_an_oauth_sign_in() {
        let clickup = MockServer::start().await;
        grant_access_token(&clickup).await;
        answer_authorized_user(&clickup, &format!("Bearer {ACCESS_TOKEN}"), john_doe()).await;

        let query = format!("code={CODE}&state={APP_STATE}");
        let signed_in =
            authorize_keeping_token_in(&clickup, &query, MemoryStore::holding(None)).await;

        let username = signed_in.ok().map(|(user, _)| user.username);
        assert_eq!(username.as_deref(), Some("John Doe"));
    }

    #[tokio::test]
    async fn keeps_the_access_token_of_an_oauth_sign_in_in_the_keyring() {
        let clickup = MockServer::start().await;
        grant_access_token(&clickup).await;
        answer_authorized_user(&clickup, &format!("Bearer {ACCESS_TOKEN}"), john_doe()).await;
        let store = MemoryStore::holding(None);

        let query = format!("code={CODE}&state={APP_STATE}");
        let _ = authorize_keeping_token_in(&clickup, &query, store.clone()).await;

        let expected = format!("Bearer {ACCESS_TOKEN}");
        assert_eq!(store.credential(), Some(expected));
    }

    #[tokio::test]
    async fn a_browser_back_without_a_code_denies_the_oauth_sign_in() {
        let clickup = MockServer::start().await;

        let query = format!("state={APP_STATE}");
        let signed_in =
            authorize_keeping_token_in(&clickup, &query, MemoryStore::holding(None)).await;

        assert!(matches!(signed_in, Err(SignInError::Denied)));
    }
}
