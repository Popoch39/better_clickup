//! The view of the open List: in the Board view, its header and one column per Status; in the
//! List view, its rows in one panel. The dock floats over either and switches between them, and
//! gives way to the bulk bar while Tasks are checked in the List view; the drawer of the selected
//! Task slides over them. As the dock switches, the layout left slides away and fades while the
//! other slides in from the side of its entry in the dock. It holds the sheet of the selected Task
//! too, which the shell lays over the whole window.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use clickup::{AuthorizedUser, Client};
use gpui_kit::base::transition;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Styled as _,
    Subscription, Task, Window, px,
};

use super::board_columns::BoardColumns;
use super::bulk_bar::BulkBar;
use super::dock::Dock;
use super::drawer::TaskDrawer;
use super::due_date::today;
use super::failure::BoardFailure;
use super::filter::TaskFilter;
use super::filter_empty::FilterEmpty;
use super::filter_search::{self, EscapeSearch, FilterSearch};
use super::filter_toolbar::FilterToolbar;
use super::list_header::{ListHeader, TOOLBAR_IDS};
use super::list_summary::ListSummary;
use super::list_view::ListView;
use super::new_task_field::NewTaskField;
use super::new_task_sheet::NewTaskSheet;
use super::notice_toast::NoticeToast;
use super::sheet::TaskSheet;
use super::skeleton::BoardSkeleton;
use super::state::{Board, BoardState, Refreshed, SessionRefused, TaskGone, TaskOpened};
use crate::format::board_failure_message;
use crate::preferences::{ListLayout, Preferences, TaskOpening};
use crate::session::{SelectedList, Session};
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::{
    self, LEAVE, SLIDE, SLOW, SWITCH_SHIFT, fade_in, switch_in, switch_out, veil_out,
};

/// How often the view renders again so that "Updated … ago" stays true. Its smallest unit is the
/// minute.
const CLOCK_TICK: Duration = Duration::from_secs(15);
/// How far the dock slides left while the drawer is open: about half the drawer, so that it
/// stays centred in the board left uncovered.
const DOCK_SHIFT_BESIDE_DRAWER: f32 = -200.;
/// The key context of the Board view, where its key bindings apply.
const KEY_CONTEXT: &str = "BoardView";
/// Names the "Clear filter" button of the Board view, which shows once the Filter keeps no Task.
pub(super) const CLEAR_FILTER_SELECTOR: &str = "board-clear-filter";

/// Where a key of one character acts, N or `/`: anywhere in the Board view but in a field, where
/// it is typed.
const OUTSIDE_FIELD_KEY_CONTEXT: &str = "BoardView && !Input";

gpui_kit::actions!(board, [Cancel, NewTask, FocusSearch]);

/// Binds the keys of the Board view. Called once, at startup.
pub fn bind_board_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(KEY_CONTEXT)),
        KeyBinding::new("n", NewTask, Some(OUTSIDE_FIELD_KEY_CONTEXT)),
        KeyBinding::new("/", FocusSearch, Some(OUTSIDE_FIELD_KEY_CONTEXT)),
        // Deeper than the view: Escape in the search empties it rather than closing the Task.
        KeyBinding::new("escape", EscapeSearch, Some(filter_search::KEY_CONTEXT)),
        // Anywhere in the view, a field included: a field leaves the key to its ancestors unless
        // it searches its own text, which no field of the view does.
        KeyBinding::new(search_keystroke(cx), FocusSearch, Some(KEY_CONTEXT)),
    ]);
}

/// Ctrl+F, or ⌘F on macOS, where a field takes Ctrl+F to move the caret. Spelled out per
/// platform: `KeyBinding::new` cannot read `secondary-f`.
fn search_keystroke(cx: &App) -> &'static str {
    if cx.platform_info().is_mac() {
        "cmd-f"
    } else {
        "ctrl-f"
    }
}

pub struct BoardView {
    selected: SelectedList,
    board: Entity<Board>,
    /// Focused as a card starts to drag, so that Escape reaches the view.
    focus_handle: FocusHandle,
    /// The row of Status columns of the loaded board, a view apart: it scrolls sideways.
    columns: Entity<BoardColumns>,
    /// What the header says about the whole List, worked out as the board changes: the view
    /// draws again on every frame of a column or of the drawer, which hold no new Tasks.
    summary: Option<Rc<ListSummary>>,
    /// The [`Board::content_revision`] the summary was worked out at.
    summarized: u64,
    /// How many Tasks the Filter would keep with Overdue on, which the Overdue toggle shows:
    /// counted as the board or the Filter changes, not on every frame.
    overdue: usize,
    /// Whether the Filter keeps none of the Tasks of the List, worked out as the board or the
    /// Filter changes, for the same reason as the summary.
    nothing_kept: bool,
    /// The search field of the header, bound to the Filter of the List as the List view's is.
    search: FilterSearch,
    /// The field for a new Task, which the dock, N, the header of a column and the List view
    /// open.
    new_task: Entity<NewTaskField>,
    /// The sheet a new Task is filled in on, laid over the window by the shell.
    new_task_sheet: Entity<NewTaskSheet>,
    /// The List view, made the first time the List is laid out in it.
    list_view: Option<Entity<ListView>>,
    /// How the List is laid out on screen, which follows the Preferences.
    layout: ListLayout,
    /// The layout the dock just switched away from, drawn while it slides away.
    leaving: Option<ListLayout>,
    /// The Tasks the bulk bar shows, kept while it fades away once none is checked.
    bulk_tasks: Rc<[String]>,
    /// How many times the layout has switched, which keys the animations of each switch.
    switches: usize,
    /// Drops the layout left once it has slid away; replaced at each switch.
    _leave: Option<Task<()>>,
    drawer: Entity<TaskDrawer>,
    /// The sheet of the selected Task, which the shell lays over the whole window.
    sheet: Entity<TaskSheet>,
    /// Where a Task opens, which the dock follows: it slides aside from the drawer only. How the
    /// List is laid out, too.
    preferences: Entity<Preferences>,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
    /// Draws the toolbar again as the Filter changes, from either view.
    _filter_changed: Subscription,
    /// Ends the Session when ClickUp refused the credential for a request of the board.
    _session_refused: Subscription,
    /// Tells the board whether the window has the focus, which its Refresh follows.
    _window_activation: Subscription,
    /// Takes the keyboard back once what had it is no longer drawn.
    _focus_lost: Subscription,
    /// Tells whoever opened the view which Task its drawer opens on.
    _task_opened: Subscription,
    _task_gone: Subscription,
    _preferences_changed: Subscription,
    /// Renders the view again now and then while it is shown; dropped with it.
    _clock: Task<()>,
}

impl BoardView {
    /// The Board view of `selected`, whose board starts loading at once with the `client` of
    /// `session`, and refreshes while `window` has the focus.
    pub fn new(
        selected: SelectedList,
        client: Arc<Client>,
        authorized_user: AuthorizedUser,
        session: &Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = selected.list.clone();
        let focused = window.is_window_active();
        // Each List keeps its Filter for the Session: coming back to it finds it as it was left.
        let filter = session.update(cx, |session, cx| session.list_filter(&list.id, cx));
        let focus_handle = cx.focus_handle();
        let search = FilterSearch::new(&filter, focus_handle.clone(), window, cx);
        // The columns follow the Filter on their own: the view draws again only its toolbar, and
        // what it says once the Filter keeps no Task.
        let filter_changed = cx.observe(&filter, |view, _, cx| {
            view.weigh_filter(cx);
            cx.notify();
        });
        let board = cx.new(|cx| Board::new(list, client, authorized_user, filter, focused, cx));
        let board_changed = cx.observe(&board, |view, board, cx| {
            if board.read(cx).content_revision() != view.summarized {
                view.summarize(cx);
            }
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
        let focus_lost = cx.on_focus_lost(window, Self::take_back_focus);
        let new_task = cx.new(|cx| NewTaskField::new(board.clone(), window, cx));
        let new_task_sheet =
            cx.new(|cx| NewTaskSheet::new(board.clone(), focus_handle.clone(), window, cx));
        let columns = cx
            .new(|cx| BoardColumns::new(board.clone(), focus_handle.clone(), new_task.clone(), cx));
        let drawer = cx.new(|cx| TaskDrawer::new(board.clone(), window, cx));
        let sheet = cx.new(|cx| TaskSheet::new(board.clone(), window, cx));
        let preferences = Preferences::global(cx);
        // A cached view draws again only once it is notified: reading the Preferences is not
        // enough.
        let preferences_changed = cx.observe(&preferences, Self::follow_preferences);
        let layout = preferences.read(cx).list_layout();
        let mut view = Self {
            selected,
            board,
            focus_handle,
            columns,
            summary: None,
            summarized: 0,
            overdue: 0,
            nothing_kept: false,
            search,
            new_task,
            new_task_sheet,
            list_view: None,
            layout,
            leaving: None,
            bulk_tasks: Rc::from([]),
            switches: 0,
            _leave: None,
            drawer,
            sheet,
            preferences,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
            _filter_changed: filter_changed,
            _session_refused: session_refused,
            _window_activation: window_activation,
            _focus_lost: focus_lost,
            _task_opened: task_opened,
            _task_gone: task_gone,
            _preferences_changed: preferences_changed,
            _clock: Self::tick(cx),
        };
        view.summarize(cx);
        view
    }

    /// Draws the view again as the Preferences change. A new layout switches in, sliding over
    /// the one left, which is dropped once it has slid away; at once under reduced motion.
    fn follow_preferences(&mut self, preferences: Entity<Preferences>, cx: &mut Context<Self>) {
        let layout = preferences.read(cx).list_layout();
        if layout != self.layout {
            // The checks belong to the List view: the Board view has no bulk bar.
            self.board.update(cx, |board, cx| board.clear_checks(cx));
            let left = std::mem::replace(&mut self.layout, layout);
            self.switches += 1;
            self.leaving = (!cx.reduce_motion()).then_some(left);
            self._leave = self.leaving.map(|_| {
                cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(LEAVE).await;
                    // A view already released has no layout left to drop.
                    view.update(cx, |view, cx| {
                        view.leaving = None;
                        cx.notify();
                    })
                    .ok();
                })
            });
        }
        cx.notify();
    }

    /// Works out again what the header says about the whole List, and whether the Filter keeps
    /// any of its Tasks, from the board as it stands.
    fn summarize(&mut self, cx: &Context<Self>) {
        let board = self.board.read(cx);
        self.summarized = board.content_revision();
        self.summary = match board.state() {
            BoardState::Loaded(content) => Some(Rc::new(ListSummary::of(content))),
            BoardState::Loading | BoardState::Failed(_) => None,
        };
        self.weigh_filter(cx);
    }

    /// Works out again what the Filter keeps of the loaded board: whether none of its Tasks, and
    /// how many the Overdue toggle counts.
    fn weigh_filter(&mut self, cx: &Context<Self>) {
        let board = self.board.read(cx);
        (self.nothing_kept, self.overdue) = match board.state() {
            BoardState::Loaded(content) => {
                let filter = board.filter().read(cx);
                let filter = TaskFilter::new(filter, &board.authorized_user().id, today());
                (filter.keeps_none(content), filter.overdue_count(content))
            }
            BoardState::Loading | BoardState::Failed(_) => (false, 0),
        };
    }

    /// Follows a Remote change the Refresh applied: the row of columns and the drawer draw again
    /// on their own; the view draws again only when it shows something else, and cancels the
    /// drag of a Task that changed Status or left.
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
        if refreshed.header || refreshed.columns {
            self.summarize(cx);
            cx.notify();
        }
    }

    /// The List this view shows.
    pub fn list_id(&self) -> &str {
        &self.selected.list.id
    }

    /// The sheet a new Task is filled in on, for the shell to lay over the whole window.
    pub fn new_task_sheet(&self) -> &Entity<NewTaskSheet> {
        &self.new_task_sheet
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

    /// Takes the keyboard back as what had it leaves the window, such as the name of a Task once
    /// it is saved or given up: gpui sends the keys of a focus no longer drawn to the root alone,
    /// where Escape would close nothing. Left alone while the view is not drawn, or once another
    /// listener, such as the root keeping it in a dialog, gave the focus to what is drawn.
    fn take_back_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placed = window
            .focused(cx)
            .is_some_and(|focused| focused.is_rendered(window));
        if !placed && self.focus_handle.is_rendered(window) {
            window.focus(&self.focus_handle, cx);
        }
    }

    /// Escape cancels a drag in progress, and the card goes back to its place; otherwise it
    /// closes the field for a new Task, giving the keyboard back to the view, or else the
    /// drawer.
    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if cx.stop_active_drag(window) {
            self.board.update(cx, |board, cx| board.cancel_drag(cx));
        } else if self.board.read(cx).draft_status().is_some() {
            window.focus(&self.focus_handle, cx);
            self.board.update(cx, |board, cx| board.close_draft(cx));
        } else if self.board.read(cx).selected_task_id().is_none() {
            self.board.update(cx, |board, cx| board.clear_checks(cx));
        } else {
            self.board.update(cx, |board, cx| board.close_task(cx));
        }
    }

    /// N opens the sheet for a new Task, at the first Status of the List.
    fn new_task(&mut self, _: &NewTask, window: &mut Window, cx: &mut Context<Self>) {
        self.new_task_sheet
            .update(cx, |sheet, cx| sheet.open(None, window, cx));
    }

    /// Ctrl+F, or `/` outside of a field, puts the keyboard in the search of the layout shown.
    fn focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        match self.layout {
            ListLayout::Board => self.search.focus(window, cx),
            ListLayout::List => self
                .list_view(window, cx)
                .update(cx, |list_view, cx| list_view.focus_search(window, cx)),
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

    /// How far the bulk bar has taken the place of the dock, from 0 to 1, and whether it is
    /// taking it: while Tasks are checked in the List view.
    fn bulk_presence(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (f32, bool) {
        let checked = self.board.read(cx).checked_tasks();
        let shown = self.layout == ListLayout::List && !checked.is_empty();
        if shown {
            self.bulk_tasks = checked;
        }
        let target = f32::from(u8::from(shown));
        let presence = transition("bulk-bar", target, motion::eased(SLIDE), window, cx);
        (presence, shown)
    }

    /// The dock, sinking away as the bulk bar comes, and the bar; each drawn only while it shows.
    fn dock_and_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let dock_shift = self.dock_shift(window, cx);
        let (bulk, live) = self.bulk_presence(window, cx);
        let dock = (bulk < 1.).then(|| {
            Dock::new(
                dock_shift,
                self.layout,
                &self.preferences,
                &self.new_task_sheet,
            )
            .hidden(bulk)
            .into_any_element()
        });
        let bar = (bulk > 0.).then(|| {
            BulkBar::new(&self.board, self.bulk_tasks.clone(), bulk, dock_shift)
                .live(live)
                .into_any_element()
        });
        dock.into_iter().chain(bar).collect()
    }

    /// Renders the view again now and then, with the List view, which is cached apart.
    fn tick(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                let ticked = view.update(cx, |view, cx| {
                    if let Some(list_view) = &view.list_view {
                        list_view.update(cx, |_, cx| cx.notify());
                    }
                    cx.notify();
                });
                if ticked.is_err() {
                    break;
                }
            }
        })
    }

    /// The List view, made the first time it shows.
    fn list_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ListView> {
        let (selected, board, focus, new_task, sheet) = (
            self.selected.clone(),
            self.board.clone(),
            self.focus_handle.clone(),
            self.new_task.clone(),
            self.new_task_sheet.clone(),
        );
        self.list_view
            .get_or_insert_with(|| {
                cx.new(|cx| ListView::new(selected, board, focus, new_task, sheet, window, cx))
            })
            .clone()
    }

    /// The List laid out in `layout`.
    fn content(
        &mut self,
        layout: ListLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match layout {
            ListLayout::Board => v_flex()
                .flex_1()
                .min_h_0()
                .gap(px(SHELL_GAP))
                .child(ListHeader::new(
                    &self.selected,
                    self.summary.clone(),
                    self.toolbar(),
                ))
                .child(self.body(cx))
                .into_any_element(),
            // Cached, as the columns are: a frame of a row easing under the pointer or of a
            // group folding draws the List view again and nothing around it.
            ListLayout::List => self
                .list_view(window, cx)
                .cached(ListView::layout())
                .into_any_element(),
        }
    }

    /// The search, Assigned to me, Overdue and how fresh the board is, under the name of the
    /// List.
    fn toolbar(&self) -> FilterToolbar {
        FilterToolbar::new(TOOLBAR_IDS, &self.search, &self.board, self.overdue)
    }

    /// The layout shown, sliding in from the side of its entry in the dock once the dock has
    /// switched to it.
    fn shown_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = v_flex()
            .flex_1()
            .min_h_0()
            .child(self.content(self.layout, window, cx));
        if self.switches == 0 {
            return content.into_any_element();
        }
        let from = switch_side(self.layout) * SWITCH_SHIFT;
        switch_in(content, ("layout-in", self.switches), from).into_any_element()
    }

    /// The layout the dock just switched away from, laid under the one shown, sliding away to
    /// the side of its entry while it fades.
    fn leaving_layout(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let left = self.leaving?;
        let content = v_flex()
            .absolute()
            .inset_0()
            .child(self.content(left, window, cx));
        let to = switch_side(left) * SWITCH_SHIFT;
        Some(switch_out(content, ("layout-out", self.switches), to).into_any_element())
    }

    /// The board as it stands. Each state fades in over the last, in place: the skeleton stood
    /// where the columns go, so they appear where they stay rather than rising into place. The
    /// columns appear under a veil rather than faded themselves, so that each keeps its cache
    /// through the fade. Once the Filter keeps no Task, a message says so over the columns.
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
            // Not cached, unlike each column: a cached row would draw every column again on the
            // frame of one.
            BoardState::Loaded(_) => v_flex()
                .relative()
                .flex_1()
                .min_h_0()
                .child(self.columns.clone())
                // A sibling of the columns, so that its fade leaves their caches alone.
                .child(FilterEmpty::new(
                    CLEAR_FILTER_SELECTOR,
                    self.board.read(cx).filter(),
                    self.nothing_kept,
                ))
                .child(veil_out("board-loaded"))
                .into_any_element(),
        }
    }
}

impl EventEmitter<TaskOpened> for BoardView {}

impl EventEmitter<TaskGone> for BoardView {}

impl Render for BoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dock_shift = self.dock_shift(window, cx);
        let leaving = self.leaving_layout(window, cx);
        let shown = self.shown_layout(window, cx);
        let dock_and_bar = self.dock_and_bar(window, cx);
        v_flex()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::new_task))
            .on_action(cx.listener(Self::focus_search))
            .relative()
            .size_full()
            .children(leaving)
            .child(shown)
            .children(dock_and_bar)
            .child(NoticeToast::new(&self.board).shift(dock_shift))
            // Cached, as the columns are: a frame of the drawer sliding, or of a card easing
            // under the pointer, draws that view again and reuses the others.
            .child(self.drawer.clone().cached(TaskDrawer::layout()))
    }
}

/// Which side the entry of `layout` sits on in the dock, as a sign: the List entry left of the
/// Board one. The layout switched to comes from that side, and the one left goes back to it.
fn switch_side(layout: ListLayout) -> f32 {
    match layout {
        ListLayout::List => -1.,
        ListLayout::Board => 1.,
    }
}

#[cfg(test)]
mod filter_drag_tests;
#[cfg(test)]
mod filter_key_tests;
#[cfg(test)]
mod filter_tests;

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{BoardContent, List};
    use gpui_kit::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, size};

    use super::*;
    use crate::features::board::board_columns::COLUMNS_SELECTOR;
    use crate::features::board::bulk_bar::BULK_BAR_SELECTOR;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::list_view::{OVERDUE_SELECTOR, SEARCH_SELECTOR};
    use crate::features::board::new_task_field::open_new_task_field;
    use crate::features::board::state::{Notice, show_loaded};
    use crate::features::board::task_detail::{
        DESCRIPTION_SELECTOR, TITLE_SELECTOR, bind_task_text_editor_keys,
    };
    use crate::services::RuntimeBridge;

    /// How long a frame lasts on a screen at 60 Hz.
    const FRAME: Duration = Duration::from_millis(16);
    /// Enough frames for whatever comes in to settle.
    pub(super) const FRAMES_TO_SETTLE: usize = 30;
    /// A ClickUp URL nothing answers at: the board stays loading until the test loads it.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

    /// The Board view of a List whose board is loading, in a window of a usual size.
    fn board_window(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        let (view, cx) = board_view_window(cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        (board, cx)
    }

    /// The Board view itself, as [`board_window`] draws it.
    fn board_view_window(cx: &mut TestAppContext) -> (Entity<BoardView>, &mut VisualTestContext) {
        let session = start_app(cx);
        open_list("900", &session, cx)
    }

    /// Starts what the Board views of a test need, and the Session they open from, whose
    /// requests reach a ClickUp that never answers.
    pub(super) fn start_app(cx: &mut TestAppContext) -> Entity<Session> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
            // Kept in no file, so that switching the layout leaves the user's own untouched.
            Preferences::global(cx);
        });
        cx.new(|_| Session::new(None, Some(SILENT_CLICKUP_URL.to_owned())))
    }

    /// The Board view of the List `list_id`, its board loading, opened from `session` in a window
    /// of its own of a usual size, as the shell opens it each time the user chooses that List.
    pub(super) fn open_list<'a>(
        list_id: &str,
        session: &Entity<Session>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<BoardView>, &'a mut VisualTestContext) {
        open_list_at(SILENT_CLICKUP_URL, list_id, session, cx)
    }

    /// The Board view of [`open_list`], whose board sends its requests to the ClickUp at
    /// `clickup_url`.
    pub(super) fn open_list_at<'a>(
        clickup_url: &str,
        list_id: &str,
        session: &Entity<Session>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<BoardView>, &'a mut VisualTestContext) {
        let client = Client::with_personal_api_token("pk_test", Some(clickup_url))
            .expect("the client builds");
        let selected = SelectedList {
            list: List {
                id: list_id.to_owned(),
                name: format!("List {list_id}"),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: None,
        };
        let (view, cx) = cx.add_window_view(|window, cx| {
            BoardView::new(
                selected,
                Arc::new(client),
                crate::features::board::fixtures::user("183", "Maya Chen"),
                session,
                window,
                cx,
            )
        });
        cx.simulate_resize(size(px(1200.), px(900.)));
        (view, cx)
    }

    /// Switches the List to `layout`, as its entry in the dock does.
    pub(super) fn switch_to(layout: ListLayout, cx: &mut VisualTestContext) {
        cx.update(|_, cx| {
            Preferences::global(cx).update(cx, |preferences, cx| {
                preferences.set_list_layout(layout, cx);
            });
        });
    }

    fn leaving(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Option<ListLayout> {
        view.read_with(cx, |view, _| view.leaving)
    }

    /// Draws the next `frames` frames.
    pub(super) fn advance(frames: usize, cx: &mut VisualTestContext) {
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

    #[test]
    fn the_layout_left_is_drawn_while_it_slides_away_then_dropped() {
        let mut cx = TestAppContext::single();
        let (view, cx) = board_view_window(&mut cx);

        switch_to(ListLayout::List, cx);
        advance(1, cx);
        let sliding_away = leaving(&view, cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert_eq!(sliding_away, Some(ListLayout::Board));
        assert_eq!(leaving(&view, cx), None);
    }

    /// The Board view of a loaded board with a "to do" and a "done" Status, the keyboard on it.
    fn loaded_board_view(
        cx: &mut TestAppContext,
    ) -> (Entity<BoardView>, Entity<Board>, &mut VisualTestContext) {
        let (view, cx) = board_view_window(cx);
        cx.update(|window, cx| {
            bind_board_keys(cx);
            let focus = view.read(cx).focus_handle.clone();
            window.focus(&focus, cx);
        });
        let board = view.read_with(cx, |view, _| view.board.clone());
        let content = BoardContent {
            statuses: vec![status("to do"), status("done")],
            tasks: vec![task("a", "done", 0.)],
        };
        show_loaded(&board, content, cx);
        advance(1, cx);
        (view, board, cx)
    }

    /// Opens the field for a new Task at "to do", as the + of its column does.
    fn open_field(view: &Entity<BoardView>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            let field = view.read(cx).new_task.clone();
            open_new_task_field(&field, "to do", window, cx);
        });
        advance(1, cx);
    }

    fn draft_status(board: &Entity<Board>, cx: &mut VisualTestContext) -> Option<String> {
        board.read_with(cx, |board, _| board.draft_status().map(str::to_owned))
    }

    /// The names of the Tasks of the board, at each Status, in board order.
    fn task_names(board: &Entity<Board>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
        board.read_with(cx, |board, _| match board.state() {
            BoardState::Loaded(content) => content
                .tasks
                .iter()
                .map(|task| (task.name.clone(), task.status.clone()))
                .collect(),
            BoardState::Loading | BoardState::Failed(_) => Vec::new(),
        })
    }

    #[test]
    fn n_opens_the_sheet_for_a_new_task() {
        let mut cx = TestAppContext::single();
        let (view, _, cx) = loaded_board_view(&mut cx);

        cx.simulate_keystrokes("n");

        let open = view.read_with(cx, |view, cx| view.new_task_sheet.read(cx).is_open());
        assert!(open);
    }

    #[test]
    fn a_name_typed_in_the_field_is_sent_to_clickup_on_enter() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_field(&view, cx);

        // Each n is typed in the field: the key opens the sheet only outside of one.
        cx.simulate_keystrokes("n o t e s enter");
        advance(1, cx);

        // Nothing answers at the test's ClickUp, which refuses the Task it was sent by name.
        let refused = board.read_with(cx, |board, _| {
            match board.notice().map(|shown| &shown.notice) {
                Some(Notice::TaskNotCreated { task_name, .. }) => Some(task_name.clone()),
                _ => None,
            }
        });
        assert_eq!(refused.as_deref(), Some("notes"));
        assert_eq!(task_names(&board, cx).len(), 1);
    }

    #[test]
    fn the_field_stays_open_for_the_next_task_after_enter() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_field(&view, cx);

        cx.simulate_keystrokes("x enter");

        assert_eq!(draft_status(&board, cx).as_deref(), Some("to do"));
    }

    #[test]
    fn enter_on_an_empty_field_closes_it() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_field(&view, cx);

        cx.simulate_keystrokes("enter");

        assert_eq!(draft_status(&board, cx), None);
    }

    #[test]
    fn escape_closes_the_field_for_a_new_task() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_field(&view, cx);

        cx.simulate_keystrokes("escape");

        assert_eq!(draft_status(&board, cx), None);
    }

    /// Opens the Task `a` in the drawer, as a click on its card does once the user chose the
    /// drawer, with the keys of a field being edited bound, and lets the drawer settle.
    fn open_task_a(view: &Entity<BoardView>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            bind_task_text_editor_keys(cx);
            Preferences::global(cx).update(cx, |preferences, cx| {
                preferences.set_task_opening(TaskOpening::Drawer, cx);
            });
            view.update(cx, |view, cx| view.open_task("a", window, cx));
        });
        advance(FRAMES_TO_SETTLE, cx);
    }

    /// Clicks the middle of what `selector` names.
    pub(super) fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("the window draws {selector}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        advance(1, cx);
    }

    fn selected_task(board: &Entity<Board>, cx: &mut VisualTestContext) -> Option<String> {
        board.read_with(cx, |board, _| board.selected_task_id().map(str::to_owned))
    }

    #[test]
    fn escape_closes_the_task_once_a_new_name_is_saved() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_task_a(&view, cx);
        click(TITLE_SELECTOR, cx);
        cx.simulate_keystrokes("x enter");
        advance(1, cx);

        cx.simulate_keystrokes("escape");

        assert_eq!(selected_task(&board, cx), None);
    }

    #[test]
    fn escape_closes_the_task_once_another_gave_up_an_edit() {
        let mut cx = TestAppContext::single();
        let (view, board, cx) = loaded_board_view(&mut cx);
        open_task_a(&view, cx);
        click(DESCRIPTION_SELECTOR, cx);
        cx.simulate_keystrokes("escape");
        advance(1, cx);

        cx.simulate_keystrokes("escape");

        assert_eq!(selected_task(&board, cx), None);
    }

    /// The Board view of [`loaded_board_view`] in the List view, the Task `a` checked.
    fn list_view_with_a_checked(
        cx: &mut TestAppContext,
    ) -> (Entity<BoardView>, Entity<Board>, &mut VisualTestContext) {
        let (view, board, cx) = loaded_board_view(cx);
        switch_to(ListLayout::List, cx);
        board.update(cx, |board, cx| board.toggle_checked("a", cx));
        advance(FRAMES_TO_SETTLE, cx);
        (view, board, cx)
    }

    fn checked_tasks(board: &Entity<Board>, cx: &mut VisualTestContext) -> Vec<String> {
        board.read_with(cx, |board, _| board.checked_tasks().to_vec())
    }

    #[test]
    fn the_bulk_bar_shows_while_tasks_are_checked_in_the_list_view() {
        let mut cx = TestAppContext::single();
        let (_, _, cx) = list_view_with_a_checked(&mut cx);

        assert!(cx.debug_bounds(BULK_BAR_SELECTOR).is_some());
    }

    #[test]
    fn the_bulk_bar_is_gone_once_no_task_is_checked() {
        let mut cx = TestAppContext::single();
        let (_, board, cx) = list_view_with_a_checked(&mut cx);

        board.update(cx, |board, cx| board.clear_checks(cx));
        advance(FRAMES_TO_SETTLE, cx);

        assert!(cx.debug_bounds(BULK_BAR_SELECTOR).is_none());
    }

    #[test]
    fn escape_unchecks_every_task() {
        let mut cx = TestAppContext::single();
        let (_, board, cx) = list_view_with_a_checked(&mut cx);

        cx.simulate_keystrokes("escape");

        assert!(checked_tasks(&board, cx).is_empty());
    }

    #[test]
    fn switching_to_the_board_view_unchecks_every_task() {
        let mut cx = TestAppContext::single();
        let (_, board, cx) = list_view_with_a_checked(&mut cx);

        switch_to(ListLayout::Board, cx);

        assert!(checked_tasks(&board, cx).is_empty());
    }

    #[test]
    fn the_layout_switches_at_once_under_reduced_motion() {
        let mut cx = TestAppContext::single();
        let (view, cx) = board_view_window(&mut cx);
        cx.update(|_, cx| cx.set_reduce_motion(true));

        switch_to(ListLayout::List, cx);

        assert_eq!(leaving(&view, cx), None);
    }

    /// Three Tasks to do: "a" holds "week" in its name, "b" is past its due date, "c" is
    /// neither.
    fn filtered_content() -> BoardContent {
        let named = |id: &str, name: &str| clickup::Task {
            name: name.to_owned(),
            ..task(id, "to do", 0.)
        };
        let late = clickup::Task {
            due_date: Some(SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60)),
            ..named("b", "Offline sync")
        };
        BoardContent {
            statuses: vec![status("to do"), status("done")],
            tasks: vec![
                named("a", "Calendar week grid"),
                late,
                named("c", "Release notes"),
            ],
        }
    }

    /// The List `list_id` opened from `session` in the List view of a window of its own, its
    /// board loaded with [`filtered_content`].
    fn open_in_list_view<'a>(
        list_id: &str,
        session: &Entity<Session>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<BoardView>, &'a mut VisualTestContext) {
        let (view, cx) = open_list(list_id, session, cx);
        switch_to(ListLayout::List, cx);
        let board = view.read_with(cx, |view, _| view.board.clone());
        show_loaded(&board, filtered_content(), cx);
        advance(FRAMES_TO_SETTLE, cx);
        (view, cx)
    }

    /// Types `text` in the search of the List view, as the user does once they clicked it.
    fn search_for(text: &str, cx: &mut VisualTestContext) {
        click(SEARCH_SELECTOR, cx);
        cx.simulate_input(text);
        advance(1, cx);
    }

    /// The ids of the Tasks the List view shows, in their order.
    pub(super) fn shown_tasks(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, cx| {
            view.list_view
                .as_ref()
                .map(|list_view| list_view.read(cx).task_rows())
                .unwrap_or_default()
        })
    }

    /// What the search field of the List view shows.
    pub(super) fn shown_search(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> String {
        view.read_with(cx, |view, cx| {
            view.list_view
                .as_ref()
                .map(|list_view| list_view.read(cx).search_text(cx))
                .unwrap_or_default()
        })
    }

    #[test]
    fn a_search_is_still_there_after_opening_another_list_and_coming_back() {
        let mut cx = TestAppContext::single();
        let session = start_app(&mut cx);
        let (_, cx) = open_in_list_view("900", &session, &mut cx);
        search_for("week", cx);

        let (_, cx) = open_in_list_view("901", &session, cx);
        let (view, cx) = open_in_list_view("900", &session, cx);

        assert_eq!(shown_search(&view, cx), "week");
        assert_eq!(shown_tasks(&view, cx), ["a"]);
    }

    #[test]
    fn overdue_is_still_on_after_opening_another_list_and_coming_back() {
        let mut cx = TestAppContext::single();
        let session = start_app(&mut cx);
        let (_, cx) = open_in_list_view("900", &session, &mut cx);
        click(OVERDUE_SELECTOR, cx);

        let (_, cx) = open_in_list_view("901", &session, cx);
        let (view, cx) = open_in_list_view("900", &session, cx);

        assert_eq!(shown_tasks(&view, cx), ["b"]);
    }

    #[test]
    fn another_list_opens_unfiltered_whatever_the_filter_of_the_first() {
        let mut cx = TestAppContext::single();
        let session = start_app(&mut cx);
        let (_, cx) = open_in_list_view("900", &session, &mut cx);
        search_for("week", cx);
        click(OVERDUE_SELECTOR, cx);

        let (view, cx) = open_in_list_view("901", &session, cx);

        assert_eq!(shown_search(&view, cx), "");
        assert_eq!(shown_tasks(&view, cx), ["a", "b", "c"]);
    }

    #[test]
    fn the_filter_is_kept_switching_to_the_board_view_and_back() {
        let mut cx = TestAppContext::single();
        let session = start_app(&mut cx);
        let (view, cx) = open_in_list_view("900", &session, &mut cx);
        search_for("week", cx);

        switch_to(ListLayout::Board, cx);
        advance(FRAMES_TO_SETTLE, cx);
        switch_to(ListLayout::List, cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert_eq!(shown_tasks(&view, cx), ["a"]);
    }

    #[test]
    fn the_search_ignores_case_accents_and_surrounding_spaces() {
        let mut cx = TestAppContext::single();
        let session = start_app(&mut cx);
        let (view, cx) = open_in_list_view("900", &session, &mut cx);

        search_for(" OFFLÏNE ", cx);

        assert_eq!(shown_tasks(&view, cx), ["b"]);
    }
}
