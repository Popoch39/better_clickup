//! "Updated … ago" in the List header: how fresh the board is. It turns into a warning once the
//! Refresh has failed for a while. Clicking it loads the board again.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div,
    px, rgb,
};

use super::state::{Board, Freshness};
use crate::components::HoverSurface;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::fade_in;
use crate::theme::palette::{DANGER, MUTED};
use crate::theme::typography::SMALL_TEXT_SIZE;

const HEIGHT: f32 = 28.;
const WARNING_SIGN_SIZE: f32 = 13.;

#[derive(IntoElement)]
pub struct UpdatedLabel {
    board: Entity<Board>,
}

impl UpdatedLabel {
    pub fn new(board: &Entity<Board>) -> Self {
        Self {
            board: board.clone(),
        }
    }
}

impl RenderOnce for UpdatedLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let freshness = self.board.read(cx).freshness(Instant::now());
        let board = self.board;
        HoverSurface::new("board-updated", px(RADIUS_ROW))
            .foreground(rgb(MUTED))
            .flex()
            .items_center()
            .h(px(HEIGHT))
            .px(px(8.))
            .text_size(px(SMALL_TEXT_SIZE))
            .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload(cx)))
            .child(label(freshness))
    }
}

/// What the label says. A stale board fades into a warning: a sign and the text in the colour
/// of failures.
fn label(freshness: Freshness) -> AnyElement {
    match freshness {
        Freshness::Loading => "Updating…".into_any_element(),
        Freshness::Updated { ago, stale: false } => {
            fade_in(div().child(format!("Updated {ago}")), "board-updated-fresh").into_any_element()
        }
        Freshness::Updated { ago, stale: true } => fade_in(
            h_flex()
                .items_center()
                .gap(px(5.))
                .text_color(rgb(DANGER))
                .child(Icon::new(IconName::TriangleAlert).size(px(WARNING_SIGN_SIZE)))
                .child(format!("Updated {ago}")),
            "board-updated-stale",
        )
        .into_any_element(),
        Freshness::Never => "Reload".into_any_element(),
    }
}
