//! What replaces the board when it could not load: why, and a way to try again.

use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity, IntoElement, RenderOnce, SharedString, Window};

use super::state::Board;
use crate::components::{Button, ButtonKind, EmptyState};

#[derive(IntoElement)]
pub struct BoardFailure {
    board: Entity<Board>,
    message: SharedString,
}

impl BoardFailure {
    /// `message` says why the board of `board` could not load.
    pub fn new(board: &Entity<Board>, message: SharedString) -> Self {
        Self {
            board: board.clone(),
            message,
        }
    }
}

impl RenderOnce for BoardFailure {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let board = self.board;
        let retry = Button::new("board-retry", ButtonKind::Ghost, "Try again")
            .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload(cx)));
        EmptyState::new(
            IconName::TriangleAlert,
            "Could not load this List",
            self.message,
        )
        .action(retry)
    }
}
