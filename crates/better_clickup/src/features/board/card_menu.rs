//! The menu the more button of a card opens: what the user can do with its Task besides what
//! the bar of the card offers. Archiving and deleting take the card off the board at once; a
//! deletion asks first.

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, ClipboardItem, Entity, SharedString, Window};

use super::state::Board;

/// Where ClickUp shows a Task, by its id.
const TASK_PAGE: &str = "https://app.clickup.com/t/";

/// The Task a card menu acts on.
#[derive(Clone)]
pub struct MenuTarget {
    pub board: Entity<Board>,
    pub task_id: SharedString,
    /// The id ClickUp shows for the Task: its custom id when the Workspace gives one.
    pub shown_id: SharedString,
}

/// The items of the menu of the card of `target`.
pub fn card_menu(menu: PopupMenu, target: &MenuTarget) -> PopupMenu {
    let page = SharedString::from(format!("{TASK_PAGE}{}", target.task_id));
    let (open_page, copied_page) = (page.clone(), page);
    let shown_id = target.shown_id.clone();
    let (archived, deleted) = (target.clone(), target.clone());
    menu.accessibility_label("Task")
        .item(
            PopupMenuItem::new("Open in ClickUp")
                .icon(IconName::ExternalLink)
                .on_click(move |_, _, cx| cx.open_url(&open_page)),
        )
        .item(
            PopupMenuItem::new("Copy link")
                .icon(IconName::Link)
                .on_click(move |_, _, cx| copy(&copied_page, cx)),
        )
        .item(
            PopupMenuItem::new("Copy ID")
                .icon(IconName::Copy)
                .on_click(move |_, _, cx| copy(&shown_id, cx)),
        )
        .separator()
        .item(
            PopupMenuItem::new("Archive")
                .icon(IconName::Archive)
                .on_click(move |_, _, cx| {
                    archived
                        .board
                        .update(cx, |board, cx| board.archive_task(&archived.task_id, cx));
                }),
        )
        .item(
            PopupMenuItem::new("Delete")
                .icon(IconName::Trash)
                .danger()
                .on_click(move |_, window, cx| confirm_delete(&deleted, window, cx)),
        )
}

fn copy(text: &SharedString, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
}

/// Asks the user to confirm before the Task of `target` is deleted.
fn confirm_delete(target: &MenuTarget, window: &mut Window, cx: &mut App) {
    let target = target.clone();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let target = target.clone();
        alert
            .confirm()
            .title("Delete this task?")
            .description(
                "It is deleted from ClickUp with its Subtasks, and kept in its trash for a while.",
            )
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Keep")
            .on_ok(move |_, _, cx| {
                target
                    .board
                    .update(cx, |board, cx| board.delete_task(&target.task_id, cx));
                true
            })
    });
}
