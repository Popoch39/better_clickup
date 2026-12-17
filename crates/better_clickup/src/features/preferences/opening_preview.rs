//! A small picture of where a Task opens: a board in miniature, with the drawer over its right or
//! the sheet over it, dimmed. A few plain blocks, drawn once per render of the page.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{Div, Hsla, ParentElement as _, Styled as _, div, px, relative, rgb};

use crate::preferences::TaskOpening;
use crate::theme::metrics::resting_shadow;
use crate::theme::palette::colors;

/// How many cards each column of the miniature board holds.
const COLUMN_CARDS: [usize; 4] = [3, 2, 3, 1];
const MARGIN: f32 = 10.;
const GAP: f32 = 6.;
const CARD_HEIGHT: f32 = 18.;
const CARD_RADIUS: f32 = 3.;
const PANEL_RADIUS: f32 = 6.;
const LINE_HEIGHT: f32 = 5.;
/// How much of the miniature the drawer covers, at its right.
const DRAWER_WIDTH: f32 = 0.38;
/// How much of the miniature the sheet covers, at its centre.
const SHEET_SIZE: (f32, f32) = (0.56, 0.8);
/// How much the scrim under the sheet darkens the board.
const SCRIM_OPACITY: f32 = 0.32;

/// The picture of `opening`, filling the place it is given.
pub(super) fn opening_preview(opening: TaskOpening) -> Div {
    let board = div().relative().size_full().child(board());
    match opening {
        TaskOpening::Drawer => board.child(drawer()),
        TaskOpening::Sheet => board.child(scrim()).child(sheet()),
    }
}

/// Columns of white cards on the well of the board.
fn board() -> Div {
    h_flex()
        .absolute()
        .top(px(MARGIN))
        .left(px(MARGIN))
        .right(px(MARGIN))
        .bottom_0()
        .gap(px(GAP))
        .children(COLUMN_CARDS.iter().map(|&cards| {
            v_flex().flex_1().gap(px(GAP)).children((0..cards).map(|_| {
                div()
                    .h(px(CARD_HEIGHT))
                    .rounded(px(CARD_RADIUS))
                    .bg(rgb(colors().surface))
            }))
        }))
}

/// A few lines of a panel, the widths of a title and of text.
fn lines(widths: &[f32]) -> Div {
    v_flex()
        .gap(px(GAP - 1.))
        .children(widths.iter().map(|&width| {
            div()
                .w(relative(width))
                .h(px(LINE_HEIGHT))
                .rounded_full()
                .bg(rgb(colors().border_soft))
        }))
}

/// The drawer over the right of the board.
fn drawer() -> Div {
    v_flex()
        .absolute()
        .top(px(GAP))
        .right(px(GAP))
        .bottom(px(GAP))
        .w(relative(DRAWER_WIDTH))
        .p(px(8.))
        .gap(px(8.))
        .rounded(px(PANEL_RADIUS))
        .bg(rgb(colors().surface))
        .shadow(resting_shadow())
        .child(lines(&[0.4, 0.9]))
        .child(lines(&[0.7, 0.6, 0.8]))
}

/// The ink that dims the board under the sheet.
fn scrim() -> Div {
    let shadow: Hsla = rgb(colors().shadow).into();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(shadow.opacity(SCRIM_OPACITY))
}

/// The sheet over the centre of the board, with its cover.
fn sheet() -> Div {
    let (width, height) = SHEET_SIZE;
    let panel = v_flex()
        .w(relative(width))
        .h(relative(height))
        .p(px(GAP))
        .gap(px(GAP))
        .rounded(px(PANEL_RADIUS))
        .bg(rgb(colors().surface))
        .child(
            div()
                .h(px(28.))
                .rounded(px(4.))
                .bg(rgb(colors().border_soft)),
        )
        .child(lines(&[0.6, 0.9, 0.75]));
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(panel)
}
