//! The Board view of the open List: its header, one column per Status, the dock floating over
//! them, and the drawer of the selected Task. It holds the sheet of the selected Task too, which
//! the shell lays over the whole window.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use clickup::{AuthorizedUser, Client};
use gpui_kit::base::transition;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Task, Window, px,
};

use super::column_view::ColumnView;
use super::dock::Dock;
use super::drawer::TaskDrawer;
use super::failure::BoardFailure;
use super::list_header::ListHeader;
use super::list_summary::ListSummary;
use super::notice_toast::NoticeToast;
use super::sheet::TaskSheet;
use super::skeleton::BoardSkeleton;
use super::state::{Board, BoardState, Refreshed, SessionRefused, TaskGone, TaskOpened};
use crate::format::board_failure_message;
use crate::preferences::{Preferences, TaskOpening};
use crate::services::ChangeNoticeStream;
use crate::session::{SelectedList, Session};
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::{self, SLOW, fade_in};

/// How often the view renders again so that "Updated … ago" stays true. Its smallest unit is the
/// minute.
const CLOCK_TICK: Duration = Duration::from_secs(15);
/// The space kept under the columns, so that the dock floats over nothing but the window.
const DOCK_CLEARANCE: f32 = 92.;
/// How far the dock slides left while the drawer is open: about half the drawer, so that it
/// stays centred in the board left uncovered.
const DOCK_SHIFT_BESIDE_DRAWER: f32 = -200.;
/// The key context of the Board view, where its key bindings apply.
const KEY_CONTEXT: &str = "BoardView";
/// Names the row of columns to the tests that measure where it lies.
const COLUMNS_SELECTOR: &str = "board-columns";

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
    /// One view per Status of the loaded board, in its order.
    columns: Vec<Entity<ColumnView>>,
    /// What the header says about the whole List, worked out as the board changes: the view
    /// draws again on every frame of a column or of the drawer, which hold no new Tasks.
    summary: Option<Rc<ListSummary>>,
    drawer: Entity<TaskDrawer>,
    /// The sheet of the selected Task, which the shell lays over the whole window.
    sheet: Entity<TaskSheet>,
    /// Where a Task opens, which the dock follows: it slides aside from the drawer only.
    preferences: Entity<Preferences>,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
    /// Ends the Session when the Gateway refused a request of the board.
    _session_refused: Subscription,
    /// Tells the board whether the window has the focus, which its Refresh follows.
    _window_activation: Subscription,
    /// Tells whoever opened the view which Task its drawer opens on.
    _task_opened: Subscription,
    _task_gone: Subscription,
    _preferences_changed: Subscription,
    /// Renders the view again now and then while it is shown; dropped with it.
    _clock: Task<()>,
}

impl BoardView {
    /// The Board view of `selected`, whose board starts loading at once with the `client` of
    /// `session`, and refreshes on the `change_notices` of its Workspace, or while `window` has
    /// the focus when they are down.
    pub fn new(
        selected: SelectedList,
        client: Arc<Client>,
        authorized_user: AuthorizedUser,
        session: &Entity<Session>,
        change_notices: &Entity<ChangeNoticeStream>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = selected.list.clone();
        let focused = window.is_window_active();
        let board =
            cx.new(|cx| Board::new(list, client, authorized_user, focused, change_notices, cx));
        let board_changed = cx.observe(&board, |view, _, cx| {
            view.sync_columns(cx);
            view.summarize(cx);
            cx.notify();
        });
        let board_refreshed = cx.subscribe_in(&board, window, Self::take_in_refreshed);
        let session = session.downgrade();
        let session_refused = cx.subscribe(&board, move |_, _, _: &SessionRefused, cx| {
            // A Session already released has nothing left to end.
            session
                .update(cx, |session, cx| session.end_refused(cx))
                .ok();
        });
        let window_activation = cx.observe_window_activation(window, |view, window, cx| {
            let focused = window.is_window_active();
            view.board
                .update(cx, |board, cx| board.set_focused(focused, cx));
        });
        let task_opened = cx.subscribe(&board, |_, _, event: &TaskOpened, cx| {
            cx.emit(event.clone());
        });
        // Told on to what keeps the Tasks to find, which drops that Task.
        let task_gone = cx.subscribe(&board, |_, _, gone: &TaskGone, cx| {
            cx.emit(TaskGone {
                task_id: gone.task_id.clone(),
            });
        });
        let drawer = cx.new(|cx| TaskDrawer::new(board.clone(), window, cx));
        let sheet = cx.new(|cx| TaskSheet::new(board.clone(), window, cx));
        let preferences = Preferences::global(cx);
        // A cached view draws again only once it is notified: reading the Preferences is not
        // enough.
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let mut view = Self {
            selected,
            board,
            focus_handle: cx.focus_handle(),
            columns: Vec::new(),
            summary: None,
            drawer,
            sheet,
            preferences,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
            _session_refused: session_refused,
            _window_activation: window_activation,
            _task_opened: task_opened,
            _task_gone: task_gone,
            _preferences_changed: preferences_changed,
            _clock: Self::tick(cx),
        };
        view.summarize(cx);
        view
    }

    /// Where the view lies in the main area: all of it. Cached by the shell, so that a frame of
    /// the navigation or of the Command palette reuses the board as it was drawn; it is laid
    /// out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().size_full()
    }

    /// Works out again what the header says about the whole List, from the board as it stands.
    fn summarize(&mut self, cx: &Context<Self>) {
        self.summary = match self.board.read(cx).state() {
            BoardState::Loaded(content) => Some(Rc::new(ListSummary::of(content))),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
    }

    /// Follows a Remote change the Refresh applied: the columns and the drawer it touched draw
    /// again on their own; the view draws again only when it shows something else, and cancels
    /// the drag of a Task that changed Status or left.
    fn take_in_refreshed(
        &mut self,
        _: &Entity<Board>,
        refreshed: &Refreshed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if refreshed.drag_cancelled {
            cx.stop_active_drag(window);
        }
        if refreshed.columns {
            self.sync_columns(cx);
        }
        if refreshed.header || refreshed.columns {
            self.summarize(cx);
            cx.notify();
        }
    }

    /// The List this view shows.
    pub fn list_id(&self) -> &str {
        &self.selected.list.id
    }

    /// The sheet of the selected Task, for the shell to lay over the whole window.
    pub fn task_sheet(&self) -> &Entity<TaskSheet> {
        &self.sheet
    }

    /// Opens the drawer on the Task `task_id` as soon as the board can show it, as a click on
    /// its card does: the view takes the keyboard focus, so that Escape closes the drawer.
    pub fn open_task(&mut self, task_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.board
            .update(cx, |board, cx| board.open_task(task_id, cx));
    }

    /// Keeps one column view per Status of the loaded board, in its order. A Status the board
    /// still has keeps its view; the columns stay as they are while the board loads again.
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
    }

    fn new_column(&self, status: String, cx: &mut Context<Self>) -> Entity<ColumnView> {
        let (board, focus) = (self.board.clone(), self.focus_handle.clone());
        cx.new(|cx| ColumnView::new(board, focus, status, cx))
    }

    /// Escape cancels a drag in progress, and the card goes back to its place; otherwise it
    /// closes the drawer.
    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if cx.stop_active_drag(window) {
            self.board.update(cx, |board, cx| board.cancel_drag(cx));
        } else {
            self.board.update(cx, |board, cx| board.close_task(cx));
        }
    }

    /// How far the dock, and the message floating over it, are slid aside from the drawer. The
    /// sheet covers the dock whole, so the dock stays where it is.
    fn dock_shift(&self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let in_drawer = self.preferences.read(cx).task_opening() == TaskOpening::Drawer;
        let drawer_open = in_drawer && self.board.read(cx).selected_task_id().is_some();
        let target = if drawer_open {
            DOCK_SHIFT_BESIDE_DRAWER
        } else {
            0.
        };
        transition("dock-shift", target, motion::eased(SLOW), window, cx)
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

    /// The board as it stands. Each state fades in over the last, in place: the skeleton stood
    /// where the columns go, so they appear where they stay rather than rising into place.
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
            BoardState::Loaded(_) => {
                fade_in(columns(&self.columns), "board-loaded").into_any_element()
            }
        }
    }
}

impl EventEmitter<TaskOpened> for BoardView {}

impl EventEmitter<TaskGone> for BoardView {}

impl Render for BoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dock_shift = self.dock_shift(window, cx);
        v_flex()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::cancel))
            .relative()
            .size_full()
            .gap(px(SHELL_GAP))
            .child(ListHeader::new(
                &self.selected,
                &self.board,
                self.summary.clone(),
            ))
            .child(self.body(cx))
            .child(Dock::new(dock_shift))
            .child(NoticeToast::new(&self.board).shift(dock_shift))
            // Cached, as the columns are: a frame of the drawer sliding, or of a card easing
            // under the pointer, draws that view again and reuses the others.
            .child(self.drawer.clone().cached(TaskDrawer::layout()))
    }
}

/// One column per Status, side by side. The row scrolls sideways; each column scrolls its own
/// cards.
fn columns(columns: &[Entity<ColumnView>]) -> Stateful<Div> {
    h_flex()
        .id("board-columns")
        .debug_selector(|| COLUMNS_SELECTOR.to_owned())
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
            columns
                .iter()
                .map(|column| column.clone().cached(ColumnView::layout())),
        )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::{BoardContent, List};
    use gpui_kit::{Bounds, Pixels, TestAppContext, VisualTestContext, size};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::show_loaded;
    use crate::services::RuntimeBridge;

    /// How long a frame lasts on a screen at 60 Hz.
    const FRAME: Duration = Duration::from_millis(16);
    /// Enough frames for whatever comes in to settle.
    const FRAMES_TO_SETTLE: usize = 30;
    /// A Gateway URL nothing answers at: the board stays loading until the test loads it.
    const SILENT_GATEWAY_URL: &str = "http://127.0.0.1:9";

    /// The Board view of a List whose board is loading, in a window of a usual size.
    fn board_window(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
            Preferences::install(cx);
        });
        let client = Client::with_session_token("session-token", SILENT_GATEWAY_URL)
            .expect("the client builds");
        let session = cx.new(|_| Session::new(SILENT_GATEWAY_URL.to_owned()));
        let change_notices = cx.new(|_| ChangeNoticeStream::default());
        let selected = SelectedList {
            list: List {
                id: "900".to_owned(),
                name: "Sprint".to_owned(),
            },
            space_name: "Product".to_owned(),
            folder_name: None,
        };
        let (view, cx) = cx.add_window_view(|window, cx| {
            BoardView::new(
                selected,
                Arc::new(client),
                crate::features::board::fixtures::user("183", "Maya Chen"),
                &session,
                &change_notices,
                window,
                cx,
            )
        });
        cx.simulate_resize(size(px(1200.), px(900.)));
        let board = view.read_with(cx, |view, _| view.board.clone());
        (board, cx)
    }

    /// Draws the next `frames` frames.
    fn advance(frames: usize, cx: &mut VisualTestContext) {
        for _ in 0..frames {
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
    }

    /// Where the row of columns lies in the window.
    fn columns_row(cx: &mut VisualTestContext) -> Bounds<Pixels> {
        cx.debug_bounds(COLUMNS_SELECTOR)
            .expect("the loaded board draws its columns")
    }

    #[test]
    fn the_columns_appear_where_they_stay_once_the_board_loads() {
        let mut cx = TestAppContext::single();
        let (board, cx) = board_window(&mut cx);
        advance(FRAMES_TO_SETTLE, cx);
        let content = BoardContent {
            statuses: vec![status("to do"), status("done")],
            tasks: vec![task("a", "to do", 0.), task("b", "done", 1.)],
        };

        show_loaded(&board, content, cx);
        advance(1, cx);
        let appearing = columns_row(cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert_eq!(appearing, columns_row(cx));
    }
}
