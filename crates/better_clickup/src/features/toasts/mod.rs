//! The toasts of the shell: a stack at the bottom of the main area that tells the errors of the
//! board, and outlives the Board of the List it is about.

mod error_toast;
mod stack;
mod state;

pub use stack::ToastStack;
#[cfg(test)]
pub(crate) use state::ToastPlacement;
pub use state::Toasts;
#[cfg(test)]
pub(crate) use state::newest_notice;
