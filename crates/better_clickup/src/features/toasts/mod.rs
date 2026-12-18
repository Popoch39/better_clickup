//! The toasts of the shell: a stack at the bottom of the main area that tells the errors of the
//! board and offers to undo what was just done to its Tasks, and outlives the Board of the List it
//! is about.

mod error_toast;
mod leaving;
mod pill;
mod progress_bar;
mod stack;
mod state;
mod undo_toast;

pub use leaving::{once_sent, send_waiting_before_closing, send_waiting_before_quitting};
pub use stack::ToastStack;
#[cfg(test)]
pub(crate) use state::ToastPlacement;
pub use state::{RemovalEnded, StatusChange, StatusMove, TaskRemoval, Toasts};
#[cfg(test)]
pub(crate) use state::{newest_notice, newest_undo_toast, sent_removals, sent_status_restores};
