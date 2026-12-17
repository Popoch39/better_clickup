//! The panel of the menu of the options of a Custom Field: the field whose options it lists, the
//! query typed in its search field, the options that query keeps and the one highlighted. A pick
//! goes to the board at once; it closes a dropdown's menu, and leaves labels' open for the next
//! one. A view of its own, kept while its opener shows. Not cached: it opens inside cached views,
//! see [`sized_panel`](super::super::popover_surface::sized_panel).

use clickup::FieldKind;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StyleRefinement, Styled as _, Subscription, Window,
    point, px,
};

use super::choice_rows::{PANEL_WIDTH, choice_list, panel_height, search_row, show_choice};
use super::choices::ShownChoices;
use super::keys::{HighlightNext, HighlightPrevious, KEY_CONTEXT, PickHighlighted};
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::{enter, surface};

const PLACEHOLDER: &str = "Search options\u{2026}";

/// The Custom Field whose options the panel lists, and the Task it belongs to.
struct Target {
    board: Entity<Board>,
    task_id: String,
    field_id: String,
}

pub struct ChoicePanel {
    target: Option<Target>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// Whether the field takes several options, labels, which keep the menu open after a pick.
    several: bool,
    /// The field the query is typed in, made as the panel first opens.
    query: Option<Entity<InputState>>,
    shown: ShownChoices,
    /// Where the highlight is among the options shown.
    highlighted: usize,
    /// The scroll of the options, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Reads the options again as the Task changes, while the panel is open.
    _board_changed: Option<Subscription>,
}

impl ChoicePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            open: false,
            openings: 0,
            several: false,
            query: None,
            shown: ShownChoices::default(),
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

    /// Opens on the options of the Custom Field `field_id` of the Task `task_id` of `board`,
    /// the field empty and taking the typing, the highlight on the first option the Task holds.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        task_id: &str,
        field_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.several = board
            .read(cx)
            .custom_field(task_id, field_id)
            .is_some_and(|field| matches!(field.kind, FieldKind::Labels(_)));
        self._board_changed = Some(cx.observe(&board, |panel, _, cx| panel.follow_board(cx)));
        self.target = Some(Target {
            board,
            task_id: task_id.to_owned(),
            field_id: field_id.to_owned(),
        });
        self.shown = self.read_shown(cx);
        self.highlighted = self.shown.first_picked().unwrap_or(0);
        self.scroll.set_offset(point(px(0.), px(0.)));
        show_choice(self.highlighted, &self.scroll);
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

    /// Picks the option shown at `index`, or takes it off: a dropdown's menu closes, labels'
    /// stays open on it.
    pub fn pick_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(target), Some(shown)) = (&self.target, self.shown.get(index)) else {
            return;
        };
        let choice_id = shown.choice.id.clone();
        let (task_id, field_id) = (target.task_id.clone(), target.field_id.clone());
        target.board.update(cx, |board, cx| {
            board.pick_field_choice(&task_id, &field_id, &choice_id, cx);
        });
        if self.several {
            self.shown = self.read_shown(cx);
            cx.notify();
        } else {
            self.close(cx);
        }
    }

    /// Highlights the option shown at `index`, as the pointer moves over it.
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

    /// The options to list as the field and the query stand.
    fn read_shown(&self, cx: &App) -> ShownChoices {
        let Some(target) = &self.target else {
            return ShownChoices::default();
        };
        let field = target
            .board
            .read(cx)
            .custom_field(&target.task_id, &target.field_id);
        let query = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value())
            .unwrap_or_default();
        ShownChoices::of(field, &query)
    }

    /// Reads the options again after a change of the board, and draws again only when they
    /// changed: the board changes often, for many reasons.
    fn follow_board(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.highlighted = self.highlighted.min(shown.len().saturating_sub(1));
            self.shown = shown;
            cx.notify();
        }
    }

    /// Shows the options the query keeps, the highlight back on the first of them.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            self.highlighted = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// Moves the highlight `step` options, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        show_choice(next, &self.scroll);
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

impl Render for ChoicePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = choice_list(&self.shown, self.highlighted, &self.scroll, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_pick_highlighted))
            .children(self.query.as_ref().map(search_row))
            .child(choices);
        enter(surface, "field-menu-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, CustomField, FieldChoice, FieldValue};
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    fn choice(id: &str) -> FieldChoice {
        FieldChoice {
            id: id.to_owned(),
            name: id.to_uppercase(),
            color: None,
        }
    }

    /// A board of one Task, `a`, with an empty dropdown "env" of "local", "staging" and "prod",
    /// and labels "areas" of "sync" and "ui".
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The search field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        let mut a = task("a", "to do", 0.);
        a.custom_fields = vec![
            CustomField {
                id: "env".to_owned(),
                name: "Env.".to_owned(),
                kind: FieldKind::Dropdown(vec![choice("local"), choice("staging"), choice("prod")]),
                value: None,
            },
            CustomField {
                id: "areas".to_owned(),
                name: "Areas".to_owned(),
                kind: FieldKind::Labels(vec![choice("sync"), choice("ui")]),
                value: None,
            },
        ];
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![a],
            },
        )
    }

    /// The panel drawn alone in a window, open on the field `field_id` of the Task `a`.
    fn open_panel<'a>(
        board: &Entity<Board>,
        field_id: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<ChoicePanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| ChoicePanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), "a", field_id, window, cx);
        });
        (panel, cx)
    }

    fn value(board: &Entity<Board>, field_id: &str, cx: &VisualTestContext) -> Option<FieldValue> {
        board.read_with(cx, |board, _| {
            board
                .custom_field("a", field_id)
                .and_then(|field| field.value.clone())
        })
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a pick does is read on the board before.
    #[test]
    fn picking_an_option_of_a_dropdown_sets_it_and_closes_the_menu() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, "env", &mut cx);

        panel.update(cx, |panel, cx| panel.pick_at(2, cx));

        assert_eq!(
            value(&board, "env", cx),
            Some(FieldValue::Choices(vec![choice("prod")]))
        );
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn picking_a_label_keeps_the_menu_open_for_the_next_one() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, "areas", &mut cx);

        panel.update(cx, |panel, cx| panel.pick_at(1, cx));

        assert!(panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn the_highlight_wraps_from_the_first_option_to_the_last() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, "env", &mut cx);

        cx.dispatch_action(HighlightPrevious);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 2);
    }
}
