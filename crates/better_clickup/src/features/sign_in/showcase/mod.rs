//! The ink panel beside the sign-in form: what the app is for, over a sample board whose columns
//! and cards rise in one after the other, the last card landing from the column before. A view of
//! its own, which the sign-in screen caches: a card lifting under the pointer draws the panel
//! again, not the form.

mod card;
mod landing;
mod sample_board;

use std::time::Duration;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Animation, AnyElement, Context, Div, FontWeight, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Window, div, px, relative, rgb,
};

use self::card::ShowcaseCard;
use self::landing::landing_frame;
use self::sample_board::{SAMPLE_BOARD, SampleCard, SampleColumn};
use crate::components::ClickUpMark;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_PANEL};
use crate::theme::motion::{Entrance, delayed, enter};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// How much wider the panel grows than the form.
const GROW: f32 = 1.25;
const PADDING: f32 = 40.;
const GAP: f32 = 32.;
const PITCH_MAX_WIDTH: f32 = 420.;
const PITCH_SIZE: f32 = 30.;
const PITCH_LINE_HEIGHT: f32 = 1.15;
const COLUMNS_GAP: f32 = 12.;
const COLUMN_PADDING: f32 = 12.;
const COLUMN_GAP: f32 = 8.;
const COLUMN_HEADER_HEIGHT: f32 = 24.;
const STATUS_DOT: f32 = 8.;
/// How far the board sits off the bottom left of the panel, so that it runs off its edges.
const BOARD_OFFSET: f32 = 24.;

/// The pitch rises in a beat after the form's brand; each column then a beat after the last, and
/// each card a beat after the one above it.
const RISE: f32 = 14.;
const RISE_DURATION: Duration = Duration::from_millis(320);
const PITCH_DELAY_MS: u64 = 80;
const COLUMN_DELAY_MS: u64 = 160;
const CARD_DELAY_MS: u64 = 240;
const COLUMN_STAGGER_MS: u64 = 70;
const CARD_STAGGER_MS: u64 = 50;
/// The card of the last column lands once the rest has risen.
const LANDING_DELAY: Duration = Duration::from_millis(900);
const LANDING_DURATION: Duration = Duration::from_millis(600);

pub(super) struct Showcase;

impl Showcase {
    pub(super) fn new(_: &mut Context<Self>) -> Self {
        Self
    }

    /// Where the panel lies on the screen: a larger share of its width than the form, as high as
    /// it is. A cached view is laid out from this style, not from its content.
    pub(super) fn layout() -> StyleRefinement {
        let mut style = StyleRefinement::default().flex_1().min_w_0().h_full();
        style.flex_grow = Some(GROW);
        style
    }
}

impl Render for Showcase {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .justify_between()
            .gap(px(GAP))
            .p(px(PADDING))
            .overflow_hidden()
            .rounded(px(RADIUS_PANEL))
            .bg(rgb(colors().ink_panel))
            .text_color(rgb(colors().on_ink_panel))
            .child(enter(
                pitch(),
                "showcase-pitch",
                Entrance::rise(RISE, RISE_DURATION, PITCH_DELAY_MS),
            ))
            .child(board())
    }
}

/// What the app is for, under the name of the sample board.
fn pitch() -> Div {
    let label = h_flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().on_ink_muted))
        .child(ClickUpMark::new(16.))
        .child("Sprint 14 \u{00B7} Board");
    let line = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(PITCH_SIZE))
        .line_height(relative(PITCH_LINE_HEIGHT))
        .child("Your ClickUp boards, at the speed of a native app.");
    v_flex()
        .gap(px(12.))
        .max_w(px(PITCH_MAX_WIDTH))
        .child(label)
        .child(line)
}

/// The columns of the sample board, set off the bottom left of the panel.
fn board() -> Div {
    let last = SAMPLE_BOARD.len() - 1;
    h_flex()
        .relative()
        .top(px(BOARD_OFFSET))
        .left(px(BOARD_OFFSET))
        .items_start()
        .gap(px(COLUMNS_GAP))
        .children(
            SAMPLE_BOARD
                .iter()
                .enumerate()
                .map(|(index, column)| sample_column(column, index, index == last)),
        )
}

/// A column, which rises in after the one before it. Its cards rise in after it, except the card
/// of the `last` column, which lands.
fn sample_column(column: &'static SampleColumn, index: usize, last: bool) -> AnyElement {
    let stagger = COLUMN_STAGGER_MS * index as u64;
    let cards = column.cards.iter().enumerate().map(|(row, card)| {
        if last {
            landing_card(card)
        } else {
            let delay = CARD_DELAY_MS + stagger + CARD_STAGGER_MS * row as u64;
            enter(
                div().child(ShowcaseCard::new(card)),
                card.name,
                Entrance::rise(RISE, RISE_DURATION, delay),
            )
            .into_any_element()
        }
    });
    let body = v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(COLUMN_GAP))
        .p(px(COLUMN_PADDING))
        .rounded(px(RADIUS_PANEL))
        .bg(rgb(colors().ink_column))
        .child(column_header(column))
        .children(cards);
    enter(
        body,
        column.name,
        Entrance::rise(RISE, RISE_DURATION, COLUMN_DELAY_MS + stagger),
    )
    .into_any_element()
}

/// The Status dot, the name and the count of a column.
fn column_header(column: &SampleColumn) -> Div {
    h_flex()
        .items_center()
        .gap(px(8.))
        .h(px(COLUMN_HEADER_HEIGHT))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().on_ink_strong))
        .child(
            div()
                .flex_none()
                .size(px(STATUS_DOT))
                .rounded_full()
                .bg(rgb((column.dot)(colors()))),
        )
        .child(column.name)
        .child(
            div()
                .ml_auto()
                .display_font()
                .text_color(rgb(colors().status_fallback))
                .child(column.count),
        )
}

/// A card that lands from the column before, once the rest of the board has risen.
fn landing_card(card: &'static SampleCard) -> AnyElement {
    let landing = Animation::new(LANDING_DURATION);
    delayed(
        div()
            .rounded(px(RADIUS_CARD))
            .child(ShowcaseCard::new(card)),
        card.name,
        LANDING_DELAY,
        landing,
        |card, progress| {
            let frame = landing_frame(progress);
            card.relative()
                .left(relative(frame.x))
                .top(px(frame.y))
                .opacity(frame.opacity)
        },
    )
    .into_any_element()
}
