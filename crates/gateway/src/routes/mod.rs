//! The routes of the Gateway: its own (signing in), and the ones that mirror ClickUp API v2.

mod error;
mod forward;
mod session;
mod sign_in;
mod sign_out;

use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

/// The router of a Gateway around its shared state.
pub(crate) fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/sign-in/personal-api-token",
            post(sign_in::with_personal_api_token),
        )
        .route("/sign-out", post(sign_out::sign_out))
        .route("/v2/user", get(forward::to_clickup))
        .with_state(state)
}
