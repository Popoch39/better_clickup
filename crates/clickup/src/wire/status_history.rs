//! Payloads of the Status history of a Task.

use serde::Deserialize;

use super::EpochMillis;
use crate::model::StatusVisit;

/// Body of `GET /v2/task/{task_id}/time_in_status`: the Status the Task is at, and each Status
/// it went through, once each, with when it first reached it.
#[derive(Deserialize)]
pub(crate) struct TimeInStatus {
    current_status: Option<WireStatusTime>,
    #[serde(default)]
    status_history: Vec<WireStatusTime>,
}

/// A Status and the time the Task spent at it.
#[derive(Deserialize)]
struct WireStatusTime {
    status: String,
    color: Option<String>,
    total_time: Option<WireTotalTime>,
}

/// The time a Task spent at a Status: `since` is when it reached it.
#[derive(Deserialize)]
struct WireTotalTime {
    since: Option<EpochMillis>,
}

impl WireStatusTime {
    /// The Status as a visit, unless ClickUp gave no date that reads.
    fn to_visit(&self) -> Option<StatusVisit> {
        let since = self.total_time.as_ref()?.since.as_ref()?.instant()?;
        Some(StatusVisit {
            status: self.status.clone(),
            color: self.color.clone(),
            since,
        })
    }
}

impl TimeInStatus {
    /// The Statuses the Task went through, oldest first, never the same twice in a row.
    ///
    /// ClickUp lists each Status once, with when the Task first reached it, and the current
    /// Status with when it last did: a Task back at a Status it left reached it again then.
    pub(crate) fn into_visits(self) -> Vec<StatusVisit> {
        let mut visits: Vec<StatusVisit> = self
            .status_history
            .iter()
            .filter_map(WireStatusTime::to_visit)
            .collect();
        if let Some(current) = self
            .current_status
            .as_ref()
            .and_then(WireStatusTime::to_visit)
            && !visits.contains(&current)
        {
            visits.push(current);
        }
        visits.sort_by_key(|visit| visit.since);
        visits.dedup_by(|later, earlier| later.status == earlier.status);
        visits
    }
}
