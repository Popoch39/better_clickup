//! The second row of the header of each view of the open List: the search, the Assigned to me
//! switch, the Overdue toggle with how many Tasks it would keep, then how fresh the board is. Both views show it alike, each
//! with its own field, bound to the Filter of the List.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Styled as _, Window, div, px, rgb,
};

use super::filter_search::{self, EscapeSearch, FilterSearch};
use super::state::Board;
use super::updated_label::UpdatedLabel;
use crate::components::{HoverSurface, SearchField, SwitchTrack};
use crate::session::Filter;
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

#[derive(IntoElement)]
pub struct FilterToolbar {
    ids: ToolbarIds,
    search: Entity<InputState>,
    /// What takes the keyboard back as Escape leaves the empty search.
    leave_to: FocusHandle,
    board: Entity<Board>,
    /// How many Tasks the Filter would keep with Overdue on.
    overdue: usize,
}

impl FilterToolbar {
    pub fn new(
        ids: ToolbarIds,
        search: &FilterSearch,
        board: &Entity<Board>,
        overdue: usize,
    ) -> Self {
        Self {
            ids,
            search: search.input().clone(),
            leave_to: search.leave_to().clone(),
            board: board.clone(),
            overdue,
        }
    }
}

impl RenderOnce for FilterToolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let filter = self.board.read(cx).filter().clone();
        h_flex()
            .items_center()
            .gap(px(6.))
            .child(search_field(self.ids.search, self.search, self.leave_to))
            .child(assigned_to_me_switch(self.ids, filter.clone(), cx))
            .child(overdue_toggle(self.ids.overdue, self.overdue, filter, cx))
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
fn assigned_to_me_switch(ids: ToolbarIds, filter: Entity<Filter>, cx: &App) -> impl IntoElement {
    let id = ids.assigned_to_me;
    let on = filter.read(cx).assigned_to_me();
    HoverSurface::new(id, px(RADIUS_CONTROL))
        .debug_selector(move || id.to_owned())
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.))
        .on_click(move |_, _, cx| {
            filter.update(cx, |filter, cx| {
                filter.toggle_assigned_to_me();
                cx.notify();
            });
        })
        .child(SwitchTrack::new(ids.assigned_to_me_knob, on))
        .child("Assigned to me")
}

/// "Overdue" and how many Tasks it would keep, which keeps them alone while it is on, and looks
/// pressed then.
fn overdue_toggle(
    id: &'static str,
    count: usize,
    filter: Entity<Filter>,
    cx: &App,
) -> impl IntoElement {
    let on = filter.read(cx).overdue_only();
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
        .on_click(move |_, _, cx| {
            filter.update(cx, |filter, cx| {
                filter.toggle_overdue();
                cx.notify();
            });
        })
        .child(Icon::new(IconName::Funnel).size(px(ICON_SIZE)))
        .child("Overdue")
        .child(count)
}
