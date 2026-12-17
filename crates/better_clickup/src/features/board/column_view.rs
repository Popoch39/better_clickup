//! The view of one Status column. Each column is a view of its own, cached by the Board view:
//! what changes inside it, such as a card easing under the pointer or its cards scrolling,
//! draws that column again and none of the others.
//!
//! It keeps its cards from one change of the board to the next, in a list that renders only the
//! cards on screen: a frame of the column costs the cards in view, however long it is.

use std::rc::Rc;

use clickup::Status;
use gpui_kit::{
    Context, Entity, FocusHandle, IntoElement, ListAlignment, ListState, ParentElement as _,
    Render, StyleRefinement, Styled as _, Subscription, Window, div, px,
};

use super::card_context::CardContext;
use super::column::{ColumnCards, StatusColumn};
use super::columns::{CardSlot, card_slots, changed_cards};
use super::new_task_field::NewTaskField;
use super::state::{Board, BoardState, Refreshed};
use crate::theme::metrics::COLUMN_WIDTH;

/// How far past the bottom of the column cards are measured ahead of being scrolled into view,
/// and how high the first frame of a column measures before it knows its own height.
const OVERDRAW: f32 = 1000.;

pub struct ColumnView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a card is opened or dragged.
    focus: FocusHandle,
    /// The name of the Status this column shows.
    status: String,
    /// The Status of the loaded board, with how many Tasks are at it; none while the board
    /// loads again, or once it no longer has the Status.
    shown: Option<(Status, usize)>,
    /// The cards of the column, as of the last change of the board. Kept while the board loads
    /// again, so that the column comes back with its scroll.
    cards: Rc<[CardSlot]>,
    /// The scroll of the cards and the height of each, measured as it shows.
    list: ListState,
    /// The field for a new Task, shown at the end of the column while it is open at its Status.
    new_task: Entity<NewTaskField>,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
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
        let board_changed = cx.observe(&board, |column, _, cx| {
            column.read_cards(cx);
            cx.notify();
        });
        // A Remote change draws again only the columns it touched.
        let board_refreshed =
            cx.subscribe(&board, |column: &mut Self, _, refreshed: &Refreshed, cx| {
                if refreshed.statuses.contains(&column.status) {
                    column.read_cards(cx);
                    cx.notify();
                }
            });
        let mut column = Self {
            board,
            focus,
            status,
            shown: None,
            cards: Rc::from([]),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            new_task,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        };
        column.read_cards(cx);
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

    /// Reads again from the board the Status of the column and its cards, with those leaving
    /// it. The list measures again only the cards that changed.
    fn read_cards(&mut self, cx: &Context<Self>) {
        let board = self.board.read(cx);
        let BoardState::Loaded(content) = board.state() else {
            self.shown = None;
            return;
        };
        let Some(status) = content
            .statuses
            .iter()
            .find(|status| status.name == self.status)
        else {
            self.shown = None;
            return;
        };
        let cards = card_slots(content, board.departures(), status);
        if let Some((gave_way, came)) = changed_cards(&self.cards, &cards) {
            let ended_column = gave_way.end == self.cards.len();
            self.list.splice(gave_way, came);
            // A Task created from the field at the end of the column scrolls into view above it.
            let drafting = board.draft_status() == Some(status.name.as_str());
            if drafting && came > 0 && ended_column {
                self.list.scroll_to_reveal_item(cards.len() - 1);
            }
        }
        let count = cards
            .iter()
            .filter(|card| matches!(card, CardSlot::Shown { .. }))
            .count();
        self.shown = Some((status.clone(), count));
        self.cards = cards.into();
    }
}

impl Render for ColumnView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Empty while the board loads again, or once it no longer has the Status, until the
        // Board view drops the column.
        let column = self.shown.as_ref().map(|(status, count)| {
            let context = CardContext::read(&self.board, &self.focus, cx);
            let cards = ColumnCards {
                slots: self.cards.clone(),
                count: *count,
                list: self.list.clone(),
            };
            StatusColumn::new(status, cards, &context, &self.new_task)
        });
        div().size_full().children(column)
    }
}

#[cfg(test)]
impl ColumnView {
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
    use crate::features::board::fixtures::{status, task, with_subtasks};
    use crate::features::board::state::loaded_board;

    /// The column of the Status "to do", holding `tasks`, drawn alone in a window.
    fn column_of(tasks: Vec<Task>, cx: &mut TestAppContext) -> (ListState, &mut VisualTestContext) {
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks,
            },
        );
        let (column, cx) = cx.add_window_view(|window, cx| ColumnView::to_do(board, window, cx));
        cx.run_until_parked();
        let list = column.read_with(cx, |column, _| column.list.clone());
        (list, cx)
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

    /// The padding of the list above its first card.
    const TOP: Pixels = px(2.);

    #[test]
    fn a_click_on_a_subtask_card_opens_the_subtask_and_not_its_parent() {
        let mut cx = TestAppContext::single();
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
