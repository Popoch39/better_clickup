//! Payloads of the OAuth code exchange.

use serde::{Deserialize, Serialize};

/// Body of `POST /v2/oauth/token`.
#[derive(Serialize)]
pub(crate) struct TokenRequest<'a> {
    pub(crate) client_id: &'a str,
    pub(crate) client_secret: &'a str,
    pub(crate) code: &'a str,
}

/// Body of the answer to `POST /v2/oauth/token`.
#[derive(Deserialize)]
pub(crate) struct TokenResponse {
    pub(crate) access_token: String,
}
