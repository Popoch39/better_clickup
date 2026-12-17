//! The panel of the tag menu: the Task whose tags it changes, the query typed in its field, the
//! tags that query keeps and the one highlighted. Each pick goes to the board at once and leaves
//! the menu open for the next one, the highlight staying on the tag picked. A view of its own,
//! kept while its opener shows. Not cached: it opens inside cached views, see
//! [`sized_panel`](super::super::popover_surface::sized_panel).

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, StyleRefinement, Styled as _, Subscription, Window,
    point, px,
};

use super::keys::{HighlightNext, HighlightPrevious, KEY_CONTEXT, ToggleHighlighted};
use super::rows::{PANEL_WIDTH, panel_height, search_row, show_tag, tag_list};
use super::shown::Shown;
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::{enter, surface};

const PLACEHOLDER: &str = "Search tags\u{2026}";

/// The Task whose tags change, and the Space they come from.
struct Target {
    board: Entity<Board>,
    task_id: String,
    space_id: Option<String>,
}

pub struct TagPanel {
    target: Option<Target>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    /// The field the query is typed in, made as the panel first opens.
    query: Option<Entity<InputState>>,
    shown: Shown,
    /// Where the highlight is among the tags shown.
    highlighted: usize,
    /// The scroll of the tags, which follows the highlight as the arrow keys move it.
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _query_changed: Option<Subscription>,
    /// Reads the tags again as the Task or those of its Space change, while it is open.
    _board_changed: Option<Subscription>,
}

impl TagPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            target: None,
            open: false,
            openings: 0,
            query: None,
            shown: Shown::default(),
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

    /// Opens on the tags of the Task `task_id` of `board` and those of its Space, which start
    /// loading unless they are, the field empty and taking the typing.
    pub fn open(
        &mut self,
        board: Entity<Board>,
        task_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.query_input(window, cx);
        query.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        let space_id = board
            .read(cx)
            .task(task_id)
            .and_then(|task| task.space_id.clone());
        if let Some(space_id) = &space_id {
            board.update(cx, |board, cx| board.load_space_tags(space_id, cx));
        }
        self._board_changed = Some(cx.observe(&board, |panel, _, cx| panel.follow_board(cx)));
        self.target = Some(Target {
            board,
            task_id: task_id.to_owned(),
            space_id,
        });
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
            self._board_changed = None;
            cx.notify();
        }
    }

    /// Gives the Task the tag shown at `index`, or takes it off, the highlight following it to
    /// its new place.
    pub fn toggle_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(target), Some(tag)) = (&self.target, self.shown.get(index)) else {
            return;
        };
        let tag = tag.tag();
        let task_id = target.task_id.clone();
        target
            .board
            .update(cx, |board, cx| board.toggle_tag(&task_id, &tag, cx));
        let name = tag.name;
        self.shown = self.read_shown(cx);
        if let Some(place) = self.shown.position(&name) {
            self.highlighted = place;
        }
        cx.notify();
    }

    /// Highlights the tag shown at `index`, as the pointer moves over it.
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

    /// The tags to list as the Task, the tags of its Space and the query stand.
    fn read_shown(&self, cx: &App) -> Shown {
        let Some(target) = &self.target else {
            return Shown::default();
        };
        let board = target.board.read(cx);
        let task_tags = board
            .task(&target.task_id)
            .map_or(&[][..], |task| task.tags.as_slice());
        let space_tags = target
            .space_id
            .as_deref()
            .and_then(|space_id| board.space_tags(space_id));
        let query = self
            .query
            .as_ref()
            .map(|query| query.read(cx).value())
            .unwrap_or_default();
        Shown::of(task_tags, space_tags, &query)
    }

    /// Reads the tags again after a change of the board, and draws again only when they
    /// changed: the board changes often, for many reasons.
    fn follow_board(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.highlighted = self.highlighted.min(shown.len().saturating_sub(1));
            self.shown = shown;
            cx.notify();
        }
    }

    /// Shows the tags the query keeps, the highlight back on the first of them.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            self.highlighted = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// Moves the highlight `step` tags, round from one end to the other.
    fn step_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown.len();
        if count == 0 {
            return;
        }
        let next = (self.highlighted as isize + step).rem_euclid(count as isize) as usize;
        self.highlight(next, cx);
        show_tag(&self.shown, next, &self.scroll);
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

impl Render for TagPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tags = tag_list(&self.shown, self.highlighted, &self.scroll, window, cx);
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_highlight_next))
            .on_action(cx.listener(Self::on_highlight_previous))
            .on_action(cx.listener(Self::on_toggle_highlighted))
            .children(self.query.as_ref().map(search_row))
            .child(tags);
        enter(surface, "tag-menu-enter", self.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Tag};
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::{answer_space_tags, loaded_board};

    /// A board of one Task, `a`, of the Space "7", without tags.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        // The search field reads the theme gpui-kit installs.
        cx.update(gpui_kit::init);
        let mut a = task("a", "to do", 0.);
        a.space_id = Some("7".to_owned());
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![a],
            },
        )
    }

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: None,
        }
    }

    /// The panel drawn alone in a window, open on the Task `a` of `board`, whose Space has the
    /// tags "bug", "docs" and "ui".
    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<TagPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| TagPanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), "a", window, cx)
        });
        answer_space_tags(board, "7", vec![tag("bug"), tag("docs"), tag("ui")], cx);
        cx.run_until_parked();
        (panel, cx)
    }

    fn task_tags(board: &Entity<Board>, cx: &VisualTestContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            board
                .task("a")
                .map(|task| task.tags.iter().map(|tag| tag.name.clone()).collect())
                .unwrap_or_default()
        })
    }

    #[test]
    fn opening_loads_the_tags_of_the_space_of_the_task() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = cx.add_window_view(|_, cx| TagPanel::new(cx));

        panel.update_in(cx, |panel, window, cx| {
            panel.open(board.clone(), "a", window, cx)
        });

        assert!(board.read_with(cx, |board, _| board.space_tags("7").is_some()));
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // parking runs that answer: what a pick does is read on the board before.
    #[test]
    fn picking_a_tag_gives_it_to_the_task_and_keeps_the_menu_open() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.toggle_at(1, cx));

        assert_eq!(task_tags(&board, cx), ["docs"]);
        assert!(panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn the_highlight_follows_the_tag_picked_to_the_top() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.toggle_at(2, cx));

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 0);
    }

    #[test]
    fn the_highlight_wraps_from_the_first_tag_to_the_last() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(HighlightPrevious);

        assert_eq!(panel.read_with(cx, |panel, _| panel.highlighted), 2);
    }
}
