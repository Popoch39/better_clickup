//! A card of the Board view: one Task, in the Spatial card style, with its id, priority, name,
//! Subtask bar, tags, due date and assignees, under the cover of its first image when it has one.
//! It lifts under the pointer and settles back under a press.

use std::sync::Arc;

use clickup::{Priority, SubtaskProgress, Task, User};
use gpui_kit::base::transition;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement, Interactivity,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, px, relative, rgb,
};

use super::card_actions::{CardActions, CardActionsTarget};
use super::card_cover::{CardCover, Cover};
use super::card_field::CardEdit;
use super::card_subtasks::{CardSubtasks, OpenSubtask};
use super::due_date::{DueDate, task_due_date};
use super::state::Board;
use super::task_detail::{
    AssigneeMenu, AssigneeTrigger, EditTarget, PriorityMenu, PriorityTrigger, TriggerLook,
};
use super::task_parts::{
    TagLabel, assignee_marks, id_row, meta_row, priority_mark, subtask_row, tag_labels,
};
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
/// The height of a line of the name, which the bar of quick actions is centred on.
pub(super) const NAME_LINE: f32 = NAME_SIZE * NAME_LINE_HEIGHT;
/// The room on each side of the content of the card.
const PADDING_X: f32 = 14.;
/// Where the flag of a Task of no priority sits, in the top right corner of the card's content.
const EMPTY_FLAG_TOP: f32 = 7.;
const EMPTY_FLAG_RIGHT: f32 = 8.;
/// How far from the right of the name the bar of quick actions ends: as far from the edge of the
/// card as the flag of no priority, or left of that flag when it is there, in its square of 26.
const BAR_RIGHT: f32 = EMPTY_FLAG_RIGHT - PADDING_X;
const BAR_RIGHT_OF_FLAG: f32 = BAR_RIGHT + 26. + 4.;

/// Handlers attach to the card itself, as to a `div` with an id.
#[derive(IntoElement)]
pub struct TaskCard {
    id: ElementId,
    base: Stateful<Div>,
    task_id: SharedString,
    custom_id: Option<SharedString>,
    priority: Option<Priority>,
    name: SharedString,
    subtasks: SubtaskProgress,
    subtask_cards: CardSubtasks,
    tags: Vec<TagLabel>,
    due: Option<DueDate>,
    assignees: Vec<User>,
    /// The board whose members the avatars open the assignee menu on, for a card that edits.
    assignee_menu: Option<Entity<Board>>,
    cover: Option<Cover>,
    /// The Task whose priority the card changes from its menu; none for a card that only shows.
    priority_target: Option<EditTarget>,
    /// What the bar of quick actions acts on; none for a card that only shows.
    actions: Option<CardActionsTarget>,
    /// Whether the Task is at a Status that counts as done.
    done: bool,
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
            task_id: task.id.clone().into(),
            custom_id: task.custom_id.clone().map(SharedString::from),
            priority: task.priority,
            name: task.name.clone().into(),
            subtasks: task.subtasks,
            subtask_cards: CardSubtasks::new(&task.subtask_list),
            tags: tag_labels(task),
            due: task_due_date(task, done),
            assignees: task.assignees.clone(),
            assignee_menu: None,
            cover: None,
            priority_target: None,
            actions: None,
            done,
            dragged: false,
            selected: false,
        }
    }

    /// Tops the card with `cover`, the preview of the first image attached to its Task.
    pub fn cover(mut self, cover: Option<Cover>) -> Self {
        self.cover = cover;
        self
    }

    /// Opens the priority menu from the priority of the card, to set that of `target`: from a
    /// faint flag in its corner, under the pointer, for a Task of none.
    pub fn priority_menu(mut self, target: EditTarget) -> Self {
        self.priority_target = Some(target);
        self
    }

    /// Floats the bar of quick actions of `target` at the end of the name while the card is under
    /// the pointer, and shows the field it opens.
    pub fn quick_actions(mut self, target: CardActionsTarget) -> Self {
        self.actions = Some(target);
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

    /// Opens the assignee menu of the Task of `board` from the avatars, in place of only showing
    /// them.
    pub fn assignee_menu(mut self, board: &Entity<Board>) -> Self {
        self.assignee_menu = Some(board.clone());
        self
    }

    /// The avatars of the assignees, which open the assignee menu when the card edits.
    fn assignees(&self) -> AnyElement {
        let Some(board) = &self.assignee_menu else {
            return assignee_marks(&self.assignees);
        };
        let trigger = AssigneeTrigger::card(
            SharedString::from(format!("card-assignees-{}", self.task_id)),
            &self.assignees,
        );
        let target = EditTarget::task(board, &self.task_id);
        let id = SharedString::from(format!("card-assignee-menu-{}", self.task_id));
        AssigneeMenu::new(id, board, target, trigger)
            .align_right()
            .into_any_element()
    }

    /// Rings the card in accent while the drawer shows its Task.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The priority of the card, which opens its menu when the card has one. The flag of a Task
    /// of no priority shows while the card is `hovered`.
    fn priority(&self, hovered: bool) -> Option<AnyElement> {
        let Some(target) = self.priority_target.clone() else {
            return self
                .priority
                .map(|priority| priority_mark(priority).into_any_element());
        };
        let card = Arc::new(self.id.clone());
        let trigger = PriorityTrigger::new(
            ElementId::NamedChild(card.clone(), "priority".into()),
            self.priority,
            TriggerLook::Mark,
        )
        .revealed(hovered);
        let menu_id = ElementId::NamedChild(card, "priority-menu".into());
        Some(
            PriorityMenu::new(menu_id, target, trigger)
                .align_right()
                .into_any_element(),
        )
    }

    /// The name of the Task.
    fn name(&self) -> Div {
        div()
            .text_size(px(NAME_SIZE))
            .line_height(relative(NAME_LINE_HEIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(colors().ink))
            .child(self.name.clone())
    }

    /// The name, with the bar of quick actions at its end while the card is `hovered`, or the
    /// field that renames the Task in its place. The bar keeps clear of the flag of no priority
    /// in the corner, when it is there.
    fn name_row(&self, hovered: bool, editing: Option<CardEdit>) -> AnyElement {
        let Some(actions) = &self.actions else {
            return self.name().into_any_element();
        };
        if editing == Some(CardEdit::Rename) {
            return actions.field.clone().into_any_element();
        }
        let shown_id = self
            .custom_id
            .clone()
            .unwrap_or_else(|| self.task_id.clone());
        // The flag in the corner sits by the name when no custom id is above it.
        let flag_in_corner =
            self.priority.is_none() && self.priority_target.is_some() && self.custom_id.is_none();
        let right = if flag_in_corner {
            BAR_RIGHT_OF_FLAG
        } else {
            BAR_RIGHT
        };
        let bar = CardActions::new(&self.id, &self.task_id, shown_id, actions)
            .done(self.done)
            .shown(hovered && editing.is_none())
            .right(right);
        div()
            .relative()
            .child(self.name())
            .child(bar)
            .into_any_element()
    }

    /// What the card says about its Task, top to bottom, over `subtasks`, with the field
    /// `editing` opens. A Task of no priority keeps its flag in the corner, so that it takes no
    /// room.
    fn content(&self, subtasks: CardSubtasks, hovered: bool, editing: Option<CardEdit>) -> Div {
        let priority = self.priority(hovered);
        let (in_row, in_corner) = if self.priority.is_some() {
            (priority, None)
        } else {
            (None, priority)
        };
        let subtask_field = self
            .actions
            .as_ref()
            .filter(|_| editing == Some(CardEdit::Subtask))
            .map(|actions| actions.field.clone());
        v_flex()
            .relative()
            .py(px(12.))
            .px(px(PADDING_X))
            .gap(px(10.))
            .children(id_row(self.custom_id.clone(), in_row))
            .child(self.name_row(hovered, editing))
            .children(subtask_row(self.subtasks))
            .child(meta_row(&self.tags, self.due.as_ref(), self.assignees()))
            .children(subtasks.into_element())
            .children(subtask_field)
            .when_some(in_corner, |content, flag| {
                content.child(
                    div()
                        .absolute()
                        .top(px(EMPTY_FLAG_TOP))
                        .right(px(EMPTY_FLAG_RIGHT))
                        .child(flag),
                )
            })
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

        let editing = self
            .actions
            .as_ref()
            .and_then(|actions| actions.field.read(cx).open_on(&self.task_id));
        let subtasks = std::mem::take(&mut self.subtask_cards);
        let content = self.content(subtasks, pointer.hovered(cx), editing);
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
