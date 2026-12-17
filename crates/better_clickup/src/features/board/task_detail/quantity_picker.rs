//! The time estimate or the Sprint points of the Task the drawer or the sheet shows, as a chip
//! that opens the quantity popover. The new value fades in.

use clickup::Task;
use gpui_kit::{
    App, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, rgb,
};

use super::property_chip::{chevron, property_chip};
use super::quantity_menu::{Quantity, QuantityMenu};
use crate::features::board::state::Board;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

#[derive(IntoElement)]
pub struct QuantityPicker {
    board: Entity<Board>,
    task_id: String,
    quantity: Quantity,
    /// The quantity as it shows; none while the Task has none.
    label: Option<SharedString>,
}

impl QuantityPicker {
    /// The chip of `quantity` of `task` of `board`.
    pub fn new(board: &Entity<Board>, task: &Task, quantity: Quantity) -> Self {
        Self {
            board: board.clone(),
            task_id: task.id.clone(),
            quantity,
            label: quantity.label(task).map(SharedString::from),
        }
    }
}

impl RenderOnce for QuantityPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            board,
            task_id,
            quantity,
            label,
        } = self;
        let name = match quantity {
            Quantity::Estimate => "estimate",
            Quantity::Points => "points",
        };
        let fade =
            ElementId::Name(format!("task-{name}-{}", label.as_deref().unwrap_or("")).into());
        let value = match label {
            Some(label) => div().data_font().child(label),
            None => div()
                .text_color(rgb(colors().muted))
                .child(quantity.empty_label()),
        };
        let chip = property_chip(SharedString::from(format!("task-{name}-picker")))
            .child(fade_in(value, fade))
            .child(chevron());
        QuantityMenu::new(
            SharedString::from(format!("task-{name}-menu")),
            &board,
            &task_id,
            quantity,
            chip,
        )
    }
}
