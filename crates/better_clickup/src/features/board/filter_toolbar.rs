//! The second row of the header of each view of the open List: the search, the Assigned to me
//! switch, the Overdue toggle with how many Tasks it would keep, then how fresh the board is.
//! Both views show it alike, each with its own, bound to the Filter of the List.
//!
//! A view of its own, so that the frames of its switch sliding, of its search taking the
//! keyboard and of a control easing under the pointer draw the toolbar again and nothing around
//! it: the Board view lays it out cached. It draws again as the Filter or the board change only
//! when what it shows changed.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StyleRefinement, Styled as _, Subscription, Window, div, px, rgb,
};

use super::filter_search::{self, EscapeSearch, FilterSearch};
use super::state::{Board, BoardState, Freshness, Refreshed};
use super::updated_label::UpdatedLabel;
use crate::components::{HoverSurface, SearchField, SwitchTrack};
use crate::session::{Filter, change_filter};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const CONTROL_HEIGHT: f32 = 32.;
const ICON_SIZE: f32 = 15.;

/// What names the controls of one view's toolbar: both views are drawn at once while the dock
/// switches between them.
#[derive(Clone, Copy)]
pub struct ToolbarIds {
    pub search: &'static str,
    pub assigned_to_me: &'static str,
    /// The knob of the Assigned to me switch.
    pub assigned_to_me_knob: &'static str,
    pub overdue: &'static str,
}

pub struct FilterToolbar {
    ids: ToolbarIds,
    board: Entity<Board>,
    filter: Entity<Filter>,
    /// The search field, bound to the Filter of the List.
    search: FilterSearch,
    /// What the toolbar shows of the Filter and of the board, as of their last change.
    shown: Shown,
    /// The [`Board::content_revision`] the Overdue toggle last counted at; none once the Filter
    /// changed since.
    counted: Option<u64>,
    _filter_changed: Subscription,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
}

/// What the toolbar shows besides its search, which draws again on its own as it is typed in.
#[derive(PartialEq)]
struct Shown {
    assigned_to_me: bool,
    overdue_only: bool,
    /// How many Tasks the Filter would keep with Overdue on.
    overdue: usize,
    freshness: Freshness,
}

impl FilterToolbar {
    /// The toolbar of a view of the List of `board`, named by `ids`. Escape gives the keyboard
    /// back to `leave_to` once its search is empty.
    pub fn new(
        ids: ToolbarIds,
        board: Entity<Board>,
        leave_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = board.read(cx).filter().clone();
        let search = FilterSearch::new(&filter, leave_to, window, cx);
        let filter_changed = cx.observe(&filter, |toolbar, _, cx| {
            toolbar.counted = None;
            toolbar.show_again(cx);
        });
        let board_changed = cx.observe(&board, |toolbar, _, cx| toolbar.show_again(cx));
        // A Remote change notifies no observer.
        let board_refreshed = cx.subscribe(&board, |toolbar, _, refreshed: &Refreshed, cx| {
            if !refreshed.is_empty() {
                toolbar.show_again(cx);
            }
        });
        let shown = Shown {
            assigned_to_me: false,
            overdue_only: false,
            overdue: 0,
            freshness: Freshness::Never,
        };
        let mut toolbar = Self {
            ids,
            board,
            filter,
            search,
            shown,
            counted: None,
            _filter_changed: filter_changed,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        };
        toolbar.shown = toolbar.read_shown(cx);
        toolbar
    }

    /// Where the toolbar lies in the header: the whole width, as high as its controls. A cached
    /// view is laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().w_full().h(px(CONTROL_HEIGHT))
    }

    /// Puts the keyboard in the search.
    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.focus(window, cx);
    }

    /// Draws again as the clock moves on, so that "Updated … ago" stays true.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        self.show_again(cx);
    }

    /// Reads again what the toolbar shows, and draws again only when it changed.
    fn show_again(&mut self, cx: &mut Context<Self>) {
        let shown = self.read_shown(cx);
        if shown != self.shown {
            self.shown = shown;
            cx.notify();
        }
    }

    /// What the toolbar shows of the Filter and the board as they stand. The Overdue toggle
    /// counts again only once the board or the Filter changed, not as a drag or the open Task
    /// change the board.
    fn read_shown(&mut self, cx: &App) -> Shown {
        let board = self.board.read(cx);
        let filter = self.filter.read(cx);
        let revision = board.content_revision();
        let overdue = if self.counted == Some(revision) {
            self.shown.overdue
        } else {
            self.counted = Some(revision);
            match board.state() {
                BoardState::Loaded(content) => board.task_filter(cx).overdue_count(content),
                BoardState::Loading | BoardState::Failed(_) => 0,
            }
        };
        Shown {
            assigned_to_me: filter.assigned_to_me(),
            overdue_only: filter.overdue_only(),
            overdue,
            freshness: board.freshness(Instant::now()),
        }
    }
}

#[cfg(test)]
impl FilterToolbar {
    /// How many Tasks the Overdue toggle counts.
    pub(super) fn overdue_count(&self) -> usize {
        self.shown.overdue
    }

    /// What the search field shows.
    pub(super) fn search_text(&self, cx: &App) -> String {
        self.search.input().read(cx).value().to_string()
    }
}

impl Render for FilterToolbar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let search = self.search.input().clone();
        let leave_to = self.search.leave_to().clone();
        h_flex()
            .size_full()
            .items_center()
            .gap(px(6.))
            .child(search_field(self.ids.search, search, leave_to))
            .child(assigned_to_me_switch(
                self.ids,
                self.filter.clone(),
                self.shown.assigned_to_me,
            ))
            .child(overdue_toggle(
                self.ids.overdue,
                self.shown.overdue,
                self.filter.clone(),
                self.shown.overdue_only,
            ))
            .child(div().flex_1())
            .child(UpdatedLabel::new(&self.board))
    }
}

/// The search, where Escape empties the field, then gives the keyboard to `leave_to`.
fn search_field(
    id: &'static str,
    input: Entity<InputState>,
    leave_to: FocusHandle,
) -> impl IntoElement {
    let field = SearchField::new(id, &input);
    div()
        .flex_none()
        .key_context(filter_search::KEY_CONTEXT)
        .on_action(move |_: &EscapeSearch, window, cx| {
            filter_search::escape(&input, &leave_to, window, cx);
        })
        .child(field)
}

/// The switch, then "Assigned to me": while it is on, the Filter keeps the Tasks the
/// Authorized User is among the assignees of alone.
fn assigned_to_me_switch(ids: ToolbarIds, filter: Entity<Filter>, on: bool) -> impl IntoElement {
    let id = ids.assigned_to_me;
    HoverSurface::new(id, px(RADIUS_CONTROL))
        .debug_selector(move || id.to_owned())
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .on_click(move |_, _, cx| change_filter(&filter, cx, Filter::toggle_assigned_to_me))
        .child(SwitchTrack::new(ids.assigned_to_me_knob, on))
        .child("Assigned to me")
}

/// "Overdue" and how many Tasks it would keep, which keeps them alone while it is on, and looks
/// pressed then.
fn overdue_toggle(
    id: &'static str,
    count: usize,
    filter: Entity<Filter>,
    on: bool,
) -> impl IntoElement {
    let count = div()
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().danger))
        .child(count.to_string());
    HoverSurface::new(id, px(RADIUS_CONTROL))
        .debug_selector(move || id.to_owned())
        .when(on, |toggle| toggle.resting(rgb(colors().hover)))
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .on_click(move |_, _, cx| change_filter(&filter, cx, Filter::toggle_overdue))
        .child(Icon::new(IconName::Funnel).size(px(ICON_SIZE)))
        .child("Overdue")
        .child(count)
}
