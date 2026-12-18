//! The User groups of a Workspace.

use super::User;

/// A named set of members of a Workspace, which a Comment can Mention as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserGroup {
    /// Identifier of the User group in ClickUp.
    pub id: String,
    /// The name it shows.
    pub name: String,
    /// The members it holds, in the order ClickUp gives them.
    pub members: Vec<User>,
}

impl UserGroup {
    /// Whether `user` is one of its members.
    pub fn has_member(&self, user: &User) -> bool {
        self.members.iter().any(|member| member.id == user.id)
    }
}
