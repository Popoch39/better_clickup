//! The days the date picker offers in one click, down its left side: hovering one previews it on
//! the calendar, the one the date being set falls on stands out. Under them, a way to clear both
//! dates.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Div, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use super::month::{QuickPick, quick_pick_hint, quick_picks as picks_from};
use super::panel::{DatesPanel, PanelState};
use crate::components::HoverSurface;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The column of the quick picks.
pub const QUICK_PICKS_WIDTH: f32 = 152.;
const PADDING: f32 = 8.;
const ROW_HEIGHT: f32 = 32.;

pub(super) fn quick_picks(state: &PanelState, panel: &Entity<DatesPanel>) -> Div {
    let current = state.range.get(state.slot);
    let has_dates = state.range.start.is_some() || state.range.due.is_some();
    v_flex()
        .flex_none()
        .w(px(QUICK_PICKS_WIDTH))
        .h_full()
        .p(px(PADDING))
        .gap(px(2.))
        .children(
            picks_from(state.today)
                .into_iter()
                .enumerate()
                .map(|(place, pick)| {
                    quick_pick_row(place, pick, current == Some(pick.day), state, panel)
                }),
        )
        .child(div().flex_1())
        .when(has_dates, |column| column.child(clear_row(panel)))
}

/// A quick pick: its name, and its day in short. Hovering it previews its day.
fn quick_pick_row(
    place: usize,
    pick: QuickPick,
    current: bool,
    state: &PanelState,
    panel: &Entity<DatesPanel>,
) -> impl IntoElement {
    let QuickPick { label, day } = pick;
    let hint = SharedString::from(quick_pick_hint(day, state.today));
    let (hovered, picked) = (panel.clone(), panel.clone());
    let row = HoverSurface::new(
        ElementId::named_usize("date-quick-pick", place),
        px(RADIUS_ROW),
    )
    .foreground(rgb(if current {
        colors().accent
    } else {
        colors().text_strong
    }))
    .flex()
    .items_center()
    .justify_between()
    .gap(px(8.))
    .h(px(ROW_HEIGHT))
    .px(px(10.))
    .font_weight(if current {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    })
    .on_click(move |_, _, cx| picked.update(cx, |panel, cx| panel.pick(day, cx)))
    .child(label)
    .child(
        div()
            .text_size(px(SMALL_TEXT_SIZE))
            .font_weight(FontWeight::NORMAL)
            .text_color(rgb(colors().muted))
            .child(hint),
    );
    div()
        .id(ElementId::named_usize("date-quick-pick-hover", place))
        .on_hover(move |now, _, cx| {
            hovered.update(cx, |panel, cx| panel.hover(day, *now, cx));
        })
        .child(row)
}

/// The row that clears both dates.
fn clear_row(panel: &Entity<DatesPanel>) -> HoverSurface {
    let panel = panel.clone();
    HoverSurface::new("date-clear-all", px(RADIUS_ROW))
        .foreground(rgb(colors().muted))
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .px(px(10.))
        .on_click(move |_, _, cx| panel.update(cx, |panel, cx| panel.clear_all(cx)))
        .child(h_flex().child("Remove dates"))
}
