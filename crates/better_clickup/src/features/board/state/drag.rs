//! A card being dragged over the board: which Task, from which Status, over which column.

/// A card being dragged over the board.
pub(super) struct Drag {
    task_id: String,
    /// The Status the Task is dragged from.
    from: String,
    /// The Status of the column under the pointer.
    over: Option<String>,
}

impl Drag {
    /// The card of the Task `task_id`, at the Status `from`, starting to drag.
    pub(super) fn new(task_id: &str, from: &str) -> Self {
        Self {
            task_id: task_id.to_owned(),
            from: from.to_owned(),
            over: None,
        }
    }

    pub(super) fn task_id(&self) -> &str {
        &self.task_id
    }

    /// The Status of the column a drop would move the Task to: the column under the pointer,
    /// unless it is the one the Task comes from.
    pub(super) fn drop_target(&self) -> Option<&str> {
        self.over.as_deref().filter(|over| *over != self.from)
    }

    /// Notes whether the pointer is `inside` the column of the Status `status`, and returns
    /// whether that changed the column under it. Every column reports each move of the pointer,
    /// in no set order: a column the pointer is not in only clears itself.
    pub(super) fn point(&mut self, status: &str, inside: bool) -> bool {
        let over = match (inside, self.over.as_deref()) {
            (true, current) if current != Some(status) => Some(status.to_owned()),
            (false, Some(current)) if current == status => None,
            _ => return false,
        };
        self.over = over;
        true
    }
}
