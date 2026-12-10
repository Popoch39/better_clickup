//! Domain models, in the vocabulary of the glossary.

/// The ClickUp user a Personal API Token belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedUser {
    /// Identifier of the user in ClickUp.
    pub id: String,
    /// Display name of the user.
    pub username: String,
}
