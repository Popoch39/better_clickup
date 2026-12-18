//! What both views of the open List show once the Filter keeps none of its Tasks: that nothing
//! matches, and a button that clears the Filter. It rises in as the Filter leaves the last Task
//! out, and fades away as soon as it keeps one again. Laid over the place of the Tasks, it takes
//! the pointer only on its button, and is centred in the room the dock leaves above it.
//!
//! A view of its own, so that the frames of its motion draw the message again and nothing around
//! it: the Board view lays it out cached over the columns.

use gpui_kit::assets::IconName;
use gpui_kit::base::Presence;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Subscription, Window, div, px,
};

use super::dock::DOCK_CLEARANCE;
use super::state::{Board, BoardState, Refreshed};
use crate::components::{Button, ButtonKind, EmptyState};
use crate::session::{Filter, change_filter};
use crate::theme::motion::{self, LEAVE};

/// How far below its place the message starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

pub struct FilterEmpty {
    /// Keys the motion of the message and names its button, one per view: both views are drawn
    /// at once while the dock switches between them.
    id: &'static str,
    board: Entity<Board>,
    filter: Entity<Filter>,
    /// Whether the Filter keeps none of the Tasks of the loaded board, as of the last change of
    /// the board or of the Filter.
    shown: bool,
    /// The [`Board::content_revision`] it was last worked out at; none once the Filter changed
    /// since.
    weighed: Option<u64>,
    _filter_changed: Subscription,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
}

impl FilterEmpty {
    /// The message of a view of the List of `board`, named by `id`.
    pub fn new(id: &'static str, board: Entity<Board>, cx: &mut Context<Self>) -> Self {
        let filter = board.read(cx).filter().clone();
        let filter_changed = cx.observe(&filter, |empty, _, cx| {
            empty.weighed = None;
            empty.weigh(cx);
        });
        let board_changed = cx.observe(&board, |empty, _, cx| empty.weigh(cx));
        // A Remote change notifies no observer.
        let board_refreshed = cx.subscribe(&board, |empty, _, refreshed: &Refreshed, cx| {
            if !refreshed.is_empty() {
                empty.weigh(cx);
            }
        });
        let mut empty = Self {
            id,
            board,
            filter,
            shown: false,
            weighed: None,
            _filter_changed: filter_changed,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        };
        empty.weigh(cx);
        empty
    }

    /// Where the message lies: over the whole place of the Tasks. A cached view is laid out
    /// from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().absolute().inset_0()
    }

    /// Works out again whether the Filter keeps no Task, once the board or the Filter changed,
    /// and draws again when that changed.
    fn weigh(&mut self, cx: &mut Context<Self>) {
        let board = self.board.read(cx);
        let revision = board.content_revision();
        if self.weighed == Some(revision) {
            return;
        }
        self.weighed = Some(revision);
        let shown = match board.state() {
            BoardState::Loaded(content) => board.task_filter(cx).keeps_none(content),
            BoardState::Loading | BoardState::Failed(_) => false,
        };
        if shown != self.shown {
            self.shown = shown;
            cx.notify();
        }
    }
}

impl Render for FilterEmpty {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let presence = Presence::new(self.id, self.shown)
            .transition(motion::eased(LEAVE))
            .sample(window, cx);
        let layer = div().absolute().inset_0().pb(px(DOCK_CLEARANCE));
        if !presence.should_render() {
            return layer;
        }
        let progress = presence.progress;
        layer.child(
            div()
                .size_full()
                .relative()
                .top(px(RISE * (1. - progress)))
                .opacity(progress)
                .child(message(self.id, self.filter.clone())),
        )
    }
}

/// "No tasks match this filter", and the button that clears `filter`, named `id`.
fn message(id: &'static str, filter: Entity<Filter>) -> EmptyState {
    let clear = Button::new(id, ButtonKind::Outline, "Clear filter")
        .on_click(move |_, _, cx| change_filter(&filter, cx, Filter::clear));
    EmptyState::new(
        IconName::SearchX,
        "No tasks match this filter",
        "Try another search, or clear the filter to see every task.",
    )
    .action(div().debug_selector(move || id.to_owned()).child(clear))
}
