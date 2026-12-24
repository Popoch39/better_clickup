//! Pasting a screenshot or copied files attaches them to the Task open, wherever the keyboard is:
//! in a field or not. Copied text is left to the field.

use clickup::NewAttachment;
use gpui_kit::component::input::Paste;
use gpui_kit::{App, ClipboardEntry, ClipboardItem, Entity, Image, KeyBinding};
use jiff::ZonedDateTime;

use crate::features::board::state::{Board, FileToAttach};

/// The key that pastes in `context`, outside of a field, which binds its own.
pub fn paste_binding(context: &str, cx: &App) -> KeyBinding {
    // Spelled out per platform: `KeyBinding::new` cannot read `secondary-v`.
    let keystroke = if cx.platform_info().is_mac() {
        "cmd-v"
    } else {
        "ctrl-v"
    };
    KeyBinding::new(keystroke, Paste, Some(context))
}

/// Attaches the files or the image of the clipboard to the Task open on `board`, and keeps the
/// paste from the field that has the keyboard. Any other paste goes on to that field. To be called
/// as the action is captured, before the field sees it.
pub fn paste_attachments(board: &Entity<Board>, cx: &mut App) {
    let Some(task_id) = board.read(cx).selected_task_id().map(str::to_owned) else {
        return;
    };
    let files = cx.read_from_clipboard().map(files_in).unwrap_or_default();
    if files.is_empty() {
        return;
    }
    cx.stop_propagation();
    board.update(cx, |board, cx| board.attach(&task_id, files, cx));
}

/// The files `clipboard` holds, or else its images. Images that come with text are left out: they
/// are a picture of that text, as spreadsheets copy their cells.
fn files_in(clipboard: ClipboardItem) -> Vec<FileToAttach> {
    let mut files = Vec::new();
    let mut images = Vec::new();
    let mut has_text = false;
    for entry in clipboard.into_entries() {
        match entry {
            ClipboardEntry::ExternalPaths(paths) => {
                files.extend(paths.paths().iter().cloned().map(FileToAttach::OnDisk));
            }
            ClipboardEntry::Image(image) => images.push(image),
            ClipboardEntry::String(text) => has_text |= !text.text().is_empty(),
        }
    }
    if files.is_empty() && !has_text {
        files.extend(images.into_iter().map(pasted_image));
    }
    files
}

/// `image` as a file named after the time it is pasted at, as it has no name of its own.
fn pasted_image(image: Image) -> FileToAttach {
    let pasted_at = ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S");
    FileToAttach::InMemory(NewAttachment {
        name: format!("pasted-{pasted_at}.{}", image.format.extension()),
        content: image.bytes,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui_kit::{ExternalPaths, ImageFormat};

    use super::*;

    fn screenshot() -> Image {
        Image::from_bytes(ImageFormat::Png, vec![1, 2, 3])
    }

    #[test]
    fn a_screenshot_is_attached_as_an_image_file() {
        let files = files_in(ClipboardItem::new_image(&screenshot()));

        assert!(
            matches!(
                files.as_slice(),
                [FileToAttach::InMemory(file)]
                    if file.name.ends_with(".png") && file.content == [1, 2, 3]
            ),
            "{files:?}"
        );
    }

    #[test]
    fn copied_files_are_attached() {
        let path = PathBuf::from("/files/spec.pdf");
        let paths = ExternalPaths([path.clone()].into_iter().collect());

        let files = files_in(ClipboardItem::from(ClipboardEntry::ExternalPaths(paths)));

        assert_eq!(files, [FileToAttach::OnDisk(path)]);
    }

    #[test]
    fn text_is_left_to_the_field_even_with_a_picture_of_it() {
        let mut clipboard = ClipboardItem::new_string("A1\tB1".to_owned());
        clipboard.entries.push(ClipboardEntry::Image(screenshot()));

        assert!(files_in(clipboard).is_empty());
    }
}
