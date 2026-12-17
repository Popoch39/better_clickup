//! The panel of the priority menu: the Task whose priority it sets, the query typed in its field,
//! the choices that query keeps and the one highlighted. Each pick goes to the board at once and
//! closes the menu. A view of its own, cached by the popover it opens in: typing, a hover or a
//! frame of its motion draw it again and not the card, the row or the drawer around it.

use clickup::Priority;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StyleRefinement, Styled as _, Subscription, Window, px,
};

use super::choices::{Choice, first_highlight, matching};
use super::keys::{
    ClearPriority, HighlightNext, HighlightPrevious, KEY_CONTEXT, PickHigh, PickHighlighted,
    PickLow, PickNormal, PickUrgent,
};
use super::rows::{PANEL_HEIGHT, PANEL_WIDTH, RowsState, choice_rows, search_row, title};
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::popover_surface::{enter, surface};

const PLACEHOLDER: &str = "Search\u{2026}";

pub struct PriorityPanel {
    /// The Task whose priority is set, once the panel opened.
    target: Option<EditTarget>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the query is typed in, made as the panel first opens: a board has many cards
    /// and rows that may never open theirs.
    query: Option<Entity<InputState>>,
    /// The choices the query keeps.
    shown: Vec<Choice>,
    /// Where the highlight is among `shown`.
    highlighted: usize,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Draws the panel again as the Task changes, while it is open.
    _target_changed: Option<Subscription>,
}

impl PriorityPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            open: false,
            openings: 0,
            query: None,
            shown: Choice::ALL.to_vec(),
            highlighted: 0,
            focus_handle: cx.focus_handle(),
            _query_changed: None,
            _target_changed: None,
        }
    }

    /// Where the panel lies: its own size, whatever the query keeps.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL_HEIGHT))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Opens on the priority of `target`, every choice shown, the highlight on its own, the
    /// field empty and taking the typing.
    pub fn open(&mut self, target: EditTarget, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self._target_changed = Some(target.observe(cx));
        let current = target.priority(cx);
        self.target = Some(target);
        self.shown = Choice::ALL.to_vec();
        self.highlighted = first_highlight(&self.shown, current);
        self.open = true;
        self.openings += 1;
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self._target_changed = None;
            cx.notify();
        }
    }

    /// Gives the Task the priority of `choice`, and closes.
    pub fn pick(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if let Some(target) = &self.target {
            target.set_priority(choice.priority(), cx);
        }
        self.close(cx);
    }

    /// Picks the choice shown at `index`, as it is clicked.
    pub fn pick_at(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(choice) = self.shown.get(index).copied() {
            self.pick(choice, cx);
        }
    }

    /// Highlights the choice shown at `index`, as the pointer moves over it.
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

    /// Shows the choices the query keeps, the highlight back on the first of them.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let Some(query) = &self.query else {
            return;
        };
        let shown = matching(&query.read(cx).value());
        if shown != self.shown {
            self.shown = shown;
            self.highlighted = 0;
            cx.notify();
        }
    }

    /// Moves the highlight `step` choices, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
    }

    fn current(&self, cx: &Context<Self>) -> Option<Priority> {
        self.target.as_ref().and_then(|target| target.priority(cx))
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

    fn on_pick_urgent(&mut self, _: &PickUrgent, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(Choice::Level(Priority::Urgent), cx);
    }

    fn on_pick_high(&mut self, _: &PickHigh, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(Choice::Level(Priority::High), cx);
    }

    fn on_pick_normal(&mut self, _: &PickNormal, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(Choice::Level(Priority::Normal), cx);
    }

    fn on_pick_low(&mut self, _: &PickLow, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(Choice::Level(Priority::Low), cx);
    }

    fn on_clear(&mut self, _: &ClearPriority, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(Choice::Clear, cx);
    }
}

impl Render for PriorityPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = RowsState {
            shown: &self.shown,
            highlighted: self.highlighted,
            current: self.current(cx),
            mac: cx.platform_info().is_mac(),
        };
        let rows = choice_rows(&state, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_pick_highlighted))
            .on_action(cx.listener(Self::on_pick_urgent))
            .on_action(cx.listener(Self::on_pick_high))
            .on_action(cx.listener(Self::on_pick_normal))
            .on_action(cx.listener(Self::on_pick_low))
            .on_action(cx.listener(Self::on_clear))
            .children(self.query.as_ref().map(search_row))
            .child(title())
            .child(rows);
        enter(surface, "priority-menu-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::{Board, loaded_board};

    /// A board of one Task, `a`, of no priority.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 0.)],
            },
        )
    }

    /// The panel drawn alone in a window, open on the Task `a` of `board`.
    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<PriorityPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| PriorityPanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(EditTarget::task(board, "a"), window, cx);
        });
        cx.run_until_parked();
        (panel, cx)
    }

    fn priority(board: &Entity<Board>, cx: &VisualTestContext) -> Option<Priority> {
        board.read_with(cx, |board, _| {
            board.task("a").and_then(|task| task.priority)
        })
    }

    #[test]
    fn picking_a_level_sets_the_priority_and_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| {
            panel.pick(Choice::Level(Priority::High), cx)
        });

        assert_eq!(priority(&board, cx), Some(Priority::High));
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn the_highlight_wraps_from_the_last_choice_to_the_first() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        // A Task of no priority opens with the highlight on Clear, the last choice.
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(HighlightNext);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 0);
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // dispatching an action runs that answer: what the keys do is read on the panel.
    #[test]
    fn a_shortcut_closes_the_menu() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(PickUrgent);

        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }
}
