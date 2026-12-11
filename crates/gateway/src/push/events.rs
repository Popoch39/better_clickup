//! The ClickUp events a webhook delivers, and the kind of Change notice each makes.

use clickup::ChangeKind;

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

/// The kind of change the ClickUp event `event` tells of, unless it is not one of
/// [`WEBHOOK_EVENTS`].
pub(crate) fn kind_of_event(event: &str) -> Option<ChangeKind> {
    match event {
        "taskCreated" => Some(ChangeKind::TaskCreated),
        "taskUpdated" => Some(ChangeKind::TaskChanged),
        "taskDeleted" => Some(ChangeKind::TaskDeleted),
        "taskMoved" => Some(ChangeKind::TaskMoved),
        "taskCommentPosted" => Some(ChangeKind::CommentPosted),
        "taskCommentUpdated" => Some(ChangeKind::CommentChanged),
        _ => None,
    }
}
