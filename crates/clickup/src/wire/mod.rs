//! Shapes of the ClickUp API v2 payloads, one module per area, and the helpers they share.
//! Nothing here leaves the crate.

mod assigned_task;
mod attachment;
mod checklist;
mod comment;
mod custom_field;
mod hierarchy;
mod list;
mod oauth;
mod status_history;
mod tag;
mod task;
mod user;
mod user_group;
mod view;
mod workspace_task;

use std::time::{Duration, SystemTime};

use serde::Deserialize;

pub(crate) use assigned_task::AssignedTasksEnvelope;
pub(crate) use attachment::{TaskAttachments, WireAttachment};
pub(crate) use checklist::{ChecklistEnvelope, ChecklistItemRequest};
pub(crate) use comment::{
    CommentCreated, CommentsPage, CreateCommentRequest, EditCommentRequest, ReplyCreated,
    WireComment,
};
pub(crate) use custom_field::set_field_request;
pub(crate) use hierarchy::{FoldersEnvelope, ListsEnvelope, SpacesEnvelope, TeamsEnvelope};
pub(crate) use list::{ListEnvelope, WireStatus};
pub(crate) use oauth::{TokenRequest, TokenResponse};
pub(crate) use status_history::TimeInStatus;
pub(crate) use tag::TagsEnvelope;
pub(crate) use task::{
    ArchiveTaskRequest, AssigneeChanges, AssigneesRequest, CreateTaskRequest, DatesRequest,
    DescriptionRequest, MoveTaskRequest, PointsRequest, PriorityRequest, RenameTaskRequest,
    TasksPage, TimeEstimateRequest, UserId, WireTask,
};
pub(crate) use user::{MembersEnvelope, TeamMembersEnvelope, UserEnvelope};
pub(crate) use user_group::UserGroupsEnvelope;
pub(crate) use view::ViewsEnvelope;
pub(crate) use workspace_task::{WireWorkspaceTask, WorkspaceTasksEnvelope};

/// An identifier, which the ClickUp reference shows as a number in one place and as a string in
/// another for the same kind of object.
#[derive(Deserialize)]
#[serde(untagged)]
enum Id {
    Number(serde_json::Number),
    Text(String),
}

impl Id {
    /// The identifier as text, whichever way it came.
    fn to_text(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

impl From<Id> for String {
    fn from(id: Id) -> Self {
        id.to_text()
    }
}

/// An instant, which ClickUp sends as milliseconds since the Unix epoch, in a string
/// (`"1765411200000"`) or, to be lenient, as a number.
#[derive(Deserialize)]
#[serde(untagged)]
enum EpochMillis {
    Number(u64),
    Text(String),
}

impl EpochMillis {
    /// The instant, unless the milliseconds do not read.
    fn instant(&self) -> Option<SystemTime> {
        let millis = match self {
            Self::Number(millis) => *millis,
            Self::Text(text) => text.trim().parse().ok()?,
        };
        SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(millis))
    }

    /// The milliseconds as text, the way ClickUp takes an instant back in a query.
    fn to_text(&self) -> String {
        match self {
            Self::Number(millis) => millis.to_string(),
            Self::Text(text) => text.trim().to_owned(),
        }
    }
}

/// A place in an order, which ClickUp sends as a number or as a string holding a decimal number
/// (`"12.00000"`), depending on the object.
#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum OrderIndex {
    Number(f64),
    Text(String),
}

impl OrderIndex {
    /// The place as a number; a missing or unreadable place comes after every other.
    fn value_or_last(index: Option<&Self>) -> f64 {
        let value = match index {
            Some(Self::Number(number)) => Some(*number),
            Some(Self::Text(text)) => text.trim().parse().ok(),
            None => None,
        };
        value
            .filter(|value: &f64| !value.is_nan())
            .unwrap_or(f64::INFINITY)
    }
}

/// A number, which ClickUp sends as a number or as a string holding one (`"8640000"`),
/// depending on the field.
#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum LooseNumber {
    Number(f64),
    Text(String),
}

impl LooseNumber {
    /// The number, unless it does not read as a finite one.
    fn value(&self) -> Option<f64> {
        let value = match self {
            Self::Number(number) => Some(*number),
            Self::Text(text) => text.trim().parse().ok(),
        };
        value.filter(|value: &f64| value.is_finite())
    }

    /// The number as a length of time in milliseconds; none for no time at all.
    fn duration(&self) -> Option<Duration> {
        let millis = self.value().filter(|millis| *millis > 0.)?;
        Duration::try_from_secs_f64(millis / 1000.).ok()
    }
}

/// Body ClickUp sends with a failing status. Every field is optional: the body may not be JSON.
#[derive(Deserialize, Default)]
pub(crate) struct ErrorBody {
    pub(crate) err: Option<String>,
    #[serde(rename = "ECODE")]
    pub(crate) ecode: Option<String>,
}
