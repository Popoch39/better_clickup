//! Payloads of the Tasks of a Workspace assigned to a user.

use serde::Deserialize;

use super::list::WireStatus;
use super::task::WirePriority;
use super::user::WireUser;
use super::workspace_task::{WireTaskFolder, WireTaskList, WireTaskSpace};
use super::{EpochMillis, Id};
use crate::model::{AssignedTask, List, Priority, User};

/// Body of `GET /v2/team/{team_id}/task` filtered by assignee: one page of Tasks.
#[derive(Deserialize)]
pub(crate) struct AssignedTasksEnvelope {
    #[serde(default)]
    pub(crate) tasks: Vec<WireAssignedTask>,
    /// Whether no page follows. The reference does not list it for this endpoint; a page that
    /// says so is believed all the same.
    pub(crate) last_page: Option<bool>,
}

/// A Task assigned to a user, of which only what Home sorts and draws it by is read. The fields
/// Home could do without are read leniently: one ClickUp shapes another way leaves the Task
/// without it, not the page failed.
#[derive(Deserialize)]
pub(crate) struct WireAssignedTask {
    id: Id,
    custom_id: Option<String>,
    name: String,
    status: WireStatus,
    /// As loose JSON: the reference types it as a level from 1 (urgent) to 4 (low) on this
    /// endpoint, and shows it as an object in its example.
    priority: Option<serde_json::Value>,
    due_date: Option<EpochMillis>,
    /// Whether the due date has a time of day, as loose JSON: the reference does not list it for
    /// this endpoint.
    due_date_time: Option<serde_json::Value>,
    date_updated: Option<EpochMillis>,
    list: WireTaskList,
    folder: Option<WireTaskFolder>,
    space: Option<WireTaskSpace>,
    /// The Task this one is a Subtask of.
    parent: Option<Id>,
    /// The Task at the top of the Subtasks this one sits under.
    top_level_parent: Option<Id>,
    /// As loose JSON: an assignee that does not read is left out, not the page failed.
    assignees: Option<serde_json::Value>,
    /// Absent from the reference, present in its example.
    archived: Option<bool>,
}

impl WireAssignedTask {
    /// Whether the Task is archived, which this endpoint cannot be asked to leave out.
    pub(crate) fn is_archived(&self) -> bool {
        self.archived == Some(true)
    }
}

/// The priority of a Task, read from a level or from an object that names it; any other shape
/// is no priority.
fn priority(priority: &serde_json::Value) -> Option<Priority> {
    match priority {
        serde_json::Value::Number(level) => match level.as_u64()? {
            1 => Some(Priority::Urgent),
            2 => Some(Priority::High),
            3 => Some(Priority::Normal),
            4 => Some(Priority::Low),
            _ => None,
        },
        serde_json::Value::Object(_) => WirePriority::deserialize(priority).ok()?.level(),
        _ => None,
    }
}

/// The assignees of a Task that read as users, in their order; none when ClickUp sends no list.
fn assignees(assignees: Option<serde_json::Value>) -> Vec<User> {
    let Some(serde_json::Value::Array(assignees)) = assignees else {
        return Vec::new();
    };
    assignees
        .into_iter()
        .filter_map(|assignee| serde_json::from_value::<WireUser>(assignee).ok())
        .map(Into::into)
        .collect()
}

impl From<WireAssignedTask> for AssignedTask {
    fn from(task: WireAssignedTask) -> Self {
        Self {
            id: task.id.into(),
            custom_id: task.custom_id,
            name: task.name,
            status: task.status.into(),
            priority: task.priority.as_ref().and_then(priority),
            due_date: task.due_date.as_ref().and_then(EpochMillis::instant),
            due_date_has_time: task
                .due_date_time
                .is_some_and(|has_time| has_time.as_bool() == Some(true)),
            // A Task gives the identifier and the name of its List alone.
            list: List {
                id: task.list.id.into(),
                name: task.list.name,
                color: None,
            },
            folder: task.folder.and_then(WireTaskFolder::shown),
            space_id: task.space.map(|space| space.id.into()),
            parent_id: task.parent.map(Into::into),
            top_level_parent_id: task.top_level_parent.map(Into::into),
            parent_name: None,
            assignees: assignees(task.assignees),
            updated_at: task.date_updated.as_ref().and_then(EpochMillis::instant),
        }
    }
}
