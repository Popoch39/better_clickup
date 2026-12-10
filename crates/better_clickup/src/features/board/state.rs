//! The Board entity: what the Board view of one open List has loaded, and the operations that
//! change it. Views read it and call its operations; it holds no element code.

use std::sync::Arc;
use std::time::Instant;

use clickup::{BoardContent, Client, Error};
use gpui_kit::{Context, Task};

use crate::services::RuntimeBridge;

/// The board of one List. Opening another List makes a new one, which drops this one and the
/// load it has in flight.
pub struct Board {
    list_id: String,
    client: Arc<Client>,
    content: BoardState,
    /// When the board last loaded, for the "Updated … ago" of the header.
    loaded_at: Option<Instant>,
    /// The load in flight. A newer load replaces it, which discards the older result.
    load_task: Option<Task<()>>,
}

/// The board, as far as it is loaded.
pub enum BoardState {
    Loading,
    Loaded(BoardContent),
    Failed(Error),
}

impl Board {
    /// The board of the List `list_id`, which starts loading at once.
    pub fn new(list_id: String, client: Arc<Client>, cx: &mut Context<Self>) -> Self {
        let mut board = Self {
            list_id,
            client,
            content: BoardState::Loading,
            loaded_at: None,
            load_task: None,
        };
        board.reload(cx);
        board
    }

    pub fn state(&self) -> &BoardState {
        &self.content
    }

    /// When the board last loaded, if it ever did.
    pub fn loaded_at(&self) -> Option<Instant> {
        self.loaded_at
    }

    /// Loads the board again from ClickUp, in place of a load in flight.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content = BoardState::Loading;
        let client = Arc::clone(&self.client);
        let list_id = self.list_id.clone();
        self.load_task = Some(RuntimeBridge::load(
            async move { client.board_content(&list_id).await },
            Self::finish_load,
            cx,
        ));
        cx.notify();
    }

    fn finish_load(&mut self, result: Result<BoardContent, Error>, cx: &mut Context<Self>) {
        self.content = match result {
            Ok(content) => {
                self.loaded_at = Some(Instant::now());
                BoardState::Loaded(content)
            }
            Err(error) => BoardState::Failed(error),
        };
        cx.notify();
    }
}
