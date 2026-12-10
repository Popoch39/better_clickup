//! Domain models, in the vocabulary of the glossary, one module per area.

mod hierarchy;
mod user;

pub use hierarchy::{Folder, List, Space, SpaceContent, Workspace, WorkspaceOverview};
pub use user::AuthorizedUser;
