//! The calendar of the date picker: the month and the buttons that leaf through the months, the
//! days of the week, and six weeks of days. A new month slides in from the side it comes from.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    Div, ElementId, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, px, rgb,
};

use super::day_cell::{CELL_HEIGHT, CELL_WIDTH, DayCell, DayLook};
use super::month::{DAYS_SHOWN, WEEKDAYS};
use super::panel::{DatesPanel, PanelState};
use crate::components::HoverSurface;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::switch_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const PADDING: f32 = 12.;
const HEADER_HEIGHT: f32 = 30.;
const WEEKDAYS_HEIGHT: f32 = 26.;
const WEEKS: usize = DAYS_SHOWN / 7;
/// The calendar, padding included.
pub const CALENDAR_WIDTH: f32 = 7. * CELL_WIDTH + 2. * PADDING;
pub const CALENDAR_HEIGHT: f32 =
    2. * PADDING + HEADER_HEIGHT + WEEKDAYS_HEIGHT + WEEKS as f32 * CELL_HEIGHT;
const TITLE_SIZE: f32 = 15.;
const WEEKDAY_SIZE: f32 = 11.;
const NAV_SIDE: f32 = 28.;
const NAV_ICON_SIZE: f32 = 16.;
/// How far a month slides in from, towards the side it comes from.
const MONTH_SHIFT: f32 = 14.;

pub(super) fn calendar(state: &PanelState, panel: &Entity<DatesPanel>) -> Div {
    v_flex()
        .flex_none()
        .w(px(CALENDAR_WIDTH))
        .h_full()
        .p(px(PADDING))
        .child(header(state, panel))
        .child(weekdays())
        .child(weeks(state, panel))
}

/// The month and its year, then the buttons to the month before, today and the month after.
fn header(state: &PanelState, panel: &Entity<DatesPanel>) -> Div {
    let title = h_flex()
        .gap(px(6.))
        .display_font()
        .text_size(px(TITLE_SIZE))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(state.month.name())),
        )
        .child(
            div()
                .text_color(rgb(colors().muted))
                .child(SharedString::from(state.month.year().to_string())),
        );
    let title = switch_in(
        title,
        month_id("date-month-title", state),
        MONTH_SHIFT * state.month_step as f32,
    );
    let today = panel.clone();
    let today_button = HoverSurface::new("date-month-today", px(RADIUS_SMALL))
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .h(px(NAV_SIDE))
        .px(px(9.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| today.update(cx, |panel, cx| panel.show_today(cx)))
        .child("Today");
    h_flex()
        .flex_none()
        .h(px(HEADER_HEIGHT))
        .items_center()
        .pl(px(6.))
        .child(div().flex_1().child(title))
        .child(month_button(
            "date-month-previous",
            IconName::ChevronLeft,
            -1,
            panel,
        ))
        .child(today_button)
        .child(month_button(
            "date-month-next",
            IconName::ChevronRight,
            1,
            panel,
        ))
}

/// A round button that shows the month `months` away.
fn month_button(
    id: &'static str,
    icon: IconName,
    months: i32,
    panel: &Entity<DatesPanel>,
) -> HoverSurface {
    let panel = panel.clone();
    HoverSurface::new(id, px(NAV_SIDE / 2.))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .items_center()
        .justify_center()
        .size(px(NAV_SIDE))
        .on_click(move |_, _, cx| panel.update(cx, |panel, cx| panel.step_month(months, cx)))
        .child(Icon::new(icon).size(px(NAV_ICON_SIZE)))
}

/// The initials of the days of the week, over their columns.
fn weekdays() -> Div {
    h_flex()
        .flex_none()
        .h(px(WEEKDAYS_HEIGHT))
        .items_center()
        .text_size(px(WEEKDAY_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().muted))
        .children(WEEKDAYS.map(|weekday| {
            div()
                .w(px(CELL_WIDTH))
                .flex()
                .justify_center()
                .child(weekday)
        }))
}

/// The six weeks of the month, sliding in as the month changes.
fn weeks(state: &PanelState, panel: &Entity<DatesPanel>) -> impl IntoElement {
    let mut days = state.month.days();
    let weeks = (0..WEEKS).map(|_| {
        h_flex().children(
            days.by_ref()
                .take(7)
                .enumerate()
                .map(|(column, day)| DayCell::new(day, DayLook::of(day, column, state), panel)),
        )
    });
    switch_in(
        v_flex().children(weeks.collect::<Vec<_>>()),
        month_id("date-month-days", state),
        MONTH_SHIFT * state.month_step as f32,
    )
}

/// The key of what changes with the month, so that a new month plays its entrance.
fn month_id(name: &'static str, state: &PanelState) -> ElementId {
    ElementId::NamedInteger(
        name.into(),
        u64::try_from(state.month.key()).unwrap_or_default(),
    )
}
