//! The user a credential acts for.

/// The ClickUp user who authorized the OAuth App, on whose behalf an Access Token acts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedUser {
    /// Identifier of the user in ClickUp.
    pub id: String,
    /// Display name of the user.
    pub username: String,
}
