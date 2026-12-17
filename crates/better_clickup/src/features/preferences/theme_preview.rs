//! A small picture of a Theme: the window, the sidebar, a board and the dock in miniature, drawn
//! in the colours of that Theme whichever one the interface draws in now. A few plain blocks,
//! drawn once per render of the page.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, relative, rgb};

use crate::theme::Theme;
use crate::theme::palette::Palette;

/// How many cards each column of the miniature board holds.
const COLUMN_CARDS: [usize; 3] = [3, 2, 1];
const MARGIN: f32 = 8.;
const GAP: f32 = 5.;
const SIDEBAR_WIDTH: f32 = 30.;
const PANEL_RADIUS: f32 = 6.;
const CARD_HEIGHT: f32 = 12.;
const CARD_RADIUS: f32 = 3.;
const LINE_HEIGHT: f32 = 3.;
const DOCK_SIZE: (f32, f32) = (46., 12.);
const DOCK_PILL_WIDTH: f32 = 16.;
const DOCK_INSET: f32 = 2.;

/// The picture of `theme`, filling the place it is given.
pub(super) fn theme_preview(theme: Theme) -> Div {
    let palette = theme.palette();
    div()
        .relative()
        .size_full()
        .bg(rgb(palette.background))
        .child(sidebar(palette))
        .child(board(palette))
        .child(dock(palette))
}

/// The sidebar down the left, a few lines of names on its surface.
fn sidebar(palette: &Palette) -> Div {
    v_flex()
        .absolute()
        .top(px(MARGIN))
        .left(px(MARGIN))
        .bottom(px(MARGIN))
        .w(px(SIDEBAR_WIDTH))
        .p(px(GAP))
        .gap(px(GAP))
        .rounded(px(PANEL_RADIUS))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.border))
        .child(line(palette.ink, 0.8))
        .child(line(palette.accent, 0.6))
        .child(line(palette.muted, 0.9))
        .child(line(palette.muted, 0.7))
}

/// Status columns in their wells, holding cards; the first card is ringed as the open one.
fn board(palette: &Palette) -> Div {
    h_flex()
        .absolute()
        .top(px(MARGIN))
        .left(px(MARGIN + SIDEBAR_WIDTH + GAP))
        .right(px(MARGIN))
        .bottom_0()
        .items_start()
        .gap(px(GAP))
        .children(COLUMN_CARDS.iter().enumerate().map(|(column, &cards)| {
            v_flex()
                .flex_1()
                .p(px(3.))
                .gap(px(3.))
                .rounded(px(PANEL_RADIUS))
                .bg(rgb(palette.column))
                .children((0..cards).map(|card| {
                    let open = column == 0 && card == 0;
                    sample_card(palette, open)
                }))
        }))
}

/// One card of the board, ringed in the accent when `open`.
fn sample_card(palette: &Palette, open: bool) -> Div {
    let edge = if open { palette.accent } else { palette.border };
    v_flex()
        .h(px(CARD_HEIGHT))
        .justify_center()
        .px(px(3.))
        .rounded(px(CARD_RADIUS))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(edge))
        .child(line(palette.text_strong, 0.7))
}

/// The dock floating over the bottom of the board, its pill under the current view.
fn dock(palette: &Palette) -> Div {
    let (width, height) = DOCK_SIZE;
    let toolbar = h_flex()
        .w(px(width))
        .h(px(height))
        .p(px(DOCK_INSET))
        .gap(px(DOCK_INSET))
        .rounded_full()
        .bg(rgb(palette.ink_panel))
        .child(
            div()
                .w(px(DOCK_PILL_WIDTH))
                .h_full()
                .rounded_full()
                .bg(rgb(palette.dock_pill)),
        )
        .child(div().flex_1())
        .child(
            div()
                .size(px(height - 2. * DOCK_INSET))
                .rounded_full()
                .bg(rgb(palette.accent)),
        );
    h_flex()
        .absolute()
        .left(px(MARGIN + SIDEBAR_WIDTH))
        .right_0()
        .bottom(px(MARGIN))
        .justify_center()
        .child(toolbar)
}

/// A line of text in miniature, `width` of the place it is given.
fn line(color: u32, width: f32) -> Div {
    div()
        .w(relative(width))
        .h(px(LINE_HEIGHT))
        .rounded_full()
        .bg(rgb(color))
}
