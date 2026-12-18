//! The file the Inbox is kept in: where it lies, and what it holds, as JSON. A file that is
//! missing or does not read holds no Notification; a Notification it holds that does not read is
//! left out, and the others kept.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use clickup::{List, User};
use serde_json::{Value, json};

use super::entries::InboxEntry;
use crate::services::config_folder;
use crate::session::{Notification, NotificationKind, SelectedList, WatchedTask};

const FILE_NAME: &str = "inbox.json";
/// The key of the Notifications, the newest first.
const ENTRIES_KEY: &str = "notifications";
/// The keys of a Notification, and the values of its kind.
const KIND_KEY: &str = "kind";
const MENTIONED: &str = "mentioned";
const MENTIONED_USER_GROUP: &str = "mentioned_user_group";
const ASSIGNED_COMMENT: &str = "assigned_comment";
const REPLIED_TO_YOU: &str = "replied_to_you";
/// The name of the User group a Mention of a group names.
const GROUP_NAME_KEY: &str = "group_name";
const THREAD_ID_KEY: &str = "thread_id";
const WORKSPACE_ID_KEY: &str = "workspace_id";
const COMMENT_ID_KEY: &str = "comment_id";
const EXCERPT_KEY: &str = "excerpt";
const DATE_KEY: &str = "date";
const READ_KEY: &str = "read";
const TASK_KEY: &str = "task";
const AUTHOR_KEY: &str = "author";
/// The keys of its Task, and of where the Task sits.
const ID_KEY: &str = "id";
const NAME_KEY: &str = "name";
const LIST_ID_KEY: &str = "list_id";
const LIST_NAME_KEY: &str = "list_name";
const LIST_COLOR_KEY: &str = "list_color";
const SPACE_NAME_KEY: &str = "space_name";
const FOLDER_NAME_KEY: &str = "folder_name";
/// The keys of its author.
const USERNAME_KEY: &str = "username";
const INITIALS_KEY: &str = "initials";
const COLOR_KEY: &str = "color";
const AVATAR_URL_KEY: &str = "avatar_url";

/// The file of the Inbox, from the environment read through `lookup`; none when the environment
/// names no configuration folder.
pub(super) fn inbox_file(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_folder(lookup).map(|folder| folder.join(FILE_NAME))
}

/// What `file` keeps; nothing when it is missing or does not read.
pub(super) fn read_inbox(file: &Path) -> Vec<InboxEntry> {
    std::fs::read(file)
        .map(|content| decode(&content))
        .unwrap_or_default()
}

/// The Notifications `content` holds, but for those that do not read.
pub(super) fn decode(content: &[u8]) -> Vec<InboxEntry> {
    let Ok(value) = serde_json::from_slice::<Value>(content) else {
        return Vec::new();
    };
    value
        .get(ENTRIES_KEY)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(decode_entry)
        .collect()
}

/// `entries`, as the file keeps them. A Comment is kept as its excerpt alone.
pub(super) fn encode(entries: &[InboxEntry]) -> Vec<u8> {
    let entries: Vec<Value> = entries.iter().map(encode_entry).collect();
    let content = json!({ ENTRIES_KEY: entries });
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&content).unwrap_or_default()
}

fn encode_entry(entry: &InboxEntry) -> Value {
    let notification = &entry.notification;
    let (task, author) = (&notification.task, &notification.author);
    json!({
        KIND_KEY: kind_name(&notification.kind),
        GROUP_NAME_KEY: group_name(&notification.kind),
        THREAD_ID_KEY: notification.thread_id,
        WORKSPACE_ID_KEY: notification.workspace_id,
        COMMENT_ID_KEY: notification.comment_id,
        EXCERPT_KEY: notification.excerpt(),
        DATE_KEY: millis(notification.date),
        READ_KEY: entry.read,
        TASK_KEY: {
            ID_KEY: task.id,
            NAME_KEY: task.name,
            LIST_ID_KEY: task.list.list.id,
            LIST_NAME_KEY: task.list.list.name,
            LIST_COLOR_KEY: task.list.list.color,
            SPACE_NAME_KEY: task.list.space_name,
            FOLDER_NAME_KEY: task.list.folder_name,
        },
        AUTHOR_KEY: {
            ID_KEY: author.id,
            USERNAME_KEY: author.username,
            INITIALS_KEY: author.initials,
            COLOR_KEY: author.color,
            AVATAR_URL_KEY: author.avatar_url,
        },
    })
}

/// The Notification `value` holds; none unless it has a known kind, a Workspace, a Comment, a
/// date, and a Task with its List.
fn decode_entry(value: &Value) -> Option<InboxEntry> {
    let kind = decode_kind(value.get(KIND_KEY)?.as_str()?, value)?;
    let date = SystemTime::UNIX_EPOCH + Duration::from_millis(value.get(DATE_KEY)?.as_u64()?);
    let notification = Notification {
        kind,
        workspace_id: text(value, WORKSPACE_ID_KEY)?,
        task: decode_task(value.get(TASK_KEY)?)?,
        comment_id: text(value, COMMENT_ID_KEY)?,
        thread_id: text(value, THREAD_ID_KEY),
        author: decode_author(value.get(AUTHOR_KEY)),
        text: text(value, EXCERPT_KEY).unwrap_or_default(),
        date,
    };
    Some(InboxEntry {
        notification,
        read: value
            .get(READ_KEY)
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn decode_task(value: &Value) -> Option<WatchedTask> {
    Some(WatchedTask {
        id: text(value, ID_KEY)?,
        name: text(value, NAME_KEY).unwrap_or_default(),
        list: SelectedList {
            list: List {
                id: text(value, LIST_ID_KEY)?,
                name: text(value, LIST_NAME_KEY).unwrap_or_default(),
                color: text(value, LIST_COLOR_KEY),
            },
            space_name: text(value, SPACE_NAME_KEY).unwrap_or_default(),
            folder_name: text(value, FOLDER_NAME_KEY),
        },
    })
}

/// The author `value` holds; one with no name when it does not read, as the rest of the
/// Notification still does.
fn decode_author(value: Option<&Value>) -> User {
    let field = |key: &str| value.and_then(|value| text(value, key));
    User {
        id: field(ID_KEY).unwrap_or_default(),
        username: field(USERNAME_KEY).unwrap_or_default(),
        initials: field(INITIALS_KEY),
        color: field(COLOR_KEY),
        avatar_url: field(AVATAR_URL_KEY),
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn kind_name(kind: &NotificationKind) -> &'static str {
    match kind {
        NotificationKind::Mentioned => MENTIONED,
        NotificationKind::MentionedUserGroup { .. } => MENTIONED_USER_GROUP,
        NotificationKind::AssignedComment => ASSIGNED_COMMENT,
        NotificationKind::RepliedToYou => REPLIED_TO_YOU,
    }
}

/// The name of the User group `kind` names, for a Mention of a group.
fn group_name(kind: &NotificationKind) -> Option<&str> {
    match kind {
        NotificationKind::MentionedUserGroup { name } => Some(name),
        NotificationKind::Mentioned
        | NotificationKind::AssignedComment
        | NotificationKind::RepliedToYou => None,
    }
}

/// The kind named `name`, with what else of `value` it needs; none for a kind written by a
/// later version that this one does not know.
fn decode_kind(name: &str, value: &Value) -> Option<NotificationKind> {
    match name {
        MENTIONED => Some(NotificationKind::Mentioned),
        MENTIONED_USER_GROUP => Some(NotificationKind::MentionedUserGroup {
            name: text(value, GROUP_NAME_KEY)?,
        }),
        ASSIGNED_COMMENT => Some(NotificationKind::AssignedComment),
        REPLIED_TO_YOU => Some(NotificationKind::RepliedToYou),
        _ => None,
    }
}

/// `instant` in milliseconds since the Unix epoch.
fn millis(instant: SystemTime) -> u64 {
    instant
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::entries::fixtures::mention;

    fn comment_ids(entries: &[InboxEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.notification.comment_id.as_str())
            .collect()
    }

    #[test]
    fn the_file_is_beside_the_preferences() {
        let file = inbox_file(|name| (name == "XDG_CONFIG_HOME").then(|| "/config".to_owned()));

        assert_eq!(
            file,
            Some(PathBuf::from("/config/better-clickup/inbox.json"))
        );
    }

    #[test]
    fn the_notifications_kept_read_back_as_they_were() {
        let entries = vec![
            InboxEntry {
                notification: mention("c2", 200),
                read: false,
            },
            InboxEntry {
                notification: mention("c1", 100),
                read: true,
            },
        ];

        assert_eq!(decode(&encode(&entries)), entries);
    }

    #[test]
    fn a_reply_and_a_mention_of_a_group_read_back_as_they_were() {
        let mut reply = mention("c2", 200);
        reply.kind = NotificationKind::RepliedToYou;
        reply.thread_id = Some("c1".to_owned());
        let mut group = mention("c3", 300);
        group.kind = NotificationKind::MentionedUserGroup {
            name: "Design".to_owned(),
        };
        let entries: Vec<InboxEntry> = [group, reply]
            .into_iter()
            .map(|notification| InboxEntry {
                notification,
                read: false,
            })
            .collect();

        assert_eq!(decode(&encode(&entries)), entries);
    }

    #[test]
    fn a_long_comment_is_kept_as_its_excerpt() {
        let mut notification = mention("c1", 100);
        notification.text = "word ".repeat(40);
        let entries = vec![InboxEntry {
            notification: notification.clone(),
            read: false,
        }];

        let kept = decode(&encode(&entries));

        assert_eq!(kept[0].notification.text, notification.excerpt());
    }

    #[test]
    fn content_that_does_not_read_holds_no_notification() {
        assert_eq!(decode(b"not json"), []);
    }

    #[test]
    fn a_notification_that_does_not_read_is_left_out() {
        let kept = encode(&[InboxEntry {
            notification: mention("c1", 100),
            read: false,
        }]);
        let kept: Value = serde_json::from_slice(&kept).expect("the file reads");
        let content = json!({ ENTRIES_KEY: [
            { KIND_KEY: "status_changed", WORKSPACE_ID_KEY: "333" },
            kept[ENTRIES_KEY][0],
            { KIND_KEY: MENTIONED, COMMENT_ID_KEY: "no task" },
        ] });

        let entries = decode(content.to_string().as_bytes());

        assert_eq!(comment_ids(&entries), ["c1"]);
    }

    #[test]
    fn a_missing_file_holds_no_notification() {
        let entries = read_inbox(Path::new("/nonexistent/better-clickup/inbox.json"));

        assert_eq!(entries, []);
    }
}
