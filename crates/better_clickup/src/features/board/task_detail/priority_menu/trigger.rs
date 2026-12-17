//! What opens the priority menu from a card or a List row: the priority as the card shows it, or
//! its flag as the row does. A Task of no priority shows a faint flag only while its card or row
//! is under the pointer, or its menu open. It fills in under the pointer as every Spatial control.

use clickup::Priority;
use gpui_kit::component::Icon;
use gpui_kit::component::Selectable;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    px, rgb,
};

use crate::app::PriorityFlag;
use crate::components::HoverSurface;
use crate::features::board::task_parts::{priority_color, priority_mark};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const FLAG_SIZE: f32 = 15.;
/// The square a flag sits in, which the pointer fills.
const FLAG_BOX: f32 = 26.;
/// The room around the priority of a card, which the pointer fills without moving it.
const MARK_PADDING_X: f32 = 6.;
const MARK_PADDING_Y: f32 = 3.;

/// How the trigger shows the priority.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TriggerLook {
    /// Its coloured square and its name, as on a card.
    Mark,
    /// Its flag, as in a row of the List view.
    Flag,
}

#[derive(IntoElement)]
pub struct PriorityTrigger {
    id: ElementId,
    priority: Option<Priority>,
    look: TriggerLook,
    /// Whether the card or the row is under the pointer, which shows the flag of no priority.
    revealed: bool,
    /// Whether its menu is open.
    open: bool,
}

impl PriorityTrigger {
    pub fn new(id: impl Into<ElementId>, priority: Option<Priority>, look: TriggerLook) -> Self {
        Self {
            id: id.into(),
            priority,
            look,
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
        let look = self.look;
        HoverSurface::new(self.id, px(RADIUS_SMALL))
            .selected(self.open)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .opacity(opacity)
            .map(|surface| match look {
                // Its padding goes out over the room around it: the priority stays where the card
                // put it.
                TriggerLook::Mark => surface
                    .px(px(MARK_PADDING_X))
                    .py(px(MARK_PADDING_Y))
                    .mx(px(-MARK_PADDING_X))
                    .my(px(-MARK_PADDING_Y)),
                TriggerLook::Flag => surface.size(px(FLAG_BOX)),
            })
            .child(content(self.priority, look))
    }
}

/// The priority as `look` shows it, or the faint flag of none.
fn content(priority: Option<Priority>, look: TriggerLook) -> AnyElement {
    match (priority, look) {
        (Some(priority), TriggerLook::Mark) => priority_mark(priority).into_any_element(),
        (Some(priority), TriggerLook::Flag) => flag(priority).into_any_element(),
        (None, _) => Icon::new(PriorityFlag::Hollow)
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
