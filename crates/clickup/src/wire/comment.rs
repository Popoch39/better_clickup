//! Payloads of the Comments of a Task.

use serde::{Deserialize, Serialize};

use super::user::WireUser;
use super::{EpochMillis, Id};
use crate::model::{Attachment, Comment, PostedComment};

/// Body of `GET /v2/task/{task_id}/comment`: one page of Comments, newest first.
#[derive(Deserialize)]
pub(crate) struct CommentsPage {
    #[serde(default)]
    pub(crate) comments: Vec<WireComment>,
}

/// Body of `POST /v2/task/{task_id}/comment`: a Comment in plain text, which notifies only the
/// people ClickUp notifies by default.
#[derive(Serialize)]
pub(crate) struct CreateCommentRequest<'a> {
    pub(crate) comment_text: &'a str,
    pub(crate) notify_all: bool,
}

/// What ClickUp answers a posted Comment with: its identifier and its date, not the Comment.
#[derive(Deserialize)]
pub(crate) struct CommentCreated {
    id: Id,
    date: Option<EpochMillis>,
}

impl From<CommentCreated> for PostedComment {
    fn from(created: CommentCreated) -> Self {
        Self {
            date: created.date.as_ref().and_then(EpochMillis::instant),
            id: created.id.into(),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct WireComment {
    id: Id,
    /// The text without its formatting, the names of its images included.
    comment_text: Option<String>,
    /// The text in its parts: runs of text, and the images and files laid in it.
    comment: Option<Vec<WireCommentPart>>,
    user: WireUser,
    date: Option<EpochMillis>,
    reply_count: Option<Count>,
}

impl WireComment {
    /// The identifier, as ClickUp expects it back to page past this Comment.
    pub(crate) fn id_text(&self) -> String {
        self.id.to_text()
    }

    /// The date as ClickUp sent it, to page past this Comment.
    pub(crate) fn date_text(&self) -> Option<String> {
        self.date.as_ref().map(EpochMillis::to_text)
    }
}

/// A count, which ClickUp sends in a string (`"2"`) or, to be lenient, as a number.
#[derive(Deserialize)]
#[serde(untagged)]
enum Count {
    Number(u32),
    Text(String),
}

impl Count {
    /// The count; one that does not read counts nothing.
    fn value(&self) -> u32 {
        match self {
            Self::Number(count) => *count,
            Self::Text(text) => text.trim().parse().unwrap_or(0),
        }
    }
}

/// A part of the text of a Comment: a run of text, or an image or a file laid in it, whose name
/// is its text.
#[derive(Deserialize)]
struct WireCommentPart {
    text: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    image: Option<WireCommentFile>,
    attachment: Option<WireCommentFile>,
}

/// An image or a file laid in a Comment.
#[derive(Deserialize)]
struct WireCommentFile {
    id: Option<Id>,
    name: Option<String>,
    title: Option<String>,
    /// The extension of the file, or its media type (`image/png`).
    extension: Option<String>,
    url: Option<String>,
    thumbnail_large: Option<String>,
    thumbnail_medium: Option<String>,
}

impl WireCommentPart {
    /// Whether the part is an image or a file rather than text.
    fn is_file(&self) -> bool {
        matches!(self.kind.as_deref(), Some("image" | "attachment"))
            || self.image.is_some()
            || self.attachment.is_some()
    }

    /// The image the part lays in the Comment, if it is one that can be previewed.
    fn image(&self) -> Option<Attachment> {
        let file = self.image.as_ref().or(self.attachment.as_ref())?;
        file.to_attachment().filter(Attachment::is_image)
    }
}

impl WireCommentFile {
    /// The file as an Attachment, unless ClickUp gave no address for it.
    fn to_attachment(&self) -> Option<Attachment> {
        let url = self.url.clone().filter(|url| !url.is_empty())?;
        let name = self
            .name
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_default();
        let extension = self
            .extension
            .as_deref()
            .and_then(normalized_extension)
            .or_else(|| extension_of(&name))
            .or_else(|| extension_of(url.split(['?', '#']).next().unwrap_or_default()));
        Some(Attachment {
            id: self.id.as_ref().map_or_else(|| url.clone(), Id::to_text),
            name,
            extension,
            thumbnail_url: self
                .thumbnail_large
                .clone()
                .or_else(|| self.thumbnail_medium.clone())
                .filter(|url| !url.is_empty()),
            url,
        })
    }
}

/// An extension as ClickUp gives it, `png`, `.PNG` or `image/png`, in lower case and without
/// its dot; none when it is blank.
fn normalized_extension(extension: &str) -> Option<String> {
    let extension = extension.rsplit('/').next().unwrap_or(extension);
    let extension = extension.trim().trim_start_matches('.').to_lowercase();
    (!extension.is_empty()).then_some(extension)
}

/// The extension at the end of the file name or path `name`, if it has one.
fn extension_of(name: &str) -> Option<String> {
    let (_, extension) = name.rsplit_once('.')?;
    normalized_extension(extension).filter(|extension| !extension.contains('/'))
}

impl From<WireComment> for Comment {
    fn from(comment: WireComment) -> Self {
        let (text, images) = match comment.comment {
            Some(parts) => text_and_images(parts),
            None => (comment.comment_text.unwrap_or_default(), Vec::new()),
        };
        Self {
            date: comment.date.as_ref().and_then(EpochMillis::instant),
            reply_count: comment.reply_count.as_ref().map_or(0, Count::value),
            id: comment.id.into(),
            author: comment.user.into(),
            // ClickUp ends the text with a line break.
            text: text.trim_end().to_owned(),
            images,
        }
    }
}

/// The text of the parts of a Comment, without the names of its images, and the images among
/// them, each once. A file that is no image keeps its name in the text.
fn text_and_images(parts: Vec<WireCommentPart>) -> (String, Vec<Attachment>) {
    let mut text = String::new();
    let mut images: Vec<Attachment> = Vec::new();
    for part in parts {
        let image = part.is_file().then(|| part.image()).flatten();
        match image {
            Some(image) => {
                if !images.iter().any(|known| known.id == image.id) {
                    images.push(image);
                }
            }
            None => text.push_str(part.text.as_deref().unwrap_or_default()),
        }
    }
    (text, images)
}
