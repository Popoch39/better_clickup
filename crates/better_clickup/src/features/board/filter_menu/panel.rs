//! The panel of the Filter menu: the query typed in its field, the criteria that query keeps and
//! the one highlighted. Each pick changes the Filter at once and leaves the menu open for the next
//! one. A view of its own, kept by the toolbar. Not cached: it opens inside cached views, see
//! [`sized_panel`](crate::features::board::task_detail::popover_surface::sized_panel).

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StyleRefinement, Styled as _, Subscription, Window,
    point, px,
};

use super::keys::{HighlightNext, HighlightPrevious, KEY_CONTEXT, ToggleHighlighted};
use super::rows::{PANEL_WIDTH, criterion_list, panel_height, search_row, show_criterion};
use super::shown::Shown;
use crate::features::board::state::{Board, BoardState, Refreshed};
use crate::features::board::task_detail::popover_surface::{enter, surface};
use crate::session::change_filter;

const PLACEHOLDER: &str = "Filter by\u{2026}";

pub struct FilterPanel {
    board: Entity<Board>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the query is typed in, made as the panel first opens.
    query: Option<Entity<InputState>>,
    shown: Shown,
    /// Where the highlight is among the criteria shown.
    highlighted: usize,
    /// The scroll of the criteria, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Reads the criteria again as the board or its Filter changes, while the panel is open.
    _followed: Vec<Subscription>,
}

impl FilterPanel {
    /// The panel of the Filter of the List of `board`, closed.
    pub fn new(board: Entity<Board>, cx: &mut Context<Self>) -> Self {
        Self {
            board,
            open: false,
            openings: 0,
            query: None,
            shown: Shown::default(),
            highlighted: 0,
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _query_changed: None,
            _followed: Vec::new(),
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

    /// Opens on every criterion, the field empty and taking the typing.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.follow_board_and_filter(cx);
        self.shown = self.read_shown(cx);
        self.highlight_first();
        self.open = true;
        self.openings += 1;
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self._followed.clear();
            cx.notify();
        }
    }

    /// Picks the criterion shown at `index`, or takes it off.
    pub fn toggle_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.get(index) else {
            return;
        };
        let criterion = shown.criterion.clone();
        let filter = self.board.read(cx).filter().clone();
        change_filter(&filter, cx, |filter| filter.toggle_criterion(criterion));
    }

    /// Highlights the criterion shown at `index`, as the pointer moves over it.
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
                panel.narrow(cx);
            }
        }));
        self.query = Some(query.clone());
        query
    }

    fn follow_board_and_filter(&mut self, cx: &mut Context<Self>) {
        let filter = self.board.read(cx).filter().clone();
        self._followed = vec![
            cx.observe(&filter, |panel, _, cx| panel.show_again(cx)),
            cx.observe(&self.board, |panel, _, cx| panel.show_again(cx)),
            // A Remote change notifies no observer.
            cx.subscribe(&self.board, |panel, _, refreshed: &Refreshed, cx| {
                if !refreshed.is_empty() {
                    panel.show_again(cx);
                }
            }),
        ];
    }

    /// The criteria to list as the board, its Filter and the query stand.
    fn read_shown(&self, cx: &App) -> Shown {
        let board = self.board.read(cx);
        let tasks = match board.state() {
            BoardState::Loaded(content) => content.tasks.as_slice(),
            BoardState::Loading | BoardState::Failed(_) => &[],
        };
        let query = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value())
            .unwrap_or_default();
        Shown::of(tasks, board.filter().read(cx), &query)
    }

    /// Reads the criteria again, and draws again only when they changed: the board changes
    /// often, for many reasons.
    fn show_again(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.highlighted = self.highlighted.min(shown.len().saturating_sub(1));
            self.shown = shown;
            cx.notify();
        }
    }

    /// Shows the criteria the query keeps, the highlight back on the first of them.
    fn narrow(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            self.highlight_first();
            cx.notify();
        }
    }

    fn highlight_first(&mut self) {
        self.highlighted = 0;
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    /// Moves the highlight `step` criteria, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        show_criterion(&self.shown, next, &self.scroll);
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

    fn on_toggle_highlighted(
        &mut self,
        _: &ToggleHighlighted,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_at(self.highlighted, cx);
    }
}

impl Render for FilterPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let criteria = criterion_list(&self.shown, self.highlighted, &self.scroll, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_toggle_highlighted))
            .children(self.query.as_ref().map(search_row))
            .child(criteria);
        enter(surface, "filter-menu-enter", self.openings)
    }
}
