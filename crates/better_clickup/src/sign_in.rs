//! Signing in, from a credential to its Authorized User: through ClickUp OAuth, where the
//! browser comes back with a code to exchange for an Access Token, or with a Personal API Token.

use std::io;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp};

use crate::oauth_callback::CallbackListener;

/// How a sign-in gets its credential.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    /// The user authorizes the OAuth App in the browser.
    OAuth,
    /// The user gives a Personal API Token.
    PersonalApiToken,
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
/// `state` is the one the authorization page was opened with. `base_url` replaces the public
/// ClickUp API root, for a simulated server.
pub async fn authorize(
    app: Arc<OAuthApp>,
    listener: CallbackListener,
    state: String,
    base_url: Option<String>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let code = listener.wait_for_code(&state).await?;
    let access_token = app.exchange_code(&code, base_url.as_deref()).await?;
    let client = Client::with_access_token(&access_token, base_url.as_deref())?;
    let user = client.authorized_user().await?;
    Ok((user, client))
}

/// Validates a Personal API Token by fetching its Authorized User. Runs on the tokio runtime.
///
/// `base_url` replaces the public ClickUp API root, for a simulated server.
pub async fn check_personal_api_token(
    token: String,
    base_url: Option<String>,
) -> Result<(AuthorizedUser, Client), SignInError> {
    let client =
        Client::with_personal_api_token(&token, base_url.as_deref()).map_err(token_check_error)?;
    let user = client.authorized_user().await.map_err(token_check_error)?;
    Ok((user, client))
}

/// A refusal while checking a Personal API Token is about that token.
fn token_check_error(error: Error) -> SignInError {
    match error {
        Error::Unauthorized => SignInError::RejectedToken,
        error => SignInError::Clickup(error),
    }
}
