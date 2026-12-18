//! The view of the row of one Task of the List view, which the rows cache: a row easing under the
//! pointer, or opening its menu, draws itself again and no other row. The rows tell each view
//! where its Task lies as they draw it, and have every view draw again once what the rows read
//! changes.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, IntoElement,
    Render, StyleRefinement, Styled as _, Window, div, px,
};
use jiff::civil::Date;

use super::columns::ColumnLayout;
use super::grid::ROW_HEIGHT;
use super::rows::Row;
use super::task_row::TaskRow;
use crate::features::board::filter_motion::Presence;
use crate::features::board::state::Board;

/// Where the row of a Task lies and how it shows at one frame.
pub struct RowFrame {
    /// The place of the Task among those of the board, and the index of its Status.
    pub place: usize,
    pub status_index: usize,
    /// The columns the row is laid out on.
    pub layout: Rc<ColumnLayout>,
    pub today: Date,
    /// How far the group of the row is folded, from 0 (open) to 1 (closed).
    pub folded: f32,
    /// How the row shows as the Filter moves it in or out; none for a row it does not move.
    pub presence: Option<Presence>,
}

impl RowFrame {
    /// Whether the row shows whole, at its own height: a row folding with its group, or moved
    /// by the Filter, changes at every frame and takes the height it is drawn at.
    pub fn is_whole(&self) -> bool {
        self.folded == 0. && self.presence.is_none()
    }
}

pub struct TaskRowView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a Task opens.
    focus: FocusHandle,
    task_id: Arc<str>,
    /// What the rows last drew the row at; none until they first draw it.
    frame: Option<RowFrame>,
}

impl TaskRowView {
    fn new(board: Entity<Board>, focus: FocusHandle, task_id: Arc<str>) -> Self {
        Self {
            board,
            focus,
            task_id,
            frame: None,
        }
    }

    /// Where a row that shows whole lies among the rows: across them, at the height of a row. A
    /// cached view is laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT))
    }

    /// Takes `frame` as what the row is drawn at. The rows call it as they draw the row, so it
    /// asks for no other frame.
    pub fn place(&mut self, frame: RowFrame) {
        self.frame = Some(frame);
    }
}

impl Render for TaskRowView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(frame) = &self.frame else {
            return div().into_any_element();
        };
        let board = self.board.read(cx);
        let (Some(task), Some(status)) = (
            board.task_at(frame.place, &self.task_id),
            board.statuses().get(frame.status_index),
        ) else {
            return div().into_any_element();
        };
        TaskRow::new(task, status, &self.board, &frame.layout, frame.today)
            .selected(board.selected_task_id() == Some(&*self.task_id))
            .checked(board.is_checked(&self.task_id))
            .folded(frame.folded)
            .moved(frame.presence.unwrap_or(Presence::WHOLE))
            .on_open(open_task(&self.board, &self.focus, &self.task_id))
            .on_check(check_task(&self.board, &self.focus, &self.task_id))
            .into_any_element()
    }
}

/// Checks the Task `task_id` for the bulk bar, or unchecks it, and takes the keyboard focus so
/// that Escape unchecks every Task.
fn check_task(
    board: &Entity<Board>,
    focus: &FocusHandle,
    task_id: &str,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (board, focus, task_id) = (board.clone(), focus.clone(), task_id.to_owned());
    move |_, window, cx| {
        window.focus(&focus, cx);
        board.update(cx, |board, cx| board.toggle_checked(&task_id, cx));
    }
}

/// Opens the Task `task_id`, and takes the keyboard focus so that Escape closes it.
fn open_task(
    board: &Entity<Board>,
    focus: &FocusHandle,
    task_id: &str,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (board, focus, task_id) = (board.clone(), focus.clone(), task_id.to_owned());
    move |_, window, cx| {
        window.focus(&focus, cx);
        board.update(cx, |board, cx| board.select_task(&task_id, cx));
    }
}

/// The views of the rows of the Tasks, by the id of their Task, kept from one frame to the next
/// so that each keeps what it drew. Cheap to clone: the view of the rows hands it to the closure
/// that draws its list.
#[derive(Clone, Default)]
pub struct RowViews(Rc<RefCell<HashMap<Arc<str>, Entity<TaskRowView>>>>);

impl RowViews {
    /// The row of the Task `task_id` of `board`, drawn at `frame`: cached while it shows whole,
    /// so that a frame that changes nothing of it reuses what it drew.
    pub fn row(
        &self,
        task_id: &Arc<str>,
        frame: RowFrame,
        board: &Entity<Board>,
        focus: &FocusHandle,
        cx: &mut App,
    ) -> AnyElement {
        let view = self
            .0
            .borrow_mut()
            .entry(task_id.clone())
            .or_insert_with(|| {
                cx.new(|_| TaskRowView::new(board.clone(), focus.clone(), task_id.clone()))
            })
            .clone();
        let whole = frame.is_whole();
        view.update(cx, |row, _| row.place(frame));
        if whole {
            view.cached(TaskRowView::layout()).into_any_element()
        } else {
            view.into_any_element()
        }
    }

    /// Has every row draw again: the rows read something else, such as a Task of the board, the
    /// columns or the day.
    pub fn draw_again(&self, cx: &mut App) {
        for view in self.0.borrow().values() {
            cx.notify(view.entity_id());
        }
    }

    /// Drops the views of the Tasks that have no row left among `rows`.
    pub fn keep(&self, rows: &[Row]) {
        let shown: HashSet<&str> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Task { task_id, .. } => Some(&**task_id),
                Row::Group { .. } | Row::Draft { .. } | Row::End => None,
            })
            .collect();
        self.0
            .borrow_mut()
            .retain(|task_id, _| shown.contains(&**task_id));
    }
}
