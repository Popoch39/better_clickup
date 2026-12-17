//! The Comments of a Task.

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

/// A top-level Comment of a Task. Its replies are not loaded, only counted.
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
