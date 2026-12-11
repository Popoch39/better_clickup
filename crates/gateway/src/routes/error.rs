//! The failures a route answers with, in the shape of ClickUp's errors so that the client reads
//! them as it reads ClickUp's.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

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
        let (status, err, ecode) = match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "Not signed in to the Gateway",
                "GATEWAY_UNAUTHORIZED",
            ),
            Self::BadGateway => (
                StatusCode::BAD_GATEWAY,
                "ClickUp could not be reached",
                "GATEWAY_BAD_GATEWAY",
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "The Gateway failed",
                "GATEWAY_INTERNAL",
            ),
            Self::PushUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The Gateway cannot push Change notices: it has no public URL",
                "GATEWAY_PUSH_UNAVAILABLE",
            ),
        };
        (status, Json(ErrorBody { err, ecode })).into_response()
    }
}
