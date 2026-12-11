//! The typed errors of the client.

use std::time::SystemTime;

/// Why a call to ClickUp failed.
///
/// No variant carries the Access Token or the client secret, so an error is safe to display.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// ClickUp rejected the credential: the Access Token, or the code and OAuth App it was asked
    /// to exchange.
    #[error("ClickUp rejected the credential")]
    Unauthorized,
    /// ClickUp refused the request because too many were sent.
    #[error("ClickUp rate limit reached")]
    RateLimited {
        /// When the limit resets, from `X-RateLimit-Reset`, when ClickUp says so.
        reset_at: Option<SystemTime>,
    },
    /// ClickUp answered with a failing status that has no variant of its own.
    #[error("ClickUp returned HTTP {status}{}", api_detail(.message.as_deref(), .code.as_deref()))]
    Api {
        /// The HTTP status.
        status: u16,
        /// The `err` message of the body, when there is one.
        message: Option<String>,
        /// The `ECODE` of the body, when there is one.
        code: Option<String>,
    },
    /// The request could not be sent, or the response could not be received.
    #[error("could not reach ClickUp")]
    Transport(#[source] reqwest::Error),
    /// The response body did not have the expected shape.
    #[error("ClickUp sent a response this client does not understand")]
    Decode(#[source] serde_json::Error),
}

/// Why the stream of Change notices could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum ChangeNoticesError {
    /// The Gateway cannot receive webhooks, so it cannot push Change notices: the screen has to
    /// be refreshed another way.
    #[error("the Gateway cannot push Change notices")]
    PushUnavailable,
    /// The request failed as any other would.
    #[error(transparent)]
    Request(#[from] Error),
}

/// The part of an API error message that depends on what the body carried.
fn api_detail(message: Option<&str>, code: Option<&str>) -> String {
    match (message, code) {
        (Some(message), Some(code)) => format!(": {message} ({code})"),
        (Some(detail), None) | (None, Some(detail)) => format!(": {detail}"),
        (None, None) => String::new(),
    }
}
