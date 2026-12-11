//! What the Board view of one open List holds: the Board entity and the parts it is made of.

mod attachments;
mod departures;
mod drag;
mod entity;
mod moves;
mod notice;
mod refreshed;
mod session_refused;
mod task_order;
mod task_selection;
mod task_to_open;

pub use attachments::AttachmentReads;
#[cfg(test)]
pub(crate) use entity::tests::{answer_comments, loaded_board, show_loaded};
pub use entity::{Board, BoardState, TaskGone, TaskOpened};
pub use moves::Landing;
pub use notice::Notice;
pub use refreshed::{Freshness, Refreshed};
pub use session_refused::SessionRefused;
pub use task_order::{Step, TaskPlace};
pub use task_selection::CommentsState;
