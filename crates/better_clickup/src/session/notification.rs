//! A Notification: a new Comment that concerns the Authorized User, as the watch found it, and
//! what its desktop notification says.

use std::collections::HashSet;
use std::time::SystemTime;

use clickup::{Comment, User, UserGroup};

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

/// Whether `user`, who belongs to `user_groups`, wrote `comment` or is Mentioned in it, by name
/// or through one of their User groups.
pub(super) fn involves(comment: &Comment, user: &User, user_groups: &[UserGroup]) -> bool {
    comment.author.id == user.id || mention_of(comment, user, user_groups).is_some()
}

/// The kind of Notification `comment` gives `user`, who belongs to `user_groups`, if any, in
/// this order: a Mention of them, a Mention of one of their User groups, an assignment to them,
/// a reply under a Comment of theirs (`under_mine`). Their own Comments give none.
pub(super) fn classify(
    comment: &Comment,
    user: &User,
    user_groups: &[UserGroup],
    under_mine: bool,
) -> Option<NotificationKind> {
    if comment.author.id == user.id {
        return None;
    }
    let assigned = || {
        comment
            .assignment
            .as_ref()
            .is_some_and(|assignment| assignment.assignee.id == user.id)
            .then_some(NotificationKind::AssignedComment)
    };
    mention_of(comment, user, user_groups)
        .or_else(assigned)
        .or_else(|| under_mine.then_some(NotificationKind::RepliedToYou))
}

/// How `comment` Mentions `user`, who belongs to `user_groups`: by name first, else through
/// the first of their User groups it names.
fn mention_of(
    comment: &Comment,
    user: &User,
    user_groups: &[UserGroup],
) -> Option<NotificationKind> {
    if comment.mentions.iter().any(|mention| mention.names(user)) {
        return Some(NotificationKind::Mentioned);
    }
    user_groups
        .iter()
        .filter(|group| group.has_member(user))
        .find(|group| {
            comment
                .mentions
                .iter()
                .any(|mention| mention.names_group(group))
        })
        .map(|group| NotificationKind::MentionedUserGroup {
            name: group.name.clone(),
        })
}

/// What the user sees of the Task open in the focused window, as a Notification comes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InSight {
    pub task_id: String,
    /// Whether its activity is scrolled to its newest end, where a new top-level Comment lands.
    pub newest_in_view: bool,
    /// The Comments whose thread is unfolded, at the end of which a new reply lands.
    pub unfolded_threads: HashSet<String>,
}

/// Whether `notification` shows as a desktop notification, while `in_sight` is what the user
/// sees of the Task open in the focused window, if any: a Comment landing where the user is
/// looking is no news to them. A top-level Comment lands at the newest end of the activity, a
/// reply at the end of its thread, which shows only unfolded.
pub fn shows_on_desktop(notification: &Notification, in_sight: Option<&InSight>) -> bool {
    let Some(sight) = in_sight.filter(|sight| sight.task_id == notification.task.id) else {
        return true;
    };
    let lands_in_view = match &notification.thread_id {
        None => sight.newest_in_view,
        Some(thread_id) => sight.unfolded_threads.contains(thread_id),
    };
    !lands_in_view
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
    use std::collections::HashSet;
    use std::time::SystemTime;

    use clickup::{Comment, CommentAssignment, List, Mention, Mentioned, User, UserGroup};

    use super::{InSight, Notification, NotificationKind, WatchedTask, classify, shows_on_desktop};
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

    /// The Task of `mention_by_sam` open in the focused window, its newest Comments in view
    /// when `newest_in_view`, the thread of "c0" unfolded.
    fn in_sight(newest_in_view: bool) -> InSight {
        InSight {
            task_id: "9hx".to_owned(),
            newest_in_view,
            unfolded_threads: HashSet::from(["c0".to_owned()]),
        }
    }

    /// `mention_by_sam` made a reply in the thread of `thread_id`.
    fn reply_in(thread_id: &str) -> Notification {
        Notification {
            thread_id: Some(thread_id.to_owned()),
            ..mention_by_sam("Can you look?")
        }
    }

    #[test]
    fn a_comment_landing_in_view_in_the_task_open_in_the_focused_window_stays_off_the_desktop() {
        let notification = mention_by_sam("Can you look?");

        assert!(!shows_on_desktop(&notification, Some(&in_sight(true))));
    }

    #[test]
    fn a_comment_of_the_task_in_sight_scrolled_away_from_its_newest_comments_shows_on_the_desktop()
    {
        let notification = mention_by_sam("Can you look?");

        assert!(shows_on_desktop(&notification, Some(&in_sight(false))));
    }

    #[test]
    fn a_reply_in_an_unfolded_thread_of_the_task_in_sight_stays_off_the_desktop() {
        assert!(!shows_on_desktop(&reply_in("c0"), Some(&in_sight(false))));
    }

    #[test]
    fn a_reply_in_a_folded_thread_of_the_task_in_sight_shows_on_the_desktop() {
        assert!(shows_on_desktop(&reply_in("c5"), Some(&in_sight(true))));
    }

    #[test]
    fn a_notification_of_another_task_than_the_one_in_sight_shows_on_the_desktop() {
        let other = InSight {
            task_id: "t2".to_owned(),
            ..in_sight(true)
        };

        assert!(shows_on_desktop(
            &mention_by_sam("Can you look?"),
            Some(&other)
        ));
    }

    #[test]
    fn a_notification_shows_on_the_desktop_while_no_task_is_in_sight() {
        let notification = mention_by_sam("Can you look?");

        assert!(shows_on_desktop(&notification, None));
    }

    fn user(id: &str, username: &str) -> User {
        User {
            id: id.to_owned(),
            username: username.to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    /// The Authorized User.
    fn me() -> User {
        user("1", "John Doe")
    }

    fn sam() -> User {
        user("2", "Sam")
    }

    /// The User group "Design" of Alex and the Authorized User.
    fn design() -> UserGroup {
        UserGroup {
            id: "g1".to_owned(),
            name: "Design".to_owned(),
            members: vec![user("3", "Alex"), me()],
        }
    }

    /// A Comment by `author` that Mentions `mentioned`.
    fn comment(author: User, mentioned: &[User]) -> Comment {
        Comment {
            id: "c1".to_owned(),
            author,
            date: Some(SystemTime::UNIX_EPOCH),
            text: "Can you look?".to_owned(),
            images: Vec::new(),
            reply_count: 0,
            mentions: mentioned
                .iter()
                .map(|user| Mention {
                    mentioned: Mentioned::User(user.id.clone()),
                    name: user.username.clone(),
                    range: 0..0,
                })
                .collect(),
            assignment: None,
        }
    }

    /// `comment` Mentioning the User group `group` too.
    fn mentioning_group(mut comment: Comment, group: &UserGroup) -> Comment {
        comment.mentions.push(Mention {
            mentioned: Mentioned::UserGroup(group.id.clone()),
            name: group.name.clone(),
            range: 0..0,
        });
        comment
    }

    /// `comment` assigned to `assignee`.
    fn assigned_to(mut comment: Comment, assignee: User) -> Comment {
        comment.assignment = Some(CommentAssignment {
            assignee,
            assigned_by: Some(sam()),
            resolved: false,
        });
        comment
    }

    /// The kind of Notification `comment`, a top-level one, gives the Authorized User, who
    /// belongs to "Design".
    fn kind_of(comment: &Comment) -> Option<NotificationKind> {
        classify(comment, &me(), &[design()], false)
    }

    fn design_mentioned() -> Option<NotificationKind> {
        Some(NotificationKind::MentionedUserGroup {
            name: "Design".to_owned(),
        })
    }

    #[test]
    fn a_comment_written_by_the_authorized_user_gives_none() {
        assert_eq!(kind_of(&comment(me(), &[me()])), None);
    }

    #[test]
    fn a_comment_mentioning_someone_else_gives_none() {
        assert_eq!(kind_of(&comment(sam(), &[user("3", "Alex")])), None);
    }

    #[test]
    fn a_comment_mentioning_a_user_group_of_the_authorized_user_names_the_group() {
        let mention = mentioning_group(comment(sam(), &[]), &design());

        assert_eq!(kind_of(&mention), design_mentioned());
    }

    #[test]
    fn a_comment_mentioning_a_user_group_of_someone_else_gives_none() {
        let sales = UserGroup {
            id: "g2".to_owned(),
            name: "Sales".to_owned(),
            members: vec![user("3", "Alex")],
        };
        let mention = mentioning_group(comment(sam(), &[]), &sales);

        assert_eq!(classify(&mention, &me(), &[design(), sales], false), None);
    }

    #[test]
    fn a_comment_assigned_to_the_authorized_user_gives_an_assigned_comment() {
        let assigned = assigned_to(comment(sam(), &[]), me());

        assert_eq!(kind_of(&assigned), Some(NotificationKind::AssignedComment));
    }

    #[test]
    fn a_comment_assigned_to_someone_else_gives_none() {
        let assigned = assigned_to(comment(sam(), &[]), user("3", "Alex"));

        assert_eq!(kind_of(&assigned), None);
    }

    #[test]
    fn a_mention_of_the_authorized_user_comes_before_one_of_their_user_group_and_an_assignment() {
        let all = assigned_to(mentioning_group(comment(sam(), &[me()]), &design()), me());

        assert_eq!(kind_of(&all), Some(NotificationKind::Mentioned));
    }

    #[test]
    fn a_mention_of_a_user_group_comes_before_an_assignment() {
        let both = assigned_to(mentioning_group(comment(sam(), &[]), &design()), me());

        assert_eq!(kind_of(&both), design_mentioned());
    }

    #[test]
    fn an_assignment_comes_before_the_reply_under_a_comment_of_the_authorized_user() {
        let assigned = assigned_to(comment(sam(), &[]), me());

        assert_eq!(
            classify(&assigned, &me(), &[], true),
            Some(NotificationKind::AssignedComment)
        );
    }

    #[test]
    fn a_mention_comes_before_the_reply_under_a_comment_of_the_authorized_user() {
        assert_eq!(
            classify(&comment(sam(), &[me()]), &me(), &[], true),
            Some(NotificationKind::Mentioned)
        );
    }

    #[test]
    fn a_reply_under_a_comment_of_the_authorized_user_gives_a_reply_notification() {
        assert_eq!(
            classify(&comment(sam(), &[]), &me(), &[], true),
            Some(NotificationKind::RepliedToYou)
        );
    }

    #[test]
    fn a_comment_of_the_authorized_user_assigned_to_them_and_mentioning_their_group_gives_none() {
        let own = assigned_to(mentioning_group(comment(me(), &[]), &design()), me());

        assert_eq!(kind_of(&own), None);
    }
}
