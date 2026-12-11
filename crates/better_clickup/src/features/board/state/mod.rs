//! What the Board view of one open List holds: the Board entity and the parts it is made of.

mod drag;
mod entity;
mod moves;
mod notice;
mod task_selection;
mod task_to_open;

pub use entity::{Board, BoardState, TaskGone, TaskOpened};
pub use moves::Landing;
pub use notice::Notice;
pub use task_selection::CommentsState;
