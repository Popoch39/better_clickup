//! Opening a Task from Home, as the Command palette opens one.

use clickup::AssignedTask;
use gpui_kit::{App, ClickEvent, Context, WeakEntity, Window};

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
    session.open_task(list, task_to_open(task), cx);
}

/// The Task to open for `task`: the Task itself, or the Task at the top of the Subtasks it sits
/// under, which the board of its List shows.
fn task_to_open(task: &AssignedTask) -> &str {
    task.top_level_parent_id
        .as_deref()
        .or(task.parent_id.as_deref())
        .unwrap_or(&task.id)
}

/// What a click on `task` does: opens it, as [`open_task`] does.
pub fn open_handler(
    session: &WeakEntity<Session>,
    task: &AssignedTask,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (session, task) = (session.clone(), task.clone());
    move |_, _, cx| {
        // A Session already released has no Task to open.
        session
            .update(cx, |session, cx| open_task(&task, session, cx))
            .ok();
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::home::buckets::tests::task;

    #[test]
    fn a_task_opens_itself() {
        assert_eq!(task_to_open(&task("a")), "a");
    }

    #[test]
    fn a_subtask_opens_its_parent() {
        let subtask = AssignedTask {
            parent_id: Some("a".to_owned()),
            top_level_parent_id: Some("a".to_owned()),
            ..task("b")
        };

        assert_eq!(task_to_open(&subtask), "a");
    }

    #[test]
    fn a_subtask_of_a_subtask_opens_the_task_at_the_top() {
        let nested = AssignedTask {
            parent_id: Some("b".to_owned()),
            top_level_parent_id: Some("a".to_owned()),
            ..task("c")
        };

        assert_eq!(task_to_open(&nested), "a");
    }
}
