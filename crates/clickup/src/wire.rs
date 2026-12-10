//! Shapes of the ClickUp API v2 payloads. Nothing here leaves the crate.

use serde::Deserialize;

use crate::model::{AuthorizedUser, Space, Workspace};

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

/// Body ClickUp sends with a failing status. Every field is optional: the body may not be JSON.
#[derive(Deserialize, Default)]
pub(crate) struct ErrorBody {
    pub(crate) err: Option<String>,
    #[serde(rename = "ECODE")]
    pub(crate) ecode: Option<String>,
}
