//! Domain models, in the vocabulary of the glossary, one module per area.

mod assigned_task;
mod attachment;
mod board;
mod checklist;
mod comment;
mod custom_field;
mod hierarchy;
mod list_column;
mod status;
mod status_history;
mod tag;
mod task;
mod user;
mod user_group;
mod workspace_task;

pub use assigned_task::{AssignedTask, AssignedTasksPage};
pub use attachment::{Attachment, NewAttachment};
pub use board::BoardContent;
pub use checklist::{Checklist, ChecklistItem};
pub use comment::{
    Comment, CommentAssignment, CommentBody, Mention, Mentioned, NewestComments, OlderComments,
    PostedComment,
};
pub use custom_field::{CustomField, FieldChoice, FieldInput, FieldKind, FieldValue};
pub use hierarchy::{Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview};
pub use list_column::{ColumnField, ListColumn, ListColumns};
pub use status::{Status, StatusKind};
pub use status_history::StatusVisit;
pub use tag::Tag;
pub use task::{NewTask, Priority, Subtask, SubtaskProgress, Task};
pub use user::{AuthorizedUser, User};
pub use user_group::UserGroup;
pub use workspace_task::{TaskFolder, WorkspaceTask, WorkspaceTasksPage};
