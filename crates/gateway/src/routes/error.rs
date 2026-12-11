//! The failures a route answers with, in the shape of ClickUp's errors so that the client reads
//! them as it reads ClickUp's.

use std::fmt::Display;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// The header ClickUp gives the end of a rate limit in, as a Unix time in seconds.
const RATE_LIMIT_RESET: HeaderName = HeaderName::from_static("x-ratelimit-reset");

/// Why the Gateway refused or could not serve a request.
#[derive(Debug)]
pub(crate) enum ApiError {
    /// The Session Token is missing or unknown, or ClickUp refused the credential to sign in
    /// with.
    Unauthorized,
    /// ClickUp could not be reached, or answered signing in with an unexpected failure.
    BadGateway,
    /// The Gateway failed on its own side: its store, or a credential it cannot decrypt.
    Internal,
    /// The Gateway has no public URL, so it cannot receive webhooks nor push Change notices.
    PushUnavailable,
    /// The route or the method is not one the Gateway forwards.
    RouteRefused,
    /// The Session reached the Gateway's rate limit, which resets in `resets_in`.
    RateLimited { resets_in: Duration },
}

impl ApiError {
    /// For `map_err`: a failure of the Gateway on its own side, logged with what it could not do.
    pub(crate) fn internal<E: Display>(could_not: &'static str) -> impl FnOnce(E) -> Self {
        move |error| {
            tracing::error!(%error, "{could_not}");
            Self::Internal
        }
    }
}

/// A failure of ClickUp on a request the Gateway makes on its own behalf, such as checking a
/// credential or registering a webhook: a rejected credential is unauthorized, any other failure
/// is ClickUp failing the Gateway.
impl From<clickup::Error> for ApiError {
    fn from(error: clickup::Error) -> Self {
        match error {
            clickup::Error::Unauthorized => Self::Unauthorized,
            error => {
                tracing::warn!(%error, "ClickUp failed a request of the Gateway");
                Self::BadGateway
            }
        }
    }
}

/// The body of an error, as ClickUp writes its own.
#[derive(Serialize)]
struct ErrorBody {
    err: &'static str,
    #[serde(rename = "ECODE")]
    ecode: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthorized => error(
                StatusCode::UNAUTHORIZED,
                "Not signed in to the Gateway",
                "GATEWAY_UNAUTHORIZED",
            ),
            Self::BadGateway => error(
                StatusCode::BAD_GATEWAY,
                "ClickUp could not be reached",
                "GATEWAY_BAD_GATEWAY",
            ),
            Self::Internal => error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The Gateway failed",
                "GATEWAY_INTERNAL",
            ),
            Self::PushUnavailable => error(
                StatusCode::SERVICE_UNAVAILABLE,
                "The Gateway cannot push Change notices: it has no public URL",
                "GATEWAY_PUSH_UNAVAILABLE",
            ),
            Self::RouteRefused => error(
                StatusCode::NOT_FOUND,
                "The Gateway does not forward this route",
                "GATEWAY_ROUTE_REFUSED",
            ),
            Self::RateLimited { resets_in } => (
                [(RATE_LIMIT_RESET, reset_time(resets_in))],
                error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "The Session reached the rate limit of the Gateway",
                    "GATEWAY_RATE_LIMITED",
                ),
            )
                .into_response(),
        }
    }
}

/// An answer with `status` and a ClickUp-shaped error body.
fn error(status: StatusCode, err: &'static str, ecode: &'static str) -> Response {
    (status, Json(ErrorBody { err, ecode })).into_response()
}

/// The Unix time `resets_in` from now, in seconds rounded up, as ClickUp writes the end of its
/// rate limit.
fn reset_time(resets_in: Duration) -> HeaderValue {
    let since_epoch = (SystemTime::now() + resets_in)
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    HeaderValue::from(since_epoch.as_secs() + u64::from(since_epoch.subsec_nanos() > 0))
}
