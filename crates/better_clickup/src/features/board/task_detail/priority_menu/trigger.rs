//! What opens the priority menu from a card or a List row: the flag of the priority, filled when it
//! is pressing. A Task of no priority shows a faint flag only while its card or row
//! is under the pointer, or its menu open. It fills in under the pointer as every Spatial control.

use clickup::Priority;
use gpui_kit::component::Icon;
use gpui_kit::component::Selectable;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    px, rgb,
};

use crate::app::PriorityFlag;
use crate::components::HoverSurface;
use crate::features::board::task_parts::priority_color;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const FLAG_SIZE: f32 = 15.;
/// The square a flag sits in, which the pointer fills.
const FLAG_BOX: f32 = 26.;

#[derive(IntoElement)]
pub struct PriorityTrigger {
    id: ElementId,
    priority: Option<Priority>,
    /// Whether the card or the row is under the pointer, which shows the flag of no priority.
    revealed: bool,
    /// Whether its menu is open.
    open: bool,
}

impl PriorityTrigger {
    pub fn new(id: impl Into<ElementId>, priority: Option<Priority>) -> Self {
        Self {
            id: id.into(),
            priority,
            revealed: false,
            open: false,
        }
    }

    /// Shows the flag of a Task of no priority while `revealed`.
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }
}

/// The menu marks its trigger selected while it is open.
impl Selectable for PriorityTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for PriorityTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.priority.is_some() || self.revealed || self.open;
        let opacity = ease_control(
            (self.id.clone(), "reveal"),
            f32::from(u8::from(shown)),
            window,
            cx,
        );
        HoverSurface::new(self.id, px(RADIUS_SMALL))
            .selected(self.open)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(FLAG_BOX))
            .opacity(opacity)
            .child(content(self.priority))
    }
}

/// The flag of the priority, or the faint flag of none.
fn content(priority: Option<Priority>) -> AnyElement {
    match priority {
        Some(priority) => flag(priority).into_any_element(),
        None => Icon::new(PriorityFlag::Hollow)
            .size(px(FLAG_SIZE))
            .text_color(rgb(colors().muted))
            .into_any_element(),
    }
}

/// The flag of a priority, filled when it is pressing.
fn flag(priority: Priority) -> Icon {
    let flag = match priority {
        Priority::Urgent | Priority::High => PriorityFlag::Filled,
        Priority::Normal | Priority::Low => PriorityFlag::Hollow,
    };
    Icon::new(flag)
        .size(px(FLAG_SIZE))
        .text_color(rgb(priority_color(priority)))
}
