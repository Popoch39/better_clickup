//! How long a Session lasts: until the configured lifetime has passed since its last use. Expired
//! Sessions are purged with their ClickUp credential.

use std::sync::Weak;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::time::MissedTickBehavior;

use crate::state::AppState;
use crate::webhook_lifecycle;

/// The earliest last use a Session can have and still be live at `now`.
pub(crate) fn earliest_live_use(now: SystemTime, lifetime: Duration) -> SystemTime {
    now.checked_sub(lifetime).unwrap_or(UNIX_EPOCH)
}

/// Purges the expired Sessions of the Gateway of `state` at once, then every `interval`, for as
/// long as that Gateway exists.
pub(crate) fn spawn_purge(state: Weak<AppState>, interval: Duration) {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            let Some(state) = state.upgrade() else {
                break;
            };
            purge(&state).await;
        }
    });
}

/// Deletes every expired Session with its ClickUp credential and retires the webhooks of its
/// user, unless another Session of theirs is live, then deletes at ClickUp every retired webhook, including the ones whose deletion failed
/// before. A failure is logged and left to the next purge.
async fn purge(state: &AppState) {
    let earliest_live_use = earliest_live_use(SystemTime::now(), state.session_lifetime);
    match state.store.delete_expired_sessions(earliest_live_use).await {
        Ok(user_ids) => {
            for user_id in &user_ids {
                webhook_lifecycle::retire_webhooks_of_departed(state, user_id).await;
            }
            tracing::debug!(users = user_ids.len(), "purged the expired Sessions");
        }
        Err(error) => tracing::error!(%error, "could not purge the expired Sessions"),
    }
    webhook_lifecycle::delete_all_retired(state).await;
}
