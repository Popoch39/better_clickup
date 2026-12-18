//! The columns ClickUp shows in the List view of a List, as that view sets them.

/// What a column of the List view shows of each Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnField {
    /// The users the Task is assigned to.
    Assignees,
    /// How urgent the Task is.
    Priority,
    /// When the Task is due.
    DueDate,
    /// When work on the Task starts.
    StartDate,
    /// When the Task was created.
    DateCreated,
    /// When the Task last changed.
    DateUpdated,
    /// When the Task was closed.
    DateClosed,
    /// When the Task was marked done.
    DateDone,
    /// The Status the Task is at.
    Status,
    /// The id of the Task: its custom id when the Workspace gives one.
    TaskId,
    /// How long the Task should take.
    TimeEstimate,
    /// How much time was tracked on the Task.
    TimeTracked,
    /// The Sprint points of the Task.
    SprintPoints,
    /// The tags of the Task.
    Tags,
    /// The Custom Field of this id.
    CustomField(String),
}

/// A column of the List view: what it shows, and how wide ClickUp draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct ListColumn {
    /// What the column shows of each Task.
    pub field: ColumnField,
    /// The width ClickUp gives the column, in pixels.
    pub width: f32,
    /// The title the user gave the column, in place of the name of its field.
    pub title: Option<String>,
}

/// The columns of the List view of a List, left to right after the name of the Task.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListColumns {
    /// The width ClickUp gives the column of the names, in pixels, when the view sets one.
    pub name_width: Option<f32>,
    /// The columns shown after the name, in their order; those this client cannot show are left
    /// out.
    pub columns: Vec<ListColumn>,
}
