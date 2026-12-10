//! Signing in through ClickUp OAuth: the page where a user authorizes the OAuth App, and the
//! exchange of the code that page hands back for an Access Token.

use reqwest::Url;
use reqwest::header::CONTENT_TYPE;

use crate::client::{DEFAULT_BASE_URL, http_client, read};
use crate::error::Error;
use crate::wire;

/// The ClickUp page where a user authorizes an OAuth App.
const AUTHORIZATION_PAGE: &str = "https://app.clickup.com/api";

/// The OAuth App that identifies this client to ClickUp: the client id and the client secret
/// ClickUp gave when it was created.
///
/// It has no `Debug`, so the client secret cannot end up in a log.
pub struct OAuthApp {
    client_id: String,
    client_secret: String,
}

impl OAuthApp {
    /// An OAuth App from its client id and client secret.
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
        }
    }

    /// The ClickUp page where the user authorizes this OAuth App. ClickUp then sends the
    /// browser to `redirect_uri` with a `code`, and with `state` as given here.
    pub fn authorization_url(&self, redirect_uri: &str, state: &str) -> String {
        let parameters = [
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("state", state),
        ];
        Url::parse_with_params(AUTHORIZATION_PAGE, parameters)
            .expect("the authorization page is a valid URL")
            .into()
    }

    /// Exchanges the `code` ClickUp sent to the redirect URI for an Access Token.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Unauthorized`] when ClickUp refuses the code or the OAuth App.
    pub async fn exchange_code(&self, code: &str, base_url: Option<&str>) -> Result<String, Error> {
        let request = wire::TokenRequest {
            client_id: &self.client_id,
            client_secret: &self.client_secret,
            code,
        };
        let body = serde_json::to_vec(&request).expect("a token request always serializes");
        let url = format!("{}/v2/oauth/token", base_url.unwrap_or(DEFAULT_BASE_URL));
        let response = http_client()?
            .post(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
            .map_err(Error::Transport)?;
        let token: wire::TokenResponse = read(response).await?;
        Ok(token.access_token)
    }
}
