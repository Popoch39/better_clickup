//! Attaching files to a Task.

use std::time::Duration;

use reqwest::multipart::{Form, Part};

use crate::error::Error;
use crate::model::{Attachment, NewAttachment};
use crate::wire;

use super::{Client, read};

/// The part of the form ClickUp reads the file from.
const FILE_PART: &str = "attachment";
/// How long a file may take to be sent: far longer than any other request, as a large file over
/// a slow connection takes minutes.
const SEND_TIMEOUT: Duration = Duration::from_secs(15 * 60);

impl Client {
    /// Attaches `file` to the Task `task_id`, and returns the Attachment as ClickUp holds it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the file, for instance once the
    /// Workspace has no storage left.
    pub async fn attach_file(
        &self,
        task_id: &str,
        file: NewAttachment,
    ) -> Result<Attachment, Error> {
        let part = Part::bytes(file.content)
            .mime_str(content_type(&file.name))
            .map_err(Error::Transport)?
            .file_name(file.name);
        // The name goes as it is, as browsers send it, rather than percent-encoded.
        let form = Form::new().percent_encode_noop().part(FILE_PART, part);
        let request = self
            .http
            .post(format!("{}/v2/task/{task_id}/attachment", self.base_url))
            .timeout(SEND_TIMEOUT)
            .multipart(form);
        let attachment: wire::WireAttachment = read(self.send(request).await?).await?;
        Ok(Attachment::from(attachment))
    }
}

/// The type of the file `name`, for those a browser shows by itself; any other is plain bytes.
fn content_type(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("mp4") => "video/mp4",
        Some("txt") => "text/plain",
        _ => "application/octet-stream",
    }
}
