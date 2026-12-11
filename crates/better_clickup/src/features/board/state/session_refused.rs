//! What the board tells when a request it made was refused because the Session ended.

/// The Gateway refused a request of the board: it no longer knows the Session Token, or ClickUp
/// no longer accepts the credential it holds. The view that owns the board ends the Session.
#[derive(Debug)]
pub struct SessionRefused;
