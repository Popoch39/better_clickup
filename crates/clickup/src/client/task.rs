//! The operations on one Task.

use std::time::{Duration, SystemTime};

use crate::error::Error;
use crate::model::{Attachment, Checklist, FieldInput, NewTask, Priority, Task};
use crate::wire;

use super::{Client, read_success};

impl Client {
    /// Reads the Task `task_id` again, as far as it is still on the board of the List
    /// `list_id`: none once it moved to another List, was archived or became a Subtask. Its
    /// Subtask progress is left unset, as only the other Tasks of the List can tell it.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a Task
    /// it no longer has.
    pub async fn task_in_list(&self, list_id: &str, task_id: &str) -> Result<Option<Task>, Error> {
        let path = format!("/v2/task/{task_id}?include_markdown_description=true");
        let task: wire::WireTask = self.get(&path).await?;
        Ok(task.is_on_board_of(list_id).then(|| Task::from(task)))
    }

    /// Lists the Attachments of the Task `task_id`, in the order ClickUp gives them. ClickUp
    /// sends them with one Task read on its own only, so a board reads them Task by Task.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] with the status ClickUp answers, such as 404, for a Task
    /// it no longer has.
    pub async fn task_attachments(&self, task_id: &str) -> Result<Vec<Attachment>, Error> {
        let task: wire::TaskAttachments = self.get(&format!("/v2/task/{task_id}")).await?;
        Ok(task.into_attachments())
    }

    /// Creates `task` in the List `list_id`, and returns the Task as ClickUp holds it once
    /// created.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the Task, for instance at a Status
    /// the List does not have.
    pub async fn create_task(&self, list_id: &str, task: &NewTask) -> Result<Task, Error> {
        let request = wire::CreateTaskRequest::new(task);
        let task: wire::WireTask = self
            .post(&format!("/v2/list/{list_id}/task"), &request)
            .await?;
        Ok(Task::from(task))
    }

    /// Moves the Task `task_id` to the Status named `status` of its List, and returns the Task
    /// as ClickUp holds it after the move.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the move, for instance to a Status the
    /// List does not have.
    pub async fn move_task(&self, task_id: &str, status: &str) -> Result<Task, Error> {
        self.update_task(task_id, &wire::MoveTaskRequest { status })
            .await
    }

    /// Renames the Task `task_id` to `name`, and returns the Task as ClickUp holds it after the
    /// change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change, for instance for a blank
    /// name.
    pub async fn rename_task(&self, task_id: &str, name: &str) -> Result<Task, Error> {
        self.update_task(task_id, &wire::RenameTaskRequest { name })
            .await
    }

    /// Archives the Task `task_id`: it leaves its List until someone restores it in ClickUp.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance for a Task the
    /// Authorized User may not change.
    pub async fn archive_task(&self, task_id: &str) -> Result<(), Error> {
        self.update_task(task_id, &wire::ArchiveTaskRequest { archived: true })
            .await
            .map(drop)
    }

    /// Deletes the Task `task_id`, with its Subtasks. ClickUp keeps it in its trash for a while.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses, for instance for a Task the
    /// Authorized User may not delete.
    pub async fn delete_task(&self, task_id: &str) -> Result<(), Error> {
        self.delete(&format!("/v2/task/{task_id}")).await
    }

    /// Sets the description of the Task `task_id` to `markdown`, whose formatting ClickUp
    /// keeps, or clears it when `markdown` is blank, and returns the Task as ClickUp holds it
    /// after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn set_description(&self, task_id: &str, markdown: &str) -> Result<Task, Error> {
        self.update_task(task_id, &wire::DescriptionRequest::new(markdown))
            .await
    }

    /// Sets the priority of the Task `task_id`, or clears it with none, and returns the Task as
    /// ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn set_priority(
        &self,
        task_id: &str,
        priority: Option<Priority>,
    ) -> Result<Task, Error> {
        self.update_task(task_id, &wire::PriorityRequest::new(priority))
            .await
    }

    /// Sets the start and the due date of the Task `task_id`, clearing each that is none, and
    /// returns the Task as ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn set_dates(
        &self,
        task_id: &str,
        start: Option<SystemTime>,
        due: Option<SystemTime>,
    ) -> Result<Task, Error> {
        self.update_task(task_id, &wire::DatesRequest::new(start, due))
            .await
    }

    /// Sets how long the Task `task_id` should take, or clears the estimate with none, and returns
    /// the Task as ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn set_time_estimate(
        &self,
        task_id: &str,
        estimate: Option<Duration>,
    ) -> Result<Task, Error> {
        self.update_task(task_id, &wire::TimeEstimateRequest::new(estimate))
            .await
    }

    /// Sets the Sprint points of the Task `task_id`, or clears them with none, and returns the
    /// Task as ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change, for instance in a
    /// Workspace without Sprint points.
    pub async fn set_points(&self, task_id: &str, points: Option<f64>) -> Result<Task, Error> {
        self.update_task(task_id, &wire::PointsRequest { points })
            .await
    }

    /// Adds the user `user_id` to the assignees of the Task `task_id`, and returns the Task as
    /// ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change, for instance for a user
    /// who cannot see the Task.
    pub async fn assign(&self, task_id: &str, user_id: &str) -> Result<Task, Error> {
        let changes = wire::AssigneeChanges {
            add: vec![wire::UserId(user_id)],
            rem: Vec::new(),
        };
        self.update_task(task_id, &wire::AssigneesRequest { assignees: changes })
            .await
    }

    /// Removes the user `user_id` from the assignees of the Task `task_id`, and returns the Task
    /// as ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change.
    pub async fn unassign(&self, task_id: &str, user_id: &str) -> Result<Task, Error> {
        let changes = wire::AssigneeChanges {
            add: Vec::new(),
            rem: vec![wire::UserId(user_id)],
        };
        self.update_task(task_id, &wire::AssigneesRequest { assignees: changes })
            .await
    }

    /// Ticks the item `item_id` of the Checklist `checklist_id` off when `resolved`, unticks
    /// it otherwise, and returns the Checklist as ClickUp holds it after the change.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change, for instance for an item
    /// it no longer has.
    pub async fn set_checklist_item_resolved(
        &self,
        checklist_id: &str,
        item_id: &str,
        resolved: bool,
    ) -> Result<Checklist, Error> {
        let path = format!("/v2/checklist/{checklist_id}/checklist_item/{item_id}");
        let answer: wire::ChecklistEnvelope = self
            .put(&path, &wire::ChecklistItemRequest { resolved })
            .await?;
        Ok(Checklist::from(answer.checklist))
    }

    /// Sets the Custom Field `field_id` of the Task `task_id` to `input`, or clears it with
    /// none.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Api`] when ClickUp refuses the change, for instance for a text
    /// that is no link in a link field.
    pub async fn set_custom_field(
        &self,
        task_id: &str,
        field_id: &str,
        input: Option<&FieldInput>,
    ) -> Result<(), Error> {
        let path = format!("/v2/task/{task_id}/field/{field_id}");
        let Some(input) = input else {
            return self.delete(&path).await;
        };
        let body = wire::set_field_request(input);
        let response = self
            .request_json(reqwest::Method::POST, &path, &body)
            .await?;
        read_success(response).await
    }

    /// Sends `request`, a change of the Task `task_id`, and reads the Task ClickUp answers with.
    async fn update_task<B: serde::Serialize>(
        &self,
        task_id: &str,
        request: &B,
    ) -> Result<Task, Error> {
        let task: wire::WireTask = self.put(&format!("/v2/task/{task_id}"), request).await?;
        Ok(Task::from(task))
    }
}
