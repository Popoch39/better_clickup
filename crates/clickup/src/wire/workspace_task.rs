//! Payloads of the Tasks of a Workspace.

use serde::Deserialize;

use super::list::WireStatus;
use super::{EpochMillis, Id};
use crate::model::{List, TaskFolder, WorkspaceTask};

/// Body of `GET /v2/team/{team_id}/task`: one page of Tasks.
#[derive(Deserialize)]
pub(crate) struct WorkspaceTasksEnvelope {
    #[serde(default)]
    pub(crate) tasks: Vec<WireWorkspaceTask>,
    /// Whether no page follows. The reference does not list it for this endpoint; a page that
    /// says so is believed all the same.
    pub(crate) last_page: Option<bool>,
}

/// A Task of a Workspace, of which only what finding it and going to it need is read: a field
/// read for nothing would fail the whole page the day ClickUp shapes it another way.
#[derive(Deserialize)]
pub(crate) struct WireWorkspaceTask {
    id: Id,
    custom_id: Option<String>,
    name: String,
    status: WireStatus,
    date_updated: Option<EpochMillis>,
    list: WireTaskList,
    folder: Option<WireTaskFolder>,
    space: WireTaskSpace,
    /// The Task this one is a Subtask of.
    parent: Option<Id>,
    /// Absent from the reference, present in its example.
    archived: Option<bool>,
}

impl WireWorkspaceTask {
    /// Whether the Task is a Subtask, which no view can open.
    pub(crate) fn is_subtask(&self) -> bool {
        self.parent.is_some()
    }

    /// Whether the Task is archived, which this endpoint cannot be asked to leave out.
    pub(crate) fn is_archived(&self) -> bool {
        self.archived == Some(true)
    }

    /// The identifier of the Task, without the rest.
    pub(crate) fn into_id(self) -> String {
        self.id.into()
    }
}

/// The List a Task sits in, as a Task of a Workspace names it.
#[derive(Deserialize)]
pub(super) struct WireTaskList {
    pub(super) id: Id,
    pub(super) name: String,
}

/// The Folder a Task sits in, as a Task of a Workspace names it.
#[derive(Deserialize)]
pub(super) struct WireTaskFolder {
    id: Id,
    name: String,
    /// Whether the Folder is the one ClickUp gives a folderless List, which is not one to show.
    hidden: Option<bool>,
}

impl WireTaskFolder {
    /// The Folder, unless it stands for no Folder.
    pub(super) fn shown(self) -> Option<TaskFolder> {
        (self.hidden != Some(true)).then(|| TaskFolder {
            id: self.id.into(),
            name: self.name,
        })
    }
}

/// The Space of a Task, of which ClickUp sends the identifier alone.
#[derive(Deserialize)]
pub(super) struct WireTaskSpace {
    pub(super) id: Id,
}

impl From<WireWorkspaceTask> for WorkspaceTask {
    fn from(task: WireWorkspaceTask) -> Self {
        Self {
            id: task.id.into(),
            custom_id: task.custom_id,
            name: task.name,
            status: task.status.into(),
            // A Task gives the identifier and the name of its List alone.
            list: List {
                id: task.list.id.into(),
                name: task.list.name,
                color: None,
            },
            folder: task.folder.and_then(WireTaskFolder::shown),
            space_id: task.space.id.into(),
            updated_at: task.date_updated.as_ref().and_then(EpochMillis::instant),
        }
    }
}
