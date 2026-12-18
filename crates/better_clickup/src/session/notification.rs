//! A Notification: a new Comment that concerns the Authorized User, as the watch found it, and
//! what its desktop notification says.

use std::time::SystemTime;

use clickup::User;

use super::selection::SelectedList;

/// How many characters of the Comment the desktop notification shows at most.
const EXCERPT_CHARS: usize = 120;

/// Why a Comment gives the Authorized User a Notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationKind {
    /// It Mentions them.
    Mentioned,
    /// It Mentions the User group `name`, which they belong to.
    MentionedUserGroup { name: String },
    /// It is assigned to them.
    AssignedComment,
    /// It is a reply under a Comment they wrote.
    RepliedToYou,
}

/// A Task the watch reads the Comments of, with where it sits, to open it from a Notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedTask {
    pub id: String,
    pub name: String,
    pub list: SelectedList,
}

/// A new Comment that concerns the Authorized User.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub kind: NotificationKind,
    /// The Workspace of its Task.
    pub workspace_id: String,
    pub task: WatchedTask,
    /// Identifier of the Comment in ClickUp, which tags its desktop notification.
    pub comment_id: String,
    /// For a reply, the Comment whose thread it is in.
    pub thread_id: Option<String>,
    /// Who wrote the Comment.
    pub author: User,
    /// The text of the Comment.
    pub text: String,
    /// When the Comment was written.
    pub date: SystemTime,
}

impl Notification {
    /// The headline of its desktop notification: who did what.
    pub fn title(&self) -> String {
        let author = &self.author.username;
        match &self.kind {
            NotificationKind::Mentioned => format!("{author} mentioned you"),
            NotificationKind::MentionedUserGroup { name } => format!("{author} mentioned {name}"),
            NotificationKind::AssignedComment => format!("{author} assigned you a comment"),
            NotificationKind::RepliedToYou => format!("{author} replied to your comment"),
        }
    }

    /// The text under the headline: the name of the Task and an excerpt of the Comment.
    pub fn body(&self) -> String {
        format!("{} — {}", self.task.name, self.excerpt())
    }

    /// What the Comment says, on one line, cut short.
    pub fn excerpt(&self) -> String {
        excerpt(&self.text)
    }
}

/// `text` on one line, its runs of white space made single spaces, cut after
/// [`EXCERPT_CHARS`] characters with an ellipsis.
fn excerpt(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(EXCERPT_CHARS) {
        Some((cut, _)) => format!("{}…", line[..cut].trim_end()),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use clickup::{List, User};

    use super::{Notification, NotificationKind, WatchedTask};
    use crate::session::selection::SelectedList;

    fn mention_by_sam(text: &str) -> Notification {
        Notification {
            kind: NotificationKind::Mentioned,
            workspace_id: "333".to_owned(),
            task: WatchedTask {
                id: "9hx".to_owned(),
                name: "Ship the release".to_owned(),
                list: SelectedList {
                    list: List {
                        id: "900".to_owned(),
                        name: "Sprint 14".to_owned(),
                        color: None,
                    },
                    space_name: "Product".to_owned(),
                    folder_name: None,
                },
            },
            comment_id: "c1".to_owned(),
            thread_id: None,
            author: User {
                id: "2".to_owned(),
                username: "Sam".to_owned(),
                initials: None,
                color: None,
                avatar_url: None,
            },
            text: text.to_owned(),
            date: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn a_mention_says_who_mentioned_the_authorized_user() {
        let notification = mention_by_sam("@John Doe can you look?");

        assert_eq!(notification.title(), "Sam mentioned you");
    }

    #[test]
    fn the_body_gives_the_task_and_the_comment_on_one_line() {
        let notification = mention_by_sam("@John Doe can you\n\nlook?");

        assert_eq!(
            notification.body(),
            "Ship the release — @John Doe can you look?"
        );
    }

    #[test]
    fn a_long_comment_is_cut_to_an_excerpt() {
        let notification = mention_by_sam(&"word ".repeat(40));

        let expected = format!("Ship the release — {}…", "word ".repeat(24).trim_end());
        assert_eq!(notification.body(), expected);
    }
}
