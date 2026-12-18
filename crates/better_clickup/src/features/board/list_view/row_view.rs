//! The view of the row of one Task of the List view, which the rows cache: a row easing under the
//! pointer, or opening its menu, draws itself again and no other row. The rows tell each view
//! where its Task lies as they draw it, and have draw again the views that show something else of
//! the board: all of them once its content changed, those of the Tasks opened, closed, checked or
//! unchecked otherwise.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, EntityId, FocusHandle,
    IntoElement, Render, StyleRefinement, Styled as _, Window, div, px,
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
    fn is_whole(&self) -> bool {
        self.folded == 0. && self.presence.is_none()
    }

    /// Whether a row drawn at `self` shows the same once drawn at `other`. The place of its
    /// Task on the board only tells where to read it.
    fn shows_the_same_as(&self, other: &Self) -> bool {
        self.status_index == other.status_index
            && Rc::ptr_eq(&self.layout, &other.layout)
            && self.today == other.today
            && self.folded == other.folded
            && self.presence == other.presence
    }
}

/// What a row was drawn from on the board: all it shows of it, which a later board is compared
/// with to tell whether the row shows something else.
#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    /// The [`Board::content_revision`] the Task and its Status were read at.
    revision: u64,
    /// Whether the drawer or the sheet shows the Task.
    selected: bool,
    /// Whether the Task is checked for the bulk bar.
    checked: bool,
}

impl Drawn {
    fn read(board: &Board, task_id: &str) -> Self {
        Self {
            revision: board.content_revision(),
            selected: board.selected_task_id() == Some(task_id),
            checked: board.is_checked(task_id),
        }
    }
}

pub struct TaskRowView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a Task opens.
    focus: FocusHandle,
    task_id: Arc<str>,
    /// What the rows last drew the row at; none until they first draw it.
    frame: Option<RowFrame>,
    /// What the row was last drawn from on the board; none until it is drawn.
    drawn: Option<Drawn>,
}

impl TaskRowView {
    fn new(board: Entity<Board>, focus: FocusHandle, task_id: Arc<str>) -> Self {
        Self {
            board,
            focus,
            task_id,
            frame: None,
            drawn: None,
        }
    }

    /// Whether the row may show something else once drawn from `board` as it is now.
    fn is_stale(&self, board: &Board) -> bool {
        self.drawn
            .is_some_and(|drawn| drawn != Drawn::read(board, &self.task_id))
    }

    /// Whether the row shows the same at `frame` as where the rows last drew it.
    fn shows_the_same_at(&self, frame: &RowFrame) -> bool {
        self.frame
            .as_ref()
            .is_none_or(|drawn| drawn.shows_the_same_as(frame))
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
        let drawn = Drawn::read(board, &self.task_id);
        self.drawn = Some(drawn);
        TaskRow::new(task, status, &self.board, &frame.layout, frame.today)
            .selected(drawn.selected)
            .checked(drawn.checked)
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
    /// The row of the Task `task_id` of `board`, drawn at `frame`: cached while it shows whole
    /// and as the rows last drew it, so that a frame that changes nothing of it reuses what it
    /// drew. A row drawn elsewhere than the last time is drawn again, cache or not.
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
        let reuses = frame.is_whole() && view.read(cx).shows_the_same_at(&frame);
        view.update(cx, |row, _| row.place(frame));
        if reuses {
            view.cached(TaskRowView::layout()).into_any_element()
        } else {
            view.into_any_element()
        }
    }

    /// Has the rows draw again that may show something else of `board` than they drew: all of
    /// them once its content changed, else those of the Tasks it opens or checks otherwise. A
    /// cached row draws again only once it is notified: reading the board is not enough.
    pub fn draw_stale_again(&self, board: &Entity<Board>, cx: &mut App) {
        let stale: Vec<EntityId> = {
            let board = board.read(cx);
            self.0
                .borrow()
                .values()
                .filter(|view| view.read(cx).is_stale(board))
                .map(Entity::entity_id)
                .collect()
        };
        for view in stale {
            cx.notify(view);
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
