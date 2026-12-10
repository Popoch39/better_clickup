//! Domain models, in the vocabulary of the glossary.

use crate::error::Error;

/// The ClickUp user who authorized the OAuth App, on whose behalf an Access Token acts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedUser {
    /// Identifier of the user in ClickUp.
    pub id: String,
    /// Display name of the user.
    pub username: String,
}

/// The top-level ClickUp container that owns Spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Identifier of the Workspace in ClickUp.
    pub id: String,
    /// Display name of the Workspace.
    pub name: String,
    /// Color of the Workspace, as ClickUp gives it (a hex code such as `#40BC86`).
    pub color: Option<String>,
    /// Address of the picture of the Workspace.
    pub avatar_url: Option<String>,
}

/// One Workspace of the overview, with what could be loaded of it.
#[derive(Debug)]
pub struct WorkspaceOverview {
    /// The Workspace.
    pub workspace: Workspace,
    /// Its non-archived Spaces, or the error that prevented loading them.
    pub spaces: Result<Vec<Space>, Error>,
}

/// A division of a Workspace that groups work for one area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    /// Identifier of the Space in ClickUp.
    pub id: String,
    /// Display name of the Space.
    pub name: String,
    /// Whether the Space is restricted to some members of its Workspace.
    pub private: bool,
    /// Color of the Space, as ClickUp gives it (a hex code such as `#40BC86`).
    pub color: Option<String>,
    /// Address of the picture of the Space.
    pub avatar_url: Option<String>,
}

/// What a Space holds: its Folders, then the Lists that are in no Folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceContent {
    /// The non-archived Folders of the Space, in the order ClickUp returns them.
    pub folders: Vec<Folder>,
    /// The non-archived Lists of the Space that are in no Folder, in the order ClickUp returns
    /// them.
    pub folderless_lists: Vec<List>,
}

impl SpaceContent {
    /// Whether the Space holds no Folder and no List.
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.folderless_lists.is_empty()
    }
}

/// A group of Lists inside a Space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// Identifier of the Folder in ClickUp.
    pub id: String,
    /// Display name of the Folder.
    pub name: String,
    /// The Lists of the Folder, in the order ClickUp returns them.
    pub lists: Vec<List>,
}

/// A container of tasks, in a Folder or directly in a Space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// Identifier of the List in ClickUp.
    pub id: String,
    /// Display name of the List.
    pub name: String,
}
