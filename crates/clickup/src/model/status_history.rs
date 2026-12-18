//! The Status history of a Task: the Statuses it went through, as ClickUp records them.

use std::time::SystemTime;

/// A Status a Task reached, and when it reached it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusVisit {
    /// Name of the Status, as the List names it.
    pub status: String,
    /// Color of the Status, as ClickUp gives it (a hex code such as `#87909e`).
    pub color: Option<String>,
    /// When the Task reached the Status.
    pub since: SystemTime,
}
