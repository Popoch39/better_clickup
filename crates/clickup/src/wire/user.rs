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

/// The users `value` lists that read as users, in their order; none when it is no list. One
/// ClickUp shapes another way is left out, not the whole payload failed.
pub(super) fn users(value: &serde_json::Value) -> Vec<User> {
    value
        .as_array()
        .map(|users| {
            users
                .iter()
                .filter_map(|user| WireUser::deserialize(user).ok())
                .map(User::from)
                .collect()
        })
        .unwrap_or_default()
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
