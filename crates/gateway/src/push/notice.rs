//! Change notices, and the ClickUp events they come from.

use serde::Serialize;

/// The ClickUp events a webhook delivers: the ones a Change notice is made of. ClickUp sends
/// `taskUpdated` for any change of a Task, including the ones a more specific event tells of.
pub(crate) const WEBHOOK_EVENTS: [&str; 6] = [
    "taskCreated",
    "taskUpdated",
    "taskDeleted",
    "taskMoved",
    "taskCommentPosted",
    "taskCommentUpdated",
];

/// A Task or a Comment changed in ClickUp: what happened and to which Task, never the content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ChangeNotice {
    pub(crate) kind: ChangeKind,
    pub(crate) task_id: String,
}

/// What a Change notice says happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChangeKind {
    TaskCreated,
    TaskChanged,
    TaskDeleted,
    TaskMoved,
    CommentPosted,
    CommentChanged,
}

impl ChangeKind {
    /// The kind of change the ClickUp event `event` tells of, unless it is not one of
    /// [`WEBHOOK_EVENTS`].
    pub(crate) fn of_event(event: &str) -> Option<Self> {
        match event {
            "taskCreated" => Some(Self::TaskCreated),
            "taskUpdated" => Some(Self::TaskChanged),
            "taskDeleted" => Some(Self::TaskDeleted),
            "taskMoved" => Some(Self::TaskMoved),
            "taskCommentPosted" => Some(Self::CommentPosted),
            "taskCommentUpdated" => Some(Self::CommentChanged),
            _ => None,
        }
    }
}
