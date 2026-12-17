//! Tasks as the Task index takes them, for the tests of the Command palette.

use std::time::{Duration, SystemTime};

use clickup::{List, Status, StatusKind, WorkspaceTask, WorkspaceTasksPage};

/// The instant `millis` milliseconds after the Unix epoch.
pub fn at(millis: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(millis)
}

/// A Task named `name` that takes its name as identifier, last updated at `updated`
/// milliseconds: open, without a custom Task id, in the folderless List "Sprint 14" of the
/// Space "Product".
pub fn task(name: &str, updated: u64) -> WorkspaceTask {
    WorkspaceTask {
        id: name.to_owned(),
        custom_id: None,
        name: name.to_owned(),
        status: Status {
            name: "to do".to_owned(),
            color: Some("#87909e".to_owned()),
            kind: StatusKind::Open,
        },
        list: List {
            id: "Sprint 14".to_owned(),
            name: "Sprint 14".to_owned(),
            color: None,
        },
        folder: None,
        space_id: "Product".to_owned(),
        updated_at: Some(at(updated)),
    }
}

/// A page of `tasks` that another page follows.
pub fn page(tasks: Vec<WorkspaceTask>) -> WorkspaceTasksPage {
    WorkspaceTasksPage {
        tasks,
        archived_task_ids: Vec::new(),
        is_last: false,
    }
}

/// The last page of a walk, of `tasks`.
pub fn last_page(tasks: Vec<WorkspaceTask>) -> WorkspaceTasksPage {
    WorkspaceTasksPage {
        tasks,
        archived_task_ids: Vec::new(),
        is_last: true,
    }
}
