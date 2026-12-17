//! The Checklists of a Task.

/// A named list of items to tick off inside a Task; a Task can have several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checklist {
    /// Identifier of the Checklist in ClickUp.
    pub id: String,
    /// Name of the Checklist.
    pub name: String,
    /// The items of the Checklist in the order ClickUp shows them, each nested item right after
    /// the item it is nested in.
    pub items: Vec<ChecklistItem>,
}

impl Checklist {
    /// How many items of the Checklist are ticked off.
    pub fn resolved_count(&self) -> usize {
        self.items.iter().filter(|item| item.resolved).count()
    }
}

/// An item of a Checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistItem {
    /// Identifier of the item in ClickUp.
    pub id: String,
    /// Name of the item.
    pub name: String,
    /// Whether the item is ticked off.
    pub resolved: bool,
    /// How deep the item is nested: 0 for an item of the Checklist itself, 1 for an item
    /// nested in one of those, and so on.
    pub depth: usize,
}
