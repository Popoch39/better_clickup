//! When the watch for Notifications last watched each Workspace, kept in a file across launches
//! so that the next launch catches up on what was written while the app was closed. A file that
//! is missing or does not read keeps no time, and a Workspace whose time does not read is left
//! out.
//!
//! The Workspaces kept are those of the Session, so the file is deleted as the Session ends, as
//! the List opened last is.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui_kit::{App, AppContext as _, Task};
use serde_json::{Map, Value};

use crate::services::{config_folder, write_atomically};

const FILE_NAME: &str = "last_watch.json";

/// When each Workspace was last watched, by identifier.
pub(super) type LastWatched = HashMap<String, SystemTime>;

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

    /// The times the file keeps; none when it is missing or does not read.
    pub(super) fn read(&self) -> LastWatched {
        self.path
            .as_deref()
            .and_then(|path| std::fs::read(path).ok())
            .map(|content| decode(&content))
            .unwrap_or_default()
    }

    /// Keeps `last_watched` in the file, off the UI thread.
    pub(super) fn keep(&mut self, last_watched: &LastWatched, cx: &App) {
        let content = encode(last_watched);
        self.change(cx, move |path| {
            if let Err(error) = write_atomically(path, &content) {
                eprintln!(
                    "Could not keep when the Workspaces were last watched in {}: {error}",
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
                "Could not forget when the Workspaces were last watched in {}: {error}",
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

/// The times `content` holds, in milliseconds since the Unix epoch by Workspace.
fn decode(content: &[u8]) -> LastWatched {
    let Ok(Value::Object(times)) = serde_json::from_slice::<Value>(content) else {
        return LastWatched::new();
    };
    times
        .into_iter()
        .filter_map(|(workspace_id, millis)| {
            let at = SystemTime::UNIX_EPOCH + Duration::from_millis(millis.as_u64()?);
            Some((workspace_id, at))
        })
        .collect()
}

/// `last_watched`, as the file keeps it.
fn encode(last_watched: &LastWatched) -> Vec<u8> {
    let times: Map<String, Value> = last_watched
        .iter()
        .map(|(workspace_id, at)| {
            let millis = at
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |since| {
                    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
                });
            (workspace_id.clone(), Value::from(millis))
        })
        .collect();
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&Value::Object(times)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::services::TestFolder;

    fn at_millis(millis: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
    }

    fn two_workspaces() -> LastWatched {
        LastWatched::from([
            ("333".to_owned(), at_millis(1_734_530_000_123)),
            ("444".to_owned(), at_millis(1_734_530_060_000)),
        ])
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
    fn content_that_does_not_read_keeps_no_time() {
        assert_eq!(decode(b"not json"), LastWatched::new());
    }

    #[test]
    fn a_workspace_whose_time_does_not_read_is_left_out() {
        let content = br#"{ "333": 1734530000123, "444": "yesterday" }"#;

        assert_eq!(
            decode(content),
            LastWatched::from([("333".to_owned(), at_millis(1_734_530_000_123))])
        );
    }

    #[test]
    fn a_missing_file_keeps_no_time() {
        let file = LastWatchFile::at(PathBuf::from("/nonexistent/better-clickup/last_watch.json"));

        assert_eq!(file.read(), LastWatched::new());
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

        assert_eq!(file.read(), LastWatched::new());
    }
}
