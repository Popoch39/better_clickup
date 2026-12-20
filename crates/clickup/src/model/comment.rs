//! The Comments of a Task.

use std::collections::HashSet;
use std::ops::Range;
use std::time::SystemTime;

use super::{Attachment, User, UserGroup};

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
    /// The members and User groups it Mentions, in the order they come in its text.
    pub mentions: Vec<Mention>,
    /// Who it is assigned to, when it is an Assigned Comment.
    pub assignment: Option<CommentAssignment>,
}

impl Comment {
    /// Whether an edit keeps all the Comment holds: only when it is plain text, with neither
    /// images nor Mentions, since ClickUp's documented edit takes plain text only.
    pub fn edits_without_loss(&self) -> bool {
        self.images.is_empty() && self.mentions.is_empty()
    }

    /// Gives each Mention that came without an identifier the one of the member of `members`
    /// whose name it bears, whatever the case. A Mention no member bears the name of stays
    /// unidentified.
    pub fn identify_mentions(&mut self, members: &[User]) {
        for mention in &mut self.mentions {
            if mention.mentioned != Mentioned::Unidentified {
                continue;
            }
            let named = members
                .iter()
                .find(|member| member.username.to_lowercase() == mention.name.to_lowercase());
            if let Some(member) = named {
                mention.mentioned = Mentioned::User(member.id.clone());
            }
        }
    }
}

/// A Comment or a reply as the app writes it, before ClickUp takes it: its text and the Mentions
/// in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommentBody {
    /// The text, each Mention written in it as "@" and the name it shows.
    pub text: String,
    /// The Mentions, in the order they come in the text, none overlapping another.
    pub mentions: Vec<Mention>,
}

impl CommentBody {
    /// `text` alone, Mentioning nobody.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            mentions: Vec::new(),
        }
    }

    /// Whether it holds nothing but blanks.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The same body without the blanks at the start and the end of its text, its Mentions
    /// moved along with the text they sit in.
    pub fn trimmed(&self) -> Self {
        let start = self.text.len() - self.text.trim_start().len();
        let end = self.text.trim_end().len().max(start);
        let mentions = self
            .mentions
            .iter()
            .filter_map(|mention| {
                let range =
                    mention.range.start.max(start) - start..mention.range.end.min(end) - start;
                (range.start < range.end).then(|| Mention {
                    range,
                    ..mention.clone()
                })
            })
            .collect();
        Self {
            text: self.text[start..end].to_owned(),
            mentions,
        }
    }
}

/// A Mention in the text of a Comment: whom it names, and where it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// The member or the User group it names.
    pub mentioned: Mentioned,
    /// The name it shows, without its "@".
    pub name: String,
    /// Where it sits in the text of the Comment, in bytes, "@" included.
    pub range: Range<usize>,
}

impl Mention {
    /// Whether it names `user`: by identifier, or by name when it came without one.
    pub fn names(&self, user: &User) -> bool {
        match &self.mentioned {
            Mentioned::User(id) => *id == user.id,
            Mentioned::UserGroup(_) => false,
            Mentioned::Unidentified => self.name.to_lowercase() == user.username.to_lowercase(),
        }
    }

    /// Whether it concerns `user`: it names them, or one of `user_groups` they belong to, by
    /// identifier, or by name when it came without one.
    pub fn concerns(&self, user: &User, user_groups: &[UserGroup]) -> bool {
        self.names(user)
            || user_groups
                .iter()
                .filter(|group| group.has_member(user))
                .any(|group| self.names_group(group))
    }

    /// Whether it names `group`: by identifier, or by name when it came without one.
    pub fn names_group(&self, group: &UserGroup) -> bool {
        match &self.mentioned {
            Mentioned::UserGroup(id) => *id == group.id,
            Mentioned::User(_) => false,
            Mentioned::Unidentified => self.name.to_lowercase() == group.name.to_lowercase(),
        }
    }
}

/// Whom a Mention names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mentioned {
    /// The member of the Workspace with this identifier.
    User(String),
    /// The User group with this identifier.
    UserGroup(String),
    /// Someone ClickUp gave no identifier for: only the name tells who.
    Unidentified,
}

/// Who an Assigned Comment is assigned to, by whom, and whether it is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentAssignment {
    /// The member who is to act on it.
    pub assignee: User,
    /// The member who assigned it, when ClickUp says.
    pub assigned_by: Option<User>,
    /// Whether someone marked it resolved.
    pub resolved: bool,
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
