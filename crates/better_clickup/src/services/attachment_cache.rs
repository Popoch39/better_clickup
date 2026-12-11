//! The Attachments of the Tasks read so far, kept across the boards of a launch and, in a file,
//! across launches: a board shows the covers it knew at once, then reads each Task again to
//! bring them up to date.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use clickup::Attachment;
use gpui_kit::{App, AppContext as _, Global, Task};

/// The file of the Attachments in the cache folder.
const FILE_NAME: &str = "attachments.json";
/// How long after the last change the file is written, so that a board whose reads come back
/// together writes it once.
const SAVE_DELAY: Duration = Duration::from_secs(2);

pub struct AttachmentCache {
    /// Where the Attachments are kept across launches; nowhere without a cache folder.
    file: Option<PathBuf>,
    /// The Attachments of every Task that has some, by the id of the Task.
    by_task: HashMap<String, Vec<Attachment>>,
    /// The write of the file that is due.
    save: Option<Task<()>>,
}

impl Global for AttachmentCache {}

impl AttachmentCache {
    /// Starts the cache with what the file of `folder` kept. A file that is missing or does not
    /// read starts it empty: ClickUp has everything it held.
    pub fn install(folder: Option<&Path>, cx: &mut App) {
        let file = folder.map(|folder| folder.join(FILE_NAME));
        let by_task = file.as_deref().and_then(read_file).unwrap_or_default();
        cx.set_global(Self {
            file,
            by_task,
            save: None,
        });
    }

    /// The Attachments the Task `task_id` was last known to have, when it had some.
    pub fn of<'a>(task_id: &str, cx: &'a App) -> Option<&'a [Attachment]> {
        let cache = cx.try_global::<Self>()?;
        cache.by_task.get(task_id).map(Vec::as_slice)
    }

    /// Keeps `attachments` as those of the Task `task_id`, and writes the file soon. Nothing
    /// is kept where the cache is not installed.
    pub fn remember(task_id: &str, attachments: &[Attachment], cx: &mut App) {
        if !cx.has_global::<Self>() {
            return;
        }
        let cache = cx.global_mut::<Self>();
        if attachments.is_empty() {
            cache.by_task.remove(task_id);
        } else {
            cache
                .by_task
                .insert(task_id.to_owned(), attachments.to_vec());
        }
        Self::save_soon(cx);
    }

    /// Forgets every Attachment and deletes the file.
    pub fn clear(cx: &mut App) {
        if !cx.has_global::<Self>() {
            return;
        }
        let cache = cx.global_mut::<Self>();
        cache.by_task.clear();
        cache.save = None;
        if let Some(file) = cache.file.clone() {
            cx.background_spawn(async move { delete_file(&file) })
                .detach();
        }
    }

    /// Writes the file once nothing changed for [`SAVE_DELAY`], in place of the write that was
    /// due, off the UI thread.
    fn save_soon(cx: &mut App) {
        let cache = cx.global::<Self>();
        let Some(file) = cache.file.clone() else {
            return;
        };
        let content = match serde_json::to_vec(&cache.by_task) {
            Ok(content) => content,
            Err(error) => {
                eprintln!("Could not write the Attachments to keep: {error}");
                return;
            }
        };
        let executor = cx.background_executor().clone();
        let save = cx.background_spawn(async move {
            executor.timer(SAVE_DELAY).await;
            if let Err(error) = write_file(&file, &content) {
                eprintln!(
                    "Could not keep the Attachments in {}: {error}",
                    file.display()
                );
            }
        });
        cx.global_mut::<Self>().save = Some(save);
    }
}

/// What `file` kept, unless it is missing or does not read.
fn read_file(file: &Path) -> Option<HashMap<String, Vec<Attachment>>> {
    let content = std::fs::read(file).ok()?;
    serde_json::from_slice(&content).ok()
}

/// Writes `content` to `file` whole or not at all: beside it first, then in its place.
fn write_file(file: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("json.part");
    std::fs::write(&beside, content)?;
    std::fs::rename(&beside, file)
}

/// Deletes `file`; one that is not there is deleted already.
fn delete_file(file: &Path) {
    if let Err(error) = std::fs::remove_file(file)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("Could not delete {}: {error}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::services::test_folder::TestFolder;

    fn screenshot() -> Attachment {
        Attachment {
            id: "shot".to_owned(),
            name: "shot.png".to_owned(),
            extension: Some("png".to_owned()),
            url: "https://attachments.example/shot.png".to_owned(),
            thumbnail_url: Some("https://attachments.example/shot_large.png".to_owned()),
        }
    }

    fn kept(task_id: &str, cx: &TestAppContext) -> Option<Vec<Attachment>> {
        cx.read(|cx| AttachmentCache::of(task_id, cx).map(<[Attachment]>::to_vec))
    }

    #[test]
    fn the_attachments_of_a_task_are_kept_for_the_next_board() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));

        cx.update(|cx| AttachmentCache::remember("a", &[screenshot()], cx));

        assert_eq!(kept("a", &cx), Some(vec![screenshot()]));
    }

    #[test]
    fn a_task_that_lost_its_attachments_is_no_longer_kept() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        cx.update(|cx| AttachmentCache::remember("a", &[screenshot()], cx));

        cx.update(|cx| AttachmentCache::remember("a", &[], cx));

        assert_eq!(kept("a", &cx), None);
    }

    #[test]
    fn nothing_is_kept_where_the_cache_is_not_installed() {
        let cx = TestAppContext::single();

        cx.update(|cx| AttachmentCache::remember("a", &[screenshot()], cx));

        assert_eq!(kept("a", &cx), None);
    }

    #[test]
    fn the_next_launch_starts_with_what_the_file_kept() {
        let folder = TestFolder::new("attachments-next-launch");
        let by_task = HashMap::from([("a".to_owned(), vec![screenshot()])]);
        let content = serde_json::to_vec(&by_task).expect("the Attachments serialize");
        write_file(&folder.path().join(FILE_NAME), &content).expect("the file writes");

        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));

        assert_eq!(kept("a", &cx), Some(vec![screenshot()]));
    }

    #[test]
    fn a_file_that_does_not_read_starts_the_cache_empty() {
        let folder = TestFolder::new("attachments-unreadable");
        write_file(&folder.path().join(FILE_NAME), b"not json").expect("the file writes");

        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));

        assert_eq!(kept("a", &cx), None);
    }

    #[test]
    fn clearing_forgets_every_attachment() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        cx.update(|cx| AttachmentCache::remember("a", &[screenshot()], cx));

        cx.update(AttachmentCache::clear);

        assert_eq!(kept("a", &cx), None);
    }
}
