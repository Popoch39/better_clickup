//! The Preferences: the choices the user makes about how the app behaves on this computer. They
//! are kept in a file across launches, whichever account signs in, and outlive every Session.

mod entity;
mod file;
mod list_layout;
mod task_opening;

pub use entity::Preferences;
pub use list_layout::ListLayout;
pub use task_opening::TaskOpening;
