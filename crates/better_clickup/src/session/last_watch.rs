//! What the next launch of the watch for Notifications catches up from, kept in a file across
//! launches: when the watch last watched each Workspace, and the Tasks it followed then with
//! their reply counts, so that a reply written while the app was closed still gives a
//! Notification. A file that is missing or does not read keeps nothing, and a Workspace or a
//! followed Task that does not read is left out.
//!
//! What is kept was read with the Session, so the file is deleted as the Session ends, as the
//! List opened last is.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui_kit::{App, AppContext as _, Task};
use serde_json::{Map, Value, json};

use super::kept_task::{decode_watched_task, encode_watched_task};
use super::watch::{FollowedTask, LastWatch};
use crate::services::{config_folder, write_atomically};

const FILE_NAME: &str = "last_watch.json";
/// The key of when each Workspace was last watched, in milliseconds by identifier.
const WATCHED_KEY: &str = "watched";
/// The key of the followed Tasks, and the keys of each.
const FOLLOWED_KEY: &str = "followed";
const WORKSPACE_ID_KEY: &str = "workspace_id";
const TASK_KEY: &str = "task";
const INVOLVED_AT_KEY: &str = "involved_at";
const REPLY_COUNTS_KEY: &str = "reply_counts";

/// The file the times of the last watch are kept in, and the change of it in flight.
#[derive(Default)]
pub(super) struct LastWatchFile {
    /// Where the times are kept; nowhere without a configuration folder.
    path: Option<PathBuf>,
    /// The change of the file in flight. The next change waits for it, so that the file ends as
    /// the last change left it.
    change: Option<Task<()>>,
}

impl LastWatchFile {
    /// The times of the last watch, kept at `path`.
    pub(super) fn at(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            change: None,
        }
    }

    /// What the file keeps; nothing when it is missing or does not read.
    pub(super) fn read(&self) -> LastWatch {
        self.path
            .as_deref()
            .and_then(|path| std::fs::read(path).ok())
            .map(|content| decode(&content))
            .unwrap_or_default()
    }

    /// Keeps `last_watch` in the file, off the UI thread.
    pub(super) fn keep(&mut self, last_watch: &LastWatch, cx: &App) {
        let content = encode(last_watch);
        self.change(cx, move |path| {
            if let Err(error) = write_atomically(path, &content) {
                eprintln!(
                    "Could not keep the last watch in {}: {error}",
                    path.display()
                );
            }
        });
    }

    /// Deletes the file, off the UI thread: the next launch catches up on nothing.
    pub(super) fn forget(&mut self, cx: &App) {
        self.change(cx, |path| match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => eprintln!(
                "Could not forget the last watch in {}: {error}",
                path.display()
            ),
        });
    }

    /// Runs `work` on the file off the UI thread, once the change in flight is done.
    fn change(&mut self, cx: &App, work: impl FnOnce(&Path) + Send + 'static) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let previous = self.change.take();
        self.change = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            work(&path);
        }));
    }
}

/// The file of the times of the last watch, from the environment read through `lookup`; none
/// when the environment names no configuration folder.
pub fn last_watch_file(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_folder(lookup).map(|folder| folder.join(FILE_NAME))
}

/// What `content` holds, but for what does not read.
fn decode(content: &[u8]) -> LastWatch {
    let Ok(value) = serde_json::from_slice::<Value>(content) else {
        return LastWatch::default();
    };
    let watched = value
        .get(WATCHED_KEY)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(workspace_id, millis)| Some((workspace_id.clone(), instant(millis)?)))
        .collect();
    let followed = value
        .get(FOLLOWED_KEY)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(decode_followed)
        .map(|followed| (followed.task.id.clone(), followed))
        .collect();
    LastWatch { watched, followed }
}

/// The followed Task `value` holds; none unless it has a Workspace, a Task and when the
/// Authorized User was last involved in it.
fn decode_followed(value: &Value) -> Option<FollowedTask> {
    let reply_counts = value
        .get(REPLY_COUNTS_KEY)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(comment_id, count)| {
            let count = u32::try_from(count.as_u64()?).ok()?;
            Some((comment_id.clone(), count))
        })
        .collect();
    Some(FollowedTask {
        workspace_id: value.get(WORKSPACE_ID_KEY)?.as_str()?.to_owned(),
        task: decode_watched_task(value.get(TASK_KEY)?)?,
        involved_at: instant(value.get(INVOLVED_AT_KEY)?)?,
        reply_counts,
    })
}

/// `last_watch`, as the file keeps it.
fn encode(last_watch: &LastWatch) -> Vec<u8> {
    let watched: Map<String, Value> = last_watch
        .watched
        .iter()
        .map(|(workspace_id, at)| (workspace_id.clone(), Value::from(millis(*at))))
        .collect();
    let followed: Vec<Value> = last_watch.followed.values().map(encode_followed).collect();
    let content = json!({ WATCHED_KEY: watched, FOLLOWED_KEY: followed });
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&content).unwrap_or_default()
}

fn encode_followed(followed: &FollowedTask) -> Value {
    json!({
        WORKSPACE_ID_KEY: followed.workspace_id,
        TASK_KEY: encode_watched_task(&followed.task),
        INVOLVED_AT_KEY: millis(followed.involved_at),
        REPLY_COUNTS_KEY: followed.reply_counts,
    })
}

/// The instant `millis` gives in milliseconds since the Unix epoch, when it reads.
fn instant(millis: &Value) -> Option<SystemTime> {
    Some(SystemTime::UNIX_EPOCH + Duration::from_millis(millis.as_u64()?))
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
    use std::collections::HashMap;

    use clickup::List;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::services::TestFolder;
    use crate::session::notification::WatchedTask;
    use crate::session::selection::SelectedList;

    fn at_millis(millis: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
    }

    fn two_workspaces() -> LastWatch {
        LastWatch {
            watched: HashMap::from([
                ("333".to_owned(), at_millis(1_734_530_000_123)),
                ("444".to_owned(), at_millis(1_734_530_060_000)),
            ]),
            ..LastWatch::default()
        }
    }

    /// The Workspaces of [`two_workspaces`], following the Task "9hx" whose Comment "c0" had 2
    /// replies.
    fn following_a_task() -> LastWatch {
        let task = WatchedTask {
            id: "9hx".to_owned(),
            name: "Ship the release".to_owned(),
            list: SelectedList {
                list: List {
                    id: "900".to_owned(),
                    name: "Sprint 14".to_owned(),
                    color: Some("#7b68ee".to_owned()),
                },
                space_name: "Product".to_owned(),
                folder_name: Some("Q4".to_owned()),
            },
        };
        let followed = FollowedTask {
            workspace_id: "333".to_owned(),
            task,
            involved_at: at_millis(1_734_529_000_000),
            reply_counts: HashMap::from([("c0".to_owned(), 2)]),
        };
        LastWatch {
            followed: HashMap::from([("9hx".to_owned(), followed)]),
            ..two_workspaces()
        }
    }

    #[test]
    fn the_file_is_beside_the_preferences() {
        let file =
            last_watch_file(|name| (name == "XDG_CONFIG_HOME").then(|| "/config".to_owned()));

        assert_eq!(
            file,
            Some(PathBuf::from("/config/better-clickup/last_watch.json"))
        );
    }

    #[test]
    fn the_times_kept_read_back_as_they_were() {
        assert_eq!(decode(&encode(&two_workspaces())), two_workspaces());
    }

    #[test]
    fn the_followed_tasks_kept_read_back_as_they_were() {
        assert_eq!(decode(&encode(&following_a_task())), following_a_task());
    }

    #[test]
    fn content_that_does_not_read_keeps_nothing() {
        assert_eq!(decode(b"not json"), LastWatch::default());
    }

    #[test]
    fn a_workspace_whose_time_does_not_read_is_left_out() {
        let content = br#"{ "watched": { "333": 1734530000123, "444": "yesterday" } }"#;

        assert_eq!(
            decode(content).watched,
            HashMap::from([("333".to_owned(), at_millis(1_734_530_000_123))])
        );
    }

    #[test]
    fn a_followed_task_that_does_not_read_is_left_out() {
        let content = br#"{ "followed": [ { "workspace_id": "333", "task": { "id": "9hx" } } ] }"#;

        assert!(decode(content).followed.is_empty());
    }

    #[test]
    fn a_missing_file_keeps_no_time() {
        let file = LastWatchFile::at(PathBuf::from("/nonexistent/better-clickup/last_watch.json"));

        assert_eq!(file.read(), LastWatch::default());
    }

    #[test]
    fn the_next_launch_reads_the_times_kept() {
        let folder = TestFolder::new("last-watch-keep");
        let cx = TestAppContext::single();
        let mut file = LastWatchFile::at(folder.path().join(FILE_NAME));

        cx.update(|cx| file.keep(&two_workspaces(), cx));
        cx.run_until_parked();

        assert_eq!(file.read(), two_workspaces());
    }

    #[test]
    fn forgetting_the_times_after_keeping_them_leaves_none() {
        let folder = TestFolder::new("last-watch-forget-after-keep");
        let cx = TestAppContext::single();
        let mut file = LastWatchFile::at(folder.path().join(FILE_NAME));

        cx.update(|cx| {
            file.keep(&two_workspaces(), cx);
            file.forget(cx);
        });
        cx.run_until_parked();

        assert_eq!(file.read(), LastWatch::default());
    }
}
