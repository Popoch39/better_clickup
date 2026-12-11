//! The Tasks that left the board in a Remote change, kept while their cards fold away.

use std::collections::BTreeSet;

use gpui_kit::Task;

#[derive(Default)]
pub(super) struct Departures {
    /// The Tasks leaving, as the board had them.
    tasks: Vec<clickup::Task>,
    /// Forgets the Tasks once they have left; replaced as more Tasks leave.
    timer: Option<Task<()>>,
}

impl Departures {
    pub(super) fn tasks(&self) -> &[clickup::Task] {
        &self.tasks
    }

    /// Keeps `left` while they leave, with the Tasks already leaving, until `timer` ends.
    pub(super) fn start(&mut self, left: Vec<clickup::Task>, timer: Task<()>) {
        self.tasks.extend(left);
        self.timer = Some(timer);
    }

    /// Forgets the Tasks `arrived` names: they came back to the board.
    pub(super) fn forget(&mut self, arrived: &BTreeSet<String>) {
        self.tasks.retain(|task| !arrived.contains(&task.id));
    }

    /// Forgets every Task, which has left, and returns the Statuses they left from.
    pub(super) fn end(&mut self) -> BTreeSet<String> {
        self.timer = None;
        self.tasks.drain(..).map(|task| task.status).collect()
    }
}
