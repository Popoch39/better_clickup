//! How long a Session lasts: until the configured lifetime has passed since its last use. Expired
//! Sessions are purged with their ClickUp credential.

use std::sync::Weak;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::time::MissedTickBehavior;

use crate::state::AppState;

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

/// Deletes every expired Session with its ClickUp credential. A failure is logged and left to the
/// next purge.
async fn purge(state: &AppState) {
    let earliest_live_use = earliest_live_use(SystemTime::now(), state.session_lifetime);
    match state.store.delete_expired_sessions(earliest_live_use).await {
        Ok(purged) => tracing::debug!(purged, "purged the expired Sessions"),
        Err(error) => tracing::error!(%error, "could not purge the expired Sessions"),
    }
}
