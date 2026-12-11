//! The routes of the Gateway: its own (signing in), and the ones that mirror ClickUp API v2.

mod change_notices;
mod error;
mod forward;
mod session;
mod sign_in;
mod webhook_delivery;

use std::sync::Arc;

use axum::Router;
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
        .route("/v2/user", get(forward::to_clickup))
        .route(
            "/workspaces/{workspace_id}/change-notices",
            get(change_notices::open),
        )
        .route(WEBHOOK_PATH, post(webhook_delivery::receive))
        .with_state(state)
}
