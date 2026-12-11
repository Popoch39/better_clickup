//! Deleting the webhooks nobody uses: a webhook is retired once no stream of its user and
//! Workspace has been open for the idle delay, then deleted at ClickUp.

use std::collections::{HashMap, HashSet};
use std::sync::Weak;
use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior};

use crate::state::AppState;
use crate::store::StoredWebhook;
use crate::webhook_lifecycle;

/// How many times per idle delay the webhooks are checked: a webhook is deleted at most a
/// fifteenth of the delay late.
const CHECKS_PER_IDLE_DELAY: u32 = 15;
/// The shortest interval between checks, for a very short idle delay.
const SHORTEST_CHECK_INTERVAL: Duration = Duration::from_millis(1);

/// Checks the webhooks of the Gateway of `state` for idleness regularly, for as long as that
/// Gateway exists, and deletes the ones without a stream for `idle_delay`.
pub(crate) fn spawn_idle_check(state: Weak<AppState>, idle_delay: Duration) {
    let interval = (idle_delay / CHECKS_PER_IDLE_DELAY).max(SHORTEST_CHECK_INTERVAL);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut last_streams = LastStreams::default();
        loop {
            ticks.tick().await;
            let Some(state) = state.upgrade() else {
                break;
            };
            retire_idle_webhooks(&state, &mut last_streams, idle_delay).await;
        }
    });
}

/// When each webhook last had a stream open, as far as the checks saw: a webhook first seen
/// without one counts from that check, so that one left by a previous run of the Gateway is kept
/// for the idle delay too.
#[derive(Default)]
struct LastStreams(HashMap<String, Instant>);

impl LastStreams {
    /// How long `webhook_id` has been without a stream at `now`, given whether one is open.
    fn idle_for(&mut self, webhook_id: &str, stream_open: bool, now: Instant) -> Duration {
        let last_stream = self.0.entry(webhook_id.to_owned()).or_insert(now);
        if stream_open {
            *last_stream = now;
        }
        now.duration_since(*last_stream)
    }

    /// Forgets the webhooks no longer recorded.
    fn keep_only(&mut self, webhooks: &[StoredWebhook]) {
        let recorded: HashSet<&str> = webhooks
            .iter()
            .map(|webhook| webhook.webhook_id.as_str())
            .collect();
        self.0
            .retain(|webhook_id, _| recorded.contains(webhook_id.as_str()));
    }
}

/// Retires and deletes at ClickUp every webhook without a stream for `idle_delay`.
async fn retire_idle_webhooks(
    state: &AppState,
    last_streams: &mut LastStreams,
    idle_delay: Duration,
) {
    let webhooks = match state.store.webhooks().await {
        Ok(webhooks) => webhooks,
        Err(error) => {
            tracing::error!(%error, "could not read the webhooks to check for idleness");
            return;
        }
    };
    last_streams.keep_only(&webhooks);
    let now = Instant::now();
    for webhook in &webhooks {
        let stream_open = state
            .push
            .streams
            .is_open(&webhook.user_id, &webhook.workspace_id);
        if last_streams.idle_for(&webhook.webhook_id, stream_open, now) >= idle_delay {
            retire_unless_used(state, webhook).await;
        }
    }
}

/// Retires `webhook` and deletes it at ClickUp, unless a stream opened for it meanwhile. Holding
/// the registration lock keeps a stream that opens now from counting on the webhook.
async fn retire_unless_used(state: &AppState, webhook: &StoredWebhook) {
    let retired = {
        let _registration = state.push.registration.lock().await;
        if state
            .push
            .streams
            .is_open(&webhook.user_id, &webhook.workspace_id)
        {
            return;
        }
        state.store.retire_webhook(&webhook.webhook_id).await
    };
    match retired {
        Ok(retired) => {
            webhook_lifecycle::delete_at_clickup(state, retired.into_iter().collect()).await
        }
        Err(error) => tracing::error!(%error, "could not retire an idle webhook"),
    }
}
