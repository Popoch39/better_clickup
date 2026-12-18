//! The deletion of a Comment, taken off the Activity of its Task, until its Undo toast closes and
//! ClickUp is asked to delete it (ADR 0011).

use std::sync::Arc;

use clickup::{Client, Comment};

/// A Comment taken off the Activity of its Task, which ClickUp is asked to delete once its Undo
/// toast closes.
pub struct CommentDeletion {
    list_id: String,
    task_id: String,
    /// The Comment as the Activity had it, to put it back in its place.
    comment: Comment,
    /// The client of the Session the Comment was taken off in.
    client: Arc<Client>,
}

impl CommentDeletion {
    /// The Comment `comment` of the Task `task_id` of the List `list_id`, to delete through
    /// `client`.
    pub fn new(list_id: &str, task_id: &str, comment: Comment, client: Arc<Client>) -> Self {
        Self {
            list_id: list_id.to_owned(),
            task_id: task_id.to_owned(),
            comment,
            client,
        }
    }

    pub fn comment(&self) -> &Comment {
        &self.comment
    }

    pub(super) fn client(&self) -> Arc<Client> {
        Arc::clone(&self.client)
    }

    /// That the deletion is over: the Comment comes back when `restored`.
    pub(super) fn ended(self, restored: bool) -> CommentDeletionEnded {
        CommentDeletionEnded {
            list_id: self.list_id,
            task_id: self.task_id,
            comment: self.comment,
            restored,
        }
    }
}

/// That the deletion of a Comment is over, for the board of its List: ClickUp deleted it, or it
/// comes back, undone or refused by ClickUp.
pub struct CommentDeletionEnded {
    pub list_id: String,
    pub task_id: String,
    pub comment: Comment,
    /// Whether the Comment comes back to the Activity of its Task.
    pub restored: bool,
}
