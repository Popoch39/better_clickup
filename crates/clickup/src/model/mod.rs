//! Domain models, in the vocabulary of the glossary, one module per area.

mod attachment;
mod board;
mod change_notice;
mod comment;
mod hierarchy;
mod status;
mod task;
mod user;
mod webhook;
mod workspace_task;

pub use attachment::Attachment;
pub use board::BoardContent;
pub use change_notice::{ChangeKind, ChangeNotice};
pub use comment::{Comment, PostedComment};
pub use hierarchy::{Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview};
pub use status::{Status, StatusKind};
pub use task::{Priority, SubtaskProgress, Task};
pub use user::{AuthorizedUser, User};
pub use webhook::{RegisteredWebhook, Webhook};
pub use workspace_task::{TaskFolder, WorkspaceTask, WorkspaceTasksPage};
