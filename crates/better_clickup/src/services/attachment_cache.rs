//! The Attachments of the Tasks read so far, kept across the boards of a launch and, in a file,
//! across launches: a board shows the covers it knew at once, then reads each Task again to
//! bring them up to date, unless another board of this launch read it moments ago.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clickup::Attachment;
use gpui_kit::{App, AppContext as _, Global, Task};

use super::atomic_file::write_atomically;

/// The file of the Attachments in the cache folder.
const FILE_NAME: &str = "attachments.json";
/// How long after the last change the file is written, so that a board whose reads come back
/// together writes it once.
const SAVE_DELAY: Duration = Duration::from_secs(2);
/// How long the Attachments read are taken as those of the Task, by the next boards of the
/// launch, without reading it again: a board opened again soon spends none of the rate limit of
/// ClickUp on them, and the addresses ClickUp signed for their files still work.
const FRESH_FOR: Duration = Duration::from_secs(5 * 60);

pub struct AttachmentCache {
    /// Where the Attachments are kept across launches; nowhere without a cache folder.
    file: Option<PathBuf>,
    /// The Attachments of every Task that has some, by the id of the Task.
    by_task: HashMap<String, Vec<Attachment>>,
    /// When the Attachments of each Task read this launch were last read, even none.
    read_at: HashMap<String, Instant>,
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
            read_at: HashMap::new(),
            save: None,
        });
    }

    /// The Attachments the Task `task_id` was last known to have, when it had some.
    pub fn of<'a>(task_id: &str, cx: &'a App) -> Option<&'a [Attachment]> {
        let cache = cx.try_global::<Self>()?;
        cache.by_task.get(task_id).map(Vec::as_slice)
    }

    /// The Attachments of the Task `task_id`, none when it has none, when they were read less
    /// than [`FRESH_FOR`] before `now`.
    pub fn fresh<'a>(task_id: &str, now: Instant, cx: &'a App) -> Option<&'a [Attachment]> {
        let cache = cx.try_global::<Self>()?;
        let read_at = cache.read_at.get(task_id)?;
        (now.saturating_duration_since(*read_at) < FRESH_FOR)
            .then(|| cache.by_task.get(task_id).map_or(&[][..], Vec::as_slice))
    }

    /// Notes that the Attachments of the Task `task_id` were read at `now`, whatever they are.
    /// Nothing is noted where the cache is not installed.
    pub fn note_read(task_id: &str, now: Instant, cx: &mut App) {
        if cx.has_global::<Self>() {
            let cache = cx.global_mut::<Self>();
            cache.read_at.insert(task_id.to_owned(), now);
        }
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
        cache.read_at.clear();
        cache.save = None;
        if let Some(file) = cache.file.clone() {
            cx.background_spawn(async move { delete_file(&file) })
                .detach();
        }
    }

    /// Writes the file once nothing changed for [`SAVE_DELAY`], in place of the write that was
    /// due. The Attachments are put in words once, when the write is due, rather than at each
    /// change: the reads of a board come back one card at a time. The file is written off the UI
    /// thread.
    fn save_soon(cx: &mut App) {
        let Some(file) = cx.global::<Self>().file.clone() else {
            return;
        };
        let save = cx.spawn(async move |cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            // A cache cleared or no longer installed has nothing left to keep.
            let content = cx
                .try_read_global(|cache: &Self, _| serialize(&cache.by_task))
                .flatten();
            let Some(content) = content else {
                return;
            };
            cx.background_spawn(async move {
                if let Err(error) = write_atomically(&file, &content) {
                    eprintln!(
                        "Could not keep the Attachments in {}: {error}",
                        file.display()
                    );
                }
            })
            .await;
        });
        cx.global_mut::<Self>().save = Some(save);
    }
}

/// The Attachments `by_task` in the words of the file; none when they do not serialize.
fn serialize(by_task: &HashMap<String, Vec<Attachment>>) -> Option<Vec<u8>> {
    serde_json::to_vec(by_task)
        .inspect_err(|error| eprintln!("Could not write the Attachments to keep: {error}"))
        .ok()
}

/// What `file` kept, unless it is missing or does not read.
fn read_file(file: &Path) -> Option<HashMap<String, Vec<Attachment>>> {
    let content = std::fs::read(file).ok()?;
    serde_json::from_slice(&content).ok()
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
        write_atomically(&folder.path().join(FILE_NAME), &content).expect("the file writes");

        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));

        assert_eq!(kept("a", &cx), Some(vec![screenshot()]));
    }

    #[test]
    fn a_file_that_does_not_read_starts_the_cache_empty() {
        let folder = TestFolder::new("attachments-unreadable");
        write_atomically(&folder.path().join(FILE_NAME), b"not json").expect("the file writes");

        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));

        assert_eq!(kept("a", &cx), None);
    }

    #[test]
    fn the_attachments_of_a_task_read_moments_ago_are_fresh() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        let now = Instant::now();
        cx.update(|cx| {
            AttachmentCache::remember("a", &[screenshot()], cx);
            AttachmentCache::note_read("a", now, cx);
        });

        let fresh = cx.read(|cx| AttachmentCache::fresh("a", now, cx).map(<[Attachment]>::to_vec));

        assert_eq!(fresh, Some(vec![screenshot()]));
    }

    #[test]
    fn a_task_read_moments_ago_without_attachments_is_fresh_with_none() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        let now = Instant::now();
        cx.update(|cx| AttachmentCache::note_read("a", now, cx));

        let fresh = cx.read(|cx| AttachmentCache::fresh("a", now, cx).map(<[Attachment]>::len));

        assert_eq!(fresh, Some(0));
    }

    #[test]
    fn the_attachments_of_a_task_read_long_ago_are_no_longer_fresh() {
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(None, cx));
        let read_at = Instant::now();
        cx.update(|cx| AttachmentCache::note_read("a", read_at, cx));

        let later = read_at + FRESH_FOR;
        let fresh = cx.read(|cx| AttachmentCache::fresh("a", later, cx).is_some());

        assert!(!fresh);
    }

    #[test]
    fn a_task_never_read_this_launch_is_not_fresh() {
        let folder = TestFolder::new("attachments-not-fresh");
        let by_task = HashMap::from([("a".to_owned(), vec![screenshot()])]);
        let content = serde_json::to_vec(&by_task).expect("the Attachments serialize");
        write_atomically(&folder.path().join(FILE_NAME), &content).expect("the file writes");
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));

        let fresh = cx.read(|cx| AttachmentCache::fresh("a", Instant::now(), cx).is_some());

        assert!(!fresh);
    }

    #[test]
    fn the_file_keeps_what_was_remembered_once_nothing_changed_for_a_while() {
        let folder = TestFolder::new("attachments-saved");
        let cx = TestAppContext::single();
        cx.update(|cx| AttachmentCache::install(Some(folder.path()), cx));
        cx.update(|cx| {
            AttachmentCache::remember("a", &[screenshot()], cx);
            AttachmentCache::remember("b", &[screenshot()], cx);
        });

        cx.executor().advance_clock(SAVE_DELAY);
        cx.run_until_parked();

        let saved = read_file(&folder.path().join(FILE_NAME)).map(|by_task| by_task.len());
        assert_eq!(saved, Some(2));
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
