//! What a Refresh tells the views of the board: what it changed, so that only the views showing
//! it draw again, and how fresh the board is.

use std::collections::BTreeSet;

/// What a Refresh changed on the board. The board emits it instead of notifying its observers,
/// so that a column, the drawer or the header draws again only when it shows something else.
#[derive(Debug, Default)]
pub struct Refreshed {
    /// The Statuses whose columns show something else.
    pub statuses: BTreeSet<String>,
    /// Whether the Statuses of the board changed: the Board view keeps one column per Status.
    pub columns: bool,
    /// Whether the drawer shows something else: the selected Task, its Status, its Comments or its
    /// Attachments, or no Task once the selected one left.
    pub drawer: bool,
    /// Whether the Board view itself shows something else: how far the List is, how fresh the
    /// board is, or where the dock sits beside the drawer.
    pub header: bool,
    /// Whether the drag in progress was cancelled, as its Task changed Status or left.
    pub drag_cancelled: bool,
}

impl Refreshed {
    /// Whether nothing shows differently.
    pub fn is_empty(&self) -> bool {
        self.statuses.is_empty()
            && !self.columns
            && !self.drawer
            && !self.header
            && !self.drag_cancelled
    }
}

/// How fresh the board is, as the "Updated … ago" of the header tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// The board loads, showing its skeleton.
    Loading,
    /// The board was last read `ago`, in the words of the design; `stale` once the Refresh
    /// has failed for a while.
    Updated { ago: String, stale: bool },
    /// The board was last read `ago`, and is stale because ClickUp could not be reached
    /// since.
    Unreachable { ago: String },
    /// The board never loaded.
    Never,
}
