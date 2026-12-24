//! The Attachments of a Task.

use serde::{Deserialize, Serialize};

/// A file to attach to a Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAttachment {
    /// Name of the file, with its extension, from which ClickUp tells its type.
    pub name: String,
    /// The bytes of the file.
    pub content: Vec<u8>,
}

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
    /// A file laid in a text by its address alone, such as an image in a description: named
    /// after the last part of its address, which is also its id.
    pub fn linked(url: &str) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let extension = name
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase());
        Self {
            id: url.to_owned(),
            name,
            extension,
            url: url.to_owned(),
            thumbnail_url: None,
        }
    }

    /// The address of the file without its query: ClickUp signs an address with a query that
    /// changes at each read, while the file stays at the same place.
    pub fn address(&self) -> &str {
        self.url.split(['?', '#']).next().unwrap_or(&self.url)
    }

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
