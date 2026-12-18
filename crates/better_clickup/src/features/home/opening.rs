//! Opening a Task from Home, as the Command palette opens one.

use clickup::AssignedTask;
use gpui_kit::Context;

use crate::session::{SelectedList, Session};

/// Opens `task` as the Command palette opens a Task: its List on the Spaces page, then the Task
/// in the sheet or the drawer, as the Preferences say. A Subtask opens its parent, which the
/// board of its List shows.
pub fn open_task(task: &AssignedTask, session: &mut Session, cx: &mut Context<Session>) {
    let list = SelectedList {
        list: task.list.clone(),
        space_name: space_name(session, task.space_id.as_deref()),
        folder_name: task.folder.as_ref().map(|folder| folder.name.clone()),
    };
    let task_id = task.parent_id.as_deref().unwrap_or(&task.id);
    session.open_task(list, task_id, cx);
}

/// The name of the Space `space_id` of the Workspace shown; empty when it does not list it.
fn space_name(session: &Session, space_id: Option<&str>) -> String {
    let Some(space_id) = space_id else {
        return String::new();
    };
    session
        .shown_workspace()
        .and_then(|shown| shown.spaces.as_ref().ok())
        .and_then(|spaces| spaces.iter().find(|space| space.id == space_id))
        .map(|space| space.name.clone())
        .unwrap_or_default()
}
