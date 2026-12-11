//! What every route of the Gateway shares.

use std::time::Duration;

use crate::cipher::CredentialCipher;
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
}
