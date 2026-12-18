//! The deletion of the checked Tasks, which asks first, as the deletion of one Task does.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::{App, Entity, Window};

use crate::features::board::state::Board;

/// Asks the user to confirm before the Tasks `task_ids` of `board` are deleted. Each leaves
/// the List at once, and comes back with a notice if ClickUp refuses to delete it.
pub fn confirm_delete(
    board: &Entity<Board>,
    task_ids: &[String],
    window: &mut Window,
    cx: &mut App,
) {
    let (board, task_ids) = (board.clone(), task_ids.to_vec());
    let title = match task_ids.len() {
        1 => "Delete this task?".to_owned(),
        count => format!("Delete these {count} tasks?"),
    };
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (board, task_ids) = (board.clone(), task_ids.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(
                "They are deleted from ClickUp with their Subtasks, and kept in its trash for a \
                 while.",
            )
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Keep")
            .on_ok(move |_, _, cx| {
                board.update(cx, |board, cx| {
                    for task_id in &task_ids {
                        board.delete_task(task_id, cx);
                    }
                });
                true
            })
    });
}
