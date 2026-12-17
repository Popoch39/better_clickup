//! A day of the calendar of the date picker. The start and the due date are accent discs that pop
//! into place; the days between lie on a soft band, which also previews the span the day under
//! the pointer would make. Today is in the accent, with a dot under it.

use gpui_kit::base::{Transition, transition};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, relative, rgb,
};
use jiff::civil::Date;

use super::day_range::{Band, band};
use super::month::day_key;
use super::panel::{DatesPanel, PanelState};
use crate::theme::motion::{POP, SLOW, ease_control};
use crate::theme::palette::colors;
use crate::theme::typography::{TEXT_SIZE, Typography as _};

pub const CELL_WIDTH: f32 = 36.;
pub const CELL_HEIGHT: f32 = 36.;
/// The disc of a day, and the height of the band, which runs into the discs at its ends.
const DISC: f32 = 30.;
/// The disc of a day picked starts this much of its size as it pops in.
const DISC_START: f32 = 0.5;
/// How strong the accent of the band is, and of the band of a span only previewed.
const BAND_ALPHA: f32 = 0.14;
const PREVIEW_STRENGTH: f32 = 0.55;
/// The width of the ring around the day under the keyboard.
const RING_WIDTH: f32 = 2.;
const TODAY_DOT: f32 = 4.;
const TODAY_DOT_BOTTOM: f32 = 5.;

/// How a day shows, from the dates of the Task and what the pointer and the keyboard are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayLook {
    in_month: bool,
    is_today: bool,
    /// Whether the day is the start or the due date.
    picked: bool,
    band: Band,
    /// Whether the band is the span the day under the pointer would make, not the dates set.
    preview: bool,
    hovered: bool,
    /// Whether the keyboard is on the day.
    cursor: bool,
    /// The column of the day, Monday first: the band rounds off at the edges of a week.
    column: usize,
}

impl DayLook {
    pub fn of(day: Date, column: usize, state: &PanelState) -> Self {
        let range = state.range;
        let preview = state
            .hovered
            .and_then(|hovered| range.preview(state.slot, hovered));
        let span = preview.or(range.span());
        Self {
            in_month: state.month.contains(day),
            is_today: day == state.today,
            picked: range.start == Some(day) || range.due == Some(day),
            band: span.map_or(Band::None, |span| band(span, day)),
            preview: preview.is_some(),
            hovered: state.hovered == Some(day),
            cursor: state.cursor == Some(day),
            column,
        }
    }

    fn text_color(self) -> Hsla {
        let hex = if self.picked {
            colors().on_accent
        } else if self.is_today {
            colors().accent
        } else if self.in_month {
            colors().ink
        } else {
            colors().muted
        };
        rgb(hex).into()
    }

    /// How strong the band is: full across the dates set, softer across a preview.
    fn band_strength(self) -> f32 {
        match (self.band, self.preview) {
            (Band::None, _) => 0.,
            (_, true) => PREVIEW_STRENGTH,
            (_, false) => 1.,
        }
    }
}

#[derive(IntoElement)]
pub struct DayCell {
    day: Date,
    look: DayLook,
    panel: Entity<DatesPanel>,
}

impl DayCell {
    pub fn new(day: Date, look: DayLook, panel: &Entity<DatesPanel>) -> Self {
        Self {
            day,
            look,
            panel: panel.clone(),
        }
    }
}

impl RenderOnce for DayCell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { day, look, panel } = self;
        let id = ElementId::NamedInteger("date-day".into(), day_key(day));
        let band_strength = ease_control((id.clone(), "band"), look.band_strength(), window, cx);
        let picked = transition(
            (id.clone(), "picked"),
            if look.picked { 1. } else { 0. },
            Transition::new(SLOW).easing(POP),
            window,
            cx,
        );
        let hover = ease_control(
            (id.clone(), "hover"),
            if look.hovered && !look.picked { 1. } else { 0. },
            window,
            cx,
        );
        let ring = ease_control(
            (id.clone(), "ring"),
            if look.cursor { 1. } else { 0. },
            window,
            cx,
        );
        let text = ease_control((id.clone(), "text"), look.text_color(), window, cx);
        let hover_panel = panel.clone();
        div()
            .id(id)
            .relative()
            .flex_none()
            .w(px(CELL_WIDTH))
            .h(px(CELL_HEIGHT))
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                hover_panel.update(cx, |panel, cx| panel.hover(day, *hovered, cx));
            })
            .on_click(move |_, _, cx| panel.update(cx, |panel, cx| panel.pick(day, cx)))
            .when(band_strength > 0., |cell| {
                cell.child(band_layer(look, band_strength))
            })
            .when(hover > 0., |cell| cell.child(hover_disc(hover)))
            .when(picked > 0., |cell| cell.child(picked_disc(picked)))
            .when(ring > 0., |cell| cell.child(ring_layer(ring)))
            .child(number(day, look, text))
    }
}

/// The band behind the day, as strong as `strength`: through it, out of it to the right from the
/// first day, into it from the left to the last. It rounds off at the edges of a week. A band
/// fading out after the span left the day runs through it.
fn band_layer(look: DayLook, strength: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    let radius = px(DISC / 2.);
    let layer = div()
        .absolute()
        .top(px((CELL_HEIGHT - DISC) / 2.))
        .h(px(DISC))
        .bg(accent.opacity(BAND_ALPHA * strength));
    let layer = match look.band {
        Band::From => layer.left(relative(0.5)).right_0(),
        Band::To => layer.left_0().right(relative(0.5)),
        Band::Through | Band::None => layer.left_0().right_0(),
    };
    layer
        .when(look.column == 0 && look.band != Band::From, |layer| {
            layer.left(px((CELL_WIDTH - DISC) / 2.)).rounded_l(radius)
        })
        .when(look.column == 6 && look.band != Band::To, |layer| {
            layer.right(px((CELL_WIDTH - DISC) / 2.)).rounded_r(radius)
        })
}

/// A disc `size` wide at the centre of the cell.
fn disc(size: f32) -> Div {
    div()
        .absolute()
        .left(px((CELL_WIDTH - size) / 2.))
        .top(px((CELL_HEIGHT - size) / 2.))
        .size(px(size))
        .rounded_full()
}

/// The soft disc of the day under the pointer, as far as it has eased in.
fn hover_disc(hover: f32) -> Div {
    let fill: Hsla = rgb(colors().hover).into();
    disc(DISC).bg(fill.opacity(hover))
}

/// The accent disc of a date picked, growing from half its size with a little overshoot as
/// `picked` goes from 0 to 1.
fn picked_disc(picked: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    let size = DISC * (DISC_START + (1. - DISC_START) * picked);
    disc(size).bg(accent.opacity(picked.clamp(0., 1.)))
}

/// The accent ring around the day the keyboard is on, as far as it has eased in.
fn ring_layer(ring: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    disc(DISC + 2. * RING_WIDTH)
        .border(px(RING_WIDTH))
        .border_color(accent.opacity(ring))
}

/// The numbers of the days of a month, written once.
const DAY_NUMBERS: [&str; 31] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
];

fn day_number(day: Date) -> SharedString {
    let index = usize::try_from(day.day() - 1).unwrap_or_default();
    SharedString::new_static(DAY_NUMBERS.get(index).copied().unwrap_or_default())
}

/// The number of the day, and the dot under today.
fn number(day: Date, look: DayLook, color: Hsla) -> Div {
    let weight = if look.picked {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::MEDIUM
    };
    let dot = look.is_today.then(|| {
        let dot_color = if look.picked {
            colors().on_accent
        } else {
            colors().accent
        };
        div()
            .absolute()
            .bottom(px(TODAY_DOT_BOTTOM))
            .left(px((CELL_WIDTH - TODAY_DOT) / 2.))
            .size(px(TODAY_DOT))
            .rounded_full()
            .bg(rgb(dot_color))
    });
    div()
        .relative()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .display_font()
        .text_size(px(TEXT_SIZE))
        .font_weight(weight)
        .text_color(color)
        .child(day_number(day))
        .children(dot)
}
