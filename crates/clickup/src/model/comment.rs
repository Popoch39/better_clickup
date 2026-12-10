//! The Comments of a Task.

use std::time::SystemTime;

use super::User;

/// A top-level Comment of a Task. Its replies are not loaded, only counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// Identifier of the Comment in ClickUp.
    pub id: String,
    /// The person who wrote it.
    pub author: User,
    /// When it was written, unless ClickUp sends a date that does not read.
    pub date: Option<SystemTime>,
    /// The text, without its formatting.
    pub text: String,
    /// How many replies it has.
    pub reply_count: u32,
}
