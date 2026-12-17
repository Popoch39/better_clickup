//! The foot of the date picker: how long the Task takes, or what to pick next, and the keys that
//! drive the picker.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AnimationElement, Div, ElementId, FontWeight, ParentElement as _, SharedString, Styled as _,
    div, px, rgb,
};

use super::day_range::{DateSlot, length_label};
use super::month::day_key;
use super::panel::PanelState;
use super::surface::DIVIDER;
use crate::components::KeyCap;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

pub const FOOTER_HEIGHT: f32 = 38.;

pub(super) fn footer(state: &PanelState) -> Div {
    h_flex()
        .flex_none()
        .h(px(FOOTER_HEIGHT))
        .items_center()
        .gap(px(14.))
        .px(px(14.))
        // gpui clips to a rectangle: the tint follows the bottom corners of the panel itself.
        .rounded_b(px(RADIUS_PANEL - DIVIDER))
        .bg(rgb(colors().footer))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(summary(state))
        .child(div().flex_1())
        .child(key_hint("Tab", "Start / due"))
        .child(key_hint("\u{21b5}", "Pick"))
}

/// How long the Task takes once it has both dates, in the display face as the design writes
/// numbers, else what to pick: faded in as it changes.
fn summary(state: &PanelState) -> AnimationElement<Div> {
    match state.range.span() {
        Some(span) => {
            let length = div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().ink))
                .child(SharedString::from(length_label(span).unwrap_or_default()));
            // Two days of at most eight digits each.
            let key = day_key(span.0) * 100_000_000 + day_key(span.1);
            fade_in(length, ElementId::NamedInteger("date-length".into(), key))
        }
        None => {
            let (key, prompt) = match state.slot {
                DateSlot::Start => (0, "Pick a start date"),
                DateSlot::Due => (1, "Pick a due date"),
            };
            fade_in(
                div().child(prompt),
                ElementId::NamedInteger("date-prompt".into(), key),
            )
        }
    }
}

/// A key and what it does.
fn key_hint(key: &'static str, action: &'static str) -> Div {
    h_flex()
        .gap(px(6.))
        .items_center()
        .child(KeyCap::new(key).outlined())
        .child(action)
}
