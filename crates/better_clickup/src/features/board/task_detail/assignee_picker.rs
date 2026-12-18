//! The assignees of the Task the drawer or the sheet shows, as a chip that opens the assignee
//! menu. The new set of avatars fades in.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use clickup::{Task, User};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px, rgb,
};

use super::assignee_menu::AssigneeMenu;
use super::edit_target::EditTarget;
use super::property_chip::{chevron, property_chip};
use crate::components::AvatarStack;
use crate::features::board::state::Board;
use crate::features::board::task_parts::unassigned_mark;
use crate::format::assignee_names;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

const AVATAR_SIDE: f32 = 22.;
/// Names the chip to the tests that measure it.
pub const CHIP_SELECTOR: &str = "task-assignee-chip";

#[derive(IntoElement)]
pub struct AssigneePicker {
    board: Entity<Board>,
    target: EditTarget,
    task: Task,
}

impl AssigneePicker {
    pub fn new(board: &Entity<Board>, task: &Task) -> Self {
        Self {
            board: board.clone(),
            target: EditTarget::task(board, &task.id),
            task: task.clone(),
        }
    }

    /// Sends the people picked to `target` rather than to the Task of the board.
    pub fn editing(mut self, target: EditTarget) -> Self {
        self.target = target;
        self
    }
}

impl RenderOnce for AssigneePicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let value = fade_in(
            div().min_w_0().child(value(&self.task.assignees)),
            ("task-assignees", assignees_key(&self.task.assignees)),
        );
        let chip = property_chip("task-assignee-picker")
            .debug_selector(|| CHIP_SELECTOR.into())
            .pl(px(6.))
            .child(value)
            .child(chevron());
        AssigneeMenu::new("task-assignee-menu", &self.board, self.target, chip).shrinks()
    }
}

/// The avatars of the assignees and their names, or an empty seat.
fn value(assignees: &[User]) -> AnyElement {
    let names = div().min_w_0().truncate().child(assignee_names(assignees));
    let row = h_flex().items_center().gap(px(8.));
    if assignees.is_empty() {
        return row
            .child(unassigned_mark())
            .child(names.text_color(rgb(colors().muted)))
            .into_any_element();
    }
    row.child(AvatarStack::new(assignees, px(AVATAR_SIDE)))
        .child(names)
        .into_any_element()
}

/// Tells one set of assignees from another, so that a new set fades in.
fn assignees_key(assignees: &[User]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for user in assignees {
        user.id.hash(&mut hasher);
    }
    hasher.finish()
}
