//! The tags of a Space, and those a Task wears.

use crate::error::Error;
use crate::model::Tag;
use crate::wire;

use super::{Client, path_segment, read_success};

impl Client {
    /// Lists the tags of the Space `space_id`, which its Tasks can be given, in the order ClickUp
    /// gives them.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a Space
    /// it no longer has.
    pub async fn space_tags(&self, space_id: &str) -> Result<Vec<Tag>, Error> {
        let tags: wire::TagsEnvelope = self.get(&format!("/v2/space/{space_id}/tag")).await?;
        Ok(tags.into_tags())
    }

    /// Gives the Task `task_id` the tag named `name`, a tag of its Space.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the tag.
    pub async fn add_tag(&self, task_id: &str, name: &str) -> Result<(), Error> {
        let path = tag_path(task_id, name);
        let response = self
            .request_json(reqwest::Method::POST, &path, &serde_json::json!({}))
            .await?;
        read_success(response).await
    }

    /// Takes the tag named `name` off the Task `task_id`; the Space keeps it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn remove_tag(&self, task_id: &str, name: &str) -> Result<(), Error> {
        self.delete(&tag_path(task_id, name)).await
    }
}

/// Where the tag named `name` of the Task `task_id` is reached.
fn tag_path(task_id: &str, name: &str) -> String {
    format!("/v2/task/{task_id}/tag/{}", path_segment(name))
}
