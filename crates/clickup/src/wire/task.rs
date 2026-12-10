//! Payloads of the Tasks of a List.

use serde::{Deserialize, Serialize};

use super::list::WireStatus;
use super::{Id, OrderIndex};
use crate::model::Task;

/// Body of `GET /v2/list/{list_id}/task`: one page of Tasks.
#[derive(Deserialize)]
pub(crate) struct TasksPage {
    #[serde(default)]
    pub(crate) tasks: Vec<WireTask>,
    /// Whether no page follows. Pages that do not say are told apart by their size.
    pub(crate) last_page: Option<bool>,
}

/// Body of `PUT /v2/task/{task_id}` that moves the Task to another Status. ClickUp answers it
/// with the whole Task.
#[derive(Serialize)]
pub(crate) struct MoveTaskRequest<'a> {
    /// Name of the Status the Task moves to.
    pub(crate) status: &'a str,
}

#[derive(Deserialize)]
pub(crate) struct WireTask {
    id: Id,
    name: String,
    pub(crate) status: WireStatus,
    orderindex: Option<OrderIndex>,
    /// The Task this one is a Subtask of.
    parent: Option<Id>,
}

impl WireTask {
    /// Place of the Task in the order of its List; one without a place comes last.
    pub(crate) fn order_index(&self) -> f64 {
        OrderIndex::value_or_last(self.orderindex.as_ref())
    }

    /// Whether the Task is a Subtask of another Task.
    pub(crate) fn is_subtask(&self) -> bool {
        self.parent.is_some()
    }
}

impl From<WireTask> for Task {
    fn from(task: WireTask) -> Self {
        Self {
            order_index: task.order_index(),
            id: task.id.into(),
            name: task.name,
            status: task.status.name,
        }
    }
}
