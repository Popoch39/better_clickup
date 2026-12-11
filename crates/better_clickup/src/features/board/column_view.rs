//! The view of one Status column. Each column is a view of its own, cached by the Board view:
//! what changes inside it, such as a card easing under the pointer or its cards scrolling,
//! draws that column again and none of the others.

use gpui_kit::{
    Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render, StyleRefinement,
    Styled as _, Subscription, Window, div, px,
};

use super::card_context::CardContext;
use super::column::StatusColumn;
use super::columns::cards_at;
use super::state::{Board, BoardState, Refreshed};
use crate::theme::metrics::COLUMN_WIDTH;

pub struct ColumnView {
    board: Entity<Board>,
    /// The Board view takes the keyboard focus through it, as a card is opened or dragged.
    focus: FocusHandle,
    /// The name of the Status this column shows.
    status: String,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
}

impl ColumnView {
    pub fn new(
        board: Entity<Board>,
        focus: FocusHandle,
        status: String,
        cx: &mut Context<Self>,
    ) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |_, _, cx| cx.notify());
        // A Remote change draws again only the columns it touched.
        let board_refreshed =
            cx.subscribe(&board, |column: &mut Self, _, refreshed: &Refreshed, cx| {
                if refreshed.statuses.contains(&column.status) {
                    cx.notify();
                }
            });
        Self {
            board,
            focus,
            status,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        }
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

    /// The Status of the loaded board this column shows, with its Tasks and those leaving it.
    fn column(&self, cx: &Context<Self>) -> Option<StatusColumn> {
        let board = self.board.read(cx);
        let BoardState::Loaded(content) = board.state() else {
            return None;
        };
        let status = content
            .statuses
            .iter()
            .find(|status| status.name == self.status)?;
        let context = CardContext::read(&self.board, &self.focus, cx);
        Some(StatusColumn::new(
            status,
            &cards_at(content, board.departures(), status),
            &context,
        ))
    }
}

impl Render for ColumnView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Empty while the board loads again, or once it no longer has the Status, until the
        // Board view drops the column.
        div().size_full().children(self.column(cx))
    }
}
