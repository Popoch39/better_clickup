//! Client for the ClickUp API v2: the API client, the domain models and the errors.
//!
//! This crate has no UI dependency, so it can be tested and reused without building gpui.

#![deny(missing_docs)]

mod client;
mod error;
mod model;
mod wire;

pub use client::Client;
pub use error::Error;
pub use model::{AuthorizedUser, Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview};
