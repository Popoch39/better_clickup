//! "Updated … ago" in the List header: how fresh the board is. Clicking it loads the board
//! again.

use gpui_kit::{
    App, Entity, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, px, rgb,
};

use super::state::{Board, BoardState};
use crate::components::HoverSurface;
use crate::format::relative_time;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::palette::MUTED;
use crate::theme::typography::SMALL_TEXT_SIZE;

const HEIGHT: f32 = 28.;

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
        let board = self.board.read(cx);
        let text = match (board.state(), board.loaded_at()) {
            (BoardState::Loading, _) => "Updating…".to_owned(),
            (_, Some(loaded_at)) => format!("Updated {}", relative_time(loaded_at.elapsed())),
            (_, None) => "Reload".to_owned(),
        };
        let board = self.board;
        HoverSurface::new("board-updated", px(RADIUS_ROW))
            .foreground(rgb(MUTED))
            .flex()
            .items_center()
            .h(px(HEIGHT))
            .px(px(8.))
            .text_size(px(SMALL_TEXT_SIZE))
            .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload(cx)))
            .child(text)
    }
}
