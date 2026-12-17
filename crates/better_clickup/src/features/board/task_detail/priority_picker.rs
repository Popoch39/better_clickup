//! The priority of the Task the drawer or the sheet shows, as a chip that opens the four levels and
//! a way to clear it. The new level fades in.

use clickup::{Priority, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, Styled as _,
    Window, div, px, rgb,
};

use super::edit_target::EditTarget;
use super::property_chip::{chevron, property_chip};
use crate::features::board::state::Board;
use crate::features::board::task_parts::{priority_label, priority_mark};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::TEXT_SIZE;

const MENU_MIN_WIDTH: f32 = 180.;
const FLAG_SIZE: f32 = 14.;
/// Every level, from the most to the least urgent.
const LEVELS: [Priority; 4] = [
    Priority::Urgent,
    Priority::High,
    Priority::Normal,
    Priority::Low,
];

#[derive(IntoElement)]
pub struct PriorityPicker {
    target: EditTarget,
    priority: Option<Priority>,
}

impl PriorityPicker {
    pub fn new(board: &Entity<Board>, task: &Task) -> Self {
        Self {
            target: EditTarget::task(board, &task.id),
            priority: task.priority,
        }
    }

    /// Sends the level picked to `target` rather than to the Task of the board.
    pub fn editing(mut self, target: EditTarget) -> Self {
        self.target = target;
        self
    }
}

impl RenderOnce for PriorityPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { target, priority } = self;
        let value = fade_in(
            div().child(value(priority)),
            ElementId::Name(format!("task-priority-{}", level_key(priority)).into()),
        );
        property_chip("task-priority-picker")
            .child(value)
            .child(chevron())
            .dropdown_menu(move |menu, _, _| priority_menu(menu, &target, priority))
    }
}

/// The level in its colour, or that there is none.
fn value(priority: Option<Priority>) -> AnyElement {
    match priority {
        Some(priority) => priority_mark(priority)
            .text_size(px(TEXT_SIZE))
            .text_color(rgb(colors().ink))
            .into_any_element(),
        None => gpui_kit::component::h_flex()
            .items_center()
            .gap(px(6.))
            .text_color(rgb(colors().muted))
            .child(Icon::new(IconName::Flag).size(px(FLAG_SIZE)))
            .child("No priority")
            .into_any_element(),
    }
}

/// What tells the levels apart in the key of the fade.
fn level_key(priority: Option<Priority>) -> &'static str {
    match priority {
        Some(Priority::Urgent) => "urgent",
        Some(Priority::High) => "high",
        Some(Priority::Normal) => "normal",
        Some(Priority::Low) => "low",
        None => "none",
    }
}

/// One item per level, then one to clear it, the current choice checked.
fn priority_menu(menu: PopupMenu, target: &EditTarget, current: Option<Priority>) -> PopupMenu {
    let menu = menu
        .min_w(px(MENU_MIN_WIDTH))
        .accessibility_label("Priority");
    let menu = LEVELS.iter().fold(menu, |menu, level| {
        let item = PopupMenuItem::element(move |_, _| {
            priority_mark(*level)
                .text_size(px(TEXT_SIZE))
                .text_color(rgb(colors().ink))
        })
        .accessibility_label(priority_label(*level))
        .checked(current == Some(*level));
        menu.item(on_pick(item, target, Some(*level)))
    });
    let clear = PopupMenuItem::new("No priority").checked(current.is_none());
    menu.separator().item(on_pick(clear, target, None))
}

/// `item`, which sets the priority of `target` to `priority` when picked.
fn on_pick(item: PopupMenuItem, target: &EditTarget, priority: Option<Priority>) -> PopupMenuItem {
    let target = target.clone();
    item.on_click(move |_, _, cx| target.set_priority(priority, cx))
}
