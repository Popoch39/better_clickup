//! Payloads of a List: its Statuses.

use serde::Deserialize;

use super::OrderIndex;
use crate::model::{Status, StatusKind};

/// Body of `GET /v2/list/{list_id}`, of which only the Statuses are read.
#[derive(Deserialize)]
pub(crate) struct ListEnvelope {
    #[serde(default)]
    pub(crate) statuses: Vec<WireStatus>,
}

/// A Status, as a List lists it and as a Task carries it.
#[derive(Deserialize, Clone)]
pub(crate) struct WireStatus {
    #[serde(rename = "status")]
    pub(crate) name: String,
    color: Option<String>,
    orderindex: Option<OrderIndex>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl WireStatus {
    /// Place of the Status in the order of its List; one without a place comes last.
    pub(crate) fn order_index(&self) -> f64 {
        OrderIndex::value_or_last(self.orderindex.as_ref())
    }
}

impl From<WireStatus> for Status {
    fn from(status: WireStatus) -> Self {
        // The `type` of a Status has no documented set of values: any other reads as custom.
        let kind = match status.kind.as_deref() {
            Some("open") => StatusKind::Open,
            Some("done") => StatusKind::Done,
            Some("closed") => StatusKind::Closed,
            _ => StatusKind::Custom,
        };
        Self {
            name: status.name,
            color: status.color,
            kind,
        }
    }
}
