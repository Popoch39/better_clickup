//! The Notifications the Inbox holds, the newest first, with whether each was read. No gpui and
//! no file: the entity keeps them, and the file writes them down.

use std::time::{Duration, SystemTime};

use crate::session::Notification;

/// How long a Notification stays in the Inbox.
const KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How many Notifications the Inbox holds at most: the newest.
const KEPT_AT_MOST: usize = 200;

/// A Notification in the Inbox, and whether the user read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxEntry {
    pub notification: Notification,
    pub read: bool,
}

/// The Notifications of the Inbox, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InboxEntries {
    entries: Vec<InboxEntry>,
}

impl InboxEntries {
    /// The Inbox holding `entries`, the newest first, as far as they are kept at `now`.
    pub fn of(mut entries: Vec<InboxEntry>, now: SystemTime) -> Self {
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.notification.date));
        let mut inbox = Self { entries };
        inbox.let_go(now);
        inbox
    }

    /// The Notifications, the newest first.
    pub fn entries(&self) -> &[InboxEntry] {
        &self.entries
    }

    /// The Notification of the Comment `comment_id`, when the Inbox holds it.
    pub fn find(&self, comment_id: &str) -> Option<&InboxEntry> {
        self.entries
            .iter()
            .find(|entry| entry.notification.comment_id == comment_id)
    }

    /// How many Notifications the user has not read.
    pub fn unread_count(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.read).count()
    }

    /// Adds `entry` among the others by its date, and lets go of what is no longer kept at
    /// `now`. Tells whether the Inbox changed: a Comment lands once.
    pub fn add(&mut self, entry: InboxEntry, now: SystemTime) -> bool {
        if self.find(&entry.notification.comment_id).is_some() {
            return false;
        }
        // After the Notifications of the same date: one found later shows under them.
        let place = self
            .entries
            .partition_point(|kept| kept.notification.date >= entry.notification.date);
        self.entries.insert(place, entry);
        self.let_go(now);
        true
    }

    /// Marks the Notification of the Comment `comment_id` read. Tells whether it was unread.
    pub fn mark_read(&mut self, comment_id: &str) -> bool {
        let unread = self
            .entries
            .iter_mut()
            .find(|entry| entry.notification.comment_id == comment_id && !entry.read);
        match unread {
            Some(entry) => {
                entry.read = true;
                true
            }
            None => false,
        }
    }

    /// Marks every Notification read, and gives the Comments of those that were not, the newest
    /// first.
    pub fn mark_all_read(&mut self) -> Vec<String> {
        self.entries
            .iter_mut()
            .filter(|entry| !entry.read)
            .map(|entry| {
                entry.read = true;
                entry.notification.comment_id.clone()
            })
            .collect()
    }

    /// Lets go of the Notifications older than [`KEPT_FOR`] at `now`, and of those past the
    /// [`KEPT_AT_MOST`] newest.
    fn let_go(&mut self, now: SystemTime) {
        let oldest_kept = now.checked_sub(KEPT_FOR).unwrap_or(SystemTime::UNIX_EPOCH);
        self.entries
            .retain(|entry| entry.notification.date >= oldest_kept);
        self.entries.truncate(KEPT_AT_MOST);
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use std::time::{Duration, SystemTime};

    use clickup::{List, User};

    use crate::session::{Notification, NotificationKind, SelectedList, WatchedTask};

    /// The instant `secs` seconds after the Unix epoch.
    pub(crate) fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    /// Sam's Mention of the Authorized User in the Comment `comment_id`, written at `secs`
    /// seconds, on the Task "Ship the release".
    pub(crate) fn mention(comment_id: &str, secs: u64) -> Notification {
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
                        color: Some("#e50000".to_owned()),
                    },
                    space_name: "Product".to_owned(),
                    folder_name: Some("Desktop app".to_owned()),
                },
            },
            comment_id: comment_id.to_owned(),
            thread_id: None,
            author: User {
                id: "2".to_owned(),
                username: "Sam".to_owned(),
                initials: Some("SO".to_owned()),
                color: Some("#7b68ee".to_owned()),
                avatar_url: Some("https://example.com/sam.png".to_owned()),
            },
            text: "@John Doe can you look?".to_owned(),
            date: at(secs),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{at, mention};
    use super::*;

    const DAY: u64 = 24 * 60 * 60;

    fn comment_ids(inbox: &InboxEntries) -> Vec<&str> {
        inbox
            .entries()
            .iter()
            .map(|entry| entry.notification.comment_id.as_str())
            .collect()
    }

    /// An Inbox that took in a Mention for each of `comments`, a Comment id and the second it
    /// was written at, at the second `now`.
    fn holding(comments: &[(&str, u64)], now: u64) -> InboxEntries {
        let mut inbox = InboxEntries::default();
        for (comment_id, secs) in comments {
            inbox.add(unread(mention(comment_id, *secs)), at(now));
        }
        inbox
    }

    #[test]
    fn the_notifications_come_newest_first_whatever_the_order_they_came_in() {
        let inbox = holding(&[("c2", 200), ("c3", 300), ("c1", 100)], 400);

        assert_eq!(comment_ids(&inbox), ["c3", "c2", "c1"]);
    }

    #[test]
    fn a_notification_comes_in_unread() {
        let inbox = holding(&[("c1", 100), ("c2", 200)], 400);

        assert_eq!(inbox.unread_count(), 2);
    }

    fn unread(notification: Notification) -> InboxEntry {
        InboxEntry {
            notification,
            read: false,
        }
    }

    #[test]
    fn a_notification_seen_already_comes_in_read() {
        let mut inbox = holding(&[("c1", 100)], 400);
        let seen = InboxEntry {
            notification: mention("c2", 200),
            read: true,
        };

        inbox.add(seen, at(400));

        assert_eq!(inbox.unread_count(), 1);
    }

    #[test]
    fn a_comment_lands_in_the_inbox_once() {
        let mut inbox = holding(&[("c1", 100)], 400);

        let changed = inbox.add(unread(mention("c1", 100)), at(400));

        assert!(!changed);
        assert_eq!(comment_ids(&inbox), ["c1"]);
    }

    #[test]
    fn reading_a_notification_leaves_the_others_unread() {
        let mut inbox = holding(&[("c1", 100), ("c2", 200)], 400);

        assert!(inbox.mark_read("c1"));

        assert_eq!(inbox.unread_count(), 1);
        assert_eq!(inbox.find("c1").map(|entry| entry.read), Some(true));
        assert_eq!(inbox.find("c2").map(|entry| entry.read), Some(false));
    }

    #[test]
    fn reading_a_notification_again_changes_nothing() {
        let mut inbox = holding(&[("c1", 100)], 400);
        inbox.mark_read("c1");

        assert!(!inbox.mark_read("c1"));
    }

    #[test]
    fn mark_all_read_reads_every_notification_and_tells_which_were_unread() {
        let mut inbox = holding(&[("c1", 100), ("c2", 200), ("c3", 300)], 400);
        inbox.mark_read("c2");

        let newly_read = inbox.mark_all_read();

        assert_eq!(newly_read, ["c3", "c1"]);
        assert_eq!(inbox.unread_count(), 0);
    }

    #[test]
    fn a_notification_older_than_thirty_days_is_let_go() {
        let inbox = holding(&[("old", 0), ("recent", 2 * DAY)], 31 * DAY);

        assert_eq!(comment_ids(&inbox), ["recent"]);
    }

    #[test]
    fn the_inbox_keeps_the_two_hundred_newest_notifications() {
        let comments: Vec<(String, u64)> = (0..205).map(|n| (format!("c{n}"), n + 1)).collect();
        let comments: Vec<(&str, u64)> = comments
            .iter()
            .map(|(id, secs)| (id.as_str(), *secs))
            .collect();

        let inbox = holding(&comments, 1_000);

        let ids = comment_ids(&inbox);
        assert_eq!(ids.len(), 200);
        assert_eq!(ids.first(), Some(&"c204"));
        assert_eq!(ids.last(), Some(&"c5"));
    }

    #[test]
    fn an_inbox_read_back_lets_go_of_what_aged_out_since() {
        let entries = vec![
            InboxEntry {
                notification: mention("recent", 40 * DAY),
                read: true,
            },
            InboxEntry {
                notification: mention("old", 0),
                read: false,
            },
        ];

        let inbox = InboxEntries::of(entries, at(41 * DAY));

        assert_eq!(comment_ids(&inbox), ["recent"]);
        assert_eq!(inbox.unread_count(), 0);
    }
}
