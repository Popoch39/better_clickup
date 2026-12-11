//! The people the Tasks of a List can be assigned to, as far as they are loaded.

use clickup::User;

/// The members of the List of the board, loaded once a Task opens.
pub enum Members {
    Loading,
    /// In the order ClickUp gives them.
    Loaded(Vec<User>),
    Failed,
}
