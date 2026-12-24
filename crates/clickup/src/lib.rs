//! Client for the ClickUp API v2: the API client, the domain models and the errors.
//!
//! This crate has no UI dependency, so it can be tested and reused without building gpui.

#![deny(missing_docs)]

mod client;
mod error;
mod model;
mod oauth;
mod wire;

pub use client::Client;
pub use error::{Error, RATE_LIMIT_WAIT};
pub use model::{
    AssignedTask, AssignedTasksPage, Attachment, AuthorizedUser, BoardContent, Checklist,
    ChecklistItem, ColumnField, Comment, CommentAssignment, CommentBody, CustomField, FieldChoice,
    FieldInput, FieldKind, FieldValue, Folder, List, ListColumn, ListColumns, Mention, Mentioned,
    NewAttachment, NewTask, NewestComments, OlderComments, PostedComment, Priority, Space,
    SpaceContent, Status, StatusKind, StatusVisit, Subtask, SubtaskProgress, Tag, Task, TaskFolder,
    User, UserGroup, Workspace, WorkspaceOverview, WorkspaceTask, WorkspaceTasksPage,
};
pub use oauth::OAuthApp;
