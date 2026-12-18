//! The Comments of a Task.

use std::collections::HashSet;
use std::time::SystemTime;

use super::{Attachment, User};

/// A Comment ClickUp took: the identifier and the date it gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedComment {
    /// Identifier of the Comment in ClickUp.
    pub id: String,
    /// When ClickUp took it, unless its date does not read.
    pub date: Option<SystemTime>,
}

/// A Comment of a Task, top-level or a reply in a thread. The replies of a top-level Comment
/// are counted with it and listed apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// Identifier of the Comment in ClickUp.
    pub id: String,
    /// The person who wrote it.
    pub author: User,
    /// When it was written, unless ClickUp sends a date that does not read.
    pub date: Option<SystemTime>,
    /// The text, without its formatting nor the names of its images.
    pub text: String,
    /// The images laid in the Comment, in the order they come in it.
    pub images: Vec<Attachment>,
    /// How many replies it has.
    pub reply_count: u32,
}

/// The newest top-level Comments of a Task, the first page ClickUp gives, and where the older
/// ones start when there may be more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewestComments {
    /// At most 25 Comments, oldest first.
    pub comments: Vec<Comment>,
    /// Where the Comments older than these start, when the page was full; `None` when these
    /// are all the Comments of the Task.
    pub older: Option<OlderComments>,
}

/// Where the Comments of a Task older than a page start: past the oldest Comment of the page,
/// leaving out those the page listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OlderComments {
    /// The date of the oldest Comment of the page, as ClickUp sent it.
    pub(crate) start: String,
    /// The identifier of that Comment.
    pub(crate) start_id: String,
    /// The identifiers of the Comments the page listed, which an older page does not list again.
    pub(crate) listed: HashSet<String>,
}
