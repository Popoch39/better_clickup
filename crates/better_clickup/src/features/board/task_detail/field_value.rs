//! The value a Task holds in a Custom Field, read only, as the drawer and the sheet show it: text,
//! numbers and dates in the data face, picked options as pills in their colour, people as
//! avatars, a rating as stars and a progress as a bar.

use clickup::{FieldChoice, FieldValue};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, IntoElement as _, ParentElement as _, SharedString, Styled as _, div, px, rgb,
};
use jiff::civil::Date;

use crate::components::{AvatarStack, Pill, ProgressBar, status_dot};
use crate::features::board::due_date::{calendar_label, local_date};
use crate::format::number_label;
use crate::theme::palette::{colors, status_color};
use crate::theme::typography::Typography as _;

const AVATAR_SIDE: f32 = 24.;
/// The most avatars shown before a count of the others.
const AVATAR_LIMIT: usize = 5;
const STAR_SIZE: f32 = 14.;
const CHECK_SIZE: f32 = 15.;
const PROGRESS_WIDTH: f32 = 80.;
const PROGRESS_HEIGHT: f32 = 6.;

/// `value` as it shows on `today`.
pub fn field_value(value: &FieldValue, today: Date) -> AnyElement {
    match value {
        FieldValue::Text(text) => text_value(text.clone()),
        FieldValue::Number(number) => data_value(number_label(*number)),
        FieldValue::Money { amount, currency } => data_value(money_label(*amount, currency)),
        FieldValue::Choices(choices) => choices_value(choices),
        FieldValue::Date(instant) => {
            let label = local_date(*instant).map(|day| calendar_label(day, today));
            data_value(label.unwrap_or_default())
        }
        FieldValue::Checkbox(ticked) => checkbox_value(*ticked),
        FieldValue::People(people) => AvatarStack::new(people, px(AVATAR_SIDE))
            .limit(AVATAR_LIMIT)
            .into_any_element(),
        FieldValue::Rating { given, out_of } => rating_value(*given, *out_of),
        FieldValue::Progress(percent) => progress_value(*percent),
    }
}

/// An amount with two decimals and the code of its currency: "1250.00 EUR".
fn money_label(amount: f64, currency: &str) -> String {
    if currency.is_empty() {
        format!("{amount:.2}")
    } else {
        format!("{amount:.2} {currency}")
    }
}

fn text_value(text: String) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .child(SharedString::from(text))
        .into_any_element()
}

fn data_value(text: String) -> AnyElement {
    div()
        .data_font()
        .child(SharedString::from(text))
        .into_any_element()
}

/// The options picked, each a pill led by a dot of its colour.
fn choices_value(choices: &[FieldChoice]) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap(px(4.))
        .children(choices.iter().map(|choice| {
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(status_dot(status_color(choice.color.as_deref())))
                .child(Pill::new(choice.name.clone()))
        }))
        .into_any_element()
}

fn checkbox_value(ticked: bool) -> AnyElement {
    let (icon, color, word) = if ticked {
        (IconName::SquareCheck, colors().accent, "Yes")
    } else {
        (IconName::Square, colors().muted, "No")
    };
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(Icon::new(icon).size(px(CHECK_SIZE)).text_color(rgb(color)))
        .child(word)
        .into_any_element()
}

/// The marks given in the colour of the accent, the others faint.
fn rating_value(given: u32, out_of: u32) -> AnyElement {
    h_flex()
        .items_center()
        .gap(px(2.))
        .children((0..out_of).map(|mark| {
            let color = if mark < given {
                colors().accent
            } else {
                colors().border_strong
            };
            Icon::new(IconName::Star)
                .size(px(STAR_SIZE))
                .text_color(rgb(color))
        }))
        .into_any_element()
}

fn progress_value(percent: f64) -> AnyElement {
    let fraction = (percent / 100.) as f32;
    h_flex()
        .items_center()
        .gap(px(8.))
        .child(
            ProgressBar::filled(fraction)
                .w(px(PROGRESS_WIDTH))
                .h(px(PROGRESS_HEIGHT)),
        )
        .child(
            div()
                .data_font()
                .child(format!("{}%", number_label(percent.round()))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_reads_with_two_decimals_and_its_currency() {
        assert_eq!(money_label(1250., "EUR"), "1250.00 EUR");
    }

    #[test]
    fn money_without_currency_reads_alone() {
        assert_eq!(money_label(3.5, ""), "3.50");
    }
}
