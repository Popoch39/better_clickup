//! The Task whose summary the drawer shows, and its Comments as far as they are loaded, with
//! those the user posts or deletes. The Comments of a Task shown before show again at once when
//! it opens again, while they load again.

use std::collections::HashMap;
use std::time::SystemTime;

use clickup::{Comment, CommentBody, Error, PostedComment, User};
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
    /// The Task whose Comments `comments` holds.
    comments_task: Option<String>,
    /// The Comments of the Tasks shown before, by their id, as they were last shown.
    recalled: HashMap<String, Vec<Comment>>,
    /// The id of the oldest of the newest Comments read: the Comments shown before it are those
    /// the read of the older ones replaces.
    newest_from: Option<String>,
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
            comments_task: None,
            recalled: HashMap::new(),
            newest_from: None,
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

    /// Notes that `load` loads the older Comments of the selected Task, those shown staying as
    /// they are meanwhile.
    pub(super) fn load_older_comments(&mut self, load: Task<()>) {
        self.comments_load = Some(load);
    }

    /// Notes that `load` loads the Comments of the selected Task, in place of a load in flight.
    /// Meanwhile they show as they were last shown, if they were.
    pub(super) fn load_comments(&mut self, load: Task<()>) {
        self.recall_shown_comments();
        self.comments = match self.recalled_comments() {
            Some(comments) => CommentsState::Loaded(comments),
            None => CommentsState::Loading,
        };
        self.comments_task.clone_from(&self.task_id);
        self.newest_from = None;
        self.comments_load = Some(load);
        self.changes.forget_pending();
    }

    /// Keeps the Comments shown, but for those still sending or being deleted, to show them again
    /// when their Task opens again.
    fn recall_shown_comments(&mut self) {
        let (Some(task_id), CommentsState::Loaded(comments)) =
            (self.comments_task.take(), &self.comments)
        else {
            return;
        };
        let settled = comments
            .iter()
            .filter(|comment| {
                !self.changes.is_sending(&comment.id) && !self.changes.is_deleting(&comment.id)
            })
            .cloned()
            .collect();
        self.recalled.insert(task_id, settled);
    }

    /// The Comments of the selected Task as they were last shown, but for those deleted since.
    fn recalled_comments(&self) -> Option<Vec<Comment>> {
        let mut comments = self.recalled.get(self.task_id.as_deref()?)?.clone();
        self.changes.without_deleted(&mut comments);
        Some(comments)
    }

    /// Whether the Comment `comment_id` was posted here and ClickUp has not answered yet.
    pub(super) fn is_sending(&self, comment_id: &str) -> bool {
        self.changes.is_sending(comment_id)
    }

    /// Whether the Comment `comment_id` is being deleted.
    pub(super) fn is_deleting(&self, comment_id: &str) -> bool {
        self.changes.is_deleting(comment_id)
    }

    /// Shows `body`, by `author`, after the loaded Comments of the selected Task, as sending.
    /// Returns that Task and the local id of the Comment, or none while the Comments are not
    /// loaded.
    pub(super) fn post_comment(
        &mut self,
        author: &User,
        body: &CommentBody,
    ) -> Option<(String, String)> {
        let task_id = self.task_id.clone()?;
        let CommentsState::Loaded(comments) = &mut self.comments else {
            return None;
        };
        let local_id = self.changes.post(comments, author, body, SystemTime::now());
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

    /// Whether the Comment `comment_id` was edited here and ClickUp has not answered yet.
    pub(super) fn is_saving(&self, comment_id: &str) -> bool {
        self.changes.is_saving(comment_id)
    }

    /// Whether `me`, the Authorized User, may edit the Comment `comment_id` of the selected
    /// Task here.
    pub(super) fn can_edit(&self, comment_id: &str, me: &User) -> bool {
        let CommentsState::Loaded(comments) = &self.comments else {
            return false;
        };
        comments
            .iter()
            .find(|comment| comment.id == comment_id)
            .is_some_and(|comment| self.changes.can_edit(comment, me))
    }

    /// Shows `text` as the text of the Comment `comment_id` of the selected Task at once, and
    /// returns that Task and the Comment as it was. None when `me` may not edit it, it is not
    /// shown, or `text` changes nothing.
    pub(super) fn start_edit(
        &mut self,
        me: &User,
        comment_id: &str,
        text: &str,
    ) -> Option<(String, Comment)> {
        let task_id = self.task_id.clone()?;
        let CommentsState::Loaded(comments) = &mut self.comments else {
            return None;
        };
        let before = self.changes.start_edit(comments, me, comment_id, text)?;
        Some((task_id, before))
    }

    /// Takes in ClickUp's answer to the edit of the Comment `comment_id` of the Task `task_id`:
    /// whether it was `saved`.
    pub(super) fn finish_edit(&mut self, task_id: &str, comment_id: &str, saved: bool) {
        let mut elsewhere = Vec::new();
        let comments = loaded_comments_of(self.task_id.as_deref(), &mut self.comments, task_id)
            .unwrap_or(&mut elsewhere);
        self.changes.finish_edit(comments, comment_id, saved);
    }

    /// Counts one more reply on the Comment `comment_id` of the selected Task, as one is posted
    /// under it.
    pub(super) fn count_reply(&mut self, comment_id: &str) {
        if let Some(comment) = self.loaded_comment(comment_id) {
            comment.reply_count = comment.reply_count.saturating_add(1);
        }
    }

    /// Counts one reply less on the Comment `comment_id` of the selected Task, as ClickUp
    /// refused one posted under it.
    pub(super) fn uncount_reply(&mut self, comment_id: &str) {
        if let Some(comment) = self.loaded_comment(comment_id) {
            comment.reply_count = comment.reply_count.saturating_sub(1);
        }
    }

    /// The Comment `comment_id` among the loaded Comments of the selected Task.
    fn loaded_comment(&mut self, comment_id: &str) -> Option<&mut Comment> {
        let CommentsState::Loaded(comments) = &mut self.comments else {
            return None;
        };
        comments.iter_mut().find(|comment| comment.id == comment_id)
    }

    /// Starts deleting the Comment `comment_id` of the selected Task, and returns that Task and
    /// the Comment. None for a Comment not shown, sending, or already being deleted.
    pub(super) fn start_delete(&mut self, comment_id: &str) -> Option<(String, Comment)> {
        let task_id = self.task_id.clone()?;
        let CommentsState::Loaded(comments) = &self.comments else {
            return None;
        };
        let comment = comments.iter().find(|comment| comment.id == comment_id)?;
        self.changes
            .start_delete(comments, comment_id)
            .then(|| (task_id, comment.clone()))
    }

    /// Ends the deletion of `comment` of the Task `task_id`: whether it was `deleted`, or comes
    /// back in its place.
    pub(super) fn finish_delete(&mut self, task_id: &str, comment: &Comment, deleted: bool) {
        let mut elsewhere = Vec::new();
        let comments = loaded_comments_of(self.task_id.as_deref(), &mut self.comments, task_id)
            .unwrap_or(&mut elsewhere);
        self.changes.finish_delete(comments, comment, deleted);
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

    /// Puts `result`, the Comments of the Task `task_id` older than those loaded, before them,
    /// and returns whether that changed them. The Comments are whole or absent: a failure shows
    /// in place of them all. Comments of another Task, or not loaded, are left as they are.
    pub(super) fn finish_older_comments(
        &mut self,
        task_id: &str,
        result: Result<Vec<Comment>, Error>,
    ) -> bool {
        let Some(comments) =
            loaded_comments_of(self.task_id.as_deref(), &mut self.comments, task_id)
        else {
            return false;
        };
        match result {
            Ok(older) => {
                // Those shown before the newest Comments read are as they were last shown: the
                // Comments just read replace them.
                let dropped = drop_shown_before(comments, self.newest_from.as_deref());
                self.changes.merge_older(comments, older) || dropped
            }
            Err(error) => {
                self.comments = CommentsState::Failed(error);
                true
            }
        }
    }

    /// Takes in `result`, the newest Comments of the selected Task, oldest first, and whether
    /// it `has_older` Comments. Comments shown again as they were last shown take them in, and
    /// lose those older than them when the Task has none older.
    pub(super) fn finish_comments(&mut self, result: Result<Vec<Comment>, Error>, has_older: bool) {
        let newest = match result {
            Ok(newest) => newest,
            Err(error) => {
                self.comments = CommentsState::Failed(error);
                return;
            }
        };
        self.newest_from = newest.first().map(|comment| comment.id.clone());
        match &mut self.comments {
            CommentsState::Loaded(shown) => {
                self.changes.merge_newest(shown, newest);
                if !has_older {
                    drop_shown_before(shown, self.newest_from.as_deref());
                }
            }
            CommentsState::Loading | CommentsState::Failed(_) => {
                let mut comments = newest;
                self.changes.without_deleted(&mut comments);
                self.comments = CommentsState::Loaded(comments);
            }
        }
    }
}

/// Drops from `comments` those before the Comment `first`, and returns whether there were any.
/// Drops none when `first` is not among them.
fn drop_shown_before(comments: &mut Vec<Comment>, first: Option<&str>) -> bool {
    let Some(count) =
        first.and_then(|first| comments.iter().position(|comment| comment.id == first))
    else {
        return false;
    };
    comments.drain(..count);
    count > 0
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
