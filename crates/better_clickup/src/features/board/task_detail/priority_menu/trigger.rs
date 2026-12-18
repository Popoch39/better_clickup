//! What opens the priority menu from a card or a List row: the flag of the priority, filled when it
//! is pressing. A Task of no priority shows a faint flag only while its card or row
//! is under the pointer, or its menu open. It fills in under the pointer as every Spatial control.

use clickup::Priority;
use gpui_kit::component::Icon;
use gpui_kit::component::Selectable;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div, px, rgb,
};

use crate::app::PriorityFlag;
use crate::components::HoverSurface;
use crate::features::board::task_parts::{priority_color, priority_label};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const FLAG_SIZE: f32 = 15.;
/// The square a flag sits in, which the pointer fills.
const FLAG_BOX: f32 = 26.;
const LABEL_GAP: f32 = 6.;
const LABEL_PADDING: f32 = 8.;

#[derive(IntoElement)]
pub struct PriorityTrigger {
    id: ElementId,
    priority: Option<Priority>,
    /// Whether the card or the row is under the pointer, which shows the flag of no priority.
    revealed: bool,
    /// Whether its menu is open.
    open: bool,
    /// Whether the name of the priority follows its flag, as a column of priorities shows it.
    labeled: bool,
}

impl PriorityTrigger {
    pub fn new(id: impl Into<ElementId>, priority: Option<Priority>) -> Self {
        Self {
            id: id.into(),
            priority,
            revealed: false,
            open: false,
            labeled: false,
        }
    }

    /// Follows the flag with the name of the priority, when there is one.
    pub fn labeled(mut self, labeled: bool) -> Self {
        self.labeled = labeled;
        self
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
        let label = self.priority.filter(|_| self.labeled).map(priority_name);
        let surface = HoverSurface::new(self.id, px(RADIUS_SMALL))
            .selected(self.open)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(FLAG_BOX))
            .opacity(opacity)
            .child(content(self.priority));
        match label {
            // The flag keeps the place it has alone, its name after it.
            Some(label) => surface
                .gap(px(LABEL_GAP))
                .pl(px((FLAG_BOX - FLAG_SIZE) / 2.))
                .pr(px(LABEL_PADDING))
                .child(label),
            None => surface.w(px(FLAG_BOX)),
        }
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

/// The name of a priority after its flag.
fn priority_name(priority: Priority) -> impl IntoElement {
    div()
        .whitespace_nowrap()
        .text_color(rgb(colors().text_strong))
        .child(priority_label(priority))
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
