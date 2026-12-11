//! The Task whose summary the drawer shows, and its Comments as far as they are loaded, with
//! those the user posts or deletes.

use std::time::SystemTime;

use clickup::{Comment, Error, PostedComment, User};
use gpui_kit::Task;

use super::comment_changes::CommentChanges;

pub(super) struct TaskSelection {
    /// The Task whose summary the drawer shows.
    task_id: Option<String>,
    /// The Comments of the selected Task, or of the last one once the drawer closes.
    comments: CommentsState,
    /// The load of the Comments in flight. Selecting another Task replaces it, which discards
    /// the older result.
    comments_load: Option<Task<()>>,
    /// The Comments posted or being deleted, shown before ClickUp answers.
    changes: CommentChanges,
}

/// The Comments of the selected Task, as far as they are loaded.
pub enum CommentsState {
    Loading,
    Loaded(Vec<Comment>),
    Failed(Error),
}

impl TaskSelection {
    pub(super) fn new() -> Self {
        Self {
            task_id: None,
            comments: CommentsState::Loading,
            comments_load: None,
            changes: CommentChanges::default(),
        }
    }

    pub(super) fn task_id(&self) -> Option<&str> {
        self.task_id.as_deref()
    }

    pub(super) fn comments(&self) -> &CommentsState {
        &self.comments
    }

    /// Selects the Task `task_id`, and returns whether it was not selected already.
    pub(super) fn select(&mut self, task_id: &str) -> bool {
        if self.task_id.as_deref() == Some(task_id) {
            return false;
        }
        self.task_id = Some(task_id.to_owned());
        true
    }

    /// Selects no Task, and stops loading the Comments no longer shown. Keeps the Comments, which
    /// the drawer still shows as it slides out. Returns whether a Task was selected.
    pub(super) fn close(&mut self) -> bool {
        if self.task_id.take().is_none() {
            return false;
        }
        self.comments_load = None;
        true
    }

    /// Notes that `load` loads the Comments of the selected Task, in place of a load in flight.
    pub(super) fn load_comments(&mut self, load: Task<()>) {
        self.comments = CommentsState::Loading;
        self.comments_load = Some(load);
        self.changes.forget_pending();
    }

    /// Whether the Comment `comment_id` was posted here and ClickUp has not answered yet.
    pub(super) fn is_sending(&self, comment_id: &str) -> bool {
        self.changes.is_sending(comment_id)
    }

    /// Whether the Comment `comment_id` is being deleted.
    pub(super) fn is_deleting(&self, comment_id: &str) -> bool {
        self.changes.is_deleting(comment_id)
    }

    /// Shows `text`, by `author`, after the loaded Comments of the selected Task, as sending.
    /// Returns that Task and the local id of the Comment, or none while the Comments are not
    /// loaded.
    pub(super) fn post_comment(&mut self, author: &User, text: &str) -> Option<(String, String)> {
        let task_id = self.task_id.clone()?;
        let CommentsState::Loaded(comments) = &mut self.comments else {
            return None;
        };
        let local_id = self.changes.post(comments, author, text, SystemTime::now());
        Some((task_id, local_id))
    }

    /// Takes in ClickUp's answer to the Comment posted as `local_id` on the Task `task_id`,
    /// `None` when it refused it. Comments of another Task, or loading again, are left as they
    /// are.
    pub(super) fn finish_post(
        &mut self,
        task_id: &str,
        local_id: &str,
        answer: Option<PostedComment>,
    ) {
        if let Some(comments) =
            loaded_comments_of(self.task_id.as_deref(), &mut self.comments, task_id)
        {
            self.changes.posted(comments, local_id, answer);
        }
    }

    /// Starts deleting the Comment `comment_id` of the selected Task, and returns that Task.
    /// None for a Comment not shown, sending, or already being deleted.
    pub(super) fn start_delete(&mut self, comment_id: &str) -> Option<String> {
        let task_id = self.task_id.clone()?;
        let CommentsState::Loaded(comments) = &self.comments else {
            return None;
        };
        self.changes
            .start_delete(comments, comment_id)
            .then_some(task_id)
    }

    /// Takes in ClickUp's answer to the deletion of the Comment `comment_id` of the Task
    /// `task_id`: whether it was `deleted`.
    pub(super) fn finish_delete(&mut self, task_id: &str, comment_id: &str, deleted: bool) {
        let mut elsewhere = Vec::new();
        let comments = loaded_comments_of(self.task_id.as_deref(), &mut self.comments, task_id)
            .unwrap_or(&mut elsewhere);
        self.changes.finish_delete(comments, comment_id, deleted);
    }

    /// Puts `newest`, the newest Comments of the Task `task_id`, among the loaded Comments of the
    /// selected Task, and returns whether that changed them. Comments of another Task, or not
    /// loaded yet, are left as they are.
    pub(super) fn refresh_comments(&mut self, task_id: &str, newest: Vec<Comment>) -> bool {
        if self.task_id.as_deref() != Some(task_id) {
            return false;
        }
        match &mut self.comments {
            CommentsState::Loaded(comments) => self.changes.merge_newest(comments, newest),
            CommentsState::Loading | CommentsState::Failed(_) => false,
        }
    }

    /// The selected Task, while its Comments are loaded: the newest of them are read again on
    /// each cycle of the Refresh.
    pub(super) fn task_with_comments(&self) -> Option<&str> {
        match self.comments {
            CommentsState::Loaded(_) => self.task_id(),
            CommentsState::Loading | CommentsState::Failed(_) => None,
        }
    }

    pub(super) fn finish_comments(&mut self, result: Result<Vec<Comment>, Error>) {
        self.comments = match result {
            Ok(mut comments) => {
                self.changes.without_deleted(&mut comments);
                CommentsState::Loaded(comments)
            }
            Err(error) => CommentsState::Failed(error),
        };
    }
}

/// `comments`, while they are loaded and those of the Task `task_id`, the `selected` one.
fn loaded_comments_of<'a>(
    selected: Option<&str>,
    comments: &'a mut CommentsState,
    task_id: &str,
) -> Option<&'a mut Vec<Comment>> {
    if selected != Some(task_id) {
        return None;
    }
    match comments {
        CommentsState::Loaded(comments) => Some(comments),
        CommentsState::Loading | CommentsState::Failed(_) => None,
    }
}
