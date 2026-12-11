//! The routes of the Gateway: its own (signing in), and the ones that mirror ClickUp API v2.

mod allowlist;
mod error;
mod forward;
mod rate_limit;
mod session;
mod sign_in;

use std::sync::Arc;

use axum::Router;
use axum::routing::post;

use crate::state::AppState;

/// The router of a Gateway around its shared state.
pub(crate) fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/sign-in/personal-api-token",
            post(sign_in::with_personal_api_token),
        )
        .merge(allowlist::forwarded_routes())
        .fallback(allowlist::refuse)
        .method_not_allowed_fallback(allowlist::refuse)
        .with_state(state)
}
