//! The toasts of the shell: a stack at the bottom of the main area that tells the errors of the
//! board and offers to undo what was just done to its Tasks, and outlives the Board of the List it
//! is about.

mod comment_deletion;
mod error_toast;
mod keys;
mod leaving;
mod pill;
mod progress_bar;
mod stack;
mod state;
#[cfg(test)]
mod test_support;
mod undo_toast;

pub use comment_deletion::{CommentDeletion, CommentDeletionEnded};
pub use keys::bind_toast_keys;
pub use leaving::{
    once_sent, restart_into_update, send_waiting_before_closing, send_waiting_before_quitting,
};
pub use stack::ToastStack;
#[cfg(test)]
pub(crate) use state::ToastPlacement;
pub use state::{
    BulkChange, BulkChangeKind, BulkEdit, BulkTallies, BulkValue, RemovalEnded, StatusChange,
    StatusMove, TallyId, TaskRemoval, Toasts,
};
#[cfg(test)]
pub(crate) use state::{
    newest_notice, newest_undo_toast, sent_bulk_restores, sent_comment_deletions, sent_removals,
    sent_status_restores,
};
#[cfg(test)]
pub(crate) use test_support::{
    close_newest_undo_toast, silent_client, silent_toasts, undo_newest_toast,
};
