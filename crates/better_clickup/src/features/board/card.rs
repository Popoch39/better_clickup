//! A card of the Board view: one Task, in the Spatial card style, with its id, priority, name,
//! Subtask bar, tags, due date and assignees, under the cover of its first image when it has one.
//! It lifts under the pointer and settles back under a press.

use clickup::{Priority, SubtaskProgress, Task, User};
use gpui_kit::base::transition;
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, StatefulInteractiveElement,
    Styled as _, Window, div, px, relative, rgb,
};

use super::card_cover::{CardCover, Cover};
use super::card_subtasks::{CardSubtasks, OpenSubtask};
use super::due_date::{DueDate, task_due_date};
use super::task_parts::{id_row, meta_row, subtask_row, tag_names};
use crate::components::PointerState;
use crate::theme::metrics::{RADIUS_CARD, selectable_shadow};
use crate::theme::motion::{SLIDE, ease_control, eased};
use crate::theme::palette::colors;

/// How far the card rises under the pointer, in logical pixels.
const LIFT: f32 = 2.;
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
    subtask_cards: CardSubtasks,
    tags: Vec<SharedString>,
    due: Option<DueDate>,
    assignees: Vec<User>,
    cover: Option<Cover>,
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
            subtask_cards: CardSubtasks::new(&task.subtask_list),
            tags: tag_names(task),
            due: task_due_date(task, done),
            assignees: task.assignees.clone(),
            cover: None,
            dragged: false,
            selected: false,
        }
    }

    /// Tops the card with `cover`, the preview of the first image attached to its Task.
    pub fn cover(mut self, cover: Option<Cover>) -> Self {
        self.cover = cover;
        self
    }

    /// Dims the card while it is dragged to another column.
    pub fn dragged(mut self, dragged: bool) -> Self {
        self.dragged = dragged;
        self
    }

    /// Opens a Subtask with `open` when its card, nested at the foot of this one, is clicked,
    /// and rings the card of the `selected` Task among them.
    pub fn open_subtasks(mut self, open: &OpenSubtask, selected: Option<&str>) -> Self {
        self.subtask_cards = self.subtask_cards.opening(open, selected);
        self
    }

    /// Rings the card in accent while the drawer shows its Task.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// What the card says about its Task, top to bottom, over `subtasks`.
    fn content(&self, subtasks: CardSubtasks) -> Div {
        let name = div()
            .text_size(px(NAME_SIZE))
            .line_height(relative(NAME_LINE_HEIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(colors().ink))
            .child(self.name.clone());
        v_flex()
            .py(px(12.))
            .px(px(14.))
            .gap(px(10.))
            .children(id_row(self.custom_id.clone(), self.priority))
            .child(name)
            .children(subtask_row(self.subtasks))
            .child(meta_row(&self.tags, self.due.as_ref(), &self.assignees))
            .children(subtasks.into_element())
    }
}

impl InteractiveElement for TaskCard {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for TaskCard {}

impl RenderOnce for TaskCard {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let raised = pointer.hovered(cx) && !pointer.pressed(cx);
        let lift_target = if raised { 1. } else { 0. };
        let lift = ease_control((self.id.clone(), "lift"), lift_target, window, cx);
        let border_target: Hsla = if pointer.hovered(cx) {
            rgb(colors().border_strong).into()
        } else {
            rgb(colors().border).into()
        };
        let border = ease_control((self.id.clone(), "border"), border_target, window, cx);

        let opacity_target = if self.dragged { DRAGGED_OPACITY } else { 1. };
        let opacity = ease_control((self.id.clone(), "opacity"), opacity_target, window, cx);

        let ring_target = if self.selected { 1. } else { 0. };
        let ring = ease_control((self.id.clone(), "ring"), ring_target, window, cx);

        // The cover makes its room as the card learns that its Task has an image; a card that
        // comes on screen with it has it at once.
        let reveal_target = if self.cover.is_some() { 1. } else { 0. };
        let reveal = transition(
            (self.id.clone(), "cover"),
            reveal_target,
            eased(SLIDE),
            window,
            cx,
        );

        let subtasks = std::mem::take(&mut self.subtask_cards);
        let content = self.content(subtasks);
        let cover = self
            .cover
            .map(|cover| CardCover::new(self.id.clone(), cover, reveal));
        pointer
            .attach(self.base)
            .relative()
            .top(px(-LIFT * lift))
            .flex_none()
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(border)
            .rounded(px(RADIUS_CARD))
            .shadow(selectable_shadow(ring))
            .opacity(opacity)
            .children(cover)
            .child(content)
    }
}
