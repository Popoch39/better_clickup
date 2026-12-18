//! Payloads of the Tasks of a List.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize, Serializer};

use super::checklist::WireChecklist;
use super::custom_field::custom_fields;
use super::list::WireStatus;
use super::tag::WireTag;
use super::user::WireUser;
use super::{EpochMillis, Id, LooseNumber, OrderIndex};
use crate::model::{Checklist, NewTask, Priority, Status, Subtask, SubtaskProgress, Tag, Task};

/// Body of `GET /v2/list/{list_id}/task`: one page of Tasks.
#[derive(Deserialize)]
pub(crate) struct TasksPage {
    #[serde(default)]
    pub(crate) tasks: Vec<WireTask>,
    /// Whether no page follows. Pages that do not say are told apart by their size.
    pub(crate) last_page: Option<bool>,
}

/// Body of `POST /v2/list/{list_id}/task` that creates a Task in the List, at one of its
/// Statuses, with what else the user gave it. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct CreateTaskRequest<'a> {
    name: &'a str,
    /// Name of the Status the Task is created at.
    status: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    /// The level ClickUp numbers the priority with, from 1 (urgent) to 4 (low).
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_date: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due_date: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    assignees: Vec<UserId<'a>>,
    /// The id of the Task the new one is a Subtask of.
    #[serde(skip_serializing_if = "Option::is_none")]
    parent: Option<&'a str>,
}

impl<'a> CreateTaskRequest<'a> {
    pub(crate) fn new(task: &'a NewTask) -> Self {
        Self {
            name: &task.name,
            status: &task.status,
            description: task.description.as_deref(),
            priority: task.priority.map(priority_level),
            start_date: task.start_date.map(epoch_millis),
            due_date: task.due_date.map(epoch_millis),
            assignees: task.assignees.iter().map(|id| UserId(id)).collect(),
            parent: task.parent.as_deref(),
        }
    }
}

/// Body of `PUT /v2/task/{task_id}` that moves the Task to another Status. ClickUp answers it
/// with the whole Task.
#[derive(Serialize)]
pub(crate) struct MoveTaskRequest<'a> {
    /// Name of the Status the Task moves to.
    pub(crate) status: &'a str,
}

/// Body of `PUT /v2/task/{task_id}` that archives the Task. ClickUp answers it with the whole
/// Task.
#[derive(Serialize)]
pub(crate) struct ArchiveTaskRequest {
    pub(crate) archived: bool,
}

/// Body of `PUT /v2/task/{task_id}` that renames the Task. ClickUp answers it with the whole
/// Task.
#[derive(Serialize)]
pub(crate) struct RenameTaskRequest<'a> {
    pub(crate) name: &'a str,
}

/// Body of `PUT /v2/task/{task_id}` that sets the description of the Task in Markdown, so that
/// its formatting is kept, or clears it. ClickUp answers it with the whole Task.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum DescriptionRequest<'a> {
    Markdown {
        markdown_content: &'a str,
    },
    /// ClickUp clears a description set to a lone space.
    Cleared {
        description: &'static str,
    },
}

impl<'a> DescriptionRequest<'a> {
    /// Sets the description to `markdown`, or clears it when `markdown` is blank.
    pub(crate) fn new(markdown: &'a str) -> Self {
        if markdown.trim().is_empty() {
            Self::Cleared { description: " " }
        } else {
            Self::Markdown {
                markdown_content: markdown,
            }
        }
    }
}

/// Body of `PUT /v2/task/{task_id}` that sets the priority of the Task, or clears it with
/// `null`. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct PriorityRequest {
    /// The level ClickUp numbers the priority with, from 1 (urgent) to 4 (low).
    pub(crate) priority: Option<u8>,
}

impl PriorityRequest {
    pub(crate) fn new(priority: Option<Priority>) -> Self {
        Self {
            priority: priority.map(priority_level),
        }
    }
}

/// The level ClickUp numbers `priority` with, from 1 (urgent) to 4 (low).
fn priority_level(priority: Priority) -> u8 {
    match priority {
        Priority::Urgent => 1,
        Priority::High => 2,
        Priority::Normal => 3,
        Priority::Low => 4,
    }
}

/// The priority ClickUp numbers `level`, as [`priority_level`] numbers them; none for a level
/// it does not use.
pub(super) fn priority_at_level(level: u64) -> Option<Priority> {
    [
        Priority::Urgent,
        Priority::High,
        Priority::Normal,
        Priority::Low,
    ]
    .into_iter()
    .find(|&priority| u64::from(priority_level(priority)) == level)
}

/// Body of `PUT /v2/task/{task_id}` that sets the start and the due date of the Task, each in
/// milliseconds since the epoch, or clears one with `null`. The time of day ClickUp shows each
/// with is left as it is. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct DatesRequest {
    pub(crate) start_date: Option<u64>,
    pub(crate) due_date: Option<u64>,
}

impl DatesRequest {
    pub(crate) fn new(start: Option<SystemTime>, due: Option<SystemTime>) -> Self {
        Self {
            start_date: start.map(epoch_millis),
            due_date: due.map(epoch_millis),
        }
    }
}

/// Body of `PUT /v2/task/{task_id}` that sets how long the Task should take, in milliseconds, or
/// clears the estimate with `null`. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct TimeEstimateRequest {
    pub(crate) time_estimate: Option<u64>,
}

impl TimeEstimateRequest {
    pub(crate) fn new(estimate: Option<Duration>) -> Self {
        Self {
            time_estimate: estimate
                .map(|estimate| u64::try_from(estimate.as_millis()).unwrap_or(u64::MAX)),
        }
    }
}

/// Body of `PUT /v2/task/{task_id}` that sets the Sprint points of the Task, or clears them with
/// `null`. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct PointsRequest {
    pub(crate) points: Option<f64>,
}

/// The milliseconds from the epoch to `instant`; none for an instant before it, which no date
/// a user picks is.
fn epoch_millis(instant: SystemTime) -> u64 {
    instant
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Body of `PUT /v2/task/{task_id}` that adds users to the assignees of the Task, or removes
/// them. ClickUp answers it with the whole Task.
#[derive(Serialize)]
pub(crate) struct AssigneesRequest<'a> {
    pub(crate) assignees: AssigneeChanges<'a>,
}

#[derive(Serialize)]
pub(crate) struct AssigneeChanges<'a> {
    pub(crate) add: Vec<UserId<'a>>,
    pub(crate) rem: Vec<UserId<'a>>,
}

/// The identifier of a user as ClickUp takes it in a request: a number, as long as it reads as
/// one.
pub(crate) struct UserId<'a>(pub(crate) &'a str);

impl Serialize for UserId<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0.parse::<u64>() {
            Ok(number) => serializer.serialize_u64(number),
            Err(_) => serializer.serialize_str(self.0),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct WireTask {
    id: Id,
    custom_id: Option<String>,
    name: String,
    pub(crate) status: WireStatus,
    orderindex: Option<OrderIndex>,
    /// The Task this one is a Subtask of.
    parent: Option<Id>,
    priority: Option<WirePriority>,
    start_date: Option<EpochMillis>,
    due_date: Option<EpochMillis>,
    date_updated: Option<EpochMillis>,
    date_created: Option<EpochMillis>,
    date_closed: Option<EpochMillis>,
    date_done: Option<EpochMillis>,
    /// Who created the Task, as loose JSON: a creator that does not read leaves the Task whole.
    creator: Option<serde_json::Value>,
    assignees: Option<Vec<WireUser>>,
    tags: Option<Vec<WireTag>>,
    /// How long the Task should take, in milliseconds.
    time_estimate: Option<LooseNumber>,
    /// How much time was tracked on the Task, in milliseconds.
    time_spent: Option<LooseNumber>,
    /// The Sprint points.
    points: Option<LooseNumber>,
    /// The Space the Task belongs to.
    space: Option<WireSpaceRef>,
    /// Each Custom Field as loose JSON, read one by one (see `custom_field.rs`).
    custom_fields: Option<Vec<serde_json::Value>>,
    /// The description without its formatting. ClickUp sends an empty string, or a lone line
    /// break, for a Task without one.
    text_content: Option<String>,
    /// The description in Markdown, sent only when asked with `include_markdown_description`.
    markdown_description: Option<String>,
    /// Whether the Task is archived. Only one Task read on its own may be.
    archived: Option<bool>,
    /// The List the Task belongs to. Sent with one Task read on its own.
    list: Option<WireListRef>,
    checklists: Option<Vec<WireChecklist>>,
}

/// The List a Task belongs to, as one Task read on its own names it.
#[derive(Deserialize)]
struct WireListRef {
    id: Id,
}

/// The Space a Task belongs to.
#[derive(Deserialize)]
struct WireSpaceRef {
    id: Id,
}

/// The priority of a Task: ClickUp sends an object, of which the name tells the level.
#[derive(Deserialize)]
pub(super) struct WirePriority {
    priority: Option<String>,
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

    /// Whether the Task is on the board of the List `list_id`: in it, not archived, and not a
    /// Subtask.
    pub(crate) fn is_on_board_of(&self, list_id: &str) -> bool {
        let in_list = self
            .list
            .as_ref()
            .is_some_and(|list| list.id.to_text() == list_id);
        in_list && self.archived != Some(true) && !self.is_subtask()
    }

    /// The Task this one is a Subtask of, if it is one.
    pub(crate) fn parent_id(&self) -> Option<String> {
        self.parent.as_ref().map(Id::to_text)
    }

    /// The description, unless it is blank; without the line breaks ClickUp ends it with.
    fn description(&self) -> Option<String> {
        unless_blank(self.text_content.as_deref()?)
    }

    /// The description in Markdown, unless it is blank or ClickUp did not send it.
    fn markdown_description(&self) -> Option<String> {
        unless_blank(self.markdown_description.as_deref()?)
    }

    /// The Task as a Subtask its parent lists.
    pub(crate) fn into_subtask(self) -> Subtask {
        Subtask {
            status: Status::from(self.status.clone()),
            task: Task::from(self),
        }
    }
}

impl WirePriority {
    /// The level, unless ClickUp names one this client does not know.
    pub(super) fn level(&self) -> Option<Priority> {
        match self.priority.as_deref()? {
            "urgent" => Some(Priority::Urgent),
            "high" => Some(Priority::High),
            "normal" => Some(Priority::Normal),
            "low" => Some(Priority::Low),
            _ => None,
        }
    }
}

/// The Task without its Subtasks, which only the other Tasks of its List can tell.
impl From<WireTask> for Task {
    fn from(task: WireTask) -> Self {
        Self {
            order_index: task.order_index(),
            description: task.description(),
            markdown_description: task.markdown_description(),
            id: task.id.into(),
            custom_id: task.custom_id,
            name: task.name,
            status: task.status.name,
            priority: task.priority.as_ref().and_then(WirePriority::level),
            start_date: task.start_date.as_ref().and_then(EpochMillis::instant),
            due_date: task.due_date.as_ref().and_then(EpochMillis::instant),
            updated_at: task.date_updated.as_ref().and_then(EpochMillis::instant),
            created_at: task.date_created.as_ref().and_then(EpochMillis::instant),
            creator: task
                .creator
                .and_then(|creator| serde_json::from_value::<WireUser>(creator).ok())
                .map(Into::into),
            closed_at: task.date_closed.as_ref().and_then(EpochMillis::instant),
            done_at: task.date_done.as_ref().and_then(EpochMillis::instant),
            assignees: task
                .assignees
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            tags: task
                .tags
                .unwrap_or_default()
                .into_iter()
                .map(Tag::from)
                .collect(),
            time_estimate: task.time_estimate.as_ref().and_then(LooseNumber::duration),
            time_spent: task.time_spent.as_ref().and_then(LooseNumber::duration),
            points: task.points.as_ref().and_then(LooseNumber::value),
            space_id: task.space.map(|space| space.id.into()),
            custom_fields: custom_fields(task.custom_fields.unwrap_or_default()),
            subtasks: SubtaskProgress::default(),
            subtask_list: Vec::new(),
            checklists: checklists(task.checklists.unwrap_or_default()),
        }
    }
}

/// `text` without the line breaks ClickUp ends it with; none when it is blank.
fn unless_blank(text: &str) -> Option<String> {
    let text = text.trim_end();
    (!text.trim_start().is_empty()).then(|| text.to_owned())
}

/// The Checklists of a Task, in their order.
fn checklists(mut checklists: Vec<WireChecklist>) -> Vec<Checklist> {
    // Stable, so Checklists at the same place keep the order ClickUp sent them in.
    checklists.sort_by(|a, b| a.order_index().total_cmp(&b.order_index()));
    checklists.into_iter().map(Checklist::from).collect()
}
