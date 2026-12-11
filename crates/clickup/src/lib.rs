//! Client for the ClickUp API v2: the API client, the domain models and the errors.
//!
//! This crate has no UI dependency, so it can be tested and reused without building gpui.

#![deny(missing_docs)]

mod client;
mod error;
mod gateway;
mod model;
mod oauth;
mod wire;

pub use client::{ChangeNotices, Client};
pub use error::{ChangeNoticesError, Error};
pub use gateway::{oauth_sign_in_url, sign_in_with_one_time_code, sign_in_with_personal_api_token};
pub use model::{
    Attachment, AuthorizedUser, BoardContent, ChangeKind, ChangeNotice, Comment, Folder, List,
    PostedComment, Priority, RegisteredWebhook, Space, SpaceContent, Status, StatusKind,
    SubtaskProgress, Task, TaskFolder, User, Webhook, Workspace, WorkspaceOverview, WorkspaceTask,
    WorkspaceTasksPage,
};
pub use oauth::OAuthApp;
