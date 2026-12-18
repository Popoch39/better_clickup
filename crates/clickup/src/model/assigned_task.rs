//! The Tasks of a Workspace assigned to a user, as Home sorts and draws them.

use std::time::SystemTime;

use super::hierarchy::List;
use super::status::Status;
use super::task::Priority;
use super::user::User;
use super::workspace_task::TaskFolder;

/// A Task of a Workspace assigned to a user: what Home sorts it by, what it draws of it, and
/// where it sits, to go to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedTask {
    /// Identifier of the Task in ClickUp.
    pub id: String,
    /// The identifier a Workspace with custom Task ids gives the Task, such as `NW-151`.
    pub custom_id: Option<String>,
    /// Name of the Task.
    pub name: String,
    /// The Status the Task is at, with its colour and kind.
    pub status: Status,
    /// How urgent the Task is, if anyone said.
    pub priority: Option<Priority>,
    /// When the Task is due, if it has a Due date.
    pub due_date: Option<SystemTime>,
    /// Whether the Due date was given a time of day rather than a whole day; false when ClickUp
    /// does not say.
    pub due_date_has_time: bool,
    /// The List the Task belongs to.
    pub list: List,
    /// The Folder that List sits in; none for a folderless List.
    pub folder: Option<TaskFolder>,
    /// Identifier of the Space that List sits in, if ClickUp says.
    pub space_id: Option<String>,
    /// The Task this one is a Subtask of; none for a Task that is not a Subtask.
    pub parent_id: Option<String>,
    /// The Task at the top of the Subtasks this one sits under, which the board of its List
    /// shows; the same as [`Self::parent_id`] for a Subtask of a Task.
    pub top_level_parent_id: Option<String>,
    /// The name of the Task this one is a Subtask of, when known. ClickUp sends a Subtask with
    /// the id of its parent alone, so a page leaves it out: who loads the parent can name it.
    pub parent_name: Option<String>,
    /// The users the Task is assigned to, in the order ClickUp gives them.
    pub assignees: Vec<User>,
    /// When the Task last changed, if ClickUp says.
    pub updated_at: Option<SystemTime>,
}

/// One page of the Tasks of a Workspace assigned to a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedTasksPage {
    /// The Tasks of the page, in the order ClickUp returns them, but for the archived ones.
    pub tasks: Vec<AssignedTask>,
    /// Whether no page follows this one.
    pub is_last: bool,
}
