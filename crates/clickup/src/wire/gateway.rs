//! Payloads of the Gateway's own routes, the ones that do not mirror ClickUp.

use serde::{Deserialize, Serialize};

/// What signing in to the Gateway with a Personal API Token sends.
#[derive(Serialize)]
pub(crate) struct PersonalApiTokenSignIn<'a> {
    pub(crate) personal_api_token: &'a str,
}

/// What signing in to the Gateway with the one-time code of an OAuth sign-in sends.
#[derive(Serialize)]
pub(crate) struct OneTimeCodeSignIn<'a> {
    pub(crate) one_time_code: &'a str,
}

/// What the Gateway answers when a Session starts.
#[derive(Deserialize)]
pub(crate) struct SessionStarted {
    pub(crate) session_token: String,
}
