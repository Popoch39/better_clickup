//! The view of one Status column. Each column is a view of its own, cached by the row of columns:
//! what changes inside it, such as a card easing under the pointer or its cards scrolling,
//! draws that column again and none of the others.
//!
//! It keeps its cards from one change of the board to the next, in a list that renders only the
//! cards on screen: a frame of the column costs the cards in view, however long it is.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use clickup::{BoardContent, Status, Task};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, ListAlignment, ListState,
    ParentElement as _, Render, StyleRefinement, Styled as _, Subscription, Window, div, px,
};

use super::card_context::CardContext;
use super::card_field::CardField;
use super::column::{ColumnCards, StatusColumn};
use super::columns::{CardSlot, card_slots, changed_cards};
use super::filter_motion::{FilterMotion, Moving, on_screen};
use super::new_task_field::NewTaskField;
use super::state::{Board, BoardState, Refreshed};
use super::task_count::TaskCount;
use crate::theme::metrics::COLUMN_WIDTH;
use crate::theme::motion::LEAVE;

/// How far past the bottom of the column cards are measured ahead of being scrolled into view,
/// and how high the first frame of a column measures before it knows its own height.
const OVERDRAW: f32 = 1000.;

pub struct ColumnView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a card is opened or dragged.
    focus: FocusHandle,
    /// The name of the Status this column shows.
    status: String,
    /// The Status of the loaded board, with how many of the Tasks at it the Filter keeps; none
    /// while the board loads again, or once it no longer has the Status.
    shown: Option<(Status, TaskCount)>,
    /// The cards the Filter just left out or brought back, while they move.
    filter_motion: FilterMotion,
    /// The cards the Filter moves, as of the last change, to draw them.
    moving: Moving,
    /// Drops the cards the Filter left out once they have folded away; replaced as more leave.
    _settle: Option<gpui_kit::Task<()>>,
    /// The cards of the column, as of the last change of the board. Kept while the board loads
    /// again, so that the column comes back with its scroll.
    cards: Rc<[CardSlot]>,
    /// The scroll of the cards and the height of each, measured as it shows.
    list: ListState,
    /// The [`Board::content_revision`] the cards were last read at.
    revision: u64,
    /// What the column shows of the board besides its cards, as of the last change of the board.
    marks: ColumnMarks,
    /// The field for a new Task, shown at the end of the column while it is open at its Status.
    new_task: Entity<NewTaskField>,
    /// The field a card of the column opens in place, to rename its Task or name a new Subtask.
    card_field: Entity<CardField>,
    _board_changed: Subscription,
    _card_field_changed: Subscription,
    _board_refreshed: Subscription,
    _filter_changed: Subscription,
}

impl ColumnView {
    pub fn new(
        board: Entity<Board>,
        focus: FocusHandle,
        status: String,
        new_task: Entity<NewTaskField>,
        cx: &mut Context<Self>,
    ) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |column, _, cx| column.follow_board(cx));
        // A Remote change draws again only the columns it touched.
        let board_refreshed =
            cx.subscribe(&board, |column: &mut Self, _, refreshed: &Refreshed, cx| {
                if refreshed.statuses.contains(&column.status) {
                    column.read_cards(cx);
                    cx.notify();
                }
            });
        let filter = board.read(cx).filter().clone();
        // A keystroke in the search draws again only the columns whose cards it changes.
        let filter_changed = cx.observe(&filter, |column, _, cx| {
            if column.read_cards(cx) {
                cx.notify();
            }
        });
        let card_field = cx.new(|_| CardField::new(board.clone(), focus.clone()));
        // A card opens the field on itself, or closes it, through the field alone.
        let card_field_changed = cx.observe(&card_field, |_, _, cx| cx.notify());
        let mut column = Self {
            board,
            focus,
            status,
            shown: None,
            filter_motion: FilterMotion::default(),
            moving: Moving::default(),
            _settle: None,
            cards: Rc::from([]),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            revision: 0,
            marks: ColumnMarks::default(),
            new_task,
            card_field,
            _board_changed: board_changed,
            _card_field_changed: card_field_changed,
            _board_refreshed: board_refreshed,
            _filter_changed: filter_changed,
        };
        column.read_cards(cx);
        column.marks = column.read_marks(cx);
        column
    }

    /// The name of the Status this column shows.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Where the column lies in the row of columns: as wide as a column and as high as the
    /// board. A cached view is laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w(px(COLUMN_WIDTH))
            .h_full()
    }

    /// Follows a change of the board: reads the cards again once its content changed, and draws
    /// again only when the column shows something else. Opening a Task, its Comments loading or
    /// a drag moving to another column leave the other columns as they were drawn.
    fn follow_board(&mut self, cx: &mut Context<Self>) {
        let content_changed = self.board.read(cx).content_revision() != self.revision;
        if content_changed {
            self.read_cards(cx);
        }
        let marks = self.read_marks(cx);
        if content_changed || marks != self.marks {
            self.marks = marks;
            cx.notify();
        }
    }

    /// Reads from the board what the column shows of it besides its cards.
    fn read_marks(&self, cx: &Context<Self>) -> ColumnMarks {
        let board = self.board.read(cx);
        let shows = |task_id: &&str| self.shows_task(board, task_id);
        ColumnMarks {
            drop_target: board.drop_target() == Some(self.status.as_str()),
            drafting: board.draft_status() == Some(self.status.as_str()),
            dragged: board.dragged_task_id().filter(shows).map(str::to_owned),
            selected: board.selected_task_id().filter(shows).map(str::to_owned),
        }
    }

    /// Whether the column shows the Task `task_id`: on a card, or on the card of its parent.
    fn shows_task(&self, board: &Board, task_id: &str) -> bool {
        self.cards.iter().any(|slot| match slot {
            CardSlot::Shown { task_id: id, place } => {
                **id == *task_id
                    || board.task_at(*place, id).is_some_and(|task| {
                        task.subtask_list
                            .iter()
                            .any(|subtask| subtask.task.id == task_id)
                    })
            }
            CardSlot::Leaving(_) => false,
        })
    }

    /// Reads again from the board the Status of the column and the cards the Filter keeps, with
    /// those leaving it. The list measures again only the cards that changed. Returns whether
    /// the column shows other cards, or counts them otherwise. Once cards start to move as the
    /// Filter changes, the column reads its cards again when they have moved.
    fn read_cards(&mut self, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let (changed, started) = self.read_cards_at(now, cx);
        if started {
            self._settle = Some(Self::settle_later(cx));
        }
        changed
    }

    /// Reads the cards as [`Self::read_cards`] does, at `now`, and returns too whether a card
    /// started to move as the Filter changed.
    fn read_cards_at(&mut self, now: Instant, cx: &Context<Self>) -> (bool, bool) {
        let board = self.board.read(cx);
        self.revision = board.content_revision();
        let Some((content, status)) = self.status_in(board) else {
            return (self.shown.take().is_some(), false);
        };
        let filter = board.task_filter(cx);
        let done = status.is_done();
        let keeps = |task: &Task| filter.keeps(task, done);
        let at_status: Vec<&Task> = content
            .tasks
            .iter()
            .filter(|task| task.status == status.name)
            .collect();
        let started = self.follow_filter(&at_status, keeps, now, !cx.reduce_motion());
        let cards = self.card_slots(board, content, status, &at_status, keeps);
        let drafting = board.draft_status() == Some(status.name.as_str());
        let changed = self.take_cards(cards, drafting);
        let recounted = self.recount(status, at_status.len());
        (changed || recounted, started)
    }

    /// The loaded board of `board` and the Status of the column in it; none while the board
    /// loads again, or once it no longer has the Status.
    fn status_in<'a>(&self, board: &'a Board) -> Option<(&'a BoardContent, &'a Status)> {
        let BoardState::Loaded(content) = board.state() else {
            return None;
        };
        let status = content
            .statuses
            .iter()
            .find(|status| status.name == self.status)?;
        Some((content, status))
    }

    /// Follows the Filter over the Tasks `at_status` of the column, which it keeps as `keeps`
    /// says, and returns whether a card started to leave or to come back, or turned back: the
    /// cards on screen it no longer keeps leave, those off screen go at once. No card moves
    /// unless the column `animates`.
    fn follow_filter(
        &mut self,
        at_status: &[&Task],
        keeps: impl Fn(&Task) -> bool,
        now: Instant,
        animates: bool,
    ) -> bool {
        let shown: HashSet<&str> = on_screen(&self.list)
            .filter_map(|index| self.cards.get(index))
            .filter_map(|slot| match slot {
                CardSlot::Shown { task_id, .. } => Some(&**task_id),
                CardSlot::Leaving(_) => None,
            })
            .collect();
        let started = self
            .filter_motion
            .follow(at_status, keeps, &shown, now, animates);
        self.moving = self.filter_motion.moving();
        started
    }

    /// The cards of the column: the Tasks `at_status` the Filter keeps, with those that just
    /// left the board from the column and those the Filter just left out, while they leave.
    fn card_slots(
        &self,
        board: &Board,
        content: &BoardContent,
        status: &Status,
        at_status: &[&Task],
        keeps: impl Fn(&Task) -> bool,
    ) -> Vec<CardSlot> {
        let motion = &self.filter_motion;
        let left_out = at_status
            .iter()
            .copied()
            .filter(|task| motion.is_leaving(&task.id));
        let leaving = board
            .departures()
            .iter()
            .filter(|task| keeps(task))
            .chain(left_out);
        card_slots(content, leaving, status, &keeps)
    }

    /// Takes `cards` as the cards of the column, and returns whether they changed. The list
    /// measures again only the cards that changed; while the field for a new Task is open at the
    /// end of the column (`drafting`), a Task created from it scrolls into view above it.
    fn take_cards(&mut self, cards: Vec<CardSlot>, drafting: bool) -> bool {
        let changed = changed_cards(&self.cards, &cards);
        if let Some((gave_way, came)) = changed.clone() {
            let ended_column = gave_way.end == self.cards.len();
            self.list.splice(gave_way, came);
            if drafting && came > 0 && ended_column {
                self.list.scroll_to_reveal_item(cards.len() - 1);
            }
        }
        self.cards = cards.into();
        changed.is_some()
    }

    /// Counts again the cards shown, out of the `total` Tasks at `status`, and returns whether
    /// the count changed.
    fn recount(&mut self, status: &Status, total: usize) -> bool {
        let kept = self
            .cards
            .iter()
            .filter(|card| matches!(card, CardSlot::Shown { .. }))
            .count();
        let count = TaskCount::new(kept, total);
        let recounted = self.shown.as_ref().is_none_or(|(_, shown)| *shown != count);
        self.shown = Some((status.clone(), count));
        recounted
    }

    /// Reads the cards again once those the Filter just left out have folded away, and draws
    /// again without them.
    fn settle_later(cx: &mut Context<Self>) -> gpui_kit::Task<()> {
        cx.spawn(async move |column, cx| {
            cx.background_executor().timer(LEAVE).await;
            // A column already released has no card left to drop.
            column
                .update(cx, |column, cx| {
                    if column.read_cards(cx) {
                        cx.notify();
                    }
                })
                .ok();
        })
    }
}

/// What a column shows of the board besides its cards: whether a dragged card would drop into it,
/// whether its field for a new Task is open, and which of its cards is dragged or open in the
/// drawer, a Subtask nested in a card included.
#[derive(Default, PartialEq)]
struct ColumnMarks {
    drop_target: bool,
    drafting: bool,
    dragged: Option<String>,
    selected: Option<String>,
}

impl Render for ColumnView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The cards the Filter moves are drawn as they stand at each frame, until they settle.
        if self.moving.is_moving(cx.background_executor().now()) {
            window.request_animation_frame();
        }
        // Empty while the board loads again, or once it no longer has the Status, until the
        // Board view drops the column.
        let column = self.shown.as_ref().map(|(status, count)| {
            let context = CardContext::read(&self.board, &self.focus, cx);
            let cards = ColumnCards {
                slots: self.cards.clone(),
                count: *count,
                moving: self.moving.clone(),
                list: self.list.clone(),
            };
            StatusColumn::new(status, cards, &context, &self.new_task, &self.card_field)
        });
        div().size_full().children(column)
    }
}

#[cfg(test)]
impl ColumnView {
    /// The ids of the Tasks the column shows, in their order, leaving cards left out.
    pub(super) fn kept_cards(&self) -> Vec<String> {
        self.cards
            .iter()
            .filter_map(|slot| match slot {
                CardSlot::Shown { task_id, .. } => Some(task_id.to_string()),
                CardSlot::Leaving(_) => None,
            })
            .collect()
    }

    /// The ids of the Tasks whose cards leave the column, in their order.
    pub(super) fn leaving_cards(&self) -> Vec<String> {
        self.cards
            .iter()
            .filter_map(|slot| match slot {
                CardSlot::Leaving(task) => Some(task.id.clone()),
                CardSlot::Shown { .. } => None,
            })
            .collect()
    }

    /// How the header of the column counts its Tasks.
    pub(super) fn count_label(&self) -> String {
        self.shown
            .as_ref()
            .map(|(_, count)| count.to_string())
            .unwrap_or_default()
    }

    /// The view of the column of the Status "to do" of `board`, drawn alone in a test.
    pub(crate) fn to_do(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        use gpui_kit::AppContext as _;
        let new_task = cx.new(|cx| NewTaskField::new(board.clone(), window, cx));
        Self::new(board, cx.focus_handle(), "to do".to_owned(), new_task, cx)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Task};
    use gpui_kit::{
        Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point,
    };

    use super::*;
    use crate::features::board::card_field::CardEdit;
    use crate::features::board::draw_count::{most_drawn_a_frame, take_draws};
    use crate::features::board::fixtures::{status, status_of_kind, task, with_subtasks};
    use crate::features::board::state::{Notice, answer_comments, loaded_board};
    use crate::features::board::task_detail::ASSIGNEE_MENU_SELECTOR;
    use crate::features::toasts::newest_notice;
    use crate::session::change_filter;

    /// The column of the Status "to do", holding `tasks`, drawn alone in a window.
    fn column_of(tasks: Vec<Task>, cx: &mut TestAppContext) -> (ListState, &mut VisualTestContext) {
        let (column, cx) = column_view_of(tasks, cx);
        let list = column.read_with(cx, |column, _| column.list.clone());
        (list, cx)
    }

    /// The view of the column of [`column_of`].
    fn column_view_of(
        tasks: Vec<Task>,
        cx: &mut TestAppContext,
    ) -> (Entity<ColumnView>, &mut VisualTestContext) {
        // A card opens its assignee menu in a popover of gpui-kit, which reads its theme.
        cx.update(gpui_kit::init);
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks,
            },
        );
        let (column, cx) = cx.add_window_view(|window, cx| ColumnView::to_do(board, window, cx));
        cx.run_until_parked();
        (column, cx)
    }

    /// The tasks `a`, `b`, … at "to do", as many as `count`.
    fn tasks(count: u32) -> Vec<Task> {
        (0..count)
            .map(|place| task(&format!("task-{place}"), "to do", f64::from(place)))
            .collect()
    }

    /// How high the cards `0..count` of the list were measured, one after the other.
    fn cards_height(list: &ListState, count: usize) -> Pixels {
        (0..count)
            .map(|index| {
                list.bounds_for_item(index)
                    .expect("the card is measured")
                    .size
                    .height
            })
            .fold(Pixels::ZERO, |sum, height| sum + height)
    }

    /// The columns of "to do", holding `a`, and of "done", holding `b`, of one board.
    struct TwoColumns {
        board: Entity<Board>,
        /// Held for as long as the test runs: a column dropped no longer follows the board.
        _columns: [Entity<ColumnView>; 2],
        /// How many times each column was told to draw again.
        drawn: [Rc<std::cell::Cell<usize>>; 2],
    }

    fn two_columns(cx: &mut TestAppContext) -> (TwoColumns, &mut VisualTestContext) {
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do"), status("done")],
                tasks: vec![task("a", "to do", 0.), task("b", "done", 1.)],
            },
        );
        let cx = cx.add_empty_window();
        let focus = cx.update(|_, cx| cx.focus_handle());
        let new_task = cx.update(|window, cx| {
            let board = board.clone();
            cx.new(|cx| NewTaskField::new(board, window, cx))
        });
        let columns = ["to do", "done"].map(|status| {
            let (board, focus, new_task) = (board.clone(), focus.clone(), new_task.clone());
            cx.new(|cx| ColumnView::new(board, focus, status.to_owned(), new_task, cx))
        });
        let drawn = columns.each_ref().map(|column| {
            let count = Rc::new(std::cell::Cell::new(0));
            let counted = Rc::clone(&count);
            cx.update(|_, cx| {
                cx.observe(column, move |_, _| counted.set(counted.get() + 1))
                    .detach();
            });
            count
        });
        let columns = TwoColumns {
            board,
            _columns: columns,
            drawn,
        };
        (columns, cx)
    }

    #[test]
    fn opening_a_task_draws_again_its_column_only() {
        let mut cx = TestAppContext::single();
        let (
            TwoColumns {
                board,
                _columns: _held,
                drawn: [to_do, done],
            },
            cx,
        ) = two_columns(&mut cx);

        board.update(cx, |board, cx| board.select_task("a", cx));
        cx.run_until_parked();

        assert_eq!((to_do.get(), done.get()), (1, 0));
    }

    #[test]
    fn the_comments_of_the_open_task_loading_draw_no_column_again() {
        let mut cx = TestAppContext::single();
        let (
            TwoColumns {
                board,
                _columns: _held,
                drawn: [to_do, done],
            },
            cx,
        ) = two_columns(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        cx.run_until_parked();
        let before = (to_do.get(), done.get());

        answer_comments(&board, Vec::new(), cx);
        cx.run_until_parked();

        assert_eq!((to_do.get(), done.get()), before);
    }

    #[test]
    fn a_task_moved_to_another_column_draws_both_columns_again() {
        let mut cx = TestAppContext::single();
        let (
            TwoColumns {
                board,
                _columns: _held,
                drawn: [to_do, done],
            },
            cx,
        ) = two_columns(&mut cx);

        board.update(cx, |board, cx| board.change_status("a", "done", cx));
        cx.run_until_parked();

        assert!(to_do.get() > 0 && done.get() > 0);
    }

    /// Types `search` in the search of the List of `board`, as either view hands it to the Filter.
    fn search_for(search: &str, board: &Entity<Board>, cx: &mut VisualTestContext) {
        let filter = board.read_with(cx, |board, _| board.filter().clone());
        cx.update(|_, cx| change_filter(&filter, cx, |filter| filter.set_search(search)));
        cx.run_until_parked();
    }

    #[test]
    fn a_keystroke_that_keeps_the_same_cards_draws_no_column_again() {
        let mut cx = TestAppContext::single();
        let (
            TwoColumns {
                board,
                _columns: _held,
                drawn: [to_do, done],
            },
            cx,
        ) = two_columns(&mut cx);

        search_for("task", &board, cx);

        assert_eq!((to_do.get(), done.get()), (0, 0));
    }

    #[test]
    fn a_keystroke_that_hides_a_card_draws_again_its_column_only() {
        let mut cx = TestAppContext::single();
        let (
            TwoColumns {
                board,
                _columns: _held,
                drawn: [to_do, done],
            },
            cx,
        ) = two_columns(&mut cx);
        search_for("task", &board, cx);

        search_for("task b", &board, cx);

        assert_eq!(to_do.get(), 1);
        assert_eq!(done.get(), 0);
    }

    /// The height of the window a long column is drawn in.
    const WINDOW_HEIGHT: f32 = 800.;
    /// The cards of the long columns of the tests of what a frame draws.
    const LONG_COLUMN: u32 = 300;
    /// Enough frames for the cards to settle.
    const FRAMES_TO_SETTLE: usize = 30;

    /// The view of a column holding `count` cards, more than a window shows, drawn in a window
    /// [`WINDOW_HEIGHT`] high, with the most cards a frame of it may draw: those on screen, and
    /// those the list measures past its bottom.
    fn long_column(
        count: u32,
        cx: &mut TestAppContext,
    ) -> (Entity<ColumnView>, CardsAFrame, &mut VisualTestContext) {
        let (column, cx) = column_view_of(tasks(count), cx);
        cx.simulate_resize(gpui_kit::size(px(400.), px(WINDOW_HEIGHT)));
        most_drawn_a_frame(1, cx);
        let list = column.read_with(cx, |column, _| column.list.clone());
        let card = list
            .bounds_for_item(0)
            .expect("the first card is measured")
            .size
            .height;
        let cards = CardsAFrame {
            on_screen: (px(WINDOW_HEIGHT) / card) as usize + 1,
            most: (px(WINDOW_HEIGHT + OVERDRAW) / card) as usize + 1,
        };
        take_draws();
        (column, cards, cx)
    }

    /// How many cards a frame of a long column may draw, however many it holds.
    struct CardsAFrame {
        /// Those on screen.
        on_screen: usize,
        /// Those on screen, and those the list measures past its bottom.
        most: usize,
    }

    #[test]
    fn a_frame_of_a_long_column_scrolling_draws_the_cards_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (column, cards, cx) = long_column(LONG_COLUMN, &mut cx);
        let most_a_frame = cards.most;

        let most = (0..10)
            .map(|_| {
                column.update(cx, |column, _| column.list.scroll_by(px(300.)));
                most_drawn_a_frame(1, cx)
            })
            .fold(0, usize::max);

        assert!(
            most <= most_a_frame,
            "{most} cards in a frame, at most {most_a_frame}"
        );
    }

    #[test]
    fn a_frame_of_a_search_leaving_out_most_of_a_long_column_draws_the_cards_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (column, cards, cx) = long_column(LONG_COLUMN, &mut cx);
        let most_a_frame = cards.most;
        let board = column.read_with(cx, |column, _| column.board.clone());

        search_for("task-299", &board, cx);
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(
            most <= most_a_frame,
            "{most} cards in a frame, at most {most_a_frame}"
        );
    }

    #[test]
    fn a_frame_of_a_long_column_coming_back_as_the_search_is_cleared_draws_the_cards_on_screen_alone()
     {
        let mut cx = TestAppContext::single();
        let (column, cards, cx) = long_column(LONG_COLUMN, &mut cx);
        // The frame the column grows past its room still infers its height from its cards,
        // which lays those on screen out once more.
        let most_a_frame = cards.most + cards.on_screen;
        let board = column.read_with(cx, |column, _| column.board.clone());
        search_for("task-299", &board, cx);
        most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        search_for("", &board, cx);
        let most = most_drawn_a_frame(FRAMES_TO_SETTLE, cx);

        assert!(
            most <= most_a_frame,
            "{most} cards in a frame, at most {most_a_frame}"
        );
    }

    #[test]
    fn a_search_folds_away_the_cards_on_screen_alone() {
        let mut cx = TestAppContext::single();
        let (column, cx) = column_view_of(tasks(100), &mut cx);
        cx.simulate_resize(gpui_kit::size(px(400.), px(800.)));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        let (board, list) =
            column.read_with(cx, |column, _| (column.board.clone(), column.list.clone()));
        let bottom = list.viewport_bounds().bottom();
        let on_screen = (0..100)
            .take_while(|&index| {
                list.bounds_for_item(index)
                    .is_some_and(|card| card.top() < bottom)
            })
            .count();

        search_for("task-99", &board, cx);

        let leaving = column.read_with(cx, |column, _| column.leaving_cards().len());
        assert_eq!(leaving, on_screen);
    }

    /// The padding of the list above its first card.
    const TOP: Pixels = px(2.);

    #[test]
    fn a_click_on_a_subtask_card_opens_the_subtask_and_not_its_parent() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let parent = with_subtasks(task("a", "to do", 0.), &[("s", status("to do"))]);
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![parent],
            },
        );
        let column_board = board.clone();
        let (_, cx) = cx.add_window_view(|window, cx| ColumnView::to_do(column_board, window, cx));
        cx.run_until_parked();
        let subtask_card = cx
            .debug_bounds("card-subtask-s")
            .expect("the card of the parent shows its Subtask");

        cx.simulate_click(subtask_card.center(), Modifiers::none());
        cx.run_until_parked();

        let selected = board.read_with(cx, |board, _| board.selected_task_id().map(str::to_owned));
        assert_eq!(selected.as_deref(), Some("s"));
    }

    /// Clicks the avatars of the card of the Task `a`, alone in the column "to do" of its board.
    fn click_the_avatars_of_a_card(
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 0.)],
            },
        );
        let column_board = board.clone();
        let (_, cx) = cx.add_window_view(|window, cx| ColumnView::to_do(column_board, window, cx));
        cx.run_until_parked();
        let avatars = cx
            .debug_bounds("card-assignees-a")
            .expect("the card shows its assignees");

        cx.simulate_click(avatars.center(), Modifiers::none());
        cx.run_until_parked();
        (board, cx)
    }

    #[test]
    fn a_click_on_the_avatars_of_a_card_opens_its_assignee_menu() {
        let mut cx = TestAppContext::single();
        let (_board, cx) = click_the_avatars_of_a_card(&mut cx);

        assert!(cx.debug_bounds(ASSIGNEE_MENU_SELECTOR).is_some());
    }

    #[test]
    fn a_click_on_the_avatars_of_a_card_leaves_its_task_closed() {
        let mut cx = TestAppContext::single();
        let (board, cx) = click_the_avatars_of_a_card(&mut cx);

        let selected = board.read_with(cx, |board, _| board.selected_task_id().map(str::to_owned));
        assert_eq!(selected, None);
    }

    /// The column "to do" of a board whose Task "a" is to do, and can be done at "done", with
    /// the pointer over the card of "a". The board sets gpui-kit up: setting it up twice would
    /// bind each key twice.
    fn point_at_card_a(
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, Entity<ColumnView>, &mut VisualTestContext) {
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![
                    status_of_kind("to do", clickup::StatusKind::Open),
                    status_of_kind("done", clickup::StatusKind::Done),
                ],
                tasks: vec![task("a", "to do", 0.)],
            },
        );
        let column_board = board.clone();
        let (column, cx) =
            cx.add_window_view(|window, cx| ColumnView::to_do(column_board, window, cx));
        cx.run_until_parked();
        let avatars = cx
            .debug_bounds("card-assignees-a")
            .expect("the card shows its assignees");
        cx.simulate_mouse_move(avatars.center(), None, Modifiers::none());
        cx.run_until_parked();
        (board, column, cx)
    }

    /// Clicks the element `selector` names.
    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn selected(board: &Entity<Board>, cx: &mut VisualTestContext) -> Option<String> {
        board.read_with(cx, |board, _| board.selected_task_id().map(str::to_owned))
    }

    /// Runs the window until ClickUp, which nothing answers for in a test, has refused what the
    /// board sent, and returns the notice that tells it.
    fn refusal(cx: &mut VisualTestContext) -> Option<String> {
        for _ in 0..500 {
            cx.run_until_parked();
            let told = cx.update(|_, cx| {
                newest_notice(cx, |notice| {
                    notice.map(|notice| match notice {
                        Notice::MoveRefused { task_name, .. } => format!("move {task_name}"),
                        Notice::ChangeRefused { task_name, .. } => format!("change {task_name}"),
                        Notice::TaskNotCreated { task_name, .. } => format!("create {task_name}"),
                        _ => "other".to_owned(),
                    })
                })
            });
            if told.is_some() {
                return told;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }

    fn card_edit(column: &Entity<ColumnView>, cx: &mut VisualTestContext) -> Option<CardEdit> {
        column.read_with(cx, |column, cx| column.card_field.read(cx).open_on("a"))
    }

    #[test]
    fn a_card_away_from_the_pointer_shows_no_quick_actions() {
        let mut cx = TestAppContext::single();
        let (_, cx) = column_of(vec![task("a", "to do", 0.)], &mut cx);

        assert!(cx.debug_bounds("card-check-a").is_none());
    }

    #[test]
    fn a_card_under_the_pointer_shows_its_quick_actions() {
        let mut cx = TestAppContext::single();
        let (_, _, cx) = point_at_card_a(&mut cx);

        assert!(cx.debug_bounds("card-more-a").is_some());
    }

    #[test]
    fn the_check_of_a_card_marks_its_task_done() {
        let mut cx = TestAppContext::single();
        let (_, _, cx) = point_at_card_a(&mut cx);

        click("card-check-a", cx);

        assert_eq!(refusal(cx).as_deref(), Some("move Task a"));
    }

    #[test]
    fn a_quick_action_leaves_the_task_closed() {
        let mut cx = TestAppContext::single();
        let (board, _, cx) = point_at_card_a(&mut cx);

        click("card-check-a", cx);

        assert_eq!(selected(&board, cx), None);
    }

    #[test]
    fn the_pencil_of_a_card_opens_the_field_in_place_of_its_name() {
        let mut cx = TestAppContext::single();
        let (_, column, cx) = point_at_card_a(&mut cx);

        click("card-rename-a", cx);

        assert_eq!(card_edit(&column, cx), Some(CardEdit::Rename));
    }

    #[test]
    fn enter_in_the_field_of_a_card_renames_its_task() {
        let mut cx = TestAppContext::single();
        let (_, column, cx) = point_at_card_a(&mut cx);
        click("card-rename-a", cx);

        cx.simulate_input("Write the notes");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(card_edit(&column, cx), None);
        assert_eq!(refusal(cx).as_deref(), Some("change Task a"));
    }

    #[test]
    fn typing_in_the_field_of_a_card_keeps_it_open() {
        let mut cx = TestAppContext::single();
        let (_, column, cx) = point_at_card_a(&mut cx);
        click("card-rename-a", cx);

        cx.simulate_keystrokes("x");
        cx.run_until_parked();
        cx.simulate_keystrokes("y");
        cx.run_until_parked();

        assert_eq!(card_edit(&column, cx), Some(CardEdit::Rename));
    }

    #[test]
    fn enter_in_the_subtask_field_of_a_card_adds_a_subtask_and_stays_open() {
        let mut cx = TestAppContext::single();
        let (_, column, cx) = point_at_card_a(&mut cx);
        click("card-subtask-a", cx);

        cx.simulate_input("Write the notes");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(card_edit(&column, cx), Some(CardEdit::Subtask));
        assert_eq!(refusal(cx).as_deref(), Some("create Write the notes"));
    }

    #[test]
    fn a_short_column_is_as_high_as_its_cards() {
        let mut cx = TestAppContext::single();
        let (list, _cx) = column_of(tasks(2), &mut cx);

        assert_eq!(
            list.viewport_bounds().size.height,
            TOP + cards_height(&list, 2)
        );
    }

    #[test]
    fn a_card_whose_name_wraps_keeps_all_its_height_in_the_column() {
        let mut cx = TestAppContext::single();
        let mut long = task("long", "to do", 1.);
        long.name = "A Task whose name is long enough to wrap over several lines of its card, \
            as a name written as a sentence would"
            .to_owned();
        let (list, _cx) = column_of(vec![task("short", "to do", 0.), long], &mut cx);

        let heights = [0, 1].map(|index| list.bounds_for_item(index).map(|b| b.size.height));
        assert!(heights[1] > heights[0], "the long name wraps: {heights:?}");
        assert_eq!(
            list.viewport_bounds().size.height,
            TOP + cards_height(&list, 2)
        );
    }

    #[test]
    fn a_long_column_stops_at_the_bottom_of_the_window_and_scrolls() {
        let mut cx = TestAppContext::single();
        let (list, cx) = column_of(tasks(200), &mut cx);
        let viewport = list.viewport_bounds();

        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), -viewport.size.height)),
            ..Default::default()
        });
        cx.run_until_parked();

        assert!(viewport.size.height < px(200. * 40.));
        assert!(list.logical_scroll_top().item_ix > 0);
    }
}
