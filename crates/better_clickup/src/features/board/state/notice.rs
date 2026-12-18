//! The notice the Board view floats over its dock: why ClickUp refused to create a Task, a move
//! or another change of a Task or of its Comments, or that a Task asked for is no longer in the List. It shows until it is closed or hides by itself.

use clickup::Error;
use gpui_kit::Task;

use super::Removal;

/// What a notice tells.
pub enum Notice {
    /// ClickUp refused to move the Task `task_name`, and the move was rolled back.
    MoveRefused { task_name: String, error: Error },
    /// ClickUp refused to change the priority or the assignees of the Task `task_name`, and the
    /// change was rolled back.
    ChangeRefused { task_name: String, error: Error },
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
    /// The Task asked for is no longer in the List `list_name`: deleted, archived or moved.
    TaskGone { list_name: String },
}

/// The last notice, kept while it shows and as it hides.
pub struct ShownNotice {
    pub notice: Notice,
    /// Whether the notice shows; it keeps its text while it hides.
    pub shown: bool,
}

#[derive(Default)]
pub(super) struct Notices {
    last: Option<ShownNotice>,
    /// Hides the last notice after a while; replaced by the next one.
    hide_timer: Option<Task<()>>,
}

impl Notices {
    pub(super) fn last(&self) -> Option<&ShownNotice> {
        self.last.as_ref()
    }

    /// Shows `notice` in place of the last one, until `hide_timer` hides it.
    pub(super) fn show(&mut self, notice: Notice, hide_timer: Task<()>) {
        self.last = Some(ShownNotice {
            notice,
            shown: true,
        });
        self.hide_timer = Some(hide_timer);
    }

    /// Hides the last notice, and returns whether it was shown.
    pub(super) fn hide(&mut self) -> bool {
        match self.last.as_mut().filter(|last| last.shown) {
            Some(last) => {
                last.shown = false;
                true
            }
            None => false,
        }
    }
}
