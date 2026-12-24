//! What the Board view of one open List holds: the Board entity and the parts it is made of.

mod attachments;
mod comment_changes;
mod comment_to_show;
mod creations;
mod departures;
mod drag;
mod entity;
mod members;
mod moves;
mod notice;
mod pending_attachments;
mod refreshed;
mod requests;
mod revised;
mod session_refused;
mod space_tags;
mod status_history;
mod task_checks;
mod task_order;
mod task_selection;
mod task_to_open;
mod threads;

pub use attachments::AttachmentReads;
pub use comment_to_show::CommentAt;
#[cfg(test)]
pub(crate) use entity::tests::{
    answer_comments, answer_list_columns, answer_members, answer_space_tags, loaded_board,
    refresh_board, show_loaded,
};
pub use entity::{
    Board, BoardState, CommentNotPosted, Removal, ReplyNotPosted, ReplyStarted, TaskGone,
    TaskOpened,
};
pub use members::Members;
pub use moves::Landing;
pub use notice::Notice;
pub use pending_attachments::{AttachFailure, FileToAttach, PendingAttachment};
pub use refreshed::{Freshness, Refreshed};
pub use session_refused::SessionRefused;
pub use space_tags::SpaceTags;
pub use task_checks::GroupCheck;
pub use task_order::{Step, TaskPlace};
pub use task_selection::CommentsState;
pub use threads::ThreadState;
