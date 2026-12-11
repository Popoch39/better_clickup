//! Change notices: what the Gateway says when a Task or a Comment changed in ClickUp.

use serde::Serialize;

/// A Task or a Comment changed in ClickUp. The notice names what changed, never its content:
/// read the Task again to see it. It serializes as the Gateway sends it on its stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangeNotice {
    /// What happened.
    pub kind: ChangeKind,
    /// The Task that changed, or the Task of the Comment that changed.
    pub task_id: String,
}

/// What a [`ChangeNotice`] says happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// A Task was created.
    TaskCreated,
    /// A Task changed: its Status, its name, its description or any other property.
    TaskChanged,
    /// A Task was deleted.
    TaskDeleted,
    /// A Task moved to another List.
    TaskMoved,
    /// A Comment was posted on the Task.
    CommentPosted,
    /// A Comment of the Task was edited.
    CommentChanged,
}
