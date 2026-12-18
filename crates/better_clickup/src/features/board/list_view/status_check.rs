//! The round check at the start of a row: the mark of the Status of its Task, which fills with
//! the colour of the Status and shows a tick once the Task is done. Clicking it opens the menu of
//! the Statuses of the List, as ClickUp does; it keeps its hover fill while the menu is open.

use clickup::{Status, StatusKind};
use gpui_kit::component::Selectable;
use gpui_kit::{
    App, ElementId, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, px, rgb,
};

use super::grid::CHECK_WIDTH;
use crate::components::{HoverSurface, status_ring};
use crate::theme::motion::ease_control;
use crate::theme::palette::{colors, status_color};

/// The rounding of the check's hover fill, a step tighter than a small button's.
const RADIUS: f32 = 7.;
/// How far the fill draws in under a press: the design scales the check to 0.88.
const PRESS_INSET: f32 = 0.06;

#[derive(IntoElement)]
pub struct StatusCheck {
    id: ElementId,
    color: Hsla,
    done: bool,
    in_progress: bool,
    /// Whether the menu it opens is open.
    open: bool,
}

impl StatusCheck {
    /// The check of the Task `task_id`, at the Status `status`.
    pub fn new(task_id: &str, status: &Status) -> Self {
        Self {
            id: ElementId::from(SharedString::from(format!("list-check-{task_id}"))),
            color: status_color(status.color.as_deref()),
            done: status.is_done(),
            in_progress: status.kind == StatusKind::Custom,
            open: false,
        }
    }
}

/// The menu marks its trigger selected while it is open.
impl Selectable for StatusCheck {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for StatusCheck {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let done_target = if self.done { 1. } else { 0. };
        let done = ease_control((self.id.clone(), "done"), done_target, window, cx);
        HoverSurface::new(self.id, px(RADIUS))
            .hover_fill(rgb(colors().border))
            .press_inset(PRESS_INSET)
            .selected(self.open)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(CHECK_WIDTH))
            .child(status_ring(self.color, done, self.in_progress))
    }
}
