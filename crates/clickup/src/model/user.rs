//! The user a credential acts for.

/// The ClickUp user who authorized the OAuth App, on whose behalf an Access Token acts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedUser {
    /// Identifier of the user in ClickUp.
    pub id: String,
    /// Display name of the user.
    pub username: String,
    /// The initials ClickUp shows for the user when there is no picture.
    pub initials: Option<String>,
    /// Color of the user, as ClickUp gives it (a hex code such as `#7b68ee`).
    pub color: Option<String>,
    /// Address of the profile picture of the user.
    pub avatar_url: Option<String>,
}
