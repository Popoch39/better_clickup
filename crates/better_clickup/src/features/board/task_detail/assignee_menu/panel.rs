//! The panel of the assignee menu: the Task whose assignees it changes, the query typed in its
//! field, the people that query keeps and the one highlighted. Each pick goes to the board at once
//! and leaves the menu open for the next one, the highlight staying on the person picked. A view of
//! its own, cached by the popover it opens in: typing, a hover or a frame of its motion draw it
//! again and not the card, the row or the drawer around it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StyleRefinement, Styled as _, Subscription, Window,
    point, px,
};

use super::keys::{HighlightNext, HighlightPrevious, KEY_CONTEXT, ToggleHighlighted};
use super::people::Shown;
use super::rows::{PANEL_WIDTH, panel_height, people_list, search_row, show_person};
use crate::features::board::state::Board;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::popover_surface::{enter, surface};

const PLACEHOLDER: &str = "Search people\u{2026}";

pub struct AssigneePanel {
    /// The board whose List the members come from, once the panel opened.
    board: Option<Entity<Board>>,
    /// The Task whose assignees change, once the panel opened.
    target: Option<EditTarget>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the query is typed in, made as the panel first opens: a board has many cards
    /// and rows that may never open theirs.
    query: Option<Entity<InputState>>,
    shown: Shown,
    /// Where the highlight is among the people shown.
    highlighted: usize,
    /// The scroll of the people, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Reads the people again as the Task or the members of its List change, while it is open.
    _sources_changed: Vec<Subscription>,
}

impl AssigneePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            board: None,
            target: None,
            open: false,
            openings: 0,
            query: None,
            shown: Shown::default(),
            highlighted: 0,
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _query_changed: None,
            _sources_changed: Vec::new(),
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

    /// Opens on the assignees of `target` and the members of the List of `board`, which start
    /// loading unless they are, the field empty and taking the typing.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        target: EditTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        board.update(cx, |board, cx| board.load_members(cx));
        self._sources_changed = sources_changed(&board, &target, cx);
        self.board = Some(board);
        self.target = Some(target);
        self.highlighted = 0;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.open = true;
        self.openings += 1;
        self.shown = self.read_shown(cx);
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self._sources_changed.clear();
            cx.notify();
        }
    }

    /// Assigns the person shown at `index`, or unassigns them, the highlight following them to
    /// their new place.
    pub fn toggle_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(target), Some(user)) = (self.target.clone(), self.shown.get(index).cloned())
        else {
            return;
        };
        target.toggle_assignee(&user, cx);
        self.shown = self.read_shown(cx);
        if let Some(place) = self.shown.position(&user.id) {
            self.highlighted = place;
        }
        cx.notify();
    }

    /// Highlights the person shown at `index`, as the pointer moves over them.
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

    /// The people to list as the Task, the members and the query stand.
    fn read_shown(&self, cx: &App) -> Shown {
        let (Some(board), Some(target)) = (&self.board, &self.target) else {
            return Shown::default();
        };
        let board = board.read(cx);
        let query = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value())
            .unwrap_or_default();
        Shown::of(
            target.assignees(cx),
            board.members(),
            &board.authorized_user().id,
            &query,
        )
    }

    /// Reads the people again after a change of the Task or the members, and draws again only
    /// when they changed: the board changes often, for many reasons.
    fn follow_sources(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.highlighted = self.highlighted.min(shown.len().saturating_sub(1));
            self.shown = shown;
            cx.notify();
        }
    }

    /// Shows the people the query keeps, the highlight back on the first of them.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            self.highlighted = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// Moves the highlight `step` people, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        show_person(&self.shown, next, &self.scroll);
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

/// What tells the panel the people may have changed: the board, for the members of its List and
/// its Tasks, and the Task being filled in when that is what the panel changes.
fn sources_changed(
    board: &Entity<Board>,
    target: &EditTarget,
    cx: &mut Context<AssigneePanel>,
) -> Vec<Subscription> {
    let follow = |panel: &mut AssigneePanel, cx: &mut Context<AssigneePanel>| {
        panel.follow_sources(cx);
    };
    let mut subscriptions = vec![cx.observe(board, move |panel, _, cx| follow(panel, cx))];
    if let EditTarget::Draft(draft) = target {
        subscriptions.push(cx.observe(draft, move |panel, _, cx| follow(panel, cx)));
    }
    subscriptions
}

impl Render for AssigneePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let people = people_list(&self.shown, self.highlighted, &self.scroll, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_toggle_highlighted))
            .children(self.query.as_ref().map(search_row))
            .child(people);
        enter(surface, "assignee-menu-enter", self.openings)
    }
}
#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::{answer_members, loaded_board};

    /// A board of one Task, `a`, assigned to nobody.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The search field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 0.)],
            },
        )
    }

    /// The panel drawn alone in a window, open on the Task `a` of `board`, whose List has Ada,
    /// Alan and Grace as members.
    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<AssigneePanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| AssigneePanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), EditTarget::task(board, "a"), window, cx);
        });
        let members = vec![user("1", "Ada"), user("2", "Alan"), user("3", "Grace")];
        answer_members(board, members, cx);
        cx.run_until_parked();
        (panel, cx)
    }

    fn assignee_ids(board: &Entity<Board>, cx: &VisualTestContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            board
                .task("a")
                .map(|task| task.assignees.iter().map(|user| user.id.clone()).collect())
                .unwrap_or_default()
        })
    }

    #[test]
    fn opening_loads_the_members_of_the_list() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = cx.add_window_view(|_, cx| AssigneePanel::new(cx));

        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), EditTarget::task(&board, "a"), window, cx);
        });

        assert!(board.read_with(cx, |board, _| board.members().is_some()));
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a pick does is read on the board before.
    #[test]
    fn picking_a_member_assigns_them_and_keeps_the_menu_open() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.toggle_at(1, cx));

        assert_eq!(assignee_ids(&board, cx), ["2"]);
        assert!(panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn the_highlight_follows_the_person_picked_into_the_assignees() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.toggle_at(2, cx));

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 0);
    }

    #[test]
    fn picking_an_assignee_unassigns_them() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        panel.update(cx, |panel, cx| panel.toggle_at(1, cx));

        panel.update(cx, |panel, cx| panel.toggle_at(0, cx));

        assert!(assignee_ids(&board, cx).is_empty());
    }

    #[test]
    fn the_highlight_wraps_from_the_first_person_to_the_last() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(HighlightPrevious);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 2);
    }

    #[test]
    fn a_query_keeps_the_people_it_names_and_highlights_the_first() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        panel.update(cx, |panel, cx| panel.highlight(2, cx));

        panel.update_in(cx, |panel, window, cx| {
            if let Some(query) = panel.query.clone() {
                query.update(cx, |input, cx| input.set_value("al", window, cx));
            }
            panel.filter(cx);
        });

        let (count, highlighted) =
            panel.read_with(cx, |panel, _| (panel.shown.len(), panel.highlighted));
        assert_eq!((count, highlighted), (1, 0));
    }
}
