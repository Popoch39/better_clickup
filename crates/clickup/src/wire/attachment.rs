//! Payloads of the Attachments of a Task.

use serde::Deserialize;

use super::Id;
use crate::model::Attachment;

/// Body of `GET /v2/task/{task_id}`, as far as it tells the Attachments of the Task. ClickUp
/// sends them with one Task read on its own, not with the Tasks of a List.
#[derive(Deserialize)]
pub(crate) struct TaskAttachments {
    attachments: Option<Vec<WireAttachment>>,
}

/// One Attachment, as ClickUp sends it with its Task and as the answer to
/// `POST /v2/task/{task_id}/attachment`.
#[derive(Deserialize)]
pub(crate) struct WireAttachment {
    id: Id,
    /// The name of the file.
    title: Option<String>,
    extension: Option<String>,
    url: String,
    /// Smaller renditions of an image, the large one about as wide as a card is on screen.
    thumbnail_large: Option<String>,
    thumbnail_medium: Option<String>,
    deleted: Option<bool>,
}

impl TaskAttachments {
    /// The Attachments the Task still has, in the order ClickUp gives them.
    pub(crate) fn into_attachments(self) -> Vec<Attachment> {
        self.attachments
            .unwrap_or_default()
            .into_iter()
            .filter(|attachment| attachment.deleted != Some(true))
            .map(Attachment::from)
            .collect()
    }
}

impl From<WireAttachment> for Attachment {
    fn from(attachment: WireAttachment) -> Self {
        Self {
            id: attachment.id.into(),
            name: attachment.title.unwrap_or_default(),
            extension: attachment
                .extension
                .map(|extension| extension.trim_start_matches('.').to_lowercase())
                .filter(|extension| !extension.is_empty()),
            url: attachment.url,
            thumbnail_url: attachment
                .thumbnail_large
                .or(attachment.thumbnail_medium)
                .filter(|url| !url.is_empty()),
        }
    }
}
