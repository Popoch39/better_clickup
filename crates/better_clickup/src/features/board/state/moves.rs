//! The moves of Tasks a board has sent to ClickUp: those not answered yet, the last Tasks that
//! landed in a column, and the message of the last move ClickUp refused.

use std::collections::HashMap;

use clickup::Error;
use gpui_kit::Task;

#[derive(Default)]
pub(super) struct Moves {
    /// The moves sent to ClickUp and not answered yet, by their number.
    in_flight: HashMap<u64, Task<()>>,
    /// Numbers moves and landings, so that each one is told apart from the last.
    count: u64,
    /// The last Tasks that landed in a column together, by a move, its roll back or a Remote
    /// change.
    landings: Vec<Landing>,
    failure: Option<MoveFailure>,
    /// Hides the message of a refused move after a while; replaced by the next one.
    failure_timer: Option<Task<()>>,
}

/// A Task that has just landed in a column. `number` changes with every landing, so that a
/// Task landing twice shows each time.
pub struct Landing {
    pub task_id: String,
    pub number: u64,
}

/// Why ClickUp refused to move a Task, kept while its message is shown and as it hides.
pub struct MoveFailure {
    pub task_name: String,
    pub error: Error,
    /// Whether the message shows; it keeps its text while it hides.
    pub shown: bool,
}

impl Moves {
    pub(super) fn landings(&self) -> &[Landing] {
        &self.landings
    }

    pub(super) fn failure(&self) -> Option<&MoveFailure> {
        self.failure.as_ref()
    }

    /// Notes that the Task `task_id` has just landed in a column, in place of the Tasks that
    /// landed before, and returns the number of this landing.
    pub(super) fn land(&mut self, task_id: &str) -> u64 {
        self.landings.clear();
        self.add_landing(task_id)
    }

    /// Notes that the Tasks `task_ids` have just landed together, each in its column, in place
    /// of the Tasks that landed before.
    pub(super) fn land_all<'a>(&mut self, task_ids: impl IntoIterator<Item = &'a String>) {
        self.landings.clear();
        for task_id in task_ids {
            self.add_landing(task_id);
        }
    }

    fn add_landing(&mut self, task_id: &str) -> u64 {
        self.count += 1;
        self.landings.push(Landing {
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

    /// Shows why ClickUp refused to move the Task `task_name`, until `hide_timer` hides it.
    pub(super) fn show_failure(&mut self, task_name: String, error: Error, hide_timer: Task<()>) {
        self.failure = Some(MoveFailure {
            task_name,
            error,
            shown: true,
        });
        self.failure_timer = Some(hide_timer);
    }

    /// Hides the message of a refused move, and returns whether it was shown.
    pub(super) fn hide_failure(&mut self) -> bool {
        match self.failure.as_mut().filter(|failure| failure.shown) {
            Some(failure) => {
                failure.shown = false;
                true
            }
            None => false,
        }
    }
}
