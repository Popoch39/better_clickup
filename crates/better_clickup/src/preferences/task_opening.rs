//! Where a Task opens, from its card or from the Command palette.

/// Where a Task opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskOpening {
    /// In the Task drawer, over the right of the Board view, the board still in view.
    #[default]
    Drawer,
    /// In the Task sheet, centred over the window, which dims behind it.
    Sheet,
}

impl TaskOpening {
    /// Every choice, in the order the Preferences offer them.
    pub const ALL: [Self; 2] = [Self::Drawer, Self::Sheet];
}
