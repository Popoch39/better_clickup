//! What the Board view of a List shows.

use super::status::Status;
use super::task::{SubtaskProgress, Task};

/// The Statuses of a List and its top-level Tasks, ready to show one column per Status.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardContent {
    /// The Statuses of the List, in its order, then one per Status a Task is at that the List
    /// does not have.
    pub statuses: Vec<Status>,
    /// The Tasks of the List that are not Subtasks, in the order ClickUp shows them.
    pub tasks: Vec<Task>,
}

impl BoardContent {
    /// The Status of the board `task` is at.
    pub fn status_of(&self, task: &Task) -> Option<&Status> {
        self.statuses
            .iter()
            .find(|status| status.name == task.status)
    }

    /// Whether `task` is at a done Status of the board. A Task at a Status the board does not
    /// have counts as not done.
    pub fn is_done(&self, task: &Task) -> bool {
        self.status_of(task).is_some_and(Status::is_done)
    }

    /// The Task `task_id`: a top-level Task, or a Subtask of one.
    pub fn task(&self, task_id: &str) -> Option<&Task> {
        self.tasks
            .iter()
            .find(|task| task.id == task_id)
            .or_else(|| {
                self.tasks
                    .iter()
                    .flat_map(|task| &task.subtask_list)
                    .map(|subtask| &subtask.task)
                    .find(|task| task.id == task_id)
            })
    }

    /// The Task `task_id`, to change: a top-level Task, or a Subtask of one.
    pub fn task_mut(&mut self, task_id: &str) -> Option<&mut Task> {
        if let Some(place) = self.tasks.iter().position(|task| task.id == task_id) {
            return self.tasks.get_mut(place);
        }
        self.tasks
            .iter_mut()
            .flat_map(|task| &mut task.subtask_list)
            .map(|subtask| &mut subtask.task)
            .find(|task| task.id == task_id)
    }

    /// Puts the Task `task_id` at the Status `to`, and returns the name of the Status it was
    /// at; none when the board has no such Task. A Subtask takes the Status of the board of that
    /// name, and its parent counts again how far its Subtasks are.
    pub fn set_status(&mut self, task_id: &str, to: &str) -> Option<String> {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == task_id) {
            return Some(std::mem::replace(&mut task.status, to.to_owned()));
        }
        let status = self.statuses.iter().find(|status| status.name == to);
        let parent = self.tasks.iter_mut().find(|task| {
            task.subtask_list
                .iter()
                .any(|subtask| subtask.task.id == task_id)
        })?;
        let subtask = parent
            .subtask_list
            .iter_mut()
            .find(|subtask| subtask.task.id == task_id)?;
        let from = std::mem::replace(&mut subtask.task.status, to.to_owned());
        // A Status the List does not have keeps the colour and kind the Subtask had.
        match status {
            Some(status) => subtask.status.clone_from(status),
            None => subtask.status.name = to.to_owned(),
        }
        parent.subtasks = SubtaskProgress::of(&parent.subtask_list);
        Some(from)
    }
}
