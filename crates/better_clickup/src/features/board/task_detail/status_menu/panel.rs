//! The panel of the status menu: the Tasks it moves, the query typed in its field, the Statuses
//! that query keeps and the one highlighted. A pick goes to the board at once and closes the
//! menu. A view of its own, kept while its opener shows. Not cached: it opens inside cached
//! views, see [`sized_panel`](super::super::popover_surface::sized_panel).

use std::rc::Rc;

use clickup::Status;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StyleRefinement, Styled as _, Subscription, Window,
    point, px,
};

use super::choices::{first_highlight, matching};
use super::keys::{HighlightNext, HighlightPrevious, KEY_CONTEXT, PickHighlighted};
use super::rows::{PANEL_WIDTH, RowsState, panel_height, search_row, show_status, status_list};
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::{enter, surface};
use crate::features::toasts::{BulkChangeKind, BulkValue};

const PLACEHOLDER: &str = "Search\u{2026}";

/// The Tasks the menu moves.
struct Target {
    board: Entity<Board>,
    task_ids: Rc<[String]>,
    /// Whether they are those checked in the List view, moved together under one Undo toast.
    bulk: bool,
}

pub struct StatusPanel {
    target: Option<Target>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the query is typed in, made as the panel first opens: a List has many rows
    /// that may never open theirs.
    query: Option<Entity<InputState>>,
    /// The Statuses the query keeps, group by group.
    shown: Vec<Status>,
    /// The name of the Status the Tasks are all at; none when they differ.
    current: Option<String>,
    /// Where the highlight is among `shown`.
    highlighted: usize,
    /// The scroll of the Statuses, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Reads the Statuses again as the board changes, while it is open.
    _board_changed: Option<Subscription>,
}

impl StatusPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            open: false,
            openings: 0,
            query: None,
            shown: Vec::new(),
            current: None,
            highlighted: 0,
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _query_changed: None,
            _board_changed: None,
        }
    }

    /// Where the panel lies: as high as what it lists, up to the height past which its list
    /// scrolls.
    pub fn layout(&self) -> StyleRefinement {
        StyleRefinement::default()
            .w(px(PANEL_WIDTH))
            .h(px(panel_height(&self.shown)))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Opens on the Statuses of the List of the Tasks `task_ids` of `board`, the highlight on the
    /// one they are at, the field empty and taking the typing. The Tasks move together under one
    /// Undo toast when `bulk`, as those checked in the List view.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        task_ids: Rc<[String]>,
        bulk: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self._board_changed = Some(cx.observe(&board, |panel, _, cx| panel.follow_board(cx)));
        self.target = Some(Target {
            board,
            task_ids,
            bulk,
        });
        self.shown = self.read_shown(cx);
        self.current = self.read_current(cx);
        self.highlighted = first_highlight(&self.shown, self.current.as_deref());
        self.scroll.set_offset(point(px(0.), px(0.)));
        show_status(&self.shown, self.highlighted, &self.scroll);
        self.open = true;
        self.openings += 1;
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self._board_changed = None;
            cx.notify();
        }
    }

    /// Moves the Tasks to the Status shown at `index`, and closes. The board leaves a Task at
    /// the Status it is already at.
    pub fn pick_at(&mut self, index: usize, cx: &mut Context<Self>) {
        if let (Some(target), Some(status)) = (&self.target, self.shown.get(index)) {
            let name = &status.name;
            target.board.update(cx, |board, cx| {
                if target.bulk {
                    let changes = target
                        .task_ids
                        .iter()
                        .map(|task_id| (task_id.clone(), BulkValue::Status(name.clone())))
                        .collect();
                    board.change_tasks(BulkChangeKind::Status(name.clone()), changes, cx);
                } else {
                    for task_id in target.task_ids.iter() {
                        board.change_status(task_id, name, cx);
                    }
                }
            });
        }
        self.close(cx);
    }

    /// Highlights the Status shown at `index`, as the pointer moves over it.
    pub fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.shown.len() && self.highlighted != index {
            self.highlighted = index;
            cx.notify();
        }
    }

    /// The field of the query, made the first time it is needed.
    fn query_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(query) = &self.query {
            return query.clone();
        }
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        self._query_changed = Some(cx.subscribe(&query, |panel, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                panel.filter(cx);
            }
        }));
        self.query = Some(query.clone());
        query
    }

    /// The Statuses to list as the board and the query stand.
    fn read_shown(&self, cx: &App) -> Vec<Status> {
        let Some(target) = &self.target else {
            return Vec::new();
        };
        let query = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value())
            .unwrap_or_default();
        matching(target.board.read(cx).statuses(), &query)
    }

    /// The name of the Status the Tasks are all at, as the board stands; none when they differ.
    fn read_current(&self, cx: &App) -> Option<String> {
        let target = self.target.as_ref()?;
        let board = target.board.read(cx);
        let mut statuses = target
            .task_ids
            .iter()
            .filter_map(|task_id| board.task(task_id))
            .map(|task| task.status.as_str());
        let first = statuses.next()?;
        statuses
            .all(|status| status == first)
            .then(|| first.to_owned())
    }

    /// Reads the Statuses and the Status of the Task again after a change of the board, and
    /// draws again only when they changed: the board changes often, for many reasons.
    fn follow_board(&mut self, cx: &mut Context<Self>) {
        let (shown, current) = (self.read_shown(cx), self.read_current(cx));
        if shown != self.shown || current != self.current {
            self.highlighted = self.highlighted.min(shown.len().saturating_sub(1));
            self.shown = shown;
            self.current = current;
            cx.notify();
        }
    }

    /// Shows the Statuses the query keeps, the highlight back on the first of them.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            self.highlighted = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// Moves the highlight `step` Statuses, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        show_status(&self.shown, next, &self.scroll);
    }

    fn on_highlight_next(&mut self, _: &HighlightNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step_highlight(1, cx);
    }

    fn on_highlight_previous(
        &mut self,
        _: &HighlightPrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_highlight(-1, cx);
    }

    fn on_pick_highlighted(&mut self, _: &PickHighlighted, _: &mut Window, cx: &mut Context<Self>) {
        self.pick_at(self.highlighted, cx);
    }
}

impl Render for StatusPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = RowsState {
            shown: &self.shown,
            highlighted: self.highlighted,
            current: self.current.as_deref(),
        };
        let statuses = status_list(&state, &self.scroll, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_pick_highlighted))
            .children(self.query.as_ref().map(search_row))
            .child(statuses);
        enter(surface, "status-menu-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, StatusKind};
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status_of_kind, task};
    use crate::features::board::state::loaded_board;

    /// A board of one Task, `a`, at "doing", on a List of four Statuses.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The search field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![
                    status_of_kind("to do", StatusKind::Open),
                    status_of_kind("doing", StatusKind::Custom),
                    status_of_kind("shipped", StatusKind::Done),
                    status_of_kind("closed", StatusKind::Closed),
                ],
                tasks: vec![task("a", "doing", 0.)],
            },
        )
    }

    /// The panel drawn alone in a window, open on the Task `a` of `board`.
    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<StatusPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| StatusPanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), Rc::from(["a".to_owned()]), false, window, cx)
        });
        cx.run_until_parked();
        (panel, cx)
    }

    fn status_of_a(board: &Entity<Board>, cx: &VisualTestContext) -> Option<String> {
        board.read_with(cx, |board, _| {
            board.task("a").map(|task| task.status.clone())
        })
    }

    #[test]
    fn the_highlight_opens_on_the_status_of_the_task() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 1);
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a pick does is read on the board before.
    #[test]
    fn picking_a_status_moves_the_task_to_it() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.pick_at(2, cx));

        assert_eq!(status_of_a(&board, cx).as_deref(), Some("shipped"));
    }

    #[test]
    fn picking_a_status_closes_the_menu() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.pick_at(2, cx));

        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn picking_a_status_moves_every_task_of_the_menu_to_it() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![
                    status_of_kind("to do", StatusKind::Open),
                    status_of_kind("doing", StatusKind::Custom),
                    status_of_kind("shipped", StatusKind::Done),
                ],
                tasks: vec![task("a", "doing", 0.), task("b", "to do", 1.)],
            },
        );
        let (panel, cx) = cx.add_window_view(|_, cx| StatusPanel::new(cx));
        let both: Rc<[String]> = Rc::from(["a".to_owned(), "b".to_owned()]);
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), both, true, window, cx)
        });

        panel.update(cx, |panel, cx| panel.pick_at(2, cx));

        let statuses: Vec<Option<String>> = board.read_with(cx, |board, _| {
            ["a", "b"]
                .iter()
                .map(|id| board.task(id).map(|task| task.status.clone()))
                .collect()
        });
        assert_eq!(
            statuses,
            [Some("shipped".to_owned()), Some("shipped".to_owned())]
        );
    }

    #[test]
    fn the_highlight_wraps_from_the_last_status_to_the_first() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        panel.update(cx, |panel, cx| panel.highlight(3, cx));

        cx.dispatch_action(HighlightNext);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 0);
    }
}
