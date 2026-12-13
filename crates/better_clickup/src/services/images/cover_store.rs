//! The covers fitted so far, kept on disk: a cover read from there skips the download of its
//! image, its decoding and its fitting, so a board opened again shows its covers at once.
//!
//! Each cover is a PNG file named after what it was fitted from, beside the first frame of the
//! image it was fitted from, so that a cover of another size needs no download. The folder is
//! held under [`MAX_BYTES`] by deleting the oldest files at each launch.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{App, AppContext as _, Global, RenderImage};
use image::ImageFormat;

use super::cover_loader::CoverSource;
use super::resample::{first_frame, still};

/// How much the covers may take on disk.
const MAX_BYTES: u64 = 128 * 1024 * 1024;
const EXTENSION: &str = "png";

pub struct CoverStore {
    folder: PathBuf,
}

impl Global for CoverStore {}

impl CoverStore {
    /// Keeps the covers in `folder`, and trims what earlier launches left there, off the UI
    /// thread.
    pub fn install(folder: PathBuf, cx: &mut App) {
        let trimmed = folder.clone();
        cx.background_spawn(async move { trim(&trimmed, MAX_BYTES) })
            .detach();
        cx.set_global(Self { folder });
    }

    /// Deletes every cover kept, off the UI thread.
    pub fn clear(cx: &mut App) {
        let Some(store) = cx.try_global::<Self>() else {
            return;
        };
        let folder = store.folder.clone();
        cx.background_spawn(async move { trim(&folder, 0) })
            .detach();
    }

    /// The file of the cover fitted from `source`, where covers are kept.
    pub(super) fn file_of(source: &CoverSource, cx: &App) -> Option<PathBuf> {
        let store = cx.try_global::<Self>()?;
        Some(store.folder.join(file_name(source)))
    }

    /// The file of the image `source` is fitted from, as it was downloaded, where covers are
    /// kept.
    pub(super) fn original_of(source: &CoverSource, cx: &App) -> Option<PathBuf> {
        let store = cx.try_global::<Self>()?;
        Some(store.folder.join(original_file_name(source)))
    }
}

/// The name of the file of the cover fitted from `source`: the same wherever its image is read
/// from, and whichever attempt fitted it.
fn file_name(source: &CoverSource) -> String {
    let mut hasher = DefaultHasher::new();
    source.fitted().hash(&mut hasher);
    format!("{:016x}.{EXTENSION}", hasher.finish())
}

/// The name of the file of the image `source` is fitted from: the same for every size, wherever
/// it is read from, and whichever attempt.
fn original_file_name(source: &CoverSource) -> String {
    let mut hasher = DefaultHasher::new();
    source.original().hash(&mut hasher);
    format!("original-{:016x}.{EXTENSION}", hasher.finish())
}

/// The cover kept in `file`, unless there is none or it does not read.
pub(super) fn read(file: &Path) -> Option<Arc<RenderImage>> {
    let content = std::fs::read(file).ok()?;
    let pixels = image::load_from_memory_with_format(&content, ImageFormat::Png).ok()?;
    Some(still(pixels.into_rgba8()))
}

/// Keeps `cover` in `file`, whole or not at all: beside it first, then in its place. Its
/// pixels are written in the order gpui holds them, which [`read`] gives back as they were.
pub(super) fn write(file: &Path, cover: &RenderImage) -> anyhow::Result<()> {
    let pixels = first_frame(cover).ok_or_else(|| anyhow::anyhow!("the cover has no pixels"))?;
    let mut content = Cursor::new(Vec::new());
    pixels.write_to(&mut content, ImageFormat::Png)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("part");
    std::fs::write(&beside, content.into_inner())?;
    std::fs::rename(&beside, file)?;
    Ok(())
}

/// Deletes the oldest covers of `folder` until those left take `max_bytes` at most. A folder
/// that is not there has nothing to trim.
fn trim(folder: &Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut covers: Vec<(SystemTime, u64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            let written = metadata.modified().ok()?;
            metadata
                .is_file()
                .then(|| (written, metadata.len(), entry.path()))
        })
        .collect();
    // The newest first: what is past the limit is the oldest.
    covers.sort_by_key(|(written, ..)| std::cmp::Reverse(*written));
    let mut kept_bytes = 0;
    for (_, bytes, file) in covers {
        kept_bytes += bytes;
        if kept_bytes > max_bytes
            && let Err(error) = std::fs::remove_file(&file)
        {
            eprintln!("Could not delete the cover {}: {error}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use image::RgbaImage;

    use super::*;
    use crate::services::images::cover_loader::Fit;
    use crate::services::test_folder::TestFolder;

    fn cover() -> Arc<RenderImage> {
        still(RgbaImage::from_fn(4, 2, |x, y| {
            image::Rgba([x as u8 * 60, y as u8 * 100, 30, 255])
        }))
    }

    /// Writes a file of `bytes` bytes in `folder`, last written `age` seconds ago.
    fn old_file(folder: &Path, name: &str, bytes: usize, age: u64) {
        let file = folder.join(name);
        std::fs::write(&file, vec![0; bytes]).expect("the file writes");
        let written = SystemTime::now() - Duration::from_secs(age);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|file| file.set_modified(written))
            .expect("the file is dated");
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("the folder reads")
            .map(|entry| {
                entry
                    .expect("the entry reads")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_cover_has_one_file_wherever_its_image_is_read_from_and_whichever_attempt() {
        let source = |uri: &'static str, attempt| CoverSource {
            image: "shot.png".into(),
            uri: uri.into(),
            width: 492,
            height: 256,
            fit: Fit::Cover,
            attempt,
        };

        let first = file_name(&source(
            "https://attachments.example/shot.png?authz_token=one",
            0,
        ));
        let again = file_name(&source(
            "https://attachments.example/shot.png?authz_token=two",
            1,
        ));

        assert_eq!(first, again);
    }

    #[test]
    fn an_image_has_one_original_file_for_every_size_of_its_covers() {
        let source = |uri: &'static str, width, attempt| CoverSource {
            image: "shot.png".into(),
            uri: uri.into(),
            width,
            height: 256,
            fit: Fit::Cover,
            attempt,
        };
        let card = source(
            "https://attachments.example/shot.png?authz_token=one",
            492,
            0,
        );
        let sheet = source(
            "https://attachments.example/shot.png?authz_token=two",
            1540,
            1,
        );

        assert_eq!(original_file_name(&card), original_file_name(&sheet));
    }

    #[test]
    fn the_original_of_an_image_is_not_kept_in_the_file_of_a_cover() {
        let source = CoverSource {
            image: "shot.png".into(),
            uri: "https://attachments.example/shot.png".into(),
            width: 492,
            height: 256,
            fit: Fit::Cover,
            attempt: 0,
        };

        assert_ne!(original_file_name(&source), file_name(&source));
    }

    #[test]
    fn a_cover_kept_reads_back_as_it_was() {
        let folder = TestFolder::new("covers-read-back");
        let file = folder.path().join("covers").join("a.png");

        write(&file, &cover()).expect("the cover is kept");
        let kept = read(&file).expect("the cover reads back");

        assert_eq!(kept.as_bytes(0), cover().as_bytes(0));
    }

    #[test]
    fn a_file_that_is_no_cover_reads_as_none() {
        let folder = TestFolder::new("covers-unreadable");
        let file = folder.path().join("a.png");
        std::fs::write(&file, b"not a picture").expect("the file writes");

        assert!(read(&file).is_none());
    }

    #[test]
    fn trimming_deletes_the_oldest_covers_past_the_limit() {
        let folder = TestFolder::new("covers-trim");
        old_file(folder.path(), "oldest.png", 400, 300);
        old_file(folder.path(), "older.png", 400, 200);
        old_file(folder.path(), "newest.png", 400, 100);

        trim(folder.path(), 900);

        assert_eq!(names(folder.path()), ["newest.png", "older.png"]);
    }

    #[test]
    fn clearing_deletes_every_cover() {
        let folder = TestFolder::new("covers-clear");
        old_file(folder.path(), "a.png", 10, 1);

        trim(folder.path(), 0);

        assert_eq!(names(folder.path()), Vec::<String>::new());
    }
}
