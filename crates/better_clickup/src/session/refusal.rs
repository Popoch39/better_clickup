//! Which failures of a request end the Session.

use clickup::Error;

/// Whether `error`, the failure of a request made with the Session, ends it: the Gateway answers
/// unauthorized when it no longer knows the Session Token, and passes on ClickUp's own refusal of
/// the credential it holds. Any other failure, such as an unreachable Gateway, leaves the Session
/// as it is.
pub fn ends_session(error: &Error) -> bool {
    matches!(error, Error::Unauthorized)
}
