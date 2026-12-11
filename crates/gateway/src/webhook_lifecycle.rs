//! The end of a user's webhooks: retired once they serve nobody, then deleted at ClickUp. A
//! deletion that fails for a reason that may pass is retried by the purge.

use std::time::SystemTime;

use crate::session_lifetime::earliest_live_use;
use crate::state::AppState;
use crate::store::RetiredWebhook;

/// Retires every webhook of `user_id` once a Session of theirs ended, unless another one is
/// still live: its streams go on with the webhooks. Returns the webhooks retired, to delete at
/// ClickUp. A failure of the store is logged and keeps the webhooks: they stay until no stream
/// has used them for the idle delay.
pub(crate) async fn retire_webhooks_of_departed(
    state: &AppState,
    user_id: &str,
) -> Vec<RetiredWebhook> {
    let earliest_live_use = earliest_live_use(SystemTime::now(), state.session_lifetime);
    match state
        .store
        .has_live_session(user_id, earliest_live_use)
        .await
    {
        Ok(false) => retire_webhooks_of(state, user_id).await,
        Ok(true) => Vec::new(),
        Err(error) => {
            tracing::error!(%error, "could not tell whether a user has a live Session");
            Vec::new()
        }
    }
}

/// Retires every webhook of `user_id` and returns them, to delete at ClickUp. The user's streams
/// end, since no webhook feeds them anymore: a client still signed in opens its stream again, which
/// registers a new webhook. A failure of the store is logged: the webhooks then stay until no
/// stream has used them for the idle delay.
async fn retire_webhooks_of(state: &AppState, user_id: &str) -> Vec<RetiredWebhook> {
    let retired = state
        .store
        .retire_webhooks_of(user_id)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "could not retire the webhooks of a user");
            Vec::new()
        });
    state.push.streams.end_streams_of(user_id);
    retired
}

/// Deletes each of `retired` at ClickUp and forgets it, unless the deletion failed for a reason
/// that may pass: that one is left for the purge to retry.
pub(crate) async fn delete_at_clickup(state: &AppState, retired: Vec<RetiredWebhook>) {
    for webhook in retired {
        if delete_one(state, &webhook).await {
            forget(state, &webhook.webhook_id).await;
        }
    }
}

/// Asks ClickUp to delete `webhook` with the credential kept with it, and returns whether trying
/// again could not change the outcome.
async fn delete_one(state: &AppState, webhook: &RetiredWebhook) -> bool {
    let credential = match state.cipher.open(&webhook.sealed_credential) {
        Ok(credential) => credential,
        Err(error) => {
            tracing::error!(%error, "could not decrypt the credential of a retired webhook");
            return true;
        }
    };
    let deleted = match state.clickup_client(&credential) {
        Ok(clickup) => clickup.delete_webhook(&webhook.webhook_id).await,
        Err(error) => Err(error),
    };
    match &deleted {
        Ok(()) => tracing::info!(webhook_id = %webhook.webhook_id, "deleted a webhook at ClickUp"),
        Err(error) => tracing::warn!(%error, "ClickUp did not delete a retired webhook"),
    }
    is_final(&deleted)
}

/// Whether the outcome of a deletion stays the same however often it is retried: a success, or a
/// refusal of ClickUp (a webhook it no longer knows, a credential it no longer accepts).
fn is_final(deleted: &Result<(), clickup::Error>) -> bool {
    deleted
        .as_ref()
        .err()
        .is_none_or(clickup::Error::is_refusal)
}

/// Tries again to delete at ClickUp every webhook retired but not yet deleted.
pub(crate) async fn delete_all_retired(state: &AppState) {
    match state.store.retired_webhooks().await {
        Ok(retired) => delete_at_clickup(state, retired).await,
        Err(error) => tracing::error!(%error, "could not read the retired webhooks"),
    }
}

async fn forget(state: &AppState, webhook_id: &str) {
    if let Err(error) = state.store.forget_retired_webhook(webhook_id).await {
        tracing::error!(%error, "could not forget a webhook deleted at ClickUp");
    }
}
