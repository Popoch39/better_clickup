//! The Status of the Task the drawer or the sheet shows, as a chip that opens the Statuses of the
//! List to move it to another one, without dragging its card. The dot eases to the colour of the
//! new Status, and its name fades in.

use clickup::{Status, Task};
use gpui_kit::component::h_flex;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    App, ElementId, Entity, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};

use super::property_chip::{chevron, property_chip};
use crate::features::board::state::Board;
use crate::features::board::task_parts::status_dot;
use crate::format::status_label;
use crate::theme::motion::{ease_control, fade_in};
use crate::theme::palette::status_color;

const MENU_MIN_WIDTH: f32 = 200.;

#[derive(IntoElement)]
pub struct StatusPicker {
    board: Entity<Board>,
    task_id: String,
    /// The name of the Status the Task is at, as ClickUp names it.
    status: String,
    label: SharedString,
    color: Hsla,
}

impl StatusPicker {
    /// The Status of `task`, which is at `status` of the board.
    pub fn new(board: &Entity<Board>, task: &Task, status: Option<&Status>) -> Self {
        Self {
            board: board.clone(),
            task_id: task.id.clone(),
            status: task.status.clone(),
            label: status_label(&task.status).into(),
            color: status_color(status.and_then(|status| status.color.as_deref())),
        }
    }
}

impl RenderOnce for StatusPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = ease_control("task-status-dot", self.color, window, cx);
        let label = fade_in(
            div().child(self.label),
            ElementId::Name(format!("task-status-{}", self.status).into()),
        );
        let Self {
            board,
            task_id,
            status,
            ..
        } = self;
        property_chip("task-status-picker")
            .child(status_dot(color))
            .child(label)
            .child(chevron())
            .dropdown_menu(move |menu, _, cx| status_menu(menu, &board, &task_id, &status, cx))
    }
}

/// One item per Status of the List, the current one checked. Picking another moves the Task.
fn status_menu(
    menu: PopupMenu,
    board: &Entity<Board>,
    task_id: &str,
    current: &str,
    cx: &App,
) -> PopupMenu {
    let menu = menu.min_w(px(MENU_MIN_WIDTH)).accessibility_label("Status");
    board.read(cx).statuses().iter().fold(menu, |menu, status| {
        menu.item(status_item(board, task_id, status).checked(status.name == current))
    })
}

/// The item of `status`: its dot and its name.
fn status_item(board: &Entity<Board>, task_id: &str, status: &Status) -> PopupMenuItem {
    let label: SharedString = status_label(&status.name).into();
    let color = status_color(status.color.as_deref());
    let shown = label.clone();
    let (board, task_id, name) = (board.clone(), task_id.to_owned(), status.name.clone());
    PopupMenuItem::element(move |_, _| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(status_dot(color))
            .child(shown.clone())
    })
    .accessibility_label(label)
    .on_click(move |_, _, cx| {
        board.update(cx, |board, cx| board.change_status(&task_id, &name, cx));
    })
}
