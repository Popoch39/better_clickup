//! Shapes of the ClickUp API v2 payloads. Nothing here leaves the crate.

use serde::Deserialize;

use crate::model::AuthorizedUser;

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

/// Body ClickUp sends with a failing status. Every field is optional: the body may not be JSON.
#[derive(Deserialize, Default)]
pub(crate) struct ErrorBody {
    pub(crate) err: Option<String>,
    #[serde(rename = "ECODE")]
    pub(crate) ecode: Option<String>,
}
