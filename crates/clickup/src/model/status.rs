//! The Statuses of a List: the stages its Tasks can be at.

/// A stage a Task can be at. Each List has its own ordered Statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// Name of the Status, which identifies it within its List.
    pub name: String,
    /// Color of the Status, as ClickUp gives it (a hex code such as `#87909e`).
    pub color: Option<String>,
    /// What kind of stage the Status is.
    pub kind: StatusKind,
}

impl Status {
    /// Whether a Task at this Status counts as done: its Status is of kind done or closed.
    pub fn is_done(&self) -> bool {
        matches!(self.kind, StatusKind::Done | StatusKind::Closed)
    }
}

/// The kind of stage a Status is, which tells where work stands at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    /// Work has not started: the first Status of a List.
    Open,
    /// A Status the List defines in between. ClickUp kinds this client does not know read as
    /// custom.
    Custom,
    /// Work is done.
    Done,
    /// Work is closed: the last Status of a List.
    Closed,
}
