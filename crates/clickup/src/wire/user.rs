//! Payloads about ClickUp users: the one a credential acts for, and the assignees of a Task.

use serde::Deserialize;

use super::Id;
use crate::model::{AuthorizedUser, User};

/// Body of `GET /v2/user`.
#[derive(Deserialize)]
pub(crate) struct UserEnvelope {
    pub(crate) user: WireUser,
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

impl From<WireUser> for AuthorizedUser {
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
