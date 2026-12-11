//! Which failures of a request end the Session.

use clickup::Error;

/// Whether `error`, the failure of a request made with the Session, ends it: ClickUp no longer
/// accepts the credential. Any other failure, such as ClickUp being unreachable, leaves the
/// Session as it is.
pub fn ends_session(error: &Error) -> bool {
    matches!(error, Error::Unauthorized)
}
