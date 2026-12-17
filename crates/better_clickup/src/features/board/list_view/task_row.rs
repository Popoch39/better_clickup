//! The row of one Task in the List view, on its columns: its check, its name and
//! Subtasks, its assignees, due date and priority, and the action that opens it, which slides in
//! under the pointer. The row lights up under the pointer, and while its Task is open.

use clickup::{Priority, Status, SubtaskProgress, Task, User};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb,
};

use super::grid::{
    ACTIONS_WIDTH, ASSIGNEES_WIDTH, DUE_WIDTH, PRIORITY_WIDTH, ROW_HEIGHT, cell, grid_row,
    name_cell,
};
use super::status_check::StatusCheck;
use crate::components::{AvatarStack, ClickHandler, HoverSurface, PointerState};
use crate::features::board::due_date::{DueDate, DueTone, task_due_date};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneeMenu, AssigneeTrigger, EditTarget, PriorityMenu, PriorityTrigger, TriggerLook,
};
use crate::features::board::task_parts::small_unassigned_mark;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The avatars of a row, inside their ring, and how many it shows before it counts the others.
const AVATAR_SIDE: f32 = 20.;
const MAX_AVATARS: usize = 3;
const ACTION_SIDE: f32 = 28.;
const ACTION_ICON_SIZE: f32 = 15.;
/// How far the actions slide in from the right as the pointer comes.
const ACTIONS_SLIDE: f32 = 4.;
const SUBTASK_ICON_SIZE: f32 = 11.;
const SUBTASK_COUNT_SIZE: f32 = 11.;
/// How far the flag's square reaches left of the priority column, so that the flag itself lines
/// up with the column's title.
const FLAG_INSET: f32 = 5.5;

#[derive(IntoElement)]
pub struct TaskRow {
    id: ElementId,
    task_id: SharedString,
    name: SharedString,
    status: Status,
    done: bool,
    subtasks: SubtaskProgress,
    assignees: Vec<User>,
    /// The board whose members the avatars open the assignee menu on.
    assignee_menu: Option<Entity<Board>>,
    due: Option<DueDate>,
    priority: Option<Priority>,
    /// The Task whose priority the flag of the row changes, from its menu.
    priority_target: Option<EditTarget>,
    /// Whether the drawer or the sheet shows the Task.
    selected: bool,
    /// How far the group of the row is folded, from 0 (open) to 1 (closed).
    folded: f32,
    on_open: ClickHandler,
    on_check: ClickHandler,
}

impl TaskRow {
    /// The row of `task`, at the Status `status`.
    pub fn new(task: &Task, status: &Status) -> Self {
        let done = status.is_done();
        Self {
            id: ElementId::from(SharedString::from(format!("list-row-{}", task.id))),
            task_id: task.id.clone().into(),
            name: task.name.clone().into(),
            status: status.clone(),
            done,
            subtasks: task.subtasks,
            assignees: task.assignees.clone(),
            assignee_menu: None,
            due: task_due_date(task, done),
            priority: task.priority,
            priority_target: None,
            selected: false,
            folded: 0.,
            on_open: Box::new(|_, _, _| {}),
            on_check: Box::new(|_, _, _| {}),
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Opens the priority menu from the flag of the row, to set that of `target`.
    pub fn priority_menu(mut self, target: EditTarget) -> Self {
        self.priority_target = Some(target);
        self
    }

    /// Opens the assignee menu of the Task of `board` from the avatars, in place of only showing
    /// them.
    pub fn assignee_menu(mut self, board: &Entity<Board>) -> Self {
        self.assignee_menu = Some(board.clone());
        self
    }

    /// Folds the row away with its group, by `folded` from 0 to 1.
    pub fn folded(mut self, folded: f32) -> Self {
        self.folded = folded;
        self
    }

    /// What opens the Task: its name and its action.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Box::new(handler);
        self
    }

    /// What its check does: marks the Task done, or not done.
    pub fn on_check(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_check = Box::new(handler);
        self
    }
}

impl RenderOnce for TaskRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let lit = pointer.hovered(cx) || self.selected;
        let well: Hsla = rgb(colors().well).into();
        let fill_target = if lit { well } else { well.opacity(0.) };
        let fill = ease_control((self.id.clone(), "fill"), fill_target, window, cx);
        let reveal_target = if lit { 1. } else { 0. };
        let reveal = ease_control((self.id.clone(), "actions"), reveal_target, window, cx);
        let done = self.done;
        // The rings of the avatars take the row's fill, as the design's do under the pointer.
        let ring_target: Hsla = rgb(if lit { colors().well } else { colors().surface }).into();
        let ring = ease_control((self.id.clone(), "ring"), ring_target, window, cx);

        let on_open = std::rc::Rc::new(self.on_open);
        let open_from_name = on_open.clone();
        let check = StatusCheck::new(&self.task_id, &self.status, {
            let on_check = self.on_check;
            move |event, window, cx| on_check(event, window, cx)
        });
        let name = TaskName {
            id: ElementId::from(SharedString::from(format!("list-name-{}", self.task_id))),
            name: self.name.clone(),
            done,
            on_click: Box::new(move |event, window, cx| open_from_name(event, window, cx)),
        };
        let actions = actions(&self.task_id, reveal, move |event, window, cx| {
            on_open(event, window, cx)
        });
        let folded = self.folded;
        pointer
            .attach(grid_row().id(self.id.clone()))
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT * (1. - folded)))
            .overflow_hidden()
            .opacity(1. - folded)
            .when(folded < 1., |row| {
                row.border_b_1().border_color(rgb(colors().border_soft))
            })
            .bg(fill)
            .child(check)
            .child(name_column(name, self.subtasks, done))
            .child(assignee_column(
                &self.task_id,
                &self.assignees,
                ring,
                self.assignee_menu.as_ref(),
            ))
            .child(due_column(self.due.as_ref(), done))
            .child(priority_column(
                &self.task_id,
                self.priority,
                self.priority_target,
                lit,
            ))
            .child(actions)
    }
}

/// The name, which opens the Task and warms to the link colour under the pointer.
#[derive(IntoElement)]
struct TaskName {
    id: ElementId,
    name: SharedString,
    done: bool,
    on_click: ClickHandler,
}

impl RenderOnce for TaskName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let rest = if self.done {
            colors().muted
        } else {
            colors().ink
        };
        let target: Hsla = rgb(if pointer.hovered(cx) {
            colors().link_hover
        } else {
            rest
        })
        .into();
        let color = ease_control((self.id.clone(), "color"), target, window, cx);
        let on_click = self.on_click;
        pointer
            .attach(div().id(self.id))
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .child(self.name)
    }
}

/// The name, then how many Subtasks are done when the Task has some: all of them once the Task
/// is done, as the design counts them.
fn name_column(name: TaskName, subtasks: SubtaskProgress, done: bool) -> Div {
    let subtasks_done = if done { subtasks.total } else { subtasks.done };
    let subtask_pill = (subtasks.total > 0).then(|| {
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .pl(px(5.))
            .pr(px(7.))
            .py(px(1.))
            .rounded_full()
            .bg(rgb(colors().background))
            .text_color(rgb(colors().text_secondary))
            .display_font()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(SUBTASK_COUNT_SIZE))
            .child(Icon::new(IconName::CornerDownRight).size(px(SUBTASK_ICON_SIZE)))
            .child(format!("{subtasks_done}/{}", subtasks.total))
    });
    name_cell().child(
        h_flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .child(name)
            .children(subtask_pill),
    )
}

/// The avatars of the assignees of the Task `task_id`, ringed in `ring`, the row's fill, or the
/// empty seat of a Task assigned to nobody. They open the assignee menu on the members of
/// `board`, when given one.
fn assignee_column(
    task_id: &SharedString,
    assignees: &[User],
    ring: Hsla,
    board: Option<&Entity<Board>>,
) -> Div {
    let marks: AnyElement = match board {
        Some(board) => {
            let trigger = AssigneeTrigger::row(
                SharedString::from(format!("list-assignees-{task_id}")),
                assignees,
                ring,
            );
            let id = SharedString::from(format!("list-assignee-menu-{task_id}"));
            AssigneeMenu::new(id, board, EditTarget::task(board, task_id), trigger)
                .into_any_element()
        }
        None if assignees.is_empty() => small_unassigned_mark().into_any_element(),
        None => AvatarStack::new(assignees, px(AVATAR_SIDE))
            .limit(MAX_AVATARS)
            .ring_color(ring)
            .into_any_element(),
    };
    cell(ASSIGNEES_WIDTH).flex().items_center().child(marks)
}

/// The due date, in the colour of how pressing it is: as the design marks only today's, a Task
/// due tomorrow reads plain here. "No date" for a Task due on none.
fn due_column(due: Option<&DueDate>, done: bool) -> Div {
    let (label, color, weight) = match due {
        None => (
            SharedString::from("No date"),
            colors().muted,
            FontWeight::NORMAL,
        ),
        Some(due) => {
            let (color, weight) = match due.tone {
                DueTone::Overdue => (colors().danger, FontWeight::SEMIBOLD),
                DueTone::Soon if due.is_today => (colors().due_soon_text, FontWeight::SEMIBOLD),
                DueTone::Soon | DueTone::Neutral if done => (colors().muted, FontWeight::NORMAL),
                DueTone::Soon | DueTone::Neutral => (colors().text_strong, FontWeight::NORMAL),
            };
            (due.short_label.clone(), color, weight)
        }
    };
    cell(DUE_WIDTH)
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(color))
        .font_weight(weight)
        .child(label)
}

/// The flag of the priority, filled when it is pressing, which opens the priority menu. A Task of
/// no priority shows a faint flag only while the row is `lit`.
fn priority_column(
    task_id: &str,
    priority: Option<Priority>,
    target: Option<EditTarget>,
    lit: bool,
) -> Div {
    let trigger = PriorityTrigger::new(
        SharedString::from(format!("list-priority-{task_id}")),
        priority,
        TriggerLook::Flag,
    )
    .revealed(lit);
    let flag: AnyElement = match target {
        Some(target) => PriorityMenu::new(
            SharedString::from(format!("list-priority-menu-{task_id}")),
            target,
            trigger,
        )
        .align_right()
        .into_any_element(),
        None => trigger.into_any_element(),
    };
    // The flag sits where the column's title starts: its square reaches out to the left.
    cell(PRIORITY_WIDTH)
        .flex()
        .items_center()
        .child(div().ml(px(-FLAG_INSET)).child(flag))
}

/// The action that opens the Task, `reveal` of the way in from the right.
fn actions(
    task_id: &str,
    reveal: f32,
    on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let open = HoverSurface::new(
        SharedString::from(format!("list-open-{task_id}")),
        px(RADIUS_SMALL),
    )
    .foreground(rgb(colors().text_secondary))
    .flex()
    .items_center()
    .justify_center()
    .size(px(ACTION_SIDE))
    .on_click(on_open)
    .child(Icon::new(IconName::ArrowUpRight).size(px(ACTION_ICON_SIZE)));
    cell(ACTIONS_WIDTH).flex().justify_end().child(
        h_flex()
            .relative()
            .left(px(ACTIONS_SLIDE * (1. - reveal)))
            .opacity(reveal)
            .child(open),
    )
}
