//! Payloads of the hierarchy: Workspaces (teams to the API), Spaces, Folders and Lists.

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::Id;
use crate::model::{Folder, List, Space, Workspace};

/// Body of `GET /v2/team`. ClickUp API v2 still calls a Workspace a team.
#[derive(Deserialize)]
pub(crate) struct TeamsEnvelope {
    pub(crate) teams: Vec<Team>,
}

#[derive(Deserialize)]
pub(crate) struct Team {
    id: Id,
    name: String,
    color: Option<String>,
    avatar: Option<String>,
}

impl From<Team> for Workspace {
    fn from(team: Team) -> Self {
        Self {
            id: team.id.into(),
            name: team.name,
            color: team.color,
            avatar_url: team.avatar,
        }
    }
}

/// Body of `GET /v2/team/{team_id}/space`.
#[derive(Deserialize)]
pub(crate) struct SpacesEnvelope {
    pub(crate) spaces: Vec<WireSpace>,
}

#[derive(Deserialize)]
pub(crate) struct WireSpace {
    id: Id,
    name: String,
    /// The reference does not mark it as required: a Space that does not say is not private.
    #[serde(default)]
    private: bool,
    color: Option<String>,
    avatar: Option<String>,
}

impl From<WireSpace> for Space {
    fn from(space: WireSpace) -> Self {
        Self {
            id: space.id.into(),
            name: space.name,
            private: space.private,
            color: space.color,
            avatar_url: space.avatar,
        }
    }
}

/// Body of `GET /v2/space/{space_id}/folder`.
#[derive(Deserialize)]
pub(crate) struct FoldersEnvelope {
    pub(crate) folders: Vec<WireFolder>,
}

#[derive(Deserialize)]
pub(crate) struct WireFolder {
    id: Id,
    name: String,
    /// A hidden Folder is how ClickUp stores the Lists that are in no Folder.
    #[serde(default)]
    pub(crate) hidden: bool,
    #[serde(default)]
    lists: Vec<FolderEntry>,
}

/// One entry of the Lists of a Folder. The reference types them as strings where ClickUp sends
/// objects: an entry that does not describe a List is left out instead of failing the Folder.
#[derive(Deserialize)]
#[serde(untagged)]
enum FolderEntry {
    List(WireList),
    Other(IgnoredAny),
}

impl From<WireFolder> for Folder {
    fn from(folder: WireFolder) -> Self {
        let lists = folder.lists.into_iter().filter_map(|entry| match entry {
            FolderEntry::List(list) => Some(List::from(list)),
            FolderEntry::Other(_) => None,
        });
        Self {
            id: folder.id.into(),
            name: folder.name,
            lists: lists.collect(),
        }
    }
}

/// Body of `GET /v2/space/{space_id}/list`.
#[derive(Deserialize)]
pub(crate) struct ListsEnvelope {
    pub(crate) lists: Vec<WireList>,
}

#[derive(Deserialize)]
pub(crate) struct WireList {
    id: Id,
    name: String,
    status: Option<WireListStatus>,
}

/// The colour of a List: ClickUp keeps it as a status of the List whose label it hides.
#[derive(Deserialize)]
struct WireListStatus {
    color: Option<String>,
}

impl From<WireList> for List {
    fn from(list: WireList) -> Self {
        Self {
            id: list.id.into(),
            name: list.name,
            color: list.status.and_then(|status| status.color),
        }
    }
}
