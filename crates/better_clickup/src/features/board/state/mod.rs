//! What the Board view of one open List holds: the Board entity and the parts it is made of.

mod attachments;
mod departures;
mod drag;
mod entity;
mod moves;
mod refreshed;
mod session_refused;
mod task_selection;

pub use attachments::AttachmentReads;
pub use entity::{Board, BoardState};
pub use moves::Landing;
pub use refreshed::{Freshness, Refreshed};
pub use session_refused::SessionRefused;
pub use task_selection::CommentsState;
