//! The List opened last, kept in a file across launches so that the next launch opens it again
//! as soon as it can, in place of the user picking it once more. A file that is missing or does
//! not read keeps no List.
//!
//! What it keeps was read from ClickUp with the Session, so the file is deleted as the Session
//! ends, as the caches are.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use clickup::List;
use gpui_kit::{App, AppContext as _, Task};
use serde_json::{Value, json};

use super::selection::SelectedList;
use crate::services::{config_folder, write_atomically};

const FILE_NAME: &str = "last_list.json";
/// The keys of the List kept.
const WORKSPACE_ID_KEY: &str = "workspace_id";
const ID_KEY: &str = "id";
const NAME_KEY: &str = "name";
const COLOR_KEY: &str = "color";
const SPACE_NAME_KEY: &str = "space_name";
const FOLDER_NAME_KEY: &str = "folder_name";

/// The List opened last, with the Workspace that was shown when it opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LastList {
    pub(super) workspace_id: String,
    pub(super) list: SelectedList,
}

/// The file the List opened last is kept in, and the change of it in flight.
#[derive(Default)]
pub(super) struct LastListFile {
    /// Where the List is kept; nowhere without a configuration folder.
    path: Option<PathBuf>,
    /// The change of the file in flight. The next change waits for it, so that the file ends as
    /// the last change left it.
    change: Option<Task<()>>,
}

impl LastListFile {
    /// The List opened last, kept at `path`.
    pub(super) fn at(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            change: None,
        }
    }

    /// The List the file keeps; none when it is missing or does not read.
    pub(super) fn read(&self) -> Option<LastList> {
        let content = std::fs::read(self.path.as_deref()?).ok()?;
        decode(&content)
    }

    /// Keeps `last` in the file, off the UI thread.
    pub(super) fn keep(&mut self, last: &LastList, cx: &App) {
        let content = encode(last);
        self.change(cx, move |path| {
            if let Err(error) = write_atomically(path, &content) {
                eprintln!(
                    "Could not keep the List opened last in {}: {error}",
                    path.display()
                );
            }
        });
    }

    /// Deletes the file, off the UI thread: the next launch opens no List.
    pub(super) fn forget(&mut self, cx: &App) {
        self.change(cx, |path| match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => eprintln!(
                "Could not forget the List opened last in {}: {error}",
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

/// The file of the List opened last, from the environment read through `lookup`; none when the
/// environment names no configuration folder.
pub fn last_list_file(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_folder(lookup).map(|folder| folder.join(FILE_NAME))
}

/// The List `content` holds; none unless it has a Workspace and an identifier.
fn decode(content: &[u8]) -> Option<LastList> {
    let value = serde_json::from_slice::<Value>(content).ok()?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(LastList {
        workspace_id: text(WORKSPACE_ID_KEY)?,
        list: SelectedList {
            list: List {
                id: text(ID_KEY)?,
                name: text(NAME_KEY).unwrap_or_default(),
                color: text(COLOR_KEY),
            },
            space_name: text(SPACE_NAME_KEY).unwrap_or_default(),
            folder_name: text(FOLDER_NAME_KEY),
        },
    })
}

/// `last`, as the file keeps it.
fn encode(last: &LastList) -> Vec<u8> {
    let selected = &last.list;
    let content = json!({
        WORKSPACE_ID_KEY: last.workspace_id,
        ID_KEY: selected.list.id,
        NAME_KEY: selected.list.name,
        COLOR_KEY: selected.list.color,
        SPACE_NAME_KEY: selected.space_name,
        FOLDER_NAME_KEY: selected.folder_name,
    });
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&content).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::services::TestFolder;

    fn sprint_14() -> LastList {
        LastList {
            workspace_id: "333".to_owned(),
            list: SelectedList {
                list: List {
                    id: "901".to_owned(),
                    name: "Sprint 14".to_owned(),
                    color: Some("#e50000".to_owned()),
                },
                space_name: "Product".to_owned(),
                folder_name: Some("Desktop app".to_owned()),
            },
        }
    }

    #[test]
    fn the_file_is_beside_the_preferences() {
        let file = last_list_file(|name| (name == "XDG_CONFIG_HOME").then(|| "/config".to_owned()));

        assert_eq!(
            file,
            Some(PathBuf::from("/config/better-clickup/last_list.json"))
        );
    }

    #[test]
    fn the_list_kept_reads_back_as_it_was() {
        assert_eq!(decode(&encode(&sprint_14())), Some(sprint_14()));
    }

    #[test]
    fn a_folderless_list_reads_back_in_no_folder() {
        let mut last = sprint_14();
        last.list.folder_name = None;

        assert_eq!(decode(&encode(&last)), Some(last));
    }

    #[test]
    fn content_that_does_not_read_keeps_no_list() {
        assert_eq!(decode(b"not json"), None);
    }

    #[test]
    fn a_list_without_its_workspace_is_not_kept() {
        assert_eq!(decode(br#"{ "id": "901", "name": "Sprint 14" }"#), None);
    }

    #[test]
    fn a_missing_file_keeps_no_list() {
        let file = LastListFile::at(PathBuf::from("/nonexistent/better-clickup/last_list.json"));

        assert_eq!(file.read(), None);
    }

    #[test]
    fn forgetting_the_list_after_keeping_it_leaves_no_list() {
        let folder = TestFolder::new("last-list-forget-after-keep");
        let cx = TestAppContext::single();
        let mut file = LastListFile::at(folder.path().join(FILE_NAME));

        cx.update(|cx| {
            file.keep(&sprint_14(), cx);
            file.forget(cx);
        });
        cx.run_until_parked();

        assert_eq!(file.read(), None);
    }
}
