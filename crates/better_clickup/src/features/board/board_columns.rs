//! The row of Status columns of the Board view, a view of its own. It is not cached: gpui draws
//! again every cached view inside a cached view it draws again, so a cached row would draw all its
//! columns on the frame of one. Light itself, it draws again with the Board view and reuses each
//! column, cached apart.
//!
//! The scrollbar runs along the bottom of the row, under the dock, as long as the columns are
//! wider than the board.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};

use super::column_view::ColumnView;
use super::dock::DOCK_CLEARANCE;
use super::new_task_field::NewTaskField;
use super::state::{Board, BoardState, Refreshed};
use crate::components::horizontal_scrollbar;
use crate::theme::metrics::SHELL_GAP;

/// Names the row of columns to the tests that measure where it lies.
pub(super) const COLUMNS_SELECTOR: &str = "board-columns";

pub struct BoardColumns {
    board: Entity<Board>,
    /// Handed to each column, through which the Board view takes the keyboard focus.
    focus: FocusHandle,
    /// The field for a new Task, which each column shows while it is open at its Status.
    new_task: Entity<NewTaskField>,
    /// One view per Status of the loaded board, in its order.
    columns: Vec<Entity<ColumnView>>,
    /// How far the row is scrolled sideways, which its scrollbar follows and drags.
    scroll: ScrollHandle,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
}

impl BoardColumns {
    pub fn new(
        board: Entity<Board>,
        focus: FocusHandle,
        new_task: Entity<NewTaskField>,
        cx: &mut Context<Self>,
    ) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |row, _, cx| row.sync_columns(cx));
        let board_refreshed = cx.subscribe(&board, |row, _, refreshed: &Refreshed, cx| {
            if refreshed.columns {
                row.sync_columns(cx);
            }
        });
        let mut row = Self {
            board,
            focus,
            new_task,
            columns: Vec::new(),
            scroll: ScrollHandle::new(),
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        };
        row.sync_columns(cx);
        row
    }

    /// Keeps one column view per Status of the loaded board, in its order, and draws the row
    /// again once they changed. A Status the board still has keeps its view; the columns stay
    /// as they are while the board loads again.
    fn sync_columns(&mut self, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.board.read(cx).state() else {
            return;
        };
        let shown = self.columns.iter().map(|column| column.read(cx).status());
        if content
            .statuses
            .iter()
            .map(|status| &*status.name)
            .eq(shown)
        {
            return;
        }
        let statuses: Vec<String> = content
            .statuses
            .iter()
            .map(|status| status.name.clone())
            .collect();
        let mut previous = std::mem::take(&mut self.columns);
        for status in statuses {
            let kept = previous
                .iter()
                .position(|column| column.read(cx).status() == status);
            let column = match kept {
                Some(index) => previous.swap_remove(index),
                None => self.new_column(status, cx),
            };
            self.columns.push(column);
        }
        cx.notify();
    }

    fn new_column(&self, status: String, cx: &mut Context<Self>) -> Entity<ColumnView> {
        let (board, focus, new_task) = (
            self.board.clone(),
            self.focus.clone(),
            self.new_task.clone(),
        );
        cx.new(|cx| ColumnView::new(board, focus, status, new_task, cx))
    }

    /// One column per Status, side by side, scrolling sideways; each column scrolls its own
    /// cards.
    fn row(&self) -> impl IntoElement {
        h_flex()
            .id(COLUMNS_SELECTOR)
            .debug_selector(|| COLUMNS_SELECTOR.to_owned())
            .size_full()
            .items_start()
            .gap(px(SHELL_GAP))
            .pb(px(DOCK_CLEARANCE))
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            // A wheel turned over a column scrolls that column only; the row scrolls sideways
            // under a horizontal wheel, a trackpad, Shift or its scrollbar.
            .restrict_scroll_to_axis()
            .children(
                self.columns
                    .iter()
                    .map(|column| column.clone().cached(ColumnView::layout())),
            )
    }
}

#[cfg(test)]
impl BoardColumns {
    /// The view of each column, in the order of the row.
    pub(super) fn columns(&self) -> &[Entity<ColumnView>] {
        &self.columns
    }
}

impl Render for BoardColumns {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The whole width, and the height left under the List header.
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.row())
            .child(horizontal_scrollbar(&self.scroll))
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{
        Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, size,
    };

    use super::*;
    use crate::features::board::fixtures::status;
    use crate::features::board::state::loaded_board;

    /// The window the row is drawn in, narrower than eight columns side by side.
    const WINDOW: (f32, f32) = (1200., 900.);

    /// The row of a board with `count` Statuses, drawn alone in a window of [`WINDOW`].
    fn row_of(count: usize, cx: &mut TestAppContext) -> (ScrollHandle, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let statuses = (0..count).map(|place| status(&format!("status {place}")));
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: statuses.collect(),
                tasks: Vec::new(),
            },
        );
        let (row, cx) = cx.add_window_view(|window, cx| {
            let new_task = cx.new(|cx| NewTaskField::new(board.clone(), window, cx));
            BoardColumns::new(board, cx.focus_handle(), new_task, cx)
        });
        cx.simulate_resize(size(px(WINDOW.0), px(WINDOW.1)));
        draw(cx);
        let scroll = row.read_with(cx, |row, _| row.scroll.clone());
        (scroll, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// A point on the strip of the scrollbar, along the bottom of the window, `x` from its left.
    fn on_scrollbar(x: f32) -> Point<Pixels> {
        point(px(x), px(WINDOW.1 - 4.))
    }

    /// Drags the pointer along the bottom of the window from `from` to `to` pixels from its
    /// left.
    fn drag_along_bottom(from: f32, to: f32, cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(on_scrollbar(from), None, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_down(on_scrollbar(from), MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.simulate_mouse_move(
            on_scrollbar(to),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_up(on_scrollbar(to), MouseButton::Left, Modifiers::default());
        draw(cx);
    }

    #[test]
    fn dragging_the_scrollbar_scrolls_the_columns_sideways() {
        let mut cx = TestAppContext::single();
        let (scroll, cx) = row_of(8, &mut cx);

        drag_along_bottom(40., 340., cx);

        assert!(
            scroll.offset().x < px(0.),
            "scrolled to {:?}",
            scroll.offset()
        );
    }

    #[test]
    fn the_columns_scroll_no_further_than_the_last_one() {
        let mut cx = TestAppContext::single();
        let (scroll, cx) = row_of(8, &mut cx);

        drag_along_bottom(40., WINDOW.0 * 2., cx);

        assert_eq!(scroll.offset().x, -scroll.max_offset().x);
    }
}
