//! The routes of the Gateway: its own (signing in), and the ones that mirror ClickUp API v2.

mod allowlist;
mod change_notices;
mod error;
mod forward;
mod oauth;
mod rate_limit;
mod request_log;
mod session;
mod sign_in;
mod sign_out;
mod webhook_delivery;

use std::sync::Arc;

use axum::Router;
use axum::middleware;
use axum::routing::{get, post};

use crate::push::WEBHOOK_PATH;
use crate::state::AppState;

/// The router of a Gateway around its shared state.
pub(crate) fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route(
            "/sign-in/personal-api-token",
            post(sign_in::with_personal_api_token),
        )
        .route("/sign-in/oauth", get(oauth::start))
        .route("/sign-in/oauth/callback", get(oauth::come_back))
        .route("/sign-in/one-time-code", post(sign_in::with_one_time_code))
        .route("/sign-out", post(sign_out::sign_out))
        .route(
            "/workspaces/{workspace_id}/change-notices",
            get(change_notices::open),
        )
        .route(WEBHOOK_PATH, post(webhook_delivery::receive))
        .merge(allowlist::forwarded_routes())
        .fallback(allowlist::refuse)
        .method_not_allowed_fallback(allowlist::refuse)
        .layer(middleware::from_fn(request_log::log_request))
        .with_state(state)
}
