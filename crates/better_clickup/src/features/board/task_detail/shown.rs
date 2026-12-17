//! The Task the drawer or the sheet shows, kept as it leaves: the selected one, else the last one
//! it showed.

use clickup::{Attachment, Status, Task};
use gpui_kit::{App, ElementId, Entity, Window};

use crate::features::board::state::Board;

/// The Task shown and the Status of the board it is at.
pub struct Shown {
    pub task: Task,
    pub status: Option<Status>,
    /// The images laid in its description, read once as the Task changes.
    pub description_images: Vec<Attachment>,
}

/// The Task the panel keyed `key` shows: the selected one, else the last one it showed, which
/// it keeps while it leaves after the Task is closed.
pub fn remember_shown(
    key: impl Into<ElementId>,
    board: &Entity<Board>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Option<Shown>> {
    let remembered = window.use_keyed_state(key, cx, |_, _| None::<Shown>);
    let fresh = {
        let board = board.read(cx);
        board.selected_task().and_then(|task| {
            let status = board.selected_task_status();
            let unchanged = remembered
                .read(cx)
                .as_ref()
                .is_some_and(|shown| shown.task == *task && shown.status.as_ref() == status);
            // Cloned only when the Task changes, not on every frame of a transition.
            (!unchanged).then(|| Shown {
                task: task.clone(),
                status: status.cloned(),
                description_images: task.description_images(),
            })
        })
    };
    if let Some(fresh) = fresh {
        remembered.update(cx, |shown, _| *shown = Some(fresh));
    }
    remembered
}
