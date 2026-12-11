//! The moves of Tasks a board has sent to ClickUp: those not answered yet, and the last Task
//! that landed in a column.

use std::collections::HashMap;

use gpui_kit::Task;

#[derive(Default)]
pub(super) struct Moves {
    /// The moves sent to ClickUp and not answered yet, by their number.
    in_flight: HashMap<u64, Task<()>>,
    /// Numbers moves and landings, so that each one is told apart from the last.
    count: u64,
    /// The last Task that landed in a column, by a move or by its roll back.
    landing: Option<Landing>,
}

/// A Task that has just landed in a column. `number` changes with every landing, so that a
/// Task landing twice shows each time.
pub struct Landing {
    pub task_id: String,
    pub number: u64,
}

impl Moves {
    pub(super) fn landing(&self) -> Option<&Landing> {
        self.landing.as_ref()
    }

    /// Notes that the Task `task_id` has just landed in a column, and returns the number of
    /// this landing.
    pub(super) fn land(&mut self, task_id: &str) -> u64 {
        self.count += 1;
        self.landing = Some(Landing {
            task_id: task_id.to_owned(),
            number: self.count,
        });
        self.count
    }

    /// Keeps `request`, the move numbered `number` sent to ClickUp, until it is answered.
    pub(super) fn send(&mut self, number: u64, request: Task<()>) {
        self.in_flight.insert(number, request);
    }

    /// Forgets the move numbered `number`, which ClickUp answered.
    pub(super) fn answered(&mut self, number: u64) {
        self.in_flight.remove(&number);
    }
}
