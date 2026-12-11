//! What the Board view of one open List holds: the Board entity and the parts it is made of.

mod drag;
mod entity;
mod moves;
mod task_selection;

pub use entity::{Board, BoardState, TaskOpened};
pub use moves::Landing;
pub use task_selection::CommentsState;
