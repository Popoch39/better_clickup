//! The changes a board has sent to ClickUp, other than moves, kept until ClickUp answers them.

use std::collections::HashMap;

use gpui_kit::Task;

#[derive(Default)]
pub(super) struct Requests {
    /// The requests sent and not answered yet, by their number.
    in_flight: HashMap<u64, Task<()>>,
    /// Numbers the requests, so that each one is told apart from the others.
    count: u64,
}

impl Requests {
    /// The number of the next request.
    pub(super) fn next_number(&mut self) -> u64 {
        self.count += 1;
        self.count
    }

    /// Keeps `request`, numbered `number`, until it is answered.
    pub(super) fn send(&mut self, number: u64, request: Task<()>) {
        self.in_flight.insert(number, request);
    }

    /// Forgets the request numbered `number`, which ClickUp answered.
    pub(super) fn answered(&mut self, number: u64) {
        self.in_flight.remove(&number);
    }
}
