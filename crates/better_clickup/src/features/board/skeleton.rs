//! Stands where the columns of the board will, laid out like them, while the board loads.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, Div, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, px, relative, rgb,
};

use crate::components::Skeleton;
use crate::theme::metrics::{COLUMN_WIDTH, RADIUS_CARD, RADIUS_PANEL};
use crate::theme::palette::colors;

/// How many cards each skeleton column holds, varied so they read as columns of a real board.
const CARDS_PER_COLUMN: [usize; 4] = [3, 2, 4, 1];
/// The widths of the skeleton Status names.
const NAME_WIDTHS: [f32; 4] = [64., 88., 72., 48.];
/// The widths of the two lines of a skeleton card name, as shares of the card, by card.
const CARD_LINES: [(f32, f32); 4] = [(0.9, 0.55), (0.75, 0.4), (0.85, 0.6), (0.7, 0.35)];

#[derive(IntoElement)]
pub struct BoardSkeleton;

impl RenderOnce for BoardSkeleton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // Clipped like the columns it stands for, which scroll inside the main area.
        h_flex()
            .items_start()
            .gap(px(12.))
            .overflow_hidden()
            .children(
                CARDS_PER_COLUMN
                    .iter()
                    .zip(NAME_WIDTHS)
                    .map(|(cards, name_width)| column(*cards, name_width)),
            )
    }
}

fn column(cards: usize, name_width: f32) -> Div {
    let header = h_flex()
        .items_center()
        .gap(px(8.))
        .pt(px(4.))
        .pr(px(4.))
        .pb(px(2.))
        .pl(px(8.))
        .h(px(26.))
        .child(Skeleton::new().size(px(8.)).rounded_full())
        .child(Skeleton::new().w(px(name_width)).h(px(12.)));
    v_flex()
        .flex_none()
        .w(px(COLUMN_WIDTH))
        .p(px(8.))
        .gap(px(8.))
        .bg(rgb(colors().column))
        .rounded(px(RADIUS_PANEL))
        .child(header)
        .children(
            CARD_LINES
                .iter()
                .cycle()
                .take(cards)
                .map(|lines| card(*lines)),
        )
}

fn card((first, second): (f32, f32)) -> Div {
    v_flex()
        .gap(px(8.))
        .py(px(14.))
        .px(px(14.))
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .rounded(px(RADIUS_CARD))
        .child(Skeleton::new().w(relative(first)).h(px(12.)))
        .child(Skeleton::new().w(relative(second)).h(px(12.)))
}
