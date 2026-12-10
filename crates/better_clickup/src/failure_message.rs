//! What to tell the user when a call to ClickUp fails.

use std::time::SystemTime;

use clickup::Error;
use gpui_kit::SharedString;

/// The message for a failed call, per kind of failure.
pub fn failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => "ClickUp rejected this Personal API Token.".into(),
        Error::Transport(_) => "Could not reach ClickUp. Check your network connection.".into(),
        Error::RateLimited { reset_at } => {
            let wait = reset_at.and_then(|at| at.duration_since(SystemTime::now()).ok());
            match wait {
                Some(wait) => format!(
                    "ClickUp rate limit reached. Try again in {} s.",
                    wait.as_secs().max(1)
                )
                .into(),
                None => "ClickUp rate limit reached. Try again in a moment.".into(),
            }
        }
        Error::Api { .. } | Error::Decode(_) => error.to_string().into(),
    }
}

/// The message for a failure to list the Spaces of one Workspace.
///
/// The Personal API Token opened the Session and listed the Workspaces, so a refusal here is
/// about this Workspace, not about the token.
pub fn spaces_failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => "ClickUp denied access to the Spaces of this Workspace.".into(),
        _ => failure_message(error),
    }
}

/// The message for a failure to load the content of one Space.
///
/// As for the Spaces of a Workspace, a refusal here is about this Space, not about the token.
pub fn space_content_failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => "ClickUp denied access to the content of this Space.".into(),
        _ => failure_message(error),
    }
}
