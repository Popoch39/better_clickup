//! The Board view of the open List: its header, one column per Status, and the dock floating
//! over them.

use std::sync::Arc;
use std::time::Duration;

use clickup::{BoardContent, Client};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Render, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window, px,
};

use super::column::StatusColumn;
use super::columns::tasks_by_status;
use super::dock::Dock;
use super::drag::DragContext;
use super::failure::BoardFailure;
use super::list_header::ListHeader;
use super::move_failure::MoveFailureToast;
use super::skeleton::BoardSkeleton;
use super::state::{Board, BoardState};
use crate::format::board_failure_message;
use crate::session::SelectedList;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::{fade_in, rise_in};

/// How often the view renders again so that "Updated … ago" stays true. Its smallest unit is the
/// minute.
const CLOCK_TICK: Duration = Duration::from_secs(15);
/// The space kept under the columns, so that the dock floats over nothing but the window.
const DOCK_CLEARANCE: f32 = 92.;
/// The key context of the Board view, where its key bindings apply.
const KEY_CONTEXT: &str = "BoardView";

gpui_kit::actions!(board, [Cancel]);

/// Binds the keys of the Board view. Called once, at startup.
pub fn bind_board_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(KEY_CONTEXT))]);
}

pub struct BoardView {
    selected: SelectedList,
    board: Entity<Board>,
    /// Focused as a card starts to drag, so that Escape reaches the view.
    focus_handle: FocusHandle,
    _board_changed: Subscription,
    /// Renders the view again now and then while it is shown; dropped with it.
    _clock: Task<()>,
}

impl BoardView {
    /// The Board view of `selected`, whose board starts loading at once.
    pub fn new(selected: SelectedList, client: Arc<Client>, cx: &mut Context<Self>) -> Self {
        let list_id = selected.list.id.clone();
        let board = cx.new(|cx| Board::new(list_id, client, cx));
        let board_changed = cx.observe(&board, |_, _, cx| cx.notify());
        Self {
            selected,
            board,
            focus_handle: cx.focus_handle(),
            _board_changed: board_changed,
            _clock: Self::tick(cx),
        }
    }

    /// The List this view shows.
    pub fn list_id(&self) -> &str {
        &self.selected.list.id
    }

    /// Escape cancels a drag in progress; the card goes back to its place.
    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if cx.stop_active_drag(window) {
            self.board.update(cx, |board, cx| board.cancel_drag(cx));
        }
    }

    fn tick(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                if view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
    }

    /// The board as it stands. Each state fades in over the last; the columns rise in, as a
    /// view of the design appears.
    fn body(&self, cx: &Context<Self>) -> AnyElement {
        match self.board.read(cx).state() {
            BoardState::Loading => fade_in(
                v_flex().flex_1().min_h_0().child(BoardSkeleton),
                "board-loading",
            )
            .into_any_element(),
            BoardState::Failed(error) => {
                let failure = BoardFailure::new(&self.board, board_failure_message(error));
                fade_in(v_flex().flex_1().min_h_0().child(failure), "board-failed")
                    .into_any_element()
            }
            BoardState::Loaded(content) => {
                let drag = DragContext::read(&self.board, &self.focus_handle, cx);
                rise_in(columns(content, &drag), "board-loaded").into_any_element()
            }
        }
    }
}

impl Render for BoardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::cancel))
            .relative()
            .size_full()
            .gap(px(SHELL_GAP))
            .child(ListHeader::new(&self.selected, &self.board))
            .child(self.body(cx))
            .child(Dock)
            .child(MoveFailureToast::new(&self.board))
    }
}

/// One column per Status, side by side. The row scrolls sideways; each column scrolls its own
/// cards.
fn columns(content: &BoardContent, drag: &DragContext) -> Stateful<Div> {
    h_flex()
        .id("board-columns")
        .flex_1()
        .min_h_0()
        .items_start()
        .gap(px(SHELL_GAP))
        .pb(px(DOCK_CLEARANCE))
        .overflow_x_scroll()
        // A wheel turned over a column scrolls that column only; the row scrolls sideways
        // under a horizontal wheel, a trackpad or Shift.
        .restrict_scroll_to_axis()
        .children(
            tasks_by_status(content)
                .iter()
                .map(|column| StatusColumn::new(column.status, &column.tasks, drag)),
        )
}
