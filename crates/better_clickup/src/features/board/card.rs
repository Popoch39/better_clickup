//! A card of the Board view: one Task, in the Spatial card style, with its id, priority, name,
//! Subtask bar, tags, due date and assignees. It lifts under the pointer and settles back under a
//! press.

use clickup::{Priority, SubtaskProgress, Task, User};
use gpui_kit::base::transition;
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, BoxShadow, Div, ElementId, FontWeight, Hsla, InteractiveElement, Interactivity,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, px, relative, rgb,
};

use super::due_date::{self, DueDate};
use super::task_parts::{id_row, meta_row, subtask_row};
use crate::components::PointerState;
use crate::theme::metrics::{RADIUS_CARD, resting_shadow};
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::{ACCENT, BORDER, BORDER_STRONG, INK, SURFACE};

/// How far the card rises under the pointer, in logical pixels.
const LIFT: f32 = 2.;
/// The width of the accent ring of the card whose Task the drawer shows.
const RING_WIDTH: f32 = 2.;
/// How visible the card stays while it is dragged away, keeping its place in the column.
const DRAGGED_OPACITY: f32 = 0.4;
const NAME_SIZE: f32 = 14.;
const NAME_LINE_HEIGHT: f32 = 1.35;

/// Handlers attach to the card itself, as to a `div` with an id.
#[derive(IntoElement)]
pub struct TaskCard {
    id: ElementId,
    base: Stateful<Div>,
    custom_id: Option<SharedString>,
    priority: Option<Priority>,
    name: SharedString,
    subtasks: SubtaskProgress,
    tags: Vec<SharedString>,
    due: Option<DueDate>,
    assignees: Vec<User>,
    dragged: bool,
    selected: bool,
}

impl TaskCard {
    /// The card of `task`, which is `done` when its Status counts as done: a done Task's due
    /// date is never pressing.
    pub fn new(task: &Task, done: bool) -> Self {
        let id = ElementId::from(SharedString::from(format!("task-card-{}", task.id)));
        Self {
            base: div().id(id.clone()),
            id,
            custom_id: task.custom_id.clone().map(SharedString::from),
            priority: task.priority,
            name: task.name.clone().into(),
            subtasks: task.subtasks,
            tags: task.tags.iter().cloned().map(SharedString::from).collect(),
            due: task
                .due_date
                .and_then(|due| DueDate::new(due, done, due_date::today())),
            assignees: task.assignees.clone(),
            dragged: false,
            selected: false,
        }
    }

    /// Dims the card while it is dragged to another column.
    pub fn dragged(mut self, dragged: bool) -> Self {
        self.dragged = dragged;
        self
    }

    /// Rings the card in accent while the drawer shows its Task.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// What the card says about its Task, top to bottom.
    fn content(&self) -> Div {
        let name = div()
            .text_size(px(NAME_SIZE))
            .line_height(relative(NAME_LINE_HEIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(INK))
            .child(self.name.clone());
        v_flex()
            .gap(px(10.))
            .children(id_row(self.custom_id.clone(), self.priority))
            .child(name)
            .children(subtask_row(self.subtasks))
            .child(meta_row(&self.tags, self.due.as_ref(), &self.assignees))
    }
}

impl InteractiveElement for TaskCard {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for TaskCard {}

impl RenderOnce for TaskCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let raised = pointer.hovered(cx) && !pointer.pressed(cx);
        let eased = || motion::eased(CONTROL);
        let lift_target = if raised { 1. } else { 0. };
        let lift = transition((self.id.clone(), "lift"), lift_target, eased(), window, cx);
        let border_target: Hsla = if pointer.hovered(cx) {
            rgb(BORDER_STRONG).into()
        } else {
            rgb(BORDER).into()
        };
        let border = transition(
            (self.id.clone(), "border"),
            border_target,
            eased(),
            window,
            cx,
        );

        let opacity_target = if self.dragged { DRAGGED_OPACITY } else { 1. };
        let opacity = transition(
            (self.id.clone(), "opacity"),
            opacity_target,
            eased(),
            window,
            cx,
        );

        let ring_target = if self.selected { 1. } else { 0. };
        let ring = transition((self.id.clone(), "ring"), ring_target, eased(), window, cx);

        let content = self.content();
        pointer
            .attach(self.base)
            .relative()
            .top(px(-LIFT * lift))
            .flex_none()
            .py(px(12.))
            .px(px(14.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(border)
            .rounded(px(RADIUS_CARD))
            .shadow(shadow(ring))
            .opacity(opacity)
            .child(content)
    }
}

/// The shadow the card rests on, with the accent ring of a selected card eased in by `ring`
/// from 0 to 1. The ring draws over the resting shadow, which it hides once it is in.
fn shadow(ring: f32) -> Vec<BoxShadow> {
    let mut shadow = resting_shadow();
    if ring > 0. {
        let accent: Hsla = rgb(ACCENT).into();
        shadow.push(
            BoxShadow::new(px(0.), px(0.), accent.opacity(ring)).spread_radius(px(RING_WIDTH)),
        );
    }
    shadow
}
