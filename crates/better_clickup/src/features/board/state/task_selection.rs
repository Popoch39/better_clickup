//! The Task whose summary the drawer shows, and its Comments as far as they are loaded.

use clickup::{Comment, Error};
use gpui_kit::Task;

use crate::features::board::remote_change::apply_newest_comments;

pub(super) struct TaskSelection {
    /// The Task whose summary the drawer shows.
    task_id: Option<String>,
    /// The Comments of the selected Task, or of the last one once the drawer closes.
    comments: CommentsState,
    /// The load of the Comments in flight. Selecting another Task replaces it, which discards
    /// the older result.
    comments_load: Option<Task<()>>,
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
    }

    /// Puts `newest`, the newest Comments of the Task `task_id`, among the loaded Comments of the
    /// selected Task, and returns whether that changed them. Comments of another Task, or not
    /// loaded yet, are left as they are.
    pub(super) fn refresh_comments(&mut self, task_id: &str, newest: Vec<Comment>) -> bool {
        if self.task_id.as_deref() != Some(task_id) {
            return false;
        }
        match &mut self.comments {
            CommentsState::Loaded(comments) => apply_newest_comments(comments, newest),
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
            Ok(comments) => CommentsState::Loaded(comments),
            Err(error) => CommentsState::Failed(error),
        };
    }
}
