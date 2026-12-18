//! The Tasks of a List.

use std::time::{Duration, SystemTime};

use super::{Attachment, Checklist, CustomField, Status, Tag, User};

/// A unit of work that belongs to one List and sits at one Status of that List.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// Identifier of the Task in ClickUp.
    pub id: String,
    /// The identifier a Workspace with custom Task ids gives the Task, such as `NW-142`.
    pub custom_id: Option<String>,
    /// Name of the Task.
    pub name: String,
    /// Name of the Status the Task is at.
    pub status: String,
    /// Place of the Task in the order ClickUp shows its List in: Tasks with a smaller index
    /// come first. A Task without one comes last.
    pub order_index: f64,
    /// How urgent the Task is, if anyone said.
    pub priority: Option<Priority>,
    /// When work on the Task starts, if it has a start date.
    pub start_date: Option<SystemTime>,
    /// When the Task is due, if it has a due date.
    pub due_date: Option<SystemTime>,
    /// The users the Task is assigned to, in the order ClickUp gives them.
    pub assignees: Vec<User>,
    /// The tags of the Task, with the colours ClickUp shows them in, in the order it gives them.
    pub tags: Vec<Tag>,
    /// How long the Task should take, if anyone estimated it.
    pub time_estimate: Option<Duration>,
    /// How much time was tracked on the Task, if any was.
    pub time_spent: Option<Duration>,
    /// The Sprint points of the Task, if anyone gave it some.
    pub points: Option<f64>,
    /// The Space the Task belongs to, whose tags it can be given; none when ClickUp did not say.
    pub space_id: Option<String>,
    /// The Custom Fields of the Task, set or empty, in the order ClickUp gives them.
    pub custom_fields: Vec<CustomField>,
    /// How many Subtasks the Task has and how many of them are done.
    pub subtasks: SubtaskProgress,
    /// The Subtasks of the Task, in the order ClickUp shows them.
    pub subtask_list: Vec<Subtask>,
    /// The Checklists of the Task, in the order ClickUp shows them.
    pub checklists: Vec<Checklist>,
    /// The description of the Task as plain text, without its formatting; none when it is
    /// blank.
    pub description: Option<String>,
    /// The description of the Task in Markdown, with its formatting, which is what the user
    /// edits; none when it is blank or ClickUp did not send it.
    pub markdown_description: Option<String>,
    /// When the Task last changed in ClickUp, whatever changed: its Attachments too.
    pub updated_at: Option<SystemTime>,
    /// When the Task was created, if ClickUp said.
    pub created_at: Option<SystemTime>,
    /// Who created the Task, if ClickUp said.
    pub creator: Option<User>,
    /// When the Task was closed, if it is.
    pub closed_at: Option<SystemTime>,
    /// When the Task was marked done, if it is.
    pub done_at: Option<SystemTime>,
}

impl Task {
    /// The images laid in the description, in their order and each once, as its Markdown
    /// names them; none when ClickUp did not send the Markdown.
    pub fn description_images(&self) -> Vec<Attachment> {
        self.markdown_description
            .as_deref()
            .map_or_else(Vec::new, markdown_images)
    }
}

/// The images `markdown` lays in, as `![text](address)` or `![text](address "title")`, in their
/// order and each once.
fn markdown_images(markdown: &str) -> Vec<Attachment> {
    let mut images: Vec<Attachment> = Vec::new();
    let mut rest = markdown;
    while let Some(start) = rest.find("![") {
        rest = &rest[start + 2..];
        let Some(text_end) = rest.find("](") else {
            break;
        };
        rest = &rest[text_end + 2..];
        let end = rest.find(')').unwrap_or(rest.len());
        let address = rest[..end]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_start_matches('<')
            .trim_end_matches('>');
        if !address.is_empty() && !images.iter().any(|image| image.url == address) {
            images.push(Attachment::linked(address));
        }
        rest = &rest[end..];
    }
    images
}

/// What a Task is created with: its name, the Status of its List it starts at, and whatever
/// else the user gave it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewTask {
    /// Name of the Task.
    pub name: String,
    /// Name of the Status the Task is created at.
    pub status: String,
    /// The description, as plain text.
    pub description: Option<String>,
    /// How urgent the Task is, if the user said.
    pub priority: Option<Priority>,
    /// When work on the Task starts, if the user gave a start date.
    pub start_date: Option<SystemTime>,
    /// When the Task is due, if the user gave a due date.
    pub due_date: Option<SystemTime>,
    /// The ids of the users the Task is assigned to.
    pub assignees: Vec<String>,
    /// The id of the Task this one is created as a Subtask of, if any.
    pub parent: Option<String>,
}

/// How urgent a Task is, from the most to the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// Needs doing now.
    Urgent,
    /// Needs doing soon.
    High,
    /// The usual priority.
    Normal,
    /// Can wait.
    Low,
}

/// A Subtask of a Task, as the Task lists it: the Status it is at, and the Subtask as a Task of
/// its own, which opens like any other.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtask {
    /// The Status the Subtask is at, with its colour and kind.
    pub status: Status,
    /// The Subtask itself, without Subtasks of its own.
    pub task: Task,
}

/// How far the Subtasks of a Task are: how many it has, and how many are at a Status that counts
/// as done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubtaskProgress {
    /// How many Subtasks the Task has.
    pub total: usize,
    /// How many of them are at a done or closed Status.
    pub done: usize,
}

impl SubtaskProgress {
    /// How far `subtasks` are.
    pub fn of(subtasks: &[Subtask]) -> Self {
        Self {
            total: subtasks.len(),
            done: subtasks
                .iter()
                .filter(|subtask| subtask.status.is_done())
                .count(),
        }
    }
}
