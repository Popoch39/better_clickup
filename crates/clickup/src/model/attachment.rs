//! The Attachments of a Task.

use serde::{Deserialize, Serialize};

/// The extensions of the images an Attachment can be previewed from.
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// A file a ClickUp user attached to a Task. It serializes, so that an application can keep the
/// Attachments it read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// Identifier of the Attachment in ClickUp.
    pub id: String,
    /// Name of the file, as its user gave it.
    pub name: String,
    /// The extension of the file, in lower case and without its dot, when ClickUp tells it.
    pub extension: Option<String>,
    /// Where the file is read from.
    pub url: String,
    /// Where a smaller rendition of the file is read from, when ClickUp made one.
    pub thumbnail_url: Option<String>,
}

impl Attachment {
    /// Whether the file is an image that can be previewed: a PNG, a JPEG, a GIF or a WebP.
    pub fn is_image(&self) -> bool {
        self.extension
            .as_deref()
            .is_some_and(|extension| IMAGE_EXTENSIONS.contains(&extension))
    }

    /// Where a preview of the file is read from: its smaller rendition, else the file itself.
    pub fn preview_url(&self) -> &str {
        self.thumbnail_url.as_deref().unwrap_or(&self.url)
    }
}
