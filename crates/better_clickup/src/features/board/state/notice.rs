//! What the board tells in the toasts of the shell: why ClickUp refused to create a Task, a move
//! or another change of a Task or of its Comments, why a file was not attached, or that a Task
//! asked for is no longer in the List.

use clickup::Error;

use super::{AttachFailure, Removal};

/// What a notice tells.
pub enum Notice {
    /// ClickUp refused to move the Task `task_name`, and the move was rolled back.
    MoveRefused { task_name: String, error: Error },
    /// ClickUp refused to change the priority or the assignees of the Task `task_name`, and the
    /// change was rolled back.
    ChangeRefused { task_name: String, error: Error },
    /// ClickUp refused to change `failed` of the `total` Tasks changed at once from the bulk
    /// bar, or to set them back when `undoing` that change; each refused Task was rolled back.
    BulkChangeRefused {
        failed: usize,
        total: usize,
        undoing: bool,
        error: Error,
    },
    /// ClickUp refused to create the Task `task_name`, which was taken away.
    TaskNotCreated { task_name: String, error: Error },
    /// ClickUp refused to archive or delete the Task `task_name`, which came back.
    TaskNotRemoved {
        task_name: String,
        removal: Removal,
        error: Error,
    },
    /// ClickUp refused the Comment the user posted, which was taken back.
    CommentNotPosted { error: Error },
    /// ClickUp refused the reply the user posted in a thread, which was taken away.
    ReplyNotPosted { error: Error },
    /// ClickUp refused to delete a Comment, which came back.
    CommentNotDeleted { error: Error },
    /// ClickUp refused the edit of a Comment, which got its old text back.
    CommentNotEdited { error: Error },
    /// The file `file_name` could not be attached to a Task.
    FileNotAttached {
        file_name: String,
        failure: AttachFailure,
    },
    /// The system could not open its dialog to pick files.
    FileDialogUnavailable,
    /// The Task asked for is no longer in the List `list_name`: deleted, archived or moved.
    TaskGone { list_name: String },
}
