//! Payloads of the Comments of a Task.

use serde::{Deserialize, Serialize};

use super::user::WireUser;
use super::{EpochMillis, Id};
use crate::model::{Comment, PostedComment};

/// Body of `GET /v2/task/{task_id}/comment`: one page of Comments, newest first.
#[derive(Deserialize)]
pub(crate) struct CommentsPage {
    #[serde(default)]
    pub(crate) comments: Vec<WireComment>,
}

/// Body of `POST /v2/task/{task_id}/comment`: a Comment in plain text, which notifies only the
/// people ClickUp notifies by default.
#[derive(Serialize)]
pub(crate) struct CreateCommentRequest<'a> {
    pub(crate) comment_text: &'a str,
    pub(crate) notify_all: bool,
}

/// What ClickUp answers a posted Comment with: its identifier and its date, not the Comment.
#[derive(Deserialize)]
pub(crate) struct CommentCreated {
    id: Id,
    date: Option<EpochMillis>,
}

impl From<CommentCreated> for PostedComment {
    fn from(created: CommentCreated) -> Self {
        Self {
            date: created.date.as_ref().and_then(EpochMillis::instant),
            id: created.id.into(),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct WireComment {
    id: Id,
    /// The text without its formatting.
    comment_text: Option<String>,
    user: WireUser,
    date: Option<EpochMillis>,
    reply_count: Option<Count>,
}

impl WireComment {
    /// The identifier, as ClickUp expects it back to page past this Comment.
    pub(crate) fn id_text(&self) -> String {
        self.id.to_text()
    }

    /// The date as ClickUp sent it, to page past this Comment.
    pub(crate) fn date_text(&self) -> Option<String> {
        self.date.as_ref().map(EpochMillis::to_text)
    }
}

/// A count, which ClickUp sends in a string (`"2"`) or, to be lenient, as a number.
#[derive(Deserialize)]
#[serde(untagged)]
enum Count {
    Number(u32),
    Text(String),
}

impl Count {
    /// The count; one that does not read counts nothing.
    fn value(&self) -> u32 {
        match self {
            Self::Number(count) => *count,
            Self::Text(text) => text.trim().parse().unwrap_or(0),
        }
    }
}

impl From<WireComment> for Comment {
    fn from(comment: WireComment) -> Self {
        Self {
            date: comment.date.as_ref().and_then(EpochMillis::instant),
            reply_count: comment.reply_count.as_ref().map_or(0, Count::value),
            id: comment.id.into(),
            author: comment.user.into(),
            // ClickUp ends the text with a line break.
            text: comment
                .comment_text
                .map(|text| text.trim_end().to_owned())
                .unwrap_or_default(),
        }
    }
}
