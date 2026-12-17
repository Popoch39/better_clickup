//! How the open List lays out its Tasks: in the Board view or the List view.

/// How the open List lays out its Tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListLayout {
    /// The Board view: one column per Status.
    #[default]
    Board,
    /// The List view: one row per Task, grouped by Status.
    List,
}
