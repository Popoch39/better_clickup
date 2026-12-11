//! Pushing Change notices: the streams open on the Gateway, and what a webhook delivery from
//! ClickUp becomes on them.

mod deliveries;
mod events;
pub(crate) mod signature;
mod streams;

use std::sync::PoisonError;
use std::time::Duration;

use clickup::ChangeKind;
use deliveries::DeliveryLog;

pub(crate) use events::{WEBHOOK_EVENTS, kind_of_event};
pub(crate) use streams::Streams;

/// The route ClickUp delivers webhooks to, under the public URL of the Gateway.
pub(crate) const WEBHOOK_PATH: &str = "/webhooks/clickup";

/// What pushing Change notices needs, shared by the routes.
pub(crate) struct Push {
    /// The public URL of the Gateway; without one nothing is pushed.
    public_url: Option<String>,
    /// How long a stream stays silent before a keep-alive is sent on it.
    pub(crate) keep_alive_interval: Duration,
    /// The streams open, to fan Change notices out to.
    pub(crate) streams: Streams,
    /// Held while a webhook is registered, so that two streams opened at once for the same user
    /// and Workspace do not both create one.
    pub(crate) registration: tokio::sync::Mutex<()>,
    deliveries: std::sync::Mutex<DeliveryLog>,
}

impl Push {
    pub(crate) fn new(public_url: Option<String>, keep_alive_interval: Duration) -> Self {
        Self {
            public_url,
            keep_alive_interval,
            streams: Streams::default(),
            registration: tokio::sync::Mutex::new(()),
            deliveries: std::sync::Mutex::default(),
        }
    }

    /// Whether the changes `change_ids` delivered by `webhook_id` are due a notice of `kind`,
    /// which they will not be again (see [`DeliveryLog::record`]).
    pub(crate) fn is_due(&self, webhook_id: &str, kind: ChangeKind, change_ids: &[String]) -> bool {
        self.deliveries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .record(webhook_id, kind, change_ids)
    }

    /// Where ClickUp is to deliver webhooks, or `None` when the Gateway has no public URL.
    pub(crate) fn webhook_endpoint(&self) -> Option<String> {
        let public_url = self.public_url.as_deref()?;
        Some(format!(
            "{}{WEBHOOK_PATH}",
            public_url.trim_end_matches('/')
        ))
    }
}
