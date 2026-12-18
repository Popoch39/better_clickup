//! The operations on the discussion of a Task: reading it and the threads of its Comments,
//! posting a Comment, editing one and deleting one.

use std::collections::HashSet;

use serde::de::IgnoredAny;

use crate::error::Error;
use crate::model::{Comment, NewestComments, OlderComments, PostedComment};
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
        let newest = self.newest_comments(task_id).await?;
        let Some(older) = &newest.older else {
            return Ok(newest.comments);
        };
        let mut comments = self.older_comments(task_id, older).await?;
        comments.extend(newest.comments);
        Ok(comments)
    }

    /// Lists the newest top-level Comments of the Task `task_id`, oldest first: the first page
    /// ClickUp gives, at most 25 Comments, in one request. Their replies are counted, not
    /// listed. When the page is full, it tells where the older Comments start.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn newest_comments(&self, task_id: &str) -> Result<NewestComments, Error> {
        let page: wire::CommentsPage = self.get(&format!("/v2/task/{task_id}/comment")).await?;
        let older = (page.comments.len() >= COMMENTS_PER_PAGE)
            .then(|| older_than(&page.comments))
            .flatten();
        // The page runs from the newest to the oldest.
        Ok(NewestComments {
            comments: page.comments.into_iter().rev().map(Comment::from).collect(),
            older,
        })
    }

    /// Lists the top-level Comments of the Task `task_id` older than a page, from `from`,
    /// oldest first, a page after another until a page is not full.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the Comments are whole or absent, so the operation fails when any of its
    /// requests fails.
    pub async fn older_comments(
        &self,
        task_id: &str,
        from: &OlderComments,
    ) -> Result<Vec<Comment>, Error> {
        let mut comments: Vec<wire::WireComment> = Vec::new();
        let mut seen = from.listed.clone();
        let mut next = Some(from.clone());
        while let Some(page_start) = next.take() {
            let path = format!(
                "/v2/task/{task_id}/comment?start={}&start_id={}",
                page_start.start, page_start.start_id
            );
            let page: wire::CommentsPage = self.get(&path).await?;
            let full = page.comments.len() >= COMMENTS_PER_PAGE;
            let before = comments.len();
            comments.extend(
                page.comments
                    .into_iter()
                    .filter(|comment| seen.insert(comment.id_text())),
            );
            // A page that brings nothing new ends the walk too, so that it cannot run forever.
            next = full.then(|| older_than(&comments[before..])).flatten();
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

    /// Lists the replies in the thread of the Comment `comment_id`, oldest first.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance for a Comment that no
    /// longer exists.
    pub async fn comment_replies(&self, comment_id: &str) -> Result<Vec<Comment>, Error> {
        let page: wire::CommentsPage = self.get(&format!("/v2/comment/{comment_id}/reply")).await?;
        let mut replies: Vec<Comment> = page.comments.into_iter().map(Comment::from).collect();
        // The order ClickUp lists a thread in is undocumented: the dates settle it.
        replies.sort_by_key(|reply| reply.date);
        Ok(replies)
    }

    /// Replaces the text of `comment` with `text`, in plain text, and sends its assignee and
    /// its resolved state back unchanged. An edit drops the images and the Mentions of the
    /// Comment: see [`Comment::edits_without_loss`].
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the edit, for instance of a Comment the
    /// Authorized User did not write.
    pub async fn edit_comment(&self, comment: &Comment, text: &str) -> Result<(), Error> {
        let request = wire::EditCommentRequest::new(comment, text);
        let _: IgnoredAny = self
            .put(&format!("/v2/comment/{}", comment.id), &request)
            .await?;
        Ok(())
    }

    /// Posts `text` as a reply in the thread of the Comment `comment_id`, in plain text. Returns
    /// the identifier and the date ClickUp gave the reply, when it tells them: its documented
    /// answer is empty.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the reply, for instance under a
    /// Comment that no longer exists.
    pub async fn post_reply(
        &self,
        comment_id: &str,
        text: &str,
    ) -> Result<Option<PostedComment>, Error> {
        let request = wire::CreateCommentRequest {
            comment_text: text,
            notify_all: false,
        };
        let created: wire::ReplyCreated = self
            .post(&format!("/v2/comment/{comment_id}/reply"), &request)
            .await?;
        Ok(created.into_posted())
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
}

/// Where the Comments older than `page`, newest first, start: past its last Comment, leaving
/// out those it lists. None for an empty page, or one whose last Comment has no date.
fn older_than(page: &[wire::WireComment]) -> Option<OlderComments> {
    let oldest = page.last()?;
    Some(OlderComments {
        start: oldest.date_text()?,
        start_id: oldest.id_text(),
        listed: page
            .iter()
            .map(wire::WireComment::id_text)
            .collect::<HashSet<_>>(),
    })
}
