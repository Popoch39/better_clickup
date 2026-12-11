//! What every route of the Gateway shares.

use std::time::Duration;

use crate::cipher::CredentialCipher;
use crate::oauth::OAuthSignIns;
use crate::push::Push;
use crate::rate_limit::SessionRateLimiter;
use crate::store::Store;

/// The state shared by the routes of one Gateway.
pub(crate) struct AppState {
    pub(crate) store: Store,
    pub(crate) cipher: CredentialCipher,
    /// The HTTP client requests are forwarded to ClickUp with.
    pub(crate) http: reqwest::Client,
    pub(crate) clickup_base_url: String,
    /// How long a Session lasts after its last use.
    pub(crate) session_lifetime: Duration,
    pub(crate) push: Push,
    pub(crate) rate_limiter: SessionRateLimiter,
    pub(crate) oauth: OAuthSignIns,
}

impl AppState {
    /// A client of ClickUp that acts with `credential`, a credential of the store once opened.
    ///
    /// The store keeps each credential in the form ClickUp takes it as an `Authorization` value
    /// (raw for a Personal API Token, `Bearer` for an Access Token), so it is sent as it is.
    pub(crate) fn clickup_client(
        &self,
        credential: &str,
    ) -> Result<clickup::Client, clickup::Error> {
        clickup::Client::with_personal_api_token(credential, Some(&self.clickup_base_url))
    }
}
