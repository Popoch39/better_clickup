//! The operation behind the Board view: the Statuses of a List and its top-level Tasks.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::Error;
use crate::model::{BoardContent, Status, Subtask, SubtaskProgress, Task};
use crate::wire;

use super::{Client, TASKS_PER_PAGE};

impl Client {
    /// Loads what the Board view of a List shows: its Statuses in their order, and its
    /// non-archived Tasks, closed ones included, that are not Subtasks, in the order ClickUp
    /// shows them. A Status a Task is at that the List does not have is added after the List's.
    ///
    /// The Statuses come with the List, the Tasks page after page until the last one.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the board is whole or absent, so the operation fails when any of its
    /// requests fails.
    pub async fn board_content(&self, list_id: &str) -> Result<BoardContent, Error> {
        let (statuses, tasks) =
            futures::try_join!(self.list_statuses(list_id), self.list_tasks(list_id, ""))?;
        Ok(board_content(statuses, tasks))
    }

    /// Lists the non-archived Tasks of the List `list_id`, closed ones included, that are not
    /// Subtasks and that changed after `since`, page after page until the last one. A Task moved
    /// into the List counts as changed; one deleted, archived or moved out of it is not listed.
    ///
    /// ClickUp answers each Task alone, so their Subtask progress is left unset.
    ///
    /// # Errors
    ///
    /// Any [`Error`]: the operation fails when any page of Tasks cannot be read.
    pub async fn updated_tasks(
        &self,
        list_id: &str,
        since: SystemTime,
    ) -> Result<Vec<Task>, Error> {
        let since_millis = since
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        let tasks = self
            .list_tasks(list_id, &format!("&date_updated_gt={since_millis}"))
            .await?;
        Ok(tasks
            .into_iter()
            .filter(|task| !task.is_subtask())
            .map(Task::from)
            .collect())
    }

    async fn list_statuses(&self, list_id: &str) -> Result<Vec<wire::WireStatus>, Error> {
        let list: wire::ListEnvelope = self.get(&format!("/v2/list/{list_id}")).await?;
        Ok(list.statuses)
    }

    /// Every Task of the List that `filter`, a query string such as `&date_updated_gt=…` or
    /// none, keeps, Subtasks included, in the order of the pages.
    async fn list_tasks(&self, list_id: &str, filter: &str) -> Result<Vec<wire::WireTask>, Error> {
        let mut tasks = Vec::new();
        let mut page = 0;
        loop {
            let path = format!(
                "/v2/list/{list_id}/task?archived=false&include_closed=true&subtasks=true&include_markdown_description=true{filter}&page={page}"
            );
            let wire::TasksPage {
                tasks: page_tasks,
                last_page,
            } = self.get(&path).await?;
            // An empty page ends the walk whatever it says, so that it cannot run forever.
            let is_last =
                page_tasks.is_empty() || last_page.unwrap_or(page_tasks.len() < TASKS_PER_PAGE);
            tasks.extend(page_tasks);
            if is_last {
                return Ok(tasks);
            }
            page += 1;
        }
    }
}

/// Orders the Statuses and the top-level Tasks, gives a Status to every Task that is at one the
/// List does not have, and gives each Task its Subtasks.
fn board_content(mut statuses: Vec<wire::WireStatus>, tasks: Vec<wire::WireTask>) -> BoardContent {
    statuses.sort_by(|a, b| a.order_index().total_cmp(&b.order_index()));
    let mut statuses: Vec<Status> = statuses.into_iter().map(Status::from).collect();

    let (subtasks, mut top_level): (Vec<wire::WireTask>, Vec<wire::WireTask>) =
        tasks.into_iter().partition(wire::WireTask::is_subtask);
    let mut subtasks = subtasks_by_parent(subtasks);
    // The default order of the pages is creation; the order index is ClickUp's manual order.
    // The sort is stable, so Tasks at the same place keep the order of the pages.
    top_level.sort_by(|a, b| a.order_index().total_cmp(&b.order_index()));

    for task in &top_level {
        if !statuses
            .iter()
            .any(|status| status.name == task.status.name)
        {
            statuses.push(Status::from(task.status.clone()));
        }
    }
    let tasks = top_level
        .into_iter()
        .map(|task| {
            let mut task = Task::from(task);
            task.subtask_list = subtasks.remove(&task.id).unwrap_or_default();
            task.subtasks = SubtaskProgress::of(&task.subtask_list);
            task
        })
        .collect();
    BoardContent { statuses, tasks }
}

/// The direct Subtasks of every Task that has some, in ClickUp's manual order, by the id of the
/// Task.
fn subtasks_by_parent(tasks: Vec<wire::WireTask>) -> HashMap<String, Vec<Subtask>> {
    let mut by_parent: HashMap<String, Vec<wire::WireTask>> = HashMap::new();
    for subtask in tasks {
        if let Some(parent_id) = subtask.parent_id() {
            by_parent.entry(parent_id).or_default().push(subtask);
        }
    }
    by_parent
        .into_iter()
        .map(|(parent_id, mut subtasks)| {
            // Stable, so Subtasks at the same place keep the order of the pages.
            subtasks.sort_by(|a, b| a.order_index().total_cmp(&b.order_index()));
            let subtasks = subtasks
                .into_iter()
                .map(wire::WireTask::into_subtask)
                .collect();
            (parent_id, subtasks)
        })
        .collect()
}
