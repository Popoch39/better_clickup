//! The Tasks of a Workspace, as finding one among them needs them.

use std::time::SystemTime;

use super::hierarchy::List;
use super::status::Status;

/// A Task of a Workspace with where it sits: what it takes to find it by name and to go to it,
/// and nothing of what its List shows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceTask {
    /// Identifier of the Task in ClickUp.
    pub id: String,
    /// The identifier a Workspace with custom Task ids gives the Task, such as `NW-142`.
    pub custom_id: Option<String>,
    /// Name of the Task.
    pub name: String,
    /// The Status the Task is at.
    pub status: Status,
    /// The List the Task belongs to.
    pub list: List,
    /// The Folder that List sits in; none for a folderless List.
    pub folder: Option<TaskFolder>,
    /// Identifier of the Space that List sits in. ClickUp does not give its name with a Task.
    pub space_id: String,
    /// When the Task last changed, if ClickUp says: what orders the Tasks of a Workspace.
    pub updated_at: Option<SystemTime>,
}

/// The Folder a Task sits in, without the Lists of that Folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFolder {
    /// Identifier of the Folder in ClickUp.
    pub id: String,
    /// Name of the Folder.
    pub name: String,
}

/// One page of the Tasks of a Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceTasksPage {
    /// The Tasks of the page, in the order ClickUp returns them, but for the archived ones.
    pub tasks: Vec<WorkspaceTask>,
    /// The identifiers of the archived Tasks of the page, which are not to be found: a Task
    /// archived since it was found comes back here.
    pub archived_task_ids: Vec<String>,
    /// Whether no page follows this one.
    pub is_last: bool,
}
