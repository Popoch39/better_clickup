//! Payloads about the User groups of a Workspace (`GET /v2/group`).

use serde::Deserialize;

use super::Id;
use super::user::WireUser;
use crate::model::{User, UserGroup};

/// Body of `GET /v2/group`: the User groups of a Workspace.
#[derive(Deserialize)]
pub(crate) struct UserGroupsEnvelope {
    #[serde(default)]
    pub(crate) groups: Vec<WireUserGroup>,
}

/// A User group, with its members.
#[derive(Deserialize)]
pub(crate) struct WireUserGroup {
    id: Id,
    name: String,
    #[serde(default)]
    members: Vec<WireUser>,
}

impl From<WireUserGroup> for UserGroup {
    fn from(group: WireUserGroup) -> Self {
        Self {
            id: group.id.into(),
            name: group.name,
            members: group.members.into_iter().map(User::from).collect(),
        }
    }
}
