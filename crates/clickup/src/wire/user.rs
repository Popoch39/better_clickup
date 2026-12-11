//! Payloads about ClickUp users: the one a credential acts for, and the assignees of a Task.

use serde::Deserialize;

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
