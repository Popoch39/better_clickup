//! The operations on the discussion of a Task: reading it, posting a Comment and deleting one.

use std::collections::HashSet;

use crate::error::Error;
use crate::model::{Comment, PostedComment};
use crate::wire;

use super::Client;

/// How many Comments ClickUp puts in a full page.
const COMMENTS_PER_PAGE: usize = 25;

impl Client {
    /// Lists the top-level Comments of the Task `task_id`, oldest first. Their replies are
    /// counted, not listed.
    ///
    /// ClickUp gives the newest Comments first, a page at a time: each next page holds those
    /// older than the last Comment of the one before, until a page is not full.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the discussion is whole or absent, so the operation fails when any of its
    /// requests fails.
    pub async fn task_comments(&self, task_id: &str) -> Result<Vec<Comment>, Error> {
        let mut comments: Vec<wire::WireComment> = Vec::new();
        let mut seen = HashSet::new();
        let mut path = format!("/v2/task/{task_id}/comment");
        loop {
            let page: wire::CommentsPage = self.get(&path).await?;
            let full = page.comments.len() >= COMMENTS_PER_PAGE;
            let before = comments.len();
            comments.extend(
                page.comments
                    .into_iter()
                    .filter(|comment| seen.insert(comment.id_text())),
            );
            // A page that brings nothing new ends the walk too, so that it cannot run forever.
            let older_than = comments[before..].last().and_then(|oldest| {
                let date = oldest.date_text()?;
                Some(format!("start={date}&start_id={}", oldest.id_text()))
            });
            match older_than.filter(|_| full) {
                Some(query) => path = format!("/v2/task/{task_id}/comment?{query}"),
                None => break,
            }
        }
        // The pages run from the newest to the oldest.
        Ok(comments.into_iter().rev().map(Comment::from).collect())
    }

    /// Posts `text` as a top-level Comment of the Task `task_id`, in plain text, and returns the
    /// identifier and the date ClickUp gave it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the Comment.
    pub async fn post_comment(&self, task_id: &str, text: &str) -> Result<PostedComment, Error> {
        let request = wire::CreateCommentRequest {
            comment_text: text,
            notify_all: false,
        };
        let created: wire::CommentCreated = self
            .post(&format!("/v2/task/{task_id}/comment"), &request)
            .await?;
        Ok(PostedComment::from(created))
    }

    /// Deletes the Comment `comment_id`, with its replies.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance for a Comment the
    /// Authorized User may not delete.
    pub async fn delete_comment(&self, comment_id: &str) -> Result<(), Error> {
        self.delete(&format!("/v2/comment/{comment_id}")).await
    }

    /// Lists the newest top-level Comments of the Task `task_id`, oldest first: the first page
    /// ClickUp gives, at most 25 Comments. Their replies are counted, not listed.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn newest_comments(&self, task_id: &str) -> Result<Vec<Comment>, Error> {
        let page: wire::CommentsPage = self.get(&format!("/v2/task/{task_id}/comment")).await?;
        // The page runs from the newest to the oldest.
        Ok(page.comments.into_iter().rev().map(Comment::from).collect())
    }
}
