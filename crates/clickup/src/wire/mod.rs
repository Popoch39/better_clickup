//! Shapes of the ClickUp API v2 payloads, one module per area, and the helpers they share.
//! Nothing here leaves the crate.

mod hierarchy;
mod oauth;
mod user;

use serde::Deserialize;

pub(crate) use hierarchy::{FoldersEnvelope, ListsEnvelope, SpacesEnvelope, TeamsEnvelope};
pub(crate) use oauth::{TokenRequest, TokenResponse};
pub(crate) use user::UserEnvelope;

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

/// Body ClickUp sends with a failing status. Every field is optional: the body may not be JSON.
#[derive(Deserialize, Default)]
pub(crate) struct ErrorBody {
    pub(crate) err: Option<String>,
    #[serde(rename = "ECODE")]
    pub(crate) ecode: Option<String>,
}
