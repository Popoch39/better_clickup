//! What the board tells when a request it made was refused because the Session ended.

/// ClickUp refused a request of the board, as it no longer accepts the credential of the Session.
/// The view that owns the board ends the Session.
#[derive(Debug)]
pub struct SessionRefused;
