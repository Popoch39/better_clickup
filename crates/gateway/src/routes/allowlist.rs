//! The ClickUp routes the Gateway forwards: the ones the app uses, and nothing else.

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get};

use super::error::ApiError;
use super::forward;
use crate::state::AppState;

/// The routes of ClickUp API v2 the app uses, each forwarded to the same path of ClickUp.
pub(crate) fn forwarded_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v2/user", get(forward::to_clickup))
        .route("/v2/team", get(forward::to_clickup))
        .route("/v2/team/{workspace_id}/space", get(forward::to_clickup))
        .route("/v2/team/{workspace_id}/task", get(forward::to_clickup))
        .route("/v2/space/{space_id}/folder", get(forward::to_clickup))
        .route("/v2/space/{space_id}/list", get(forward::to_clickup))
        .route("/v2/list/{list_id}", get(forward::to_clickup))
        .route("/v2/list/{list_id}/task", get(forward::to_clickup))
        .route("/v2/list/{list_id}/member", get(forward::to_clickup))
        .route(
            "/v2/task/{task_id}",
            get(forward::to_clickup).put(forward::to_clickup),
        )
        .route(
            "/v2/task/{task_id}/comment",
            get(forward::to_clickup).post(forward::to_clickup),
        )
        .route("/v2/comment/{comment_id}", delete(forward::to_clickup))
}

/// Refuses a route or a method the Gateway does not forward, without reaching ClickUp.
pub(crate) async fn refuse() -> ApiError {
    ApiError::RouteRefused
}
