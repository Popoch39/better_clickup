//! The rows of the List view as its list draws them, one at a time and only those on screen:
//! the row of a Task is a view of its own, which reads its Task from the board as it is drawn.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, div, px,
};

use jiff::civil::Date;

use super::columns::ColumnLayout;
use super::grid::{CHECK_WIDTH, COLUMN_GAP, SELECT_WIDTH};
use super::group_header::GroupHeader;
use super::row_view::{RowFrame, RowViews};
use super::rows::Row;
use super::view::ListView;
use crate::features::board::dock::DOCK_CLEARANCE;
use crate::features::board::filter_motion::Moving;
use crate::features::board::new_task_field::NewTaskField;
use crate::features::board::state::{Board, GroupCheck};
use crate::features::board::task_count::TaskCount;
use crate::format::status_label;
use crate::theme::motion::rise_in;
use crate::theme::palette::status_color;

/// The room above and under the field for a new Task in its row.
const DRAFT_ROW_PADDING: f32 = 6.;
/// How far in the field for a new Task starts: past the box and the check of the rows.
const DRAFT_INDENT: f32 = SELECT_WIDTH + COLUMN_GAP + CHECK_WIDTH;

/// What every row of one frame reads: the board, the view, and how far each group is folded.
pub struct RowContext {
    pub board: Entity<Board>,
    pub view: WeakEntity<ListView>,
    /// The Board view takes the keyboard focus as a Task opens, so that Escape closes it.
    pub focus: FocusHandle,
    /// How far the group of each Status of the board is folded, by its index.
    pub folded: Rc<[f32]>,
    /// The field for a new Task, which the row of a group shows while it is open there.
    pub new_task: Entity<NewTaskField>,
    /// The views of the rows of the Tasks, each cached apart.
    pub rows: RowViews,
    /// The columns the rows are laid out on.
    pub layout: Rc<ColumnLayout>,
    /// The Tasks of each group the toolbar keeps, by the index of its Status, which its box
    /// checks.
    pub group_tasks: Rc<[Rc<[Arc<str>]>]>,
    /// How many of the Tasks of each group are checked, by the index of its Status.
    pub group_checks: Rc<[GroupCheck]>,
    pub today: Date,
    /// The rows the Filter moves in or out, and the frame they are drawn at.
    pub moving: Moving,
    pub now: Instant,
}

impl RowContext {
    fn folded(&self, status_index: usize) -> f32 {
        self.folded.get(status_index).copied().unwrap_or(0.)
    }

    fn group_check(&self, status_index: usize) -> GroupCheck {
        self.group_checks
            .get(status_index)
            .copied()
            .unwrap_or(GroupCheck::None)
    }

    fn group_tasks(&self, status_index: usize) -> Rc<[Arc<str>]> {
        self.group_tasks
            .get(status_index)
            .cloned()
            .unwrap_or_else(|| Rc::from([]))
    }
}

/// The row `row` of the list, as the list draws it.
pub fn row_element(row: Option<&Row>, context: &RowContext, cx: &mut App) -> AnyElement {
    match row {
        Some(Row::Group {
            status_index,
            count,
        }) => group_row(*status_index, *count, "list-group", context, cx),
        Some(Row::Task {
            task_id,
            place,
            status_index,
        }) => task_row(task_id, *place, *status_index, context, cx),
        Some(Row::Draft { .. }) => draft_row(context),
        Some(Row::End) => div().h(px(DOCK_CLEARANCE)).into_any_element(),
        None => div().into_any_element(),
    }
}

/// The field for a new Task, under the names of the Tasks of its group, as wide as they are.
fn draft_row(context: &RowContext) -> AnyElement {
    div()
        .w_full()
        .max_w(px(DRAFT_INDENT + context.layout.name_width))
        .pl(px(DRAFT_INDENT))
        .py(px(DRAFT_ROW_PADDING))
        .child(context.new_task.clone())
        .into_any_element()
}

/// The header of the group of the Status `status_index`, holding `count` Tasks, under an id
/// starting with `prefix`: the copy that stays at the top of the rows has its own.
pub fn group_row(
    status_index: usize,
    count: TaskCount,
    prefix: &str,
    context: &RowContext,
    cx: &App,
) -> AnyElement {
    let board = context.board.read(cx);
    let Some(status) = board.statuses().get(status_index) else {
        return div().into_any_element();
    };
    let view = context.view.clone();
    let tasks = context.group_tasks(status_index);
    let check = context.group_check(status_index);
    let header = GroupHeader::new(
        SharedString::from(format!("{prefix}-{}", status.name)),
        status_label(&status.name).into(),
        status_color(status.color.as_deref()),
        count,
        context.folded(status_index),
        move |_, window, cx| {
            // A view already released has no group left to fold.
            view.update(cx, |view, cx| view.toggle_group(status_index, window, cx))
                .ok();
        },
    );
    if tasks.is_empty() {
        return header.into_any_element();
    }
    let (board, focus) = (context.board.clone(), context.focus.clone());
    header
        .select(check, move |_, window, cx| {
            // Escape unchecks them, from the Board view.
            window.focus(&focus, cx);
            let checked = check != GroupCheck::All;
            board.update(cx, |board, cx| board.set_checked(&tasks, checked, cx));
        })
        .into_any_element()
}

/// The row of the Task `task_id`, at `place` on the board and in the group of the Status
/// `status_index`: its view, told where it lies at this frame. A row whose Task has just landed
/// in its group rises in.
fn task_row(
    task_id: &Arc<str>,
    place: usize,
    status_index: usize,
    context: &RowContext,
    cx: &mut App,
) -> AnyElement {
    let board = context.board.read(cx);
    if board.task_at(place, task_id).is_none() || board.statuses().get(status_index).is_none() {
        return div().into_any_element();
    }
    let landing = board
        .landings()
        .iter()
        .find(|landing| landing.task_id == **task_id)
        .map(|landing| landing.number);
    let frame = RowFrame {
        place,
        status_index,
        layout: context.layout.clone(),
        today: context.today,
        folded: context.folded(status_index),
        presence: context.moving.presence(task_id, context.now),
    };
    let row = context
        .rows
        .row(task_id, frame, &context.board, &context.focus, cx);
    match landing {
        Some(number) => {
            rise_in(div().w_full().child(row), ("list-landing", number)).into_any_element()
        }
        None => row,
    }
}
