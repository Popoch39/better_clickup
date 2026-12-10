//! Shapes of the ClickUp API v2 payloads. Nothing here leaves the crate.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::model::{AuthorizedUser, Folder, List, Space, Workspace};

/// Body of `POST /v2/oauth/token`.
#[derive(Serialize)]
pub(crate) struct TokenRequest<'a> {
    pub(crate) client_id: &'a str,
    pub(crate) client_secret: &'a str,
    pub(crate) code: &'a str,
}

/// Body of the answer to `POST /v2/oauth/token`.
#[derive(Deserialize)]
pub(crate) struct TokenResponse {
    pub(crate) access_token: String,
}

/// Body of `GET /v2/user`.
#[derive(Deserialize)]
pub(crate) struct UserEnvelope {
    pub(crate) user: User,
}

/// An identifier, which the ClickUp reference shows as a number in one place and as a string in
/// another for the same kind of object.
#[derive(Deserialize)]
#[serde(untagged)]
enum Id {
    Number(serde_json::Number),
    Text(String),
}

impl From<Id> for String {
    fn from(id: Id) -> Self {
        match id {
            Id::Number(number) => number.to_string(),
            Id::Text(text) => text,
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct User {
    id: Id,
    username: String,
}

impl From<User> for AuthorizedUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id.into(),
            username: user.username,
        }
    }
}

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
}

impl From<WireList> for List {
    fn from(list: WireList) -> Self {
        Self {
            id: list.id.into(),
            name: list.name,
        }
    }
}

/// Body ClickUp sends with a failing status. Every field is optional: the body may not be JSON.
#[derive(Deserialize, Default)]
pub(crate) struct ErrorBody {
    pub(crate) err: Option<String>,
    #[serde(rename = "ECODE")]
    pub(crate) ecode: Option<String>,
}
