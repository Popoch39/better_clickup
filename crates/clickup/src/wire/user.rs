//! Payloads about the user a credential acts for.

use serde::Deserialize;

use super::Id;
use crate::model::AuthorizedUser;

/// Body of `GET /v2/user`.
#[derive(Deserialize)]
pub(crate) struct UserEnvelope {
    pub(crate) user: User,
}

#[derive(Deserialize)]
pub(crate) struct User {
    id: Id,
    username: String,
    initials: Option<String>,
    color: Option<String>,
    #[serde(rename = "profilePicture")]
    profile_picture: Option<String>,
}

impl From<User> for AuthorizedUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id.into(),
            username: user.username,
            initials: user.initials,
            color: user.color,
            avatar_url: user.profile_picture,
        }
    }
}
