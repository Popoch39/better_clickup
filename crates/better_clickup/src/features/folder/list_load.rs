//! Where the board of one List of the Folder page stands.

use std::rc::Rc;

use gpui_kit::SharedString;

use super::digest::ListDigest;

#[derive(Clone)]
pub enum ListLoad {
    Loading,
    Loaded(Rc<ListDigest>),
    /// The board could not be read; the message says why.
    Failed(SharedString),
}

impl ListLoad {
    /// Whether the load ended, whatever it brought.
    pub fn is_settled(&self) -> bool {
        !matches!(self, Self::Loading)
    }

    /// The name of the state, which keys the fade of the tile into it.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Loaded(_) => "loaded",
            Self::Failed(_) => "failed",
        }
    }
}
