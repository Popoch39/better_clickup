//! The Tasks of a List.

/// A unit of work that belongs to one List and sits at one Status of that List.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// Identifier of the Task in ClickUp.
    pub id: String,
    /// Name of the Task.
    pub name: String,
    /// Name of the Status the Task is at.
    pub status: String,
    /// Place of the Task in the order ClickUp shows its List in: Tasks with a smaller index
    /// come first. A Task without one comes last.
    pub order_index: f64,
}
