//! Payloads about ClickUp users: the one a credential acts for, and the assignees of a Task.

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::Id;
use crate::model::User;

/// Body of `GET /v2/user`.
#[derive(Deserialize)]
pub(crate) struct UserEnvelope {
    pub(crate) user: WireUser,
}

/// Body of `GET /v2/list/{list_id}/member`: the users who can see the List.
#[derive(Deserialize)]
pub(crate) struct MembersEnvelope {
    #[serde(default)]
    pub(crate) members: Vec<WireUser>,
}

/// Body of `GET /v2/team` read for the members of each Workspace (a team to the API).
#[derive(Deserialize)]
pub(crate) struct TeamMembersEnvelope {
    pub(crate) teams: Vec<TeamMembers>,
}

/// A Workspace and its members.
#[derive(Deserialize)]
pub(crate) struct TeamMembers {
    id: Id,
    #[serde(default)]
    members: Vec<TeamMember>,
}

impl TeamMembers {
    /// Whether this is the Workspace `workspace_id`.
    pub(crate) fn is(&self, workspace_id: &str) -> bool {
        self.id.to_text() == workspace_id
    }

    /// The members, but for an entry that does not describe a user.
    pub(crate) fn into_users(self) -> impl Iterator<Item = User> {
        self.members.into_iter().filter_map(|member| match member {
            TeamMember::User { user } => Some(User::from(user)),
            TeamMember::Other(_) => None,
        })
    }
}

/// One member of a Workspace. An entry that does not describe a user is left out instead of
/// failing the list.
#[derive(Deserialize)]
#[serde(untagged)]
enum TeamMember {
    User { user: WireUser },
    Other(IgnoredAny),
}

/// A user, as `GET /v2/user` gives the Authorized User and as a Task lists its assignees.
#[derive(Deserialize)]
pub(crate) struct WireUser {
    id: Id,
    username: String,
    initials: Option<String>,
    color: Option<String>,
    #[serde(rename = "profilePicture")]
    profile_picture: Option<String>,
}

impl From<WireUser> for User {
    fn from(user: WireUser) -> Self {
        Self {
            id: user.id.into(),
            username: user.username,
            initials: user.initials,
            color: user.color,
            avatar_url: user.profile_picture,
        }
    }
}
